use crate::{
    audio::{write_mix, Chunk},
    config::Settings,
    draw::wide,
    ring::Video,
};
use std::{
    fs,
    io::{self, BufWriter, Read, Seek, SeekFrom, Write},
    os::windows::{
        io::{AsRawHandle, FromRawHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_OUTBOUND},
    System::{Pipes::*, SystemInformation::GetLocalTime},
};

pub fn engine() -> Command {
    let local = std::env::current_exe()
        .unwrap()
        .with_file_name("tools")
        .join("ffmpeg.exe");
    #[cfg(test)]
    let local = if local.exists() {
        local
    } else {
        PathBuf::from("ffmpeg.exe")
    };
    let mut exe = Command::new(local);
    exe.creation_flags(0x08000000 | 0x00004000)
        .args(["-nostdin", "-hide_banner", "-loglevel", "error"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    exe
}
pub fn stamp() -> String {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe {
        GetLocalTime(&mut t);
    }
    format!(
        "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
// FFmpeg takes the H.264 stream over stdin and PCM over a second, local pipe.
// Connect before writing so a failed launch cannot leave a blocked writer.
struct AudioPipe {
    file: fs::File,
    name: String,
}
impl AudioPipe {
    fn new(id: &str) -> io::Result<Self> {
        let name = format!(r"\\.\pipe\Reclip-{}-{id}", std::process::id());
        unsafe {
            let h = CreateNamedPipeW(
                wide(&name).as_ptr(),
                PIPE_ACCESS_OUTBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                262144,
                0,
                0,
                std::ptr::null(),
            );
            if h == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                file: fs::File::from_raw_handle(h),
                name,
            })
        }
    }
    fn connect(&self, child: &mut Child) -> io::Result<()> {
        let handle = self.file.as_raw_handle();
        let start = Instant::now();
        unsafe {
            while ConnectNamedPipe(handle, std::ptr::null_mut()) == 0 {
                match GetLastError() {
                    ERROR_PIPE_CONNECTED => break,
                    ERROR_PIPE_LISTENING
                        if start.elapsed() < Duration::from_secs(10)
                            && child.try_wait()?.is_none() =>
                    {
                        thread::sleep(Duration::from_millis(5))
                    }
                    _ => return Err(io::Error::other("Nu am putut conecta fluxul audio.")),
                }
            }
            let mut pid = 0;
            if GetNamedPipeClientProcessId(handle, &mut pid) == 0 || pid != child.id() {
                return Err(io::Error::other("Destinatar audio necunoscut."));
            }
            if SetNamedPipeHandleState(handle, &PIPE_WAIT, std::ptr::null(), std::ptr::null()) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
}
pub struct Replay {
    pub video: Video,
    pub system: Vec<Chunk>,
    pub mic: Vec<Chunk>,
}
pub fn save(s: &Settings, clip: Replay) -> io::Result<PathBuf> {
    fs::create_dir_all(&s.folder)?;
    let id = stamp();
    let target = s.folder.join(format!("Reclip_{id}.mp4"));
    let temp = Temp(target.with_extension("mp4.part"));
    let v = clip.video;
    let mut cmd = engine();
    let audio = if s.sound || s.mic {
        let pcm = AudioPipe::new(&id)?;
        cmd.args(["-f", "s16le", "-ar", "48000", "-ac", "2", "-i"])
            .arg(&pcm.name);
        Some(pcm)
    } else {
        None
    };
    cmd.args(["-r", &v.fps.to_string(), "-f", "h264", "-i", "pipe:0"]);
    if audio.is_some() {
        cmd.args([
            "-map", "1:v:0", "-map", "0:a:0", "-c:a", "aac", "-b:a", "192k",
        ]);
    }
    // The negative timestamps keep a decodable GOP before the exact visible start.
    let bsf = format!(
        "setts=pts=(N-{0})/({1}*TB_OUT):dts=(N-{0})/({1}*TB_OUT):duration=1/({1}*TB_OUT)",
        v.skip, v.fps
    );
    // Reserve the movie index up front. This avoids moving the entire video
    // on disk in a second +faststart pass while the game is running.
    let audio_packets = if s.sound || s.mic {
        (v.length() * 48000).div_ceil(v.fps as usize * 1024) + 2
    } else {
        0
    };
    let index_size = 4096 + 40 * (v.frames.len() + audio_packets);
    let mut p = cmd
        .args([
            "-c:v",
            "copy",
            "-bsf:v",
            &bsf,
            "-avoid_negative_ts",
            "disabled",
            "-moov_size",
            &index_size.to_string(),
            "-f",
            "mp4",
            "-n",
        ])
        .arg(&temp.0)
        .stdin(Stdio::piped())
        .spawn()?;
    if let Some(pcm) = &audio {
        if let Err(e) = pcm.connect(&mut p) {
            let _ = p.kill();
            let _ = p.wait();
            return Err(e);
        }
    }
    let write = thread::scope(|scope| -> io::Result<()> {
        let audio = audio.map(|pcm| {
            scope.spawn(|| {
                write_mix(
                    pcm.file,
                    v.start,
                    v.length() as u64,
                    v.fps,
                    &clip.system,
                    &clip.mic,
                )
            })
        });
        let mut pipe = BufWriter::with_capacity(131072, p.stdin.take().unwrap());
        let mut reader = crate::storage::Reader::default();
        for packet in &v.frames {
            pipe.write_all(reader.read(packet)?)?;
        }
        pipe.flush()?;
        drop(pipe);
        if let Some(audio) = audio {
            audio
                .join()
                .map_err(|_| io::Error::other("Eroare la mixaj."))??;
        }
        Ok(())
    });
    let status = p.wait()?;
    write?;
    if !status.success() {
        return Err(io::Error::other(
            "Export MP4 eșuat. Verifică spațiul liber.",
        ));
    }
    fs::rename(&temp.0, &target)?;
    Ok(target)
}
#[cfg(test)]
pub fn trim(path: &Path, from: f64, to: f64) -> io::Result<PathBuf> {
    export(path, from, to, 0)
}

pub fn trim_for_upload(
    path: &Path,
    from: f64,
    to: f64,
    cancel: &AtomicBool,
) -> Result<PathBuf, &'static str> {
    export_inner(path, from, to, 0, Some(cancel)).map_err(|_| {
        if cancel.load(Ordering::Acquire) {
            "Încărcare anulată."
        } else {
            "Decuparea a eșuat."
        }
    })
}

/// Always transcode the visible interval. Do not send hidden decoder pre-roll
/// or the source file's metadata along with an exported selection.
pub fn export(path: &Path, from: f64, to: f64, mb: u32) -> io::Result<PathBuf> {
    export_inner(path, from, to, mb, None)
}

fn export_inner(
    path: &Path,
    from: f64,
    to: f64,
    mb: u32,
    cancel: Option<&AtomicBool>,
) -> io::Result<PathBuf> {
    let seconds = to - from;
    if !seconds.is_finite() || seconds < 0.19 || from < 0. || !matches!(mb, 0 | 10 | 25 | 50) {
        return Err(io::Error::other("Interval invalid."));
    }
    let suffix = if mb == 0 {
        "edit".to_owned()
    } else {
        format!("chat_{mb}MB")
    };
    let target = path.with_file_name(format!("Reclip_{}_{suffix}.mp4", stamp()));
    if target.try_exists()? || target.with_extension("mp4.part").try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Decuparea a eșuat.",
        ));
    }
    let temp = Temp(target.with_extension("mp4.part"));
    let limit = u64::from(mb) * 1_000_000;
    for margin in [0.92, 0.76] {
        let mut cmd = engine();
        cmd.args([
            "-filter_threads",
            "2",
            "-threads",
            "2",
            "-ss",
            &format!("{from:.3}"),
            "-i",
        ])
        .arg(path)
        .args([
            "-t",
            &format!("{seconds:.3}"),
            "-map",
            "0:v:0",
            "-map",
            "0:a:0?",
            "-map_metadata",
            "-1",
            "-map_chapters",
            "-1",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-threads",
            "3",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
        ]);
        if mb == 0 {
            cmd.args(["-crf", "18", "-b:a", "192k"]);
        } else {
            // Leave space for MP4 tables, AAC padding and rate-control drift.
            // A target is a byte ceiling, never truncate the end of a clip.
            let kbps = (limit as f64 * 0.008 * margin / seconds) as u32;
            let audio = match kbps {
                0..=240 => 32,
                241..=600 => 64,
                601..=1500 => 96,
                _ => 128,
            };
            let video = kbps.saturating_sub(audio).min(20_000);
            if video < 56 {
                break;
            }
            let height = match video {
                0..=180 => 240,
                181..=450 => 360,
                451..=1100 => 480,
                1101..=3000 => 720,
                _ => 1080,
            };
            let fps = match video {
                0..=180 => 15,
                181..=600 => 24,
                601..=3000 => 30,
                _ => 60,
            };
            let scale = format!("scale=-2:'min(ih,{height})':flags=fast_bilinear");
            let rate = format!("{video}k");
            cmd.args([
                "-vf",
                &scale,
                "-fpsmax",
                &fps.to_string(),
                "-b:v",
                &rate,
                "-maxrate",
                &rate,
                "-bufsize",
                &rate,
                "-b:a",
                &format!("{audio}k"),
            ]);
            if audio < 64 {
                cmd.args(["-ac", "1", "-ar", "24000"]);
            }
        }
        cmd.args(["-movflags", "+faststart", "-f", "mp4", "-n"])
            .arg(&temp.0);
        let status = if let Some(cancel) = cancel {
            let mut child = cmd.spawn()?;
            loop {
                if cancel.load(Ordering::Acquire) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(io::ErrorKind::Interrupted.into());
                }
                if let Some(status) = child.try_wait()? {
                    break status;
                }
                thread::sleep(Duration::from_millis(150));
            }
        } else {
            cmd.status()?
        };
        if !status.success() {
            return Err(io::Error::other("Decuparea a eșuat."));
        }
        if mb == 0 || fs::metadata(&temp.0)?.len() <= limit {
            fs::rename(&temp.0, &target)?;
            return Ok(target);
        }
        fs::remove_file(&temp.0)?;
    }
    Err(io::Error::other(
        "Alege un interval mai scurt sau mai mulți MB.",
    ))
}

