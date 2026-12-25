//! What is playing, from Spotify itself, and connecting an account to it. The sign-in happens in the browser; what is kept is encrypted for
//! this Windows account, in the same file as the older version's.

use crate::{
    lyrics::Track,
    media::{Clock, News},
    net,
    settings::folder,
    win,
};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::{
    atomic::{AtomicBool, Ordering::SeqCst},
    mpsc::Sender,
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

const BACK: &str = "http://127.0.0.1:5822/callback/";
static TOKEN: Mutex<Option<(String, Instant)>> = Mutex::new(None);
fn file() -> std::path::PathBuf {
    folder().join("spotify_token.dat")
}
pub fn connected() -> bool {
    file().exists()
}
pub fn disconnect() {
    let _ = std::fs::remove_file(file());
    *TOKEN.lock().unwrap() = None;
}

fn seal(b: &[u8], lock: bool) -> Option<Vec<u8>> {
    unsafe {
        let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ };
        let mut o = CRYPT_INTEGER_BLOB::default();
        if lock {
            CryptProtectData(&i, None, None, None, None, 0, &mut o).ok()?
        } else {
            CryptUnprotectData(&i, None, None, None, None, 0, &mut o).ok()?
        }
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(o.pbData as _)));
        Some(v)
    }
}
fn keep(refresh: &str, id: &str) {
    let _ = std::fs::create_dir_all(folder());
    if let Some(b) = seal(json!({ "refreshToken": refresh, "clientId": id }).to_string().as_bytes(), true) {
        let _ = std::fs::write(file(), b);
    }
}
fn kept() -> Option<(String, String)> {
    let v: Value = serde_json::from_slice(&seal(&std::fs::read(file()).ok()?, false)?).ok()?;
    Some((v["refreshToken"].as_str()?.into(), v["clientId"].as_str()?.into()))
}
fn b64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}
fn random(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    unsafe {
        let _ = BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    b
}
fn sha256(b: &[u8]) -> Vec<u8> {
    let mut o = vec![0u8; 32];
    unsafe {
        let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o);
    }
    o
}
fn take(b: &[u8]) -> Option<(String, Option<String>)> {
    let v: Value = serde_json::from_slice(b).ok()?;
    let t = v["access_token"].as_str()?.to_string();
    *TOKEN.lock().unwrap() = Some((t.clone(), Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60))));
    Some((t, v["refresh_token"].as_str().map(String::from)))
}

