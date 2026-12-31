//! The Bluetooth side of headset controls: a channel to one headset, and the thread that keeps it
//! open while its page is in view. Headsets talk to one app at a time, so the channel is given up
//! soon after, for the phone to have.
use super::{Msg, Ui};
use crate::core::headset::{Brand, Door, Driver, Powers, Set, Status};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Once;
use std::time::{Duration, Instant};
use windows::core::GUID;
use windows::Win32::Devices::Bluetooth::{BTHPROTO_RFCOMM, SOCKADDR_BTH};
use windows::Win32::Networking::WinSock::*;

const AF_BTH: u16 = 32;
/// Looking a service up on the device takes most of this.
const CONNECT: Duration = Duration::from_secs(6);
const ANSWER: Duration = Duration::from_millis(2500);
/// Some headsets drop messages that come too close together.
const GAP: Duration = Duration::from_millis(40);
const LINGER: Duration = Duration::from_secs(15);
const REFRESH: Duration = Duration::from_secs(8);
const RETRY: Duration = Duration::from_secs(4);
/// After a change, what the headset says next is shown even if nothing seems to have changed.
const SETTLE: Duration = Duration::from_millis(1200);

/// The headset the page is connected to, so that nobody else tries.
static HELD: AtomicU64 = AtomicU64::new(0);

pub fn held(address: u64) -> bool {
    HELD.load(Ordering::Relaxed) == address
}

struct Socket(SOCKET);
impl Drop for Socket {
    fn drop(&mut self) {
        unsafe { closesocket(self.0) };
    }
}

fn fail(what: &str) -> String {
    format!("{what} {}", unsafe { WSAGetLastError() }.0)
}

fn ready(s: &Socket, what: WSAPOLL_EVENT_FLAGS, wait: Duration) -> bool {
    let mut p = WSAPOLLFD { fd: s.0, events: what, revents: WSAPOLL_EVENT_FLAGS(0) };
    // A lost connection counts as ready too. The call that follows says what is wrong.
    unsafe { WSAPoll(&mut p, 1, wait.as_millis() as i32) > 0 && p.revents.0 != 0 }
}

fn connect_to(address: u64, door: Door) -> Result<Socket, String> {
    static START: Once = Once::new();
    START.call_once(|| unsafe {
        WSAStartup(0x0202, &mut WSADATA::default());
    });
    let (service, port) = match door {
        Door::Service(g) => (GUID::from_u128(g), 0),
        Door::Channel(c) => (GUID::zeroed(), c),
    };
    unsafe {
        let s = Socket(socket(AF_BTH as i32, SOCK_STREAM, BTHPROTO_RFCOMM as i32).map_err(|e| e.to_string())?);
        let mut on = 1u32;
        ioctlsocket(s.0, FIONBIO, &mut on); // So that nothing below can hang.
        let to = SOCKADDR_BTH { addressFamily: AF_BTH, btAddr: address, serviceClassId: service, port };
        if connect(s.0, &to as *const _ as *const SOCKADDR, std::mem::size_of::<SOCKADDR_BTH>() as i32) != 0 && WSAGetLastError() != WSAEWOULDBLOCK {
            return Err(fail("connect"));
        }
        if !ready(&s, POLLWRNORM, CONNECT) {
            return Err("no connection".into());
        }
        let (mut code, mut n) = (0i32, 4i32);
        getsockopt(s.0, SOL_SOCKET, SO_ERROR, windows::core::PSTR(&mut code as *mut i32 as _), &mut n);
        if code != 0 {
            return Err(format!("refused {code}"));
        }
        Ok(s)
    }
}

struct Link {
    s: Socket,
    d: Box<dyn Driver>,
    began: Instant,
    sent: Option<Instant>,
}

impl Link {
    /// Tries each way in until the headset says something that makes sense.
    fn open(address: u64, name: &str, brand: Brand, all: bool) -> Result<Link, String> {
        let mut why = Vec::new();
        for door in brand.doors() {
            let tried = connect_to(address, door).and_then(|s| {
                let mut l = Link { s, d: brand.driver(name, door), began: Instant::now(), sent: None };
                l.d.start(all);
                while l.began.elapsed() < ANSWER {
                    l.run(Duration::from_millis(50))?;
                    let st = l.d.state();
                    if st.power.worn().is_some() || (all && st.has_controls()) {
                        return Ok(l);
                    }
                }
                Err("connected, but no answer".into())
            });
            match tried {
                Ok(l) => return Ok(l),
                Err(e) => why.push(match door {
                    Door::Service(_) => format!("service: {e}"),
                    Door::Channel(c) => format!("channel {c}: {e}"),
                }),
            }
        }
        Err(why.join("; "))
    }

