use crate::storage::{Packet, Reader, Store};
use std::{
    collections::VecDeque,
    ptr, slice,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
};
use windows::{
    core::Result,
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        Media::Audio::*,
        System::{Com::*, Threading::*},
    },
};
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

const RATE: i64 = 48000;
pub const SECOND: i64 = 10_000_000;
pub fn clock() -> i64 {
    static FREQ: OnceLock<i64> = OnceLock::new();
    unsafe {
        let freq = *FREQ.get_or_init(|| {
            let mut n = 0;
            QueryPerformanceFrequency(&mut n);
            n
        });
        let mut t = 0;
        QueryPerformanceCounter(&mut t);
        (t / freq) * SECOND + (t % freq) * SECOND / freq
    }
}
fn to_samples(t: i64) -> i64 {
    (t / SECOND) * RATE + (t % SECOND) * RATE / SECOND
}

#[derive(Clone)]
pub struct Chunk {
    pub start: i64,
    pub data: Packet<i16>,
}
#[derive(Default)]
pub struct Track {
    pub store: Option<Store<i16>>,
    queue: VecDeque<Chunk>,
    next: i64,
}
pub type Audio = Arc<Mutex<Track>>;
impl Track {
    fn push(&mut self, start: i64, data: &[i16], channels: usize, seconds: u32) {
        let start = if (self.next - start).abs() < 96 {
            self.next
        } else {
            start
        };
        self.next = start + (data.len() / channels) as i64;
        while self
            .queue
            .front()
            .is_some_and(|p| p.start < start - (seconds as i64 + 3) * RATE)
        {
            self.queue.pop_front();
        }
        self.queue.push_back(Chunk {
            start,
            data: match &mut self.store {
                Some(s) => s.put(data),
                None => Packet::Ram(data.into()),
            },
        });
    }
    pub fn snapshot(&self) -> Vec<Chunk> {
        self.queue.iter().cloned().collect()
    }
}

/// Mix a bounded block at a time while FFmpeg consumes it. Keeping the input
/// as Arc snapshots lets WASAPI continue recording into its own tracks.
pub fn write_mix(
    mut writer: impl std::io::Write,
    start: i64,
    frames: u64,
    fps: u32,
    system: &[Chunk],
    mic: &[Chunk],
) -> std::io::Result<()> {
    let origin = to_samples(start);
    let len = (frames * RATE as u64 / fps as u64) as usize;
    const BLOCK: usize = 8192;
    let mut block = [0i16; BLOCK * 2];
    let mut tracks = [
        (system, 2usize, Reader::default()),
        (mic, 1usize, Reader::default()),
    ];
    for offset in (0..len).step_by(BLOCK) {
        let count = BLOCK.min(len - offset);
        let pcm = &mut block[..count * 2];
        pcm.fill(0);
        for (chunks, channels, reader) in &mut tracks {
            let channels = *channels;
            while let Some(p) = chunks.first() {
                let pos = p.start - origin - offset as i64;
                if pos >= count as i64 {
                    break;
                }
                let samples = p.data.len() / channels;
                let src = (-pos).max(0) as usize;
                let dst = pos.max(0) as usize;
                let n = samples.saturating_sub(src).min(count - dst);
                if n > 0 {
                    let samples = reader.read(&p.data)?;
                    if channels == 2 {
                        pcm[dst * 2..(dst + n) * 2]
                            .copy_from_slice(&samples[src * 2..(src + n) * 2]);
                    } else {
                        for (pair, &sample) in pcm[dst * 2..(dst + n) * 2]
                            .chunks_exact_mut(2)
                            .zip(&samples[src..src + n])
                        {
                            pair[0] = pair[0].saturating_add(sample);
                            pair[1] = pair[1].saturating_add(sample);
                        }
                    }
                }
                if src + n < samples {
                    break;
                }
                *chunks = &chunks[1..];
            }
        }
        // Every i16 is initialized and Windows x64 is little endian (s16le).
        let bytes =
            unsafe { slice::from_raw_parts(pcm.as_ptr().cast::<u8>(), std::mem::size_of_val(pcm)) };
        writer.write_all(bytes)?;
    }
    Ok(())
}

struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
struct Init;
impl Drop for Init {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

// WASAPI event callbacks are clocked by the device, including on silent endpoints.
pub fn capture(mic: bool, seconds: u32, track: Audio, stop: Arc<AtomicBool>) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let _com = Init;
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoint = devices.GetDefaultAudioEndpoint(
            if mic { eCapture } else { eRender },
            if mic { eConsole } else { eMultimedia },
        )?;
        let event = Event(CreateEventW(None, false, false, None)?);
        let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
        let channels = if mic { 1u16 } else { 2 };
        let fmt = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: channels,
            nSamplesPerSec: RATE as u32,
            nAvgBytesPerSec: RATE as u32 * 2 * channels as u32,
            nBlockAlign: channels * 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
            | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 0, 0, &fmt, None)?;
        client.SetEventHandle(event.0)?;
        let input: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        while !stop.load(Ordering::Relaxed) {
            let _ = WaitForSingleObject(event.0, 150);
            while input.GetNextPacketSize()? > 0 {
                let (mut p, mut frames, mut flags, mut stamp) = (ptr::null_mut(), 0, 0, 0);
                input.GetBuffer(&mut p, &mut frames, &mut flags, None, Some(&mut stamp))?;
                if !p.is_null() && flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 {
                    let data =
                        slice::from_raw_parts(p.cast::<i16>(), frames as usize * channels as usize);
                    let time =
                        if stamp > 0 && flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 == 0 {
                            to_samples(stamp as i64)
                        } else {
                            to_samples(clock()) - frames as i64
                        };
                    track
                        .lock()
                        .unwrap()
                        .push(time, data, channels as usize, seconds);
                }
                input.ReleaseBuffer(frames)?;
            }
        }
        client.Stop()?;
    }
    Ok(())
}
