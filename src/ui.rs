use crate::{
    config::{self, log, Settings, DURATIONS, ENCODERS},
    draw::*,
    files,
    gpu::{self, Screen},
    lang::{self, tr},
    player::{self, Player},
    session::Session,
    startup,
    studio::{self, Catalog, Details, Health, LIMITS, PAGE, SCREEN, TRACK},
    view, youtube,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    fs, mem,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
};
use tiny_skia::Pixmap;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Storage::FileSystem::GetDiskFreeSpaceExW,
    System::{LibraryLoader::GetModuleHandleW, RemoteDesktop::*},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const UPDATE: u32 = WM_APP + 1;
const TRAY: u32 = WM_APP + 2;
const RESTORE: u32 = WM_APP + 3;
const RESIZE: u32 = WM_APP + 4;
const ID: i32 = 43;
mod editor;
#[cfg(not(test))]
const CLASS: &str = "Reclip.Rust.Win10";
#[cfg(test)]
const CLASS: &str = "Reclip.Rust.Win10.Test";
const TITLE: &str = "Reclip";

// WinMM keeps the in-memory WAV alive for asynchronous playback.
fn play_saved() -> bool {
    use windows_sys::Win32::Media::Audio::*;
    const WAV: &[u8] = include_bytes!("../assets/saved.wav");
    #[repr(align(4))]
    struct Sound([u8; WAV.len()]);
    static CHIME: Sound = Sound(*include_bytes!("../assets/saved.wav"));
    unsafe {
        PlaySoundW(
            CHIME.0.as_ptr().cast(),
            null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        ) != 0
    }
}

