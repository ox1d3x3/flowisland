//! Reads the battery of many brands' wireless devices from a table of conversations.
//!
//! `brands.json` is Battery Hub's device table (MIT, see NOTICE.md), turned into data by
//! `tools/brands/make.js`: which devices there are, what to ask them, and how to understand the
//! answer. That last part is a small tree for each kind of answer, which is walked here.
//! The tests compare every one of them with the answers of the original.
use super::battery::{Port, Reading};
use super::device::Class;
use super::receivers::telling_name;
use serde_json::Value as Tree;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

const TABLE: &str = include_str!("brands.json");

// ---- Values and the trees that make them ----

#[derive(Clone)]
enum V {
    Nothing,
    Null,
    Bool(bool),
    Num(f64),
    Text(Rc<str>),
    List(Rc<RefCell<Vec<V>>>),
    Map(Rc<RefCell<Vec<(String, V)>>>),
    Func(Rc<Tree>, Option<Rc<Frame>>),
}

/// The names of one function while it runs.
struct Frame {
    v: RefCell<Vec<V>>,
    up: Option<Rc<Frame>>,
}

enum Flow {
    On,
    Next,
    Done(V),
}

type Try<T> = Result<T, String>;

fn list(v: Vec<V>) -> V {
    V::List(Rc::new(RefCell::new(v)))
}

fn text(t: &Tree) -> &str {
    t.as_str().unwrap_or("")
}

impl V {
    fn holds(&self) -> bool {
        match self {
            V::Nothing | V::Null => false,
            V::Bool(b) => *b,
            V::Num(n) => *n != 0.0 && !n.is_nan(),
            V::Text(s) => !s.is_empty(),
            _ => true,
        }
    }

    fn num(&self) -> f64 {
        match self {
            V::Num(n) => *n,
            V::Bool(b) => *b as u8 as f64,
            V::Null => 0.0,
            _ => f64::NAN,
        }
    }

    /// 32 bits, as bit operations see a number.
    fn bits(&self) -> i32 {
        let n = self.num();
        if n.is_finite() { n.trunc().rem_euclid(4_294_967_296.0) as u32 as i32 } else { 0 }
    }

