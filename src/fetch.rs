//! Animated covers: looks one up for an album, and makes it into a film that plays forward and back without a seam (with ffmpeg, which is
//! fetched once). They are kept where the older version keeps them.

use crate::{
    net,
    settings::{folder, Settings},
};
use serde_json::Value;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn key(artist: &str, album: &str) -> String {
    format!("{}|{}", artist.trim().to_lowercase(), album.trim().to_lowercase())
}
pub fn key_of(t: &crate::lyrics::Track) -> String {
    key(&t.artist, if t.album.trim().is_empty() { &t.title } else { &t.album })
}
fn passing() -> PathBuf {
    std::env::temp_dir().join("Lyriq").join("StreamingArtwork")
}
fn place(k: &str, keep: bool) -> PathBuf {
    let d = if keep { folder().join("AutoArtwork") } else { passing() };
    let _ = std::fs::create_dir_all(&d);
    d.join(k.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect::<String>() + ".mp4")
}
/// With "Minimise storage", covers don't outlive the app.
pub fn sweep(_: &Settings) {
    let _ = std::fs::remove_dir_all(passing());
}

fn best(v: &Value) -> Option<String> {
    fn walk(v: &Value, name: &str, sq: &mut Option<String>, any: &mut Option<String>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    walk(x, k, sq, any);
                }
            }
            Value::Array(a) => {
                for x in a {
                    walk(x, name, sq, any);
                }
            }
            Value::String(s) => {
                let l = s.to_lowercase();
                if !l.starts_with("http") || !(l.contains(".m3u8") || l.contains(".mp4")) {
                    return;
                }
                if any.is_none() {
                    *any = Some(s.clone());
                }
                let n = name.to_lowercase();
                if (n.contains("square") || l.contains("square")) && !(n.contains("tall") || l.contains("tall")) && sq.is_none() {
                    *sq = Some(s.clone());
                }
            }
            _ => {}
        }
    }
    let (mut s, mut a) = (None, None);
    walk(v, "", &mut s, &mut a);
    s.or(a)
}
fn look(url: String) -> Option<String> {
    best(&serde_json::from_str(&net::text(&url, "")?).ok()?)
}
/// The film for an album: one made before, or a new one. None when there isn't any.
pub fn find(artist: &str, album: &str, quality: i64, keep: bool, say: &dyn Fn(String)) -> Option<PathBuf> {
    let to = place(&key(artist, album), keep);
    if to.exists() {
        return Some(to);
    }
    say("Looking for an animated cover...".into());
    let u = look(format!("https://artwork.m8tec.top/api/v1/artwork/search?artist={}&album={}", net::esc(artist), net::esc(album)))?;
    make(&u, &to, quality, say)
}
pub fn from_link(link: &str, artist: &str, album: &str, quality: i64, say: &dyn Fn(String)) -> Option<PathBuf> {
    say("Looking up Apple Music link...".into());
    let u = look(format!("https://artwork.m8tec.top/api/v1/artwork/url?url={}", net::esc(link)))?;
    make(&u, &place(&key(artist, album), true), quality, say)
}
pub fn from_file(path: &str, artist: &str, album: &str, quality: i64, say: &dyn Fn(String)) -> Option<PathBuf> {
    make(path, &place(&key(artist, album), true), quality, say)
}

