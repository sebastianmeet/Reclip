use crate::{
    config::DURATIONS,
    draw::*,
    lang::{en, tr},
    studio::{LIMITS, PAGE, SCREEN, TRACK},
    ui::{
        Action::{self, *},
        App,
    },
};
use windows_sys::Win32::Graphics::Gdi::{DT_LEFT, DT_RIGHT};

const SIDE: u32 = 0x17161d;
const GOLD: u32 = 0xffd48a;
pub fn time(t: f64) -> String {
    format!("{:02}:{:02}", t as u32 / 60, t as u32 % 60)
}
pub fn precise(t: f64) -> String {
    let tenths = (t * 10.).round() as u64;
    format!("{}.{}", time(tenths as f64 / 10.), tenths % 10)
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
    match s {
        60 => "1 min".into(),
        90 => "1 min 30 s".into(),
        120 | 300 | 600 => format!("{} {}", s / 60, if en() { "minutes" } else { "minute" }),
        _ => format!("{} {}", s, if en() { "seconds" } else { "secunde" }),
    }
}
pub fn duration_list() -> Vec<String> {
    DURATIONS.into_iter().map(duration).collect()
}
fn short(s: u32) -> String {
    if s % 60 == 0 {
        format!("{} min", s / 60)
    } else {
        format!("{s} s")
    }
}
impl App {
    fn hit(&mut self, area: Area, action: Action) -> bool {
        if action != NoneYet {
            self.hits.push((area, action));
        }
        self.hover == action && action != NoneYet
    }
    fn button(&mut self, c: &mut Canvas, a: Area, action: Action, text: &str, main: bool) {
        let hot = self.hit(a, action);
        let bg = match (main, hot) {
            (true, true) => 0xd1c1ff,
            (true, false) => ACCENT,
            (false, true) => 0x353241,
            _ => BTN,
        };
        c.box_(a, 9, bg);
        if !main {
            c.outline(a, 9, if hot { 0x615878 } else { 0x3b3945 });
        }
        c.center(
            a,
            text,
            14,
            if main {
                BLACK
            } else if action == NoneYet {
                MUTED
            } else {
                WHITE
            },
        );
    }
    fn glyph(&mut self, c: &mut Canvas, x: i32, y: i32, action: Action, glyph: &str, ink: u32) {
        let a = (x - 17, y - 17, 34, 34);
        let hover = self.hit(a, action);
        if hover {
            c.box_(a, 8, if action == Exit { 0xa12946 } else { 0x383544 });
        }
        c.icon(x, y, glyph, 17, if hover { WHITE } else { ink });
    }
    pub fn render(&mut self, c: &mut Canvas) {
        self.hits.clear();
        c.clear();
        let (mode, elapsed, _, bytes) =
            self.session.as_ref().map(|s| s.stats()).unwrap_or_default();
        let live = self.session.is_some();
        c.box_((0, 0, 1120, 68), 0, SIDE);
        c.logo();
        c.text((75, 9, 82, 48), "Reclip", 24, 2, WHITE, DT_LEFT);
        c.box_((168, 24, 1, 21), 0, 0x454350);
        c.bold((188, 10, 110, 48), "Studio", 17, 0xd4cede);
        let ink = if live { MINT } else { MUTED };
        c.box_((316, 30, 8, 8), 4, ink);
        let status = if live && elapsed < 0.3 {
            tr("SE PORNEȘTE…").into()
        } else {
            format!(
                "{}   ·   {}",
                time(elapsed),
                if self.settings.disk_cache {
                    "SSD"
                } else {
                    "RAM"
                }
            )
        };
        c.bold((335, 13, 110, 42), &status, 14, ink);
        self.button(
            c,
            (446, 15, 153, 38),
            Record,
            if live {
                "Oprește captura"
            } else {
                "Pornește captura"
            },
            !live,
        );
        self.button(
            c,
            (611, 15, 136, 38),
            if live && !self.saving { Save } else { NoneYet },
            if self.saving {
                "Se salvează…"
            } else {
                "Salvează clip"
            },
            live && !self.saving,
        );
        self.glyph(c, 767, 34, Quick, "\u{e70d}", ACCENT);
        self.button(c, (790, 15, 111, 38), Mark, "Marchează", false);
        if self.tab == 2 {
            self.glyph(c, 934, 34, Tab(0), "\u{e72b}", ACCENT);
        } else {
            self.glyph(c, 934, 34, Tab(2), "\u{e713}", MUTED);
        }
        for (x, a, icon) in [
            (991, Min, "\u{e921}"),
            (1037, Max, "\u{e922}"),
            (1084, Exit, "\u{e8bb}"),
        ] {
            self.glyph(c, x, 34, a, icon, MUTED);
        }
        if self.tab == 2 {
            self.options(c);
        } else {
            self.library(c);
            self.preview(c);
            c.box_((0, 590, 1120, 190), 0, PANEL);
            c.box_((0, 590, 1120, 1), 0, LINE);
            if self.player.is_some() {
                self.timeline(c);
            } else {
                self.shortcuts_view(c, elapsed);
            }
        }
        c.box_((0, 67, 1120, 1), 0, LINE);
        c.box_((0, 780, 1120, 1), 0, LINE);
        let encoder = if mode.is_empty() {
            tr(&self.settings.encoder)
        } else {
            &mode
        };
        let status = if live {
            format!("{encoder}   ·   {}", size(bytes as u64))
        } else {
            encoder.to_owned()
        };
        if self.toast.is_empty() {
            c.icon(32, 803, "\u{e950}", 16, MUTED);
            c.label((50, 784, 209, 38), &status, 13, MUTED);
            if self.upload.is_some() || self.uploaded.is_some() {
                let label = if self.upload.is_some() {
                    format!("YouTube  {}%   ·   {}", self.progress, tr("Anulează"))
                } else if let Some(r) = &self.uploaded {
                    if r.unlisted {
                        r.link()
                    } else {
                        tr("Privat · Deschide YouTube Studio").into()
                    }
                } else {
                    String::new()
                };
                let hot = self.hit((278, 783, 340, 40), YoutubeStatus);
                c.center(
                    (278, 783, 340, 40),
                    &label,
                    14,
                    if hot { WHITE } else { ACCENT },
                );
            } else {
                let monitor = self
                    .screen()
                    .map(|s| s.label())
                    .unwrap_or_else(|| tr("Ecran deconectat").into());
                c.label(
                    (280, 783, 340, 40),
                    &format!("{monitor}   ·   {} FPS", self.settings.fps),
                    13,
                    MUTED,
                );
            }
        } else {
            let width = if self.last_export.is_some() { 675 } else { 852 };
            self.hit((20, 783, width, 40), Dismiss);
            c.box_((20, 783, width, 40), 7, 0x302c3e);
            c.center((30, 783, width - 20, 40), &self.toast, 13, WHITE);
        }
        if self.last_export.is_some() {
            let hot = self.hit((700, 783, 176, 40), CopyClip);
            c.icon(718, 803, "\u{e8c8}", 15, ACCENT);
            c.bold(
                (736, 783, 140, 40),
                "Copiază exportul",
                13,
                if hot { WHITE } else { ACCENT },
            );
        }
        let col = if self.hit((878, 783, 218, 40), OpenFolder) {
            WHITE
        } else {
            MUTED
        };
        c.icon(907, 803, "\u{eda2}", 16, col);
        c.text((921, 783, 170, 40), &self.disk, 13, 0, col, DT_RIGHT);
        c.outline((0, 0, 1120, 826), 0, LINE);
        c.finish();
    }
    fn library(&mut self, c: &mut Canvas) {
        c.box_((0, 68, 298, 522), 0, SIDE);
        c.box_((297, 68, 1, 522), 0, LINE);
        c.text((23, 78, 175, 42), "Bibliotecă", 22, 2, WHITE, DT_LEFT);
        self.glyph(c, 223, 100, Reload, "\u{e72c}", MUTED);
        self.glyph(c, 263, 100, OpenFolder, "\u{e8b7}", MUTED);
        let search = (18, 124, 261, 37);
        let hot = self.hit(search, Search);
        c.box_(search, 9, BG);
        c.outline(search, 9, if hot { ACCENT } else { LINE });
        c.icon(37, 142, "\u{e721}", 15, MUTED);
        if self.query.is_empty() {
            c.label((54, 124, 159, 37), "Caută un clip", 14, MUTED);
            c.center((211, 124, 62, 37), "Ctrl+F", 12, MUTED);
        } else {
            c.label((54, 124, 191, 37), &self.query, 14, WHITE);
            self.glyph(c, 260, 142, ClearSearch, "\u{e8bb}", MUTED);
        }
        for (x, filter, title) in [(23, false, "Toate"), (148, true, "Favorite")] {
            let hot = self.hit((x, 163, 120, 37), Filter(filter));
            let color = if self.favorites == filter {
                ACCENT
            } else if hot {
                WHITE
            } else {
                MUTED
            };
            if filter {
                c.icon(x + 8, 181, "\u{e734}", 15, color);
            }
            let label = if self.favorites == filter {
                format!("{} ({})", tr(title), self.clips.len())
            } else {
                tr(title).into()
            };
            c.bold(
                (x + if filter { 23 } else { 0 }, 162, 115, 37),
                &label,
                14,
                color,
            );
        }
        let active = self.current().map(|v| v.path.clone());
        let first = self.page * PAGE;
        for (i, clip) in self.clips.iter().enumerate().skip(first).take(PAGE) {
            let y = 202 + ((i - first) * 68) as i32;
            let rect = (14, y, 269, 62);
            self.hits.push((rect, Clip(i)));
            if Some(&clip.path) == active.as_ref() {
                c.box_(rect, 10, 0x292436);
                c.outline(rect, 10, 0x8067b9);
            } else if self.hover == Clip(i) {
                c.box_(rect, 10, BTN);
            }
            let thumb = (22, y + 7, 86, 48);
            if let Some(pic) = self.thumbs.get(&clip.path) {
                c.image(pic, thumb, 6);
            } else {
                c.box_(thumb, 6, BG);
                c.icon(65, y + 30, "\u{e8b2}", 18, MUTED);
            }
            c.box_((62, y + 34, 43, 18), 4, 0x13131b);
            c.center((62, y + 34, 43, 18), &time(clip.len), 11, WHITE);
            let fav = self.catalog.get(&clip.path).favorite;
            c.bold(
                (119, y + 7, if fav { 130 } else { 155 }, 24),
                &clip.name,
                14,
                WHITE,
            );
            if fav {
                c.icon(264, y + 19, "\u{e735}", 13, GOLD);
            }
            c.label(
                (119, y + 31, 157, 23),
                &format!("{}  ·  {}", clip.date, size(clip.size)),
                12,
                MUTED,
            );
        }
        if self.clips.is_empty() {
            c.icon(148, 321, "\u{e8b2}", 32, 0x777182);
            c.center(
                (18, 352, 260, 37),
                if self.query.is_empty() && !self.favorites {
                    "Niciun clip salvat"
                } else {
                    "Niciun rezultat"
                },
                15,
                MUTED,
            );
        }
        let pages = self.clips.len().div_ceil(PAGE).max(1);
        if self.page > 0 {
            self.glyph(c, 46, 565, Prev, "\u{e76b}", WHITE);
        }
        if self.page + 1 < pages {
            self.glyph(c, 251, 565, Next, "\u{e76c}", WHITE);
        }
        c.center(
            (92, 546, 114, 38),
            &format!("{}   /   {}", self.page + 1, pages),
            13,
            MUTED,
        );
    }
    fn preview(&mut self, c: &mut Canvas) {
        let Some(clip) = self.current().cloned() else {
            c.bold((330, 80, 460, 39), "Reluare instantanee", 20, WHITE);
            if self.art.is_none() {
                self.art = art().map(|mut pic| {
                    for p in pic.data_mut().as_chunks_mut::<4>().0 {
                        let l = (p[1] as u16 * 2 + p[2] as u16) / 3;
                        p[0] = (l * 7 / 6 + 7).min(255) as u8;
                        p[1] = (l * 79 / 100) as u8;
                        p[2] = (l * 95 / 100) as u8;
                    }
                    pic
                });
            }
            if let Some(pic) = &self.art {
                c.image(pic, (324, 130, 770, 254), 14);
            }
            c.center((327, 405, 755, 40), "Niciun clip selectat", 23, WHITE);
            c.center(
                (337, 449, 737, 34),
                if self.session.is_some() {
                    "Folosește „Salvează clip” pentru a păstra primul moment."
                } else {
                    "Pornește captura sau deschide folderul clipurilor."
                },
                15,
                MUTED,
            );
            self.button(
                c,
                (600, 501, 212, 40),
                OpenFolder,
                "Deschide folderul",
                false,
            );
            return;
        };
        c.bold((323, 79, 303, 40), &clip.name, 19, WHITE);
        self.glyph(c, 647, 99, Rename, "\u{e70f}", MUTED);
        let star = self.catalog.get(&clip.path).favorite;
        self.glyph(
            c,
            686,
            99,
            Star,
            if star { "\u{e735}" } else { "\u{e734}" },
            if star { GOLD } else { MUTED },
        );
        if self.player.is_some() {
            self.glyph(c, 750, 99, Reveal, "\u{e8b7}", MUTED);
            self.glyph(c, 794, 99, Delete, "\u{e74d}", RED);
        }
        self.button(
            c,
            (921, 81, 169, 36),
            Youtube,
            if self.upload.is_some() {
                "YouTube · Anulează"
            } else {
                "YouTube  ↗"
            },
            false,
        );
        c.box_(SCREEN, 10, 0x08080a);
        if self.player.is_none() {
            if let Some(pic) = self.thumbs.get(&clip.path) {
                c.image(pic, SCREEN, 10);
            }
            let hover = self.hit(SCREEN, Clip(self.page * PAGE));
            c.box_((678, 300, 60, 60), 30, if hover { ACCENT } else { WHITE });
            c.icon(709, 330, "\u{e768}", 25, BLACK);
            self.hit((602, 541, 210, 40), Clip(self.page * PAGE));
            c.center((602, 541, 210, 40), "Redă și editează", 15, ACCENT);
            c.label((348, 541, 200, 40), &time(clip.len), 14, MUTED);
            c.text(
                (875, 541, 193, 40),
                &size(clip.size),
                14,
                0,
                MUTED,
                DT_RIGHT,
            );
            return;
        }
        let p = self.player.as_ref().unwrap();
        let (pos, playing, muted) = (p.position, p.playing, p.muted);
        c.bold(
            (349, 542, 202, 38),
            &format!("{}   /   {}", time(pos), time(clip.len)),
            14,
            WHITE,
        );
        self.glyph(c, 652, 561, PrevMark, "\u{e892}", MUTED);
        let hot = self.hit((686, 540, 43, 42), Pause);
        c.box_((690, 543, 36, 36), 18, if hot { ACCENT } else { WHITE });
        c.icon(
            708,
            561,
            if playing { "\u{e769}" } else { "\u{e768}" },
            16,
            BLACK,
        );
        self.glyph(c, 764, 561, NextMark, "\u{e893}", MUTED);
        self.glyph(
            c,
            1006,
            561,
            Mute,
            if muted { "\u{e74f}" } else { "\u{e767}" },
            MUTED,
        );
        self.glyph(c, 1050, 561, Back, "\u{e8bb}", MUTED);
    }
    fn shortcuts_view(&mut self, c: &mut Canvas, elapsed: f64) {
        c.icon(37, 621, "\u{e765}", 18, ACCENT);
        c.bold((60, 600, 200, 42), "Salvare rapidă", 17, WHITE);
        let source = if self.settings.exclude_discord && self.settings.sound {
            tr("Discord exclus")
        } else if self.settings.sound {
            tr("Sunet sistem")
        } else if self.settings.mic {
            tr("Microfon")
        } else {
            tr("Fără sunet")
        };
        c.text(
            (307, 600, 779, 42),
            &format!(
                "{}    ·    {} / {}",
                source,
                time(elapsed),
                time(self.settings.seconds as f64)
            ),
            14,
            0,
            MUTED,
            DT_RIGHT,
        );
        for (i, text) in [
            short(self.settings.seconds),
            short(120),
            short(30),
            tr("Marchează").into(),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 28 + 269 * i as i32;
            let a = (x, 653, 257, 89);
            let hot = self.hit(a, if i == 3 { Mark } else { QuickSave(i) });
            c.box_(a, 11, if hot { 0x353043 } else { BTN });
            c.outline(a, 11, if hot { ACCENT } else { 0x35333f });
            c.icon(
                x + 32,
                697,
                if i == 3 { "\u{e7c1}" } else { "\u{e896}" },
                21,
                if i == 3 { GOLD } else { ACCENT },
            );
            c.bold((x + 61, 667, 175, 28), &text, 17, WHITE);
            let key = self.settings.shortcut(i);
            let conflict = self.session.is_some() && !self.bindings[i] && key != "—";
            c.label(
                (x + 61, 696, 184, 28),
                &key,
                14,
                if conflict { RED } else { MUTED },
            );
        }
        c.center(
            (25, 746, 1070, 28),
            "Se salvează doar istoricul disponibil.",
            12,
            MUTED,
        );
    }
    fn timeline(&mut self, c: &mut Canvas) {
        let p = self.player.as_ref().unwrap();
        let (len, pos, from, to) = (p.clip.len, p.position, p.from, p.to);
        let marks = self.catalog.get(&p.clip.path).marks;
        c.icon(38, 614, "\u{e8c6}", 18, WHITE);
        c.bold((59, 597, 109, 34), "Decupare", 16, WHITE);
        c.label(
            (173, 597, 164, 34),
            &format!("{}: {}", tr("Durată"), precise(to - from)),
            14,
            MUTED,
        );
        self.glyph(c, 342, 614, Reset, "\u{e7a7}", MUTED);
        if !marks.is_empty() {
            self.hit((916, 596, 180, 34), NextMark);
            c.text(
                (916, 596, 173, 34),
                &format!("{}: {}", tr("Marcaje"), marks.len()),
                14,
                1,
                GOLD,
                DT_RIGHT,
            );
        }
        let (x, w) = TRACK;
        let px = |t: f64| x + (w as f64 * (t / len).clamp(0., 1.)).round() as i32;
        for i in 0..=6 {
            let t = i as f64 * len / 6.;
            c.center(
                ((px(t) - 32).clamp(13, 1043), 628, 64, 25),
                &time(t),
                12,
                MUTED,
            );
        }
        c.box_((x, 658, w, 49), 6, 0x292633);
        let left = px(from);
        let right = px(to);
        c.box_((left, 658, right - left, 49), 4, 0x423557);
        if self.wave.is_empty() {
            c.box_((x, 681, w, 2), 1, 0x9383b5);
        } else {
            for (i, &value) in self.wave.iter().enumerate() {
                let bx = x + (i as i32 * w) / self.wave.len() as i32;
                let h = (value as i32 * 20 / 100).max(1);
                c.box_(
                    (bx, 682 - h, 2, h * 2),
                    0,
                    if (left..right).contains(&bx) {
                        0xd2bbff
                    } else {
                        0x796d91
                    },
                );
            }
        }
        self.hit((x - 6, 653, w + 12, 60), Seek);
        if right - left > 2 {
            c.outline((left, 657, right - left, 51), 4, ACCENT);
        }
        for ms in marks {
            let at = px(ms as f64 / 1000.);
            c.box_((at, 658, 1, 47), 0, GOLD);
            c.center((at - 11, 645, 22, 22), "◆", 15, GOLD);
            self.hit((at - 7, 646, 15, 60), Jump(ms));
        }
        // Keep both handles reachable even for a sub-second selection on a
        // ten-minute clip, where the two bounds can share a screen pixel.
        let gap = (16 - (right - left)).max(0);
        for (at, action) in [(left - gap / 2, DragIn), (right + (gap + 1) / 2, DragOut)] {
            let hover = self.hit((at - 7, 657, 15, 52), action);
            c.box_((at - 6, 657, 13, 51), 4, if hover { WHITE } else { ACCENT });
            c.box_((at - 1, 673, 3, 18), 1, 0x49377d);
        }
        c.box_((px(pos) - 1, 653, 2, 59), 0, WHITE);
        c.box_((px(pos) - 5, 652, 10, 6), 2, WHITE);
        self.button(
            c,
            (28, 725, 160, 38),
            MarkIn,
            &format!("{}    {}", tr("Început"), precise(from)),
            false,
        );
        self.button(
            c,
            (198, 725, 160, 38),
            MarkOut,
            &format!("{}    {}", tr("Sfârșit"), precise(to)),
            false,
        );
        self.button(c, (370, 725, 116, 38), Reset, "Resetează", false);
        c.text(
            (502, 725, 211, 38),
            "Țintă pentru chat",
            14,
            0,
            MUTED,
            DT_RIGHT,
        );
        let mb = LIMITS[self.target];
        let label = if mb == 0 {
            tr("Fără limită").into()
        } else {
            format!("{mb} MB")
        };
        self.button(
            c,
            (731, 725, 136, 38),
            Target,
            &format!("{label}   ▾"),
            false,
        );
        let can = !self.trimming && to - from >= 0.19;
        self.button(
            c,
            (879, 724, 213, 40),
            if can { Trim } else { NoneYet },
            if self.trimming {
                "Se exportă…"
            } else {
                "Exportă selecția"
            },
            can,
        );
    }
    fn options(&mut self, c: &mut Canvas) {
        let s = self.settings.clone();
        self.glyph(c, 43, 111, Tab(0), "\u{e72b}", ACCENT);
        c.bold((73, 86, 141, 48), "Setări", 27, WHITE);
        self.button(
            c,
            (220, 93, 186, 37),
            Language,
            if en() {
                "English  /  Română"
            } else {
                "Română  /  English"
            },
            false,
        );
        c.text(
            (430, 90, 660, 45),
            if self.session.is_some() {
                "Oprește captura pentru a modifica sursele și scurtătura."
            } else {
                "Modificările se salvează automat."
            },
            14,
            0,
            MUTED,
            DT_RIGHT,
        );
        for (a, icon, title) in [
            ((29, 149, 522, 517), "\u{e714}", "Captură video"),
            ((569, 149, 522, 181), "\u{e767}", "Audio"),
            ((569, 343, 522, 323), "\u{e765}", "Comenzi și aplicație"),
            ((29, 680, 1062, 81), "\u{e8b7}", "Folderul clipurilor"),
        ] {
            c.box_(a, 13, PANEL);
            c.outline(a, 13, LINE);
            c.icon(a.0 + 34, a.1 + 30, icon, 20, ACCENT);
            c.bold(
                (a.0 + 59, a.1 + 11, 340, 36),
                title,
                if a.1 == 680 { 16 } else { 20 },
                WHITE,
            );
        }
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
            .unwrap_or_else(|| tr("Ecran deconectat").into());
        let res = match s.height {
            720 => "Maxim 720p",
            1080 => "Maxim 1080p",
            _ => "Nativă",
        };
        c.label((53, 202, 400, 25), "Ecran înregistrat", 14, WHITE);
        for (i, (title, value, a)) in [
            ("", screen, Monitor),
            ("Durată clip", duration(s.seconds), Seconds),
            ("Rezoluție", res.into(), Resolution),
            ("Cadre pe secundă", format!("{} FPS", s.fps), Fps),
            ("Rată de biți", format!("{} Mbps", s.mbps), Bitrate),
            ("Codificator", s.encoder, Encoder),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 234 + i as i32 * 49;
            let x = if i == 0 { 53 } else { 325 };
            let rect = (x, y, 474 - (x - 53), 37);
            let hot = self.hit(rect, a);
            c.label((53, y, 240, 37), title, 14, WHITE);
            c.box_(rect, 8, BTN);
            c.outline(rect, 8, if hot { ACCENT } else { 0x383544 });
            c.label((x + 12, y, 476 - x, 37), &value, 14, WHITE);
            c.icon(504, y + 18, "\u{e70d}", 12, MUTED);
        }
        for (x, y, title, on, a) in [
            (53, 550, "Include cursorul", s.cursor, Cursor),
            (
                53,
                594,
                "Istoric pe disc (SSD) în loc de RAM",
                s.disk_cache,
                DiskCache,
            ),
            (593, 217, "Sunetul sistemului", s.sound, Sound),
            (
                593,
                250,
                "Exclude Discord",
                s.exclude_discord,
                ExcludeDiscord,
            ),
            (593, 283, "Microfon", s.mic, Mic),
            (593, 493, "Notificare la salvare", s.notify, Notify),
            (593, 526, "Sunet la salvare", s.save_sound, Chime),
            (
                593,
                559,
                "Minimizează lângă ceas",
                s.minimize_to_tray,
                ToTray,
            ),
            (593, 592, "Pornește captura cu Windows", self.login, Login),
        ] {
            self.hit((x, y - 16, 474, 32), a);
            c.label((x, y - 16, 390, 32), title, 14, WHITE);
            c.box_(
                (x + 432, y - 11, 40, 22),
                11,
                if on { ACCENT } else { 0x474453 },
            );
            c.box_(
                (x + if on { 453 } else { 435 }, y - 8, 16, 16),
                8,
                if on { BLACK } else { WHITE },
            );
        }
        c.label(
            (53, 617, 470, 26),
            if s.disk_cache {
                "Scriere continuă în %LOCALAPPDATA%\\Reclip\\temp-rust"
            } else {
                "Se înregistrează tot ecranul selectat."
            },
            12,
            MUTED,
        );
        c.label(
            (593, 300, 470, 22),
            if s.exclude_discord {
                "Doar Discord desktop. Versiunea web rămâne audibilă."
            } else {
                "Se folosesc dispozitivele audio implicite din Windows."
            },
            12,
            MUTED,
        );
        c.label((593, 403, 187, 37), "Scurtături globale", 14, WHITE);
        let name = if self.listening {
            tr("Apasă o tastă…").into()
        } else {
            format!("{}   + 3    ▾", self.settings.key())
        };
        self.button(c, (793, 403, 272, 37), Key, &name, self.listening);
        c.label(
            (593, 445, 470, 28),
            if self.listening {
                "Esc anulează. Delete dezactivează o scurtătură secundară."
            } else {
                "Alege durata sau marcajul, apoi apasă combinația dorită."
            },
            12,
            MUTED,
        );
        self.button(
            c,
            (592, 618, 222, 34),
            Log,
            "Deschide jurnalul aplicației",
            false,
        );
        self.button(
            c,
            (828, 618, 238, 34),
            YoutubeSetup,
            "Configurare YouTube",
            false,
        );
        c.label((88, 722, 733, 26), &s.folder.to_string_lossy(), 13, MUTED);
        self.button(c, (862, 700, 204, 40), Folder, "Schimbă folderul", false);
    }
}
