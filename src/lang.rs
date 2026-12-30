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
        "Bibliotecă"=>"Library",
        "Caută un clip"=>"Search clips",
        "Toate"=>"All",
        "Favorite"=>"Favorites",
        "Niciun rezultat"=>"No results",
        "Niciun clip selectat"=>"No clip selected",
        "Pornește captura sau deschide folderul clipurilor."=>"Start capture or open your clips folder.",
        "Redă și editează"=>"Play and edit",
        "Marchează"=>"Mark",
        "Marcaje"=>"Markers",
        "Salvare rapidă"=>"Quick save",
        "Discord exclus"=>"Discord excluded",
        "Fără sunet"=>"Muted",
        "Se salvează doar istoricul disponibil."=>"Only the available replay history is saved.",
        "Decupare"=>"Trim",
        "Durată"=>"Duration",
        "Țintă pentru chat"=>"Chat size target",
        "Fără limită"=>"No limit",
        "Exportă selecția"=>"Export selection",
        "Scurtături globale"=>"Global shortcuts",
        "Scurtături ocupate"=>"Shortcuts already in use",
        "Esc anulează. Delete dezactivează o scurtătură secundară."=>"Esc cancels. Delete disables a secondary shortcut.",
        "Alege durata sau marcajul, apoi apasă combinația dorită."=>"Choose a duration or marker, then press your shortcut.",
        "Moment marcat. Salvează clipul înainte să expire istoricul."=>"Moment marked. Save the clip before it leaves replay history.",
        "Clipul s-a salvat, dar nu am putut salva marcajele."=>"Clip saved. Could not save its markers.",
        "Nu pot salva datele bibliotecii."=>"Could not save library data.",
        "Interval invalid."=>"Invalid interval.",
        "Alege un interval mai scurt sau mai mulți MB."=>"Choose a shorter selection or a larger file size.",
        "MP4 gata. Apasă „Copiază exportul”, apoi Ctrl+V în chat."=>"MP4 ready. Click Copy export, then Ctrl+V in chat.",
        "Copiază exportul"=>"Copy export",
        "Fișier copiat. Folosește Ctrl+V în chat."=>"File copied. Press Ctrl+V in chat.",
        "Nu pot copia în clipboard."=>"Could not copy to the clipboard.",
        "Nu mai sosesc cadre video. Verifică sursa capturii."=>"No video frames received. Check the capture source.",
        "Captura a trecut pe procesor. Verifică accelerarea GPU."=>"Capture switched to the CPU. Check GPU acceleration.",
        "Mai puțin de 3 GB liberi pe discul de captură."=>"Less than 3 GB free on a capture drive.",
        "Configurare YouTube"=>"YouTube setup",
        "Creează un client OAuth pentru desktop"=>"Create a desktop OAuth client",
        "Ghid de conectare"=>"Connection guide",
        "1. Activează YouTube Data API v3 în Google Cloud.\n2. Configurează consimțământul și adaugă contul tău ca utilizator de test, dacă este necesar.\n3. Creează un client OAuth de tip Desktop app și descarcă fișierul JSON. Importă-l în Reclip. Nu îl partaja.\n4. Alege clipul și confirmă încărcarea. Conectează-te în browser.\n\nGoogle poate limita proiectele neverificate la Privat. Fără un client, folosește opțiunea YouTube Studio și alege manual Nelistat."=>
        "1. Enable YouTube Data API v3 in Google Cloud.\n2. Configure consent and add your account as a test user if required.\n3. Create a Desktop app OAuth client, then download and import the JSON file in Reclip. Keep it private.\n4. Choose a clip and confirm the upload. Sign in using your browser.\n\nGoogle may restrict unaudited projects to Private. Without an OAuth client, choose YouTube Studio and select Unlisted manually.",
        "Anulează"=>"Cancel",
        "YouTube · Anulează"=>"YouTube · Cancel",
        "Așteaptă încărcarea sau anuleaz-o din Studio."=>"Wait for the upload or cancel it in Studio.",
        "Privat · Deschide YouTube Studio"=>"Private · Open YouTube Studio",
        "Alege fișierul JSON Google OAuth pentru desktop"=>"Select the Google OAuth Desktop client JSON file",
        "Client configurat. Apasă YouTube pe clipul ales."=>"Client configured. Click YouTube on the selected clip.",
        "Importă JSON Google OAuth · Desktop"=>"Import Google OAuth JSON · Desktop",
        "Activează YouTube Data API v3"=>"Enable YouTube Data API v3",
        "Permisiuni Google"=>"Google permissions",
        "Șterge conexiunea locală"=>"Remove local connection",
        "Ștergi datele locale YouTube? Poți revoca accesul și în contul Google."=>"Remove local YouTube credentials? You can also revoke access in your Google account.",
        "Conexiune locală ștearsă."=>"Local connection removed.",
        "Nu pot accesa configurația YouTube protejată de Windows."=>"Cannot access the YouTube configuration protected by Windows.",
        "Încarcă nelistat și copiază linkul"=>"Upload as unlisted and copy link",
        "Configurează încărcarea directă…"=>"Set up direct uploads…",
        "YouTube Studio · copiază calea fișierului"=>"YouTube Studio · copy file path",
        "Exportă selecția și deschide copia pentru YouTube Studio."=>"Export the selection and open the copy for YouTube Studio.",
        "Lipește calea în selectorul de fișiere și alege Nelistat în Studio."=>"Paste the path in the file picker and choose Unlisted in Studio.",
        "Nu pot deschide browserul."=>"Could not open the browser.",
        "Se creează și se trimite o copie a selecției."=>"Reclip will create and upload a copy of the selection.",
        "Se trimite fișierul întreg. Pentru a exclude cadrele de pre-redare, exportă întâi o copie."=>"The entire file will be sent. Export a copy first to exclude hidden decoder frames.",
        "Încarci pe YouTube ca Nelistat?"=>"Upload to YouTube as Unlisted?",
        "Oricine are linkul poate vedea clipul. La confirmarea vizibilității, Reclip va copia linkul în clipboard."=>"Anyone with the link can view the clip. Once YouTube confirms the visibility, Reclip will copy the link to the clipboard.",
        "Încărcare anulată."=>"Upload cancelled.",
        "YouTube · Nelistat. Link copiat. Procesarea poate dura."=>"YouTube · Unlisted. Link copied. Processing may take time.",
        "YouTube a impus Privat. Deschide Studio și verifică vizibilitatea."=>"YouTube set the video to Private. Check visibility in Studio.",
        "Anulezi încărcarea? Datele deja trimise pot rămâne pe YouTube."=>"Cancel upload? Data already sent may remain on YouTube.",
        "Copiază linkul"=>"Copy link",
        "Deschide videoclipul"=>"Open video",
        "Link copiat."=>"Link copied.",
        "Conexiunea la Google a eșuat. Verifică internetul și YouTube Studio."=>"Could not connect to Google. Check your network and YouTube Studio.",
        "Conectarea la Google a eșuat. Verifică accesul la YouTube Data API."=>"Google sign-in failed. Check YouTube Data API access.",
        "Selectează fișierul JSON al unui client Google OAuth de tip Desktop."=>"Choose the JSON for a Google OAuth Desktop client.",
        "Nu pot citi clipul selectat."=>"Cannot read the selected clip.",
        "YouTube a refuzat încărcarea. Verifică proiectul API, canalul și cota."=>"YouTube refused the upload. Check your API project, channel and quota.",
        "Nu pot confirma vizibilitatea. Verifică videoclipul în YouTube Studio."=>"Visibility could not be confirmed. Check YouTube Studio.",
        "YouTube raportează un clip public! Schimbă imediat vizibilitatea în Studio."=>"YouTube reports a public video! Change its visibility in Studio immediately.",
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
