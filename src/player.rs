use crate::{draw::wide, files::Clip};
use std::{
    mem, ptr,
    time::{Duration, Instant},
};
use windows::{
    core::{Result, PCWSTR, PROPVARIANT},
    Win32::Media::MediaFoundation::*,
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

pub struct Player {
    pub clip: Clip,
    pub from: f64,
    pub to: f64,
    pub position: f64,
    pub playing: bool,
    pub muted: bool,
    // MFPlay can finish opening after a pause or report the previous state
    // while a seek is in flight. Preserve the user's requested transport.
    starting: Option<Instant>,
    pending: Option<(f64, Instant)>,
    video: IMFPMediaPlayer,
    child: HWND,
}
impl Player {
    pub fn new(parent: HWND, clip: Clip) -> Result<Self> {
        unsafe {
            let child = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                ptr::null(),
                WS_CHILD | WS_VISIBLE | 4, // SS_BLACKRECT
                0,
                0,
                1,
                1,
                parent,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            );
            let uri = wide(&clip.path.to_string_lossy());
            let mut media = None;
            if let Err(e) = MFPCreateMediaPlayer(
                PCWSTR(uri.as_ptr()),
                true,
                MFP_OPTION_NONE,
                None,
                windows::Win32::Foundation::HWND(child),
                Some(&mut media),
            ) {
                let _ = DestroyWindow(child);
                return Err(e);
            }
            Ok(Self {
                from: 0.,
                to: clip.len,
                position: 0.,
                clip,
                playing: true,
                muted: false,
                starting: Some(Instant::now()),
                pending: None,
                video: media.unwrap(),
                child,
            })
        }
    }
    pub fn place(&self, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            MoveWindow(self.child, x, y, w, h, 1);
            let _ = self.video.UpdateVideo();
        }
    }
    pub fn tick(&mut self) {
        unsafe {
            if let Ok(p) = self.video.GetPosition(&MFP_POSITIONTYPE_100NS) {
                if let Ok(t) = i64::try_from(&p) {
                    let current = (t as f64 / 10_000_000.).clamp(0., self.clip.len);
                    // MFPlay can still report the old frame while a seek is in flight.
                    if let Some((target, when)) = self.pending {
                        if (current - target).abs() > 0.08 + when.elapsed().as_secs_f64()
                            && when.elapsed() < Duration::from_secs(2)
                        {
                            return;
                        }
                    }
                    self.pending = None;
                    self.position = current;
                }
            }
            if let Ok(state) = self.video.GetState() {
                if state == MFP_MEDIAPLAYER_STATE_PLAYING {
                    self.starting = None;
                    if !self.playing {
                        let _ = self.video.Pause();
                    }
                } else if self
                    .starting
                    .is_none_or(|t| t.elapsed() > Duration::from_secs(5))
                    && self.pending.is_none()
                {
                    self.playing = false;
                    self.starting = None;
                }
            }
        }
    }
    pub fn seek(&mut self, v: f64, preview: bool) -> Result<()> {
        unsafe {
            let target = v.clamp(0., (self.clip.len - 0.001).max(0.));
            if preview
                && self
                    .pending
                    .is_some_and(|(_, t)| t.elapsed() < Duration::from_millis(80))
            {
                self.position = target;
                return Ok(());
            }
            // MFP_POSITIONTYPE_100NS requires a signed VT_I8 PROPVARIANT.
            self.video.SetPosition(
                &MFP_POSITIONTYPE_100NS,
                &PROPVARIANT::from((target * 10_000_000.).round() as i64),
            )?;
            self.position = target;
            self.pending = Some((target, Instant::now()));
            Ok(())
        }
    }
    pub fn pause(&mut self) {
        unsafe {
            let _ = self.video.Pause();
        }
        self.playing = false;
        self.starting = None;
    }
    pub fn mute(&mut self) {
        unsafe {
            if self.video.SetMute(!self.muted).is_ok() {
                self.muted = !self.muted;
            }
        }
    }
    pub fn toggle(&mut self) {
        if self.playing {
            self.pause()
        } else {
            unsafe {
                let _ = self.video.Play();
            }
            self.playing = true;
            self.starting = Some(Instant::now());
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            let _ = self.video.Shutdown();
            DestroyWindow(self.child);
        }
    }
}

pub fn choose_folder(parent: HWND) -> Option<std::path::PathBuf> {
    choose(parent, true)
}
pub fn choose(parent: HWND, folder: bool) -> Option<std::path::PathBuf> {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    unsafe {
        let dlg: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dlg.SetOptions(
            if folder {
                FOS_PICKFOLDERS
            } else {
                FOS_FILEMUSTEXIST
            } | FOS_FORCEFILESYSTEM
                | FOS_PATHMUSTEXIST,
        )
        .ok()?;
        if !folder {
            let title = wide(crate::lang::tr(
                "Alege fișierul JSON Google OAuth pentru desktop",
            ));
            dlg.SetTitle(PCWSTR(title.as_ptr())).ok()?;
        }
        dlg.Show(windows::Win32::Foundation::HWND(parent)).ok()?;
        let result = dlg
            .GetResult()
            .ok()?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .ok()?;
        let name = result.to_string().ok();
        CoTaskMemFree(Some(result.0.cast()));
        name.map(Into::into)
    }
}
pub fn recycle(parent: HWND, path: &std::path::Path) -> bool {
    use windows_sys::Win32::UI::Shell::*;
    let mut name = wide(&path.to_string_lossy());
    name.push(0);
    unsafe {
        let mut op: SHFILEOPSTRUCTW = mem::zeroed();
        op.hwnd = parent;
        op.wFunc = FO_DELETE;
        op.pFrom = name.as_ptr();
        op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION) as _;
        SHFileOperationW(&mut op) == 0 && op.fAnyOperationsAborted == 0
    }
}
