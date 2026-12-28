use crate::{
    config::DURATIONS,
    draw::*,
    lang::{en, tr},
    ui::{
        Action::{self, *},
        App,
    },
};
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT};

pub fn time(t: f64) -> String {
    format!("{:02}:{:02}", t as u32 / 60, t as u32 % 60)
}
pub fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / 1073741824.)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / 1048576.)
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}
pub fn duration(s: u32) -> String {
    if en() {
        return match s {
            60 => "1 minute".into(),
            90 => "1 min 30 s".into(),
            120 | 300 | 600 => format!("{} minutes", s / 60),
            _ => format!("{s} seconds"),
        };
    }
    match s {
        60 => "1 minut".into(),
        90 => "1 min 30 s".into(),
        120 => "2 minute".into(),
        300 => "5 minute".into(),
        600 => "10 minute".into(),
        _ => format!("{s} secunde"),
    }
}
fn switch(c: &mut Canvas, x: i32, y: i32, on: bool) {
    c.box_((x, y, 40, 23), 12, if on { LIME } else { 0x41454f });
    c.box_(
        (x + if on { 20 } else { 3 }, y + 3, 17, 17),
        9,
        if on { BLACK } else { 0xebeff6 },
    );
}
impl App {
    fn hit(&mut self, area: Area, action: Action) -> bool {
        self.hits.push((area, action));
        self.hover == action
    }
    fn button(&mut self, c: &mut Canvas, area: Area, action: Action, text: &str, main: bool) {
        let hover = action != NoneYet && self.hit(area, action);
        let bg = if main {
            if hover {
                0xd2ff8d
            } else {
                LIME
            }
        } else if hover {
            0x343941
        } else {
            BTN
        };
        c.box_(area, 9, bg);
        if !main {
            c.outline(area, 9, 0x3a3e47);
        }
        c.center(
            area,
            text,
            14,
            if main {
                BLACK
            } else if action != NoneYet {
                WHITE
            } else {
                MUTED
            },
        );
    }
    pub fn render(&mut self, c: &mut Canvas) {
        c.clear();
        self.hits.clear();
        c.outline((0, 0, 1120, 826), 0, 0x30333b);
        c.box_((0, 68, 1120, 1), 0, LINE);
        c.logo();
        c.text((75, 11, 105, 44), "Reclip", 24, 2, WHITE, DT_LEFT);
        for (idx, x, title, icon) in [
            (0, 401, "Acasă", "\u{e80f}"),
            (1, 510, "Clipuri", "\u{e8b2}"),
            (2, 627, "Setări", "\u{e713}"),
        ] {
            let hover = self.hit((x, 0, 101, 68), Tab(idx));
            let col = if self.tab == idx {
                LIME
            } else if hover {
                WHITE
            } else {
                MUTED
            };
            c.icon(x + 24, 34, icon, 16, col);
            c.bold((x + 43, 12, 60, 44), title, 15, col);
            if self.tab == idx {
                c.box_((x + 2, 65, 97, 3), 1, LIME);
            }
        }
        for (x, icon, a) in [
            (971, "\u{e921}", Min),
            (1018, "\u{e922}", Max),
            (1065, "\u{e8bb}", Exit),
        ] {
            let hover = self.hit((x, 15, 42, 38), a);
            if hover {
                c.box_((x, 15, 42, 38), 7, if a == Exit { 0x9b3e4d } else { BTN });
            }
            c.icon(x + 21, 34, icon, 12, if hover { WHITE } else { MUTED });
        }
        let (mode, elapsed, _, bytes) =
            self.session.as_ref().map(|s| s.stats()).unwrap_or_default();
        if self.player.is_some() {
            self.play_view(c);
        } else if self.tab == 2 {
            self.options_view(c);
        } else {
            if self.tab == 0 {
                self.home(c, elapsed);
            }
            self.library_view(c);
        }
        c.box_((0, 781, 1120, 1), 0, LINE);
        c.icon(43, 804, "\u{e7f4}", 15, MUTED);
        c.label(
            (59, 789, 146, 28),
            &self
                .screen()
                .map(|s| s.label())
                .unwrap_or_else(|| "Ecran deconectat".into()),
            12,
            MUTED,
        );
        c.box_((210, 797, 1, 15), 0, LINE);
        c.icon(234, 804, "\u{e950}", 15, MUTED);
        let enc = if !mode.is_empty() {
            mode
        } else if self.settings.encoder == "Automat" {
            self.screen()
                .map(|s| match s.vendor {
                    0x1002 => "AMD · D3D11",
                    0x10de => "NVIDIA · D3D11",
                    0x8086 => "Intel · D3D11",
                    _ => "Automat",
                })
                .unwrap_or("Automat")
                .into()
        } else {
            self.settings.encoder.clone()
        };
        c.label((250, 789, 210, 28), &enc, 12, MUTED);
        if self.session.is_some() && self.toast.is_empty() {
            c.box_((565, 800, 7, 7), 4, LIME);
            c.label(
                (580, 789, 293, 28),
                &format!(
                    "{}    ·    {} {}",
                    tr("Captură activă"),
                    size(bytes as u64),
                    tr(if self.settings.disk_cache {
                        "video pe disc"
                    } else {
                        "video în RAM"
                    })
                ),
                12,
                LIME,
            );
        }
        let col = if self.hit((887, 784, 204, 40), OpenFolder) {
            WHITE
        } else {
            MUTED
        };
        c.icon(935, 804, "\u{eda2}", 14, col);
        c.text((949, 789, 137, 28), &self.disk, 12, 0, col, DT_RIGHT);
        if !self.toast.is_empty() {
            let a = (402, 785, 501, 37);
            self.hit(a, Dismiss);
            c.box_(a, 9, 0x30353d);
            c.outline(a, 9, 0x545b65);
            c.center((412, 785, 452, 37), &self.toast, 13, WHITE);
            c.icon(882, 803, "\u{e8bb}", 12, MUTED);
        }
        c.finish();
    }
    fn home(&mut self, c: &mut Canvas, elapsed: f64) {
        let live = self.session.is_some();
        let hero = (35, 96, 1050, 260);
        c.box_(hero, 17, 0x181b20);
        if self.art.is_none() {
            self.art = art();
        }
        if let Some(pic) = &self.art {
            c.image(pic, (295, 96, 790, 260), 17);
        }
        c.outline(hero, 17, 0x363c42);
        let (badge, ink, bg) = if live {
            (
                if elapsed >= 0.3 {
                    "CAPTURĂ ACTIVĂ"
                } else {
                    "SE PORNEȘTE…"
                },
                LIME,
                0x283225,
            )
        } else {
            ("CAPTURĂ OPRITĂ", 0xc6cbd5, 0x2b2e36)
        };
        c.box_((70, 135, 131, 24), 12, bg);
        c.box_((81, 144, 7, 7), 4, ink);
        c.text((95, 134, 105, 25), badge, 11, 2, ink, DT_LEFT);
        if live {
            c.bold(
                (214, 134, 180, 25),
                &format!(
                    "{}  /  {}",
                    time(elapsed),
                    time(self.settings.seconds as f64)
                ),
                14,
                LIME,
            );
        }
        c.text(
            (68, 170, 500, 51),
            "Reluare instantanee",
            39,
            2,
            WHITE,
            DT_LEFT,
        );
        let period = match self.settings.seconds {
            15 => "ultimele 15 secunde".into(),
            60 => "ultimul minut".into(),
            120 => "ultimele 2 minute".into(),
            300 => "ultimele 5 minute".into(),
            600 => "ultimele 10 minute".into(),
            n => format!("ultimele {n} de secunde"),
        };
        let hint = if en() {
            format!(
                "Save the last {} of gameplay with one shortcut.",
                duration(self.settings.seconds)
            )
        } else {
            format!("Salvează {period} de joc cu o singură tastă.")
        };
        c.label((70, 219, 530, 30), &hint, 15, 0xb9bec9);
        let start = (70, 270, 182, 46);
        let hover = self.hit(start, Record);
        let fill = if live {
            if hover {
                0x373b46
            } else {
                BTN
            }
        } else if hover {
            0xceff8b
        } else {
            LIME
        };
        c.box_(start, 9, fill);
        c.icon(
            100,
            293,
            if live { "\u{e71a}" } else { "\u{e768}" },
            15,
            if live { RED } else { BLACK },
        );
        c.bold(
            (118, 270, 132, 46),
            if live {
                "Oprește captura"
            } else {
                "Pornește captura"
            },
            15,
            if live { WHITE } else { BLACK },
        );
        let key = if live && !self.bound {
            "—".into()
        } else {
            self.settings.key()
        };
        let keyw = 16 + key.len() as i32 * 7;
        let a = (264, 270, 157 + keyw, 46);
        let ready = elapsed >= 0.3 && !self.saving;
        let hover = ready && self.hit(a, Save);
        let col = if ready { BLACK } else { 0x979da7 };
        c.box_(
            a,
            9,
            if hover {
                0xceff8b
            } else if ready {
                LIME
            } else {
                0x202329
            },
        );
        if !ready {
            c.outline(a, 9, LINE);
        }
        c.icon(290, 293, "\u{e896}", 16, col);
        c.bold(
            (307, 270, 104, 46),
            if self.saving {
                "Se salvează…"
            } else {
                "Salvează clip"
            },
            15,
            col,
        );
        c.outline(
            (406, 282, keyw, 23),
            5,
            if ready { 0x5f7c3b } else { 0x4b505c },
        );
        c.center((406, 282, keyw, 23), &key, 12, col);
        let h = self
            .screen()
            .map(|d| d.size(&self.settings).1)
            .unwrap_or_default();
        let sound = self.settings.sound;
        let mic = self.settings.mic;
        let tiles = [
            (
                "Durată clip",
                duration(self.settings.seconds),
                "\u{e81c}",
                Seconds,
            ),
            (
                "Calitate video",
                format!("{}p · {} FPS", h, self.settings.fps),
                "\u{e714}",
                Quality,
            ),
            (
                "Sunet sistem",
                if sound { "Activat" } else { "Oprit" }.into(),
                "\u{e767}",
                Sound,
            ),
            (
                "Microfon",
                if mic { "Activat" } else { "Oprit" }.into(),
                "\u{e720}",
                Mic,
            ),
        ];
        for (i, (title, value, icon, action)) in tiles.into_iter().enumerate() {
            let x = 35 + i as i32 * 266;
            let a = (x, 372, 252, 88);
            let hover = self.hit(a, action);
            c.box_(a, 13, if hover { 0x202429 } else { PANEL });
            c.outline(a, 13, if hover { 0x444952 } else { LINE });
            c.icon(x + 30, 416, icon, 21, LIME);
            c.label((x + 57, 393, 153, 22), title, 13, MUTED);
            c.bold((x + 57, 414, 149, 25), &value, 16, WHITE);
            if i < 2 {
                c.icon(x + 225, 416, "\u{e70d}", 12, MUTED);
            } else {
                switch(c, x + 194, 405, if i == 2 { sound } else { mic });
            }
        }
    }
    fn library_view(&mut self, c: &mut Canvas) {
        let home = self.tab == 0;
        let top = if home { 534 } else { 151 };
        if home {
            c.bold((35, 480, 340, 48), "Clipuri recente", 21, WHITE);
            if self.hit((968, 485, 116, 38), Tab(1)) {
                c.box_((968, 485, 116, 38), 9, 0x232922);
            }
            c.bold((982, 483, 76, 40), "Vezi toate", 14, LIME);
            c.icon(1065, 503, "\u{e72a}", 14, LIME);
        } else {
            c.bold((35, 92, 233, 47), "Clipurile mele", 30, WHITE);
            c.label(
                (274, 100, 230, 35),
                &format!(
                    "{}    ·    {}",
                    self.clips.len(),
                    size(self.clips.iter().map(|v| v.size).sum())
                ),
                13,
                MUTED,
            );
            let last = self.clips.len().saturating_sub(1) / 6;
            if last > 0 {
                if self.page > 0 {
                    self.button(c, (622, 98, 48, 38), Prev, "←", false);
                }
                c.center(
                    (675, 98, 75, 38),
                    &format!("{} / {}", self.page + 1, last + 1),
                    14,
                    MUTED,
                );
                if self.page < last {
                    self.button(c, (752, 98, 48, 38), Next, "→", false);
                }
            }
            self.hit((842, 97, 47, 42), Reload);
            c.icon(866, 117, "\u{e72c}", 17, MUTED);
            self.button(
                c,
                (902, 96, 183, 42),
                OpenFolder,
                "Deschide folderul",
                false,
            );
        }
        if self.clips.is_empty() {
            let a = (35, top, 1050, 755 - top);
            c.box_(a, 14, 0x15171b);
            c.outline(a, 14, 0x31353d);
            let mid = (top + 755) / 2;
            c.box_((532, mid - 57, 56, 56), 16, 0x23262c);
            c.icon(560, mid - 29, "\u{e8b2}", 27, 0xabb2bf);
            c.center((300, mid + 7, 520, 30), "Niciun clip salvat", 17, WHITE);
            let hint = if self.session.is_some() && !self.bound {
                String::from("Folosește „Salvează clip” pentru a păstra primul moment.")
            } else if en() {
                let key = self.settings.key();
                if self.session.is_some() {
                    format!("Press {key} in game to save your first clip.")
                } else {
                    format!("Start capture and press {key} in game. Your clips will appear here.")
                }
            } else if self.session.is_some() {
                format!(
                    "Apasă {} în joc pentru a salva primul clip.",
                    self.settings.key()
                )
            } else {
                format!(
                    "Pornește captura și apasă {} în joc. Clipurile tale vor apărea aici.",
                    self.settings.key()
                )
            };
            c.text((180, mid + 36, 760, 26), &hint, 14, 0, MUTED, DT_CENTER);
            return;
        }
        let offset = if home { 0 } else { 6 * self.page };
        for i in 0..(if home { 3 } else { 6 }) {
            let id = i + offset;
            if id >= self.clips.len() {
                break;
            }
            let (x, y) = (35 + i as i32 % 3 * 355, top + i as i32 / 3 * 244);
            let a = (x, y, 340, 220);
            let hover = self.hit(a, Clip(id));
            let clip = &self.clips[id];
            c.box_(a, 13, PANEL);
            if let Some(pic) = self.thumbs.get(&clip.path) {
                c.image(pic, (x, y, 340, 164), 13);
            } else {
                c.box_((x, y, 340, 164), 13, 0x0b0d11);
            }
            c.box_((x, y + 152, 340, 15), 0, PANEL);
            c.outline(a, 13, if hover { LIME } else { LINE });
            c.box_(
                (x + 147, y + 53, 46, 46),
                23,
                if hover { LIME } else { 0x15191d },
            );
            c.icon(
                x + 171,
                y + 76,
                "\u{e768}",
                19,
                if hover { BLACK } else { WHITE },
            );
            c.box_((x + 276, y + 117, 53, 24), 6, 0x14171b);
            c.center((x + 276, y + 117, 53, 24), &time(clip.len), 12, WHITE);
            c.bold((x + 15, y + 161, 292, 24), &clip.name, 15, WHITE);
            c.label(
                (x + 15, y + 183, 276, 24),
                &format!("{}   ·   {}", clip.date, size(clip.size)),
                13,
                MUTED,
            );
            c.icon(x + 314, y + 185, "\u{e72a}", 15, MUTED);
        }
    }
    fn options_view(&mut self, c: &mut Canvas) {
        let s = self.settings.clone();
        c.bold((35, 92, 350, 50), "Setări", 30, WHITE);
        self.button(
            c,
            (220, 98, 210, 38),
            Language,
            if s.english {
                "English  /  Română"
            } else {
                "Română  /  English"
            },
            false,
        );
        c.text(
            (450, 95, 635, 44),
            if self.session.is_none() {
                "Modificările se salvează automat."
            } else {
                "Oprește captura pentru a modifica sursele și scurtătura."
            },
            13,
            0,
            MUTED,
            DT_RIGHT,
        );
        for (a, icon, title) in [
            ((35, 157, 516, 500), "\u{e714}", "Captură video"),
            ((569, 157, 516, 180), "\u{e767}", "Audio"),
            ((569, 353, 516, 304), "\u{e765}", "Comenzi și aplicație"),
            ((35, 673, 1050, 76), "\u{e8b7}", "Folderul clipurilor"),
        ] {
            c.box_(a, 13, PANEL);
            c.outline(a, 13, LINE);
            c.icon(
                a.0 + 34,
                a.1 + if a.1 == 673 { 38 } else { 32 },
                icon,
                21,
                LIME,
            );
            c.bold(
                (a.0 + 61, a.1 + 12, 359, if a.1 == 673 { 25 } else { 38 }),
                title,
                if a.1 == 673 { 16 } else { 21 },
                WHITE,
            );
        }
        c.label((58, 212, 200, 24), "Ecran înregistrat", 14, WHITE);
        let screen = self
            .screen()
            .map(|d| {
                d.label()
                    + if d.x == 0 && d.y == 0 {
                        tr(" (principal)")
                    } else {
                        ""
                    }
            })
            .unwrap_or_else(|| "Ecran deconectat".into());
        let res = if s.height == 0 {
            "Nativă".into()
        } else {
            format!("{} {}p", if en() { "Max" } else { "Maxim" }, s.height)
        };
        for (i, (label, value, action)) in [
            ("", screen, Monitor),
            ("Durată clip", duration(s.seconds), Seconds),
            ("Rezoluție", res, Resolution),
            ("Cadre pe secundă", format!("{} FPS", s.fps), Fps),
            ("Rată de biți", format!("{} Mbps", s.mbps), Bitrate),
            ("Codificator", s.encoder.clone(), Encoder),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 244 + i as i32 * 50;
            let x = if i == 0 { 58 } else { 332 };
            let a = (x, y, 528 - x, 38);
            c.label((58, y, 268, 38), label, 14, WHITE);
            let hover = self.hit(a, action);
            c.box_(a, 8, BTN);
            c.outline(a, 8, if hover { MUTED } else { 0x393d46 });
            c.label((x + 12, y, 528 - x - 38, 38), &value, 14, WHITE);
            c.icon(505, y + 19, "\u{e70d}", 12, MUTED);
        }
        for (x, y, name, val, action) in [
            (58, 568, "Include cursorul", s.cursor, Cursor),
            (
                58,
                611,
                "Istoric pe disc (SSD) în loc de RAM",
                s.disk_cache,
                DiskCache,
            ),
            (592, 227, "Sunetul sistemului", s.sound, Sound),
            (
                592,
                260,
                "Exclude Discord",
                s.exclude_discord,
                ExcludeDiscord,
            ),
            (592, 293, "Microfon", s.mic, Mic),
            (592, 501, "Notificare la salvare", s.notify, Notify),
            (592, 534, "Sunet la salvare", s.save_sound, Chime),
            (592, 600, "Pornește captura cu Windows", self.login, Login),
            (
                592,
                567,
                "Minimizează lângă ceas",
                s.minimize_to_tray,
                ToTray,
            ),
        ] {
            self.hit((x, y - 16, 470, 32), action);
            c.label((x, y - 20, 400, 40), name, 14, WHITE);
            switch(c, x + 430, y - 11, val);
        }
        c.label(
            (58, 628, 470, 22),
            if s.disk_cache {
                "Scriere continuă în %LOCALAPPDATA%\\Reclip\\temp-rust"
            } else {
                "Se înregistrează tot ecranul selectat."
            },
            12,
            MUTED,
        );
        c.label(
            (592, 309, 470, 24),
            if s.exclude_discord {
                "Doar Discord desktop. Versiunea web rămâne audibilă."
            } else {
                "Se folosesc dispozitivele audio implicite din Windows."
            },
            12,
            MUTED,
        );
        c.label((592, 419, 230, 40), "Salvează un clip", 14, WHITE);
        let key = s.key();
        self.button(
            c,
            (858, 419, 204, 40),
            Key,
            if self.listening {
                "Apasă o tastă…"
            } else {
                &key
            },
            self.listening,
        );
        c.label(
            (592, 464, 470, 24),
            if self.listening {
                "F1–F11 sau Ctrl / Alt și o tastă. Esc anulează."
            } else {
                "Apasă butonul pentru a schimba scurtătura globală."
            },
            13,
            MUTED,
        );
        self.hit((592, 617, 234, 37), Log);
        c.bold(
            (592, 617, 310, 37),
            "Deschide jurnalul aplicației",
            13,
            MUTED,
        );
        c.label((96, 711, 733, 24), &s.folder.to_string_lossy(), 13, MUTED);
        self.button(c, (865, 691, 197, 40), Folder, "Schimbă folderul", false);
    }
    fn play_view(&mut self, c: &mut Canvas) {
        let p = self.player.as_ref().unwrap();
        let (len, pos, start, end, playing) = (p.clip.len, p.position, p.from, p.to, p.playing);
        c.bold(
            (92, 84, 534, 46),
            &format!("{}    ·    {}", p.clip.name, p.clip.date),
            21,
            WHITE,
        );
        self.hit((35, 84, 42, 46), Back);
        c.icon(56, 107, "\u{e72b}", 18, MUTED);
        self.hit((780, 84, 168, 46), Reveal);
        c.center((780, 84, 168, 46), "Arată în folder", 14, MUTED);
        self.hit((963, 84, 120, 46), Delete);
        c.center((963, 84, 120, 46), "Șterge", 14, RED);
        c.box_((35, 142, 1050, 492), 10, 0x060709);
        self.hit((35, 642, 52, 40), Pause);
        c.icon(
            59,
            662,
            if playing { "\u{e769}" } else { "\u{e768}" },
            19,
            LIME,
        );
        self.hit((88, 644, 871, 36), Seek);
        let px = |v: f64| (v / len.max(0.001) * 855.).clamp(0., 855.) as i32;
        c.box_((96, 660, 855, 4), 2, 0x40434c);
        c.box_((96 + px(start), 660, px(end) - px(start), 4), 2, 0x87c457);
        c.box_((89 + px(pos), 655, 14, 14), 7, LIME);
        c.center(
            (964, 642, 120, 40),
            &format!("{} / {}", time(pos), time(len)),
            14,
            MUTED,
        );
        c.box_((35, 692, 1050, 68), 13, PANEL);
        c.icon(65, 726, "\u{e8c6}", 19, LIME);
        self.button(
            c,
            (91, 706, 174, 40),
            MarkIn,
            &format!(
                "{}    {}.{:01}",
                tr("Început"),
                time(start),
                (start * 10.) as u64 % 10
            ),
            false,
        );
        self.button(
            c,
            (275, 706, 174, 40),
            MarkOut,
            &format!(
                "{}    {}.{:01}",
                tr("Sfârșit"),
                time(end),
                (end * 10.) as u64 % 10
            ),
            false,
        );
        self.button(c, (459, 706, 118, 40), Reset, "Resetează", false);
        let can = !self.trimming && (start > 0.01 || end < len - 0.01);
        self.button(
            c,
            (865, 706, 201, 40),
            if can { Trim } else { NoneYet },
            if self.trimming {
                "Se exportă…"
            } else {
                "Salvează decupaj"
            },
            can,
        );
    }
}
pub fn duration_list() -> Vec<String> {
    DURATIONS.into_iter().map(duration).collect()
}
