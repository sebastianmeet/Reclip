use super::*;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[test]
fn render() {
    let mut app = ui::App::new(std::ptr::null_mut(), config::Settings::default());
    let mut canvas = draw::Canvas::new(1120, 826).unwrap();
    for (i, title) in [(0, "rc-home.png"), (2, "rc-settings.png")] {
        app.tab = i;
        app.render(&mut canvas);
        canvas.write(title);
    }
}

#[test]
fn replay_and_clock() {
    let mut ring = ring::Ring::new(30, 60, 12);
    let mut first = None;
    for i in 0..4237 {
        let data: &[u8] = if i % 60 == 0 {
            &[0, 0, 1, 7, 0, 0, 1, 5]
        } else {
            &[0, 0, 1, 1]
        };
        ring.push(data).unwrap();
        if i == 599 {
            first = ring.snapshot();
        }
    }
    assert_eq!(first.unwrap().length(), 600);
    let v = ring.snapshot().unwrap();
    assert_eq!(v.skip, 37);
    assert_eq!(v.length(), 1800);
    assert!(v.frames.len() < 1860);
    let mut data = Vec::new();
    audio::write_mix(
        &mut data,
        0,
        1,
        60,
        &[audio::Chunk {
            start: 2,
            data: vec![32000, -4].into(),
        }],
        &[audio::Chunk {
            start: 2,
            data: vec![1400].into(),
        }],
    )
    .unwrap();
    assert_eq!(&data[..12], &[0, 0, 0, 0, 0, 0, 0, 0, 255, 127, 116, 5]);
}

#[test]
fn streamed_audio_over_block_boundary() {
    let mut data = Vec::new();
    let system = audio::Chunk {
        start: -200,
        data: vec![50; 48000 * 2].into(),
    };
    let mic = audio::Chunk {
        start: 8190,
        data: vec![-100; 20].into(),
    };
    audio::write_mix(&mut data, 0, 60, 60, &[system], &[mic]).unwrap();
    assert_eq!(data.len(), 192000);
    for (i, s) in data.chunks_exact(4).enumerate() {
        let expected = match i {
            8190..8210 => -50,
            47800.. => 0,
            _ => 50,
        };
        assert_eq!(i16::from_le_bytes([s[0], s[1]]), expected);
        assert_eq!(s[..2], s[2..]);
    }
}

#[test]
fn long_replay_and_compatibility_parser() {
    let mut video = ring::Ring::new(120, 60, 12);
    let mut parser = ring::AnnexB::default();
    let mut input = Vec::new();
    for n in 0..15_019 {
        input.extend_from_slice(&[0, 0, 0, 1, 9, 16]);
        if n % 60 == 0 {
            input.extend_from_slice(&[0, 0, 1, 7, 8, 0, 0, 1, 5]);
        } else {
            input.extend_from_slice(&[0, 0, 1, 1]);
        }
    }
    for chunk in input.chunks(73) {
        parser.feed(chunk, |frame| video.push(frame)).unwrap();
    }
    assert_eq!(video.count, 15_018);
    let replay = video.snapshot().unwrap();
    assert_eq!(replay.length(), 7200);
    assert_eq!(replay.skip, 18);
}

#[test]
fn ten_minute_replay_window() {
    assert!(config::DURATIONS.contains(&600));
    assert_eq!(view::duration(600), "10 minute");
    let mut ring = ring::Ring::new(600, 60, 12);
    assert!(ring.memory_limit() >= 900_000_000);
    for i in 0..37_800 {
        let data: &[u8] = if i % 60 == 0 {
            &[0, 0, 1, 7, 0, 0, 1, 5]
        } else {
            &[0, 0, 1, 1]
        };
        ring.push(data).unwrap();
    }
    assert_eq!(ring.seconds(), 600.);
    let replay = ring.snapshot().unwrap();
    assert_eq!(replay.length(), 36_000);
    assert!(replay.frames.len() < 36_200);
}