#[test]
#[ignore]
fn save_chime() {
    assert!(play_saved());
    thread::sleep(std::time::Duration::from_millis(550));
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Action {
    NoneYet,
    Tab(u8),
    Min,
    Max,
    Exit,
    Record,
    Save,
    Quick,
    QuickSave(usize),
    Mark,
    Search,
    ClearSearch,
    Filter(bool),
    Star,
    Rename,
    DragIn,
    DragOut,
    Jump(u64),
    PrevMark,
    NextMark,
    Target,
    CopyClip,
    Youtube,
    YoutubeSetup,
    YoutubeStatus,
    Mute,
    Seconds,
    Sound,
    Mic,
    OpenFolder,
    Prev,
    Next,
    Reload,
    Clip(usize),
    Monitor,
    Resolution,
    Fps,
    Bitrate,
    Encoder,
    Cursor,
    Notify,
    ToTray,
    Login,
    Chime,
    DiskCache,
    ExcludeDiscord,
    Language,
    Key,
    Log,
    Folder,
    Back,
    Reveal,
    Delete,
    Pause,
    Seek,
    MarkIn,
    MarkOut,
    Reset,
    Trim,
    Dismiss,
}
use Action::*;
enum Notice {
    Alert(String),
    Saved(Result<PathBuf, String>, bool, Details, bool),
    Wave(usize, Vec<u8>),
    Progress(u32),
    Prepared(Option<PathBuf>, Details),
    Uploaded(Result<youtube::Upload, &'static str>),
    Poster(usize, PathBuf, u32, u32, Vec<u8>),
    Library(usize, Vec<files::Clip>),
}

#[derive(Clone)]
struct Channel(usize, Sender<Notice>);
impl Channel {
    fn send(&self, event: Notice) {
        if self.1.send(event).is_ok() {
            unsafe {
                PostMessageW(self.0 as HWND, UPDATE, 0, 0);
            }
        }
    }
}
pub struct App {
    hwnd: HWND,
    tx: Channel,
    rx: Receiver<Notice>,
    generation: Arc<AtomicUsize>,
    poster_id: Arc<AtomicUsize>,
    pub settings: Settings,
    pub screens: Vec<Screen>,
    pub session: Option<Session>,
    pub clips: Vec<files::Clip>,
    all: Vec<files::Clip>,
    pub catalog: Catalog,
    pub query: String,
    pub favorites: bool,
    input: Option<editor::Input>,
    pub target: usize,
    pub wave: Vec<u8>,
    wave_id: Arc<AtomicUsize>,
    pub uploaded: Option<youtube::Upload>,
    pub upload: Option<Arc<AtomicBool>>,
    pub progress: u32,
    pub last_export: Option<PathBuf>,
    health: Health,
    health_ticks: u32,
    pub thumbs: HashMap<PathBuf, Pixmap>,
    pub art: Option<Pixmap>,
    pub canvas: Option<Canvas>,
    pub player: Option<Player>,
    pub tab: u8,
    pub page: usize,
    pub hits: Vec<(Area, Action)>,
    pub hover: Action,
    pressed: Action,
    pub disk: String,
    pub toast: String,
    pub bound: bool,
    pub bindings: [bool; 4],
    pub key_index: usize,
    pub saving: bool,
    pub trimming: bool,
    pub listening: bool,
    pub login: bool,
    closing: bool,
    taskbar: u32,
}
thread_local! {static STATE:RefCell<Option<App>>=const{RefCell::new(None)};}

fn fill(dst: &mut [u16], s: &str) {
    let n = dst.len() - 1;
    for (i, c) in s.encode_utf16().take(n).enumerate() {
        dst[i] = c;
    }
}
fn client(hwnd: HWND) -> (i32, i32) {
    unsafe {
        let mut r = mem::zeroed();
        GetClientRect(hwnd, &mut r);
        (r.right, r.bottom)
    }
}
fn local(hwnd: HWND, x: i32, y: i32) -> (i32, i32) {
    let (w, h) = client(hwnd);
    let (k, a, b) = layout(w, h);
    (((x - a) as f32 / k) as i32, ((y - b) as f32 / k) as i32)
}
fn point(l: LPARAM) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}
fn show_menu(hwnd: HWND, items: &[String], selected: usize) -> Option<usize> {
    unsafe {
        let menu = CreatePopupMenu();
        for (i, item) in items.iter().enumerate() {
            AppendMenuW(
                menu,
                MF_STRING | if i == selected { MF_CHECKED } else { 0 },
                i + 1,
                wide(tr(item)).as_ptr(),
            );
        }
        let mut pos = mem::zeroed();
        GetCursorPos(&mut pos);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pos.x,
            pos.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        (id > 0).then_some((id - 1) as usize)
    }
}
impl App {
    pub fn new(hwnd: HWND, settings: Settings) -> Self {
        lang::set(settings.english);
        let (tx, rx) = mpsc::channel();
        let screens = gpu::screens().unwrap_or_default();
        let mut app = Self {
            hwnd,
            tx: Channel(hwnd as usize, tx),
            rx,
            generation: Default::default(),
            poster_id: Default::default(),
            settings,
            screens,
            session: None,
            clips: vec![],
            all: vec![],
            catalog: Catalog::load(config::data_dir().join("studio.json")),
            query: String::new(),
            favorites: false,
            input: None,
            target: 0,
            wave: vec![],
            wave_id: Default::default(),
            uploaded: None,
            upload: None,
            progress: 0,
            last_export: None,
            health: Default::default(),
            health_ticks: 0,
            thumbs: HashMap::new(),
            art: None,
            canvas: None,
            player: None,
            tab: 0,
            page: 0,
            hits: vec![],
            hover: NoneYet,
            pressed: NoneYet,
            disk: String::new(),
            toast: String::new(),
            bound: false,
            bindings: [false; 4],
            key_index: 0,
            saving: false,
            trimming: false,
            listening: false,
            login: startup::enabled(),
            closing: false,
            taskbar: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
        };
        app.storage();
        app
    }
    pub fn screen(&self) -> Option<&Screen> {
        if self.settings.screen_id.is_empty() {
            self.screens.first()
        } else {
            self.screens
                .iter()
                .find(|d| d.name == self.settings.screen_id)
        }
    }
    fn storage(&mut self) {
        let root = self
            .settings
            .folder
            .ancestors()
            .last()
            .unwrap_or(&self.settings.folder)
            .to_string_lossy();
        let mut bytes = 0;
        self.disk = if unsafe {
            GetDiskFreeSpaceExW(wide(&root).as_ptr(), &mut bytes, null_mut(), null_mut())
        } != 0
        {
            format!(
                "{} {} {}",
                view::size(bytes),
                tr("liberi pe"),
                root.trim_end_matches('\\')
            )
        } else {
            "Deschide folderul".into()
        };
    }
    fn draw(&mut self) {
        unsafe {
            if IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0 {
                InvalidateRect(self.hwnd, null(), 0);
            }
        }
    }
    fn paint(&mut self) {
        unsafe {
            let mut ps = mem::zeroed();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let (w, h) = client(self.hwnd);
            if w > 0 && h > 0 && IsIconic(self.hwnd) == 0 {
                let mut target = self
                    .canvas
                    .take()
                    .filter(|c| c.w == w && c.h == h)
                    .or_else(|| Canvas::new(w, h));
                if let Some(canvas) = &mut target {
                    self.render(canvas);
                    canvas.paint(dc);
                }
                self.canvas = target;
            }
            EndPaint(self.hwnd, &ps);
        }
    }
    fn place_player(&self) {
        if let Some(p) = self.player.as_ref() {
            let (w, h) = client(self.hwnd);
            let (k, x, y) = layout(w, h);
            p.place(
                x + (SCREEN.0 as f32 * k) as i32,
                y + (SCREEN.1 as f32 * k) as i32,
                (SCREEN.2 as f32 * k) as i32,
                (SCREEN.3 as f32 * k) as i32,
            );
        }
    }
    fn tray(&self, code: u32, message: Option<&str>) {
        unsafe {
            let mut data: NOTIFYICONDATAW = mem::zeroed();
            data.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = self.hwnd;
            data.uID = 1;
            data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
            data.hIcon = LoadIconW(GetModuleHandleW(null()), 1 as _);
            data.uCallbackMessage = TRAY;
            let text = if self.session.is_some() {
                if self.bound {
                    format!(
                        "Reclip • {} · {}",
                        tr("Captură activă"),
                        self.settings.key()
                    )
                } else {
                    "Reclip • Captură activă · Scurtătură ocupată".into()
                }
            } else {
                "Reclip • Captură oprită".into()
            };
            fill(&mut data.szTip, tr(&text));
            if let Some(msg) = message {
                data.uFlags |= NIF_INFO;
                data.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
                fill(&mut data.szInfoTitle, TITLE);
                fill(&mut data.szInfo, msg);
            }
            Shell_NotifyIconW(code, &data);
        }
    }
    fn message(&mut self, msg: &str) {
        let msg = tr(msg);
        self.toast = msg.to_string();
        unsafe {
            SetTimer(self.hwnd, 2, 4600, None);
            if GetForegroundWindow() != self.hwnd {
                self.tray(NIM_MODIFY, Some(msg));
            }
        }
        self.draw();
    }
    fn reload(&mut self) {
        let id = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let folder = self.settings.folder.clone();
        let tx = self.tx.clone();
        thread::spawn(move || tx.send(Notice::Library(id, files::library(&folder))));
        self.storage();
    }
    fn posters(&mut self) {
        let current = self.poster_id.clone();
        let id = current.fetch_add(1, Ordering::Relaxed) + 1;
        if self.tab == 2 || unsafe { IsIconic(self.hwnd) != 0 || IsWindowVisible(self.hwnd) == 0 } {
            return;
        }
        let paths: Vec<_> = self
            .clips
            .iter()
            .skip(self.page * PAGE)
            .take(PAGE)
            .map(|c| c.path.clone())
            .collect();
        self.thumbs.retain(|k, _| paths.contains(k));
        let pending: Vec<_> = paths
            .into_iter()
            .enumerate()
            .filter(|(i, p)| {
                self.thumbs
                    .get(p)
                    .is_none_or(|thumb| *i == 0 && thumb.width() < 720)
            })
            .collect();
        if pending.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            for (i, path) in pending {
                if current.load(Ordering::Relaxed) != id {
                    break;
                }
                let (w, h) = if i == 0 { (720, 406) } else { (256, 144) };
                if let Some(data) = files::poster(&path, w, h) {
                    tx.send(Notice::Poster(id, path, w, h, data));
                }
            }
        });
    }
    fn receive(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Notice::Alert(s) => self.message(&s),
                Notice::Wave(id, levels) if id == self.wave_id.load(Ordering::Relaxed) => {
                    self.wave = levels
                }
                Notice::Progress(n) => self.progress = n,
                Notice::Prepared(path, meta) => {
                    self.trimming = false;
                    if let Some(path) = path {
                        if !meta.marks.is_empty() && self.catalog.set(&path, meta).is_err() {
                            self.message("Clipul s-a salvat, dar nu am putut salva marcajele.");
                        }
                        self.last_export = Some(path);
                        if unsafe { IsIconic(self.hwnd) == 0 && IsWindowVisible(self.hwnd) != 0 } {
                            self.reload();
                        }
                    }
                }
                Notice::Uploaded(r) => self.upload_finished(r),
                Notice::Saved(r, is_trim, meta, chat) => {
                    if is_trim {
                        self.trimming = false;
                    } else {
                        self.saving = false;
                    }
                    match r {
                        Ok(path) => {
                            let stored =
                                meta.marks.is_empty() || self.catalog.set(&path, meta).is_ok();
                            if is_trim {
                                self.last_export = Some(path);
                            }
                            if self.settings.save_sound && !play_saved() {
                                log("PlaySoundW failed");
                            }
                            if !stored {
                                self.message("Clipul s-a salvat, dar nu am putut salva marcajele.");
                            } else if self.settings.notify || is_trim {
                                self.message(if chat {
                                    "MP4 gata. Apasă „Copiază exportul”, apoi Ctrl+V în chat."
                                } else if is_trim {
                                    "Decupaj salvat. Originalul a fost păstrat."
                                } else {
                                    "Clip salvat în bibliotecă."
                                });
                            }
                            if unsafe {
                                IsIconic(self.hwnd) == 0 && IsWindowVisible(self.hwnd) != 0
                            } {
                                self.reload();
                            }
                        }
                        Err(e) => {
                            log(&e);
                            self.message(&format!("{}: {}", tr("Salvarea a eșuat"), tr(&e)));
                        }
                    }
                }
                Notice::Library(id, clips) if id == self.generation.load(Ordering::Relaxed) => {
                    self.all = clips;
                    self.filter();
                }
                Notice::Poster(id, path, w, h, data)
                    if id == self.poster_id.load(Ordering::Relaxed) =>
                {
                    if let Some(pic) =
                        Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h).unwrap())
                    {
                        self.thumbs.insert(path, pic);
                    }
                }
                _ => {}
            }
        }
        if self.session.as_ref().is_some_and(Session::finished) {
            self.stop();
        }
        if self.closing && !self.saving && !self.trimming && self.upload.is_none() {
            unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
        }
        self.draw();
    }
    fn stop(&mut self) {
        unsafe {
            for (i, active) in self.bindings.iter_mut().enumerate() {
                if *active {
                    UnregisterHotKey(self.hwnd, ID + i as i32);
                }
                *active = false;
            }
            KillTimer(self.hwnd, 1);
            KillTimer(self.hwnd, 4);
        }
        self.bound = false;
        self.session.take();
        self.tray(NIM_MODIFY, None);
        self.draw();
    }
    fn toggle(&mut self) {
        if self.session.is_some() {
            self.stop();
            return;
        }
        self.screens = gpu::screens().unwrap_or_default();
        let Some(screen) = self.screen().cloned() else {
            self.message("Ecran deconectat. Alege un alt ecran în Setări.");
            return;
        };
        let mut conflicts = vec![];
        for (i, (key, mods)) in self.settings.shortcuts().into_iter().enumerate() {
            if key == 0 {
                continue;
            }
            self.bindings[i] =
                unsafe { RegisterHotKey(self.hwnd, ID + i as i32, mods | MOD_NOREPEAT, key) != 0 };
            if !self.bindings[i] {
                conflicts.push(config::key_name(key, mods));
            }
        }
        self.bound = self.bindings[0];
        self.health = Health::default();
        self.health_ticks = 0;
        let tx = self.tx.clone();
        self.session = Some(Session::start(
            self.settings.clone(),
            screen,
            Arc::new(move |msg| tx.send(Notice::Alert(msg))),
        ));
        unsafe {
            SetTimer(self.hwnd, 4, 4000, None);
            if IsIconic(self.hwnd) == 0 && IsWindowVisible(self.hwnd) != 0 {
                SetTimer(self.hwnd, 1, 500, None);
            }
        }
        self.tray(NIM_MODIFY, None);
        if !conflicts.is_empty() {
            self.message(&format!(
                "{}: {}",
                tr("Scurtături ocupate"),
                conflicts.join(", ")
            ));
        }
        self.draw();
    }
    fn save(&mut self, seconds: u32) {
        if self.saving {
            self.message("Se salvează…");
            return;
        }
        let Some(clip) = self.session.as_ref().and_then(|s| s.snapshot(seconds)) else {
            self.message("Pornește captura și așteaptă primele cadre.");
            return;
        };
        self.saving = true;
        let tx = self.tx.clone();
        let s = self.settings.clone();
        let meta = Details {
            marks: clip.video.marks_ms.clone(),
            ..Default::default()
        };
        thread::spawn(move || {
            tx.send(Notice::Saved(
                files::save(&s, clip).map_err(|e| e.to_string()),
                false,
                meta,
                false,
            ))
        });
        self.draw();
    }
    fn settings_changed(&mut self) {
        if let Err(e) = self.settings.save() {
            self.message(&format!("{}: {e}", tr("Nu pot salva setările")));
        }
        self.draw();
    }
    fn change(&mut self, a: Action) {
        if self.session.is_some() && !matches!(a, Notify | ToTray | Chime | Login | Language) {
            self.message("Oprește captura pentru a modifica aceste setări.");
            return;
        }
        let hwnd = self.hwnd;
        let mut s = self.settings.clone();
        let heights = [0, 1080, 720];
        let rates = [30, 60];
        let bitrate = [6, 12, 20];
        let idx = |list: &[u32], v: u32| list.iter().position(|x| *x == v).unwrap_or(0);
        let choose = |names: &[&str], index| {
            show_menu(
                hwnd,
                &names.iter().map(|v| v.to_string()).collect::<Vec<_>>(),
                index,
            )
        };
        match a {
            Sound => s.sound = !s.sound,
            ExcludeDiscord => s.exclude_discord = !s.exclude_discord,
            Mic => s.mic = !s.mic,
            Cursor => s.cursor = !s.cursor,
            Notify => s.notify = !s.notify,
            ToTray => s.minimize_to_tray = !s.minimize_to_tray,
            Chime => s.save_sound = !s.save_sound,
            DiskCache => s.disk_cache = !s.disk_cache,
            Login => {
                if let Err(e) = startup::set(!self.login) {
                    self.message(&format!("{}: {e}", tr("Nu pot modifica pornirea automată")));
                }
                self.login = startup::enabled();
                self.draw();
                return;
            }
            Language => {
                s.english = !s.english;
                lang::set(s.english);
            }
            Key => {
                let Some(i) = show_menu(hwnd, &self.quick_names(), 10) else {
                    return;
                };
                self.key_index = i;
                self.listening = true;
                self.draw();
                return;
            }
            Folder => {
                if let Some(p) = player::choose_folder(hwnd) {
                    s.folder = p;
                }
            }
            Seconds => {
                if let Some(i) = show_menu(hwnd, &view::duration_list(), idx(&DURATIONS, s.seconds))
                {
                    s.seconds = DURATIONS[i];
                }
            }
            Resolution => {
                if let Some(i) = choose(
                    &["Nativă", "Maxim 1080p", "Maxim 720p"],
                    idx(&heights, s.height),
                ) {
                    s.height = heights[i];
                }
            }
            Fps => {
                if let Some(i) = choose(&["30 FPS", "60 FPS"], idx(&rates, s.fps)) {
                    s.fps = rates[i];
                }
            }
            Bitrate => {
                if let Some(i) = choose(&["6 Mbps", "12 Mbps", "20 Mbps"], idx(&bitrate, s.mbps)) {
                    s.mbps = bitrate[i];
                }
            }
            Encoder => {
                if let Some(i) = choose(
                    &ENCODERS,
                    ENCODERS.iter().position(|v| *v == s.encoder).unwrap_or(0),
                ) {
                    s.encoder = ENCODERS[i].into();
                }
            }
            Monitor => {
                self.screens = gpu::screens().unwrap_or_default();
                let names = self.screens.iter().map(|d| d.label()).collect::<Vec<_>>();
                if let Some(i) = show_menu(
                    hwnd,
                    &names,
                    self.screens
                        .iter()
                        .position(|d| d.name == s.screen_id)
                        .unwrap_or(0),
                ) {
                    s.screen_id = self.screens[i].name.clone();
                }
            }
            _ => return,
        }
        self.settings = s;
        if a == Language {
            self.tray(NIM_MODIFY, None);
            self.reload();
        }
        if a == Folder {
            self.page = 0;
            self.last_export = None;
            self.query.clear();
            self.favorites = false;
            self.reload();
        }
        self.settings_changed();
    }
    fn key(&mut self, key: u32) -> bool {
        if !self.listening && self.tab != 2 && key == 70 && unsafe { GetKeyState(17) < 0 } {
            self.begin_edit(Search);
            return true;
        }
        if key == 27 {
            self.listening = false;
            self.toast.clear();
            self.leave();
            self.draw();
            return true;
        }
        if !self.listening {
            if self.player.is_some() && key == 32 {
                self.action(Pause, 0);
                return true;
            }
            return false;
        }
        if matches!(key,16..=18|160..=165) {
            return true;
        }
        if key == 46 && self.key_index > 0 {
            self.settings.extra_keys[self.key_index - 1] = (0, 0);
            self.listening = false;
            self.settings_changed();
            return true;
        }
        let down = |v| unsafe { GetKeyState(v) < 0 };
        let mods = down(18) as u32 + 2 * down(17) as u32 + 4 * down(16) as u32;
        if !((112..=122).contains(&key)
            || mods & 3 != 0 && matches!(key,32|48..=57|65..=90|96..=105))
            || key == 115 && mods & 1 != 0
        {
            self.message("Alege F1–F11 sau Ctrl / Alt și o literă ori cifră.");
            return true;
        }
        if self
            .settings
            .shortcuts()
            .iter()
            .enumerate()
            .any(|(i, k)| i != self.key_index && *k == (key, mods))
        {
            self.message("Scurtătura este deja folosită.");
            return true;
        }
        unsafe {
            if RegisterHotKey(self.hwnd, ID, mods | MOD_NOREPEAT, key) == 0 {
                self.message("Scurtătura este deja folosită.");
                return true;
            }
            UnregisterHotKey(self.hwnd, ID);
        }
        if self.key_index == 0 {
            self.settings.virtual_key = key;
            self.settings.modifiers = mods;
        } else {
            self.settings.extra_keys[self.key_index - 1] = (key, mods);
        }
        self.listening = false;
        self.toast.clear();
        self.settings_changed();
        true
    }
    fn leave(&mut self) {
        if matches!(self.pressed, Seek | DragIn | DragOut) {
            self.pressed = NoneYet;
            unsafe {
                ReleaseCapture();
            }
        }
        if self.player.take().is_some() {
            self.wave_id.fetch_add(1, Ordering::Relaxed);
            self.wave.clear();
            unsafe {
                KillTimer(self.hwnd, 3);
            }
        }
    }
    fn open_path(&self, path: &std::path::Path) {
        unsafe {
            ShellExecuteW(
                self.hwnd,
                null(),
                wide(&path.to_string_lossy()).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }
    }
    fn player_action(&mut self, a: Action, x: i32) {
        let Some(p) = self.player.as_mut() else {
            return;
        };
        match a {
            Back => self.leave(),
            Pause => p.toggle(),
            Mute => p.mute(),
            Seek | DragIn | DragOut | Jump(_) | PrevMark | NextMark => {
                let mut t =
                    (((x - TRACK.0) as f64 / TRACK.1 as f64) * p.clip.len).clamp(0., p.clip.len);
                match a {
                    Jump(ms) => t = ms as f64 / 1000.,
                    PrevMark | NextMark => {
                        let marks = self.catalog.get(&p.clip.path).marks;
                        let current = (p.position * 1000.) as u64;
                        let ms = if a == PrevMark {
                            marks
                                .iter()
                                .rev()
                                .find(|&&v| v + 300 < current)
                                .or_else(|| marks.last())
                        } else {
                            marks
                                .iter()
                                .find(|&&v| v > current + 150)
                                .or_else(|| marks.first())
                        };
                        let Some(ms) = ms else {
                            return;
                        };
                        t = *ms as f64 / 1000.;
                    }
                    DragIn => {
                        p.pause();
                        p.from = t.min((p.to - 0.2).max(0.));
                        t = p.from;
                    }
                    DragOut => {
                        p.pause();
                        p.to = t.max(p.from + 0.2).min(p.clip.len);
                        t = p.to;
                    }
                    _ => {}
                }
                if let Err(e) = p.seek(t, matches!(self.pressed, Seek | DragIn | DragOut)) {
                    log(&format!("Seek: {e}"));
                    self.message("Nu pot schimba poziția în clip.");
                }
            }
            MarkIn => {
                p.pause();
                p.tick();
                if p.position < p.to - 0.2 {
                    p.from = p.position;
                } else {
                    self.message("Începutul trebuie să fie înainte de sfârșit.");
                }
            }
            MarkOut => {
                p.pause();
                p.tick();
                if p.position > p.from + 0.2 {
                    p.to = p.position;
                } else {
                    self.message("Sfârșitul trebuie să fie după început.");
                }
            }
            Reset => {
                p.from = 0.;
                p.to = p.clip.len;
            }
            Trim if !self.trimming && p.to - p.from >= 0.19 => {
                self.trimming = true;
                p.pause();
                let (path, start, end) = (p.clip.path.clone(), p.from, p.to);
                let details = self.catalog.get(&path).selection(start, end);
                let limit = LIMITS[self.target];
                self.last_export = None;
                let tx = self.tx.clone();
                thread::spawn(move || {
                    tx.send(Notice::Saved(
                        files::export(&path, start, end, limit).map_err(|e| e.to_string()),
                        true,
                        details,
                        limit != 0,
                    ))
                });
            }
            Reveal => {
                let _ = std::process::Command::new("explorer.exe")
                    .arg("/select,")
                    .arg(&p.clip.path)
                    .spawn();
            }
            Delete if !self.trimming && self.upload.is_none() => {
                p.pause();
                let path = p.clip.path.clone();
                if unsafe {
                    MessageBoxW(
                        self.hwnd,
                        wide(tr("Muți clipul în Coșul de reciclare?")).as_ptr(),
                        wide(TITLE).as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                    )
                } == IDYES
                {
                    self.leave();
                    if !player::recycle(self.hwnd, &path) {
                        self.message("Nu am putut șterge clipul.");
                    } else {
                        if self.last_export.as_ref() == Some(&path) {
                            self.last_export = None;
                        }
                    }
                    self.reload();
                }
            }
            _ => {}
        }
    }
    fn action(&mut self, a: Action, x: i32) {
        if self.closing {
            return;
        }
        self.listening = false;
        self.toast.clear();
        match a {
            Exit => unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            },
            Min => unsafe {
                ShowWindow(self.hwnd, SW_MINIMIZE);
            },
            Max => unsafe {
                ShowWindow(
                    self.hwnd,
                    if IsZoomed(self.hwnd) != 0 {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
            },
            Tab(n) => {
                self.leave();
                self.tab = n;
                self.page = 0;
                self.reload();
            }
            Record => self.toggle(),
            Save => self.save(self.settings.seconds),
            Mark => self.mark(),
            QuickSave(i) => self.shortcut(i),
            Quick => {
                if let Some(i) = show_menu(self.hwnd, &self.quick_names(), 10) {
                    self.shortcut(i);
                }
            }
            Star => self.star(),
            Filter(fav) => {
                self.favorites = fav;
                self.page = 0;
                self.filter();
            }
            ClearSearch => {
                self.query.clear();
                self.page = 0;
                self.filter();
            }
            Search | Rename => self.begin_edit(a),
            Target => {
                let names = ["Fără limită", "10 MB", "25 MB", "50 MB"].map(str::to_owned);
                if let Some(i) = show_menu(self.hwnd, &names, self.target) {
                    self.target = i;
                }
            }
            CopyClip => self.copy_clip(),
            Youtube => self.youtube(),
            YoutubeSetup => self.youtube_setup(),
            YoutubeStatus => self.youtube_status(),
            Dismiss => {}
            OpenFolder => {
                if fs::create_dir_all(&self.settings.folder).is_ok() {
                    self.open_path(&self.settings.folder);
                } else {
                    self.message("Folderul nu este accesibil.");
                }
            }
            Reload => self.reload(),
            Prev | Next => {
                self.page = if a == Next {
                    self.page + 1
                } else {
                    self.page.saturating_sub(1)
                };
                self.posters();
            }
            Clip(i) => {
                if let Some(clip) = self.clips.get(i).cloned() {
                    match Player::new(self.hwnd, clip.clone()) {
                        Ok(player) => {
                            self.leave();
                            self.player = Some(player);
                            self.place_player();
                            self.load_wave();
                            unsafe {
                                SetTimer(self.hwnd, 3, 200, None);
                            }
                        }
                        Err(e) => {
                            log(&format!("Player: {e}"));
                            self.open_path(&clip.path);
                        }
                    }
                }
            }
            Log => {
                let path = config::data_dir().join("rust.log");
                if path.is_file() {
                    self.open_path(&path);
                } else {
                    self.message("Nu există erori în jurnal.");
                }
            }
            Back | Pause | Seek | MarkIn | MarkOut | Reset | Trim | Delete | Reveal | DragIn
            | DragOut | PrevMark | NextMark | Jump(_) | Mute => self.player_action(a, x),
            _ => self.change(a),
        }
        self.hover = NoneYet;
        self.draw();
    }
    fn find(&self, x: i32, y: i32) -> Action {
        self.hits
            .iter()
            .rev()
            .find_map(|&(a, id)| inside(a, (x, y)).then_some(id))
            .unwrap_or(NoneYet)
    }
}

unsafe fn restore(hwnd: HWND) {
    ShowWindow(hwnd, SW_RESTORE);
    SetForegroundWindow(hwnd);
    PostMessageW(hwnd, RESIZE, 0, 0);
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCCALCSIZE => return 0,
        WM_ERASEBKGND => return 1,
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        WM_SIZE => {
            PostMessageW(hwnd, RESIZE, w, l);
            return 0;
        }
        WM_GETMINMAXINFO => {
            let minmax = &mut *(l as *mut MINMAXINFO);
            let mut mi: MONITORINFO = mem::zeroed();
            mi.cbSize = mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
                minmax.ptMaxPosition = POINT {
                    x: mi.rcWork.left - mi.rcMonitor.left,
                    y: mi.rcWork.top - mi.rcMonitor.top,
                };
                minmax.ptMaxSize = POINT {
                    x: mi.rcWork.right - mi.rcWork.left,
                    y: mi.rcWork.bottom - mi.rcWork.top,
                };
            }
            minmax.ptMinTrackSize = POINT { x: 840, y: 620 };
            return 0;
        }
        WM_NCHITTEST => {
            let (x, y) = point(l);
            let mut p = POINT { x, y };
            ScreenToClient(hwnd, &mut p);
            let (width, height) = client(hwnd);
            let (mx, my) = local(hwnd, p.x, p.y);
            if IsZoomed(hwnd) == 0 {
                let side = match (p.x < 6, p.x >= width - 6, p.y < 6, p.y >= height - 6) {
                    (true, _, true, _) => HTTOPLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, true, _, true) => HTBOTTOMRIGHT,
                    (true, _, _, _) => HTLEFT,
                    (_, true, _, _) => HTRIGHT,
                    (_, _, true, _) => HTTOP,
                    (_, _, _, true) => HTBOTTOM,
                    _ => 0,
                };
                if side != 0 {
                    return side as isize;
                }
            }
            if my < 68 && !(304..=1114).contains(&mx) {
                return HTCAPTION as isize;
            }
            return HTCLIENT as isize;
        }
        WM_DPICHANGED => {
            let r = &*(l as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return 0;
        }
        RESTORE => {
            restore(hwnd);
            return 0;
        }
        _ => {}
    }
    let handled = STATE.with(|state| {
        let Ok(mut inner) = state.try_borrow_mut() else {
            // A modal shell dialog may dispatch nested messages. Coalesce delivery
            // instead of reposting repeatedly inside its message loop.
            if msg == WM_HOTKEY && (ID as usize..ID as usize + 4).contains(&w) {
                SetTimer(hwnd, 50 + w - ID as usize, 100, None);
                return true;
            }
            if matches!(msg, UPDATE | WM_CLOSE | WM_DISPLAYCHANGE)
                || (msg == WM_WTSSESSION_CHANGE && w as u32 == WTS_SESSION_LOCK)
            {
                SetTimer(hwnd, 100 + msg as usize, 100, None);
                return true;
            }
            return false;
        };
        let Some(app) = inner.as_mut() else {
            return false;
        };
        match msg {
            WM_PAINT => app.paint(),
            WM_PRINTCLIENT => {
                if let Some(canvas) = &app.canvas {
                    canvas.paint(w as HDC);
                }
            }
            RESIZE => {
                app.end_edit(false);
                if IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
                    KillTimer(hwnd, 1);
                    KillTimer(hwnd, 3);
                    app.canvas = None;
                    app.art = None;
                    app.thumbs.clear();
                    app.generation.fetch_add(1, Ordering::Relaxed);
                    app.wave_id.fetch_add(1, Ordering::Relaxed);
                    app.poster_id.fetch_add(1, Ordering::Relaxed);
                    if let Some(p) = &mut app.player {
                        p.pause();
                    }
                    if app.settings.minimize_to_tray {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                } else {
                    if app.session.is_some() {
                        SetTimer(hwnd, 1, 500, None);
                    }
                    if app.player.is_some() {
                        app.place_player();
                        if app.canvas.is_none() && app.wave.is_empty() {
                            app.load_wave();
                        }
                        SetTimer(hwnd, 3, 200, None);
                    }
                    if app.canvas.is_none() {
                        app.reload();
                    }
                    app.draw();
                }
            }
            WM_DISPLAYCHANGE => {
                // A temporary desktop switch can hide all outputs. Only stop
                // on a confirmed topology change, not an enumeration failure.
                let Ok(screens) = gpu::screens() else {
                    return true;
                };
                if screens.is_empty() {
                    return true;
                }
                let prev = app.screen().cloned();
                app.screens = screens;
                if app.session.is_some()
                    && prev.as_ref().map(|d| (&d.name, d.index, d.width, d.height))
                        != app.screen().map(|d| (&d.name, d.index, d.width, d.height))
                {
                    app.stop();
                    app.message(
                        "Afișajul s-a schimbat. Verifică ecranul selectat și repornește captura.",
                    );
                }
                app.draw();
            }
            WM_WTSSESSION_CHANGE if w as u32 == WTS_SESSION_LOCK => {
                if app.session.is_some() {
                    app.stop();
                    app.message("Captura a fost oprită la blocarea sesiunii.");
                }
            }
            WM_COMMAND if (w >> 16) as u32 == EN_CHANGE => app.update_query(),
            WM_CAPTURECHANGED | WM_CANCELMODE if matches!(app.pressed, Seek | DragIn | DragOut) => {
                app.pressed = NoneYet;
                if GetCapture() == hwnd {
                    ReleaseCapture();
                }
                if let Some(p) = app.player.as_mut() {
                    p.tick();
                }
                app.draw();
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                if msg == WM_LBUTTONDOWN && app.input.is_some() {
                    app.end_edit(true);
                    SetFocus(hwnd);
                }
                let (x, y) = point(l);
                let (x, y) = local(hwnd, x, y);
                let hit = app.find(x, y);
                if msg == WM_LBUTTONDOWN && matches!(hit, Seek | DragIn | DragOut) {
                    SetCapture(hwnd);
                    app.pressed = hit;
                    app.action(hit, x);
                } else if matches!(app.pressed, Seek | DragIn | DragOut) {
                    let drag = app.pressed;
                    if msg == WM_LBUTTONUP {
                        app.pressed = NoneYet;
                        ReleaseCapture();
                    }
                    app.action(drag, x);
                } else if msg == WM_MOUSEMOVE {
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if hit == NoneYet { IDC_ARROW } else { IDC_HAND },
                    ));
                    if hit != app.hover {
                        app.hover = hit;
                        app.draw();
                    }
                } else if msg == WM_LBUTTONDOWN {
                    app.pressed = hit;
                } else {
                    let pressed = app.pressed;
                    app.pressed = NoneYet;
                    if pressed == hit && hit != NoneYet {
                        app.action(hit, x);
                    }
                }
            }
            WM_MOUSEWHEEL if app.tab != 2 => {
                let d = (w >> 16) as i16;
                if d > 0 && app.page > 0 {
                    app.action(Prev, 0);
                }
                if d < 0 && (app.page + 1) * PAGE < app.clips.len() {
                    app.action(Next, 0);
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => return app.key(w as u32),
            WM_HOTKEY
                if (ID as usize..ID as usize + 4).contains(&w) && app.bindings[w - ID as usize] =>
            {
                app.shortcut(w - ID as usize)
            }
            UPDATE => app.receive(),
            WM_TIMER => match w {
                #[cfg(test)]
                77 => test_step(app),
                1 => {
                    if app.session.is_some() && IsIconic(hwnd) == 0 {
                        // Only the status text changes. Slow down behind a game,
                        // and stop the timer entirely when minimized.
                        let interval = if GetForegroundWindow() == hwnd {
                            1000
                        } else {
                            3000
                        };
                        SetTimer(hwnd, 1, interval, None);
                    } else {
                        KillTimer(hwnd, 1);
                    }
                    if app.player.as_ref().is_none_or(|p| !p.playing) {
                        app.draw();
                    }
                }
                2 => {
                    app.toast.clear();
                    KillTimer(hwnd, 2);
                    app.draw();
                }
                3 => {
                    if let Some(p) = app.player.as_mut() {
                        let old = (p.playing, p.position);
                        if !matches!(app.pressed, Seek | DragIn | DragOut) {
                            p.tick();
                        }
                        if old != (p.playing, p.position) {
                            app.draw();
                        }
                    }
                }
                4 => app.check_health(),
                50..=53 => {
                    KillTimer(hwnd, w);
                    PostMessageW(hwnd, WM_HOTKEY, w - 50 + ID as usize, 0);
                }
                n if n >= 100 => {
                    KillTimer(hwnd, n);
                    let event = (n - 100) as u32;
                    let arg = if event == WM_WTSSESSION_CHANGE {
                        WTS_SESSION_LOCK as usize
                    } else {
                        ID as usize
                    };
                    PostMessageW(hwnd, event, arg, 0);
                }
                _ => {}
            },
            TRAY => match l as u32 {
                WM_LBUTTONDBLCLK | NIN_BALLOONUSERCLICK => restore(hwnd),
                WM_RBUTTONUP => {
                    let menu = [
                        "Deschide Reclip",
                        if app.session.is_some() {
                            "Oprește captura"
                        } else {
                            "Pornește captura"
                        },
                        "Salvează clip",
                        "Salvare rapidă",
                        "Marchează",
                        "Deschide folderul",
                        "Ieșire",
                    ]
                    .map(str::to_string);
                    if let Some(i) = show_menu(hwnd, &menu, 10) {
                        if i == 0 {
                            restore(hwnd);
                        } else if i == 6 {
                            if app.upload.is_some() {
                                app.message("Așteaptă încărcarea sau anuleaz-o din Studio.");
                                return true;
                            }
                            app.closing = true;
                            PostMessageW(hwnd, WM_CLOSE, 0, 0);
                        } else {
                            app.action([NoneYet, Record, Save, Quick, Mark, OpenFolder][i], 0);
                        }
                    }
                }
                _ => {}
            },
            WM_CLOSE => {
                app.end_edit(false);
                if !app.closing {
                    app.listening = false;
                    ShowWindow(hwnd, SW_HIDE);
                    PostMessageW(hwnd, RESIZE, 0, 0);
                    return true;
                }
                app.stop();
                if app.saving || app.trimming || app.upload.is_some() {
                    app.closing = true;
                    app.message("Se finalizează exportul înainte de închidere.");
                } else {
                    app.generation.fetch_add(1, Ordering::Relaxed);
                    app.player.take();
                    app.tray(NIM_DELETE, None);
                    WTSUnRegisterSessionNotification(hwnd);
                    DestroyWindow(hwnd);
                }
            }
            _ if app.taskbar == msg => app.tray(NIM_ADD, None),
            _ => return false,
        }
        true
    });
    if handled {
        0
    } else {
        DefWindowProcW(hwnd, msg, w, l)
    }
}

