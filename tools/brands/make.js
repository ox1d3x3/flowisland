// Turns Battery Hub's device table (MIT, see NOTICE.md) into src/core/brands.json, which src/core/table.rs reads,
// and writes answers of the original code to src/core/brands.test.json, which the tests compare with.
//   npm i acorn && node make.js <battery-hub>/src/main/hid/drivers/table.js <flowisland>/src/core
// The table is code: its parsers are JavaScript functions with values captured from around them. Here every function
// becomes a small tree, and every captured value a numbered entry, so that nothing is copied by hand.
const { Session } = require('inspector');
const acorn = require('acorn');
const fs = require('fs');
const path = require('path');
const table = require(path.resolve(process.argv[2]));
// The special ones first: some of them share numbers with entries that only name a maker.
table.DEVICES.push(...require('./more')(path.dirname(path.resolve(process.argv[2]))));
const out = path.resolve(process.argv[3]);

// ---- captured values ----
const session = new Session();
session.connect();
const post = (m, p) => { let r; session.post(m, p, (e, v) => { if (e) throw new Error(JSON.stringify(e)); r = v; }); return r; };
function captured(fn, name) {
  globalThis.asked = fn;
  const o = post('Runtime.evaluate', { expression: 'asked' }).result.objectId;
  const scopes = post('Runtime.getProperties', { objectId: o, ownProperties: true }).internalProperties.find((x) => x.name === '[[Scopes]]');
  for (const s of post('Runtime.getProperties', { objectId: scopes.value.objectId, ownProperties: true }).result) {
    if (!/^\d+$/.test(s.name) || /^Global/.test(s.value.description)) continue;
    const p = post('Runtime.getProperties', { objectId: s.value.objectId, ownProperties: true }).result.find((x) => x.name === name);
    if (!p) continue;
    if (p.value.objectId) {
      post('Runtime.callFunctionOn', { objectId: p.value.objectId, functionDeclaration: 'function(){globalThis.found=this}' });
      return globalThis.found;
    }
    return p.value.type === 'undefined' ? undefined : p.value.unserializableValue ? Number(p.value.unserializableValue) : p.value.value;
  }
  throw new Error(`${name} is not known in ${fn}`);
}

// ---- values ----
const values = [], places = new Map(), changing = new Map(), sources = new Map();
const plain = (v) => v === null || typeof v === 'number' || typeof v === 'boolean';
function value(v) { // as an expression
  if (v === undefined) return ['u'];
  if (plain(v)) return v;
  if (typeof v === 'string') return ['s', v];
  if (places.has(v)) return ['g', places.get(v)];
  // Lists of plain numbers are the same everywhere; everything else keeps its identity.
  const list = Array.isArray(v) && v.every(plain) ? JSON.stringify(v) : null;
  if (list && places.has(list)) return ['g', places.get(list)];
  if (typeof v === 'function') {
    // Functions made twice from the same source with the same values are one.
    const at = values.length;
    values.push(null);
    places.set(v, at);
    const tree = func(parse(v), v, null);
    const key = JSON.stringify(tree);
    if (places.has(key) && at === values.length - 1) {
      values.pop();
      places.set(v, places.get(key));
      return ['g', places.get(key)];
    }
    values[at] = tree;
    sources.set(at, v);
    places.set(key, at);
    return ['g', at];
  }
  const at = values.length;
  values.push(null);
  places.set(v, at);
  if (list) places.set(list, at);
  values[at] = v instanceof Set ? ['[', ...[...v].map(value)]
    : v instanceof Map ? ['{', ...[...v].map(([k, x]) => [String(k), value(x)])]
      : Array.isArray(v) ? padded(v)
        : ['{', ...Object.entries(v).map(([k, x]) => [k, value(x)])];
  return ['g', at];
}

// Most requests end in a row of zeros.
function padded(v) {
  let n = v.length;
  while (n && v[n - 1] === 0) n--;
  return v.length - n > 4 ? ['pad', v.length, ...v.slice(0, n)] : ['[', ...v.map(value)];
}

function parse(fn) {
  const src = fn.toString();
  try {
    return acorn.parseExpressionAt(`(${src})`, 0, { ecmaVersion: 2022 });
  } catch (_) {
    return acorn.parseExpressionAt(`({${src}})`, 0, { ecmaVersion: 2022 }).properties[0].value;
  }
}

