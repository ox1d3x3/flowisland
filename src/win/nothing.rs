//! Asks Nothing and CMF earbuds for their level over their own Bluetooth service.
use crate::core::nothing::{answer, ask};
use std::sync::Once;
use std::time::{Duration, Instant};
use windows::core::GUID;
use windows::Win32::Devices::Bluetooth::{BTHPROTO_RFCOMM, SOCKADDR_BTH};
use windows::Win32::Networking::WinSock::*;

pub const SERVICE: GUID = GUID::from_u128(0xaeac4a03_dff5_498f_843a_34487cf133eb);
const AF_BTH: u16 = 32;
/// Used by most models when the service can't be looked up.
const CHANNEL: u32 = 15;

struct Socket(SOCKET);
impl Drop for Socket {
    fn drop(&mut self) {
        unsafe { closesocket(self.0) };
    }
}

/// Level of the emptier side and whether they charge, or why not. Takes a few seconds at most.
pub fn read(address: u64) -> Result<(u8, bool), String> {
    static START: Once = Once::new();
    START.call_once(|| unsafe {
        WSAStartup(0x0202, &mut WSADATA::default());
    });
    talk(address, SERVICE, 0).or_else(|a| talk(address, GUID::zeroed(), CHANNEL).map_err(|b| format!("{a}; channel {CHANNEL}: {b}")))
}

fn fail(what: &str) -> String {
    format!("{what} {}", unsafe { WSAGetLastError() }.0)
}

fn ready(s: &Socket, what: WSAPOLL_EVENT_FLAGS, until: Instant) -> bool {
    let left = until.saturating_duration_since(Instant::now()).as_millis() as i32;
    let mut p = WSAPOLLFD { fd: s.0, events: what, revents: WSAPOLL_EVENT_FLAGS(0) };
    unsafe { WSAPoll(&mut p, 1, left) > 0 && p.revents.0 & what.0 != 0 }
}

fn talk(address: u64, service: GUID, port: u32) -> Result<(u8, bool), String> {
    unsafe {
        let s = Socket(socket(AF_BTH as i32, SOCK_STREAM, BTHPROTO_RFCOMM as i32).map_err(|e| e.to_string())?);
        let mut on = 1u32;
        ioctlsocket(s.0, FIONBIO, &mut on); // So that nothing below can hang.
        let to = SOCKADDR_BTH { addressFamily: AF_BTH, btAddr: address, serviceClassId: service, port };
        if connect(s.0, &to as *const _ as *const SOCKADDR, std::mem::size_of::<SOCKADDR_BTH>() as i32) != 0 && WSAGetLastError() != WSAEWOULDBLOCK {
            return Err(fail("connect"));
        }
        if !ready(&s, POLLWRNORM, Instant::now() + Duration::from_secs(4)) {
            return Err("no connection".into());
        }
        if send(s.0, &ask(), SEND_RECV_FLAGS(0)) <= 0 {
            return Err(fail("send"));
        }
        let end = Instant::now() + Duration::from_secs(2);
        let (mut all, mut b) = (Vec::new(), [0u8; 512]);
        while all.len() < 4096 && ready(&s, POLLRDNORM, end) {
            let n = recv(s.0, &mut b, SEND_RECV_FLAGS(0));
            if n <= 0 {
                break;
            }
            all.extend_from_slice(&b[..n as usize]);
            if let Some(r) = answer(&all) {
                return Ok(r);
            }
        }
        Err(format!("no level in {} bytes", all.len()))
    }
}
