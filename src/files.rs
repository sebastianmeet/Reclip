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
pub fn trim(path: &Path, from: f64, to: f64) -> io::Result<PathBuf> {
    let target = path.with_file_name(format!("Reclip_{}_edit.mp4", stamp()));
    let temp = Temp(target.with_extension("mp4.part"));
    let r = engine()
        .args(["-ss", &format!("{from:.3}"), "-i"])
        .arg(path)
        .args([
            "-t",
            &format!("{:.3}", to - from),
            "-c:v",
            "libx264",
            "-crf",
            "18",
            "-preset",
            "veryfast",
            "-threads",
            "3",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
            "-n",
        ])
        .arg(&temp.0)
        .status()?;
    if !r.success() {
        return Err(io::Error::other("Decuparea a eșuat."));
    }
    fs::rename(&temp.0, &target)?;
    Ok(target)
}
pub fn thumbnail(path: &Path) -> Option<Vec<u8>> {
    let r = engine()
        .args(["-ss", "0.12", "-threads", "1", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale=400:210:force_original_aspect_ratio=increase,crop=400:210",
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
    (r.stdout.len() == 400 * 210 * 4).then_some(r.stdout)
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
            let time = n.get(18..26).unwrap_or("").replace('-', ":");
            let date = n
                .get(7..17)
                .unwrap_or("")
                .split('-')
                .rev()
                .collect::<Vec<_>>()
                .join(".");
            let title = if n.ends_with("_edit.mp4") {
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
