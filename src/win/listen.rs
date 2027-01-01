//! Hears what the PC plays, for the music bars. It is open only while they are on screen, and what it
//! hears is turned into four numbers at once. Nothing is kept.
use crate::core::bands::{Bands, COUNT};
use std::time::Instant;
use windows::core::Result;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoTaskMemFree, CLSCTX_ALL};

/// In units of 100 ns. Longer than the island ever takes to look again.
const HOLD: i64 = 1_000_000;
/// WAVE_FORMAT_IEEE_FLOAT and WAVE_FORMAT_EXTENSIBLE.
const FLOAT: u16 = 3;
const EXTENDED: u16 = 0xfffe;

pub struct Listener {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    bands: Bands,
    last: Instant,
    /// When sound arrived last.
    heard: Instant,
}

impl Listener {
    pub unsafe fn open(dev: &IMMDevice) -> Result<Listener> {
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
        // Windows mixes everything in 32-bit floats, so this is what is there already: no conversion.
        let format = client.GetMixFormat()?;
        let f = std::ptr::read_unaligned(format);
        let (tag, bits, channels, rate) = (f.wFormatTag, f.wBitsPerSample, f.nChannels, f.nSamplesPerSec);
        let ready = if bits == 32 && (tag == FLOAT || tag == EXTENDED) && channels > 0 && rate >= 8000 {
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, HOLD, 0, format, None)
        } else {
            Err(AUDCLNT_E_UNSUPPORTED_FORMAT.into())
        };
        CoTaskMemFree(Some(format as _));
        ready?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let now = Instant::now();
        Ok(Listener { client, capture, channels: channels as usize, bands: Bands::new(rate), last: now, heard: now })
    }

    /// Where the bars are now, from what was played since the last time.
    pub unsafe fn bars(&mut self) -> Result<[f32; COUNT]> {
        // Bounded, so that a driver that always has more can't hold us here.
        for _ in 0..64 {
            if self.capture.GetNextPacketSize()? == 0 {
                break;
            }
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            if !data.is_null() && frames > 0 && flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 {
                self.bands.hear(std::slice::from_raw_parts(data as *const f32, frames as usize * self.channels), self.channels);
                self.heard = Instant::now();
            }
            self.capture.ReleaseBuffer(frames)?;
        }
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.5);
        self.last = now;
        Ok(self.bands.step(dt))
    }

    /// Seconds without any sound.
    pub fn silence(&self) -> f32 {
        self.heard.elapsed().as_secs_f32()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        unsafe { let _ = self.client.Stop(); }
    }
}