// ---- functions ----
const BUILT_IN = new Set(['Math', 'Array', 'String', 'Error', 'Number', 'Boolean']);
// scope: { names, slots, up }; blocks share the function's slots, but each has its own names.
function func(n, home, up) {
  const f = { count: 0 };
  const scope = { f, names: new Map(), up };
  const params = n.params.map((p) => pattern(p, scope, home));
  const body = n.body.type === 'BlockStatement' ? statement(n.body, scope, home) : ['ret', expression(n.body, scope, home)];
  return ['f', f.count, params, body];
}
const declare = (name, s) => { const i = s.f.count++; s.names.set(name, i); return ['v', 0, i]; };
function pattern(p, s, home) {
  if (!p) return null; // a place that is skipped
  switch (p.type) {
    case 'Identifier': return declare(p.name, s);
    case 'ArrayPattern': return ['[]', ...p.elements.map((e) => pattern(e, s, home))];
    case 'RestElement': return ['...', pattern(p.argument, s, home)];
    case 'AssignmentPattern': { const d = expression(p.right, s, home); return ['d', pattern(p.left, s, home), d]; }
    default: throw new Error(p.type);
  }
}
function name(id, s, home, write) {
  let depth = 0;
  for (let c = s; c; c = c.up) {
    if (c.names.has(id)) return ['v', depth, c.names.get(id)];
    if (c.up && c.up.f !== c.f) depth++;
  }
  if (id === 'undefined') return ['u'];
  const v = captured(home, id);
  if (write || CHANGES.has(id)) { // a counter that lives on between calls
    if (!CHANGES.has(id)) throw new Error(`${id} changes`);
    if (!changing.has(id)) { changing.set(id, values.length); values.push(value(v)); }
    return ['g', changing.get(id)];
  }
  return value(v);
}
const CHANGES = new Set(['yxtSeq', 'deluxSeq', 'deluxLevel', 'qhwSeq']);
const inner = (s) => ({ f: s.f, names: new Map(), up: s });
function statement(n, s, home) {
  const e = (x, c = s) => expression(x, c, home);
  switch (n.type) {
    case 'BlockStatement': { const c = inner(s); return ['do', ...n.body.map((x) => statement(x, c, home))]; }
    case 'ReturnStatement': return ['ret', n.argument ? e(n.argument) : ['u']];
    case 'IfStatement': return ['if', e(n.test), statement(n.consequent, s, home), ...(n.alternate ? [statement(n.alternate, s, home)] : [])];
    case 'VariableDeclaration': return ['do', ...n.declarations.map((d) => {
      // A function may call itself, so its name comes first; others are evaluated first.
      if (d.init && /Function/.test(d.init.type)) { const p = pattern(d.id, s, home); return ['let', p, e(d.init)]; }
      const v = d.init ? e(d.init) : ['u'];
      return ['let', pattern(d.id, s, home), v];
    })];
    case 'ExpressionStatement': return ['x', e(n.expression)];
    case 'ForStatement': { const c = inner(s); return ['for', statement(n.init, c, home), n.test ? e(n.test, c) : true, n.update ? e(n.update, c) : ['u'], statement(n.body, c, home)]; }
    case 'ForOfStatement': { const over = e(n.right); const c = inner(s); return ['of', pattern(n.left.declarations[0].id, c, home), over, statement(n.body, c, home)]; }
    case 'WhileStatement': return ['for', ['do'], e(n.test), ['u'], statement(n.body, s, home)];
    case 'ContinueStatement': return ['continue'];
    case 'ThrowStatement': return ['throw', e(n.argument)];
    case 'TryStatement': return ['try', statement(n.block, s, home), statement(n.handler.body, s, home)];
    default: throw new Error(n.type);
  }
}
function expression(n, s, home) {
  const e = (x) => expression(x, s, home);
  const many = (l) => l.map((x) => (x.type === 'SpreadElement' ? ['...', e(x.argument)] : e(x)));
  switch (n.type) {
    case 'Literal': return typeof n.value === 'string' ? ['s', n.value] : n.value;
    case 'Identifier': return name(n.name, s, home);
    case 'MemberExpression': return n.computed ? ['i', e(n.object), e(n.property)] : ['m', e(n.object), n.property.name];
    case 'ConditionalExpression': return ['?', e(n.test), e(n.consequent), e(n.alternate)];
    case 'LogicalExpression': case 'BinaryExpression': return [n.operator, e(n.left), e(n.right)];
    case 'UnaryExpression': return n.operator === '-' && n.argument.type === 'Literal' ? -n.argument.value : [n.operator === '-' ? 'neg' : n.operator, e(n.argument)];
    case 'ArrayExpression': return ['[', ...many(n.elements)];
    case 'ObjectExpression': return ['{', ...n.properties.map((p) => (p.type === 'SpreadElement' ? ['...', e(p.argument)] : [p.key.name ?? p.key.value, e(p.value)]))];
    case 'ArrowFunctionExpression': case 'FunctionExpression': return func(n, home, s);
    case 'NewExpression':
      if (n.callee.name === 'Error') return e(n.arguments[0]);
      if (n.callee.name === 'Array') return ['B', 'Array', ...many(n.arguments)];
      throw new Error(`new ${n.callee.name}`);
    case 'CallExpression': {
      const c = n.callee;
      if (c.type === 'MemberExpression' && !c.computed) {
        if (BUILT_IN.has(c.object.name)) return ['B', `${c.object.name}.${c.property.name}`, ...many(n.arguments)];
        if (METHODS.has(c.property.name)) return ['M', e(c.object), c.property.name, ...many(n.arguments)];
      }
      if (BUILT_IN.has(c.name)) return ['B', c.name, ...many(n.arguments)];
      return ['c', e(c), ...many(n.arguments)];
    }
    case 'AssignmentExpression': return ['=', n.operator.slice(0, -1), target(n.left, s, home), e(n.right)];
    case 'UpdateExpression': return ['++', n.operator === '++' ? 1 : -1, n.prefix, target(n.argument, s, home)];
    default: throw new Error(n.type);
  }
}
const target = (n, s, home) => (n.type === 'Identifier' ? name(n.name, s, home, true) : expression(n, s, home));
const METHODS = new Set(['has', 'some', 'reduce', 'slice', 'concat', 'fill', 'map', 'find', 'indexOf', 'includes', 'filter', 'startsWith', 'add', 'get', 'every', 'push']);

