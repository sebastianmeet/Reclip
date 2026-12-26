# Reclip 2.2 · Instant replay for Windows 10 x64

[Română](README.md) · [Downloads](https://github.com/sebastianmeet/Reclip/releases)

1. Extract the complete release to a permanent directory. Keep `tools\ffmpeg.exe` next to `Reclip.exe` in its `tools` subfolder.
2. Open `Reclip.exe`. Select **Settings → English / Română** to switch languages. New profiles default to English. Existing Romanian profiles retain their language and shortcut.
3. Choose your display, replay length (15 seconds to 10 minutes), audio and shortcut. Leave **Encoder** on **Automatic** for hardware acceleration.
4. Select **Start capture**. Press the shortcut shown next to **Save clip** (F8 on a fresh profile). If the buffer is still filling, Reclip saves the available portion. Capture continues during export.

## Background operation

- **Start capture at sign-in** starts Reclip in the system tray and captures your selected display and enabled audio sources when you sign in. It applies to your Windows account. Disable it before moving or deleting the app, then re-enable it from the new location if needed.
- **X** and **Alt+F4** hide the window and keep capture running. Double-click the tray icon to restore it. Right-click to start or stop capture, save a clip, open the folder or **Exit**.
- **Play sound on save** plays the Windows information sound after a successful clip or trim export. It works independently of visual notifications and follows your system sound scheme. System audio capture can include this sound in later clips.

## Privacy and storage

Reclip captures the entire selected display, including notifications. System audio includes other apps on the default output. The optional microphone is mixed into the same stereo track. Stop capture before viewing sensitive material. Stopping capture, locking Windows or exiting clears unsaved history. Start capture again after unlocking.

Clips stay local in `%USERPROFILE%\Videos\Reclip` by default. **Clips → Open folder** opens the selected location. Select a clip, set **Start** and **End**, then use **Save trim** to export a separate copy. Original MP4 files can contain hidden frames before the visible start for decoding. Trim to remove sensitive frames. Delete sends files to the Recycle Bin.

At 12 Mbps, ten minutes of video can use about 900 MB of RAM plus 115 MB for system audio and additional application and driver memory. Shorter replays and lower bitrates reduce memory use. Settings are in `%LOCALAPPDATA%\Reclip\rust.json`.

Requires Windows 10 x64 version 1809 or newer with Windows media components and a suitable graphics driver. Try borderless windowed mode if exclusive fullscreen capture fails. Windows N requires the Media Feature Pack. The executable is unsigned.

## Build

Use stable Rust for `x86_64-pc-windows-gnu` and `windres`. Set `RUSTFLAGS` to `-Clink-self-contained=yes -Clinker=rust-lld`, then run `cargo build --release --locked`. Run `package.ps1 -Ffmpeg <path-to-Gyan-bin\ffmpeg.exe>` to include FFmpeg and license notices. See [development notes](DEVELOPMENT.md) for test commands.
