use serde::{Deserialize, Serialize};
use std::{env, fs, io::Write, path::PathBuf};

pub const ENCODERS: [&str; 5] = [
    "Automat",
    "AMD AMF",
    "NVIDIA NVENC",
    "Intel Quick Sync",
    "CPU (x264)",
];
pub const DURATIONS: [u32; 8] = [15, 30, 45, 60, 90, 120, 300, 600];

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "PascalCase", default)]
pub struct Settings {
    pub seconds: u32,
    pub fps: u32,
    pub height: u32,
    pub mbps: u32,
    pub screen_id: String,
    pub encoder: String,
    pub cursor: bool,
    pub sound: bool,
    pub exclude_discord: bool,
    pub mic: bool,
    pub notify: bool,
    pub english: bool,
    pub save_sound: bool,
    pub disk_cache: bool,
    pub minimize_to_tray: bool,
    pub folder: PathBuf,
    pub virtual_key: u32,
    pub modifiers: u32,
    // (virtual key, modifiers): two minutes, thirty seconds, mark.
    pub extra_keys: [(u32, u32); 3],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            seconds: 30,
            fps: 60,
            height: 0,
            mbps: 12,
            screen_id: String::new(),
            encoder: "Automat".into(),
            cursor: true,
            sound: true,
            exclude_discord: false,
            mic: false,
            notify: true,
            english: false,
            save_sound: true,
            disk_cache: false,
            minimize_to_tray: true,
            folder: PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default())
                .join("Videos")
                .join("Reclip"),
            virtual_key: 0x77,
            modifiers: 0,
            extra_keys: [(50, 6), (51, 6), (52, 6)],
        }
    }
}

pub fn data_dir() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Reclip")
}
pub fn log(msg: &str) {
    eprintln!("{msg}");
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("rust.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > 524288) {
        let _ = fs::remove_file(&path);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{msg}");
    }
}

pub fn key_name(code: u32, modifiers: u32) -> String {
    let mut s = String::new();
    if modifiers & 2 != 0 {
        s.push_str("Ctrl+");
    }
    if modifiers & 1 != 0 {
        s.push_str("Alt+");
    }
    if modifiers & 4 != 0 {
        s.push_str("Shift+");
    }
    s.push_str(&match code {
        0x70..=0x87 => format!("F{}", code - 111),
        0x30..=0x39 | 0x41..=0x5a => (code as u8 as char).to_string(),
        0x60..=0x69 => format!("Num{}", code - 0x60),
        0x20 => "Space".into(),
        _ => format!("VK{code}"),
    });
    s
}

impl Settings {
    pub fn load() -> Self {
        let dir = data_dir();
        let mut s: Self = fs::read(dir.join("rust.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .or_else(|| {
                let v: serde_json::Value =
                    serde_json::from_slice(&fs::read(dir.join("setari.json")).ok()?).ok()?;
                let mut prev: Self = serde_json::from_value(v.clone()).ok()?;
                let key = v["SaveKey"].as_u64().unwrap_or(97) as u32;
                prev.virtual_key = match key {
                    34..=43 => key - 34 + 48,
                    44..=69 => key - 44 + 65,
                    74..=83 => key - 74 + 96,
                    90..=113 => key - 90 + 112,
                    18 => 32,
                    _ => 119,
                };
                Some(prev)
            })
            .unwrap_or_else(|| Self {
                english: true,
                ..Default::default()
            });
        if !DURATIONS.contains(&s.seconds) {
            s.seconds = 30;
        }
        if ![30, 60].contains(&s.fps) {
            s.fps = 60;
        }
        if ![0, 720, 1080].contains(&s.height) {
            s.height = 0;
        }
        if ![6, 12, 20].contains(&s.mbps) {
            s.mbps = 12;
        }
        if !ENCODERS.contains(&s.encoder.as_str()) {
            s.encoder = "Automat".into();
        }
        if !s.folder.is_absolute() {
            s.folder = Self::default().folder;
        }
        if !(1..=254).contains(&s.virtual_key) || s.modifiers > 7 {
            s.virtual_key = 119;
            s.modifiers = 0;
        }
        for (key, mods) in &mut s.extra_keys {
            if *key > 254 || *mods > 7 || (*mods & 3 == 0 && !(112..=122).contains(key)) {
                *key = 0;
            }
        }
        s
    }
    pub fn save(&self) -> std::io::Result<()> {
        let dir = data_dir();
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("rust.tmp"), serde_json::to_vec_pretty(self)?)?;
        fs::rename(dir.join("rust.tmp"), dir.join("rust.json"))
    }
    pub fn key(&self) -> String {
        key_name(self.virtual_key, self.modifiers)
    }
    pub fn shortcuts(&self) -> [(u32, u32); 4] {
        let [long, short, mark] = self.extra_keys;
        [(self.virtual_key, self.modifiers), long, short, mark]
    }
    pub fn shortcut(&self, i: usize) -> String {
        let (key, mods) = self.shortcuts()[i];
        if key == 0 {
            "—".into()
        } else {
            key_name(key, mods)
        }
    }
}