// ---- devices ----
const pat = (r) => { if (!(r instanceof RegExp) || r.flags !== 'i') throw new Error(String(r)); return r.source; };
const KEYS = new Set(['request', 'parse', 'optional', 'timeoutMs', 'via', 'reportId', 'length', 'wait', 'tries', 'reportIds', 'silentIsOff', 'againMs', 'noReply', 'to']);
const rule = (c) => (c.path ? { ...c, path: pat(c.path) } : c);
const step = (s) => {
  for (const k of Object.keys(s)) if (!KEYS.has(k)) throw new Error(k);
  return Object.fromEntries(Object.entries(s).filter(([, v]) => v !== undefined).map(([k, v]) => [k, k === 'request' || k === 'parse' ? value(v) : k === 'to' ? [].concat(v).map(rule) : v]));
};
const devices = table.DEVICES.map((d) => ({
  name: d.name, kind: d.kind, vid: d.vendorId, pids: d.productIds,
  ...(d.product && { product: pat(d.product) }),
  ...(d.channel && { channel: [].concat(d.channel).map(rule) }),
  ...(d.brand !== undefined && { brand: d.brand }),
  ...(d.layout && { layout: d.layout }),
  ...(d.except && { except: d.except }),
  ...(d.fallbackOnRefusal && { refusal: true }),
  steps: d.steps.map(step),
  ...(d.fallbackSteps && { fallback: d.fallbackSteps.map(step) }),
  ...(d.stepsOn && { on: Object.entries(d.stepsOn).map(([p, l]) => [Number(p), l.map(step)]) }),
  ...(d.wake && { wake: { channel: rule(d.wake.channel), request: value(d.wake.request), wait: d.wake.waitMs ?? 200 } }),
}));
const lines = (l) => l.map((x) => JSON.stringify(x)).join(',\n');
fs.writeFileSync(path.join(out, 'brands.json'), `{"values":[\n${lines(values)}\n],"devices":[\n${lines(devices)}\n]}\n`);

