use crate::{
    audio::{self, Audio},
    config::{log, Settings},
    files::{engine, Replay},
    gpu::{self, Screen},
    ring::{AnnexB, Ring},
    storage::{Failed, Store},
};
use std::{
    io::Read,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{core::Error, Win32::Foundation::E_FAIL};

pub struct Session {
    stopped: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
    video: Arc<Mutex<Ring>>,
    audio: Audio,
    mic: Audio,
    mode: Arc<Mutex<String>>,
}
pub type Callback = Arc<dyn Fn(String) + Send + Sync>;
impl Session {
    pub fn start(s: Settings, screen: Screen, notify: Callback) -> Self {
        let mut session = Self {
            stopped: Default::default(),
            workers: vec![],
            video: Arc::new(Mutex::new(Ring::new(s.seconds, s.fps, s.mbps))),
            audio: Default::default(),
            mic: Default::default(),
            mode: Default::default(),
        };
        let stopped = session.stopped.clone();
        let alert = notify.clone();
        let failed: Failed = Arc::new(move || {
            if !stopped.swap(true, Ordering::AcqRel) {
                alert("Captura s-a oprit. Verifică discul sau selectează RAM.".into());
            }
        });
        if s.disk_cache {
            session.video.lock().unwrap().store = Some(Store::new(2 << 20, failed.clone()));
        }
        for (mic, enabled, source) in [
            (false, s.sound, &session.audio),
            (true, s.mic, &session.mic),
        ] {
            if !enabled {
                continue;
            }
            if s.disk_cache {
                source.lock().unwrap().store = Some(Store::new(512 << 10, failed.clone()));
            }
            let stop = session.stopped.clone();
            let source = source.clone();
            let alert = notify.clone();
            session.workers.push(thread::spawn(move || {
                if let Err(e) = audio::capture(mic, s.seconds, source, stop.clone(), s.exclude_discord) {
                    log(&format!("WASAPI: {e}"));
                    if !stop.load(Ordering::Acquire) {
                        alert(
                            if mic {
                                "Microfonul nu este disponibil."
                            } else if s.exclude_discord {
                                "Filtrul Discord nu este disponibil. Sunetul sistemului a fost oprit."
                            } else {
                                "Sunetul sistemului nu este disponibil."
                            }
                            .into(),
                        );
                    }
                }
            }));
        }
        let video = session.video.clone();
        let stop = session.stopped.clone();
        let mode = session.mode.clone();
        session.workers.push(thread::spawn(move || {
            let reset = || {
                let mut ring = Ring::new(s.seconds, s.fps, s.mbps);
                if s.disk_cache {
                    ring.store = Some(Store::new(2 << 20, failed.clone()));
                }
                *video.lock().unwrap() = ring;
            };
            let native = s.encoder == "Automat";
            let preferred = if native { screen.encoder() } else { &s.encoder };
            if native {
                *mode.lock().unwrap() = format!(
                    "{} · D3D11",
                    match screen.vendor {
                        0x1002 => "AMD",
                        0x10de => "NVIDIA",
                        0x8086 => "Intel",
                        _ => "GPU",
                    }
                );
                for attempt in 0..3 {
                    let r = gpu::run(
                        &s,
                        &screen,
                        || stop.load(Ordering::Acquire),
                        |data, origin| {
                            let mut ring = video.lock().unwrap();
                            ring.set_origin(origin);
                            ring.push(data).map_err(|m| Error::new(E_FAIL, m))
                        },
                    );
                    if stop.load(Ordering::Acquire) {
                        return;
                    }
                    if let Err(err) = r {
                        log(&format!("D3D11: {err}"));
                    }
                    let had_video = video.lock().unwrap().seconds() > 1.;
                    reset();
                    if !had_video || attempt == 2 {
                        break;
                    }
                    notify("Semnalul video s-a întrerupt. Reiau captura.".into());
                    thread::sleep(Duration::from_millis(350));
                    if stop.load(Ordering::Acquire) {
                        return;
                    }
                }
                #[cfg(test)]
                if std::env::var_os("RECLIP_TEST_PATTERN").is_some() {
                    stop.store(true, Ordering::Release);
                    notify("Test: MFT indisponibil.".into());
                    return;
                }
                notify("Se activează captura de compatibilitate.".into());
            }
            let mut candidates = vec![(preferred, false)];
            if preferred != "CPU (x264)" {
                candidates.push(("CPU (x264)", false));
            }
            candidates.push(("CPU (x264)", true));
            for (encoder, gdi) in candidates {
                if stop.load(Ordering::Acquire) {
                    return;
                }
                *mode.lock().unwrap() = if gdi {
                    "CPU · GDI".into()
                } else {
                    encoder.to_string()
                };
                if let Err(e) = fallback(&s, &screen, encoder, gdi, video.clone(), &stop) {
                    log(&format!("{encoder}: {e}"));
                }
                if stop.load(Ordering::Acquire) {
                    return;
                }
                reset();
            }
            stop.store(true, Ordering::Release);
            notify("Nu am putut continua captura. Verifică ecranul și driverul video.".into());
        }));
        session
    }
    pub fn stats(&self) -> (String, f64, u64, usize) {
        let v = self.video.lock().unwrap();
        (
            self.mode.lock().unwrap().clone(),
            v.seconds(),
            v.count,
            v.bytes,
        )
    }
    pub fn finished(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }
    pub fn mark(&self) -> bool {
        self.video.lock().unwrap().mark()
    }
    pub fn snapshot(&self, seconds: u32) -> Option<Replay> {
        let video = self.video.lock().unwrap().last(seconds)?;
        let system = self.audio.lock().unwrap().since(video.start);
        let mic = self.mic.lock().unwrap().since(video.start);
        Some(Replay { video, system, mic })
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        for t in self.workers.drain(..) {
            let _ = t.join();
        }
    }
}

fn fallback(
    s: &Settings,
    d: &Screen,
    encoder: &str,
    gdi: bool,
    video: Arc<Mutex<Ring>>,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    let mut cmd = engine();
    let fps = s.fps.to_string();
    let mouse = if s.cursor { "1" } else { "0" };
    if gdi {
        cmd.args([
            "-f",
            "gdigrab",
            "-draw_mouse",
            mouse,
            "-framerate",
            &fps,
            "-offset_x",
            &d.x.to_string(),
            "-offset_y",
            &d.y.to_string(),
            "-video_size",
            &format!("{}x{}", d.width, d.height),
            "-i",
            "desktop",
        ]);
    } else {
        cmd.args([
            "-f",
            "lavfi",
            "-i",
            &format!(
                "ddagrab=output_idx={}:framerate={fps}:draw_mouse={mouse}",
                d.index
            ),
        ]);
    }
    let mut filter = if gdi {
        String::new()
    } else {
        "hwdownload,format=bgra,".into()
    };
    if s.height > 0 && d.height > s.height {
        filter.push_str(&format!("scale=-2:{}:flags=fast_bilinear,", s.height));
    }
    filter.push_str(if encoder == "CPU (x264)" {
        "format=yuv420p"
    } else {
        "format=nv12"
    });
    cmd.args(["-filter_threads", "3", "-vf", &filter]);
    match encoder {
        "AMD AMF" => cmd.args([
            "-c:v",
            "h264_amf",
            "-usage",
            "lowlatency",
            "-quality",
            "speed",
            "-forced_idr",
            "true",
        ]),
        "NVIDIA NVENC" => cmd.args([
            "-c:v",
            "h264_nvenc",
            "-preset",
            "p3",
            "-tune",
            "ll",
            "-forced-idr",
            "1",
        ]),
        "Intel Quick Sync" => cmd.args([
            "-c:v",
            "h264_qsv",
            "-preset",
            "veryfast",
            "-async_depth",
            "2",
            "-forced_idr",
            "1",
        ]),
        _ => cmd.args([
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-tune",
            "zerolatency",
            "-sc_threshold",
            "0",
            "-threads",
            "4",
        ]),
    };
    let rate = format!("{}M", s.mbps);
    let mut p = cmd
        .args([
            "-bf",
            "0",
            "-g",
            &fps,
            "-force_key_frames",
            "expr:gte(t,n_forced)",
            "-b:v",
            &rate,
            "-maxrate",
            &rate,
            "-bufsize",
            &rate,
            "-fps_mode",
            "cfr",
            "-r",
            &fps,
            "-bsf:v",
            "h264_metadata=aud=insert",
            "-f",
            "h264",
            "-flush_packets",
            "1",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut pipe = p.stdout.take().unwrap();
    let buf = video.clone();
    let reader = thread::spawn(move || {
        let mut parser = AnnexB::default();
        let mut chunk = [0; 65536];
        while let Ok(n) = pipe.read(&mut chunk) {
            if n == 0 {
                break;
            }
            if let Err(e) = parser.feed(&chunk[..n], |frame| buf.lock().unwrap().push(frame)) {
                log(e);
                break;
            }
        }
    });
    let mut since = Instant::now();
    let mut count = 0;
    while !reader.is_finished() && !stop.load(Ordering::Acquire) && since.elapsed().as_secs() < 6 {
        thread::sleep(Duration::from_millis(100));
        let n = video.lock().unwrap().count;
        if count != n {
            count = n;
            since = Instant::now();
        }
    }
    let _ = p.kill();
    let _ = p.wait();
    let _ = reader.join();
    Ok(())
}
