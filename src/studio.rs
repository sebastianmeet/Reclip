use crate::{config, draw::wide, files::Clip};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND},
    System::{DataExchange::*, Memory::*},
};

pub const PAGE: usize = 5;
pub const LIMITS: [u32; 4] = [0, 10, 25, 50];
pub const TRACK: (i32, i32) = (34, 1052);
pub const SCREEN: (i32, i32, i32, i32) = (348, 128, 720, 405);

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    pub title: String,
    pub favorite: bool,
    pub marks: Vec<u64>,
}
impl Details {
    pub fn selection(&self, from: f64, to: f64) -> Self {
        let first = (from * 1000.).round() as u64;
        let end = (to * 1000.).round() as u64;
        Self {
            marks: self
                .marks
                .iter()
                .filter(|p| (first..end).contains(p))
                .map(|v| v - first)
                .collect(),
            ..Self::default()
        }
    }
}

// Keep user metadata local, separate from shareable MP4s. A path is stable
// across display title changes; there is no need to rename a file in use.
#[derive(Default)]
pub struct Catalog {
    path: PathBuf,
    entries: BTreeMap<PathBuf, Details>,
}
impl Catalog {
    pub fn load(path: PathBuf) -> Self {
        let entries = fs::read(&path)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        Self { path, entries }
    }
    pub fn get(&self, path: &Path) -> Details {
        self.entries.get(path).cloned().unwrap_or_default()
    }
    pub fn set(&mut self, path: &Path, data: Details) -> io::Result<()> {
        let mut entries = self.entries.clone();
        if data.title.is_empty() && !data.favorite && data.marks.is_empty() {
            entries.remove(path);
        } else {
            entries.insert(path.to_owned(), data);
        }
        let temp = self.path.with_extension("tmp");
        if let Some(dir) = temp.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&temp, serde_json::to_vec(&entries)?)?;
        fs::rename(&temp, &self.path)?;
        self.entries = entries;
        Ok(())
    }
    pub fn filter(&self, clips: &[Clip], query: &str, favorites: bool) -> Vec<Clip> {
        let q = query.trim().to_lowercase();
        clips
            .iter()
            .filter_map(|c| {
                let d = self.entries.get(&c.path);
                if favorites && !d.is_some_and(|d| d.favorite) {
                    return None;
                }
                let mut c = c.clone();
                if let Some(d) = d.filter(|v| !v.title.is_empty()) {
                    c.name = d.title.clone();
                }
                if q.is_empty()
                    || c.name.to_lowercase().contains(&q)
                    || c.date.contains(&q)
                    || c.path
                        .file_name()?
                        .to_string_lossy()
                        .to_lowercase()
                        .contains(&q)
                {
                    Some(c)
                } else {
                    None
                }
            })
            .collect()
    }
}

#[derive(Default)]
pub struct Health {
    previous: u64,
    stalled: u32,
    cpu: bool,
    low: bool,
}
impl Health {
    // Check from a low-frequency tray timer; never touch the capture path.
    pub fn update(&mut self, count: u64, cpu: bool, free: Option<u64>) -> Vec<&'static str> {
        let mut notices = Vec::new();
        if count == self.previous {
            self.stalled = self.stalled.saturating_add(1);
            if self.stalled == 2 {
                notices.push("Nu mai sosesc cadre video. Verifică sursa capturii.");
            }
        } else {
            self.stalled = 0;
        }
        self.previous = count;
        if cpu && !self.cpu {
            notices.push("Captura a trecut pe procesor. Verifică accelerarea GPU.");
        }
        self.cpu = cpu;
        if let Some(bytes) = free {
            if bytes < 3 << 30 && !self.low {
                self.low = true;
                notices.push("Mai puțin de 3 GB liberi pe discul de captură.");
            } else if bytes >= 4 << 30 {
                self.low = false;
            }
        }
        notices
    }
}

pub fn free_space(dir: &Path) -> Option<u64> {
    let mut bytes = 0;
    let path = dir.ancestors().find(|p| p.is_dir())?;
    unsafe {
        (windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            wide(&path.to_string_lossy()).as_ptr(),
            &mut bytes,
            ptr::null_mut(),
            ptr::null_mut(),
        ) != 0)
            .then_some(bytes)
    }
}
pub fn free_for_capture(s: &config::Settings) -> Option<u64> {
    let folder = free_space(&s.folder);
    if !s.disk_cache {
        return folder;
    }
    folder
        .into_iter()
        .chain(free_space(&config::data_dir()))
        .min()
}

pub fn clipboard(hwnd: HWND, text: &str, as_file: bool) -> bool {
    // CF_HDROP: DROPFILES (20 bytes, fWide = TRUE) + double-NUL path list.
    let mut data = if as_file {
        vec![20u16, 0, 0, 0, 0, 0, 0, 0, 1, 0]
    } else {
        vec![]
    };
    data.extend(wide(text));
    if as_file {
        data.push(0);
    }
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        if mem.is_null() {
            return false;
        }
        let dest = GlobalLock(mem);
        if dest.is_null() {
            GlobalFree(mem);
            return false;
        }
        ptr::copy_nonoverlapping(data.as_ptr(), dest.cast(), data.len());
        GlobalUnlock(mem);
        if OpenClipboard(hwnd) == 0 {
            GlobalFree(mem);
            return false;
        }
        let ok = EmptyClipboard() != 0
            && !SetClipboardData(if as_file { 15 } else { 13 }, mem).is_null();
        CloseClipboard();
        if !ok {
            GlobalFree(mem);
        }
        ok
    }
}