// ---- answers to compare with ----
// Frames are made from the numbers a parser looks for, so that most of its branches are seen.
function hints(tree, into, seen) {
  if (!Array.isArray(tree)) return;
  if (tree[0] === 'g') { if (!seen.has(tree[1])) { seen.add(tree[1]); hints(values[tree[1]], into, seen); } return; }
  const [op, a, b] = tree;
  if (/^[!=<>]==?$|^[<>]$/.test(op) && typeof b === 'number') {
    if (Array.isArray(a) && a[0] === 'm' && a[2] === 'length') into.lengths.add(b).add(b + 1);
    else {
      const at = Array.isArray(a) && a[0] === '&' ? a[1] : a;
      if (Array.isArray(at) && at[0] === 'i' && typeof at[2] === 'number') (into.at[at[2]] ??= new Set()).add(b & 255).add((b + 1) & 255);
      else into.any.add(b & 255);
    }
  }
  for (const x of tree) hints(x, into, seen);
}
let seed = 7;
const random = (n) => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return (seed >> 8) % n; };
const pick = (l) => l[random(l.length)];
const flaky = (tree, seen = new Set()) => Array.isArray(tree) && (tree[0] === 'g' && [...changing.values()].includes(tree[1]) || tree[1] === 'Math.random' || (tree[0] === 'M' && tree[2] === 'add')
  || (tree[0] === 'g' ? !seen.has(tree[1]) && (seen.add(tree[1]), flaky(values[tree[1]], seen)) : tree.some((x) => flaky(x, seen))));
const run = (fn, args) => { try { const r = fn(...args); return r === undefined ? null : r; } catch (e) { return { error: e.message }; } };
const tests = [], done = new Set();
for (const d of table.DEVICES) {
  const all = [...d.steps, ...(d.fallbackSteps || []), ...Object.values(d.stepsOn || {}).flat()];
  for (const s of all) {
    for (const [fn, asks] of [[s.request, true], [s.parse, false]]) {
      if (typeof fn !== 'function') continue;
      const at = value(fn)[1];
      const pid = pick(d.productIds || [0x1234]);
      if (done.has(at) || flaky(['g', at])) continue;
      done.add(at);
      if (asks) {
        for (const r of [{ charging: null }, { charging: null, capacity: 50 }, { charging: null, _off: true }]) tests.push([at, null, pid, { ...r }, run(fn, [{ ...r }])]);
        continue;
      }
      const h = { lengths: new Set([64]), at: {}, any: new Set([0, 1, 50, 100, 0x80]) };
      hints(['g', at], h, new Set());
      const kinds = new Map();
      for (let i = 0; i < 6000; i++) {
        const f = Array.from({ length: Math.min(pick([...h.lengths, 64]) + random(2), 80) }, (_, k) => (h.at[k] && random(8) ? pick([...h.at[k]]) : random(3) ? pick([...h.any]) : random(3) ? 0 : random(256)));
        const r = pick([{ charging: null }, { charging: true }, { charging: null, capacity: 40 }, { charging: false, _charging: true }]);
        const after = { ...r };
        const answer = run(fn, [f, pid, after]);
        const kind = JSON.stringify(answer).replace(/\d+/g, '#');
        const l = kinds.get(kind) || kinds.set(kind, []).get(kind);
        const t = [at, f.map((x) => x.toString(16).padStart(2, '0')).join(''), pid, r, answer, after];
        if (l.length < 4) l.push(t);
      }
      tests.push(...[...kinds.values()].flat());
    }
  }
}
fs.writeFileSync(path.join(out, 'brands.test.json'), `[\n${lines(tests)}\n]\n`);
const hit = new Set(tests.filter((t) => t[1] && t[4] && t[4].capacity !== undefined).map((t) => t[0]));
console.log(`${devices.length} entries, ${new Set(devices.flatMap((d) => (d.pids || []).map((p) => `${d.vid}:${p}`))).size} devices, ${values.length} values, ${done.size} functions compared in ${tests.length} answers, ${hit.size} of them with a level`);
