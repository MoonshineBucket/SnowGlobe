//! Windows Multimedia stereo PCM. This application never changes the system volume.
use crate::score::{FRAMES, RATE};
use std::mem::{self, size_of};
#[repr(C)]
struct WaveFmt {
    tag: u16,
    channels: u16,
    rate: u32,
    avg: u32,
    align: u16,
    bits: u16,
    extra: u16,
}
#[repr(C)]
struct Header {
    data: *mut i8,
    length: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: usize,
    reserved: usize,
}
#[link(name = "winmm")]
extern "system" {
    fn waveOutOpen(
        h: *mut usize,
        device: u32,
        format: *const WaveFmt,
        cb: usize,
        user: usize,
        flags: u32,
    ) -> u32;
    fn waveOutPrepareHeader(h: usize, p: *mut Header, size: u32) -> u32;
    fn waveOutWrite(h: usize, p: *mut Header, size: u32) -> u32;
    fn waveOutUnprepareHeader(h: usize, p: *mut Header, size: u32) -> u32;
    fn waveOutReset(h: usize) -> u32;
    fn waveOutClose(h: usize) -> u32;
}
struct Queue {
    hdr: Box<Header>,
    _samples: Vec<i16>,
}
pub struct Audio {
    dev: usize,
    source: Vec<i16>,
    queued: Option<Queue>,
}
impl Audio {
    pub fn new(source: Vec<i16>) -> Self {
        let fmt = WaveFmt {
            tag: 1,
            channels: 2,
            rate: RATE as u32,
            avg: (RATE * 4) as u32,
            align: 4,
            bits: 16,
            extra: 0,
        };
        let mut dev = 0;
        if unsafe { waveOutOpen(&mut dev, u32::MAX, &fmt, 0, 0, 0) } != 0 {
            dev = 0;
        }
        Self {
            dev,
            source,
            queued: None,
        }
    }
    pub fn available(&self) -> bool {
        self.dev != 0
    }
    pub fn stop(&mut self) -> bool {
        if let Some(q) = self.queued.as_mut() {
            unsafe {
                if waveOutReset(self.dev) != 0 {
                    return false;
                }
                if waveOutUnprepareHeader(self.dev, &mut *q.hdr, size_of::<Header>() as u32) != 0 {
                    return false;
                }
            }
        }
        self.queued = None;
        true
    }
    pub fn play_from(&mut self, seconds: f64, silent: bool) -> bool {
        if self.dev == 0 || !self.stop() {
            return false;
        }
        let offset = ((seconds.rem_euclid(24.) * RATE as f64) as usize % FRAMES) * 2;
        let mut samples = Vec::with_capacity(FRAMES * 2);
        if silent {
            samples.resize(FRAMES * 2, 0);
        } else {
            samples.extend_from_slice(&self.source[offset..]);
            samples.extend_from_slice(&self.source[..offset]);
        }
        let mut hdr = Box::new(Header {
            data: samples.as_mut_ptr() as *mut i8,
            length: (samples.len() * 2) as u32,
            recorded: 0,
            user: 0,
            flags: 4 | 8,
            loops: u32::MAX,
            next: 0,
            reserved: 0,
        });
        let sz = size_of::<Header>() as u32;
        unsafe {
            if waveOutPrepareHeader(self.dev, &mut *hdr, sz) != 0 {
                return false;
            }
            self.queued = Some(Queue {
                hdr,
                _samples: samples,
            });
            let h = &mut *self.queued.as_mut().unwrap().hdr as *mut Header;
            if waveOutWrite(self.dev, h, sz) != 0 {
                self.stop();
                return false;
            }
        }
        true
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        if self.dev != 0 {
            if !self.stop() {
                if let Some(active) = self.queued.take() {
                    mem::forget(active);
                }
                return;
            }
            unsafe {
                waveOutClose(self.dev);
            }
        }
    }
}
