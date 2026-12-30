# Building Reclip for Windows 10 x64

Use stable Rust with the `x86_64-pc-windows-gnu` toolchain, `rust-lld` and `windres`. For packaging, extract [Gyan FFmpeg Essentials](https://www.gyan.dev/ffmpeg/builds/) with its `bin\ffmpeg.exe`, `LICENSE` and `README.txt` intact. The Windows package uses FFmpeg 9.1.

From the repository root, with Cargo, windres and FFmpeg on `PATH`:

```powershell
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
$env:RUSTFLAGS = "-Clink-self-contained=yes -Clinker=rust-lld"
cargo build --release --locked
cargo test --release --locked
.\package.ps1 -Ffmpeg (Get-Command ffmpeg.exe).Source
```

Set `WINDRES` to an absolute path if your resource compiler has a different name. The packaging script reads license notices from `CARGO_HOME` and `RUSTUP_HOME`. It creates `Reclip-Rust` and application and source ZIPs in the parent directory. Pass `-OutputRoot <staging-directory>` when the installed copy is running. Run `Reclip-Rust\Reclip.exe` with `tools\ffmpeg.exe` in place. Review GPL redistribution requirements, including access to corresponding FFmpeg source, before distributing the package.

## Optional tests

Run these separately with the hardware encoder free:

```powershell
cargo test --release -- --ignored hardware_pattern --nocapture
cargo test --release -- --ignored ui_session --nocapture
cargo test --release -- --ignored bench_desktop --nocapture
cargo test --release -- --ignored desktop_switch --nocapture
cargo test --release -- --ignored seek_slider --nocapture
cargo test --release -- --ignored chat_export --nocapture
cargo test --release -- --ignored full_replay_motion --nocapture
cargo test --release -- --ignored disk_export --nocapture
cargo test --release -- --ignored discord_probe --nocapture
```

- `hardware_pattern` encodes a red and green test frame and verifies export, thumbnail generation and trimming.
- `ui_session` uses a temporary profile, synthetic video and no audio input. It checks tray capture, saving, playback, trimming and language selection.
- `seek_slider` tests paused and playing seeks and dragging beyond the track. `chat_export` re-encodes a synthetic source at three size ceilings, verifies duration and decodes both tracks.
- `studio_ui` expects `RECLIP_STUDIO_DEMO` to point at an isolated fixture directory holding `0.mp4` (a 60-second synthetic clip with audio), `1.mp4` and `2.mp4`. It checks dragging both handles, a marker jump, favorites, search and title editing. The English README screenshot uses `PrintWindow` on this native test window including its MFPlay child. No desktop pixels or real clip names are needed.
- The standard suite includes a mock YouTube transport, Windows DPAPI round trip and PKCE interoperability test. It needs no Google credentials and never publishes anything. A real API integration test requires an authorized channel and a separate explicit upload decision.
- `bench_desktop` captures the primary display and system audio briefly in memory without exporting.
- `desktop_switch` captures the primary display in memory, simulates DXGI access loss and four seconds of access denial, then verifies fresh desktop frames, a continuous encoder clock and retained history. It does not open a UAC prompt or save the desktop.
- `disk_export` feeds repeated synthetic H.264 groups and two PCM tracks into disk storage faster than real time. It checks ten-minute export, segment retention and cleanup without recording the desktop.
- `discord_probe` requires one running desktop Discord client. It plays the save chime and compares its frequencies in two simultaneous WASAPI streams: one excluding Discord and one excluding the test process. It uses system audio briefly in memory. Run with other sound sources quiet.
- `full_replay_motion` moves a synthetic texture on the GPU and exports the last 120 seconds with synthetic audio. Set `$env:RECLIP_TEST_SECONDS = "600"` for ten minutes. This test uses neither the desktop nor audio devices.

## Local measurements

Windows 10 Pro 22H2, Ryzen 5 2600 (12 logical processors), Radeon RX 580, 1920 × 1080 at 60 FPS and 12 Mbps. CPU percentages divide process CPU time by elapsed time and the logical processor count. The desktop was nearly static. Each sample lasted about ten seconds after 2.5 seconds of startup.

| Desktop test | Average CPU | Compressed video in RAM after ~12 s |
| --- | ---: | ---: |
| Version 1 FFmpeg capture to NUL | 10.21% | — |
| Rust D3D11 engine, constant bitrate | 0.25% | 17.5 MiB |
| Rust D3D11 engine, variable bitrate | 0.07% | 3.5 MiB |

The engine tests included system audio and excluded the UI. The encoder repeated the last frame on a static desktop. Video memory figures exclude audio, driver resources and other allocations. In a separate tray test with system audio, the packaged application averaged 0.61% CPU. Its working set grew from 19.9 MiB before capture to 73.2 MiB during capture.

| Synthetic motion | FPS | CPU | H.264 in RAM | Export time | Visible frames |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 minutes | 60.00 | 0.28% | 172 MiB | 2.22 s | 7,200 |
| 10 minutes | 60.00 | 0.25% | 858.6 MiB | 23.21 s | 36,000 |

Both exports decoded without errors. The ten-minute file was 917,193,291 bytes with 600 seconds each of video and stereo AAC. Capture stopped at 606 seconds, before that export finished. These tests did not measure game frame rates or compare Reclip with Attest.
