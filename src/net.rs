//! Reading a web address, through Windows' own HTTP client.

use windows::core::*;
use windows::Win32::Networking::WinHttp::*;

struct H(*mut core::ffi::c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Sends a request and hands the answer over piece by piece, with its full size when that is known. Gives back the status.
fn request(wait: i32, url: &str, headers: &str, body: Option<&str>, sink: &mut dyn FnMut(u32, u64, &[u8]) -> bool) -> Option<u32> {
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") { (true, r) } else { (false, url.strip_prefix("http://")?) };
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (host, if secure { INTERNET_DEFAULT_HTTPS_PORT } else { INTERNET_DEFAULT_HTTP_PORT }),
    };
    unsafe {
        let s = H(WinHttpOpen(w!("Lyriq/2.0 (personal project)"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if s.0.is_null() {
            return None;
        }
        let near = host == "127.0.0.1";
        let _ = WinHttpSetTimeouts(s.0, 6000, if near { 1500 } else { 6000 }, 12000, if near { 3000 } else { wait });
        let _ = WinHttpSetOption(Some(s.0), WINHTTP_OPTION_DECOMPRESSION, Some(&3u32.to_ne_bytes()));
        let c = H(WinHttpConnect(s.0, &HSTRING::from(host), port, 0));
        if c.0.is_null() {
            return None;
        }
        let r = H(WinHttpOpenRequest(
            c.0,
            if body.is_some() { w!("POST") } else { w!("GET") },
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) },
        ));
        if r.0.is_null() {
            return None;
        }
        let h: Vec<u16> = headers.encode_utf16().collect();
        let b = body.unwrap_or("").as_bytes();
        WinHttpSendRequest(
            r.0,
            if h.is_empty() { None } else { Some(&h) },
            if b.is_empty() { None } else { Some(b.as_ptr() as _) },
            b.len() as u32,
            b.len() as u32,
            0,
        )
        .ok()?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).ok()?;
        let ask = |what: u32| {
            let (mut v, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, what | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut v as *mut u32 as _), &mut n, std::ptr::null_mut())
                .is_ok()
                .then_some(v)
        };
        let code = ask(WINHTTP_QUERY_STATUS_CODE)?;
        let size = ask(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as u64;
        let mut buf = vec![0u8; 131072];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n).ok()?;
            if n == 0 {
                break;
            }
            if !sink(code, size, &buf[..n as usize]) {
                return None;
            }
        }
        Some(code)
    }
}
/// The status and the body; None when there was no answer at all.
pub fn get(url: &str, headers: &str) -> Option<(u32, Vec<u8>)> {
    let mut out = vec![];
    let c = request(12000, url, headers, None, &mut |_, _, b| {
        out.extend_from_slice(b);
        out.len() < 40_000_000
    })?;
    Some((c, out))
}
pub fn post(url: &str, form: &[(&str, &str)]) -> Option<(u32, Vec<u8>)> {
    post_slow(url, form, 12000)
}
pub fn post_slow(url: &str, form: &[(&str, &str)], wait: i32) -> Option<(u32, Vec<u8>)> {
    let b = form.iter().map(|(k, v)| format!("{k}={}", esc(v))).collect::<Vec<_>>().join("&");
    let mut out = vec![];
    let c = request(wait, url, "Content-Type: application/x-www-form-urlencoded\r\n", Some(&b), &mut |_, _, b| {
        out.extend_from_slice(b);
        true
    })?;
    Some((c, out))
}
/// Saves a large file, telling how far it has come: (bytes so far, bytes in all or 0).
pub fn save(url: &str, to: &std::path::Path, mut say: impl FnMut(u64, u64)) -> bool {
    use std::io::Write;
    let Ok(mut f) = std::fs::File::create(to) else { return false };
    let (mut n, mut all) = (0u64, 0u64);
    let c = request(60000, url, "", None, &mut |c, size, b| {
        if c != 200 {
            return true;
        }
        all = size;
        n += b.len() as u64;
        say(n, size);
        f.write_all(b).is_ok()
    });
    c == Some(200) && (all == 0 || n == all)
}
/// The body as text, trying again after a dropped connection or a busy server; None when it isn't there.
pub fn text(url: &str, headers: &str) -> Option<String> {
    for wait in [600, 1500, 0] {
        match get(url, headers) {
            Some((200..=299, b)) => return Some(String::from_utf8_lossy(&b).into_owned()),
            Some((c, _)) if c != 429 && c < 500 => return None,
            _ => {}
        }
        std::thread::sleep(std::time::Duration::from_millis(wait));
    }
    None
}
pub fn esc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
