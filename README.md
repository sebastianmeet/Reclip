# Reclip 2 · Rust · Windows 10 x64

[English instructions](README.en.md) · [Descărcări / Downloads](https://github.com/sebastianmeet/Reclip/releases)

În **Setări**, apasă **Română / English** pentru a schimba limba. Aplicația păstrează alegerea. Profilurile noi pornesc în engleză, iar cele existente rămân în română.

## Pornire, tray și sunet

- **Pornește captura cu Windows** înregistrează aplicația pentru utilizatorul curent. La autentificare, Reclip pornește lângă ceas și începe să captureze întregul ecran selectat și sursele audio activate. Alege un folder permanent înainte de activare. Dacă muți aplicația, reactivează opțiunea în noul folder.
- **X** sau **Alt+F4** ascunde fereastra. Captura activă continuă. Pentru închidere completă: clic dreapta pe pictograma de lângă ceas → **Ieșire**.
- **Sunet la salvare** folosește sunetul informativ Windows după salvarea cu succes a unui clip sau decupaj. Este independent de notificarea vizuală. Sunetul poate apărea într-o captură ulterioară dacă înregistrezi sunetul sistemului.

## Primul clip

1. Extrage arhiva completă și deschide `Reclip.exe`. Păstrează folderul `tools` lângă executabil.
2. În **Setări**, verifică ecranul înregistrat, sunetul și scurtătura. Pentru accelerare video, lasă **Codificator → Automat**.
3. Apasă **Pornește captura**, apoi minimizează fereastra. Joacă-te și apasă combinația afișată lângă **Salvează clip** când vrei să păstrezi ultimele secunde.
4. Dă dublu clic pe pictograma verde de lângă ceas. Găsești clipurile în **Clipuri → Deschide folderul**. Meniul pictogramei, deschis cu clic dreapta, oferă și comenzile de pornire, oprire și salvare.

Dacă ai folosit prima versiune, Reclip 2 citește la început preferințele din `%LOCALAPPDATA%\Reclip\setari.json`. Modificările ulterioare sunt salvate separat în `rust.json`. Clipurile existente din folderul selectat rămân accesibile. La prima utilizare pe un sistem fără setări, valorile inițiale sunt F8, 30 de secunde, 60 FPS, sunetul sistemului activat și microfonul oprit.

## Ce se înregistrează

- Captura începe manual sau la autentificare dacă opțiunea este activă și include **întregul ecran ales**, inclusiv notificările și ferestrele vizibile. Sunetul sistemului include toate aplicațiile care folosesc ieșirea audio implicită. Microfonul implicit este opțional. Cele două surse sunt mixate într-o singură pistă stereo.
- Aplicația păstrează în memorie un interval mobil. În **Setări → Durată clip** poți alege 15, 30 sau 45 de secunde, 1 minut, 1 minut și 30 de secunde, 2 minute, 5 minute sau 10 minute. Dacă apeși scurtătura înainte să se strângă întreaga durată, se salvează partea disponibilă. Captura continuă în timpul salvării.
- Oprirea capturii, blocarea Windows sau închiderea aplicației șterge istoricul nesalvat. Minimizarea îl păstrează.
- Clipurile sunt fișiere MP4 locale cu video H.264 și audio AAC când este activat. Fișierul poate include cadre anterioare începutului vizibil, necesare decodării primului grup de imagini. Pentru a îndepărta complet o secvență privată exportă un decupaj.
- Sunetul este mixat în memorie și trimis direct la export. Reclip nu scrie fișiere audio intermediare și nu trimite clipurile pe internet.

## Redare și decupare

Deschide un clip. Apasă pe bara de redare și alege **Început**, apoi repetă pentru **Sfârșit** și apasă **Salvează decupaj**. Se creează o copie, iar originalul rămâne intact. Folosește `Spațiu` pentru pauză și `Esc` pentru a reveni la bibliotecă.

## Performanță

- În modul Automat, Reclip încearcă mai întâi Desktop Duplication, procesare Direct3D 11 și codificare hardware Media Foundation. Dacă vezi `AMD · D3D11`, cadrele video sunt convertite și codificate pe placa grafică. În acest mod FFmpeg este folosit pentru export, miniaturi și decupaje.
- Dacă accelerarea nativă nu este disponibilă, Reclip încearcă un encoder prin FFmpeg, apoi x264 pe procesor. Un codificator selectat manual pornește direct calea FFmpeg.
- La 12 Mbps, 120 de secunde de video pot ocupa aproximativ 180 MB de RAM, iar 10 minute aproximativ 900 MB (858,6 MiB video într-un test cu mișcare sintetică; clipul MP4 rezultat a avut circa 875 MiB). Adaugă audio (circa 115 MB pentru sunetul sistemului sau 175 MB cu microfonul pornit), aplicația și resursele driverului. Consumul variază în funcție de conținut; pe un desktop aproape static este mult mai mic. Pentru consum mai mic, selectează o durată mai scurtă, 720p sau 30 FPS.
- Dacă jocul nu apare în clip, încearcă modul fereastră fără margini. Unele jocuri în ecran complet exclusiv și materialele protejate pot bloca înregistrarea. După o schimbare de ecran, rezoluție sau dispozitiv audio, verifică setările și repornește captura.
- Cerințe: Windows 10 x64, versiunea 1809 sau mai nouă, componentele media Windows și un driver video actualizat. Ediția N necesită Media Feature Pack. Aplicația este nesemnată digital. Nu necesită instalarea Rust sau .NET.
