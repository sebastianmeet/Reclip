# Reclip — Instant replay for Windows 10

Press **F8** to save the last **15 seconds to 10 minutes** of gameplay as an MP4. Reclip keeps a rolling history on disk or in RAM, so you can decide what to save after it happens.

[**Download for Windows 10 x64**](https://github.com/sebastianmeet/Reclip/releases/latest/download/Reclip-Rust-Windows10-x64.zip) · [Release notes](https://github.com/sebastianmeet/Reclip/releases) · [Ghid în română](README.ro.md)

![Reclip Home showing a 10-minute replay at 1080p and 60 FPS, with system audio enabled and the microphone off](assets/reclip-home.png)

## Save your first clip

1. Extract the ZIP to a permanent folder. Keep the `tools` folder beside `Reclip.exe` so Reclip can find FFmpeg.
2. Open `Reclip.exe`. Select **Settings → English / Română** to switch languages. New profiles default to English. Existing Romanian profiles retain their language and shortcut.
3. Choose your display, replay length (15 seconds to 10 minutes), audio and shortcut. Leave **Encoder** on **Automatic** for hardware acceleration.
4. Select **Start capture**. Press the shortcut shown next to **Save clip** (F8 on a fresh profile). If the buffer is still filling, Reclip saves the available portion. Capture continues during export.
5. Open **Clips** to replay your recording. Set **Start** and **End**, then choose **Save trim** to create a shorter copy.

## Background operation

With **Automatic** encoding on the native D3D11 path, Reclip keeps the replay buffer when a Windows administrator prompt temporarily blocks screen access. The last available frame stays visible while audio continues. Capture resumes on the normal desktop. Reclip cannot record the protected prompt. Locking Windows still stops capture.

- **Start capture at sign-in** starts Reclip in the system tray and captures your selected display and enabled audio sources when you sign in. It applies to your Windows account. Disable it before moving or deleting the app, then re-enable it from the new location if needed.
- **X** and **Alt+F4** hide the window and keep capture running. Double-click the tray icon to restore it. Right-click to start or stop capture, save a clip, open the folder or **Exit**.
- **Play sound on save** plays a short [confirmation chime](assets/saved.wav) after a successful clip or trim export. It works independently of visual notifications. System audio capture can include this sound in later clips.

## Privacy and storage

### Keep Discord out of clips

Stop capture, enable **Settings → Audio → Exclude Discord**, leave **System audio** on and restart capture. The filter excludes the Discord desktop process and its children, including call audio and notifications. It does not mute what you hear. Browser calls and sound picked up by a microphone can still be recorded. Use headphones or keep the microphone off.

Reclip checks for Discord restarts and may briefly drop system sound during a switch. In filtered mode Windows can capture other apps across output devices. If process filtering fails or multiple independent Discord clients are detected, Reclip disables system audio for that session and shows a warning. Close extra clients and restart capture. Test a short clip before relying on filtering. The process loopback API worked on Windows 10 build 19045.6466 in local testing; availability varies by Windows build. Existing clips are unchanged.

### What gets recorded

Reclip captures the entire selected display, including notifications. System audio includes other apps on the default output. The optional microphone is mixed into the same stereo track. Stop capture before viewing sensitive material. Stopping capture, locking Windows or exiting clears unsaved history. Start capture again after unlocking.

Clips stay local in `%USERPROFILE%\Videos\Reclip` by default. **Clips → Open folder** opens the selected location. Original MP4 files can contain hidden frames before the visible start for decoding. Trim to remove sensitive frames. Delete sends files to the Recycle Bin.

### Choose where to keep replay history

Stop capture, open **Settings → Video capture** and toggle **Store replay on disk (SSD) instead of RAM**. Start capture again. RAM is the default for new profiles.

- **Disk:** Reclip writes temporary segments to `%LOCALAPPDATA%\Reclip\temp-rust` on the Windows profile drive, independently of the clips folder. Check that this drive is an SSD if you want SSD storage. Old segments disappear as the replay window moves. A save keeps its segments until export finishes. Stopping capture releases unsaved segments. Deletion is not secure erasure.
- **RAM:** Avoids continuous disk writes. At 12 Mbps, ten minutes of video use about 900 MB plus up to 115 MB for system audio and 58 MB for microphone audio.

At a sustained 12 Mbps with stereo system sound, disk mode writes about 6.1 GB per hour, plus saved clips. Allow extra space for exports. If the disk cannot keep up, capture stops with a warning. Both modes use memory for processing, indexes and buffers. Windows may cache file data. Settings are in `%LOCALAPPDATA%\Reclip\rust.json`.

## Requirements

Reclip requires Windows 10 x64 version 1809 or newer with Windows media components and a suitable graphics driver. Try borderless windowed mode if exclusive fullscreen capture fails. Windows N requires the Media Feature Pack. The executable is unsigned.

## Build

Use stable Rust for `x86_64-pc-windows-gnu` and `windres`. Set `RUSTFLAGS` to `-Clink-self-contained=yes -Clinker=rust-lld`, then run `cargo build --release --locked`. Run `package.ps1 -Ffmpeg <path-to-Gyan-bin\ffmpeg.exe>` to include FFmpeg and license notices. See [development notes](DEVELOPMENT.md) for test commands.