pub fn run() {
    unsafe {
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
        };
        let class = wide(CLASS);
        let login = std::env::args_os().any(|a| a == "--startup");
        let existing = FindWindowW(class.as_ptr(), null());
        if !existing.is_null() {
            if !login {
                PostMessageW(existing, RESTORE, 0, 0);
            }
            return;
        }
        let mut os: windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW = mem::zeroed();
        os.dwOSVersionInfoSize = mem::size_of_val(&os) as u32;
        windows_sys::Win32::System::SystemInformation::GetVersionExW(&mut os);
        if os.dwMajorVersion != 10 || !(17763..22000).contains(&os.dwBuildNumber) {
            MessageBoxW(
                null_mut(),
                wide("Este necesar Windows 10 x64, versiunea 1809 sau mai nouă.").as_ptr(),
                wide(TITLE).as_ptr(),
                MB_ICONERROR,
            );
            return;
        }
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return;
        }
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = mem::zeroed();
        wc.hInstance = instance;
        wc.lpfnWndProc = Some(proc);
        wc.lpszClassName = class.as_ptr();
        wc.hIcon = LoadIconW(instance, 1 as _);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let mut work: RECT = mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        let k = (windows_sys::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.)
            .min((work.right - work.left) as f32 / 1120.)
            .min((work.bottom - work.top) as f32 / 826.);
        let (w, h) = ((1120. * k) as i32, (826. * k) as i32);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            wide(TITLE).as_ptr(),
            WS_POPUP
                | WS_THICKFRAME
                | WS_CLIPCHILDREN
                | WS_SYSMENU
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX,
            (work.left + work.right - w) / 2,
            (work.top + work.bottom - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            CoUninitialize();
            return;
        }
        let mut app = App::new(hwnd, Settings::load());
        app.tray(NIM_ADD, None);
        if login {
            app.toggle();
        } else {
            app.reload();
        }
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        STATE.with(|state| *state.borrow_mut() = Some(app));
        #[cfg(test)]
        if std::env::var_os("RECLIP_TEST_PATTERN").is_some() {
            SetWindowPos(
                hwnd,
                null_mut(),
                -16000,
                -16000,
                1120,
                826,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            SetTimer(hwnd, 77, 500, None);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        } else {
            ShowWindow(hwnd, SW_SHOWNORMAL);
        }
        #[cfg(not(test))]
        if !login {
            ShowWindow(hwnd, SW_SHOWNORMAL);
        }
        let mut msg = mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN
                && matches!(msg.wParam, 13 | 27)
                && STATE.with(|s| {
                    let mut state = s.borrow_mut();
                    let Some(app) = state.as_mut() else {
                        return false;
                    };
                    if !app.input.as_ref().is_some_and(|i| i.hwnd == msg.hwnd) {
                        return false;
                    }
                    app.end_edit(msg.wParam == 13);
                    SetFocus(hwnd);
                    true
                })
            {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        STATE.with(|state| state.borrow_mut().take());
        CoUninitialize();
    }
}

