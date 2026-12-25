//! The lyrics as messages: as banners on a lock screen, or as a chat, with its effects and its maps.

use crate::{
    gfx::*,
    maps::{self, Map},
    song::{Song, Word},
    styles::*,
};
use regex::Regex;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

type R4 = (f64, f64, f64, f64);
const fn argb(v: u32) -> Col {
    let c = Col::hex(v & 0xFFFFFF);
    Col { r: c.r, g: c.g, b: c.b, a: (v >> 24) as f32 / 255.0 }
}
const GREY: Col = Col::hex(0xA6A6AE);
const DIM: Col = Col::hex(0x9A9AA2);
const RED: Col = Col::hex(0xFF3B30);
const LAND: Col = Col::hex(0x1B1E25);
const RIM: [(f64, Col); 3] = [(0.0, argb(0xA0FFFFFF)), (0.5, argb(0x2AFFFFFF)), (1.0, argb(0x70FFFFFF))];
const BLUE: [(f64, Col); 2] = [(0.0, Col::hex(0x478BFA)), (1.0, Col::hex(0x2F72F0))];
const GLASS: [(f64, Col); 2] = [(0.0, argb(0x786E6E76)), (1.0, argb(0x9034343A))];
const PARTY: [Col; 8] =
    [RED, Col::hex(0xFF9500), Col::hex(0xFFCC00), Col::hex(0x34C759), Col::hex(0x0A84FF), Col::hex(0xAF52DE), Col::hex(0xFF2D55), Col::hex(0x5AC8FA)];
const ROADS: [(u32, f64); 6] = [(0x424751, 1.6), (0x515663, 3.0), (0x606675, 4.2), (0x6C7283, 5.2), (0x7B8192, 6.4), (0x928D76, 7.4)];

/// The same number for the same three, from 0 to 1.
fn r(a: usize, b: usize, c: usize) -> f64 {
    let mut h = (a as u32).wrapping_mul(73856093) ^ (b as u32).wrapping_mul(19349663) ^ (c as u32).wrapping_mul(83492791);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^= h >> 15;
    (h & 0xFFFFFF) as f64 / 16777216.0
}
fn back_out(t: f64, c: f64) -> f64 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + (c + 1.0) * t.powi(3) + c * t * t
}
fn smoother(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}
fn about(x: f64, y: f64, sx: f64, sy: f64) -> Mat {
    Mat::mv(-x, -y).then(Mat::sc(sx, sy)).then(Mat::mv(x, y))
}
fn turned(x: f64, y: f64, deg: f64) -> Mat {
    Mat::mv(-x, -y).then(Mat::rot(deg)).then(Mat::mv(x, y))
}
fn face(bold: bool) -> Font {
    if bold {
        Font::Bold
    } else {
        Font::Semi
    }
}
fn wide(g: &Gfx, s: &str, size: f64, bold: bool) -> f64 {
    g.shape(face(bold), s).w * size / 100.0
}
fn high(g: &Gfx, s: &str, size: f64, bold: bool) -> f64 {
    g.shape(face(bold), s).h * size / 100.0
}
/// Text by its top left corner; returns how wide it is.
fn put(cv: &mut Cv, s: &str, x: f64, y: f64, size: f64, bold: bool, c: Col) -> f64 {
    let b = cv.g.shape(face(bold), s).base;
    cv.text(face(bold), s, x, y + b * size / 100.0, size, c)
}
fn mid(cv: &mut Cv, s: &str, cx: f64, y: f64, size: f64, bold: bool, c: Col) {
    let w = wide(cv.g, s, size, bold);
    put(cv, s, cx - w / 2.0, y, size, bold, c);
}

// ------------------------------------------------------------------ who says what, and what happens then

#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    Nothing,
    Confetti,
    Balloons,
    Fireworks,
    Lasers,
    Love,
    Spotlight,
    Echo,
    Slam,
    Loud,
    Gentle,
    Ink,
    Map,
}
impl Do {
    fn named(s: &str) -> Do {
        match s {
            "Confetti" => Do::Confetti,
            "Balloons" => Do::Balloons,
            "Fireworks" => Do::Fireworks,
            "Lasers" => Do::Lasers,
            "Love" => Do::Love,
            "Spotlight" => Do::Spotlight,
            "Echo" => Do::Echo,
            "Slam" => Do::Slam,
            "Loud" => Do::Loud,
            "Gentle" => Do::Gentle,
            "Ink" => Do::Ink,
            _ => Do::Nothing,
        }
    }
    /// Fills the screen, rather than moving the bubble.
    fn screen(self) -> bool {
        matches!(self, Do::Confetti | Do::Balloons | Do::Fireworks | Do::Lasers | Do::Love | Do::Spotlight | Do::Echo)
    }
}
struct Msg {
    words: Vec<Word>,
    blue: bool,
    fx: Do,
    at: f64,
    place: String,
    deco: Vec<&'static str>,
}
impl Msg {
    fn start(&self) -> f64 {
        self.words[0].a
    }
    fn end(&self) -> f64 {
        self.words[self.words.len() - 1].b
    }
}
struct Rules {
    deco: Vec<(Vec<&'static str>, Regex)>,
    fx: Vec<(Do, Regex)>,
    map: Regex,
    feat: Regex,
    feat_title: Regex,
}
fn rules() -> &'static Rules {
    static R: OnceLock<Rules> = OnceLock::new();
    R.get_or_init(|| Rules {
        deco: maps::table("deco").map(|(e, x)| (e.split(' ').collect(), Regex::new(x).unwrap())).collect(),
        fx: maps::table("fx").map(|(f, x)| (Do::named(f), Regex::new(x).unwrap())).collect(),
        map: Regex::new(maps::table("map").next().unwrap().1).unwrap(),
        feat: Regex::new(r"\s(feat\.?|ft\.?|featuring|with|x|&|vs\.?)\s").unwrap(),
        feat_title: Regex::new(r"[\(\[]\s*(feat\.?|ft\.?|featuring|with)\s").unwrap(),
    })
}
fn sides(song: &Song, duet: bool) -> Vec<bool> {
    let l = &song.lines;
    let n = l.len();
    let norm: Vec<String> = l.iter().map(|l| l.text().to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()).collect();
    let mut count: HashMap<&str, usize> = HashMap::new();
    for k in &norm {
        *count.entry(k).or_default() += 1;
    }
    let rep = |i: usize| !norm[i].is_empty() && count[norm[i].as_str()] > 1;
    let gap = |i: usize| if i == 0 { 0.0 } else { l[i].a - l[i - 1].words[l[i - 1].words.len() - 1].b };
    let mut sec = vec![0; n];
    for i in 1..n {
        sec[i] = sec[i - 1] + (gap(i) > 2200.0 || rep(i) != rep(i - 1)) as usize;
    }
    // a part that is mostly lines heard more than once is a chorus
    let mut tally = vec![(0, 0); sec[n - 1] + 1];
    for i in 0..n {
        tally[sec[i]].0 += 1;
        tally[sec[i]].1 += rep(i) as usize;
    }
    let chorus = |i: usize| {
        let t = tally[sec[i]];
        t.1 * 2 >= t.0
    };
    let mut out = vec![true; n];
    if duet {
        let (mut verse, mut last) = (0, usize::MAX);
        for i in 0..n {
            if !chorus(i) && sec[i] != last {
                verse += 1;
                last = sec[i];
            }
            out[i] = chorus(i) || verse % 2 == 1;
        }
    } else {
        let (mut blue, mut run) = (true, 0);
        for i in 0..n {
            if i > 0 && (gap(i) > 1200.0 || sec[i] != sec[i - 1] || run >= 2) {
                blue = !blue;
                run = 0;
            }
            out[i] = blue;
            run += 1;
        }
    }
    for i in 0..n {
        let t = l[i].text();
        let t = t.trim();
        if t.len() > 1 && t.starts_with('(') && t.ends_with(')') {
            out[i] = false;
        }
    }
    out
}
fn plan(song: &Song, artist: &str, title: &str) -> Vec<Msg> {
    let l = &song.lines;
    let n = l.len();
    if n == 0 {
        return vec![];
    }
    let ru = rules();
    let (a, t) = (format!(" {} ", artist.to_lowercase()), title.to_lowercase());
    let duet = ru.feat.is_match(&a) || a.contains([',', ';', '/']) || ru.feat_title.is_match(&t);
    let mut blue = sides(song, duet);
    let b = blue.iter().filter(|b| **b).count() as f64;
    if n >= 6 && (b > n as f64 * 0.85 || b < n as f64 * 0.15) {
        blue = sides(song, false);
    }

    let mut fx = vec![(Do::Nothing, 0.0, String::new()); n];
    let (mut last_screen, mut last_bubble, mut last_map, mut maps_n) = (f64::MIN, f64::MIN, f64::MIN, 0);
    let mut last_kind: Vec<(Do, f64)> = vec![];
    let mut been: HashMap<String, usize> = HashMap::new();
    for i in 0..n {
        let w = &l[i].words;
        let text = l[i].text();
        let low = text.to_lowercase().replace('\u{2019}', "'");
        let when = |s: &str, at: usize| w[s.bytes().take(at).filter(|b| *b == b' ').count().min(w.len() - 1)].a;
        if maps_n < 12 {
            let found = maps::landmark(&text).map(|(p, at)| (p, when(&text, at))).or_else(|| ru.map.find(&low).map(|m| ("", when(&low, m.start()))));
            if let Some((p, ms)) = found {
                if ms - last_map > 8000.0 {
                    let nth = been.entry(p.to_string()).or_default();
                    let place = if p.is_empty() {
                        format!("#home:{nth}")
                    } else {
                        let v = maps::sights(p);
                        v[*nth % v.len()].clone()
                    };
                    *nth += 1;
                    fx[i] = (Do::Map, l[i].a, place);
                    last_map = ms;
                    maps_n += 1;
                    continue;
                }
            }
        }
        for (f, re) in &ru.fx {
            let Some(m) = re.find(&low) else { continue };
            let ms = when(&low, m.start());
            let same = last_kind.iter().rev().find(|k| k.0 == *f).is_some_and(|k| ms - k.1 < 9000.0);
            if if f.screen() { ms - last_screen < 6000.0 || same } else { ms - last_bubble < 4000.0 } {
                continue;
            }
            fx[i] = (*f, ms, String::new());
            if f.screen() {
                last_screen = ms;
                last_kind.push((*f, ms));
            } else {
                last_bubble = ms;
            }
            break;
        }
        if fx[i].0 == Do::Nothing {
            let caps = w
                .iter()
                .filter(|w| {
                    w.t.chars().count() > 2
                        && w.t.chars().any(|c| c.is_alphabetic())
                        && w.t.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase())
                })
                .count();
            if (caps > 1 || text.trim_end().ends_with('!')) && w[0].a - last_bubble > 8000.0 {
                last_bubble = w[0].a;
                fx[i] = (Do::Loud, last_bubble, String::new());
            }
        }
    }

    // what is sung in brackets is a message of its own
    let mut out = vec![];
    for i in 0..n {
        let mut segs: Vec<(bool, Vec<Word>)> = vec![];
        let (mut inside, mut fresh) = (false, true);
        for w in &l[i].words {
            if w.t.trim_start().starts_with(['(', '\u{FF08}']) {
                inside = true;
            }
            let close = inside && w.t.trim_end_matches([',', '.', '!', '?', ';', ':', '\u{FF0C}']).ends_with([')', '\u{FF09}']);
            let t = w.t.replace(['(', ')', '\u{FF08}', '\u{FF09}'], "").replace('\u{FF0C}', ",");
            let t = t.trim();
            if t.chars().any(|c| c.is_alphanumeric()) {
                if fresh || segs.last().unwrap().0 != inside {
                    segs.push((inside, vec![]));
                    fresh = false;
                }
                segs.last_mut().unwrap().1.push(Word { t: t.into(), ..*w });
            } else if let Some(p) = segs.last_mut().and_then(|s| s.1.last_mut()) {
                p.t += t;
            }
            if close {
                inside = false;
            }
        }
        if segs.is_empty() {
            continue;
        }
        if segs.iter().all(|s| s.0) {
            segs = vec![(true, segs.into_iter().flat_map(|s| s.1).collect())];
        }
        let mut first = true;
        for (ad, words) in segs {
            let low = words.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ").to_lowercase().replace('\u{2019}', "'");
            let deco = ru.deco.iter().find(|d| d.1.is_match(&low)).map_or(vec![], |d| d.0.clone());
            let mut m = Msg { words, blue: !ad && blue[i], fx: Do::Nothing, at: 0.0, place: String::new(), deco };
            let f = &fx[i];
            if f.0 == Do::Map {
                if first && !ad {
                    m.fx = Do::Map;
                    m.at = m.start();
                    m.place = f.2.clone();
                }
            } else if f.1 >= m.start() - 1.0 && f.1 <= m.end() {
                m.fx = f.0;
                m.at = f.1;
            }
            if !ad {
                first = false;
            }
            out.push(m);
        }
    }
    out
}