fn tool(say: &dyn Fn(String)) -> Option<PathBuf> {
    let dir = folder().join("ffmpeg");
    let exe = dir.join("ffmpeg.exe");
    let good = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.len() > 10_000_000);
    if good(&exe) {
        return Some(exe);
    }
    let _ = std::fs::create_dir_all(&dir);
    let tmp = std::env::temp_dir().join(format!("lyriq-ffmpeg-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    let zip = tmp.join("ffmpeg.zip");
    for url in [
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
        "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
    ] {
        let (mut last, t0) = (u64::MAX, std::time::Instant::now());
        say("Downloading the video tool (one time)...".into());
        if !net::save(url, &zip, |n, all| {
            let p = if all > 0 { n * 100 / all } else { n / 1_000_000 };
            if p != last {
                last = p;
                say(if all > 0 {
                    format!(
                        "Downloading the video tool (one time): {p}% of {} MB, {:.1} MB/s",
                        all / 1_000_000,
                        n as f64 / 1e6 / t0.elapsed().as_secs_f64().max(0.5)
                    )
                } else {
                    format!("Downloading the video tool (one time): {p} MB")
                });
            }
        }) {
            crate::log(&format!("ffmpeg: download from {url} failed"));
            continue;
        }
        // (Windows' own tar opens zip files)
        say("Unpacking the video tool...".into());
        let _ = Command::new("tar").args(["-xf"]).arg(&zip).arg("-C").arg(&tmp).creation_flags(0x0800_0000).status();
        let found = std::fs::read_dir(&tmp).ok()?.flatten().map(|d| d.path().join("bin").join("ffmpeg.exe")).find(|p| p.exists());
        if let Some(f) = found {
            let _ = std::fs::rename(&f, &exe).or_else(|_| std::fs::copy(&f, &exe).map(|_| ()));
        }
        if good(&exe) {
            break;
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    good(&exe).then_some(exe)
}
fn clock(s: &str, after: &str) -> Option<f64> {
    let i = s.rfind(after)? + after.len();
    let mut p = s[i..].trim_start().split([' ', ',']).next()?.split(':');
    Some(p.next()?.parse::<f64>().ok()? * 3600.0 + p.next()?.parse::<f64>().ok()? * 60.0 + p.next()?.parse::<f64>().ok()?)
}
fn make(input: &str, to: &Path, quality: i64, say: &dyn Fn(String)) -> Option<PathBuf> {
    let exe = tool(say)?;
    say("Making the animated cover...".into());
    let (preset, crf, wide) = match quality {
        0 => ("slow", "18", 1440),
        2 => ("veryfast", "28", 480),
        _ => ("veryfast", "23", 1080),
    };
    let tmp = to.with_extension("tmp.mp4");
    let f = format!("[0:v]scale='min({wide},iw)':-2,fps=fps=30,split[fwd][torev];[torev]reverse[rev];[fwd][rev]concat=n=2:v=1:a=0[outv]");
    let mut p = Command::new(exe)
        .args([
            "-y",
            "-nostdin",
            "-t",
            "45",
            "-i",
            input,
            "-filter_complex",
            &f,
            "-map",
            "[outv]",
            "-an",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-preset",
            preset,
            "-crf",
            crf,
            "-movflags",
            "+faststart",
        ])
        .arg(&tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(0x0800_0000)
        .spawn()
        .ok()?;
    let (mut e, mut b, mut all, mut last) = (p.stderr.take()?, [0u8; 4096], String::new(), -1);
    let t0 = std::time::Instant::now();
    let mut total = 0.0;
    while let Ok(n) = e.read(&mut b) {
        if n == 0 {
            break;
        }
        all.push_str(&String::from_utf8_lossy(&b[..n]));
        if total == 0.0 {
            total = clock(&all, "Duration:").unwrap_or(0.0).min(45.0) * 2.0;
        }
        if let Some(t) = clock(&all, "time=").filter(|_| total > 0.0) {
            let v = (t / total * 100.0).clamp(0.0, 99.0) as i32;
            if v != last {
                last = v;
                say(format!("Making the animated cover... {v}%"));
            }
        }
        if all.len() > 100_000 {
            let mut i = all.len() - 4000;
            while !all.is_char_boundary(i) {
                i += 1;
            }
            all = all[i..].to_string();
        }
        if t0.elapsed().as_secs() > 180 {
            let _ = p.kill();
        }
    }
    if !p.wait().ok()?.success() || !tmp.exists() {
        crate::log(&format!("ffmpeg failed: {}", all.chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect::<String>()));
        let _ = std::fs::remove_file(&tmp);
        return None;
    }
    // the old film may still be playing: then the new one gets a name of its own
    let mut to = to.to_path_buf();
    if std::fs::rename(&tmp, &to).is_err() {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
        to = to.with_file_name(format!("{}_{n}.mp4", to.file_stem()?.to_string_lossy()));
        std::fs::rename(&tmp, &to).ok()?;
    }
    let side = |x: &str| {
        let mut s = to.clone().into_os_string();
        s.push(x);
        PathBuf::from(s)
    };
    let _ = std::fs::write(side(".boom"), "1");
    if let Some(t) = clock(&all, "time=") {
        let _ = std::fs::write(side(".duration"), t.to_string());
    }
    Some(to)
}
/// True for a film that doesn't play back to its start by itself.
pub fn plain(p: &str) -> bool {
    !Path::new(&format!("{p}.boom")).exists()
}
pub fn there_and_back(p: &str, quality: i64) -> Option<PathBuf> {
    let q = Path::new(p);
    make(p, &q.with_file_name(format!("{}_loop.mp4", q.file_stem()?.to_string_lossy())), quality, &|_| {})
}
pub fn test() -> Vec<(&'static str, bool)> {
    vec![
        (
            "the square film is chosen",
            best(&serde_json::json!({"a": {"tall": "https://x/t.m3u8"}, "b": [{"square_url": "https://x/s.m3u8"}]})).as_deref()
                == Some("https://x/s.m3u8"),
        ),
        ("ffmpeg's clock is read", clock("frame=1 time=00:01:02.50 bitrate", "time=") == Some(62.5)),
    ]
}
