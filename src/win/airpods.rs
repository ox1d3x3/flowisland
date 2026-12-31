//! Listens for the levels that AirPods and Beats earbuds announce. Only listens, and only while the
//! user's own are connected.
use crate::core::headset::apple::{announcement, levels, remember, Heard, COMPANY};
use crate::core::headset::Powers;
use std::sync::{Mutex, MutexGuard};
use windows::core::Result;
use windows::Devices::Bluetooth::Advertisement::*;
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::DataReader;

static HEARD: Mutex<Vec<Heard>> = Mutex::new(Vec::new());

fn heard() -> MutexGuard<'static, Vec<Heard>> {
    HEARD.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
pub struct Ears(Option<BluetoothLEAdvertisementWatcher>);

impl Ears {
    /// Call regularly. Windows stops the listening when Bluetooth is switched off.
    pub fn listen(&mut self, on: bool) {
        if !on {
            if let Some(w) = self.0.take() {
                let _ = w.Stop();
                heard().clear();
            }
            return;
        }
        let running = self.0.as_ref().and_then(|w| w.Status().ok()).is_some_and(|s| matches!(s, BluetoothLEAdvertisementWatcherStatus::Started | BluetoothLEAdvertisementWatcherStatus::Stopping));
        if !running {
            let old = self.0.is_some();
            self.0 = begin().map_err(|e| if !old { super::log(&format!("can't listen for AirPods: {e}")) }).ok().or(self.0.take());
        }
    }

    pub fn levels(&self, product: u16) -> Option<Powers> {
        levels(&heard(), product, super::now())
    }
}

fn begin() -> Result<BluetoothLEAdvertisementWatcher> {
    let w = BluetoothLEAdvertisementWatcher::new()?;
    w.SetScanningMode(BluetoothLEScanningMode::Passive)?;
    w.Received(&TypedEventHandler::<BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementReceivedEventArgs>::new(|_, a| {
        if let Ok(a) = a.ok() {
            let _ = take(a);
        }
        Ok(())
    }))?;
    w.Start()?;
    Ok(w)
}

fn take(a: &BluetoothLEAdvertisementReceivedEventArgs) -> Result<()> {
    for m in a.Advertisement()?.GetManufacturerDataByCompanyId(COMPANY)? {
        let r = DataReader::FromBuffer(&m.Data()?)?;
        let mut b = vec![0u8; r.UnconsumedBufferLength()? as usize];
        r.ReadBytes(&mut b)?;
        if let Some((model, power)) = announcement(&b) {
            remember(&mut heard(), Heard { from: a.BluetoothAddress()?, model, signal: a.RawSignalStrengthInDBm()?, at: super::now(), power });
        }
    }
    Ok(())
}