    fn same(&self, o: &V) -> bool {
        match (self, o) {
            (V::Nothing, V::Nothing) | (V::Null, V::Null) => true,
            (V::Bool(a), V::Bool(b)) => a == b,
            (V::Num(a), V::Num(b)) => a == b,
            (V::Text(a), V::Text(b)) => a == b,
            (V::List(a), V::List(b)) => Rc::ptr_eq(a, b),
            (V::Map(a), V::Map(b)) => Rc::ptr_eq(a, b),
            (V::Func(a, _), V::Func(b, _)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    fn key(&self) -> String {
        match self {
            V::Text(s) => s.to_string(),
            v => v.num().to_string(),
        }
    }

    fn get(&self, key: &V) -> Try<V> {
        Ok(match self {
            V::Nothing | V::Null => return Err("asked nothing for a part".into()),
            V::List(l) => {
                let n = key.num();
                if n >= 0.0 && n.fract() == 0.0 { l.borrow().get(n as usize).cloned().unwrap_or(V::Nothing) } else { V::Nothing }
            }
            V::Map(m) => {
                let k = key.key();
                m.borrow().iter().find(|e| e.0 == k).map_or(V::Nothing, |e| e.1.clone())
            }
            _ => V::Nothing,
        })
    }

    fn part(&self, name: &str) -> Try<V> {
        match self {
            V::List(l) if name == "length" => Ok(V::Num(l.borrow().len() as f64)),
            V::Text(s) if name == "length" => Ok(V::Num(s.encode_utf16().count() as f64)),
            v => v.get(&V::Text(name.into())),
        }
    }

    fn set(&self, key: &V, to: V) -> Try<()> {
        let V::Map(m) = self else { return Err("only maps change".into()) };
        put(&mut m.borrow_mut(), key.key(), to);
        Ok(())
    }

    fn items(&self) -> Try<Vec<V>> {
        match self {
            V::List(l) => Ok(l.borrow().clone()),
            _ => Err("not a list".into()),
        }
    }

    fn bytes(&self) -> Option<Vec<u8>> {
        self.items().ok().map(|l| l.iter().map(|b| b.bits() as u8).collect())
    }
}

fn put(m: &mut Vec<(String, V)>, key: String, to: V) {
    match m.iter_mut().find(|e| e.0 == key) {
        Some(e) => e.1 = to,
        None => m.push((key, to)),
    }
}

/// Everything the trees refer to by number.
#[derive(Default)]
struct World {
    values: RefCell<HashMap<usize, V>>,
    random: std::cell::Cell<u64>,
}

type Here<'a> = Option<&'a Rc<Frame>>;

impl World {
    fn eval(&self, t: &Tree, f: Here) -> Try<V> {
        let a = match t {
            Tree::Null => return Ok(V::Null),
            Tree::Bool(b) => return Ok(V::Bool(*b)),
            Tree::Number(n) => return Ok(V::Num(n.as_f64().unwrap_or(f64::NAN))),
            Tree::Array(a) => a,
            _ => return Err("not a tree".into()),
        };
        let e = |i: usize| self.eval(&a[i], f);
        let number = |r: f64| Ok(V::Num(r));
        let bits = |g: fn(i32, i32) -> i32| Ok(V::Num(g(e(1)?.bits(), e(2)?.bits()) as f64));
        let order = |g: fn(&f64, &f64) -> bool| Ok(V::Bool(g(&e(1)?.num(), &e(2)?.num())));
        match text(&a[0]) {
            "u" => Ok(V::Nothing),
            "s" => Ok(V::Text(text(&a[1]).into())),
            "v" | "g" => self.look(a, f),
            "m" => e(1)?.part(text(&a[2])),
            "i" => e(1)?.get(&e(2)?),
            "?" => if e(1)?.holds() { e(2) } else { e(3) },
            "||" => { let l = e(1)?; if l.holds() { Ok(l) } else { e(2) } }
            "&&" => { let l = e(1)?; if l.holds() { e(2) } else { Ok(l) } }
            "!" => Ok(V::Bool(!e(1)?.holds())),
            "===" => Ok(V::Bool(e(1)?.same(&e(2)?))),
            "!==" => Ok(V::Bool(!e(1)?.same(&e(2)?))),
            "<" => order(f64::lt),
            "<=" => order(f64::le),
            ">" => order(f64::gt),
            ">=" => order(f64::ge),
            "neg" => number(-e(1)?.num()),
            "typeof" => Ok(V::Text(match e(1)? { V::Nothing => "undefined", V::Null | V::List(_) | V::Map(_) => "object", V::Bool(_) => "boolean", V::Num(_) => "number", V::Text(_) => "string", V::Func(..) => "function" }.into())),
            "&" => bits(|a, b| a & b),
            "|" => bits(|a, b| a | b),
            "^" => bits(|a, b| a ^ b),
            "<<" => bits(|a, b| a.wrapping_shl(b as u32)),
            ">>" => bits(|a, b| a.wrapping_shr(b as u32)),
            op @ ("+" | "-" | "*" | "/" | "%") => sum(op, &e(1)?, &e(2)?),
            "[" => Ok(list(self.many(&a[1..], f)?)),
            "pad" => {
                let mut l = self.many(&a[2..], f)?;
                l.resize(a[1].as_u64().unwrap_or(0) as usize, V::Num(0.0));
                Ok(list(l))
            }
            "{" => {
                let mut m = Vec::new();
                for p in &a[1..] {
                    let v = self.eval(&p[1], f)?;
                    if text(&p[0]) != "..." {
                        put(&mut m, text(&p[0]).into(), v);
                    } else if let V::Map(o) = v {
                        o.borrow().iter().for_each(|(k, v)| put(&mut m, k.clone(), v.clone()));
                    }
                }
                Ok(V::Map(Rc::new(RefCell::new(m))))
            }
            "f" => Ok(V::Func(Rc::new(t.clone()), f.cloned())),
            "c" => self.call(&e(1)?, self.many(&a[2..], f)?),
            "B" => self.built_in(text(&a[1]), self.many(&a[2..], f)?),
            "M" => self.method(&e(1)?, text(&a[2]), self.many(&a[3..], f)?),
            "=" => {
                let v = e(3)?;
                let v = match text(&a[1]) {
                    "" => v,
                    "^" => V::Num((self.eval(&a[2], f)?.bits() ^ v.bits()) as f64),
                    op => sum(op, &self.eval(&a[2], f)?, &v)?,
                };
                self.store(&a[2], v.clone(), f)?;
                Ok(v)
            }
            "++" => {
                let old = V::Num(e(3)?.num());
                let new = sum("+", &old, &V::Num(a[1].as_f64().unwrap_or(1.0)))?;
                self.store(&a[3], new.clone(), f)?;
                Ok(if a[2] == true { new } else { old })
            }
            o => Err(format!("unknown step {o}")),
        }
    }

    fn many(&self, l: &[Tree], f: Here) -> Try<Vec<V>> {
        let mut out = Vec::with_capacity(l.len());
        for t in l {
            if t[0] == "..." {
                out.extend(self.eval(&t[1], f)?.items()?);
            } else {
                out.push(self.eval(t, f)?);
            }
        }
        Ok(out)
    }

    fn frame<'a>(&self, a: &[Tree], f: Here<'a>) -> Try<(&'a Rc<Frame>, usize)> {
        let mut at = f.ok_or("no names here")?;
        for _ in 0..a[1].as_u64().unwrap_or(0) {
            at = at.up.as_ref().ok_or("no names there")?;
        }
        Ok((at, a[2].as_u64().unwrap_or(0) as usize))
    }

    fn look(&self, a: &[Tree], f: Here) -> Try<V> {
        if a[0] == "g" {
            let n = a[1].as_u64().unwrap_or(0) as usize;
            return self.values.borrow().get(&n).cloned().ok_or_else(|| format!("no value {n}"));
        }
        let (at, i) = self.frame(a, f)?;
        let v = at.v.borrow()[i].clone();
        Ok(v)
    }

    fn store(&self, t: &Tree, v: V, f: Here) -> Try<()> {
        let a = t.as_array().ok_or("nowhere to keep this")?;
        match text(&a[0]) {
            "g" => { self.values.borrow_mut().insert(a[1].as_u64().unwrap_or(0) as usize, v); }
            "v" => {
                let (at, i) = self.frame(a, f)?;
                at.v.borrow_mut()[i] = v;
            }
            "m" => self.eval(&a[1], f)?.set(&V::Text(text(&a[2]).into()), v)?,
            "i" => self.eval(&a[1], f)?.set(&self.eval(&a[2], f)?, v)?,
            _ => return Err("nowhere to keep this".into()),
        }
        Ok(())
    }

    /// Gives names to a value and its parts.
    fn bind(&self, p: &Tree, v: V, f: Here) -> Try<()> {
        match text(&p[0]) {
            "d" => {
                let v = if matches!(v, V::Nothing) { self.eval(&p[2], f)? } else { v };
                self.bind(&p[1], v, f)
            }
            "[]" => {
                let l = v.items()?;
                for (i, p) in p.as_array().into_iter().flatten().skip(1).enumerate().filter(|p| !p.1.is_null()) {
                    self.bind(p, l.get(i).cloned().unwrap_or(V::Nothing), f)?;
                }
                Ok(())
            }
            _ => self.store(p, v, f),
        }
    }

    fn call(&self, func: &V, mut args: Vec<V>) -> Try<V> {
        let V::Func(t, up) = func else { return Err("not a function".into()) };
        let f = Rc::new(Frame { v: RefCell::new(vec![V::Nothing; t[1].as_u64().unwrap_or(0) as usize]), up: up.clone() });
        for (i, p) in t[2].as_array().into_iter().flatten().enumerate() {
            if p[0] == "..." {
                self.bind(&p[1], list(args.split_off(i.min(args.len()))), Some(&f))?;
            } else {
                self.bind(p, args.get(i).cloned().unwrap_or(V::Nothing), Some(&f))?;
            }
        }
        Ok(if let Flow::Done(v) = self.run(&t[3], Some(&f))? { v } else { V::Nothing })
    }

    fn run(&self, t: &Tree, f: Here) -> Try<Flow> {
        match text(&t[0]) {
            "do" => {
                for s in t.as_array().into_iter().flatten().skip(1) {
                    match self.run(s, f)? { Flow::On => {} out => return Ok(out) }
                }
            }
            "ret" => return Ok(Flow::Done(self.eval(&t[1], f)?)),
            "if" => {
                if self.eval(&t[1], f)?.holds() { return self.run(&t[2], f) }
                if !t[3].is_null() { return self.run(&t[3], f) }
            }
            "let" => self.bind(&t[1], self.eval(&t[2], f)?, f)?,
            "x" => { self.eval(&t[1], f)?; }
            "for" => {
                self.run(&t[1], f)?;
                while self.eval(&t[2], f)?.holds() {
                    if let Flow::Done(v) = self.run(&t[4], f)? { return Ok(Flow::Done(v)) }
                    self.eval(&t[3], f)?;
                }
            }
            "of" => {
                for v in self.eval(&t[2], f)?.items()? {
                    self.bind(&t[1], v, f)?;
                    if let Flow::Done(v) = self.run(&t[3], f)? { return Ok(Flow::Done(v)) }
                }
            }
            "continue" => return Ok(Flow::Next),
            "throw" => return Err(self.eval(&t[1], f)?.key()),
            "try" => return self.run(&t[1], f).or_else(|_| self.run(&t[2], f)),
            o => return Err(format!("unknown step {o}")),
        }
        Ok(Flow::On)
    }

    fn built_in(&self, name: &str, a: Vec<V>) -> Try<V> {
        let first = a.first().map_or(f64::NAN, V::num);
        // One value that is not a number spoils the whole.
        let all = |g: fn(f64, f64) -> f64, start: f64| a.iter().map(V::num).fold(start, |x, y| if x.is_nan() || y.is_nan() { f64::NAN } else { g(x, y) });
        Ok(match name {
            "Math.min" => V::Num(all(f64::min, f64::INFINITY)),
            "Math.max" => V::Num(all(f64::max, f64::NEG_INFINITY)),
            "Math.round" => V::Num((first + 0.5).floor()),
            "Math.floor" => V::Num(first.floor()),
            "Math.trunc" => V::Num(first.trunc()),
            "Boolean" => V::Bool(a[0].holds()),
            "Math.ceil" => V::Num(first.ceil()),
            "Math.random" => {
                use std::hash::{BuildHasher, Hasher};
                let mut h = std::collections::hash_map::RandomState::new().build_hasher();
                h.write_u64(self.random.replace(self.random.get() + 1));
                V::Num((h.finish() >> 11) as f64 / (1u64 << 53) as f64)
            }
            "Array" => list(vec![V::Nothing; first as usize]),
            "Array.from" => {
                let mut out = Vec::new();
                for i in 0..a[0].part("length")?.num() as usize {
                    let v = a[0].get(&V::Num(i as f64))?;
                    out.push(if let Some(g) = a.get(1) { self.call(g, vec![v, V::Num(i as f64)])? } else { v });
                }
                list(out)
            }
            "String.fromCharCode" => V::Text(String::from_utf16_lossy(&a.iter().map(|c| c.bits() as u16).collect::<Vec<_>>()).into()),
            _ => return Err(format!("unknown {name}")),
        })
    }

    fn method(&self, on: &V, name: &str, a: Vec<V>) -> Try<V> {
        if let (V::Text(s), Some(V::Text(o))) = (on, a.first()) {
            return Ok(V::Bool(match name { "startsWith" => s.starts_with(&**o), "includes" => s.contains(&**o), _ => return Err(format!("unknown {name}")) }));
        }
        if let (V::Map(_), Some(k)) = (on, a.first()) {
            let v = on.get(k)?;
            return Ok(if name == "has" { V::Bool(!matches!(v, V::Nothing)) } else { v });
        }
        let l = on.items()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(V::Nothing);
        let end = |v: V, or: usize| match v {
            V::Nothing => or,
            v if v.num() < 0.0 => (l.len() as f64 + v.num()).max(0.0) as usize,
            v => (v.num() as usize).min(l.len()),
        };
        let each = |i: usize| self.call(&a[0], vec![l[i].clone(), V::Num(i as f64), on.clone()]);
        Ok(match name {
            "has" | "includes" => V::Bool(l.iter().any(|v| v.same(&arg(0)))),
            "add" => {
                if let V::List(o) = on { if !l.iter().any(|v| v.same(&arg(0))) { o.borrow_mut().push(arg(0)) } }
                on.clone()
            }
            "push" => {
                if let V::List(o) = on { o.borrow_mut().extend(a) }
                V::Nothing
            }
            "every" => { for i in 0..l.len() { if !each(i)?.holds() { return Ok(V::Bool(false)) } } V::Bool(true) }
            "indexOf" => V::Num(l.iter().position(|v| v.same(&arg(0))).map_or(-1.0, |i| i as f64)),
            "slice" => {
                let (from, to) = (end(arg(0), 0), end(arg(1), l.len()));
                list(l[from.min(to)..to].to_vec())
            }
            "concat" => {
                let mut l = l;
                for v in a { if let V::List(o) = &v { l.extend(o.borrow().iter().cloned()) } else { l.push(v) } }
                list(l)
            }
            "fill" => list(vec![arg(0); l.len()]),
            "some" => { for i in 0..l.len() { if each(i)?.holds() { return Ok(V::Bool(true)) } } V::Bool(false) }
            "find" => { for i in 0..l.len() { if each(i)?.holds() { return Ok(l[i].clone()) } } V::Nothing }
            "filter" => { let mut o = vec![]; for i in 0..l.len() { if each(i)?.holds() { o.push(l[i].clone()) } } list(o) }
            "map" => list((0..l.len()).map(each).collect::<Try<_>>()?),
            "reduce" => {
                let (mut sum, skip) = match a.get(1) { Some(v) => (v.clone(), 0), None => (l.first().cloned().ok_or("nothing to add up")?, 1) };
                for (i, v) in l.iter().enumerate().skip(skip) { sum = self.call(&a[0], vec![sum, v.clone(), V::Num(i as f64)])? }
                sum
            }
            _ => return Err(format!("unknown {name}")),
        })
    }
}

fn sum(op: &str, a: &V, b: &V) -> Try<V> {
    if matches!((a, b), (V::Text(_), _) | (_, V::Text(_))) {
        return Ok(V::Text((a.key() + &b.key()).into()));
    }
    let (a, b) = (a.num(), b.num());
    Ok(V::Num(match op { "+" => a + b, "-" => a - b, "*" => a * b, "/" => a / b, "%" => a % b, _ => return Err(format!("unknown sum {op}")) }))
}

// ---- The devices ----

/// One collection of a device.
pub struct Spot {
    pub page: u16,
    pub usage: u16,
    pub interface: Option<u8>,
    pub path: String,
}

/// A device that is plugged in.
pub struct Present {
    pub vid: u16,
    pub pid: u16,
    /// What it calls itself.
    pub product: String,
    pub spots: Vec<Spot>,
}

/// The part of the table that these devices need.
pub struct Table {
    world: World,
    /// The entry of each device, in the order they were given.
    entries: Vec<Option<Tree>>,
    woken: HashMap<String, Instant>,
}

/// Why there is no level.
#[derive(Debug, PartialEq)]
enum No {
    Off,
    Silent,
    Refused,
    /// It answered, but has no level to give, or not yet.
    Other,
}

/// How often a silent receiver may be woken.
const WAKE: Duration = Duration::from_secs(300);

impl Table {
    pub fn of(present: &[Present]) -> Table {
        let mut t = Table { world: World::default(), entries: vec![], woken: HashMap::new() };
        let all: Tree = serde_json::from_str(TABLE).unwrap_or_default();
        for p in present {
            let entry = all["devices"].as_array().into_iter().flatten().find(|d| p.is(d));
            if let Some(d) = entry {
                t.need(d, &all["values"]);
            }
            t.entries.push(entry.cloned());
        }
        t
    }

    /// Fetches the numbered values a tree speaks of.
    fn need(&mut self, t: &Tree, all: &Tree) {
        if let Tree::Object(m) = t {
            return m.values().for_each(|t| self.need(t, all));
        }
        let Tree::Array(a) = t else { return };
        if a.len() != 2 || a[0] != "g" {
            return a.iter().for_each(|t| self.need(t, all));
        }
        let Some(n) = a[1].as_u64().map(|n| n as usize) else { return };
        if self.world.values.borrow().contains_key(&n) {
            return;
        }
        self.world.values.borrow_mut().insert(n, V::Nothing); // Functions may speak of themselves.
        self.need(&all[n], all);
        if let Ok(v) = self.world.eval(&all[n], None) {
            self.world.values.borrow_mut().insert(n, v);
        }
    }

    /// Name and kind of a device, if it is in the table.
    pub fn find(&self, n: usize, product: &str) -> Option<(String, Class)> {
        let d = self.entries.get(n)?.as_ref()?;
        let class = match text(&d["kind"]) {
            "mouse" => Class::Mouse,
            "keyboard" => Class::Keyboard,
            "headset" => Class::Headset,
            "controller" => Class::Controller,
            _ => Class::Other,
        };
        let name = text(&d["name"]);
        // An entry for many models may only guess, so there the device's own name is better.
        Some((match d["brand"].as_str() {
            Some(b) => telling_name(b, product, class),
            None if name.contains([',', '/']) && telling_name("", product, class).contains(' ') && !telling_name("", product, class).starts_with("Wireless ") => telling_name("", product, class),
            None => name.into(),
        }, class))
    }

    /// Asks a device for its level. `open` connects to one of its collections.
    pub fn read(&mut self, n: usize, pid: u16, spots: &[Spot], mut open: impl FnMut(usize) -> Option<Box<dyn Port>>) -> Reading {
        let Some(d) = self.entries.get(n).cloned().flatten() else { return Reading::Silent };
        for attempt in 0..2 {
            let mut silent = false;
            for i in channels(&d["channel"], spots) {
                let Some(p) = open(i) else { continue };
                // Some take the question on one collection and answer on another.
                let mut p = Ends { main: p, other: None };
                match self.channel(&mut p, &d, pid, spots[i].page, &mut |to| {
                    channels(to, spots).into_iter().filter(|j| *j != i).find_map(&mut open)
                }) {
                    Ok(r) => return r,
                    Err(No::Off) => return Reading::Off,
                    Err(No::Silent) => silent = true,
                    Err(No::Refused | No::Other) => {}
                }
            }
            if attempt > 0 || !silent || !self.wake(&d["wake"], spots, &mut open) {
                break;
            }
        }
        Reading::Silent
    }

    /// Some receivers say nothing until they are spoken to in a certain way.
    fn wake(&mut self, w: &Tree, spots: &[Spot], open: &mut impl FnMut(usize) -> Option<Box<dyn Port>>) -> bool {
        let Some(&i) = channels(&w["channel"], spots).first().filter(|_| w.is_object()) else { return false };
        if self.woken.get(&spots[i].path).is_some_and(|t| t.elapsed() < WAKE) {
            return false;
        }
        self.woken.insert(spots[i].path.clone(), Instant::now());
        let ask = self.world.eval(&w["request"], None).ok().and_then(|v| v.bytes());
        let (Some(mut p), Some(ask)) = (open(i), ask) else { return false };
        let sent = p.send(&ask);
        p.pause(w["wait"].as_u64().unwrap_or(200) as u32);
        sent
    }

    fn channel(&self, p: &mut Ends, d: &Tree, pid: u16, page: u16, open: Opens) -> Result<Reading, No> {
        if let Some(own) = d["on"].as_array().into_iter().flatten().find(|o| o[0] == page) {
            return self.steps(p, &own[1], pid, open);
        }
        let r = self.steps(p, &d["steps"], pid, open);
        let again = matches!(r, Err(No::Silent)) || matches!(r, Err(No::Refused)) && d["refusal"] == true;
        if again && d["fallback"].is_array() { self.steps(p, &d["fallback"], pid, open) } else { r }
    }

    fn steps(&self, p: &mut Ends, steps: &Tree, pid: u16, open: Opens) -> Result<Reading, No> {
        let known: Rc<RefCell<Vec<(String, V)>>> = Rc::new(RefCell::new(vec![("charging".into(), V::Null)]));
        let level = || known.borrow().iter().find(|e| e.0 == "capacity").and_then(|e| if let V::Num(n) = e.1 { Some(n) } else { None });
        for s in steps.as_array().into_iter().flatten() {
            let optional = s["optional"] == true;
            p.other = if s["to"].is_null() { None } else { open(&s["to"]) };
            let part = match self.step(p, s, pid, &V::Map(known.clone())) {
                Ok(v) => v,
                Err(No::Silent) if s["silentIsOff"] == true => return Err(No::Off),
                Err(_) if optional => continue,
                Err(e) => return Err(e),
            };
            let V::Map(part) = part else { continue };
            if part.borrow().iter().any(|e| e.0 == "offline" && e.1.holds()) {
                if optional && level().is_some() {
                    continue;
                }
                return Err(No::Off);
            }
            if !Rc::ptr_eq(&part, &known) {
                part.borrow().iter().for_each(|(k, v)| put(&mut known.borrow_mut(), k.clone(), v.clone()));
            }
        }
        let percent = level().filter(|l| l.is_finite()).ok_or(No::Other)?.round().clamp(0.0, 100.0) as u8;
        let charging = known.borrow().iter().any(|e| e.0 == "charging" && e.1.holds());
        Ok(Reading::Level { percent, charging })
    }

    fn step(&self, p: &mut dyn Port, s: &Tree, pid: u16, known: &V) -> Result<V, No> {
        // Some answers are a refusal in words.
        let said = |e: String| if e.ends_with(" is off") { No::Off } else { No::Other };
        let number = |k: &str, or: u64| s[k].as_u64().unwrap_or(or) as u32;
        let mut ask = Vec::new();
        if !s["request"].is_null() {
            let mut v = self.world.eval(&s["request"], None).map_err(said)?;
            if matches!(v, V::Func(..)) {
                v = self.world.call(&v, vec![known.clone()]).map_err(said)?;
            }
            match v.bytes() {
                Some(b) => ask = b,
                None => return Ok(V::Null), // An earlier step already told.
            }
        }
        let parse = if s["parse"].is_null() { V::Nothing } else { self.world.eval(&s["parse"], None).map_err(said)? };
        let accept = |f: Vec<u8>| -> Result<Option<V>, No> {
            let f = list(f.into_iter().map(|b| V::Num(b as f64)).collect());
            let v = self.world.call(&parse, vec![f, V::Num(pid as f64), known.clone()]).map_err(said)?;
            Ok(if matches!(v, V::Null | V::Nothing | V::Bool(false)) { None } else { Some(v) })
        };
        match text(&s["via"]) {
            "input" => {
                if !ask.is_empty() && !p.send(&ask) {
                    return Err(No::Refused);
                }
                for _ in 0..number("tries", 4) {
                    p.pause(number("wait", 50));
                    if let Some(f) = p.get_input(number("reportId", 0) as u8, number("length", 1) as usize) {
                        if let Some(v) = accept(f)? { return Ok(v) }
                    }
                }
                return Err(No::Silent);
            }
            "feature" => {
                if !ask.is_empty() && !p.set_feature(&ask) {
                    return Err(No::Refused);
                }
                for _ in 0..number("tries", 4) {
                    p.pause(number("wait", 50));
                    let f = p.get_feature(number("reportId", 0) as u8, number("length", 1) as usize).ok_or(No::Refused)?;
                    if let Some(v) = accept(f)? { return Ok(v) }
                }
                return Err(No::Silent);
            }
            "listen" => {}
            via => {
                for _ in 0..64 { // A late reply to an old question is no answer to this one.
                    if p.read(0).is_none() { break }
                }
                if via == "feature-input" {
                    if !p.set_feature(&ask) { return Err(No::Refused) }
                } else if let Some(ids) = s["reportIds"].as_array().filter(|_| !ask.is_empty()) {
                    // The collection takes only one of these report numbers.
                    let taken = ids.iter().any(|n| { ask[0] = n.as_u64().unwrap_or(0) as u8; p.send(&ask) });
                    if !taken { return Err(No::Refused) }
                } else if !p.send(&ask) {
                    return Err(No::Refused);
                }
                if s["noReply"] == true {
                    p.pause(number("wait", 50));
                    return Ok(V::Null);
                }
            }
        }
        let limit = number("timeoutMs", 1500);
        let (mut asked, start, mut waited) = (0, Instant::now(), 0);
        loop {
            // By the clock, or by the waits that were asked for, whichever is further.
            let t = waited.max(start.elapsed().as_millis() as u32);
            if t >= limit { return Err(No::Silent) }
            if s["againMs"].as_u64().is_some_and(|m| t - asked >= m as u32) {
                asked = t;
                if text(&s["via"]) == "feature-input" { p.set_feature(&ask) } else { p.send(&ask) };
            }
            let slice = (limit - t).min(100);
            match p.read(slice) {
                Some(f) => if let Some(v) = accept(f)? { return Ok(v) },
                None => waited = t + slice,
            }
        }
    }
}

type Opens<'a> = &'a mut dyn FnMut(&Tree) -> Option<Box<dyn Port>>;

/// The collection that answers, and the one that is asked where that is another.
struct Ends {
    main: Box<dyn Port>,
    other: Option<Box<dyn Port>>,
}

impl Ends {
    fn asked(&mut self) -> &mut dyn Port {
        &mut **self.other.as_mut().unwrap_or(&mut self.main)
    }
}

impl Port for Ends {
    fn send(&mut self, f: &[u8]) -> bool { self.asked().send(f) }
    fn set_feature(&mut self, f: &[u8]) -> bool { self.asked().set_feature(f) }
    fn read(&mut self, ms: u32) -> Option<Vec<u8>> { self.main.read(ms) }
    fn get_feature(&mut self, n: u8, len: usize) -> Option<Vec<u8>> { self.main.get_feature(n, len) }
    fn get_input(&mut self, n: u8, len: usize) -> Option<Vec<u8>> { self.main.get_input(n, len) }
    fn pause(&mut self, ms: u32) { self.main.pause(ms) }
}

impl Present {
    fn is(&self, d: &Tree) -> bool {
        let layout = d["layout"].as_array().into_iter().flatten().all(|r| !channels(r, &self.spots).is_empty());
        let numbers = |k: &str| d[k].as_array().map(|l| l.iter().any(|p| *p == if k == "except" { self.vid } else { self.pid }));
        (d["vid"].is_null() || d["vid"] == self.vid) && numbers("pids") != Some(false) && numbers("except") != Some(true)
            && d["product"].as_str().is_none_or(|p| fits(p, &self.product)) && layout && !channels(&d["channel"], &self.spots).is_empty()
    }
}

/// The collections an entry names, in its order; without names, all of the makers' own.
fn channels(rules: &Tree, spots: &[Spot]) -> Vec<usize> {
    let one = std::slice::from_ref(rules);
    let rules = match rules {
        Tree::Null => return (0..spots.len()).filter(|i| spots[*i].page >= 0xff00).collect(),
        Tree::Array(l) => l,
        _ => one,
    };
    let mut out = Vec::new();
    for r in rules {
        for (i, s) in spots.iter().enumerate() {
            let is = |k: &str, v: Option<u64>| r.get(k).is_none_or(|w| w.as_u64() == v);
            if (r["maker"] != true || s.page >= 0xff00) && is("usagePage", Some(s.page as u64)) && is("usage", Some(s.usage as u64).filter(|u| *u != 0 || r["usage"] == 0)) && is("interface", s.interface.map(u64::from))
                && r["path"].as_str().is_none_or(|p| fits(p, &s.path)) && !out.contains(&i) {
                out.push(i);
            }
        }
    }
    out
}

/// Whether a text has this pattern somewhere, in any case. Only what the table uses: ^ $ \b \s \. [sets] * and |.
fn fits(pattern: &str, s: &str) -> bool {
    let (p, s): (Vec<char>, Vec<char>) = (pattern.to_lowercase().chars().collect(), s.to_lowercase().chars().collect());
    p.split(|c| *c == '|').any(|p| (0..=s.len()).any(|i| fits_at(p, &s, i)))
}

fn fits_at(p: &[char], s: &[char], i: usize) -> bool {
    let word = |i: Option<usize>| i.and_then(|i| s.get(i)).is_some_and(|c| c.is_alphanumeric() || *c == '_');
    // One letter's worth of pattern, and how long that is.
    let (len, ok): (usize, Box<dyn Fn(char) -> bool>) = match p {
        [] => return true,
        ['^', rest @ ..] => return i == 0 && fits_at(rest, s, i),
        ['$', rest @ ..] => return i == s.len() && fits_at(rest, s, i),
        ['\\', 'b', rest @ ..] => return word(i.checked_sub(1)) != word(Some(i)) && fits_at(rest, s, i),
        ['\\', 's', ..] => (2, Box::new(char::is_whitespace)),
        ['\\', c, ..] => (2, Box::new(move |x| x == *c)),
        ['[', ..] => {
            let end = p.iter().position(|c| *c == ']').unwrap_or(p.len() - 1);
            let set = &p[1..end];
            (end + 1, Box::new(move |x| set.contains(&x) || set.windows(3).any(|w| w[1] == '-' && (w[0]..=w[2]).contains(&x))))
        }
        [c, ..] => (1, Box::new(move |x| x == *c)),
    };
    if p.get(len) == Some(&'*') {
        return fits_at(&p[len + 1..], s, i) || s.get(i).is_some_and(|c| ok(*c)) && fits_at(p, s, i + 1);
    }
    s.get(i).is_some_and(|c| ok(*c)) && fits_at(&p[len..], s, i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(t: &Tree) -> V {
        match t {
            Tree::Null => V::Null,
            Tree::Bool(b) => V::Bool(*b),
            Tree::Number(n) => V::Num(n.as_f64().unwrap()),
            Tree::String(s) => V::Text(s.as_str().into()),
            Tree::Array(l) => list(l.iter().map(make).collect()),
            Tree::Object(m) => V::Map(Rc::new(RefCell::new(m.iter().map(|(k, v)| (k.clone(), make(v))).collect()))),
        }
    }

    /// As JSON has it: what is nothing is left out of a map, and no number is null.
    fn like(v: &V, t: &Tree) -> bool {
        match (v, t) {
            (V::Nothing | V::Null, Tree::Null) => true,
            (V::Bool(a), Tree::Bool(b)) => a == b,
            (V::Num(a), Tree::Null) => !a.is_finite(),
            (V::Num(a), Tree::Number(b)) => (a - b.as_f64().unwrap()).abs() < 1e-9,
            (V::Text(a), Tree::String(b)) => **a == **b,
            (V::List(a), Tree::Array(b)) => a.borrow().len() == b.len() && a.borrow().iter().zip(b).all(|(a, b)| like(a, b)),
            (V::Map(a), Tree::Object(b)) => {
                let a = a.borrow();
                a.iter().filter(|e| !matches!(e.1, V::Nothing)).count() == b.len() && b.iter().all(|(k, t)| a.iter().any(|e| e.0 == *k && like(&e.1, t)))
            }
            _ => false,
        }
    }

    fn everything() -> Table {
        let all: Tree = serde_json::from_str(TABLE).unwrap();
        let mut t = Table { world: World::default(), entries: vec![], woken: HashMap::new() };
        t.need(&all["devices"], &all["values"]);
        t
    }

    #[test]
    fn answers_as_the_original() {
        let t = everything();
        let tests: Vec<Tree> = serde_json::from_str(include_str!("brands.test.json")).unwrap();
        assert!(tests.len() > 3000);
        for c in &tests {
            let f = t.world.values.borrow()[&(c[0].as_u64().unwrap() as usize)].clone();
            let known = make(&c[3]);
            let r = if let Some(hex) = c[1].as_str() {
                let bytes = (0..hex.len() / 2).map(|i| V::Num(u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap() as f64)).collect();
                t.world.call(&f, vec![list(bytes), make(&c[2]), known.clone()])
            } else {
                t.world.call(&f, vec![known.clone()])
            };
            match (r, c[4]["error"].as_str()) {
                // The words of a slip in the original are its engine's own.
                (Err(e), Some(o)) => assert!(e == o || o.starts_with("Cannot read"), "{e} is not {o}"),
                (Ok(v), None) => assert!(like(&v, &c[4]), "function {} differs for {}", c[0], c[1]),
                (r, o) => panic!("function {} for {}: {:?} but {o:?}", c[0], c[1], r.err()),
            }
            assert!(c[5].is_null() || like(&known, &c[5]), "function {} leaves something else behind", c[0]);
        }
    }

    /// Every request can be made, and every entry has something to do.
    #[test]
    fn every_request_is_sound() {
        let t = everything();
        let all: Tree = serde_json::from_str(TABLE).unwrap();
        for d in all["devices"].as_array().unwrap() {
            let others = d["on"].as_array().into_iter().flatten().map(|o| &o[1]);
            for s in [&d["steps"], &d["fallback"]].into_iter().chain(others).flat_map(|l| l.as_array().into_iter().flatten()) {
                if s["request"].is_null() { continue }
                let mut v = t.world.eval(&s["request"], None).unwrap();
                if matches!(v, V::Func(..)) {
                    v = t.world.call(&v, vec![make(&serde_json::json!({ "charging": null }))]).unwrap();
                }
                assert!(matches!(v, V::Null) || v.bytes().is_some_and(|b| !b.is_empty() && b.len() < 2100), "{}", d["name"]);
            }
            assert!(!d["steps"].as_array().unwrap().is_empty());
        }
    }

    #[test]
    fn patterns() {
        assert!(fits(r"^2\.4G$", "2.4g") && !fits(r"^2\.4G$", "2.4G mouse") && !fits(r"^2\.4G$", "2x4G"));
        assert!(fits(r"MINI\s*60\s*HE", "AULA Mini60 HE") && !fits(r"MINI\s*60\s*HE", "Mini 6 HE"));
        assert!(fits(r"\b[VGS]9\s*PRO\b", "MCHOSE V9 PRO") && !fits(r"\b[VGS]9\s*PRO\b", "XV9 PRO") && !fits(r"\b[VGS]9\s*PRO\b", "V9 PROX"));
        assert!(fits("mi_03&col0[2-9]", r"\\?\hid#vid_1&mi_03&col05#7") && !fits("mi_03&col0[2-9]", "mi_03&col01"));
    }

    /// Answers any question with the same frames.
    struct Says(Vec<Vec<u8>>, Rc<RefCell<Vec<Vec<u8>>>>, usize);
    impl Port for Says {
        fn send(&mut self, f: &[u8]) -> bool { self.1.borrow_mut().push(f.to_vec()); self.2 = 0; true }
        fn read(&mut self, ms: u32) -> Option<Vec<u8>> {
            if ms == 0 { return None } // Nothing old is waiting.
            self.2 += 1;
            self.0.get(self.2 - 1).cloned()
        }
        fn set_feature(&mut self, f: &[u8]) -> bool { self.send(f) }
        fn get_feature(&mut self, _: u8, _: usize) -> Option<Vec<u8>> { self.read(1) }
        fn pause(&mut self, _: u32) {}
    }

    fn spot(page: u16, usage: u16, interface: u8) -> Spot {
        Spot { page, usage, interface: Some(interface), path: String::new() }
    }

    fn present(vid: u16, pid: u16, product: &str, spots: Vec<Spot>) -> [Present; 1] {
        [Present { vid, pid, product: product.into(), spots }]
    }

    fn ask(vid: u16, pid: u16, at: (u16, u16, u8), says: Vec<Vec<u8>>) -> (Reading, Vec<Vec<u8>>) {
        let p = present(vid, pid, "", vec![spot(at.0, at.1, at.2)]);
        let mut t = Table::of(&p);
        assert!(t.find(0, "").is_some());
        let sent = Rc::new(RefCell::new(vec![]));
        let r = t.read(0, pid, &p[0].spots, |_| Some(Box::new(Says(says.clone(), sent.clone(), 0))));
        let sent = sent.borrow().clone();
        (r, sent)
    }

    #[test]
    fn a_whole_conversation() {
        // SteelSeries Arctis Nova 7: asked B0, answers with its link, four steps of level, and charging.
        let mut f = vec![0xb0, 0, 0x03, 0x03];
        f.resize(64, 0);
        let (r, sent) = ask(0x1038, 0x2202, (0xffc0, 1, 3), vec![vec![1, 2, 3], f.clone()]);
        assert!(matches!(r, Reading::Level { percent: 75, charging: false }), "{r:?}");
        assert_eq!(&sent[0][..2], [0, 0xb0]);
        f[1] = 1;
        f[3] = 0;
        assert_eq!(ask(0x1038, 0x2202, (0xffc0, 1, 3), vec![f]).0, Reading::Off);
        assert_eq!(ask(0x1038, 0x2202, (0xffc0, 1, 3), vec![]).0, Reading::Silent);
    }

    const fn level(percent: u8, charging: bool) -> Reading {
        Reading::Level { percent, charging }
    }

    /// Answers worked out by hand from the makers' protocols, not by the original code.
    #[test]
    fn known_answers() {
        let nova = (0xffc0, 1, 3);
        let read = |vid, pid, at, f: &[u8]| ask(vid, pid, at, vec![[f, &vec![0; 64 - f.len()]].concat()]).0;
        assert_eq!(read(0x1038, 0x2258, nova, &[0xb0, 3, 64, 1]), level(64, true));
        assert_eq!(read(0x1038, 0x2232, nova, &[0xb0, 2, 0, 80, 0]), Reading::Off);
        assert_eq!(read(0x1038, 0x12c2, (0xff00, 1, 0), &[0xaa, 1, 0, 0x9a, 0]), level(100, false));
        assert_eq!(read(0x03f0, 0x05b7, (0xff13, 1, 0), &[0x66, 0x89, 0x0f, 0x10, 77]), level(77, false));
        assert_eq!(read(0x1b1c, 0x0a3e, (0xff42, 1, 0), &[1, 1, 2, 0, 0xac, 0x03]), level(94, false));
        assert_eq!(read(0x1b1c, 0x1b7f, (0xff42, 1, 0), &[1, 2, 0, 0x26, 0x02]), level(55, false));
        assert_eq!(read(0x046d, 0x0aba, (0xff43, 0x0202, 3), &[0x11, 0xff, 0x06, 0x0d, 0x0e, 0xaf, 3]), level(50, true));
        assert_eq!(read(0x046d, 0x0aba, (0xff43, 0x0202, 3), &[0x11, 0xff, 0xff, 0x06, 0x0d, 5, 0]), Reading::Off);
        assert_eq!(read(0x373b, 0x108c, (0xffb2, 1, 2), &[5, 1, 0, 0x1a, 0, 0, 0, 0, 71, 1]), level(71, true));
        // Rapoo, Attack Shark and 8BitDo tell by themselves.
        assert_eq!(read(0x24ae, 0x1417, (0xff00, 2, 1), &[0xbb, 0xb0, 0, 0, 0, 2, 66]), level(66, true));
        assert_eq!(read(0x1d57, 0xfa60, (0x0a, 0, 2), &[3, 0x55, 0x40, 1, 72]), level(72, false));
        // LAMZU, MCHOSE and GearHub hand it over in a feature report.
        let two = |vid, pid, f: &[u8]| {
            let p = present(vid, pid, "", vec![spot(0xffa0, 1, 1), spot(0xffff, 1, 2), spot(0xffff, 2, 2)]);
            let f = [f, &vec![0; 65 - f.len()]].concat();
            Table::of(&p).read(0, pid, &p[0].spots, |_| Some(Box::new(Says(vec![f.clone()], Rc::default(), 0))))
        };
        assert_eq!(two(0x373e, 0x001c, &[0, 0xa1, 0, 2, 2, 0, 0x83, 1, 60]), level(60, true));
        assert_eq!(two(0x3151, 0x5007, &[0, 5, 0, 88, 1, 0, 0, 2]), level(88, false));
    }

    #[test]
    fn several_steps_and_noise() {
        let steps = |answers: Vec<Vec<u8>>| ask(0x03f0, 0x098d, (0xff00, 1, 0), answers);
        let frame = |kind, value| [vec![0x21, 0xbb, kind, value], vec![0; 27]].concat();
        // Each question finds its own answer among the others.
        let (r, sent) = steps(vec![frame(0x99, 7), frame(3, 2), frame(0x0c, 1), frame(0x0b, 42)]);
        assert_eq!((r, sent.len()), (level(42, true), 3));
    }

    #[test]
    fn asks_on_one_collection_and_hears_on_another() {
        let p = present(0x04a5, 0x800a, "", vec![spot(0xff03, 1, 1), spot(0xff04, 1, 2)]);
        let mut t = Table::of(&p);
        let sent = Rc::new(RefCell::new(vec![]));
        let r = t.read(0, 0x800a, &p[0].spots, |i| Some(Box::new(Says(if i == 1 { vec![vec![9, 1, 0x90, 0, 0xc8]] } else { vec![] }, sent.clone(), 0))));
        assert_eq!((r, sent.borrow().len()), (level(75, false), 1)); // 4.00 V
    }

    #[test]
    fn names() {
        let find = |vid, pid, product, at: (u16, u16)| Table::of(&present(vid, pid, product, vec![spot(at.0, at.1, 1)])).find(0, product);
        assert_eq!(find(0x24ae, 0x1417, "Rapoo 2.4G Wireless Device", (0xff00, 2)), Some(("Rapoo mouse".into(), Class::Mouse)));
        assert_eq!(find(0x1d57, 0xfa60, "ATTACK SHARK X3", (0x0a, 0)).unwrap().0, "ATTACK SHARK X3");
        assert_eq!(find(0x1d57, 0xfa60, "2.4G Wireless Receiver", (0x0a, 0)).unwrap().0, "Wireless mouse");
        // Any maker's keyboard on this collection, but not one with its own way.
        assert_eq!(find(0x1234, 1, "Akko 3098 Keyboard", (0xff1c, 0x92)), Some(("Akko 3098 Keyboard".into(), Class::Keyboard)));
        assert_eq!(find(0x24ae, 1, "Akko 3098 Keyboard", (0xff1c, 0x92)), None);
        assert_eq!(find(0x1234, 1, "Some mouse", (1, 2)), None);
    }

    #[test]
    fn only_what_is_there_is_kept() {
        let t = Table::of(&present(0x1038, 0x2202, "", vec![spot(0xffc0, 1, 3)]));
        assert!(t.world.values.borrow().len() < 20);
    }

    /// Whatever a device sends, nothing breaks.
    #[test]
    fn odd_frames_never_panic() {
        let t = everything();
        let all: Tree = serde_json::from_str(TABLE).unwrap();
        for d in all["devices"].as_array().unwrap() {
            for s in d["steps"].as_array().unwrap().iter().filter(|s| !s["parse"].is_null()) {
                let parse = t.world.eval(&s["parse"], None).unwrap();
                for len in [0, 1, 3, 8, 20, 64] {
                    for b in [0.0, 1.0, 7.0, 255.0] {
                        let _ = t.world.call(&parse, vec![list(vec![V::Num(b); len]), V::Num(1.0), V::Map(Rc::default())]);
                    }
                }
            }
        }
    }
}
