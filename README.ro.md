# Reclip Studio 3 · Rust · Windows 10 x64

[English instructions](README.md) · [Descărcări](https://github.com/sebastianmeet/Reclip/releases)

În **Setări**, apasă **Română / English** pentru a schimba limba. Aplicația păstrează alegerea. Profilurile noi pornesc în engleză, iar cele existente rămân în română.

## Pornire, tray și sunet

În modul **Automat**, când captura folosește D3D11, Reclip păstrează istoricul la apariția unei cereri de administrator. Filmarea repetă ultimul cadru disponibil, iar sunetul continuă. Imaginea se actualizează din nou când revii pe desktop. Fereastra protejată nu este înregistrată. Blocarea Windows oprește în continuare captura.

- **Pornește captura cu Windows** înregistrează aplicația pentru utilizatorul curent. La autentificare, Reclip pornește lângă ceas și începe să captureze întregul ecran selectat și sursele audio activate. Alege un folder permanent înainte de activare. Dacă muți aplicația, reactivează opțiunea în noul folder.
- **X** sau **Alt+F4** ascunde fereastra. Captura activă continuă. Pentru închidere completă: clic dreapta pe pictograma de lângă ceas → **Ieșire**.
- **Sunet la salvare** redă un clinchet scurt după salvarea cu succes a unui clip sau decupaj. Este independent de notificarea vizuală. Sunetul poate apărea într-o captură ulterioară dacă înregistrezi sunetul sistemului.

## Primul clip

1. Extrage arhiva completă și deschide `Reclip.exe`. Păstrează folderul `tools` lângă executabil.
2. În **Setări**, verifică ecranul înregistrat, sunetul și scurtătura. Pentru accelerare video, lasă **Codificator → Automat**.
3. Apasă **Pornește captura**, apoi minimizează fereastra. Săgeata de lângă **Salvează clip** afișează comenzile rapide.
4. Dă dublu clic pe pictograma Reclip de lângă ceas. Pictograma de folder deasupra bibliotecii deschide directorul clipurilor. Meniul de lângă ceas oferă și comenzi de pornire, oprire și salvare.

Reclip Studio preia setările din `%LOCALAPPDATA%\Reclip\rust.json`. Dacă ai folosit doar prima versiune, citește preferințele din `setari.json`. Clipurile existente din folderul selectat rămân accesibile. La prima utilizare pe un sistem fără setări, valorile inițiale sunt F8, 30 de secunde, 60 FPS, sunetul sistemului activat și microfonul oprit.

## Ce se înregistrează

Pentru a păstra sunetul jocului fără Discord, oprește captura, activează **Setări → Audio → Exclude Discord**, lasă **Sunetul sistemului** activ și repornește captura. Filtrul exclude aplicația desktop și procesele ei, inclusiv apelurile și notificările. Vei auzi în continuare Discord. Apelurile din browser și sunetul preluat de microfon pot apărea în clipuri. Folosește căști sau ține microfonul oprit.

La repornirea Discord poate apărea o scurtă pauză audio. În acest mod, Windows poate capta celelalte aplicații de pe mai multe ieșiri audio. Dacă filtrarea e indisponibilă sau rulează mai mulți clienți Discord independenți, Reclip oprește sunetul sistemului pentru sesiunea respectivă și afișează un avertisment. Închide clienții suplimentari și repornește captura. Verifică un clip scurt înainte de utilizare. Filtrul a funcționat pe Windows 10 build 19045.6466, dar compatibilitatea depinde de versiunea Windows. Clipurile existente rămân neschimbate.

- Captura începe manual sau la autentificare dacă opțiunea este activă și include **întregul ecran ales**, inclusiv notificările și ferestrele vizibile. Sunetul sistemului include toate aplicațiile care folosesc ieșirea audio implicită. Microfonul implicit este opțional. Cele două surse sunt mixate într-o singură pistă stereo.
- Aplicația păstrează pe disc sau în RAM un interval mobil. În **Setări → Durată clip** poți alege 15, 30 sau 45 de secunde, 1 minut, 1 minut și 30 de secunde, 2 minute, 5 minute sau 10 minute. Dacă apeși scurtătura înainte să se strângă întreaga durată, se salvează partea disponibilă. Captura continuă în timpul salvării.
- Oprirea capturii, blocarea Windows sau închiderea aplicației șterge istoricul nesalvat. Minimizarea îl păstrează.
- Clipurile sunt fișiere MP4 locale cu video H.264 și audio AAC când este activat. Fișierul poate include cadre anterioare începutului vizibil, necesare decodării primului grup de imagini. Pentru a îndepărta complet o secvență privată exportă un decupaj.
- Reclip mixează sunetul în blocuri mici la export. Clipurile rămân pe calculator până când alegi să le distribui.

## Istoric pe SSD

Oprește captura, deschide **Setări → Captură video → Istoric pe disc (SSD) în loc de RAM**, apoi pornește din nou captura. Profilurile noi folosesc implicit RAM.

Reclip scrie segmente temporare video și audio în `%LOCALAPPDATA%\Reclip\temp-rust`, pe unitatea profilului Windows. Folderul clipurilor salvate este separat. Segmentele expirate se șterg automat când nu mai sunt necesare capturii sau unui export. Oprirea capturii eliberează istoricul nesalvat. Ștergerea nu garantează eliminarea definitivă a datelor de pe disc.

La 12 Mbps susținuți cu sunet stereo, aplicația scrie aproximativ 6,1 GB pe oră, plus clipurile salvate. Păstrează spațiu liber pentru export. Dacă discul nu ține pasul, captura se oprește cu avertisment. Aplicația folosește în continuare RAM pentru procesare, index și blocurile în lucru. Windows poate păstra date în cache.

## Studio: marcaje, redare și decupare

- Scurtătura existentă păstrează tot istoricul configurat. `Ctrl+Shift+2` salvează până la două minute, `Ctrl+Shift+3` până la 30 de secunde. Pentru a folosi toate duratele, setează istoricul la 10 minute. Oprește captura pentru schimbarea tastelor în **Setări → Scurtături globale**. Selectează o acțiune și apasă combinația dorită. Delete dezactivează o comandă secundară.
- Apasă `Ctrl+Shift+4` în joc. Salvează înainte ca momentul să iasă din istoric. În clip, apasă pe marcajul auriu sau folosește săgețile de lângă Redare pentru a ajunge direct la fază.
- Caută cu `Ctrl+F`, apasă pe stea pentru favorite sau pe creion pentru a edita titlul. `Enter` confirmă, `Esc` anulează. Titlurile, favoritele și marcajele se păstrează local în `%LOCALAPPDATA%\Reclip\studio.json`. Numele fișierelor MP4 rămân neschimbate.
- Deschide un clip din bibliotecă. Pe bara de timp apare forma de undă a sunetului. Trage de capetele mov sau folosește **Început** și **Sfârșit** la poziția curentă. **Exportă selecția** creează o copie. `Spațiu` pune pauză, `Esc` închide playerul.
- Pentru chat, alege o țintă de 10, 25 sau 50 MB. După export, apasă **Copiază exportul** și apoi `Ctrl+V` într-un chat care acceptă fișiere. Reclip poate reduce calitatea, rezoluția și numărul de cadre pe secundă. Verifică dimensiunea înainte de salvare. Dacă nu încape, scurtează intervalul sau alege o țintă mai mare. **Fără limită** păstrează o calitate mai ridicată.
- Primești avertismente dacă nu mai sosesc cadre, dacă Reclip trece automat la procesor sau dacă pe unul dintre discurile active rămân sub 3 GiB liberi. Afișarea notificărilor lângă ceas depinde de Windows. Reclip nu șterge clipuri salvate pentru a elibera spațiu.

## YouTube · Nelistat

**Fără configurare:** deschide clipul, apoi **YouTube → YouTube Studio · copiază calea fișierului**. În selectorul de fișiere din browser apasă `Ctrl+V`, confirmă fișierul, alege **Nelistat** și copiază linkul din Studio. Pentru o selecție, exportă mai întâi copia și deschide-o în bibliotecă.

**Încărcare directă:**

1. Activează [YouTube Data API v3](https://console.cloud.google.com/apis/library/youtube.googleapis.com) în proiectul tău Google Cloud. Configurează consimțământul în Google Auth Platform și adaugă contul tău la utilizatori de test, dacă este cazul. Creează un client OAuth de tip **Desktop app** și descarcă fișierul JSON.
2. În **Setări → Configurare YouTube**, importă fișierul JSON. Păstrează-l privat. La prima încărcare aprobă accesul `youtube.upload` în browser. Reclip folosește protecția Windows DPAPI pentru datele clientului și tokenul de reînnoire în `%LOCALAPPDATA%\Reclip\youtube.bin`. Poți șterge conexiunea locală din Setări și revoca accesul din [contul Google](https://myaccount.google.com/connections).
3. Apasă **YouTube → Încarcă nelistat și copiază linkul**, verifică titlul și intervalul, apoi confirmă. Pentru o selecție se creează o copie locală. Trimiterea întregului fișier poate include și cadrele ascunse necesare decodării. Exportă întâi o copie ca să le excluzi.
4. După ce YouTube confirmă vizibilitatea **Nelistat**, Reclip copiază linkul și îl afișează jos în această sesiune. Oricine primește linkul poate vedea clipul și trimite linkul mai departe. Procesarea poate dura. Apasă pe progres pentru anulare.

Google poate limita încărcările API ale proiectelor neverificate la **Privat**. În acest caz, Reclip afișează avertismentul și poți deschide YouTube Studio pentru a verifica vizibilitatea. Aplicația nu include un client OAuth sau un cont Google. [Detalii API](https://developers.google.com/youtube/v3/docs/videos/insert).

## Performanță

- În modul Automat, Reclip încearcă mai întâi Desktop Duplication, procesare Direct3D 11 și codificare hardware Media Foundation. Dacă vezi `AMD · D3D11`, cadrele video sunt convertite și codificate pe placa grafică. În acest mod FFmpeg este folosit pentru export, miniaturi și decupaje.
- Dacă accelerarea nativă nu este disponibilă, Reclip încearcă un encoder prin FFmpeg, apoi x264 pe procesor. Un codificator selectat manual pornește direct calea FFmpeg.
- La 12 Mbps, 120 de secunde de video pot ocupa aproximativ 180 MB de RAM, iar 10 minute aproximativ 900 MB (858,6 MiB video într-un test cu mișcare sintetică; clipul MP4 rezultat a avut circa 875 MiB). Adaugă audio (circa 115 MB pentru sunetul sistemului sau 175 MB cu microfonul pornit), aplicația și resursele driverului. Consumul variază în funcție de conținut; pe un desktop aproape static este mult mai mic. Pentru consum mai mic, selectează o durată mai scurtă, 720p sau 30 FPS.
- Dacă jocul nu apare în clip, încearcă modul fereastră fără margini. Unele jocuri în ecran complet exclusiv și materialele protejate pot bloca înregistrarea. După o schimbare de ecran, rezoluție sau dispozitiv audio, verifică setările și repornește captura.
- Cerințe: Windows 10 x64, versiunea 1809 sau mai nouă, componentele media Windows și un driver video actualizat. Ediția N necesită Media Feature Pack. Aplicația este nesemnată digital. Nu necesită instalarea Rust sau .NET.
