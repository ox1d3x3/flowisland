//! A job in Windows' Task Scheduler that starts the island at sign-in, and two for the copy in Program Files. That folder is closed to
//! ordinary programs, as it should be, so new versions are put there by Windows' own account.
//!
//! Anyone who uses this PC may start the jobs, but can't tell them anything: the command is fixed,
//! and the program it names lies where only an administrator can change it.
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::{Result, BSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;

/// Fetches, checks and puts in place a new version.
pub const UPDATE: Job = Job { name: "FlowIsland update", word: "--task-update", about: "Keeps FlowIsland up to date. Runs only when FlowIsland asks for it." };
/// Goes back to the version before. Run by that version, as the new one doesn't start.
pub const UNDO: Job = Job { name: "FlowIsland undo", word: "--task-undo", about: "Brings back the FlowIsland before, should a new version not start." };

/// The job that starts the island when this user signs in. Everyone has their own.
fn sign_in() -> (String, String) {
    use windows::Win32::Security::Authentication::Identity::{GetUserNameExW, NameSamCompatible};
    let mut b = [0u16; 256];
    let mut n = b.len() as u32;
    unsafe { GetUserNameExW(NameSamCompatible, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n) };
    let who = String::from_utf16_lossy(&b[..(n as usize).min(b.len())]);
    (format!("FlowIsland start ({})", who.rsplit('\\').next().unwrap_or("")), who)
}

/// Sets that job up, unless it is there and right. Needs no administrator: it is only for the
/// user's own account, and with the user's own rights.
pub fn at_sign_in(exe: &Path) -> Result<()> {
    let (name, who) = sign_in();
    let (exe, who) = (plain(&exe.to_string_lossy()), plain(&who));
    let xml = format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>Ox1d3x3</Author><Description>Starts FlowIsland when you sign in. Switch it off in FlowIsland under Settings, General, or in Task Manager.</Description></RegistrationInfo>
<Triggers><LogonTrigger><UserId>{who}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="a"><UserId>{who}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
<Actions Context="a"><Exec><Command>"{exe}"</Command><Arguments>{}</Arguments></Exec></Actions>
</Task>"#,
        super::shell::SIGN_IN
    );
    let no = VARIANT::default();
    unsafe {
        let root = root()?;
        let has = root.GetTask(&BSTR::from(name.as_str())).and_then(|t| t.Xml()).map_or(String::new(), |x| String::from_utf16_lossy(&x));
        if !has.contains(&format!("<Command>\"{exe}\"</Command>")) || !has.contains(super::shell::SIGN_IN) {
            root.RegisterTask(&BSTR::from(name), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &no, &no, TASK_LOGON_INTERACTIVE_TOKEN, &no)?;
        }
    }
    Ok(())
}

pub fn sign_in_gone() {
    let _ = root().and_then(|r| unsafe { r.DeleteTask(&BSTR::from(sign_in().0), 0) });
}

fn plain(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;")
}

pub struct Job {
    name: &'static str,
    pub word: &'static str,
    about: &'static str,
}

fn root() -> Result<ITaskFolder> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let no = VARIANT::default();
        s.Connect(&no, &no, &no, &no)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}

impl Job {
    /// Windows' own account runs it, administrators may change it, others only start it.
    pub fn add(&self, exe: &Path) -> Result<()> {
        let exe = plain(&exe.to_string_lossy());
        let xml = format!(
            r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>Ox1d3x3</Author><Description>{}</Description></RegistrationInfo>
<Principals><Principal id="a"><UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT15M</ExecutionTimeLimit></Settings>
<Actions Context="a"><Exec><Command>"{exe}"</Command><Arguments>{}</Arguments></Exec></Actions>
</Task>"#,
            self.about, self.word
        );
        let no = VARIANT::default();
        let who = VARIANT::from(BSTR::from("D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;GRGX;;;IU)"));
        unsafe { root()?.RegisterTask(&BSTR::from(self.name), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &no, &no, TASK_LOGON_SERVICE_ACCOUNT, &who)? };
        Ok(())
    }

    pub fn delete(&self) {
        let _ = root().and_then(|r| unsafe { r.DeleteTask(&BSTR::from(self.name), 0) });
    }

    /// Starts it and waits until it is done, `secs` at most.
    pub fn run(&self, secs: u64) -> Result<()> {
        unsafe {
            let t = root()?.GetTask(&BSTR::from(self.name))?;
            t.Run(&VARIANT::default())?;
            let begin = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(300));
                let s = t.State()?;
                if s != TASK_STATE_RUNNING && s != TASK_STATE_QUEUED || begin.elapsed() > Duration::from_secs(secs) {
                    return Ok(());
                }
            }
        }
    }

    pub fn there(&self) -> bool {
        root().is_ok_and(|r| unsafe { r.GetTask(&BSTR::from(self.name)) }.is_ok())
    }
}