#[test]
fn ten_minute_setting_roundtrip() {
    let root = std::env::temp_dir()
        .join("opencode")
        .join(format!("settings-reclip-test-{}", std::process::id()));
    let old = std::env::var_os("LOCALAPPDATA");
    std::env::set_var("LOCALAPPDATA", &root);
    let settings = config::Settings {
        seconds: 600,
        ..Default::default()
    };
    settings.save().unwrap();
    assert_eq!(config::Settings::load().seconds, 600);
    match old {
        Some(v) => std::env::set_var("LOCALAPPDATA", v),
        None => std::env::remove_var("LOCALAPPDATA"),
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore]
fn hardware_pattern() {
    let mut cfg = config::Settings::default();
    cfg.folder = std::env::temp_dir()
        .join("opencode")
        .join("reclip-rust-test");
    let d = gpu::screens().unwrap().remove(0);
    let mut ring = ring::Ring::new(3, 60, 12);
    let time = Instant::now();
    gpu::run_inner(
        &cfg,
        &d,
        || time.elapsed().as_millis() > 4800,
        |bytes, origin| {
            ring.set_origin(origin);
            ring.push(bytes).unwrap();
            Ok(())
        },
        gpu::Source::Bars,
    )
    .unwrap();
    assert!(ring.count > 190);
    let video = ring.snapshot().unwrap();
    assert_eq!(video.length(), 180);
    let pcm = (0..48000)
        .map(|i| ((i as f32 * 0.065).sin() * 1300.) as i16)
        .collect::<Vec<_>>();
    let chunk = audio::Chunk {
        start: video.start * 48 / 10000 + 24000,
        data: pcm.into(),
    };
    let path = files::save(
        &cfg,
        files::Replay {
            video,
            system: vec![],
            mic: vec![chunk],
        },
    )
    .unwrap();
    println!("Test: {}", path.display());
    assert!((files::duration(&path).unwrap() - 3.).abs() < 0.01);
    let poster = files::thumbnail(&path).unwrap();
    let left = &poster[(400 * 105 + 80) * 4..][..3];
    let right = &poster[(400 * 105 + 320) * 4..][..3];
    println!("BGRA {left:?} {right:?}");
    assert!(left[2] > 190 && left[1] < 60 && right[1] > 190 && right[2] < 60);
    let cut = files::trim(&path, 0.5, 2.25).unwrap();
    assert!((files::duration(&cut).unwrap() - 1.75).abs() < 0.03);
    assert!(files::engine()
        .args(["-xerror", "-i"])
        .arg(path)
        .args(["-f", "null", "-"])
        .stderr(Stdio::inherit())
        .status()
        .unwrap()
        .success());
}
#[test]
#[ignore]
fn desktop_switch() {
    let cfg = config::Settings::default();
    let screen = gpu::screens().unwrap().remove(0);
    let mut ring = ring::Ring::new(15, 60, 12);
    let start = Instant::now();
    let mut first = None;
    gpu::run_inner(
        &cfg,
        &screen,
        || start.elapsed().as_secs() >= 9,
        |data, origin| {
            assert_eq!(*first.get_or_insert(origin), origin);
            ring.set_origin(origin);
            ring.push(data).unwrap();
            Ok(())
        },
        gpu::Source::DesktopSwitch,
    )
    .unwrap();
    let snap = ring.snapshot().unwrap();
    println!(
        "Frames retained: {}, seconds: {:.2}",
        snap.length(),
        ring.seconds()
    );
    assert!(snap.length() > 420);
    assert_eq!(snap.start, first.unwrap());
    assert_eq!(snap.length() as u64, ring.count);
}

#[test]
#[ignore]
fn bench_desktop() {
    let d = gpu::screens().unwrap().remove(0);
    let session = session::Session::start(
        config::Settings::default(),
        d,
        Arc::new(|s| println!("Message: {s}")),
    );
    std::thread::sleep(Duration::from_millis(2500));
    let (_, _, a, _) = session.stats();
    std::thread::sleep(Duration::from_secs(10));
    let (mode, secs, b, bytes) = session.stats();
    println!(
        "{mode}: {secs:.2} s, {:.1} FPS, {:.1} MiB video",
        (b - a) as f64 / 10.,
        bytes as f64 / 1048576.
    );
    assert!(mode.contains("D3D11") && b - a > 540);
}

#[test]
#[ignore]
fn full_replay_motion() {
    fn cpu() -> f64 {
        use windows_sys::Win32::{Foundation::FILETIME, System::Threading::*};
        unsafe {
            let mut times = [std::mem::zeroed::<FILETIME>(); 4];
            let [start, end, kernel, user] = &mut times;
            assert_ne!(
                GetProcessTimes(GetCurrentProcess(), start, end, kernel, user),
                0
            );
            let ticks = |t: &FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
            (ticks(kernel) + ticks(user)) as f64 / 10_000_000.
        }
    }
    let seconds: u32 = std::env::var("RECLIP_TEST_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(120);
    let target = (seconds as u64 + 1) * 60 + 67;
    let cfg = config::Settings {
        seconds,
        folder: std::env::temp_dir()
            .join("opencode")
            .join("reclip-rust-test"),
        ..Default::default()
    };
    let screen = gpu::screens().unwrap().remove(0);
    let mut ring = ring::Ring::new(cfg.seconds, cfg.fps, cfg.mbps);
    let start = Instant::now();
    let mut baseline = None;
    let mut export = None;
    let mut finished = false;
    let threads = std::thread::available_parallelism().unwrap().get() as f64;
    gpu::run_inner(
        &cfg,
        &screen,
        || start.elapsed().as_secs() >= seconds as u64 + 6,
        |bytes, origin| {
            ring.set_origin(origin);
            ring.push(bytes).unwrap();
            if ring.count == 60 {
                baseline = Some((Instant::now(), cpu()));
            }
            if ring.count == target {
                let (clock, initial) = baseline.unwrap();
                let time = clock.elapsed().as_secs_f64();
                let load = 100. * (cpu() - initial) / time / threads;
                let fps = (ring.count - 60) as f64 / time;
                println!(
                    "Motion {}x{} ({} s): {:.2} FPS, {:.2}% CPU, {:.1} MiB H.264",
                    screen.width,
                    screen.height,
                    seconds,
                    fps,
                    load,
                    ring.bytes as f64 / 1048576.
                );
                assert!(fps > 59.);
                let video = ring.snapshot().unwrap();
                assert_eq!(video.length(), seconds as usize * 60);
                let set = cfg.clone();
                export = Some(std::thread::spawn(move || {
                    let start = Instant::now();
                    let tone: Arc<[i16]> = (0..48000)
                        .map(|i| {
                            ((i as f32 * std::f32::consts::TAU * 440. / 48000.).sin() * 1000.)
                                as i16
                        })
                        .collect::<Vec<_>>()
                        .into();
                    let mic = (1..seconds as i64 - 1)
                        .map(|second| audio::Chunk {
                            start: video.start * 48 / 10000 + second * 48000,
                            data: storage::Packet::Ram(tone.clone()),
                        })
                        .collect();
                    let file = files::save(
                        &set,
                        files::Replay {
                            video,
                            system: vec![],
                            mic,
                        },
                    )
                    .unwrap();
                    println!(
                        "MP4 in {:.2} s: {}",
                        start.elapsed().as_secs_f64(),
                        file.display()
                    );
                    file
                }));
            }
            if export.as_ref().is_some_and(|t| t.is_finished()) {
                finished = true;
            }
            Ok(())
        },
        gpu::Source::Motion,
    )
    .unwrap();
    let file = export.unwrap().join().unwrap();
    println!(
        "Export finished during capture: {finished}, total frames: {}",
        ring.count
    );
    assert!(ring.count > target + 23);
    assert!((files::duration(&file).unwrap() - seconds as f64).abs() < 0.01);
    assert!(files::thumbnail(&file).is_some());
}

#[test]
#[ignore]
fn seek_slider() {
    let root = std::env::temp_dir()
        .join("opencode")
        .join(format!("rc-seek-{}", std::process::id()));
    std::env::set_var("LOCALAPPDATA", &root);
    std::env::set_var("RECLIP_SEEK_TEST", "1");
    std::env::set_var("RECLIP_TEST_PATTERN", "1");
    let cfg = config::Settings {
        folder: root.join("clips"),
        ..Default::default()
    };
    std::fs::create_dir_all(&cfg.folder).unwrap();
    cfg.save().unwrap();
    assert!(files::engine()
        .args([
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=30",
            "-t",
            "52.6",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-g",
            "30",
            "-bf",
            "0",
            "-y"
        ])
        .arg(cfg.folder.join("Reclip_2026-12-28_03-16-25-000.mp4"))
        .status()
        .unwrap()
        .success());
    ui::run();
    for mark in ["10", "16", "21", "playing"] {
        assert!(config::data_dir().join(mark).exists(), "step {mark}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore]
fn ui_session() {
    let root = std::env::temp_dir()
        .join("opencode")
        .join(format!("ui-reclip-test-{}", std::process::id()));
    std::env::set_var("RECLIP_TEST_PATTERN", "1");
    std::env::set_var("LOCALAPPDATA", &root);
    let settings = config::Settings {
        folder: root.join("clips"),
        disk_cache: true,
        sound: false,
        notify: false,
        modifiers: 6,
        virtual_key: 116,
        ..Default::default()
    };
    settings.save().unwrap();
    ui::run();
    assert!(config::Settings::load().english);
    assert_eq!(view::duration(600), "10 minutes");
    let list = files::library(&settings.folder);
    println!("MP4 test: {list:?}");
    assert_eq!(list.len(), 2);
    assert!(list[0].len < list[1].len);
}

#[test]
#[ignore]
fn disk_export() {
    // Replay synthetic one-second GOPs faster than real time, with both
    // PCM tracks crossing segment boundaries. Never sample the desktop.
    let root = std::env::temp_dir()
        .join("opencode")
        .join(format!("rc-disk-{}", std::process::id()));
    std::env::set_var("LOCALAPPDATA", &root);
    let cfg = config::Settings {
        seconds: 600,
        disk_cache: true,
        mic: true,
        folder: root.join("clips"),
        ..Default::default()
    };
    let raw = files::engine()
        .args([
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=60",
            "-frames:v",
            "61",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-g",
            "60",
            "-bf",
            "0",
            "-bsf:v",
            "h264_metadata=aud=insert",
            "-f",
            "h264",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .output()
        .unwrap();
    assert!(raw.status.success());
    let mut frames = Vec::new();
    ring::AnnexB::default()
        .feed(&raw.stdout, |b| {
            frames.push(b.to_vec());
            Ok(())
        })
        .unwrap();
    assert_eq!(frames.len(), 60);
    let failed: storage::Failed = Arc::new(|| panic!("SSD error"));
    let mut video = ring::Ring::new(600, 60, 12);
    video.store = Some(storage::Store::new(2 << 20, failed.clone()));
    video.set_origin(0);
    let mut system = storage::Store::new(512 << 10, failed.clone());
    let mut mic = storage::Store::new(512 << 10, failed);
    let mut stereo = Vec::new();
    let mut mono = Vec::new();
    let sys = vec![200i16; 96000];
    let voice = vec![100i16; 48000];
    for i in 0..602 {
        for f in &frames {
            video.push(f).unwrap();
        }
        if i >= 2 {
            stereo.push(audio::Chunk {
                start: i * 48000,
                data: system.put(&sys),
            });
            mono.push(audio::Chunk {
                start: i * 48000,
                data: mic.put(&voice),
            });
        }
        // Allow background writers to drain at accelerated input rates.
        std::thread::sleep(Duration::from_millis(12));
    }
    let snap = video.snapshot().unwrap();
    assert_eq!(snap.length(), 36000);
    let cache = config::data_dir().join("temp-rust");
    // Windows directory entries can show stale lengths until a handle closes.
    fn stored<'a, T: 'a>(packets: impl Iterator<Item = &'a storage::Packet<T>>) -> u64 {
        let mut seen = std::collections::HashSet::new();
        let mut bytes = 0;
        for p in packets {
            if let storage::Packet::Segment(block, ..) = p {
                if seen.insert(Arc::as_ptr(block)) {
                    if let storage::Contents::Disk(f, _) = &*block.lock().unwrap() {
                        bytes += f.metadata().unwrap().len();
                    }
                }
            }
        }
        bytes
    }
    let bytes = stored(snap.frames.iter()) + stored(stereo.iter().chain(&mono).map(|x| &x.data));
    println!("Disk bytes: {bytes}, video: {}", video.bytes);
    assert!(bytes > video.bytes as u64 + 165_000_000);
    for f in &frames {
        video.push(f).unwrap();
    }
    drop((video, system, mic));
    let mp4 = files::save(
        &cfg,
        files::Replay {
            video: snap,
            system: stereo,
            mic: mono,
        },
    )
    .unwrap();
    println!("{}", mp4.display());
    assert!((files::duration(&mp4).unwrap() - 600.).abs() < 0.01);
    assert_eq!(std::fs::read_dir(cache).unwrap().count(), 0);
}
