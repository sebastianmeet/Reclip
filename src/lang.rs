use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);
pub fn set(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}
pub fn en() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}
pub fn tr(s: &str) -> &str {
    if !en() {
        return s;
    }
    match s {
        "Doar Discord desktop. Versiunea web rămâne audibilă." => {
            "Desktop Discord only. Browser audio is still recorded."
        }
        "Filtrul Discord nu este disponibil. Sunetul sistemului a fost oprit." => {
            "Discord filter unavailable. System audio muted."
        }
        "Nu pot schimba poziția în clip." => "Could not seek in this clip.",
        "Istoric pe disc (SSD) în loc de RAM" => "Store replay on disk (SSD) instead of RAM",
        "Scriere continuă în %LOCALAPPDATA%\\Reclip\\temp-rust" => {
            "Continuous writes to %LOCALAPPDATA%\\Reclip\\temp-rust"
        }
        "Se înregistrează tot ecranul selectat." => "The entire selected display is captured.",
        "video pe disc" => "video on disk",
        "Captura s-a oprit. Verifică discul sau selectează RAM." => {
            "Capture stopped. Check the disk or switch to RAM."
        }
        "Acasă" => "Home",
        "Clipuri" => "Clips",
        "Setări" => "Settings",
        "Automat" => "Automatic",
        "Ecran deconectat" => "Display disconnected",
        "CAPTURĂ ACTIVĂ" => "CAPTURING",
        "SE PORNEȘTE…" => "STARTING…",
        "CAPTURĂ OPRITĂ" => "CAPTURE OFF",
        "Reluare instantanee" => "Instant replay",
        "Pornește captura" => "Start capture",
        "Oprește captura" => "Stop capture",
        "Se salvează…" => "Saving…",
        "Salvează clip" => "Save clip",
        "Durată clip" => "Replay length",
        "Calitate video" => "Video quality",
        "Sunet sistem" | "Sunetul sistemului" => "System audio",
        "Activat" => "On",
        "Oprit" => "Off",
        "Microfon" => "Microphone",
        "Clipuri recente" => "Recent clips",
        "Vezi toate" => "See all",
        "Clipurile mele" => "My clips",
        "Deschide folderul" => "Open folder",
        "Niciun clip salvat" => "No clips yet",
        "Folosește „Salvează clip” pentru a păstra primul moment." => {
            "Select Save clip to keep your first moment."
        }
        "Modificările se salvează automat." => "Changes are saved automatically.",
        "Oprește captura pentru a modifica sursele și scurtătura." => {
            "Stop capture to change sources and the shortcut."
        }
        "Captură video" => "Video capture",
        "Comenzi și aplicație" => "Controls and app",
        "Folderul clipurilor" => "Clips folder",
        "Ecran înregistrat" => "Display to capture",
        " (principal)" => " (primary)",
        "Nativă" => "Native",
        "Nativă · 60 FPS" => "Native · 60 FPS",
        "Nativă · 30 FPS" => "Native · 30 FPS",
        "Maxim 1080p" => "Max 1080p",
        "Maxim 720p" => "Max 720p",
        "Rezoluție" => "Resolution",
        "Cadre pe secundă" => "Frame rate",
        "Rată de biți" => "Bitrate",
        "Codificator" => "Encoder",
        "Include cursorul" => "Include cursor",
        "Notificare la salvare" => "Show save notification",
        "Sunet la salvare" => "Play sound on save",
        "Minimizează lângă ceas" => "Minimize to tray",
        "Pornește captura cu Windows" => "Start capture at sign-in",
        "Se înregistrează tot ecranul selectat. Pentru jocuri, recomandăm" => {
            "Reclip captures the entire display. For games, use"
        }
        "modul fereastră fără margini." => "borderless windowed mode.",
        "Se folosesc dispozitivele audio implicite din Windows." => {
            "Uses the default Windows audio devices."
        }
        "Salvează un clip" => "Save a clip",
        "Apasă o tastă…" => "Press a key…",
        "F1–F11 sau Ctrl / Alt și o tastă. Esc anulează." => {
            "F1–F11 or Ctrl / Alt plus a key. Esc cancels."
        }
        "Apasă butonul pentru a schimba scurtătura globală." => {
            "Click the button to change the global shortcut."
        }
        "Deschide jurnalul aplicației" => "Open app log",
        "Schimbă folderul" => "Change folder",
        "Arată în folder" => "Show in folder",
        "Șterge" => "Delete",
        "Început" => "Start",
        "Sfârșit" => "End",
        "Resetează" => "Reset",
        "Se exportă…" => "Exporting…",
        "Salvează decupaj" => "Save trim",
        "Decupaj" => "Trim",
        "Deschide Reclip" => "Open Reclip",
        "Ieșire" => "Exit",
        "Captură activă" => "Capturing",
        "Reclip • Captură activă · Scurtătură ocupată" => {
            "Reclip • Capturing · Shortcut unavailable"
        }
        "Reclip • Captură oprită" => "Reclip • Capture off",
        "Decupaj salvat. Originalul a fost păstrat." => "Trim saved. Original preserved.",
        "Clip salvat în bibliotecă." => "Clip saved to library.",
        "Ecran deconectat. Alege un alt ecran în Setări." => {
            "Display disconnected. Choose another in Settings."
        }
        "Scurtătura este ocupată. Poți salva din aplicație." => {
            "Shortcut unavailable. Save from the app."
        }
        "Pornește captura și așteaptă primele cadre." => {
            "Start capture and wait for the first frames."
        }
        "Oprește captura pentru a modifica aceste setări." => {
            "Stop capture to change these settings."
        }
        "Alege F1–F11 sau Ctrl / Alt și o literă ori cifră." => {
            "Choose F1–F11 or Ctrl / Alt plus a letter or digit."
        }
        "Scurtătura este deja folosită." => "Shortcut already in use.",
        "Începutul trebuie să fie înainte de sfârșit." => "Start must be before end.",
        "Sfârșitul trebuie să fie după început." => "End must be after start.",
        "Muți clipul în Coșul de reciclare?" => "Move this clip to the Recycle Bin?",
        "Nu am putut șterge clipul." => "Could not delete clip.",
        "Folderul nu este accesibil." => "Folder unavailable.",
        "Nu există erori în jurnal." => "No errors in the log.",
        "Afișajul s-a schimbat. Verifică ecranul selectat și repornește captura." => {
            "Display changed. Check your selection and restart capture."
        }
        "Captura a fost oprită la blocarea sesiunii." => "Capture stopped when Windows locked.",
        "Se finalizează exportul înainte de închidere." => "Finishing export before exiting.",
        "Microfonul nu este disponibil." => "Microphone unavailable.",
        "Sunetul sistemului nu este disponibil." => "System audio unavailable.",
        "Semnalul video s-a întrerupt. Reiau captura." => "Video interrupted. Restarting capture.",
        "Se activează captura de compatibilitate." => "Switching to compatibility mode.",
        "Nu am putut continua captura. Verifică ecranul și driverul video." => {
            "Capture stopped. Check your display and graphics driver."
        }
        "Export MP4 eșuat. Verifică spațiul liber." => {
            "MP4 export failed. Check free disk space."
        }
        "Decuparea a eșuat." => "Trim failed.",
        "Nu am putut conecta fluxul audio." => "Could not connect audio stream.",
        "Destinatar audio necunoscut." => "Unknown audio destination.",
        "Eroare la mixaj." => "Audio mixing failed.",
        "Salvarea a eșuat" => "Save failed",
        "Nu pot salva setările" => "Could not save settings",
        "Nu pot modifica pornirea automată" => "Could not update startup",
        "liberi pe" => "free on",
        "Ecranul" => "Display",
        "video în RAM" => "video in RAM",
        _ => s,
    }
}