/// Opens the browser for the person to say yes, and waits for the answer.
pub fn connect(id: &str) -> Result<(), String> {
    let secret = b64(&random(64));
    let state = b64(&random(18));
    let l = std::net::TcpListener::bind("127.0.0.1:5822")
        .map_err(|e| format!("Couldn't start the local listener on {BACK}: {e}. Another app may already be using that port."))?;
    let _ = l.set_nonblocking(true);
    win::browse(&format!("https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&scope={}&code_challenge_method=S256&code_challenge={}&state={state}", net::esc(id), net::esc(BACK), net::esc("user-read-currently-playing user-read-playback-state"), b64(&sha256(secret.as_bytes()))));
    let t0 = Instant::now();
    let code = loop {
        if t0.elapsed() > Duration::from_secs(180) {
            return Err("Timed out waiting for you to approve access in the browser.".into());
        }
        let Ok((mut c, _)) = l.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = c.set_nonblocking(false);
        let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
        let mut b = [0u8; 8192];
        let n = c.read(&mut b).unwrap_or(0);
        let r = String::from_utf8_lossy(&b[..n]).to_string();
        let path = r.split_whitespace().nth(1).unwrap_or("").to_string();
        if !path.starts_with("/callback") {
            let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        }
        let q = |k: &str| path.split_once('?').and_then(|p| p.1.split('&').find_map(|x| x.strip_prefix(&format!("{k}=")).map(String::from)));
        let ok = q("error").is_none() && q("state").as_deref() == Some(&state);
        let code = q("code").filter(|_| ok);
        let (h, p) = if code.is_some() {
            ("Connected to Spotify", "You can close this tab and go back to Lyriq.")
        } else {
            ("Connection failed", "You can close this tab and try again in Lyriq.")
        };
        let page = format!("<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:60px;text-align:center'><h2>{h}</h2><p>{p}</p></body></html>");
        let _ = c.write_all(
            format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len()).as_bytes(),
        );
        match code {
            Some(c) => break c,
            None => return Err(q("error").unwrap_or("Spotify's response didn't match what we expected -- please try again.".into())),
        }
    };
    let (c, b) = net::post(
        "https://accounts.spotify.com/api/token",
        &[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", BACK), ("client_id", id), ("code_verifier", &secret)],
    )
    .ok_or("Couldn't reach Spotify.")?;
    if c != 200 {
        return Err(format!("Spotify rejected the token exchange ({c})."));
    }
    match take(&b) {
        Some((_, Some(r))) => {
            keep(&r, id);
            Ok(())
        }
        _ => Err("Spotify didn't return a refresh token -- try disconnecting and reconnecting.".into()),
    }
}
fn token() -> Option<String> {
    if let Some((t, until)) = &*TOKEN.lock().unwrap() {
        if Instant::now() < *until {
            return Some(t.clone());
        }
    }
    let (r, id) = kept()?;
    let (c, b) = net::post("https://accounts.spotify.com/api/token", &[("grant_type", "refresh_token"), ("refresh_token", &r), ("client_id", &id)])?;
    if c != 200 {
        return None;
    }
    let (t, new) = take(&b)?;
    if let Some(n) = new {
        keep(&n, &id);
    }
    Some(t)
}
pub fn watch(clock: Arc<Clock>, tx: Sender<News>, stop: Arc<AtomicBool>, wake: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let (mut told, mut secs) = (None::<Track>, 0.0);
        while !stop.load(SeqCst) {
            let near = secs > 0.0 && clock.playing() && clock.now() > secs * 1000.0 - 1500.0;
            let mut rest = if near { 250 } else { 700 };
            if let Some(t) = token() {
                let t0 = Instant::now();
                match net::get("https://api.spotify.com/v1/me/player/currently-playing", &format!("Authorization: Bearer {t}\r\n")) {
                    Some((200, b)) => {
                        if let Some(v) = serde_json::from_slice::<Value>(&b).ok().filter(|v| v["item"].is_object()) {
                            let i = &v["item"];
                            let on = v["is_playing"].as_bool().unwrap_or(false);
                            let pos = v["progress_ms"].as_f64().unwrap_or(0.0) + if on { t0.elapsed().as_secs_f64() * 500.0 } else { 0.0 };
                            let s = |v: &Value| v.as_str().unwrap_or("").to_string();
                            secs = i["duration_ms"].as_f64().unwrap_or(0.0) / 1000.0;
                            let t = Track { title: s(&i["name"]), artist: s(&i["artists"][0]["name"]), album: s(&i["album"]["name"]), secs };
                            if !t.title.trim().is_empty() && told.as_ref() != Some(&t) {
                                told = Some(t.clone());
                                clock.hard(pos, on, 1.0);
                                let _ = tx.send(News::Track(t.clone()));
                                wake();
                                if let Some(u) = i["album"]["images"][0]["url"].as_str() {
                                    if let Some((200, b)) = net::get(u, "") {
                                        let _ = tx.send(News::Cover(t, b));
                                        wake();
                                    }
                                }
                            } else {
                                clock.report(pos, on, 1.0);
                            }
                        }
                    }
                    Some((429, _)) => rest = 5000,
                    Some((401, _)) => *TOKEN.lock().unwrap() = None,
                    Some(_) => {}
                    None => rest = 2000,
                }
            } else {
                rest = 3000;
            }
            std::thread::sleep(Duration::from_millis(rest));
        }
    });
}
pub fn test() -> Vec<(&'static str, bool)> {
    vec![
        ("SHA-256 and base64url", b64(&sha256(b"abc")) == "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0"),
        ("secrets come back from the locked file", seal(b"hello", true).and_then(|b| seal(&b, false)).as_deref() == Some(b"hello")),
    ]
}
