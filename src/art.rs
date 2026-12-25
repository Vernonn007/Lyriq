//! What is taken from a song's cover: the colours of the words, the colours of the scenes, and the blurred picture behind everything.

use crate::{
    gfx::*,
    lyrics::{first_artist, Track},
    net,
    settings::folder,
};
use serde_json::Value;

/// A smaller copy, averaged so that nothing flickers or breaks up. Never larger than the original.
pub fn shrink(p: &Pic, w: usize, h: usize) -> Pic {
    let (w, h) = (w.clamp(1, p.w), h.clamp(1, p.h));
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        let (y0, y1) = (y * p.h / h, ((y + 1) * p.h / h).max(y * p.h / h + 1));
        for x in 0..w {
            let (x0, x1) = (x * p.w / w, ((x + 1) * p.w / w).max(x * p.w / w + 1));
            let mut s = [0u32; 4];
            for q in y0..y1 {
                for c in p.px[(q * p.w + x0) * 4..(q * p.w + x1) * 4].chunks_exact(4) {
                    for k in 0..4 {
                        s[k] += c[k] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            for k in 0..4 {
                px[(y * w + x) * 4 + k] = (s[k] / n) as u8;
            }
        }
    }
    Pic { w, h, px }
}
fn hue(r: f64, g: f64, b: f64) -> f64 {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    if d < 1e-4 {
        return 0.0;
    }
    let h = 60.0
        * if mx == r {
            ((g - b) / d) % 6.0
        } else if mx == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
    if h < 0.0 {
        h + 360.0
    } else {
        h
    }
}
fn col(r: f64, g: f64, b: f64) -> Col {
    Col { r: r as f32, g: g as f32, b: b as f32, a: 1.0 }
}

/// Up to four different colours for the words, best first, all light enough to read on black. Empty for a grey cover.
pub fn palette(p: &Pic) -> Vec<Col> {
    let s = shrink(p, 36, 36);
    let mut best = [(-1.0, Col::WHITE, 0u32); 12];
    for c in s.px.chunks_exact(4) {
        if c[3] < 200 {
            continue;
        }
        let (b, g, r) = (c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let l = (mx + mn) / 2.0;
        let sat = if mx - mn < 1e-5 { 0.0 } else { (mx - mn) / (1.0 - (mx + mn - 1.0).abs()) };
        if !(0.04..=0.95).contains(&l) || sat < 0.08 {
            continue;
        }
        let q = &mut best[(hue(r, g, b) / 30.0) as usize % 12];
        q.2 += 1;
        let v = sat * (1.0 - (l - 0.5).abs());
        if v > q.0 {
            q.0 = v;
            q.1 = col(r, g, b);
        }
    }
    let mut v: Vec<_> = best.into_iter().filter(|q| q.2 > 0).collect();
    v.sort_by(|a, b| (b.0 * (b.2 as f64 + 1.0).ln()).total_cmp(&(a.0 * (a.2 as f64 + 1.0).ln())));
    let base: Vec<Col> = v
        .into_iter()
        .take(4)
        .map(|q| {
            let c = q.1;
            let l = (c.r.max(c.g).max(c.b) + c.r.min(c.g).min(c.b)) as f64 / 2.0;
            c.mix(Col::WHITE, if l < 0.5 { (0.5 - l) / (1.0 - l) } else { 0.12 }.clamp(0.12, 0.8))
        })
        .collect();
    if base.is_empty() {
        return base;
    }
    let mut out = base.clone();
    for (i, d) in [0.22, -0.22, 0.38, -0.38].into_iter().enumerate() {
        if out.len() >= 3 {
            break;
        }
        let c = base[i % base.len()];
        out.push(if d > 0.0 { c.mix(Col::WHITE, d) } else { c.mix(Col::BLACK, -d) });
    }
    out
}
/// Three glowing colours and a dark one, for the scenes.
pub fn scene(p: &Pic) -> [Col; 4] {
    let s = shrink(p, 48, 48);
    let mut bin = [[0.0f64; 4]; 12];
    let mut sum = [0.0; 3];
    let n = (s.w * s.h) as f64;
    for c in s.px.chunks_exact(4) {
        let (b, g, r) = (c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0);
        sum[0] += r;
        sum[1] += g;
        sum[2] += b;
        let mx = r.max(g).max(b);
        let d = mx - r.min(g).min(b);
        if mx < 0.12 || d < 0.08 {
            continue;
        }
        let w = d / mx * mx.powf(1.5);
        let q = &mut bin[(hue(r, g, b) / 30.0) as usize % 12];
        for (k, v) in [w, r * w, g * w, b * w].into_iter().enumerate() {
            q[k] += v;
        }
    }
    let mut v: Vec<_> = bin.into_iter().filter(|q| q[0] > 0.0).collect();
    v.sort_by(|a, b| b[0].total_cmp(&a[0]));
    let mut out: Vec<Col> = v
        .iter()
        .take(3)
        .map(|q| {
            let m = q[1].max(q[2]).max(q[3]).max(0.01 * q[0]);
            col(q[1] / m, q[2] / m, q[3] / m)
        })
        .collect();
    for f in [0x5AC8FA, 0xAF52DE, 0xFF7A90] {
        if out.len() < 3 {
            out.push(Col::hex(f));
        }
    }
    let k = 0.35 / n;
    [out[0], out[1], out[2], col(sum[0] * k, sum[1] * k, sum[2] * k)]
}

pub fn blur(px: &mut Vec<u8>, w: usize, h: usize, r: usize) {
    let r = r.max(1) as i64;
    let mut tmp = vec![0u8; px.len()];
    let win = (r * 2 + 1) as u32;
    let pass = |s: &[u8], d: &mut [u8], len: usize, lines: usize, step: usize, ls: usize| {
        for l in 0..lines {
            for c in 0..3 {
                let at = |i: i64| s[l * ls + i.clamp(0, len as i64 - 1) as usize * step + c] as u32;
                let mut sum: u32 = (-r..=r).map(at).sum();
                for i in 0..len {
                    d[l * ls + i * step + c] = (sum / win) as u8;
                    sum = sum + at(i as i64 + r + 1) - at(i as i64 - r);
                }
                d.iter_mut().skip(l * ls + 3).step_by(step).take(len).for_each(|a| *a = 255);
            }
        }
    };
    for _ in 0..3 {
        pass(px, &mut tmp, w, h, 4, w * 4);
        pass(&tmp, px, h, w, w * 4, 4);
    }
}
/// The picture behind the cover: the cover carried on to both sides, blurred, in fuller colour. `amount` runs from 0 to 1.
pub fn backdrop(p: &Pic, amount: f64, aspect: f64, fill: bool) -> Pic {
    let amount = amount.clamp(0.0, 1.0);
    let h = (420.0 - amount * 190.0).round() as usize;
    let radius = (3.0 + amount * 9.0) * h as f64 / (220.0 - amount * 164.0);
    let w = ((h as f64 * aspect).round() as usize).clamp(h, h * 3);
    let c = shrink(p, (p.w * h / p.h).max(1), h);
    let mut px = vec![255u8; w * h * 4];
    let x0 = (w as i64 - c.w as i64) / 2;
    let per = 2 * c.w as i64;
    // the cover in the middle and its mirror image to either side: no seam, and it reads as more of the picture
    for y in 0..h {
        let sy = (y * c.h / h).min(c.h - 1);
        for x in 0..w {
            let mut m = (x as i64 - x0).rem_euclid(per);
            if m >= c.w as i64 {
                m = per - 1 - m;
            }
            let s = (sy * c.w + m as usize) * 4;
            let d = (y * w + x) * 4;
            px[d..d + 3].copy_from_slice(&c.px[s..s + 3]);
        }
    }
    if fill {
        // or the cover enlarged to fill the window
        let k = (c.w as f64 / w as f64).min(c.h as f64 / h as f64);
        let (ox, oy) = ((c.w as f64 - w as f64 * k) / 2.0, (c.h as f64 - h as f64 * k) / 2.0);
        for i in 0..w * h {
            let (sx, sy) = (((i % w) as f64 * k + ox) as usize, ((i / w) as f64 * k + oy) as usize);
            let s = (sy.min(c.h - 1) * c.w + sx.min(c.w - 1)) * 4;
            px[i * 4..i * 4 + 3].copy_from_slice(&c.px[s..s + 3]);
        }
    }
    if x0 > 0 && !fill {
        let mut far = px.clone();
        blur(&mut far, w, h, ((h as f64 * 0.10).round() as usize).max(3)); // further out it settles into smooth colour
        for y in 0..h {
            for x in 0..w {
                let sx = x as i64 - x0;
                if sx >= 0 && sx < c.w as i64 {
                    continue;
                }
                let d = if sx < 0 { -sx } else { sx - c.w as i64 + 1 } as f64 / x0 as f64;
                let d = (d / 0.6).clamp(0.0, 1.0);
                let t = d * d * (3.0 - 2.0 * d);
                let i = (y * w + x) * 4;
                for k in 0..3 {
                    px[i + k] = (px[i + k] as f64 * (1.0 - t) + far[i + k] as f64 * t) as u8;
                }
            }
        }
    }
    blur(&mut px, w, h, radius.round() as usize);
    let mut seed = 2463534242u32;
    for c in px.chunks_exact_mut(4) {
        let l = 0.114 * c[0] as f32 + 0.587 * c[1] as f32 + 0.299 * c[2] as f32;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let n = (seed & 3) as f32 - 1.0;
        for v in &mut c[..3] {
            *v = ((l + (*v as f32 - l) * 1.55).clamp(0.0, 255.0) + n).clamp(0.0, 255.0) as u8;
        }
    }
    Pic { w, h, px }
}

/// A sharper cover from iTunes or Deezer, for local files whose own is small. Kept on disk.
pub fn sharper(t: &Track) -> Option<Vec<u8>> {
    let (artist, album) = (first_artist(&t.artist), if t.album.trim().is_empty() { &t.title } else { &t.album });
    if artist.is_empty() || album.trim().is_empty() {
        return None;
    }
    let dir = folder().join("ArtCache");
    let key = format!("{artist}|{album}").to_lowercase().bytes().fold(0xcbf29ce484222325u64, |h, x| (h ^ x as u64).wrapping_mul(0x100000001b3));
    let (file, miss) = (dir.join(format!("r{key:016x}.jpg")), dir.join(format!("r{key:016x}.none")));
    if let Ok(b) = std::fs::read(&file) {
        return Some(b);
    }
    if std::fs::metadata(&miss).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() < 14 * 86400)) {
        return None;
    }
    let n = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let like = |a: &str, b: &str| {
        let (a, b) = (n(a), n(b));
        !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
    };
    let ask = |u: String| net::text(&u, "").and_then(|s| serde_json::from_str::<Value>(&s).ok());
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let itunes = ask(format!("https://itunes.apple.com/search?term={}&entity=album&limit=8", net::esc(&format!("{artist} {album}"))));
    let answered = itunes.is_some();
    let url = itunes
        .and_then(|v| {
            v["results"]
                .as_array()?
                .iter()
                .find(|r| like(&s(&r["artistName"]), &artist) && like(&s(&r["collectionName"]), album))
                .map(|r| s(&r["artworkUrl100"]).replace("100x100bb", "1400x1400bb"))
        })
        .or_else(|| {
            ask(format!("https://api.deezer.com/search/album?q={}&limit=8", net::esc(&format!("artist:\"{artist}\" album:\"{album}\""))))?["data"]
                .as_array()?
                .iter()
                .find(|r| like(&s(&r["artist"]["name"]), &artist) && like(&s(&r["title"]), album))
                .map(|r| s(&r["cover_xl"]))
        })
        .filter(|u| u.starts_with("https://"));
    let _ = std::fs::create_dir_all(&dir);
    let Some(url) = url else {
        if answered {
            let _ = std::fs::write(miss, "");
        }
        return None;
    };
    match net::get(&url, "") {
        Some((200, b)) if b.len() > 8000 => {
            let _ = std::fs::write(file, &b);
            Some(b)
        }
        _ => None,
    }
}

pub fn test() -> Vec<(&'static str, bool)> {
    let mut px = vec![];
    for y in 0..300 {
        for x in 0..300 {
            px.extend_from_slice(if (x / 150 + y / 150) % 2 == 0 { &[40u8, 60, 220, 255] } else { &[200, 120, 20, 255] });
        }
    }
    let p = Pic { w: 300, h: 300, px };
    let v = palette(&p);
    let b = backdrop(&p, 0.65, 16.0 / 9.0, false);
    let grey = Pic { w: 8, h: 8, px: [90, 90, 90, 255].repeat(64) };
    vec![
        ("both of a cover's colours are found", v.len() >= 3 && v.iter().any(|c| c.r > c.b) && v.iter().any(|c| c.b > c.r)),
        ("a grey cover has none", palette(&grey).is_empty()),
        (
            "the backdrop is as wide as the window",
            (b.w as f64 / b.h as f64 - 16.0 / 9.0).abs() < 0.01 && b.px.len() == b.w * b.h * 4 && b.px[3] == 255,
        ),
    ]
}
