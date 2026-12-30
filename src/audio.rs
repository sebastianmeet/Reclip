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
    pending: Vec<(i64, Vec<i16>)>,
    target: Option<u32>,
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
    #[cfg(test)]
    pub fn snapshot(&self) -> Vec<Chunk> {
        self.since(0)
    }
    pub fn since(&self, time: i64) -> Vec<Chunk> {
        // Retain the chunk straddling the first video sample.
        let first = self
            .queue
            .partition_point(|v| v.start < to_samples(time))
            .saturating_sub(1);
        let mut result: Vec<_> = self.queue.range(first..).cloned().collect();
        // Include the last partial verification interval even on a quick save.
        if !self.pending.is_empty() && crate::process_audio::discord().ok() == Some(self.target) {
            result.extend(self.pending.iter().map(|(start, data)| Chunk {
                start: *start,
                data: Packet::Ram(data.as_slice().into()),
            }));
        }
        result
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
                            .as_chunks_mut::<2>()
                            .0
                            .iter_mut()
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
pub fn capture(
    mic: bool,
    seconds: u32,
    track: Audio,
    stop: Arc<AtomicBool>,
    filter: bool,
) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let _com = Init;
        if filter && !mic {
            while !stop.load(Ordering::Relaxed) {
                let target = crate::process_audio::discord()?;
                let client =
                    crate::process_audio::exclude(target.unwrap_or_else(std::process::id))?;
                track.lock().unwrap().target = target;
                let result = stream(client, false, seconds, &track, &stop, Some(target));
                track.lock().unwrap().pending.clear();
                result?;
            }
            return Ok(());
        }
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoint = devices.GetDefaultAudioEndpoint(
            if mic { eCapture } else { eRender },
            if mic { eConsole } else { eMultimedia },
        )?;
        let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
        stream(client, mic, seconds, &track, &stop, None)
    }
}

fn stream(
    client: IAudioClient,
    mic: bool,
    seconds: u32,
    track: &Audio,
    stop: &AtomicBool,
    monitor: Option<Option<u32>>,
) -> Result<()> {
    unsafe {
        let event = Event(CreateEventW(None, false, false, None)?);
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
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            flags,
            if monitor.is_some() { 200_000 } else { 0 },
            0,
            &fmt,
            None,
        )?;
        client.SetEventHandle(event.0)?;
        let input: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut checked = std::time::Instant::now();
        while !stop.load(Ordering::Relaxed) {
            let _ = WaitForSingleObject(event.0, 150);
            if let Some(target) = monitor {
                if checked.elapsed() >= std::time::Duration::from_millis(400) {
                    // Validate the process tree before publishing this interval.
                    // Discard it if Discord started or restarted in the meantime.
                    if crate::process_audio::discord()? != target {
                        break;
                    }
                    let mut dest = track.lock().unwrap();
                    let mut pending = std::mem::take(&mut dest.pending);
                    for (time, data) in pending.drain(..) {
                        dest.push(time, &data, channels as usize, seconds);
                    }
                    dest.pending = pending;
                    checked = std::time::Instant::now();
                }
            }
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
                    if monitor.is_some() {
                        track.lock().unwrap().pending.push((time, data.to_vec()));
                    } else {
                        track
                            .lock()
                            .unwrap()
                            .push(time, data, channels as usize, seconds);
                    }
                }
                input.ReleaseBuffer(frames)?;
            }
        }
        client.Stop()?;
    }
    Ok(())
}

#[test]
#[ignore]
fn discord_probe() {
    use std::time::Duration;
    let target = crate::process_audio::discord().unwrap();
    println!("Desktop Discord: {target:?}");
    assert!(target.is_some(), "Start desktop Discord for this test");
    let track = Audio::default();
    let excluded = Audio::default();
    let stop = Arc::new(AtomicBool::new(false));
    let reference = {
        let track = excluded.clone();
        let stop = stop.clone();
        std::thread::spawn(move || unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let _com = Init;
            let client = crate::process_audio::exclude(std::process::id()).unwrap();
            stream(client, false, 15, &track, &stop, None).unwrap();
        })
    };
    let worker = {
        let track = track.clone();
        let stop = stop.clone();
        std::thread::spawn(move || capture(false, 15, track, stop, true))
    };
    std::thread::sleep(Duration::from_millis(800));
    let start = clock();
    let sound = crate::draw::wide(
        &std::env::current_dir()
            .unwrap()
            .join("assets/saved.wav")
            .to_string_lossy(),
    );
    unsafe {
        use windows_sys::Win32::Media::Audio::*;
        assert_ne!(
            PlaySoundW(
                sound.as_ptr(),
                ptr::null_mut(),
                SND_FILENAME | SND_NODEFAULT
            ),
            0
        );
    }
    std::thread::sleep(Duration::from_millis(950));
    stop.store(true, Ordering::Relaxed);
    worker.join().unwrap().unwrap();
    reference.join().unwrap();
    let mut data = vec![];
    write_mix(
        &mut data,
        start,
        60,
        60,
        &track.lock().unwrap().snapshot(),
        &[],
    )
    .unwrap();
    let peak = data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
        .max()
        .unwrap();
    println!("Filtered stream test peak: {peak}");
    assert!(peak > 5);
    let mut control = vec![];
    write_mix(
        &mut control,
        start,
        60,
        60,
        &excluded.lock().unwrap().snapshot(),
        &[],
    )
    .unwrap();
    // Detect the two short test tones, even if other apps are playing.
    fn level(bytes: &[u8]) -> f64 {
        let mut total = 0.;
        for freq in [630., 945.] {
            for chunk in bytes.chunks(4800 * 4) {
                let mut re = 0.;
                let mut im = 0.;
                for (i, p) in chunk.as_chunks::<4>().0.iter().enumerate() {
                    let v = i16::from_le_bytes([p[0], p[1]]) as f64;
                    let (sin, cos) = (std::f64::consts::TAU * freq * i as f64 / 48000.).sin_cos();
                    re += v * cos;
                    im += v * sin;
                }
                total += re.hypot(im) / 4800.;
            }
        }
        total
    }
    let (a, b) = (level(&data), level(&control));
    println!("Test tones: allowed {a:.1}, excluded {b:.1}");
    assert!(a > 100. && b < a * 0.25);
}
