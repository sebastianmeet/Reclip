# Compilare pentru Windows 10 x64

Proiectul folosește Rust stable `x86_64-pc-windows-gnu`, `rust-lld` și `windres` pentru pictogramă și manifest. Pentru pachetul complet se folosește distribuția [Gyan FFmpeg Essentials](https://www.gyan.dev/ffmpeg/builds/) pentru Windows x64, cu `bin\ffmpeg.exe`, `LICENSE` și `README.txt`. FFmpeg 9.1 a fost folosit la împachetare.

Din directorul `rust`, cu `cargo`, `windres` și `ffmpeg` în PATH:

```powershell
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
$env:RUSTFLAGS = "-Clink-self-contained=yes -Clinker=rust-lld"
cargo build --release --locked
cargo test --release --locked
.\package.ps1 -Ffmpeg (Get-Command ffmpeg.exe).Source
```

`package.ps1` creează directorul `Reclip-Rust` și două arhive în directorul de deasupra proiectului: aplicația pentru utilizator și sursele Rust. Pentru rulare locală pornește `Reclip-Rust\Reclip.exe`. Acest executabil caută `tools\ffmpeg.exe` lângă el; testele pot folosi FFmpeg din PATH.

Pentru `windres` cu nume diferit poți seta `$env:WINDRES` la calea absolută. `package.ps1` folosește `CARGO_HOME` și `RUSTUP_HOME` pentru notificările de licență. Verifică cerințele de redistribuire GPL, inclusiv furnizarea surselor corespunzătoare FFmpeg, înaintea publicării unei distribuții.

Testele hardware opționale se rulează individual. `hardware_pattern` verifică un semnal roșu/verde generat local, codificarea hardware, exportul, miniatura și decuparea. `ui_session` folosește un profil temporar cu aceeași imagine de test și fără sunet de pe PC. `bench_desktop` folosește ecranul principal și ieșirea audio reală pentru o probă scurtă în memorie, fără export. `full_replay_motion` deplasează zona de încadrare pe o textură generată pentru test, apoi salvează ultimele 120 de secunde în timp ce codificarea continuă. Durata se poate schimba prin `RECLIP_TEST_SECONDS`, de exemplu `600` pentru 10 minute. Acest test folosește un ton sintetic, fără acces la conținutul ecranului sau la dispozitivele audio.

```powershell
cargo test --release -- --ignored hardware_pattern --nocapture
cargo test --release -- --ignored ui_session --nocapture
cargo test --release -- --ignored bench_desktop --nocapture
cargo test --release -- --ignored full_replay_motion --nocapture
```

## Măsurare locală

Sistem: Windows 10 Pro 22H2, Ryzen 5 2600 (12 procesoare logice), Radeon RX 580. Ecranul principal a fost aproape static, la 1920 × 1080. Captura a fost configurată pentru 60 FPS și 12 Mbps. Probele au rulat pe rând, fără exportul desktopului.

| Probă | CPU mediu din totalul sistemului | Video comprimat în RAM după circa 12 s |
| --- | ---: | ---: |
| Comanda de captură a versiunii 1, cu ieșirea în NUL | 10,21% | — |
| Motor Rust, D3D11, rată constantă | 0,25% | 17,5 MiB |
| Motor Rust, D3D11, rată variabilă | 0,07% | 3,5 MiB |

CPU = diferența timpului de procesor al procesului, împărțită la timpul real și la numărul de procesoare logice, înmulțită cu 100. Interval de măsurare: aproximativ 10 secunde după 2,5 secunde de inițializare. Pentru versiunea 1 s-a măsurat procesul FFmpeg; pentru versiunea 2 s-a măsurat testul motorului de captură cu sunetul sistemului, fără interfață. Motorul a furnizat 60 de cadre codificate pe secundă, inclusiv repetarea ultimului cadru pe desktopul static. Dimensiunea video din tabel exclude audio, alocările driverului și restul memoriei procesului.

Aplicația finală `Reclip-Rust\Reclip.exe`, redusă în tavă, a folosit 0,61% CPU în 10 secunde de captură la 1080p60 și 12 Mbps pe același desktop aproape static. Working set: 19,9 MiB înainte de pornire și 73,2 MiB în timpul capturii, cu sunetul sistemului, fără joc și fără salvare pe disc.

O probă cu mișcare sintetică la 1080p60 (fundal texturat și cadru deplasat pe GPU), fără sunetul sistemului, a furnizat 60,00 FPS și a ocupat 0,28% CPU și 172 MiB de H.264 pentru ultimele 120 de secunde. Exportul acestor 7.200 de cadre cu un ton audio sintetic a durat 2,22 secunde și a continuat fără întreruperea capturii; toate cele 7.200 de cadre vizibile s-au decodat fără erori. Acesta este un scenariu de test, nu o măsurătoare a unui joc real.

Aceeași probă cu `RECLIP_TEST_SECONDS=600`, pentru durata maximă de 10 minute, a furnizat 60,00 FPS și a ocupat 0,25% CPU și 858,6 MiB de H.264 pentru ultimele 600 de secunde. Exportul MP4 cu audio stereo sintetic a durat 23,21 secunde și a produs un fișier de 917.193.291 bytes (circa 875 MiB). `ffprobe` a numărat exact 36.000 de cadre video, 1920 × 1080 la 60 FPS, cu 600,000 s video și 600,000 s audio AAC stereo; decodarea completă cu `-xerror` s-a încheiat fără erori. Captura a continuat în timpul exportului; testul a oprit captura după 606 secunde, înainte de terminarea exportului de 23,21 secunde. Nici această probă nu folosește un joc real.

Aceste probe nu măsoară impactul asupra FPS-ului unui joc. Nu s-a măsurat Attest pe acest calculator.