// ------------------------------------------------------------------ the style

struct Wrap {
    at: Vec<(f64, f64)>,
    rows: f64,
    w: f64,
}
struct Icon {
    glyph: Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap1>,
    a: Col,
    b: Col,
}
#[derive(Default)]
pub struct Messages {
    song: u64,
    who: String,
    base: Vec<usize>,
    msgs: Vec<Msg>,
    wraps: HashMap<(usize, i64, i64, bool), std::rc::Rc<Wrap>>,
    icons: HashMap<&'static str, Icon>,
    rects: HashMap<usize, R4>,
    ready: HashMap<usize, f64>,
    keep: Option<usize>,
    cur: usize,
    p: f64,
    u: f64,
    size: f64,
    line: f64,
    cw: f64,
    x0: f64,
    artist: String,
    title: String,
}

fn hsv(c: [f64; 3]) -> (f64, f64, f64) {
    let [r, g, b] = c;
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d <= 0.0 {
        0.0
    } else if mx == r {
        60.0 * ((g - b) / d % 6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h.rem_euclid(360.0), if mx <= 0.0 { 0.0 } else { d / mx }, mx)
}
fn rgb(h: f64, s: f64, v: f64) -> Col {
    let f = |n: f64| {
        let k = (n + h / 60.0) % 6.0;
        (v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) as f32
    };
    Col { r: f(5.0), g: f(3.0), b: f(1.0), a: 1.0 }
}
/// An app icon out of an emoji: its shading in white, on a tile of its own colour.
fn icon(g: &Gfx, e: &str) -> Icon {
    let mut tile = [0x5E as f64 / 255.0, 0x5C as f64 / 255.0, 0xE6 as f64 / 255.0];
    let glyph = g.emoji_pic(e).and_then(|mut p| {
        let un = |q: &[u8]| {
            let a = q[3] as f64;
            [q[2] as f64 / a, q[1] as f64 / a, q[0] as f64 / a]
        };
        let lum = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let mut hist = [0usize; 64];
        let (mut s, mut sw, mut n) = ([0.0; 3], 0.0, 0usize);
        for q in p.px.chunks_exact(4).filter(|q| q[3] > 127) {
            let c = un(q);
            let (_, sat, v) = hsv(c);
            hist[((lum(c) * 64.0) as usize).min(63)] += 1;
            n += 1;
            let k = sat * sat * v;
            for i in 0..3 {
                s[i] += c[i] * k;
            }
            sw += k;
        }
        let at = |f: f64| {
            let mut acc = 0;
            hist.iter()
                .position(|c| {
                    acc += c;
                    acc as f64 >= n as f64 * f
                })
                .unwrap_or(0) as f64
        };
        let (lo, hi) = (at(0.06) / 64.0, (at(0.96) + 1.0) / 64.0);
        if sw / n.max(1) as f64 > 0.04 {
            let (h, sa, _) = hsv(s.map(|c| c / sw));
            let c = rgb(h, (sa * 1.1).clamp(0.55, 0.82), 0.93);
            tile = [c.r as f64, c.g as f64, c.b as f64];
        }
        for q in p.px.chunks_exact_mut(4).filter(|q| q[3] > 0) {
            let f = if hi - lo < 0.14 { 1.0 } else { 0.16 + 0.84 * ((lum(un(q)) - lo) / (hi - lo)).clamp(0.0, 1.0).powf(0.45) };
            let v = (q[3] as f64 * f).round() as u8;
            q.fill(v);
        }
        g.bitmap(&p).ok()
    });
    let (h, s, v) = hsv(tile);
    Icon { glyph, a: rgb(h, s * 0.85, (v * 1.08).min(1.0)), b: rgb(h, (s * 1.08).min(1.0), v * 0.82) }
}
/// An arrow, a key or the like: no good as an app icon.
fn symbolic(e: &str) -> bool {
    let c = e.chars().next().unwrap_or(' ') as u32;
    e.contains('\u{20E3}')
        || matches!(c, 0x2190..=0x21FF | 0x2B05..=0x2B07 | 0x2934 | 0x2935 | 0x25AA..=0x25FE | 0x2795..=0x27BF | 0x1F500..=0x1F53D | 0x1F170..=0x1F251 | 0x3297..=0x3299 | 0x2122 | 0x2139 | 0x24C2 | 0x203C | 0x2049)
}
/// Where a line of a banner is best broken in two: near its middle, or where a phrase ends.
fn split_at(w: &[Word]) -> usize {
    let len = |w: &Word| w.t.chars().count() as f64 + 1.0;
    let total: f64 = w.iter().map(len).sum();
    if w.len() < 3 || total < 15.0 {
        return usize::MAX;
    }
    let (mut best, mut score, mut run) = (usize::MAX, f64::MAX, 0.0);
    for i in 0..w.len() - 1 {
        run += len(&w[i]);
        let f = run / total;
        if !(0.22..=0.78).contains(&f) {
            continue;
        }
        let s = (f - 0.5f64).abs() - if w[i].t.ends_with([',', ';', ':', '-', '\u{2014}', ')']) { 0.3 } else { 0.0 };
        if s < score {
            score = s;
            best = i + 1;
        }
    }
    best
}
fn wrap(g: &Gfx, w: &[Word], max: f64, size: f64, line: f64, brk: usize, bold: bool) -> Wrap {
    let (mut x, mut y, mut o) = (0.0, 0.0, Wrap { at: vec![], rows: 1.0, w: 0.0 });
    for (i, q) in w.iter().enumerate() {
        let ww = wide(g, &q.t, size, bold);
        if x > 0.0 && (x + ww > max || i == brk) {
            x = 0.0;
            y += line;
            o.rows += 1.0;
        }
        o.at.push((x, y));
        x += ww;
        o.w = o.w.max(x);
        x += size * 0.27;
    }
    o
}

impl Messages {
    fn wrapped(&mut self, g: &Gfx, x: Option<&Cx>, i: usize, max: f64, size: f64, line: f64, bold: bool) -> std::rc::Rc<Wrap> {
        let key = (i, max.round() as i64, (size * 10.0).round() as i64, bold);
        if self.wraps.len() > 400 {
            self.wraps.clear();
        }
        if let Some(w) = self.wraps.get(&key) {
            return w.clone();
        }
        let w = std::rc::Rc::new(match x {
            Some(x) => {
                let w = &x.song.lines[i].words;
                wrap(g, w, max, size, line, split_at(w), bold)
            }
            None => wrap(g, &self.msgs[i].words, max, size, line, usize::MAX, bold),
        });
        self.wraps.insert(key, w.clone());
        w
    }

    // ---------------- the lock screen

    fn card_h(&mut self, g: &Gfx, x: &Cx, i: usize, tw: f64) -> f64 {
        let u = self.u;
        (self.wrapped(g, Some(x), i, tw, 26.0 * u, 31.0 * u, true).rows * 31.0 * u + 30.0 * u).max(80.0 * u)
    }
    fn lock(&mut self, cv: &mut Cv, x: &Cx, cur: usize, clock: bool) {
        let u = self.u;
        let l = &x.song.lines;
        let cw = (x.w * 0.46).min(780.0 * u);
        let tw = cw - 34.0 * u - 50.0 * u - 15.0 * u - wide(cv.g, "now", 18.0 * u, true) - 14.0 * u;
        let gap = 20.0 * u;
        let y0 = x.h * if clock { 0.58 } else { 0.46 };
        let since = (x.p - l[cur].a) / 1000.0;
        let t = eoc(since / 0.45);
        let h = |me: &mut Self, k: usize| if cur >= k { me.card_h(cv.g, x, cur - k, tw) } else { 0.0 };
        let (h0, h1, h2) = (h(self, 0), h(self, 1), h(self, 2));
        let (g1, g2) = (if cur > 0 { h1 + gap } else { 0.0 }, if cur > 1 { h2 + gap } else { 0.0 });
        let top_b = y0 - (g1 + h0) / 2.0;
        let top_a = y0 - (g2 + h1) / 2.0;
        let left = (x.w - cw) / 2.0;
        let end = l[cur].words[l[cur].words.len() - 1].b;
        if cur > 1 && t < 0.995 {
            self.card(cv, x, cur - 2, cur, (left, lerp(top_a, top_a - 40.0 * u, t), cw, h2), 1.0 - t, 1.0 - 0.05 * t, 0.0, tw);
        }
        if cur > 0 {
            self.card(cv, x, cur - 1, cur, (left, if cur > 1 { lerp(top_a + g2, top_b, t) } else { top_b }, cw, h1), 1.0, 1.0, 0.0, tw);
        }
        let rim = sm(since / 0.25) * (1.0 - sm((x.p - end) / 900.0));
        self.card(cv, x, cur, cur, (left, top_b + g1 + (1.0 - t) * 26.0 * u, cw, h0), sm(since / 0.22), 0.93 + 0.07 * eob(since / 0.5), rim, tw);
    }
    fn card(&mut self, cv: &mut Cv, x: &Cx, i: usize, cur: usize, b: R4, alpha: f64, scale: f64, rim: f64, tw: f64) {
        if alpha <= 0.01 {
            return;
        }
        let u = self.u;
        let (bx, by, w, h) = b;
        let rad = 26.0 * u;
        let words = &x.song.lines[i].words;
        let p = x.p;
        // every word gives the banner a nudge; the last one a big, springy slam
        let pulse = match words.iter().rposition(|w| w.a <= p) {
            Some(k) if i == cur => {
                let t = (p - words[k].a) / 1000.0;
                let (amp, f, d) = if k == words.len() - 1 && k > 0 { (0.16, 2.1, 3.8) } else { (0.014, 4.0, 9.0) };
                if t > 1.2 {
                    0.0
                } else {
                    amp * (-d * t).exp() * (TAU * f * t).sin()
                }
            }
            _ => 0.0,
        };
        let sc = scale * (1.0 + pulse);
        let rim = (rim + pulse * 8.0).min(1.0);
        cv.fade(alpha.min(1.0));
        cv.push(about(bx + w / 2.0, by + h / 2.0, sc, sc));
        cv.rrect(bx - 3.0 * u, by + 2.0 * u, w + 6.0 * u, h + 8.0 * u, rad + 3.0 * u, argb(0x26000000));
        cv.rrect_grad(bx, by, w, h, rad, 0.0, &[(0.0, argb(0x8C5C5C62)), (1.0, argb(0xA82A2A2E))]);
        cv.rrect_grad(bx, by, w, h, rad, 0.0, &[(0.0, argb(0x16FFFFFF)), (0.5, argb(0x00FFFFFF))]);
        cv.rrect_grad(bx, by, w, h, rad, u, &RIM);
        if pulse > 0.02 {
            cv.rring(bx - 6.0 * u, by - 6.0 * u, w + 12.0 * u, h + 12.0 * u, rad + 6.0 * u, 12.0 * u, Col::WHITE.a((pulse * 6.0).min(1.0) * 0.314));
        }
        if rim > 0.02 {
            cv.rring(bx - 3.5 * u, by - 3.5 * u, w + 7.0 * u, h + 7.0 * u, rad + 3.5 * u, 1.7 * u, Col::hex(0xF2F2F6).a(0.847 * rim));
        }
        let s = 50.0 * u;
        let ix = bx + 17.0 * u;
        self.app_icon(cv, x, i, cur, ix, by + (h - s) / 2.0, s);
        let nw = wide(cv.g, "now", 18.0 * u, true);
        put(cv, "now", bx + w - 17.0 * u - nw, by + 14.0 * u, 18.0 * u, true, GREY.a(0.8));
        let (size, line) = (26.0 * u, 31.0 * u);
        let wr = self.wrapped(cv.g, Some(x), i, tw, size, line, true);
        let (tx, ty) = (ix + s + 15.0 * u, by + (h - wr.rows * line) / 2.0 - u);
        for (q, at) in words.iter().zip(&wr.at) {
            let (px, py) = (tx + at.0, ty + at.1);
            let k = if i < cur { 1.0 } else { ((p - q.a + 50.0) / 130.0).clamp(0.0, 1.0) };
            if k <= 0.0 {
                continue;
            }
            if k >= 1.0 {
                put(cv, &q.t, px, py, size, true, Col::WHITE);
                continue;
            }
            let e = eoc(k);
            let bl = 1.0 - e;
            let mh = high(cv.g, &q.t, size, true) / 2.0;
            cv.push(about(px, py + mh, 1.0 + 0.14 * bl, 1.0 + 0.04 * bl));
            let d = bl * 7.0 * u;
            let c = Col::WHITE.a(0.28 * bl * (k * 4.0).min(1.0));
            for f in [-1.0, 1.0, -0.5, 0.5] {
                put(cv, &q.t, px + d * f, py, size, true, c);
            }
            put(cv, &q.t, px, py, size, true, Col::WHITE.a(e.powf(1.6)));
            cv.pop();
        }
        cv.pop();
        cv.unfade();
    }
    /// The banner's app icon: the emoji of the word last sung in it.
    fn app_icon(&mut self, cv: &mut Cv, x: &Cx, i: usize, cur: usize, ix: f64, iy: f64, s: f64) {
        let b = self.base[i];
        let (mut was, mut now, mut at) = (None, None, f64::MIN);
        for (k, w) in x.song.lines[i].words.iter().enumerate() {
            let Some(e) = x.song.emoji.get(b + k).copied().flatten().filter(|e| !symbolic(e)) else { continue };
            if now.is_none() {
                now = Some(e);
            } else if (i < cur || w.a <= x.p) && now != Some(e) {
                was = now;
                now = Some(e);
                at = w.a;
            }
        }
        let now = now.unwrap_or("\u{1F3B5}");
        let k = if i < cur || was.is_none() { 1.0 } else { sm((x.p - at) / 260.0) };
        let rad = s * 0.235;
        for e in [Some(now), was].into_iter().flatten() {
            if !self.icons.contains_key(e) {
                let c = icon(cv.g, e);
                self.icons.insert(e, c);
            }
        }
        let ics = &self.icons;
        let tile = |cv: &mut Cv, e: &str, a: f64| {
            let c = &ics[e];
            cv.rrect_grad(ix, iy, s, s, rad, 0.0, &[(0.0, c.a.a(a)), (1.0, c.b.a(a))]);
        };
        let pic = |cv: &mut Cv, e: &str, f: f64, a: f64| {
            if let Some(g) = &ics[e].glyph {
                cv.image(g, ix + s * f, iy + s * f, s * (1.0 - 2.0 * f), s * (1.0 - 2.0 * f), a);
            }
        };
        if k < 1.0 {
            tile(cv, was.unwrap(), 1.0);
        }
        tile(cv, now, k);
        cv.rrect_grad(ix, iy, s, s, rad, 0.0, &[(0.0, argb(0x2EFFFFFF)), (0.55, argb(0x00FFFFFF))]);
        if k < 1.0 {
            pic(cv, was.unwrap(), 0.2 + 0.06 * k, 1.0 - k);
        }
        pic(cv, now, if k < 1.0 { 0.2 + 0.08 * (1.0 - eob(k)) } else { 0.2 }, k);
    }

    // ---------------- the chat

    fn map_h(&self) -> f64 {
        self.cw / 2.6
    }
    fn text_w(&self) -> f64 {
        self.cw - 34.0 * self.u
    }
    fn msg_wrap(&mut self, g: &Gfx, i: usize) -> std::rc::Rc<Wrap> {
        let (m, s, l) = (self.text_w(), self.size, self.line);
        let b = self.msgs[i].fx == Do::Map;
        self.wrapped(g, None, i, m, s, l, b)
    }
    fn item_h(&mut self, g: &Gfx, i: usize) -> f64 {
        let t = self.msg_wrap(g, i).rows * self.line;
        if self.msgs[i].fx == Do::Map {
            self.map_h() + t + 44.0 * self.u
        } else {
            t + 18.0 * self.u
        }
    }
    fn map_of(&mut self, i: usize) -> Option<Arc<Map>> {
        let m = maps::get(&self.msgs[i].place, &self.artist, &self.title);
        if m.is_some() {
            self.ready.entry(i).or_insert(self.p);
        }
        m
    }
    /// When this map's drive begins: once its message is there and it has been fetched.
    fn map_from(&self, i: usize) -> Option<f64> {
        self.ready.get(&i).map(|r| (self.msgs[i].start() - 120.0).max(r.min(self.p)))
    }
    fn map_left(&mut self, i: usize) -> f64 {
        self.map_of(i);
        match self.map_from(i) {
            None => (self.p - self.msgs[i].start() + 120.0 < 45000.0) as u8 as f64,
            Some(t) => 1.0 - sm(((self.p - t) / 1000.0 - 8.7) / 0.4),
        }
    }

    fn chat(&mut self, cv: &mut Cv, x: &Cx) {
        let (w, h, p) = (x.w, x.h, x.p);
        let u = self.u;
        let Some(cur) = self.msgs.partition_point(|m| m.start() - 120.0 <= p).checked_sub(1) else { return };
        self.cur = cur;
        if p - self.msgs[cur].end() > 7000.0 {
            return;
        }
        let since = (p - self.msgs[cur].start() + 120.0) / 1000.0;
        let k = (since / 0.24).clamp(0.0, 1.0);
        let a = eoc(k);
        let gap = 6.0 * u;
        let is_map = |me: &Self, i: usize| me.msgs[i].fx == Do::Map;
        let map_now = is_map(self, cur);
        let h0 = self.item_h(cv.g, cur);
        let h1 = if cur > 0 && !map_now { self.item_h(cv.g, cur - 1) + gap } else { 0.0 };
        // a map stays above the messages after it until its drive is over
        self.keep = None;
        if !map_now && cur > 0 && !is_map(self, cur - 1) {
            if let Some(k) = (cur.saturating_sub(14)..cur - 1).rev().find(|k| is_map(self, *k)) {
                if self.map_left(k) > 0.01 {
                    self.keep = Some(k);
                }
            }
        }
        let hk = match self.keep {
            Some(k) => (self.item_h(cv.g, k) + gap) * self.map_left(k),
            None => 0.0,
        };
        let anchor = h * 0.5 + (h0 + h1 + hk) / 2.0;
        let push = (1.0 - a) * (h0 + gap);
        let ghost = (14.0 * u).min(3.0 * (1.0 - k) * (1.0 - k) / 0.24 * (h0 + gap) * 0.018);
        let mut shake = 0.0;
        for i in cur.saturating_sub(1)..=cur {
            if self.msgs[i].fx == Do::Slam {
                let t = (p - self.msgs[i].at) / 1000.0;
                if t > 0.18 && t < 0.5 {
                    shake = (t * 80.0).sin() * 7.0 * u * (1.0 - (t - 0.18) / 0.32);
                }
            }
        }
        self.rects.clear();
        cv.push(Mat::mv(shake, 0.0));
        if map_now && cur > 0 && since < 0.6 {
            // the messages before it fly off as the map comes in from the right
            let f = (since / 0.4).clamp(0.0, 1.0).powi(2);
            let fa = 1.0 - sm(since / 0.35);
            if fa > 0.01 {
                cv.push(Mat::mv(-f * w * 0.25, -f * h * 0.6));
                cv.fade(fa);
                let pa = h * 0.5 + self.item_h(cv.g, cur - 1) / 2.0;
                self.pair(cv, cur - 1, pa, 1.0, false, 1.0);
                cv.fade(0.3);
                self.pair(cv, cur - 1, pa + 30.0 * u * (1.0 - f), 1.0, true, 1.0);
                cv.unfade();
                cv.unfade();
                cv.pop();
            }
            let e = 1.0 - eoc(since / 0.35);
            let mx = e * w * 0.18;
            cv.push(Mat::mv(mx, 0.0));
            let b = (self.x0, anchor - h0, self.cw, h0);
            if mx > 2.0 {
                cv.fade(0.25);
                self.map_card(cv, cur, (b.0 - mx * 0.15, b.1, b.2, b.3), 1.0, 1.0, false, true);
                cv.unfade();
            }
            self.map_card(cv, cur, (b.0, b.1 + e * 40.0 * u, b.2, b.3), sm(since / 0.15), 1.0, true, false);
            cv.pop();
        } else {
            if ghost > 1.0 {
                cv.fade(0.15);
                self.pair(cv, cur, anchor + push - ghost, a, true, 1.0);
                self.pair(cv, cur, anchor + push + ghost, a, true, 1.0);
                cv.unfade();
            }
            self.pair(cv, cur, anchor + push, a, false, since);
        }
        cv.pop();
        for i in cur.saturating_sub(3)..=cur {
            let f = self.msgs[i].fx;
            let t = (p - self.msgs[i].at) / 1000.0;
            if f.screen() && (0.0..4.6).contains(&t) {
                self.screen(cv, f, t, i, w, h);
            }
        }
    }
    fn pair(&mut self, cv: &mut Cv, cur: usize, bottom: f64, arrive: f64, ghost: bool, since: f64) {
        let mut y = bottom;
        let keep = self.keep.filter(|_| !ghost);
        let stop = cur.saturating_sub(if keep.is_some() { 1 } else { 2 });
        for i in (stop..=cur).rev() {
            let h = self.item_h(cv.g, i);
            let map = self.msgs[i].fx == Do::Map;
            let mut al = if i + 2 == cur { 1.0 - sm(arrive / 0.6) } else { 1.0 };
            if i == cur && !ghost {
                al *= sm(since / 0.1);
            }
            if al > 0.01 {
                let live = i == cur && !ghost;
                if map {
                    let b = (self.x0, y - h, self.cw, h);
                    self.map_card(cv, i, b, al, 1.0, live, ghost);
                } else {
                    self.bubble(cv, i, y - h, h, al, live, ghost);
                }
            }
            if map {
                break;
            }
            y -= h + 6.0 * self.u;
        }
        if let Some(k) = keep {
            if self.msgs[cur].fx != Do::Map && (cur < 1 || self.msgs[cur - 1].fx != Do::Map) {
                let h = self.item_h(cv.g, k);
                let left = self.map_left(k);
                let b = (self.x0, y - h, self.cw, h);
                self.map_card(cv, k, b, left, 0.96 + 0.04 * left, false, false);
            }
        }
    }
    /// How strongly the word being sung lights the ring, and how far it swells the bubble.
    fn beat(&self, i: usize) -> (f64, f64) {
        let w = &self.msgs[i].words;
        let Some(k) = w.iter().rposition(|w| w.a - 50.0 <= self.p) else { return (0.0, 0.0) };
        let t = (self.p - w[k].a + 50.0) / 1000.0;
        let last = k == w.len() - 1 && k > 0;
        let (len, amp, d, f) = if last { (0.7, 0.08, 5.0, 2.6) } else { (0.42, 0.012, 9.0, 4.0) };
        (1.0 - sm(t / len), if t > 1.0 { 0.0 } else { amp * (-d * t).exp() * (TAU * f * t).sin() })
    }
    fn ring(&self, cv: &Cv, b: R4, rad: f64, k: f64) {
        if k <= 0.02 {
            return;
        }
        let u = self.u;
        let o = (3.0 + 3.0 * (1.0 - k)) * u;
        for (t, c) in [(4.5, Col::WHITE.a(0.172 * k)), (1.5, Col::hex(0xEEEEF2).a(0.784 * k))] {
            cv.rring(b.0 - o, b.1 - o, b.2 + 2.0 * o, b.3 + 2.0 * o, rad + o, t * u, c);
        }
    }
    fn land(&self, cv: &mut Cv, s: &str, x: f64, y: f64, bold: bool, k: f64) {
        let k = k.clamp(0.0, 1.0);
        let size = self.size;
        if k <= 0.0 {
            return;
        }
        if k >= 1.0 {
            put(cv, s, x, y, size, bold, Col::WHITE);
            return;
        }
        let sc = 0.3 + 0.7 * back_out(k, 2.0);
        let mv = 1.0 - eoc(k);
        let d = mv * 5.0 * self.u;
        let base = y + cv.g.shape(face(bold), s).base * size / 100.0;
        cv.push(Mat::mv(0.0, d).then(about(x, base, sc, sc)));
        let c = Col::WHITE.a(0.28 * mv * (k * 5.0).min(1.0));
        for (a, b) in [(-d, 0.0), (d, 0.0), (0.0, d)] {
            put(cv, s, x + a, y + b, size, bold, c);
        }
        put(cv, s, x, y, size, bold, Col::WHITE.a(sm(k / 0.3)));
        cv.pop();
    }
    fn body(g: &Gfx, w: f64, h: f64, rad: f64, tail: Option<bool>, u: f64) -> Option<Shape> {
        let mut b = vec![];
        for (cx, cy, a) in [(w - rad, h - rad, 0.0), (rad, h - rad, 90.0), (rad, rad, 180.0), (w - rad, rad, 270.0f64)] {
            for k in 0..=14 {
                let t = (a + k as f64 * 90.0 / 14.0).to_radians();
                b.push((cx + rad * t.cos(), cy + rad * t.sin()));
            }
        }
        let Some(right) = tail else { return g.outline_of(&[b], true) };
        let q = |a: (f64, f64), c: (f64, f64), e: (f64, f64)| {
            (0..=8).map(move |k| {
                let t = k as f64 / 8.0;
                let s = 1.0 - t;
                (s * s * a.0 + 2.0 * s * t * c.0 + t * t * e.0, s * s * a.1 + 2.0 * s * t * c.1 + t * t * e.1)
            })
        };
        let k = 0.75 * u;
        let mut t: Vec<(f64, f64)> = q((-26.0, -16.0), (-9.0, -2.0), (8.0, 1.5))
            .chain(q((8.0, 1.5), (-6.0, 3.0), (-22.0, -3.0)))
            .map(|p| if right { (w + p.0 * k, h + p.1 * k) } else { (-p.0 * k, h + p.1 * k) })
            .collect();
        if !right {
            t.reverse();
        }
        g.outline_of(&[b, t], true).map(|s| g.joined(s))
    }
    fn bubble(&mut self, cv: &mut Cv, i: usize, top: f64, h: f64, alpha: f64, live: bool, ghost: bool) {
        let (u, p) = (self.u, self.p);
        let wr = self.msg_wrap(cv.g, i);
        let m = &self.msgs[i];
        let bw = (wr.w + 30.0 * u).max(56.0 * u);
        let bx = if m.blue { self.x0 + self.cw - bw } else { self.x0 };
        let rad = (h / 2.0).min(18.0 * u);
        let (ox, oy) = (if m.blue { bx + bw } else { bx }, top + h);
        let (mut sc, mut rot) = (1.0, 0.0);
        let ft = (p - m.at) / 1000.0;
        let beat = if live { self.beat(i) } else { (0.0, 0.0) };
        match m.fx {
            Do::Slam if ft > -0.05 && ft < 0.9 => {
                if ft < 0.2 {
                    let e = 1.0 - eoc(ft / 0.2);
                    sc = 1.0 + 1.6 * e;
                    rot = -10.0 * e;
                } else {
                    sc = 1.0 + 0.06 * (-8.0 * (ft - 0.2)).exp() * (30.0 * (ft - 0.2)).sin();
                }
            }
            Do::Loud if ft > 0.0 && ft < 1.1 => {
                let k = sm(ft / 0.12) * (1.0 - sm((ft - 0.6) / 0.3));
                sc = 1.0 + 0.32 * k;
                rot = (ft * 45.0).sin() * 3.0 * k;
            }
            Do::Gentle if ft > 0.0 && ft < 1.5 => sc = 0.55 + 0.45 * eoc(ft / 1.5),
            Do::Slam | Do::Loud | Do::Gentle => {}
            _ => sc = 1.0 + beat.1,
        }
        if live {
            sc *= 0.7 + 0.3 * back_out((p - m.start() + 120.0) / 350.0, 1.6);
        }
        cv.fade(alpha.min(1.0));
        cv.push(Mat::mv(-ox, -oy).then(Mat::sc(sc, sc)).then(Mat::rot(rot)).then(Mat::mv(ox, oy)));
        let tail = i >= self.cur || self.msgs.get(i + 1).is_none_or(|n| n.blue != m.blue || n.fx == Do::Map);
        let b = (bx, top, bw, h);
        if let Some(s) = Self::body(cv.g, bw, h, rad, tail.then_some(m.blue), u) {
            cv.push(Mat::mv(bx, top));
            if m.blue {
                cv.shape_grad(&s, 0.0, h, 0.0, &BLUE);
            } else {
                cv.shape_grad(&s, 0.0, h, 0.0, &GLASS);
                cv.shape_grad(&s, 0.0, h, 1.1 * u, &RIM);
                cv.rrect_grad(0.0, 0.0, bw, h, rad, 0.0, &[(0.0, argb(0x1EFFFFFF)), ((26.0 * u / h).min(1.0), argb(0x00FFFFFF))]);
            }
            cv.pop();
        }
        if !ghost {
            self.rects.insert(i, b);
        }
        if live {
            self.ring(cv, b, rad, beat.0);
        }
        let old = i < self.cur;
        cv.fade(if old && !m.blue { 0.8 } else { 1.0 });
        let (size, ty) = (self.size, top + 8.0 * u);
        for (k, (q, at)) in m.words.iter().zip(&wr.at).enumerate() {
            let (px, py) = (bx + 15.0 * u + at.0, ty + at.1);
            if m.fx == Do::Ink && !ghost {
                let ink = 1.0 - sm((p - q.a - 250.0) / 900.0);
                if ink > 0.02 {
                    // invisible ink: drifting specks until the word shows
                    let ww = wide(cv.g, &q.t, size, false);
                    let n = ((ww / (3.0 * u)) as usize).clamp(6, 40);
                    let t = p / 1000.0;
                    for d in 0..n {
                        let f = |a, b| (r(i, k * 97 + d, a) + t * (r(i, d, b) - 0.5) * 0.6).rem_euclid(1.0);
                        cv.dot(px + ww * f(1, 2), py + 5.0 * u + size * 0.9 * f(3, 4), 1.3 * u, 1.3 * u, Col::hex(0xF4F4F8).a(0.85 * ink));
                    }
                    put(cv, &q.t, px, py, size, false, Col::WHITE.a(1.0 - ink));
                    continue;
                }
            }
            if old || ghost {
                put(cv, &q.t, px, py, size, false, Col::WHITE);
            } else {
                self.land(cv, &q.t, px, py, false, (p - q.a + 60.0) / 260.0);
            }
        }
        cv.unfade();
        if !ghost && !m.deco.is_empty() {
            let per = 2.0 * (bw + h);
            let n = ((per / (95.0 * u)) as usize).clamp(4, 9);
            for k in 0..n {
                let since = (p - m.start() + 60.0 - k as f64 * 70.0) / 1000.0;
                if since <= 0.0 {
                    continue;
                }
                let mut d = (k as f64 + 0.25 + r(i, k, 11) * 0.5) / n as f64 * per;
                let (x, y) = if d < bw {
                    (bx + d, top)
                } else if {
                    d -= bw;
                    d < h
                } {
                    (bx + bw, top + d)
                } else if {
                    d -= h;
                    d < bw
                } {
                    (bx + bw - d, top + h)
                } else {
                    (bx, top + h - (d - bw))
                };
                let kf = k as f64;
                let sz = (15.0 + 7.0 * r(i, k, 12)) * u * (0.3 + 0.7 * eob(since / 0.3));
                cv.emoji(
                    m.deco[k % m.deco.len()],
                    x.clamp(bx + 6.0 * u, bx + bw - 6.0 * u),
                    y + (p / 650.0 + kf * 1.7).sin() * 2.2 * u,
                    sz / 100.0,
                    sm(since / 0.15),
                    (r(i, k, 13) - 0.5) * 50.0 + (p / 900.0 + kf).sin() * 6.0,
                );
            }
        }
        cv.pop();
        cv.unfade();
    }

    // ---------------- the map

    fn map_card(&mut self, cv: &mut Cv, i: usize, b: R4, alpha: f64, sc: f64, live: bool, ghost: bool) {
        if alpha <= 0.01 {
            return;
        }
        let (u, p) = (self.u, self.p);
        let (x, y, w, h) = b;
        let rad = 18.0 * u;
        let ts = (p - self.msgs[i].start() + 120.0) / 1000.0;
        let mh = self.map_h();
        let map = self.map_of(i);
        let mts = self.map_from(i).map_or(0.0, |t| (p - t) / 1000.0);
        let wr = self.msg_wrap(cv.g, i);
        cv.fade(alpha.min(1.0));
        cv.push(about(x + w / 2.0, y + h, sc, sc));
        cv.layer_round(x, y, w, h, rad);
        cv.rrect_grad(x, y, w, h, 0.0, 0.0, &GLASS);
        let mr = (x, y, w, mh);
        match &map {
            Some(m) => {
                let k = ((mts - 1.3) / 6.0).clamp(0.0, 1.0);
                self.map(cv, m, mr, if ghost { 99.0 } else { mts }, if ghost { 1.0 } else { k - (TAU * k).sin() / TAU }, i);
            }
            None => {
                cv.rect(x, y, w, mh, LAND);
                let sx = x - w * 0.5 + (p / 1400.0).rem_euclid(1.0) * w * 2.0;
                let o = argb(0x00FFFFFF);
                cv.sweep(sx - w * 0.3, y, w * 0.6, mh, &[(0.0, o), (0.5, argb(0x14FFFFFF)), (1.0, o)]);
                let t = "Finding the way\u{2026}";
                let hh = high(cv.g, t, 13.0 * u, true);
                mid(cv, t, x + w / 2.0, y + (mh - hh) / 2.0, 13.0 * u, true, GREY);
            }
        }
        cv.layer_end();
        cv.rrect_grad(x, y, w, h, rad, 1.1 * u, &RIM);
        if !ghost {
            self.rects.insert(i, b);
        }
        if live {
            self.ring(cv, b, rad, self.beat(i).0);
        }
        let ty = y + mh + 8.0 * u;
        for (q, at) in self.msgs[i].words.iter().zip(&wr.at) {
            let (px, py) = (x + 15.0 * u + at.0, ty + at.1);
            if i < self.cur || ghost {
                put(cv, &q.t, px, py, self.size, true, Col::WHITE);
            } else {
                self.land(cv, &q.t, px, py, true, (p - q.a + 60.0) / 260.0);
            }
        }
        let pa = if ghost { 1.0 } else { sm((ts - 0.7) / 0.3) };
        if pa > 0.01 {
            let place = &self.msgs[i].place;
            let t = match &map {
                Some(m) => m.label.as_str(),
                None if !place.starts_with('#') => place,
                None => "Finding the way\u{2026}",
            };
            let py = ty + wr.rows * self.line + 4.0 * u;
            let s = 7.0 * u;
            let (cx, cy) = (x + 15.0 * u + s, py + high(cv.g, t, 19.0 * u, false) / 2.0);
            cv.fade(pa);
            cv.push(turned(cx, cy, 45.0));
            cv.rrect(cx - s, cy - s, 2.0 * s, 2.0 * s, 2.0 * u, DIM);
            cv.pop();
            put(cv, t, cx + s + 8.0 * u, py, 19.0 * u, false, GREY);
            cv.unfade();
        }
        cv.pop();
        cv.unfade();
    }
    fn map(&self, cv: &mut Cv, m: &Map, b: R4, ts: f64, nav: f64, seed: usize) {
        let u = self.u;
        let (bx, by, bw, bh) = b;
        cv.clip(bx, by, bw, bh);
        cv.rect(bx, by, bw, bh, LAND);
        let pts = &m.route;
        let al = maps::along(pts);
        let total = al.last().copied().unwrap_or(0.0);
        let has = pts.len() > 1;
        let can = !m.made_up && !m.guess && has && total > 1.0;
        let full = can && m.drawn;
        let end = 7.3;
        let on = |at: f64| -> (f64, f64) {
            match al.iter().position(|a| *a >= at) {
                Some(0) => pts[0],
                Some(i) => {
                    let f = (at - al[i - 1]) / (al[i] - al[i - 1]).max(1e-6);
                    (pts[i - 1].0 + (pts[i].0 - pts[i - 1].0) * f, pts[i - 1].1 + (pts[i].1 - pts[i - 1].1) * f)
                }
                None => pts[pts.len() - 1],
            }
        };
        let follow = if can { smoother((ts - 0.9) / 0.5) * (1.0 - smoother((ts - end - 0.25) / 0.6)) } else { 0.0 };
        let at = total * nav.clamp(0.0, 1.0);
        let c = (m.from.0 + m.w / 2.0, m.from.1 + m.h / 2.0);
        let me = if has { on(at) } else { c };
        let head = if has {
            let (q, a) = (on((at - 14.0).max(0.0)), on((at + 40.0).min(total)));
            let d = (a.0 - q.0, a.1 - q.1);
            if d.0.hypot(d.1) > 0.5 {
                d.1.atan2(d.0).to_degrees()
            } else {
                0.0
            }
        } else {
            0.0
        };
        let rot = (-90.0 - head + 180.0).rem_euclid(360.0) - 180.0;
        // the camera: the whole way first, then close behind, the way ahead pointing up
        let base = bw / m.w;
        let zoom = 1.0 + if full { 1.6 } else { 0.3 } * follow;
        let s = base * zoom;
        let cam = (lerp(c.0, me.0, follow), lerp(c.1, me.1, follow));
        let turn = if full { rot * follow } else { 0.0 };
        let v = Mat::mv(-cam.0, -cam.1)
            .then(Mat::rot(turn))
            .then(Mat::sc(s, s))
            .then(Mat::mv(bx + bw / 2.0, by + bh / 2.0 + if full { bh * 0.2 * follow } else { 0.0 }));
        let to = |p: (f64, f64)| (p.0 * v.a + p.1 * v.c + v.e, p.0 * v.b + p.1 * v.d + v.f);
        if m.made_up {
            self.fake(cv, b, seed);
        } else {
            let d = maps::drawn(cv.g, m);
            cv.push(v);
            if m.drawn {
                for (g, c) in [(&d.sea, 0x10243D), (&d.parks, 0x1D3327), (&d.water, 0x10243D)] {
                    if let Some(g) = g {
                        cv.shape(g, Col::hex(c));
                    }
                }
                if let Some(g) = d.houses.as_ref().filter(|_| s > 0.6) {
                    cv.shape(g, Col::hex(0x252831));
                }
                for k in 0..6 {
                    if let Some(g) = &d.roads[k] {
                        let t = ROADS[k].1 * (0.8 + 0.25 * zoom) * u / s;
                        cv.halo(g, 1.12f64.powf((t.ln() / 1.12f64.ln()).round()), Col::hex(ROADS[k].0));
                    }
                }
            } else {
                for (t, x, y) in &d.tiles {
                    cv.image(t, *x, *y, 256.6, 256.6, 1.0);
                }
            }
            cv.pop();
            if m.drawn {
                self.streets(cv, m, &to, b);
            }
        }
        if has {
            let line = |e: f64| -> Vec<(f64, f64)> {
                let mut o: Vec<_> = pts.iter().zip(&al).take_while(|p| *p.1 < e).map(|p| to(*p.0)).collect();
                o.push(to(on(e)));
                o
            };
            let shown = total * smoother(ts / 0.9);
            if shown > 0.1 {
                let l = line(shown);
                cv.trail(&l, 8.5 * u, Col::hex(0x0B4FC0));
                cv.trail(&l, 5.5 * u, Col::hex(0x1E8BFF));
            }
            if at > 0.5 && can {
                cv.trail(&line(at.min(shown)), 5.5 * u, Col::hex(0x3A5580));
            }
            if ts > 0.5 {
                let d = to(pts[pts.len() - 1]);
                let up = (1.0 - eob((ts - 0.5) / 0.35)) * 30.0 * u;
                cv.fade(sm((ts - 0.5) / 0.1));
                cv.dot(d.0, d.1, 5.0 * u, 2.2 * u, argb(0x60000000));
                let hy = d.1 - 17.0 * u - up;
                cv.line((d.0, hy), (d.0, d.1 - up), 2.4 * u, RED);
                cv.dot(d.0, hy, 10.0 * u, 10.0 * u, RED);
                cv.ring(d.0, hy, 10.0 * u, 10.0 * u, 1.8 * u, Col::WHITE);
                cv.dot(d.0, hy, 3.0 * u, 3.0 * u, Col::WHITE);
                if !m.dest.is_empty() {
                    let z = 12.5 * u;
                    let (tw, th) = (wide(cv.g, &m.dest, z, true), high(cv.g, &m.dest, z, true));
                    let (tx, ty) = (d.0 - tw / 2.0, d.1 + 4.0 * u);
                    cv.rrect(tx - 5.0 * u, ty - u, tw + 10.0 * u, th + 2.0 * u, 6.0 * u, argb(0xB014161B));
                    put(cv, &m.dest, tx, ty, z, true, Col::WHITE);
                }
                cv.unfade();
            }
            let q = to(me);
            let halo = 14.0 * u * (1.0 + 0.35 * (0.5 + 0.5 * (self.p / 260.0).sin()));
            let blue = Col::hex(0x0A84FF);
            cv.fade(sm(ts / 0.3));
            cv.dot(q.0, q.1, halo, halo, blue.a(0.314));
            cv.dot(q.0, q.1, 9.0 * u, 9.0 * u, Col::WHITE);
            cv.dot(q.0, q.1, 7.0 * u, 7.0 * u, blue);
            if follow > 0.05 {
                cv.push(Mat::rot(head + turn + 90.0).then(Mat::mv(q.0, q.1)));
                if let Some(a) = cv.g.outline_of(&[vec![(0.0, -5.0 * u), (4.0 * u, 4.0 * u), (0.0, 2.0 * u), (-4.0 * u, 4.0 * u)]], true) {
                    cv.shape(&a, Col::WHITE.a(follow));
                }
                cv.pop();
            }
            cv.unfade();
            if can {
                self.directions(cv, m, b, at, total, ts, follow, end);
            }
        }
        let z = 14.0 * u;
        let (ix, iy) = (bx + 9.0 * u, by + bh - z - 7.0 * u);
        cv.rrect_grad(ix, iy, z, z, 3.5 * u, 0.0, &[(0.0, Col::hex(0x8ED87A)), (0.5, Col::hex(0xF2D46A)), (1.0, Col::hex(0x5BA8F5))]);
        cv.line((ix + z * 0.15, iy + z * 0.85), (ix + z * 0.85, iy + z * 0.2), 1.5 * u, Col::WHITE);
        cv.dot(ix + z * 0.62, iy + z * 0.42, 2.2 * u, 2.2 * u, RED);
        let mh = high(cv.g, "Maps", 13.0 * u, true);
        put(cv, "Maps", ix + z + 5.0 * u, iy + (z - mh) / 2.0, 13.0 * u, true, Col::WHITE.a(0.92));
        cv.unclip();
    }
    fn streets(&self, cv: &mut Cv, m: &Map, to: &dyn Fn((f64, f64)) -> (f64, f64), b: R4) {
        let u = self.u;
        let inside = |p: (f64, f64)| p.0 > b.0 + 6.0 * u && p.1 > b.1 + 6.0 * u && p.0 < b.0 + b.2 - 6.0 * u && p.1 < b.1 + b.3 - 6.0 * u;
        let mut seen: Vec<&str> = vec![];
        let mut boxes: Vec<R4> = vec![];
        for class in (1..6).rev() {
            for w in m.roads.iter().filter(|w| w.class == class) {
                if boxes.len() > 6 {
                    return;
                }
                let Some(name) = w.name.as_deref().filter(|n| !seen.contains(n)) else { continue };
                let mut best = (0.0, (0.0, 0.0), (0.0, 0.0));
                for q in w.pts.windows(2) {
                    let (a, c) = (to(q[0]), to(q[1]));
                    let l = (a.0 - c.0).hypot(a.1 - c.1);
                    if l > best.0 && l > 12.0 * u && inside(a) && inside(c) {
                        best = (l, a, c);
                    }
                }
                if best.0 == 0.0 {
                    continue;
                }
                let z = 10.5 * u;
                let tw = wide(cv.g, name, z, false);
                if best.0 < tw * 1.15 {
                    continue;
                }
                let (_, mut a, mut c) = best;
                if c.0 < a.0 {
                    std::mem::swap(&mut a, &mut c);
                }
                let th = high(cv.g, name, z, false);
                let (mx, my) = ((a.0 + c.0) / 2.0, (a.1 + c.1) / 2.0);
                let bb = (mx - tw / 2.0 - 4.0 * u, my - th / 2.0 - 4.0 * u, tw + 8.0 * u, th + 8.0 * u);
                if boxes.iter().any(|o| o.0 < bb.0 + bb.2 && bb.0 < o.0 + o.2 && o.1 < bb.1 + bb.3 && bb.1 < o.1 + o.3) {
                    continue;
                }
                boxes.push(bb);
                seen.push(name);
                cv.push(turned(mx, my, (c.1 - a.1).atan2(c.0 - a.0).to_degrees()));
                put(cv, name, mx - tw / 2.0, my - th / 2.0, z, false, GREY);
                cv.pop();
            }
        }
    }
    fn directions(&self, cv: &mut Cv, m: &Map, b: R4, at: f64, total: f64, ts: f64, follow: f64, end: f64) {
        let u = self.u;
        let far = |m: f64| if m >= 1000.0 { format!("{:.1} km", m / 1000.0) } else { format!("{:.0} m", ((m / 10.0).round() * 10.0).max(10.0)) };
        let cut = |s: &str, n: usize| if s.chars().count() <= n { s.to_string() } else { s.chars().take(n - 1).collect::<String>() + "\u{2026}" };
        if ts > 0.9 && m.secs > 0.0 {
            let left = (1.0 - at / total.max(1.0)).max(0.0);
            let t = format!("{:.0} min \u{B7} {}", (m.secs * left / 60.0).round().max(1.0), far(m.metres * left));
            let z = 11.5 * u;
            let (tw, th) = (wide(cv.g, &t, z, true), high(cv.g, &t, z, true));
            let (x, y) = (b.0 + b.2 - tw - 22.0 * u, b.1 + b.3 - th - 14.0 * u);
            cv.fade(sm((ts - 0.9) / 0.3));
            cv.rrect(x, y, tw + 14.0 * u, th + 6.0 * u, th / 2.0 + 3.0 * u, argb(0xDD1A1B1F));
            put(cv, &t, x + 7.0 * u, y + 3.0 * u, z, true, Col::WHITE);
            cv.unfade();
        }
        if follow < 0.03 && at < total - 1.0 {
            return;
        }
        let next = m.steps.iter().find(|s| s.along > at + 2.0 && s.kind != "depart");
        let there = at >= total - 1.0;
        let a = if there { 1.0 - smoother((ts - end - 1.1) / 0.4) } else { follow };
        if a <= 0.02 {
            return;
        }
        let text = if there { format!("Arrived at {}", m.dest) } else { next.map_or("Continue".into(), |n| n.text.clone()) };
        let (x, y, bh) = (b.0 + 8.0 * u, b.1 + 8.0 * u, 42.0 * u);
        cv.fade(a);
        cv.rrect(x, y, b.2 - 16.0 * u, bh, 12.0 * u, argb(0xEE1A1B1F));
        self.arrow(cv, x + 22.0 * u, y + bh / 2.0, if there { "arrive" } else { next.map_or("straight", |n| &n.turn) });
        let tx = x + 42.0 * u;
        if there {
            put(cv, &cut(&text, 30), tx, y + (bh - 18.6 * u) / 2.0, 14.0 * u, true, Col::WHITE);
        } else {
            let d = far((next.map_or(total, |n| n.along) - at) * m.metres_per());
            put(cv, &d, tx, y + 4.0 * u, 15.0 * u, true, Col::WHITE);
            let hh = high(cv.g, &d, 15.0 * u, true);
            put(cv, &cut(&text, 34), tx, y + 2.0 * u + hh, 11.5 * u, false, Col::WHITE.a(0.85));
        }
        cv.unfade();
    }
    fn arrow(&self, cv: &mut Cv, x: f64, y: f64, turn: &str) {
        let u = self.u;
        if turn == "arrive" {
            cv.dot(x, y - 3.0 * u, 7.0 * u, 7.0 * u, RED);
            cv.ring(x, y - 3.0 * u, 7.0 * u, 7.0 * u, 1.6 * u, Col::WHITE);
            cv.dot(x, y - 3.0 * u, 2.2 * u, 2.2 * u, Col::WHITE);
            return;
        }
        let g: f64 = match turn {
            "right" => 90.0,
            "left" => -90.0,
            "slight right" => 40.0,
            "slight left" => -40.0,
            "sharp right" => 135.0,
            "sharp left" => -135.0,
            "uturn" => 180.0,
            _ => 0.0,
        };
        let (s, c) = (g - 90.0).to_radians().sin_cos();
        let k = if g == 0.0 { (x, y) } else { (x, y) };
        let e = (k.0 + c * 10.0 * u, k.1 + s * 10.0 * u);
        cv.trail(&[(x, y + 10.0 * u), k, e], 2.6 * u, Col::WHITE);
        let at = |f: f64, d: f64| (e.0 + (c * f - s * d) * u, e.1 + (s * f + c * d) * u);
        if let Some(h) = cv.g.outline_of(&[vec![at(3.0, 0.0), at(-4.0, 5.0), at(-4.0, -5.0)]], true) {
            cv.shape(&h, Col::WHITE);
        }
    }
    fn fake(&self, cv: &mut Cv, b: R4, seed: usize) {
        let u = self.u;
        let (x, y, w, h) = b;
        cv.rect(x, y + h * 0.78, w * 0.35, h * 0.22, Col::hex(0x1C2B40));
        cv.rrect(x + w * (0.55 + 0.2 * r(seed, 1, 1)), y + h * 0.12, w * 0.18, h * 0.3, 4.0 * u, Col::hex(0x273630));
        cv.push(turned(x + w / 2.0, y + h / 2.0, -8.0 + 16.0 * r(seed, 2, 2)));
        let road = |big: bool| if big { (3.2, Col::hex(0x4D5568)) } else { (1.6, Col::hex(0x3A4151)) };
        for i in 0..16 {
            let k = i as f64 - 2.0;
            let px = x + k * w / 11.0 + r(seed, i, 3) * 12.0 * u;
            let (t, c) = road(i % 4 == 2);
            cv.line((px, y - 40.0 * u), (px + 20.0 * u, y + h + 40.0 * u), t, c);
        }
        for j in 0..8 {
            let k = j as f64 - 1.0;
            let py = y + k * h / 5.0 + r(seed, j, 4) * 10.0 * u;
            let (t, c) = road(j % 3 == 1);
            cv.line((x - 40.0 * u, py), (x + w + 40.0 * u, py - 14.0 * u), t, c);
        }
        cv.pop();
    }

    // ---------------- what fills the screen

    fn screen(&self, cv: &mut Cv, f: Do, t: f64, m: usize, w: f64, h: f64) {
        let end = match f {
            Do::Balloons => 4.6,
            Do::Fireworks | Do::Confetti | Do::Love => 3.4,
            Do::Echo => 3.0,
            _ => 2.6,
        };
        if t > end {
            return;
        }
        let u = self.u;
        let b = self.rects.get(&m).copied().unwrap_or((w / 2.0 - 100.0 * u, h / 2.0 - 20.0 * u, 200.0 * u, 40.0 * u));
        let (ox, oy) = (b.0 + b.2 / 2.0, b.1 + b.3 / 2.0);
        let r = |i: usize, k: usize| r(m, i, k);
        cv.fade(1.0 - sm((t - end + 0.6) / 0.6));
        match f {
            Do::Confetti => {
                for i in 0..130 {
                    let n = i as f64;
                    let a = -PI / 2.0 + (r(i, 1) - 0.5) * 2.2;
                    let d = (520.0 + 620.0 * r(i, 2)) * u * (1.0 - (-2.2 * t).exp()) / 2.2;
                    let x = ox + (r(i, 6) - 0.5) * b.2 * 0.8 + a.cos() * d + (t * 5.0 + n).sin() * 10.0 * u * sm(t / 0.6);
                    let y = b.1 + a.sin() * d + 160.0 * u * t * t;
                    if y > h + 20.0 * u {
                        continue;
                    }
                    cv.push(Mat::rot(t * 800.0 * (r(i, 5) - 0.5) + n * 37.0).then(Mat::mv(x, y)));
                    cv.rect(-5.0 * u, -2.5 * u, 10.0 * u, 5.0 * u * (0.3 + 0.7 * (t * 7.0 + n).cos().abs()), PARTY[i % 8]);
                    cv.pop();
                }
            }
            Do::Balloons => {
                for i in 0..9 {
                    let n = i as f64;
                    let ti = t - n * 0.12;
                    if ti < 0.0 {
                        continue;
                    }
                    let bw = (44.0 + 14.0 * r(i, 7)) * u;
                    let bh = bw * 1.22;
                    let x = ox + (r(i, 1) - 0.5) * b.2 + (r(i, 3) - 0.5) * 260.0 * u * sm(ti / 1.5) + (ti * 1.6 + n).sin() * 14.0 * u;
                    let y = b.1 - bh * 0.3 - (90.0 + 70.0 * r(i, 2)) * u * ti - 40.0 * u * ti * ti;
                    if y < -bh * 2.0 {
                        continue;
                    }
                    let s = eoc(ti / 0.35);
                    cv.push(about(x, y + bh / 2.0, s, s));
                    let string: Vec<_> = (0..=12)
                        .map(|k| {
                            let t = k as f64 / 12.0;
                            let s = 1.0 - t;
                            (x + 30.0 * u * s * t * (t - s), y + bh * (0.5 * s * s * s + 3.0 * s * s * t + 4.2 * s * t * t + 1.9 * t * t * t))
                        })
                        .collect();
                    cv.trail(&string, 1.2 * u, DIM);
                    cv.dot(x, y, bw / 2.0, bh / 2.0, PARTY[(i + m) % 8]);
                    cv.dot(x - bw * 0.18, y - bh * 0.2, bw * 0.12, bh * 0.16, Col::WHITE.a(0.35));
                    cv.pop();
                }
            }
            Do::Fireworks => {
                cv.rect(0.0, 0.0, w, h, Col::BLACK.a(0.376 * sm(t / 0.3)));
                for k in 0..4 {
                    let tb = t - k as f64 * 0.45;
                    if tb < 0.0 {
                        continue;
                    }
                    let to = (ox + (r(k, 1) - 0.5) * w * 0.5, (h * 0.08).max(b.1 - (140.0 + 200.0 * r(k, 2)) * u));
                    let c = PARTY[(k * 3 + m) % 8];
                    if tb < 0.45 {
                        let f = eoc(tb / 0.45);
                        let q = (ox + (to.0 - ox) * f, b.1 + (to.1 - b.1) * f);
                        cv.line((q.0, q.1 + 16.0 * u), q, 2.2 * u, c);
                        cv.dot(q.0, q.1, 2.2 * u, 2.2 * u, Col::WHITE);
                        continue;
                    }
                    let tx = tb - 0.45;
                    if tx > 1.6 {
                        continue;
                    }
                    let a = 1.0 - sm((tx - 0.9) / 0.7);
                    for i in 0..44 {
                        let g = i as f64 / 44.0 * TAU + r(k * 50 + i, 3) * 0.12;
                        let d = (220.0 + 80.0 * r(k * 50 + i, 4)) * u * (1.0 - (-2.6 * tx).exp()) / 2.6 * 2.2;
                        let (s, co) = g.sin_cos();
                        let fall = 40.0 * u * tx * tx;
                        let e = (to.0 + co * d, to.1 + s * d + fall);
                        cv.line((to.0 + co * d * 0.86, to.1 + s * d * 0.86 + fall * 0.9), e, 2.2 * u, c.a(a));
                        cv.dot(e.0, e.1, 1.5 * u, 1.5 * u, Col::WHITE.a(a));
                    }
                }
            }
            Do::Lasers => {
                cv.rect(0.0, 0.0, w, h, Col::BLACK.a(0.533 * sm(t / 0.2)));
                for i in 0..8 {
                    let n = i as f64;
                    let a = n / 8.0 * TAU + (t * 2.2 + n).sin() * 0.6 + t * 0.8;
                    let l = w * 1.2 * eoc(t / 0.3);
                    let e = (ox + a.cos() * l, oy + a.sin() * l);
                    let c = PARTY[(i + (t * 6.0) as usize) % 8];
                    cv.line((ox, oy), e, 20.0 * u, c.a(0.25));
                    cv.line((ox, oy), e, 4.0 * u, c);
                }
            }
            Do::Love => {
                for i in 0..34 {
                    let n = i as f64;
                    let ti = t - r(i, 1) * 0.9;
                    if ti < 0.0 {
                        continue;
                    }
                    let a = r(i, 2) * TAU;
                    let d = (90.0 + 220.0 * r(i, 3)) * u * (1.0 - (-3.2 * ti).exp());
                    let x = ox + (r(i, 4) - 0.5) * b.2 * 0.8 + a.cos() * d + (ti * (2.0 + r(i, 6) * 2.0) + n).sin() * 22.0 * u;
                    let y = oy + a.sin() * d * 0.6 - ti * ti * (70.0 + 90.0 * r(i, 5)) * u - ti * 40.0 * u;
                    let s = (14.0 + 22.0 * r(i, 7)) * u * eob(ti / 0.3) * (1.0 + 0.12 * (ti * 10.0 + n).sin());
                    cv.emoji("\u{2764}\u{FE0F}", x, y, s / 100.0, 1.0 - sm((ti - 2.0) / 0.8), (r(i, 8) - 0.5) * 40.0 + (ti * 3.0 + n).sin() * 12.0);
                }
                let s = (24.0 + 180.0 * eob(t / 0.55)) * u * (1.0 + 0.09 * ((t - 0.55) * 11.0).sin().max(0.0) * sm((t - 0.55) / 0.1));
                cv.emoji("\u{2764}\u{FE0F}", ox, b.1 - s * 0.42 - 20.0 * u * t, s / 100.0, 1.0, 0.0);
            }
            Do::Spotlight => {
                let q = b.2.max(b.3) * 0.72 * (1.0 + 0.04 * (t * 3.0).sin());
                let hole: Vec<_> = (0..90)
                    .map(|i| {
                        let a = -(i as f64) / 90.0 * TAU;
                        (ox + a.cos() * q, oy + a.sin() * q * 0.75)
                    })
                    .collect();
                if let Some(s) = cv.g.outline_of(&[vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)], hole], true) {
                    cv.shape(&s, Col::BLACK.a(0.722 * sm(t / 0.35)));
                }
            }
            Do::Echo => {
                let q = &self.msgs[m];
                let mut s = q.words.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ");
                if s.chars().count() > 30 {
                    s = s.chars().take(28).collect::<String>() + "\u{2026}";
                }
                let z = 17.0 * u;
                let (tw, th) = (wide(cv.g, &s, z, false), high(cv.g, &s, z, false));
                for i in 0..24 {
                    let ti = t - i as f64 * 0.05;
                    if ti < 0.0 {
                        continue;
                    }
                    let f = eoc(ti / 0.7);
                    let (x, y) = (ox + (w * r(i, 1) - ox) * f - tw / 2.0, oy + (h * (0.06 + 0.88 * r(i, 2)) - oy) * f - 20.0 * u * ti);
                    let k = 0.4 + 0.6 * f;
                    cv.push(about(x + tw / 2.0, y, k, k));
                    cv.fade(0.85 * sm(ti / 0.12));
                    cv.rrect_grad(
                        x - 10.0 * u,
                        y - 6.0 * u,
                        tw + 20.0 * u,
                        th + 12.0 * u,
                        th / 2.0 + 6.0 * u,
                        0.0,
                        if q.blue { &BLUE } else { &GLASS },
                    );
                    put(cv, &s, x, y, z, false, Col::WHITE);
                    cv.unfade();
                    cv.pop();
                }
            }
            _ => {}
        }
        cv.unfade();
    }
}

