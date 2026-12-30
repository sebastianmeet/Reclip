//! Optional, user-initiated uploads. No credentials or cookies are shipped.
mod http;
use crate::{config, draw::wide};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::*,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

type Result<T> = std::result::Result<T, &'static str>;
const NETWORK: &str = "Conexiunea la Google a eșuat. Verifică internetul și YouTube Studio.";
const AUTH: &str = "Conectarea la Google a eșuat. Verifică accesul la YouTube Data API.";
const CONFIG: &str = "Selectează fișierul JSON al unui client Google OAuth de tip Desktop.";
const STORE: &str = "Nu pot accesa configurația YouTube protejată de Windows.";
const FILE: &str = "Nu pot citi clipul selectat.";
const CANCEL: &str = "Încărcare anulată.";
const REJECTED: &str = "YouTube a refuzat încărcarea. Verifică proiectul API, canalul și cota.";
const RESPONSE: &str = "Nu pot confirma vizibilitatea. Verifică videoclipul în YouTube Studio.";
const START: &str =
    "/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status&notifySubscribers=false";
pub const STUDIO: &str = "https://www.youtube.com/upload";
pub const CONSOLE: &str = "https://console.cloud.google.com/apis/library/youtube.googleapis.com";

#[derive(Serialize, Deserialize)]
struct Account {
    client_id: String,
    client_secret: String,
    #[serde(default)]
    refresh: String,
}
pub fn config_file() -> PathBuf {
    config::data_dir().join("youtube.bin")
}
pub fn configure(path: &Path) -> Result<()> {
    if fs::metadata(path).map_err(|_| CONFIG)?.len() > 64 * 1024 {
        return Err(CONFIG);
    }
    let json: Value =
        serde_json::from_slice(&fs::read(path).map_err(|_| CONFIG)?).map_err(|_| CONFIG)?;
    let mut account: Account =
        serde_json::from_value(json["installed"].clone()).map_err(|_| CONFIG)?;
    account.refresh.clear();
    if !account.client_id.ends_with(".apps.googleusercontent.com")
        || account.client_id.len() > 256
        || account.client_secret.is_empty()
        || account.client_secret.len() > 256
    {
        return Err(CONFIG);
    }
    account.store()
}
// DPAPI defaults to the current Windows user. No token in rust.json, command
// lines, logs, or the application/release directories.
fn protect(input: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    unsafe {
        let data = CRYPT_INTEGER_BLOB {
            cbData: input.len() as u32,
            pbData: input.as_ptr().cast_mut(),
        };
        let mut out = std::mem::zeroed();
        let ok = if encrypt {
            CryptProtectData(
                &data,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &data,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(STORE);
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(result)
    }
}
impl Account {
    fn store(&self) -> Result<()> {
        let path = config_file();
        let tmp = path.with_extension("bin.tmp");
        let bytes = protect(&serde_json::to_vec(self).map_err(|_| STORE)?, true)?;
        fs::create_dir_all(config::data_dir())
            .and_then(|_| fs::write(&tmp, bytes))
            .and_then(|_| fs::rename(tmp, path))
            .map_err(|_| STORE)
    }
    fn load() -> Result<Self> {
        let bytes = fs::read(config_file()).map_err(|_| STORE)?;
        serde_json::from_slice(&protect(&bytes, false)?).map_err(|_| STORE)
    }
    fn access(&mut self, client: &http::Client, cancel: &AtomicBool) -> Result<String> {
        let params = format!(
            "client_id={}&client_secret={}",
            encode(&self.client_id),
            encode(&self.client_secret)
        );
        let request = |body: String| {
            client.send(
                "oauth2.googleapis.com",
                "POST",
                "/token",
                "Content-Type: application/x-www-form-urlencoded\r\n",
                body.as_bytes(),
            )
        };
        if !self.refresh.is_empty() {
            let r = request(format!(
                "{params}&grant_type=refresh_token&refresh_token={}",
                encode(&self.refresh)
            ))?;
            let doc: Value = serde_json::from_slice(&r.data).map_err(|_| AUTH)?;
            if r.code == 200 {
                return access_token(&doc);
            }
            if doc["error"] != "invalid_grant" {
                return Err(AUTH);
            }
        }
        check(cancel)?;
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| AUTH)?;
        let host = listener.local_addr().map_err(|_| AUTH)?.to_string();
        let redirect = encode(&format!("http://{host}/"));
        let state = random()?;
        let verifier = random()?;
        let url=format!("https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={redirect}&response_type=code&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.upload&access_type=offline&prompt=consent%20select_account&state={state}&code_challenge={}&code_challenge_method=S256",encode(&self.client_id),challenge(&verifier)?);
        if !browse(&url) {
            return Err(AUTH);
        }
        listener.set_nonblocking(true).map_err(|_| AUTH)?;
        let start = Instant::now();
        let code = loop {
            check(cancel)?;
            if start.elapsed() > Duration::from_secs(300) {
                return Err(AUTH);
            }
            match listener.accept() {
                Ok((mut stream, _)) => {
                    if let Some(code) = callback(&mut stream, &state, &host) {
                        break code.ok_or(AUTH)?;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100))
                }
                _ => return Err(AUTH),
            }
        };
        drop(listener);
        check(cancel)?;
        let r=request(format!("{params}&grant_type=authorization_code&code={code}&redirect_uri={redirect}&code_verifier={verifier}"))?;
        if r.code != 200 {
            return Err(AUTH);
        }
        let doc: Value = serde_json::from_slice(&r.data).map_err(|_| AUTH)?;
        let token = access_token(&doc)?;
        if let Some(refresh) = doc["refresh_token"].as_str() {
            self.refresh = refresh.into();
            self.store()?;
        }
        Ok(token)
    }
}
fn access_token(doc: &Value) -> Result<String> {
    doc["access_token"]
        .as_str()
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic()))
        .map(str::to_owned)
        .ok_or(AUTH)
}
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
fn base64(bytes: &[u8; 32]) -> Result<String> {
    let mut data = [0u8; 64];
    let mut n = data.len() as u32;
    if unsafe {
        CryptBinaryToStringA(
            bytes.as_ptr(),
            32,
            CRYPT_STRING_BASE64 | CRYPT_STRING_NOCRLF,
            data.as_mut_ptr(),
            &mut n,
        )
    } == 0
    {
        return Err(AUTH);
    }
    Ok(String::from_utf8_lossy(&data[..n as usize])
        .trim_end_matches(['\0', '='])
        .replace('+', "-")
        .replace('/', "_"))
}
fn random() -> Result<String> {
    let mut data = [0u8; 32];
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            data.as_mut_ptr(),
            32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } < 0
    {
        return Err(AUTH);
    }
    base64(&data)
}
fn challenge(verifier: &str) -> Result<String> {
    let mut digest = [0u8; 32];
    if unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            verifier.as_ptr(),
            verifier.len() as u32,
            digest.as_mut_ptr(),
            32,
        )
    } < 0
    {
        return Err(AUTH);
    }
    base64(&digest)
}
pub fn browse(url: &str) -> bool {
    unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as usize
            > 32
    }
}
fn callback(stream: &mut TcpStream, state: &str, host: &str) -> Option<Option<String>> {
    // Accepted sockets on Windows can inherit the listener's nonblocking mode.
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    let mut bytes = [0u8; 16384];
    let mut used = 0;
    let started = Instant::now();
    loop {
        if used == bytes.len() || started.elapsed() > Duration::from_secs(3) {
            return None;
        }
        let n = stream.read(&mut bytes[used..]).ok()?;
        if n == 0 {
            return None;
        }
        used += n;
        if bytes[..used].windows(4).any(|v| v == b"\r\n\r\n") {
            break;
        }
    }
    let request = std::str::from_utf8(&bytes[..used])
        .ok()?
        .split_once("\r\n\r\n")?
        .0;
    if !request
        .lines()
        .any(|s| s.eq_ignore_ascii_case(&format!("Host: {host}")))
    {
        return None;
    }
    let query = request
        .lines()
        .next()?
        .strip_prefix("GET /?")?
        .split_once(' ')?
        .0;
    let param = |k: &str| {
        query
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v)
    };
    if param("state") != Some(state) {
        return None;
    }
    // Forward the already URL-encoded authorization code verbatim, once.
    let code = param("code")
        .filter(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_./~%".contains(&b))
        })
        .map(str::to_owned);
    let _=stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=UTF-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\nReclip - You can close this tab and return to Reclip. Poti inchide fila.");
    Some(code)
}
fn check(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Acquire) {
        Err(CANCEL)
    } else {
        Ok(())
    }
}
fn destination(url: &str) -> Result<(&str, &str)> {
    let url = url.strip_prefix("https://").ok_or(REJECTED)?;
    let (host, path) = url.split_at(url.find('/').ok_or(REJECTED)?);
    if !matches!(
        host,
        "www.googleapis.com" | "youtube.googleapis.com" | "upload.youtube.com"
    ) || !path.starts_with("/upload/youtube/v3/videos?")
        || !path.bytes().all(|b| b.is_ascii_graphic() && b != b'\\')
    {
        return Err(REJECTED);
    }
    Ok((host, path))
}
#[derive(Debug, PartialEq)]
pub struct Upload {
    pub id: String,
    pub unlisted: bool,
}
impl Upload {
    pub fn link(&self) -> String {
        format!("https://youtu.be/{}", self.id)
    }
    pub fn studio(&self) -> String {
        format!("https://studio.youtube.com/video/{}/edit", self.id)
    }
    fn parse(data: &[u8]) -> Result<Self> {
        let doc: Value = serde_json::from_slice(data).map_err(|_| RESPONSE)?;
        let id = doc["id"]
            .as_str()
            .filter(|id| {
                id.len() == 11
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            })
            .ok_or(RESPONSE)?;
        if matches!(
            doc["status"]["uploadStatus"].as_str(),
            Some("rejected" | "failed" | "deleted")
        ) {
            return Err(REJECTED);
        }
        match doc["status"]["privacyStatus"].as_str() {
            Some("unlisted" | "private") => Ok(Self {
                id: id.into(),
                unlisted: doc["status"]["privacyStatus"] == "unlisted",
            }),
            Some("public") => {
                Err("YouTube raportează un clip public! Schimbă imediat vizibilitatea în Studio.")
            }
            _ => Err(RESPONSE),
        }
    }
}
pub fn upload(
    path: &Path,
    title: &str,
    cancel: &AtomicBool,
    progress: impl Fn(u32),
) -> Result<Upload> {
    check(cancel)?;
    // Keep the selected MP4 stable through browser sign-in and all PUTs.
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ)
        .open(path)
        .map_err(|_| FILE)?;
    let bytes = file.metadata().map_err(|_| FILE)?.len();
    let mut account = Account::load()?;
    let client = http::Client::new()?;
    let token = account.access(&client, cancel)?;
    send_video(
        file,
        bytes,
        title,
        cancel,
        progress,
        |host, method, path, headers, body| {
            let h = format!("Authorization: Bearer {token}\r\n{headers}");
            client.send(host, method, path, &h, body)
        },
    )
}
fn send_video(
    mut src: impl Read + Seek,
    total: u64,
    title: &str,
    cancel: &AtomicBool,
    progress: impl Fn(u32),
    mut send: impl FnMut(&str, &str, &str, &str, &[u8]) -> Result<http::Response>,
) -> Result<Upload> {
    check(cancel)?;
    if total == 0 {
        return Err(FILE);
    }
    let title: String = title
        .chars()
        .filter(|c| !matches!(c, '<' | '>') && !c.is_control())
        .take(90)
        .collect();
    let meta=json!({"snippet":{"title":if title.trim().is_empty(){"Reclip"}else{title.trim()},"categoryId":"20"},
        "status":{"privacyStatus":"unlisted"}}).to_string();
    let init=send("www.googleapis.com","POST",START,
        &format!("Content-Type: application/json; charset=UTF-8\r\nX-Upload-Content-Length: {total}\r\nX-Upload-Content-Type: video/mp4\r\n"),meta.as_bytes())?;
    if init.code != 200 {
        return Err(if init.code == 401 { AUTH } else { REJECTED });
    }
    let (host, path) = destination(init.location.as_deref().ok_or(REJECTED)?)?;
    let mut data = vec![0u8; 4 * 1024 * 1024];
    let mut pos = 0;
    let mut failures = 0;
    let mut probe = false;
    loop {
        check(cancel)?;
        let size = if probe {
            0
        } else {
            (total - pos).min(data.len() as u64) as usize
        };
        let range = if probe {
            // Query the same upload session. Do not create a second video.
            thread::sleep(Duration::from_secs(1 << (failures - 1)));
            check(cancel)?;
            format!("*/{total}")
        } else {
            src.seek(SeekFrom::Start(pos))
                .and_then(|_| src.read_exact(&mut data[..size]))
                .map_err(|_| FILE)?;
            format!("{pos}-{}/{total}", pos + size as u64 - 1)
        };
        let r = send(
            host,
            "PUT",
            path,
            &format!("Content-Type: video/mp4\r\nContent-Range: bytes {range}\r\n"),
            &data[..size],
        );
        let r = match r {
            Ok(r) if !matches!(r.code, 500 | 502 | 503 | 504) => r,
            _ if failures < 3 => {
                failures += 1;
                probe = true;
                continue;
            }
            _ => return Err(NETWORK),
        };
        match r.code {
            200 | 201 => return Upload::parse(&r.data),
            308 => {
                let next = match r.range {
                    Some(s) => s
                        .strip_prefix("bytes=0-")
                        .and_then(|v| v.parse::<u64>().ok())
                        .and_then(|v| v.checked_add(1))
                        .ok_or(RESPONSE)?,
                    None => 0,
                };
                if next >= total
                    || next < pos
                    || (!probe && (next <= pos || next > pos + size as u64))
                {
                    return Err(RESPONSE);
                }
                if next > pos {
                    failures = 0;
                }
                pos = next;
                probe = false;
                progress((100 * pos / total) as u32);
            }
            401 => return Err(AUTH),
            _ => return Err(REJECTED),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_callback() {
        let listen = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listen.local_addr().unwrap().to_string();
        let roundtrip = |target: &str, domain: &str| {
            let mut browser = TcpStream::connect(&host).unwrap();
            let (mut stream, _) = listen.accept().unwrap();
            stream.set_nonblocking(true).unwrap();
            write!(browser, "GET /?{target} HTTP/1.1\r\nHost: {domain}\r\n\r\n").unwrap();
            callback(&mut stream, "abc", &host)
        };
        assert_eq!(
            roundtrip("code=4%2Fvalid&state=abc", &host),
            Some(Some("4%2Fvalid".into()))
        );
        assert_eq!(roundtrip("code=example&state=other", &host), None);
        assert_eq!(roundtrip("code=example&state=abc", "example.com"), None);
        assert_eq!(
            roundtrip("error=access_denied&state=abc", &host),
            Some(None)
        );
    }

    #[test]
    fn upload_recovery_and_cancel() {
        let cancel = AtomicBool::new(false);
        let mut request = 0;
        let result = send_video(
            std::io::Cursor::new(b"test"),
            4,
            "Check",
            &cancel,
            |_| {},
            |_, method, _, headers, bytes| {
                request += 1;
                let mut r = http::Response {
                    code: 200,
                    location: None,
                    range: None,
                    data: Vec::new(),
                };
                match request {
                    1 => {
                        assert_eq!(method, "POST");
                        r.location = Some(
                            "https://www.googleapis.com/upload/youtube/v3/videos?upload_id=unit"
                                .into(),
                        );
                    }
                    2 => {
                        assert_eq!(bytes, b"test");
                        return Err(NETWORK);
                    }
                    3 => {
                        assert_eq!(method, "PUT");
                        assert!(bytes.is_empty() && headers.contains("bytes */4"));
                        r.code = 308;
                        r.range = Some("bytes=0-1".into());
                    }
                    4 => {
                        assert_eq!(bytes, b"st");
                        assert!(headers.contains("bytes 2-3/4"));
                        r.data = br#"{"id":"1234567890X","status":{"privacyStatus":"private"}}"#
                            .to_vec();
                    }
                    _ => panic!("Unexpected retry"),
                }
                Ok(r)
            },
        )
        .unwrap();
        assert!(!result.unlisted);
        assert_eq!(request, 4);
        cancel.store(true, Ordering::Release);
        assert_eq!(
            send_video(
                std::io::Cursor::new(b"test"),
                4,
                "Check",
                &cancel,
                |_| {},
                |_, _, _, _, _| panic!("Request after cancellation")
            ),
            Err(CANCEL)
        );
    }
    #[test]
    fn windows_protection_and_pkce() {
        let original = b"reclip-test-value";
        let saved = protect(original, true).unwrap();
        assert_ne!(original.as_slice(), saved);
        assert_eq!(original.as_slice(), protect(&saved, false).unwrap());
        let verifier = random().unwrap();
        assert_eq!(verifier.len(), 43);
        // RFC 7636 Appendix B, public interoperability example.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap(),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(encode("one +:/?"), "one%20%2B%3A%2F%3F");
    }
    #[test]
    fn unlisted_video_upload() {
        // Local mock transport, never a network call or a real MP4.
        const N: usize = 4 * 1024 * 1024;
        let data = std::io::Cursor::new(vec![8u8; N + 290]);
        let mut round = 0;
        let cancel = AtomicBool::new(false);
        let response = send_video(
            data,
            (N + 290) as u64,
            "Test",
            &cancel,
            |_| {},
            |host, method, url, headers, payload| {
                assert_eq!(host, "www.googleapis.com");
                round += 1;
                let mut r = http::Response {
                    code: 200,
                    range: None,
                    location: None,
                    data: vec![],
                };
                if round == 1 {
                    assert_eq!(method, "POST");
                    assert!(url.contains("notifySubscribers=false"));
                    let body: Value = serde_json::from_slice(payload).unwrap();
                    assert_eq!(body["status"]["privacyStatus"], "unlisted");
                    r.location = Some(
                        "https://www.googleapis.com/upload/youtube/v3/videos?upload_id=test".into(),
                    );
                } else if round == 2 {
                    assert_eq!(method, "PUT");
                    assert_eq!(payload.len(), N);
                    assert!(headers.contains("bytes 0-4194303/4194594"));
                    r.code = 308;
                    r.range = Some("bytes=0-4194303".into());
                } else {
                    assert!(headers.contains("bytes 4194304-4194593/4194594"));
                    assert_eq!(payload.len(), 290);
                    r.code = 201;
                    r.data =
                        br#"{"id":"1234567890X","status":{"privacyStatus":"unlisted"}}"#.to_vec();
                }
                Ok(r)
            },
        )
        .unwrap();
        assert!(response.unlisted);
        assert_eq!(round, 3);
        assert_eq!(response.link(), "https://youtu.be/1234567890X");
    }
    #[test]
    fn visibility_and_hosts() {
        assert!(
            destination("https://www.googleapis.com.example.org/upload/youtube/v3/videos?x=1")
                .is_err()
        );
        assert!(destination("http://www.googleapis.com/upload/youtube/v3/videos?x=1").is_err());
        let private =
            Upload::parse(br#"{"id":"1234567890X","status":{"privacyStatus":"private"}}"#).unwrap();
        assert!(!private.unlisted);
        assert!(
            Upload::parse(br#"{"id":"1234567890X","status":{"privacyStatus":"public"}}"#).is_err()
        );
        assert!(Upload::parse(br#"{"id":"1234567890X"}"#).is_err());
        assert!(Upload::parse(br#"{"id":"1234567890X","status":{"privacyStatus":"unlisted","uploadStatus":"failed"}}"#).is_err());
    }
}
