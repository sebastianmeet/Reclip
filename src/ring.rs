use crate::audio::{clock, SECOND};
use crate::storage::{Packet, Store};
use memchr::memmem;
use std::{collections::VecDeque, sync::Arc};

pub struct Video {
    pub frames: Vec<Packet<u8>>,
    pub skip: usize,
    pub start: i64,
    pub fps: u32,
}
impl Video {
    pub fn length(&self) -> usize {
        self.frames.len() - self.skip
    }
}
pub struct Ring {
    frames: VecDeque<Packet<u8>>,
    pub store: Option<Store<u8>>,
    keys: VecDeque<u64>,
    native_clock: bool,
    fps: u32,
    max: u64,
    max_bytes: usize,
    pub count: u64,
    origin: i64,
    pub bytes: usize,
}
impl Ring {
    pub fn new(seconds: u32, fps: u32, mbps: u32) -> Self {
        // Peak-constrained VBR may use 1.25x the target rate. Include one
        // delayed GOP plus headroom, with a 512 MiB floor for short buffers.
        let rate = mbps.max(1) as usize * 156_250;
        let max_bytes = (seconds as usize)
            .saturating_mul(rate)
            .saturating_add(rate.saturating_mul(5))
            .saturating_add(64 * 1024 * 1024)
            .max(512 * 1024 * 1024);
        Self {
            frames: VecDeque::with_capacity(((seconds + 2) * fps) as usize),
            store: None,
            keys: VecDeque::new(),
            native_clock: false,
            fps,
            max: (seconds * fps) as u64,
            max_bytes,
            count: 0,
            origin: i64::MAX,
            bytes: 0,
        }
    }
    #[cfg(test)]
    pub fn memory_limit(&self) -> usize {
        self.max_bytes
    }
    pub fn seconds(&self) -> f64 {
        self.frames.len().min(self.max as usize) as f64 / self.fps as f64
    }
    pub fn set_origin(&mut self, time: i64) {
        if self.count == 0 {
            self.origin = time;
            self.native_clock = true;
        }
    }
    pub fn push(&mut self, frame: &[u8]) -> Result<(), &'static str> {
        let mut sps = false;
        let mut idr = false;
        for n in memmem::find_iter(frame, &[0, 0, 1]) {
            match frame.get(n + 3).map(|b| b & 31) {
                Some(7) => sps = true,
                Some(5) => {
                    idr = true;
                    break;
                }
                Some(1) => break,
                _ => {}
            }
        }
        if idr && sps {
            self.keys.push_back(self.count);
        }
        if self
            .keys
            .back()
            .is_none_or(|key| self.count - key > 4 * self.fps as u64)
        {
            return Err("Lipsesc cadre cheie H.264 independente.");
        }
        if !self.native_clock {
            self.origin = self
                .origin
                .min(clock() - (self.count + 1) as i64 * SECOND / self.fps as i64);
        }
        self.bytes += frame.len();
        self.frames.push_back(match &mut self.store {
            Some(s) => s.put(frame),
            None => Packet::Ram(Arc::from(frame)),
        });
        self.count += 1;
        while self.keys.len() >= 2 && self.keys[1] + self.max <= self.count {
            let old = self.keys.pop_front().unwrap();
            for _ in old..self.keys[0] {
                let frame = self.frames.pop_front().unwrap();
                self.bytes -= frame.len();
            }
        }
        if self.bytes > self.max_bytes {
            return Err("Codificatorul a depășit limita de memorie.");
        }
        Ok(())
    }
    pub fn snapshot(&self) -> Option<Video> {
        if self.seconds() < 0.3 {
            return None;
        }
        let from = self.count.saturating_sub(self.max);
        Some(Video {
            frames: self.frames.iter().cloned().collect(),
            skip: (from - self.keys[0]) as usize,
            start: self.origin + from as i64 * SECOND / self.fps as i64,
            fps: self.fps,
        })
    }
}

// FFmpeg fallback inserts access unit delimiters. The native MFT already
// returns one compressed frame per sample and does not use this parser.
#[derive(Default)]
pub struct AnnexB {
    buffer: Vec<u8>,
    scan: usize,
}
impl AnnexB {
    pub fn feed(
        &mut self,
        part: &[u8],
        mut send: impl FnMut(&[u8]) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        self.buffer.extend_from_slice(part);
        let mut start = 0;
        for index in memmem::find_iter(&self.buffer[self.scan..], &[0, 0, 0, 1, 9]) {
            let end = self.scan + index;
            if end > start {
                send(&self.buffer[start..end])?;
            }
            start = end;
        }
        if start != 0 {
            self.buffer.drain(..start);
        }
        self.scan = self.buffer.len().saturating_sub(4);
        if self.buffer.len() > 16 * 1024 * 1024 {
            return Err("Flux H.264 invalid.");
        }
        Ok(())
    }
}