impl Show for Messages {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        let who = format!("{}|{}", x.artist, x.title);
        if self.song != x.song.id || self.who != who {
            let icons = std::mem::take(&mut self.icons);
            *self = Messages {
                song: x.song.id,
                who,
                icons,
                artist: x.artist.into(),
                title: x.title.into(),
                msgs: plan(x.song, x.artist, x.title),
                ..Default::default()
            };
            let mut n = 0;
            for l in &x.song.lines {
                self.base.push(n);
                n += l.words.len();
            }
        }
        let (w, h) = (x.w, x.h);
        let u = (h / 1080.0).clamp(0.55, 1.7);
        self.u = u;
        self.p = x.p;
        self.size = 23.0 * u;
        self.line = 29.0 * u;
        self.cw = (w * 0.36).max(340.0 * u).min((640.0 * u).min(w - 40.0 * u));
        self.x0 = (w - self.cw) / 2.0;
        let chat = x.ex.set.int("MessagesStyle", 0) == 1;
        let clock = x.ex.set.on("MessagesShowClock", false);
        if chat {
            for i in 0..self.msgs.len() {
                if self.msgs[i].fx == Do::Map && !self.ready.contains_key(&i) {
                    maps::get(&self.msgs[i].place, &self.artist, &self.title);
                }
            }
        }
        if clock {
            let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
            let day = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][t.wDayOfWeek as usize % 7];
            let mon = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
                [(t.wMonth as usize + 11) % 12];
            let hr = (t.wHour + 11) % 12 + 1;
            if chat {
                mid(
                    cv,
                    &format!("{} {hr}:{:02} {}", &day[..3], t.wMinute, if t.wHour < 12 { "AM" } else { "PM" }),
                    w / 2.0,
                    h * 0.07,
                    22.0 * u,
                    false,
                    GREY.a(0.9),
                );
            } else {
                mid(cv, &format!("{day}, {mon} {}", t.wDay), w / 2.0, h * 0.07, 26.0 * u, true, Col::WHITE.a(0.75));
                mid(cv, &format!("{hr}:{:02}", t.wMinute), w / 2.0, h * 0.095, 128.0 * u, true, Col::WHITE.a(0.9));
            }
        }
        let Some(cur) = x.song.line_at(x.p) else { return };
        let l = &x.song.lines[cur];
        let left = 1.0 - sm((x.p - l.words[l.words.len() - 1].b - 7000.0) / 1600.0);
        if left <= 0.01 {
            return;
        }
        cv.fade(left);
        if chat {
            self.chat(cv, x);
        } else {
            self.lock(cv, x, cur, clock);
        }
        cv.unfade();
    }
}

