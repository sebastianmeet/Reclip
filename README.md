# Reclip Studio 3 · Instant replay for Windows 10

Press **F8** to save the last **15 seconds to 10 minutes** of gameplay as an MP4. Reclip keeps a rolling history on disk or in RAM, so you can decide what to save after it happens.

[**Download for Windows 10 x64**](https://github.com/sebastianmeet/Reclip/releases/latest/download/Reclip-Rust-Windows10-x64.zip) · [Release notes](https://github.com/sebastianmeet/Reclip/releases) · [Ghid în română](README.ro.md)

![Reclip Studio library, waveform, markers and selection editor with synthetic gameplay](assets/reclip-home.png)

## Save your first clip

1. Extract the ZIP to a permanent folder. Keep the `tools` folder beside `Reclip.exe` so Reclip can find FFmpeg.
2. Open `Reclip.exe`. Select **Settings → English / Română** to switch languages. New profiles default to English. Existing Romanian profiles retain their language and shortcut.
3. Choose your display, replay length (15 seconds to 10 minutes), audio and shortcut. Leave **Encoder** on **Automatic** for hardware acceleration.
4. Select **Start capture**. The main shortcut saves the configured window (F8 on a fresh profile). Reclip saves up to the available history. Capture continues during export.
5. Select a recording in the left **Library**. Drag the two purple handles or set **Start** and **End** at the playback position. **Export selection** always makes a new file.

## Studio

- **Quick save:** keep a ten-minute history to use all three lengths. Your existing shortcut saves the full window. `Ctrl+Shift+2` saves up to two minutes, `Ctrl+Shift+3` saves up to 30 seconds. The arrow next to **Save clip** lists all bindings. To reassign, stop capture, go to **Settings → Global shortcuts**, choose an action and press the keys. Delete disables a secondary binding.
- **Markers:** press `Ctrl+Shift+4` while recording. Save before the moment rolls out of history. Click a gold marker or use the arrows beside Play to jump between moments. The audio waveform is decoded on demand when you open a clip. Silent clips have a flat timeline.
- **Search** with `Ctrl+F`, star favorites and click the pencil to edit a title. Enter confirms, Esc cancels. Titles, favorites and markers live in `%LOCALAPPDATA%\Reclip\studio.json`. The MP4 filenames stay stable. These local notes are separate from shared files.
- **Chat:** select a 10, 25 or 50 MB target, export and click **Copy export**. Paste into a chat that supports file attachments with `Ctrl+V`. Reclip may reduce quality, resolution and frame rate to fit. It checks the final byte count and fails if the selection cannot fit. **No limit** uses a higher quality setting. The original stays intact.
- **Capture warnings:** watch for a stalled encoder, automatic CPU fallback or under 3 GiB free on either active drive. Tray warnings depend on Windows notification settings. Reclip never purges saved clips to free space.

## YouTube (optional)

Choose **YouTube → Upload as unlisted and copy link** and review the title and range. A selection is exported locally before uploading. A whole-file upload sends the complete MP4, including any decoder pre-roll. **Export selection** first to exclude hidden frames. Anyone with an unlisted link can watch and forward it. Reclip requests `unlisted`, disables subscriber notifications, and copies the URL only when YouTube confirms `unlisted` in its upload response. Processing can take time. Click the link in the bottom bar to copy it again during this session. Click upload progress to request cancellation.

1. Direct upload requires your own [Google Cloud project with YouTube Data API v3](https://console.cloud.google.com/apis/library/youtube.googleapis.com) enabled. Configure Google Auth Platform consent and add your account as a test user if appropriate. Create an OAuth client of type **Desktop app** and download its JSON file.
2. Import that JSON in **Settings → YouTube setup**. Keep the JSON private. Approve the `youtube.upload` scope in your system browser on first upload. Your client data and refresh token are protected with Windows DPAPI for your account in `%LOCALAPPDATA%\Reclip\youtube.bin`. Remove local credentials under **YouTube setup** and revoke permissions in [Google account settings](https://myaccount.google.com/connections).
3. Google may restrict API uploads from unaudited projects to **Private**. Reclip flags that result and provides a YouTube Studio link for checking visibility. No API client or Google account is bundled. See [YouTube's upload API](https://developers.google.com/youtube/v3/docs/videos/insert).

**Without a client:** choose **YouTube Studio · copy file path**. Paste the path into the site's file picker, choose **Unlisted** and copy the link in Studio. To share a selection this way, export it and open the new clip first.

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

Clips are local in `%USERPROFILE%\Videos\Reclip` by default. Use the folder icon above the library to open that location. Original MP4 files can contain hidden frames before the visible start for decoding. Trim to remove sensitive frames. Delete sends files to the Recycle Bin.

### Choose where to keep replay history

Stop capture, open **Settings → Video capture** and toggle **Store replay on disk (SSD) instead of RAM**. Start capture again. RAM is the default for new profiles.

- **Disk:** Reclip writes temporary segments to `%LOCALAPPDATA%\Reclip\temp-rust` on the Windows profile drive, independently of the clips folder. Check that this drive is an SSD if you want SSD storage. Old segments disappear as the replay window moves. A save keeps its segments until export finishes. Stopping capture releases unsaved segments. Deletion is not secure erasure.
- **RAM:** Avoids continuous disk writes. At 12 Mbps, ten minutes of video use about 900 MB plus up to 115 MB for system audio and 58 MB for microphone audio.

At a sustained 12 Mbps with stereo system sound, disk mode writes about 6.1 GB per hour, plus saved clips. Allow extra space for exports. If the disk cannot keep up, capture stops with a warning. Both modes use memory for processing, indexes and buffers. Windows may cache file data. Settings are in `%LOCALAPPDATA%\Reclip\rust.json`.

## Requirements

Reclip requires Windows 10 x64 version 1809 or newer with Windows media components and a suitable graphics driver. Try borderless windowed mode if exclusive fullscreen capture fails. Windows N requires the Media Feature Pack. The executable is unsigned.

## Build

Use stable Rust for `x86_64-pc-windows-gnu` and `windres`. Set `RUSTFLAGS` to `-Clink-self-contained=yes -Clinker=rust-lld`, then run `cargo build --release --locked`. Run `package.ps1 -Ffmpeg <path-to-Gyan-bin\ffmpeg.exe>` to include FFmpeg and license notices. See [development notes](DEVELOPMENT.md) for test commands.