// Decode just the audio track, on demand, to a small set of peak levels.
pub fn waveform(path: &Path, seconds: f64, cancel: impl Fn() -> bool) -> Vec<u8> {
    const BINS: usize = 320;
    let Ok(mut p) = engine()
        .args(["-threads", "1", "-i"])
        .arg(path)
        .args([
            "-map", "0:a:0", "-vn", "-ac", "1", "-ar", "8000", "-threads", "1", "-f", "s16le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .spawn()
    else {
        return vec![];
    };
    let mut pipe = p.stdout.take().unwrap();
    let mut bins = [0u16; BINS];
    let mut buffer = [0u8; 16385];
    let total = (seconds * 8000.).round().max(1.) as usize;
    let mut sample = 0;
    let mut tail = 0;
    loop {
        if cancel() {
            let _ = p.kill();
            break;
        }
        let Ok(n) = pipe.read(&mut buffer[tail..]) else {
            break;
        };
        if n == 0 {
            break;
        }
        for b in buffer[..n + tail].as_chunks::<2>().0 {
            let i = (sample * BINS / total).min(BINS - 1);
            bins[i] = bins[i].max(i16::from_le_bytes([b[0], b[1]]).unsigned_abs());
            sample += 1;
        }
        let used = n + tail;
        tail = used % 2;
        if tail != 0 {
            buffer[0] = buffer[used - 1];
        }
    }
    drop(pipe);
    let _ = p.wait();
    let peak = *bins.iter().max().unwrap();
    if peak == 0 {
        return vec![];
    }
    bins.into_iter()
        .map(|v| ((v as f64 / peak as f64).sqrt() * 100.) as u8)
        .collect()
}
#[cfg(test)]
pub fn thumbnail(path: &Path) -> Option<Vec<u8>> {
    poster(path, 400, 210)
}
pub fn poster(path: &Path, w: u32, h: u32) -> Option<Vec<u8>> {
    let r = engine()
        .args(["-ss", "0.12", "-filter_threads", "1", "-threads", "1", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"),
            "-pix_fmt",
            "bgra",
            "-threads",
            "1",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .output()
        .ok()?;
    (r.stdout.len() == (w * h * 4) as usize).then_some(r.stdout)
}
#[derive(Clone, Debug)]
pub struct Clip {
    pub path: PathBuf,
    pub name: String,
    pub date: String,
    pub len: f64,
    pub size: u64,
}
pub fn duration(path: &Path) -> io::Result<f64> {
    let mut f = fs::File::open(path)?;
    let mut data = [0u8; 32];
    let limit = f.metadata()?.len();
    while f.stream_position()? + 8 < limit {
        let offset = f.stream_position()?;
        f.read_exact(&mut data[..8])?;
        let mut len = u32::from_be_bytes(data[0..4].try_into().unwrap()) as u64;
        let name: [u8; 4] = data[4..8].try_into().unwrap();
        if len == 1 {
            f.read_exact(&mut data[..8])?;
            len = u64::from_be_bytes(data[..8].try_into().unwrap());
        }
        if len < 8 || len > limit - offset {
            break;
        }
        if &name == b"moov" {
            continue;
        }
        if &name == b"mvhd" {
            f.read_exact(&mut data)?;
            let i = if data[0] == 1 { 20 } else { 12 };
            let scale = u32::from_be_bytes(data[i..i + 4].try_into().unwrap());
            let samples = if i == 20 {
                u64::from_be_bytes(data[24..].try_into().unwrap())
            } else {
                u32::from_be_bytes(data[16..20].try_into().unwrap()) as u64
            };
            if scale > 0 {
                return Ok(samples as f64 / scale as f64);
            }
        }
        f.seek(SeekFrom::Start(offset + len))?;
    }
    Err(io::Error::other("MP4 invalid"))
}
pub fn library(folder: &Path) -> Vec<Clip> {
    let Ok(dir) = fs::read_dir(folder) else {
        return vec![];
    };
    let mut list: Vec<_> = dir
        .flatten()
        .filter_map(|file| {
            let n = file.file_name().to_string_lossy().into_owned();
            if !n.starts_with("Reclip_") || !n.ends_with(".mp4") {
                return None;
            }
            let path = file.path();
            let size = file.metadata().ok()?.len();
            let len = duration(&path).ok()?;
            if !(0.001..=86400.).contains(&len) {
                return None;
            }
            let time = n.get(18..26).unwrap_or("").replace('-', ":");
            let date = n
                .get(7..17)
                .unwrap_or("")
                .split('-')
                .rev()
                .collect::<Vec<_>>()
                .join(".");
            let title = if n.contains("_chat_") {
                "Chat"
            } else if n.ends_with("_edit.mp4") {
                crate::lang::tr("Decupaj")
            } else {
                "Clip"
            };
            Some(Clip {
                path,
                size,
                len,
                date,
                name: format!("{title}  ·  {time}"),
            })
        })
        .collect();
    list.sort_unstable_by(|a, b| b.path.cmp(&a.path));
    list
}