/// A made-up song that sets off everything there is, for checking.
pub fn trial() -> Song {
    sung(&[
        "Happy birthday to you",
        "(ooh yeah) sing it with me",
        "I love you like fire",
        "Driving through New York tonight",
        "Nobody else on the road",
        "Tell me a secret my friend",
        "BOOM it hits the floor",
        "Fireworks in the sky",
        "Whisper it softly now",
        "All eyes on me tonight",
        "Over and over we go",
        "Lasers in the rave",
        "Let's party all night",
    ])
}
pub fn sung(l: &[&str]) -> Song {
    let mut t = 500.0;
    let lines = l
        .iter()
        .map(|s| {
            let w: Vec<&str> = s.split(' ').collect();
            let a = t;
            t += 6500.0;
            crate::song::Line {
                a,
                b: a + 2200.0,
                words: w
                    .iter()
                    .enumerate()
                    .map(|(i, x)| Word {
                        t: x.to_string(),
                        a: a + 2200.0 * i as f64 / w.len() as f64,
                        b: a + 2200.0 * (i as f64 + 0.9) / w.len() as f64,
                    })
                    .collect(),
            }
        })
        .collect();
    Song::new(lines, t)
}
pub fn test() -> Vec<(&'static str, bool)> {
    let s = trial();
    let m = plan(&s, "Someone", "Something");
    let has = |f: Do| m.iter().any(|m| m.fx == f);
    vec![
        ("messages: brackets apart", m.len() == 14 && !m[1].blue && m[1].words[0].t == "ooh"),
        (
            "messages: effects",
            has(Do::Balloons) && has(Do::Love) && has(Do::Map) && has(Do::Ink) && has(Do::Slam) && has(Do::Fireworks) && has(Do::Lasers),
        ),
        ("messages: both sides", m.iter().any(|m| m.blue) && m.iter().any(|m| !m.blue)),
    ]
}