#[cfg(test)]
unsafe fn test_step(app: &mut App) {
    use std::sync::atomic::AtomicU32;
    static STEP: AtomicU32 = AtomicU32::new(0);
    let at = STEP.fetch_add(1, Ordering::Relaxed);
    let click = |x, y| {
        let point = (x + (y << 16)) as isize;
        PostMessageW(app.hwnd, WM_LBUTTONDOWN, 1, point);
        PostMessageW(app.hwnd, WM_LBUTTONUP, 0, point);
    };
    if std::env::var_os("RECLIP_SEEK_TEST").is_some() {
        match at {
            1 => click(146, 228),
            4 => click(708, 561),
            5 => click(559, 682),
            10 | 16 | 21 => {
                if let Some(p) = &mut app.player {
                    p.tick();
                    let expected = match at {
                        10 => 26.27,
                        16 => 44.54,
                        _ => 10.52,
                    };
                    println!("step {at}: {:.3} s, playing={}", p.position, p.playing);
                    if (p.position - expected).abs() < 0.4 && !p.playing {
                        fs::write(config::data_dir().join(at.to_string()), b"ok").unwrap();
                    }
                }
            }
            11 => {
                PostMessageW(app.hwnd, WM_LBUTTONDOWN, 1, 559 + (682 << 16));
                PostMessageW(app.hwnd, WM_MOUSEMOVE, 1, 789 + (608 << 16));
                PostMessageW(app.hwnd, WM_LBUTTONUP, 0, 925 + (608 << 16));
            }
            17 => click(244, 682),
            22 => click(708, 561),
            23 => click(559, 682),
            29 => {
                if let Some(p) = &mut app.player {
                    p.tick();
                    println!("playing seek: {:.3} s, playing={}", p.position, p.playing);
                    if (27.0..31.0).contains(&p.position) && p.playing {
                        fs::write(config::data_dir().join("playing"), b"ok").unwrap();
                    }
                }
                app.closing = true;
                PostMessageW(app.hwnd, WM_CLOSE, 0, 0);
            }
            _ => {}
        }
        return;
    }
    if std::env::var_os("RECLIP_STUDIO_DEMO").is_some() {
        match at {
            2 => click(140, 228),
            6 => {
                if let Some(p) = &mut app.player {
                    p.pause();
                    p.mute();
                }
            }
            7 => {
                click(401, 682);
            }
            8 => {
                PostMessageW(app.hwnd, WM_LBUTTONDOWN, 1, 34 + (680 << 16));
                PostMessageW(app.hwnd, WM_LBUTTONUP, 0, 207 + (672 << 16));
            }
            9 => {
                PostMessageW(app.hwnd, WM_LBUTTONDOWN, 1, 1086 + (680 << 16));
                PostMessageW(app.hwnd, WM_LBUTTONUP, 0, 881 + (672 << 16));
            }
            10 => {
                app.target = 2;
                click(791, 682);
            }
            12 => {
                if let Some(p) = &app.player {
                    println!(
                        "Studio: trim {:.2}–{:.2}, at {:.2}, waveform={}, thumbs={}",
                        p.from,
                        p.to,
                        p.position,
                        app.wave.len(),
                        app.thumbs.len()
                    );
                    if p.from > 9.
                        && p.from < 11.
                        && p.to > 47.
                        && p.to < 49.
                        && (p.position - 43.2).abs() < 0.2
                        && app.wave.len() == 320
                        && app.thumbs.len() == 3
                    {
                        // Capture the entire native test window, including MFPlay.
                        let hwnd = app.hwnd as usize;
                        thread::spawn(move || {
                            #[link(name = "user32")]
                            extern "system" {
                                fn PrintWindow(hwnd: HWND, dc: HDC, flags: u32) -> i32;
                            }
                            let mut pic = Canvas::new(1120, 826).unwrap();
                            if PrintWindow(hwnd as HWND, pic.dc, 3) != 0 {
                                // MFPlay owns the video rectangle. Ask the parent
                                // to paint its own pixels around that child HWND.
                                let (x, y, w, h) = SCREEN;
                                ExcludeClipRect(pic.dc, x, y, x + w, y + h);
                                SendMessageW(hwnd as HWND, WM_PRINTCLIENT, pic.dc as usize, 0);
                                GdiFlush();
                                pic.write("rc-studio-window.png");
                            }
                        });
                        fs::write(config::data_dir().join("edited"), b"ok").unwrap();
                    }
                }
            }
            13 => click(686, 99),
            14 => click(647, 99),
            15 => {
                if let Some(edit) = &app.input {
                    SetWindowTextW(edit.hwnd, wide("Studio renamed").as_ptr());
                    PostMessageW(edit.hwnd, WM_KEYDOWN, 13, 0);
                }
            }
            16 => click(132, 143),
            17 => {
                if let Some(edit) = &app.input {
                    SetWindowTextW(edit.hwnd, wide("renamed").as_ptr());
                    PostMessageW(edit.hwnd, WM_KEYDOWN, 13, 0);
                }
            }
            18 => {
                if app.clips.len() == 1
                    && app.clips[0].name == "Studio renamed"
                    && !app.catalog.get(&app.clips[0].path).favorite
                {
                    fs::write(config::data_dir().join("filtered"), b"ok").unwrap();
                }
                app.closing = true;
                PostMessageW(app.hwnd, WM_CLOSE, 0, 0);
            }
            _ => {}
        }
        return;
    }
    match at {
        0 => click(519, 31),
        3 => {
            PostMessageW(app.hwnd, WM_HOTKEY, (ID + 3) as usize, 0);
        }
        4 => click(1086, 33),
        6 => {
            if app.session.is_some() && app.bound && IsWindowVisible(app.hwnd) == 0 {
                if let Some(c) = &mut app.canvas {
                    c.write("rc-live.png");
                }
                PostMessageW(app.hwnd, WM_HOTKEY, ID as usize, 0);
            }
        }
        9 => restore(app.hwnd),
        11 => click(515, 32),
        13 => click(223, 100),
        15 => {
            if let Some(c) = &mut app.canvas {
                c.write("rc-library.png");
            }
            click(196, 220);
        }
        18 => {
            if let Some(c) = &mut app.canvas {
                c.write("rc-player.png");
            }
            if app.player.as_ref().is_some_and(|p| p.position > 0.05) {
                click(120, 741);
            }
        }
        19 => click(998, 740),
        24 => app.action(Tab(2), 0),
        25 => click(305, 115),
        26 => {
            if let Some(c) = &mut app.canvas {
                c.write("rc-english.png");
            }
            KillTimer(app.hwnd, 77);
            app.closing = true;
            PostMessageW(app.hwnd, WM_CLOSE, 0, 0);
        }
        _ => {}
    }
}
