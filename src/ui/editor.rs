use super::*;
use std::path::Path;

pub(super) struct Input {
    pub hwnd: HWND,
    path: Option<PathBuf>,
    original: String,
    font: HFONT,
}
impl Input {
    fn text(&self) -> String {
        let mut text = [0u16; 101];
        let n = unsafe { GetWindowTextW(self.hwnd, text.as_mut_ptr(), text.len() as i32) };
        String::from_utf16_lossy(&text[..n.max(0) as usize])
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
            DeleteObject(self.font);
        }
    }
}
impl App {
    pub fn current(&self) -> Option<&files::Clip> {
        self.player
            .as_ref()
            .map(|p| &p.clip)
            .or_else(|| self.clips.get(self.page * PAGE))
    }
    pub fn quick_names(&self) -> Vec<String> {
        [
            view::duration(self.settings.seconds),
            view::duration(120),
            view::duration(30),
            tr("Marchează").into(),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            let key = self.settings.shortcut(i);
            let conflict = if self.session.is_some() && !self.bindings[i] && key != "—" {
                " !"
            } else {
                ""
            };
            format!("{label}\t{key}{conflict}")
        })
        .collect()
    }
    pub(super) fn shortcut(&mut self, i: usize) {
        match i {
            0 => self.save(self.settings.seconds),
            1 => self.save(120),
            2 => self.save(30),
            3 => self.mark(),
            _ => {}
        }
    }
    pub(super) fn mark(&mut self) {
        if self.session.as_ref().is_some_and(Session::mark) {
            self.message("Moment marcat. Salvează clipul înainte să expire istoricul.");
        } else {
            self.message("Pornește captura și așteaptă primele cadre.");
        }
    }
    pub(super) fn check_health(&mut self) {
        let Some(s) = &self.session else { return };
        let (mode, _, count, _) = s.stats();
        let cpu = mode.starts_with("CPU") && self.settings.encoder != "CPU (x264)";
        let free = if self.health_ticks == 0 {
            self.storage();
            studio::free_for_capture(&self.settings)
        } else {
            None
        };
        self.health_ticks = (self.health_ticks + 1) % 8;
        let alerts = self.health.update(count, cpu, free);
        if !alerts.is_empty() {
            let text = alerts.into_iter().map(tr).collect::<Vec<_>>().join(" ");
            log(&text);
            self.message(&text);
        }
    }
    pub(super) fn filter(&mut self) {
        self.clips = self.catalog.filter(&self.all, &self.query, self.favorites);
        self.page = self.page.min(self.clips.len().saturating_sub(1) / PAGE);
        self.posters();
        self.draw();
    }
    pub(super) fn load_wave(&mut self) {
        let Some(p) = &self.player else { return };
        let path = p.clip.path.clone();
        let len = p.clip.len;
        let current = self.wave_id.clone();
        let id = current.fetch_add(1, Ordering::Relaxed) + 1;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let cancelled = || current.load(Ordering::Relaxed) != id;
            let levels = files::waveform(&path, len, cancelled);
            if !cancelled() {
                tx.send(Notice::Wave(id, levels));
            }
        });
    }
    fn metadata(&mut self, path: &Path, details: Details) {
        if self.catalog.set(path, details).is_err() {
            self.message("Nu pot salva datele bibliotecii.");
            return;
        }
        self.filter();
        if let Some(p) = &mut self.player {
            if p.clip.path == path {
                let title = self.catalog.get(path).title;
                if !title.is_empty() {
                    p.clip.name = title;
                }
            }
        }
    }
    pub(super) fn star(&mut self) {
        let Some(path) = self.current().map(|c| c.path.clone()) else {
            return;
        };
        let mut details = self.catalog.get(&path);
        details.favorite = !details.favorite;
        self.metadata(&path, details);
    }
    pub(super) fn begin_edit(&mut self, a: Action) {
        self.end_edit(true);
        let (path, original, (x, y, w, h)) = if a == Rename {
            let Some(clip) = self.current() else {
                return;
            };
            (
                Some(clip.path.clone()),
                clip.name.clone(),
                (322, 84, 315, 31),
            )
        } else {
            (None, self.query.clone(), (51, 129, 198, 28))
        };
        let (cw, ch) = client(self.hwnd);
        let (scale, ox, oy) = layout(cw, ch);
        let px = |v: i32| (v as f32 * scale).round() as i32;
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                wide(&original).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL as u32,
                ox + px(x),
                oy + px(y),
                px(w),
                px(h),
                self.hwnd,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if hwnd.is_null() {
                return;
            }
            let font = CreateFontW(
                -px(16),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                wide("Segoe UI").as_ptr(),
            );
            SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
            SendMessageW(hwnd, 0x00C5, 90, 0); // EM_SETLIMITTEXT
            SendMessageW(hwnd, 0x00B1, 0, -1); // EM_SETSEL
            self.input = Some(Input {
                hwnd,
                path,
                original,
                font,
            });
            SetFocus(hwnd);
        }
    }
    pub(super) fn update_query(&mut self) {
        if let Some(edit) = self.input.as_ref().filter(|e| e.path.is_none()) {
            self.query = edit.text();
            self.page = 0;
            self.filter();
        }
    }
    pub(super) fn end_edit(&mut self, apply: bool) {
        let Some(edit) = self.input.take() else {
            return;
        };
        if let Some(path) = &edit.path {
            let text = edit.text();
            let name = text.trim();
            if apply && !name.is_empty() && name != edit.original {
                let mut details = self.catalog.get(path);
                details.title = name.into();
                self.metadata(path, details);
            }
        } else {
            // EN_CHANGE can be sent synchronously during a nested window
            // callback. Always commit the control's final text on Enter.
            let query = if apply {
                edit.text()
            } else {
                edit.original.clone()
            };
            if self.query != query {
                self.query = query;
                self.page = 0;
                self.filter();
            }
        }
        drop(edit);
        self.draw();
    }
    pub(super) fn copy_clip(&mut self) {
        let Some(path) = self.last_export.as_ref() else {
            return;
        };
        let ok = path.is_file() && studio::clipboard(self.hwnd, &path.to_string_lossy(), true);
        self.message(if ok {
            "Fișier copiat. Folosește Ctrl+V în chat."
        } else {
            "Nu pot copia în clipboard."
        });
    }
    fn confirm(&self, text: &str) -> bool {
        unsafe {
            MessageBoxW(
                self.hwnd,
                wide(text).as_ptr(),
                wide("Reclip Studio · YouTube").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
            ) == IDYES
        }
    }
    fn import_client(&mut self) {
        if let Some(path) = player::choose(self.hwnd, false) {
            match youtube::configure(&path) {
                Ok(()) => self.message("Client configurat. Apasă YouTube pe clipul ales."),
                Err(msg) => self.message(msg),
            }
        }
    }
    pub(super) fn youtube_setup(&mut self) {
        if self.upload.is_some() {
            return self.youtube_status();
        }
        let mut choices = vec![
            "Importă JSON Google OAuth · Desktop".into(),
            "Activează YouTube Data API v3".into(),
            "Creează un client OAuth pentru desktop".into(),
            "Ghid de conectare".into(),
            "Permisiuni Google".into(),
        ];
        if youtube::config_file().is_file() {
            choices.push("Șterge conexiunea locală".into());
        }
        match show_menu(self.hwnd, &choices, 10) {
            Some(0) => self.import_client(),
            Some(1) => {
                youtube::browse(youtube::CONSOLE);
            }
            Some(2) => {
                youtube::browse("https://console.cloud.google.com/auth/clients/create");
            }
            Some(3) => {
                let text = tr("1. Activează YouTube Data API v3 în Google Cloud.\n2. Configurează consimțământul și adaugă contul tău ca utilizator de test, dacă este necesar.\n3. Creează un client OAuth de tip Desktop app și descarcă fișierul JSON. Importă-l în Reclip. Nu îl partaja.\n4. Alege clipul și confirmă încărcarea. Conectează-te în browser.\n\nGoogle poate limita proiectele neverificate la Privat. Fără un client, folosește opțiunea YouTube Studio și alege manual Nelistat.");
                unsafe {
                    MessageBoxW(
                        self.hwnd,
                        wide(text).as_ptr(),
                        wide("Reclip Studio · YouTube").as_ptr(),
                        MB_OK | MB_ICONINFORMATION,
                    );
                }
            }
            Some(4) => {
                youtube::browse("https://myaccount.google.com/connections");
            }
            Some(5)
                if self.confirm(tr(
                    "Ștergi datele locale YouTube? Poți revoca accesul și în contul Google.",
                )) =>
            {
                if fs::remove_file(youtube::config_file()).is_ok() {
                    self.uploaded = None;
                    self.message("Conexiune locală ștearsă.");
                } else {
                    self.message("Nu pot accesa configurația YouTube protejată de Windows.");
                }
            }
            _ => {}
        }
    }
    pub(super) fn youtube(&mut self) {
        if self.upload.is_some() {
            return self.youtube_status();
        }
        if let Some(p) = &mut self.player {
            p.pause();
        }
        let Some(clip) = self.current().cloned() else {
            return self.youtube_setup();
        };
        let (from, to) = self
            .player
            .as_ref()
            .map(|p| (p.from, p.to))
            .unwrap_or((0., clip.len));
        let partial = from > 0.0001 || to < clip.len - 0.0001;
        let configured = youtube::config_file().is_file();
        let items = if configured {
            [
                "Încarcă nelistat și copiază linkul",
                "YouTube Studio · copiază calea fișierului",
                "Configurare YouTube",
            ]
        } else {
            [
                "Configurează încărcarea directă…",
                "YouTube Studio · copiază calea fișierului",
                "Importă JSON Google OAuth · Desktop",
            ]
        }
        .map(str::to_string);
        match show_menu(self.hwnd, &items, 10) {
            Some(0) if !configured => return self.youtube_setup(),
            Some(0) => {}
            Some(1) => {
                if partial {
                    return self
                        .message("Exportă selecția și deschide copia pentru YouTube Studio.");
                }
                if !studio::clipboard(self.hwnd, &clip.path.to_string_lossy(), false) {
                    return self.message("Nu pot copia în clipboard.");
                }
                if youtube::browse(youtube::STUDIO) {
                    self.message(
                        "Lipește calea în selectorul de fișiere și alege Nelistat în Studio.",
                    );
                } else {
                    self.message("Nu pot deschide browserul.");
                }
                return;
            }
            Some(2) if !configured => return self.import_client(),
            Some(2) => return self.youtube_setup(),
            _ => return,
        }
        if partial && self.trimming {
            return self.message("Se exportă…");
        }
        let what = if partial {
            tr("Se creează și se trimite o copie a selecției.")
        } else {
            tr("Se trimite fișierul întreg. Pentru a exclude cadrele de pre-redare, exportă întâi o copie.")
        };
        let confirmation=format!("{}\n{}   ·   {} – {}\n\n{}\n\n{}",
            tr("Încarci pe YouTube ca Nelistat?"),clip.name,view::precise(from),view::precise(to),what,
            tr("Oricine are linkul poate vedea clipul. La confirmarea vizibilității, Reclip va copia linkul în clipboard."));
        if !self.confirm(&confirmation) {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.upload = Some(cancel.clone());
        self.uploaded = None;
        self.trimming |= partial;
        self.progress = 0;
        let tx = self.tx.clone();
        let meta = self.catalog.get(&clip.path).selection(from, to);
        thread::spawn(move || {
            let result = (|| {
                let path = if partial {
                    let copy = files::trim_for_upload(&clip.path, from, to, &cancel);
                    tx.send(Notice::Prepared(copy.as_ref().ok().cloned(), meta));
                    copy?
                } else {
                    clip.path
                };
                if cancel.load(Ordering::Acquire) {
                    return Err("Încărcare anulată.");
                }
                youtube::upload(&path, &clip.name, &cancel, |n| tx.send(Notice::Progress(n)))
            })();
            tx.send(Notice::Uploaded(result));
        });
    }
    pub(super) fn upload_finished(&mut self, result: Result<youtube::Upload, &'static str>) {
        self.upload = None;
        match result {
            Ok(upload) => {
                let msg = if upload.unlisted {
                    if studio::clipboard(self.hwnd, &upload.link(), false) {
                        "YouTube · Nelistat. Link copiat. Procesarea poate dura."
                    } else {
                        "Nu pot copia în clipboard."
                    }
                } else {
                    "YouTube a impus Privat. Deschide Studio și verifică vizibilitatea."
                };
                self.uploaded = Some(upload);
                self.message(msg);
            }
            Err(msg) => self.message(msg),
        }
        if unsafe { IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0 } {
            self.reload();
        }
    }
    pub(super) fn youtube_status(&mut self) {
        if let Some(cancel) = &self.upload {
            if self.confirm(tr(
                "Anulezi încărcarea? Datele deja trimise pot rămâne pe YouTube.",
            )) {
                cancel.store(true, Ordering::Release);
            }
        } else if let Some(video) = &self.uploaded {
            if video.unlisted {
                let options =
                    ["Copiază linkul", "Deschide videoclipul", "YouTube Studio"].map(str::to_owned);
                match show_menu(self.hwnd, &options, 10) {
                    Some(0) => {
                        let copied = studio::clipboard(self.hwnd, &video.link(), false);
                        self.message(if copied {
                            "Link copiat."
                        } else {
                            "Nu pot copia în clipboard."
                        });
                    }
                    Some(1) => {
                        youtube::browse(&video.link());
                    }
                    Some(2) => {
                        youtube::browse(&video.studio());
                    }
                    _ => {}
                }
            } else {
                youtube::browse(&video.studio());
            }
        }
    }
}
