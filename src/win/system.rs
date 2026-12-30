//! Volume changes and battery state.
use super::{Msg, Ui};
use std::time::Duration;
use windows::core::{implement, Result};
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

#[implement(IAudioEndpointVolumeCallback)]
struct OnVolume(Ui);

impl IAudioEndpointVolumeCallback_Impl for OnVolume_Impl {
    fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { d.as_ref() } {
            self.0.send(Msg::Volume { level: d.fMasterVolume, muted: d.bMuted.as_bool() });
        }
        Ok(())
    }
}

pub fn start_volume(ui: Ui) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
        let cb: IAudioEndpointVolumeCallback = OnVolume(ui).into();
        let mut cur: Option<(String, IAudioEndpointVolume)> = None;
        loop {
            // The default device changes when headphones connect.
            if let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                let id = dev.GetId().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default();
                if cur.as_ref().is_none_or(|c| c.0 != id) {
                    if let Some((_, v)) = cur.take() {
                        let _ = v.UnregisterControlChangeNotify(&cb);
                    }
                    if let Ok(v) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        if v.RegisterControlChangeNotify(&cb).is_ok() {
                            cur = Some((id, v));
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(4));
        }
    });
}

/// Percent and whether it is plugged in. None on desktops.
pub fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}