    /// Sends what may go and takes in what comes, for at most `wait`.
    fn run(&mut self, wait: Duration) -> Result<(), String> {
        if self.sent.is_none_or(|t| t.elapsed() >= GAP) {
            if let Some(m) = self.d.next(self.began.elapsed().as_secs_f64()) {
                if unsafe { send(self.s.0, &m, SEND_RECV_FLAGS(0)) } != m.len() as i32 {
                    return Err(fail("send"));
                }
                self.sent = Some(Instant::now());
            }
        }
        if ready(&self.s, POLLRDNORM, wait) {
            let mut b = [0u8; 1024];
            match unsafe { recv(self.s.0, &mut b, SEND_RECV_FLAGS(0)) } {
                0 => return Err("closed by the headset".into()),
                n if n > 0 => self.d.take(&b[..n as usize]),
                _ if unsafe { WSAGetLastError() } == WSAEWOULDBLOCK => {}
                _ => return Err(fail("receive")),
            }
        }
        Ok(())
    }
}

/// Connects, reads the battery and lets go. Takes some seconds.
pub fn read(address: u64, name: &str, brand: Brand) -> Result<Powers, String> {
    let mut l = Link::open(address, name, brand, false)?;
    // The case often comes in a message of its own.
    let until = Instant::now() + Duration::from_millis(400);
    while Instant::now() < until {
        l.run(Duration::from_millis(50))?;
    }
    Ok(l.d.state().power)
}

pub enum Cmd {
    Open { id: String, name: String, brand: Brand },
    Set(Set),
    Close,
}

/// Bluetooth address in a device id.
pub fn address(id: &str) -> Option<u64> {
    u64::from_str_radix(id.strip_prefix("bt:")?, 16).ok()
}

pub fn start(ui: Ui) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut next = rx.recv().ok();
        while let Some(c) = next {
            next = match c {
                Cmd::Open { id, name, brand } => match address(&id) {
                    Some(a) => {
                        HELD.store(a, Ordering::Relaxed);
                        let n = page(&ui, &rx, &id, a, &name, brand);
                        HELD.store(0, Ordering::Relaxed);
                        n
                    }
                    None => rx.recv().ok(),
                },
                _ => rx.recv().ok(),
            };
        }
    });
    tx
}

/// Serves one headset until its page has been closed for a while or another is opened. Returns the
/// command that ended it, or None when the app has gone.
fn page(ui: &Ui, rx: &Receiver<Cmd>, id: &str, address: u64, name: &str, brand: Brand) -> Option<Cmd> {
    let tell = |n: Status| ui.send(Msg::Headset(id.to_string(), n));
    let mut closing: Option<Instant> = None;
    let mut wishes: Vec<Set> = Vec::new();
    let mut said = String::new();
    tell(Status::Connecting);
    loop {
        let e = match Link::open(address, name, brand, true) {
            Ok(mut l) => {
                let mut shown = None;
                let mut settle: Option<Instant> = None;
                let mut asked = Instant::now();
                loop {
                    let got = if wishes.is_empty() { rx.try_recv().map_err(|e| e == std::sync::mpsc::TryRecvError::Disconnected) } else { Ok(Cmd::Set(wishes.remove(0))) };
                    match got {
                        Ok(Cmd::Set(s)) => {
                            l.d.set(s);
                            settle = Some(Instant::now() + SETTLE);
                            asked = Instant::now();
                        }
                        Ok(Cmd::Close) => closing = Some(Instant::now() + LINGER),
                        Ok(Cmd::Open { id: i, .. }) if i == id => {
                            closing = None;
                            shown = None;
                        }
                        Ok(c) => return Some(c),
                        Err(true) => return None,
                        Err(false) => {}
                    }
                    if closing.is_some_and(|t| Instant::now() >= t) {
                        drop(l);
                        HELD.store(0, Ordering::Relaxed);
                        return rx.recv().ok();
                    }
                    // Changes made on the headset itself. Not every brand reports them.
                    if asked.elapsed() >= REFRESH && closing.is_none() {
                        asked = Instant::now();
                        l.d.start(true);
                    }
                    if let Err(e) = l.run(Duration::from_millis(50)) {
                        break e;
                    }
                    let settled = settle.is_some_and(|t| Instant::now() >= t);
                    if settled {
                        settle = None;
                    }
                    // While a change is on its way, an answer from before it would make the page jump back.
                    if settled || (settle.is_none() && shown.as_ref() != Some(l.d.state())) {
                        let st = l.d.state().clone();
                        shown = Some(st.clone());
                        if !tell(Status::Ready(st)) {
                            return None;
                        }
                    }
                }
            }
            Err(e) => e,
        };
        if e != said {
            super::log(&format!("headset page: {e}"));
            said = e;
        }
        if closing.is_some() {
            HELD.store(0, Ordering::Relaxed);
            return rx.recv().ok();
        }
        tell(Status::Failed);
        let again = Instant::now() + RETRY;
        loop {
            match rx.recv_timeout(again.saturating_duration_since(Instant::now())) {
                Ok(Cmd::Set(s)) => wishes = vec![s],
                Ok(Cmd::Open { id: i, .. }) if i == id => {}
                Ok(Cmd::Close) => {
                    HELD.store(0, Ordering::Relaxed);
                    return rx.recv().ok();
                }
                Ok(c) => return Some(c),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }
}
