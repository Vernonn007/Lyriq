//! The lyrics as something else: liquid that oozes into letters, typed code, a spider's web, a growing branch, a magazine cover, ink, neon.

use crate::{gfx::*, scene::Shaders, song::*, styles::*, words};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

fn hh(a: usize, b: usize) -> f64 {
    let v = (a as f64 * 12.9898 + b as f64 * 78.233 + 0.7).sin() * 43758.5453;
    v - v.floor()
}
/// The cover's main colour, made light and warm; champagne gold for a grey cover.
pub fn gilded(c: Col) -> Col {
    let (r, g, b) = (c.r, c.g, c.b);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    if mx - mn < 0.1 {
        return Col::hex(0xE8C88A);
    }
    let k = 0.88 / mx;
    let f = |v: f32, a: f32| ((v * k).min(1.0) * 0.8 + a).min(1.0);
    Col { r: f(r, 0.2), g: f(g, 0.17), b: f(b, 0.12), a: 1.0 }
}
fn neon(c: Col) -> Col {
    let (mx, mn) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    if mx - mn < 0.08 {
        return Col::hex(0xF4F0FF);
    }
    let f = |v: f32| (40.0 + 215.0 * (v - mn) / (mx - mn)) / 255.0;
    Col { r: f(c.r), g: f(c.g), b: f(c.b), a: 1.0 }
}
fn bare(s: &str) -> &str {
    s.trim().trim_matches([',', '.', '!', '?', '"', '\'', '(', ')', '\u{2019}', '\u{2018}', ';', ':', '-'])
}

/// A word set in its place: its left end on its baseline at (x, y), and the box it stands in.
struct Put {
    s: Rc<Shape>,
    k: f64,
    x: f64,
    y: f64,
    top: f64,
    w: f64,
    h: f64,
    a: f64,
    b: f64,
    key: bool,
}
impl Put {
    fn m(&self) -> Mat {
        Mat::new(self.k, 0.0, 0.0, self.k, self.x, self.y)
    }
    fn mid(&self) -> f64 {
        self.x + self.w / 2.0
    }
}
/// Sets words in centred rows about (0, 0). Every item: the word, its font and size.
fn set(
    g: &Gfx,
    items: Vec<(&Word, String, Font, f64, bool)>,
    max: f64,
    gap: f64,
    line: f64,
    rows_max: usize,
    base: Option<f64>,
) -> (Vec<Put>, f64, f64) {
    let mut rows: Vec<Vec<Put>> = vec![vec![]];
    let mut rw = 0.0;
    for (w, t, f, size, key) in items {
        let s = g.shape(f, &t);
        let k = size / 100.0;
        let ww = s.w * k;
        if rw > 0.0 && rw + gap + ww > max && rows.len() < rows_max {
            rows.push(vec![]);
            rw = 0.0;
        }
        rw += if rw > 0.0 { gap } else { 0.0 } + ww;
        rows.last_mut().unwrap().push(Put { k, x: 0.0, y: 0.0, top: 0.0, w: ww, h: s.h * k, a: w.a, b: w.b, key, s });
    }
    let total = rows.len() as f64 * line;
    let mut y = -total / 2.0;
    let mut wide = 0.0f64;
    let mut out = vec![];
    for r in rows {
        let rw = r.iter().map(|p| p.w).sum::<f64>() + gap * (r.len() as f64 - 1.0).max(0.0);
        wide = wide.max(rw);
        let mut x = -rw / 2.0;
        for mut p in r {
            p.x = x;
            p.y = y + base.unwrap_or(p.s.base * p.k);
            p.top = p.y - p.s.base * p.k;
            x += p.w + gap;
            out.push(p);
        }
        y += line;
    }
    (out, wide, total)
}

// ---------------------------------------------------------------- liquid

#[derive(Default)]
pub struct Liquid {
    sh: Shaders,
    laid: HashMap<usize, Vec<Put>>,
    key: (u64, i64, i64),
    t: [Option<Tex>; 3],
    on: bool,
}
impl Liquid {
    fn size(h: f64) -> f64 {
        (h * 0.062).max(20.0)
    }
    fn lay(&mut self, g: &Gfx, x: &Cx, li: usize) {
        let key = (x.song.id, x.w as i64, x.h as i64);
        if key != self.key || self.laid.len() > 30 {
            self.key = key;
            self.laid.clear();
        }
        if self.laid.contains_key(&li) {
            return;
        }
        let z = Self::size(x.h);
        let l = &x.song.lines[li];
        let (mut v, ..) = set(
            g,
            l.words.iter().map(|w| (w, w.t.clone(), Font::Semi, z, false)).collect(),
            (x.w * 0.62).min(z * 16.0),
            z * 0.27,
            z * 1.22,
            99,
            None,
        );
        for p in &mut v {
            p.x += x.w / 2.0;
            p.y += x.h / 2.0;
            p.top += x.h / 2.0;
        }
        self.laid.insert(li, v);
    }
    /// When a line begins to melt away.
    fn melt(s: &Song, li: usize) -> f64 {
        let l = &s.lines[li];
        let next = s.lines.get(li + 1).map_or(f64::MAX, |n| n.a);
        (next - 350.0).min(l.b + 1200.0).max(l.words.last().unwrap().a + 450.0)
    }
    fn line(&self, cv: &mut Cv, x: &Cx, li: usize, goo: bool) {
        let Some(v) = self.laid.get(&li) else { return };
        let z = Self::size(x.h);
        let mt = (x.p - Self::melt(x.song, li)) / 900.0;
        if mt >= 1.0 {
            return;
        }
        let w = Col::WHITE;
        let all = |cv: &mut Cv| {
            for p in v {
                cv.push(p.m());
                cv.shape(&p.s, w);
                cv.pop();
            }
        };
        if mt > 0.0 {
            if !goo {
                let a = if self.on { 1.0 - mt / 0.15 } else { 1.0 - eoc(mt) };
                if a > 0.0 {
                    cv.fade(a);
                    all(cv);
                    cv.unfade();
                }
                return;
            }
            let sink = mt.powf(1.4);
            let pour = z * 2.6 * mt * mt;
            for (i, p) in v.iter().enumerate() {
                let by = p.top + p.h * 0.8 + pour * (0.8 + 0.4 * hh(i, li + 3));
                let sy = (1.0 - sink * 1.05).max(0.0);
                let sx = 1.0 + 0.08 * (mt * PI).sin();
                if sy > 0.01 {
                    cv.push(p.m().then(Mat::new(sx, 0.0, 0.0, sy, p.mid() * (1.0 - sx), by * (1.0 - sy))));
                    cv.shape(&p.s, w);
                    cv.pop();
                }
                for d in 0..2 + (p.w / (z * 1.4)) as usize {
                    let dl = 0.25 * hh(i, d + li * 7);
                    let u = ((mt - dl) / (1.0 - dl)).clamp(0.0, 1.0);
                    let dx = p.x + p.w * (0.1 + 0.8 * hh(i + 50, d + li));
                    let dy = by + z * 3.2 * u * u * (0.7 + 0.6 * hh(i, d + 30));
                    let r = z * (0.11 + 0.07 * hh(i, d + 20)) * ((u * 1.1).min(1.0) * PI).sin();
                    if r < 0.6 {
                        continue;
                    }
                    cv.dot(dx, dy, r, r * 1.25, w);
                    let n = r * 0.5 * (1.0 - u);
                    if n > 0.5 {
                        cv.rect(dx - n, by - z * 0.1, n * 2.0, (dy - by + z * 0.1).max(0.0), w);
                    }
                }
            }
            return;
        }
        for (i, p) in v.iter().enumerate() {
            let u = (x.p - p.a + 120.0) / 620.0;
            if u < 0.0 {
                break;
            }
            if !goo {
                let a = if self.on { sm((u - 0.55) / 0.3) } else { eoc(u * 1.6) };
                if a > 0.01 {
                    cv.fade(a);
                    cv.push(p.m());
                    cv.shape(&p.s, w);
                    cv.pop();
                    cv.unfade();
                }
                continue;
            }
            if u >= 0.9 {
                continue;
            }
            let e = eoc(u / 0.6);
            let prev = i.checked_sub(1).map(|i| &v[i]).filter(|q| p.top <= q.top + q.h - 2.0);
            let ay = p.top + p.h * 0.62;
            let from = prev.map_or((p.x + z * 0.1, ay), |q| (q.x + q.w - z * 0.25, q.top + q.h * 0.62));
            let to = (p.x + (p.w * 0.5).min(z * 0.9), ay);
            let c = (lerp(from.0, to.0, e), lerp(from.1, to.1, e) - (e * PI).sin() * z * 0.18);
            let r = z * 0.36 * ((u / 0.75).min(1.0) * PI).sin() + z * 0.05 * (1.0 - e);
            if r > 0.6 {
                cv.dot(c.0, c.1, r * 1.15, r, w);
            }
            if prev.is_some() && e < 0.9 {
                let t = z * 0.11 * (1.0 - e);
                if t > 0.5 {
                    cv.rect(from.0.min(c.0), (from.1 + c.1) / 2.0 - t, (c.0 - from.0).abs(), t * 2.0, w);
                }
            }
            let q = eoc(((u - 0.12) / 0.6).clamp(0.0, 1.0));
            if q > 0.01 {
                let (sc, sy) = (0.35 + 0.65 * q, 0.5 + 0.5 * q);
                cv.push(p.m().then(Mat::new(sc, 0.0, 0.0, sy, p.x * (1.0 - sc), ay * (1.0 - sy))));
                cv.shape(&p.s, w);
                cv.pop();
            }
        }
    }
    fn both(&self, cv: &mut Cv, x: &Cx, goo: bool) {
        let Some(li) = x.song.line_at(x.p) else { return };
        if li > 0 && x.p < Self::melt(x.song, li - 1) + 900.0 {
            self.line(cv, x, li - 1, goo);
        }
        self.line(cv, x, li, goo);
    }
}
impl Show for Liquid {
    fn prepare(&mut self, g: &Gfx, x: &Cx, px: f64) {
        self.on = false;
        let Some(li) = x.song.line_at(x.p) else { return };
        if li > 0 {
            self.lay(g, x, li - 1);
        }
        self.lay(g, x, li);
        let src = |d: &str| format!("#define {d}\n{}", include_str!("../shaders/goo.hlsl"));
        let (Some(soft), Some(cut)) = (self.sh.get(g, "goo blur", || src("SOFT")), self.sh.get(g, "goo", || src("CUT"))) else { return };
        // nothing on its way in or out: the clean letters are all there is
        let moving = |li: usize| {
            let m = Liquid::melt(x.song, li);
            let l = &x.song.lines[li];
            (x.p > m && x.p < m + 900.0) || l.words.iter().any(|w| x.p > w.a - 120.0 && x.p < w.a + 440.0)
        };
        self.on = true;
        if !moving(li) && !(li > 0 && moving(li - 1)) {
            if let Some(t) = &self.t[2] {
                g.begin(Some(t), Some(Col::BLACK.a(0.0)));
                let _ = g.end();
            }
            return;
        }
        let (w, h) = ((x.w * px) as u32, (x.h * px) as u32);
        let half = (w / 2, h / 2);
        for (i, s) in [half, half, (w, h)].into_iter().enumerate() {
            if self.t[i].as_ref().is_none_or(|t| (t.w, t.h) != (s.0.max(1), s.1.max(1))) {
                self.t[i] = g.texture(s.0, s.1).ok();
            }
        }
        let [Some(a), Some(b), Some(c)] = &self.t else { return };
        g.begin(Some(a), Some(Col::BLACK.a(0.0)));
        self.both(&mut Cv::new(g, Mat::sc(px / 2.0, px / 2.0)), x, true);
        let _ = g.end();
        let r = Self::size(x.h) * 0.16 * px / 2.0;
        let st = (r / 9.0).max(0.4);
        let n = (r / st) as f32;
        g.shade(Some(b), &soft, &[[(st / a.w as f64) as f32, 0.0, n, 0.0]], &[Some(&a.srv)], false);
        g.shade(Some(a), &soft, &[[0.0, (st / a.h as f64) as f32, n, 0.0]], &[Some(&b.srv)], false);
        g.shade(Some(c), &cut, &[], &[Some(&a.srv)], false);
    }
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        if self.on {
            if let Some(t) = &self.t[2] {
                cv.image(&t.bmp, 0.0, 0.0, x.w, x.h, 1.0);
            }
        }
        self.both(cv, x, false);
    }
}

// ---------------------------------------------------------------- code

struct Seg {
    t: String,
    c: u32,
    w: usize,
    syn: bool,
}
struct Typed {
    v: Vec<Seg>,
    n: usize,
    emoji: Option<(&'static str, usize)>,
}
#[derive(Default)]
pub struct Code {
    made: HashMap<usize, Typed>,
    song: u64,
    last: (usize, usize, f64),
}
impl Code {
    fn make(l: &Line, li: usize) -> Typed {
        const KW: u32 = 0xFF4D4D;
        const ID: u32 = 0x8C9CFF;
        const ARG: u32 = 0xE4E6F0;
        const PU: u32 = 0x9AA0B8;
        const CM: u32 = 0x787D8C;
        let n = l.words.len();
        let id: Vec<String> = l
            .words
            .iter()
            .map(|w| {
                let s: String = w.t.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
                if s.is_empty() {
                    "_".into()
                } else {
                    s
                }
            })
            .collect();
        let mut v = vec![];
        let mut s = |t: &str, c: u32, w: usize, syn: bool| v.push(Seg { t: t.into(), c, w, syn });
        match if n <= 1 { 2 } else { (hh(li, 3) * 4.0) as i32 } {
            0 => {
                s("let ", KW, 0, true);
                s(&id[0], ID, 0, false);
                for i in 1..n {
                    s(if i == 1 { " = " } else { "." }, PU, i, true);
                    s(&id[i], if i == 1 { ID } else { ARG }, i, false);
                }
            }
            1 => {
                for i in 0..n {
                    if i > 0 {
                        s(if i == n - 1 { "(" } else { "." }, PU, i, true);
                    }
                    s(&id[i], if i == n - 1 { ARG } else { ID }, i, false);
                }
                s(")", PU, n - 1, true);
            }
            2 => {
                s("// ", CM, 0, true);
                for i in 0..n {
                    if i > 0 {
                        s(" ", CM, i, true);
                    }
                    s(&l.words[i].t.to_lowercase(), CM, i, false);
                }
            }
            _ => {
                for i in 0..n {
                    if i > 0 {
                        s(".", PU, i, true);
                    }
                    s(&id[i], ID, i, false);
                }
            }
        }
        Typed {
            n: v.iter().map(|s| s.t.chars().count()).sum(),
            v,
            emoji: l.words.iter().enumerate().find_map(|(i, w)| words::emoji(bare(&w.t)).map(|e| (e, i))),
        }
    }
    fn typed(s: &Seg, l: &Line, p: f64) -> usize {
        let w = &l.words[s.w];
        let n = s.t.chars().count();
        if s.syn {
            return if p >= w.a - 40.0 { n } else { 0 };
        }
        let d = (w.b - w.a).min(900.0).max(140.0);
        (((p - w.a) / (d * 0.8)).clamp(0.0, 1.0) * n as f64).ceil() as usize
    }
}
impl Show for Code {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        if self.song != x.song.id || self.made.len() > 40 {
            self.song = x.song.id;
            self.made.clear();
        }
        let (w, h) = (x.w, x.h);
        let z = (h * 0.042).max(16.0);
        let lh = z * 1.55;
        let cy = h * 0.52;
        let m = cv.g.shape(Font::Code, "m");
        let cw = m.w * z / 100.0;
        let base = m.base * z / 100.0;
        let blink = (x.p / 530.0) as i64 % 2 == 0;
        const RED: Col = Col::hex(0xFF2E2E);
        let Some(li) = x.song.line_at(x.p) else {
            if blink {
                cv.rect(w / 2.0 - cw, cy - lh / 2.0 + z * 0.15, cw * 0.85, z * 1.18, RED.a(0.9));
            }
            return;
        };
        let up = 1.0 - eoc((x.p - x.song.lines[li].a) / 260.0);
        for k in (0..=2.min(li)).rev() {
            let i = li - k;
            let l = &x.song.lines[i];
            let t = self.made.entry(i).or_insert_with(|| Self::make(l, i));
            let y = cy - k as f64 * lh + if k > 0 { up * lh } else { 0.0 } - lh / 2.0;
            let mut a = [1.0, 0.62, 0.22][k];
            if k == 0 && x.p > l.b + 2500.0 {
                a *= 0.6;
            }
            let x0 = w / 2.0 - t.n as f64 * cw / 2.0 - z * 1.5 + hh(i, 9) * z * 3.0;
            let mut cnt = 0;
            // the line furthest up is out of focus
            for q in 0..if k == 2 { 6 } else { 1 } {
                let (ox, oy, al) = if k == 2 {
                    let r = q as f64 * PI / 3.0;
                    (r.cos() * z * 0.08, r.sin() * z * 0.08, a / 2.6)
                } else {
                    (0.0, 0.0, a)
                };
                let mut px = x0 + ox;
                for s in &t.v {
                    let n = if k == 0 { Self::typed(s, l, x.p) } else { usize::MAX };
                    let full = s.t.chars().count();
                    let n = n.min(full);
                    if n > 0 {
                        let part: String = s.t.chars().take(n).collect();
                        if !part.trim().is_empty() {
                            let lead = part.chars().take_while(|c| *c == ' ').count();
                            cv.text(Font::Code, part.trim_start(), px + lead as f64 * cw, y + oy + base, z, Col::hex(s.c).a(al));
                        }
                    }
                    if k == 0 {
                        cnt += n;
                    }
                    px += full as f64 * cw;
                }
            }
            if k > 0 {
                continue;
            }
            if self.last.0 != i || self.last.1 != cnt {
                self.last = (i, cnt, x.p);
            }
            if x.p - self.last.2 <= 450.0 || blink {
                cv.rect(x0 + cnt as f64 * cw + 1.0, y + z * 0.15, cw * 0.85, z * 1.18, RED.a(0.95));
            }
            if let Some((e, j)) = t.emoji.filter(|e| x.p >= l.words[e.1].a && x.ex.set.on("EmojisEnabled", true)) {
                let pa = eoc((x.p - l.words[j].a) / 300.0);
                let es = z * 1.05 * (0.6 + 0.4 * pa);
                cv.emoji(e, x0 - z * 0.45 - es / 2.0, y + z * 0.725, es / 100.0, pa, 0.0);
            }
        }
    }
}

// ---------------------------------------------------------------- web and branches

/// The words in groups that share one picture: a new one after a pause, or when it is full.
fn runs(s: &Song, max: usize) -> Vec<(usize, usize)> {
    let f = &s.words;
    let mut v = vec![];
    let mut a = 0;
    for i in 1..=f.len() {
        if i == f.len()
            || f[i].a - f[i - 1].b > 2500.0
            || i - a >= max
            || ((i - a) as f64 >= max as f64 * 0.6 && s.line_of[i] != s.line_of[i - 1] && f[i].a - f[i - 1].b > 700.0)
        {
            v.push((a, i - 1));
            a = i;
        }
    }
    v
}
/// A curve from one point to another, pulled towards a third.
fn curve(a: (f64, f64), c: (f64, f64), b: (f64, f64)) -> Vec<(f64, f64)> {
    (0..=14)
        .map(|i| {
            let t = i as f64 / 14.0;
            let u = 1.0 - t;
            (u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1)
        })
        .collect()
}
#[derive(Default)]
pub struct Web {
    runs: Vec<(usize, usize)>,
    song: u64,
}
impl Show for Web {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        const N: usize = 9;
        const SILK: Col = Col::hex(0xE8EAF0);
        if self.song != x.song.id {
            self.song = x.song.id;
            self.runs = runs(x.song, 18);
        }
        let Some(wi) = x.song.at(x.p) else { return };
        let f = &x.song.words;
        let Some(&(a0, b0)) = self.runs.iter().find(|r| wi >= r.0 && wi <= r.1) else { return };
        let k = wi - a0;
        let (w, h, p) = (x.w, x.h, x.p);
        let hub = (w * 0.56, h * 0.5);
        let r = (h * 0.27).min(w * 0.17);
        let since = p - f[wi].a - 170.0;
        let (bump, thump) = if since > 0.0 {
            (1.0 + 0.05 * (-since / 170.0).exp() * (since / 45.0 + 0.5).sin(), 3.0 * (-since / 120.0).exp() * (since / 30.0).sin())
        } else {
            (1.0, 0.0)
        };
        let al = eoc((p - f[a0].a + 400.0) / 700.0) * (1.0 - sm((p - f[b0].b - 1600.0) / 600.0));
        if al <= 0.01 {
            return;
        }
        let ang = |s: usize| PI * (0.52 + 0.96 * s as f64 / (N - 1) as f64);
        let on = |a: f64, r: f64| (hub.0 + a.cos() * r, hub.1 + a.sin() * r);
        cv.push(Mat::mv(-hub.0, -hub.1 - r * 0.1 + thump).then(Mat::sc(bump, bump)).then(Mat::mv(hub.0, hub.1 + r * 0.1)));
        let spin = eoc((p - f[a0].a + 400.0) / 900.0);
        for s in 0..N {
            cv.line(hub, on(ang(s), r * 1.05 * spin), 0.9, SILK.a(0.3 * al));
        }
        for g in 0..5 {
            let rr = r * (1.05 - g as f64 * 0.17) * spin;
            let mut v = vec![on(ang(0), rr)];
            for s in 1..N {
                v.extend(curve(on(ang(s - 1), rr), on((ang(s - 1) + ang(s)) / 2.0, rr * 0.9), on(ang(s), rr)).into_iter().skip(1));
            }
            cv.trail(&v, 0.8, SILK.a(if g == 0 { 0.22 } else { 0.08 } * al));
        }
        let at = |i: usize| on(ang(i % N), r * (0.96 - 0.17 * (i as f64 / N as f64) - 0.012 * (i % N) as f64));
        let small = (h * 0.0145).max(11.0);
        let s7 = (h * 0.013).max(7.0);
        for i in 0..=k {
            let age = p - f[a0 + i].a;
            let (grow, tie) = (eoc(age / 170.0), eoc((age - 170.0) / 260.0));
            let cur = i == k;
            let b = at(i);
            if i % N != 0 && tie > 0.0 {
                let a = at(i - 1);
                let e = (lerp(a.0, b.0, tie), lerp(a.1, b.1, tie));
                let m = ((a.0 + e.0) / 2.0, (a.1 + e.1) / 2.0);
                cv.trail(
                    &curve(a, (m.0 + (hub.0 - m.0) * 0.07, m.1 + (hub.1 - m.1) * 0.07), e),
                    if cur { 1.5 } else { 1.0 },
                    SILK.a(if cur { 0.9 } else { 0.55 } * al),
                );
            }
            let d = (b.0 - hub.0, b.1 - hub.1);
            let len = d.0.hypot(d.1).max(1.0);
            let d = (d.0 / len, d.1 / len);
            let t = &f[a0 + i].t;
            let sh = cv.g.shape(Font::Semi, t);
            if cur {
                let tip = (lerp(hub.0, b.0, grow), lerp(hub.1, b.1, grow));
                cv.line((hub.0 + d.0 * s7 * 1.4, hub.1 + d.1 * s7 * 1.4), tip, if grow < 1.0 { 1.8 } else { 1.3 }, Col::WHITE.a(0.95 * al));
                if grow < 0.999 {
                    cv.dot(tip.0, tip.1, 2.6, 2.6, Col::WHITE.a(al));
                    continue;
                }
                let hit = ((age - 170.0) / 420.0).clamp(0.0, 1.0);
                if hit < 1.0 {
                    let q = 4.0 + 22.0 * eoc(hit);
                    cv.ring(b.0, b.1, q, q, 1.4, Col::WHITE.a((1.0 - hit) * 0.8 * al));
                }
                cv.ring(b.0, b.1, 5.5, 5.5, 1.2, SILK.a(al));
                cv.dot(b.0, b.1, 2.0, 2.0, SILK.a(al));
                let z = (h * 0.034).max(18.0) * (1.0 + 0.12 * (1.0 - eoc((age - 380.0) / 300.0)));
                let top = if d.1 >= 0.0 { b.1 - sh.h * z / 100.0 - 8.0 } else { b.1 + 8.0 };
                cv.text_mid(Font::Semi, t, b.0, top + sh.base * z / 100.0, z, Col::WHITE.a(al));
            } else {
                cv.dot(b.0, b.1, 1.8, 1.8, SILK.a(0.6 * al));
                cv.text_mid(Font::Semi, t, b.0 - d.0 * 4.0, b.1 - 4.0 - (sh.h - sh.base) * small / 100.0, small, SILK.a(0.45 * al));
            }
        }
        // the spider sits in the middle
        let (dir, s) = ((0.55, -0.83), s7);
        let side = (0.83, 0.55);
        let c = Col::WHITE.a(al);
        let to = |o: (f64, f64), a: f64, b: f64| (o.0 + dir.0 * a + side.0 * b, o.1 + dir.1 * a + side.1 * b);
        for i in 0..4 {
            for sd in [-1.0, 1.0] {
                let i = i as f64;
                let sw = (i * 1.6 + if sd > 0.0 { PI } else { 0.0 }).sin() * 0.25;
                let fwd = (i - 1.5) * 0.55 + sw;
                let root = to(hub, s * (0.3 - 0.15 * i), 0.0);
                let mut kn = to(root, s * fwd * 1.4, sd * s * 1.4);
                kn.1 -= s * 0.6;
                let mut ft = to(kn, s * fwd * 1.6, sd * s * 1.1);
                ft.1 += s * 1.1;
                cv.trail(&[root, kn, ft], (s * 0.16).max(1.1), c.a(0.9));
            }
        }
        let ab = to(hub, -s * 0.9, 0.0);
        cv.push(Mat::rot(dir.1.atan2(dir.0).to_degrees()).then(Mat::mv(ab.0, ab.1)));
        cv.dot(0.0, 0.0, s * 1.05, s * 0.8, c);
        cv.pop();
        let hd = to(hub, s * 0.35, 0.0);
        cv.dot(hd.0, hd.1, s * 0.5, s * 0.5, c);
        cv.pop();
    }
}
#[derive(Default)]
pub struct Branches {
    runs: Vec<(usize, usize)>,
    song: u64,
}
impl Branches {
    fn run(cv: &mut Cv, x: &Cx, (ra, rb): (usize, usize), run: usize, old: bool, gone: f64) {
        const INK: Col = Col::hex(0xEEEFF2);
        if gone >= 1.0 {
            return;
        }
        let (w, h, p) = (x.w, x.h, x.p);
        let f = &x.song.words;
        let n = rb - ra + 1;
        let eff = n.max(6) as f64;
        let (x0, span) = (w * 0.1, w * 0.8);
        let Some(k) = x.song.at(p).and_then(|i| i.checked_sub(ra)) else { return };
        let k = k.min(n - 1);
        let s0 = f[ra + k].a;
        let s1 = if k + 1 < n { f[ra + k + 1].a } else { f[ra + k].b.max(s0 + 400.0) };
        let prog = if old { n as f64 } else { k as f64 + eoc((p - s0) / (s1 - s0).max(150.0)) };
        let tip = x0 + span * prog.min(n as f64) / eff;
        let a = 1.0 - gone;
        let fr = TAU / (w * 0.9);
        let y = |x: f64| h * 0.48 + (x * fr + run as f64 * 1.7).sin() * h * 0.025 + (x * fr * 2.3 + run as f64 * 0.6).sin() * h * 0.008;
        let m = ((tip - x0) / 6.0).ceil() as usize;
        let pt = |i: usize| {
            let q = (x0 + i as f64 * 6.0).min(tip);
            (q, y(q))
        };
        if gone > 0.0 {
            for s in 0..=m / 6 {
                if hh(s, run) < gone * 1.3 {
                    continue;
                }
                let d = gone * 18.0 * (hh(s, run + 5) - 0.5);
                let v: Vec<_> = (s * 6..=(s * 6 + 6).min(m))
                    .map(|i| {
                        let q = pt(i);
                        (q.0, q.1 + d)
                    })
                    .collect();
                cv.trail(&v, 1.6, INK.a(0.85 * a));
            }
        } else {
            let v: Vec<_> = (0..=m).map(pt).collect();
            cv.trail(&v, 1.6, INK.a(0.85));
            if !old {
                let c = gilded(if x.cover.is_some() { x.ex.glow[0] } else { x.pal[0] });
                cv.pool(tip, y(tip), 18.0, 18.0, c.mix(Col::WHITE, 0.5), 0.55);
                cv.dot(tip, y(tip), 2.6, 2.6, Col::WHITE);
            }
        }
        let small = (h * 0.0135).max(11.0);
        for i in 0..=k {
            let t = if old { 1.0 } else { eoc((p - f[ra + i].a) / 450.0) };
            if t <= 0.0 || (gone > 0.0 && hh(i, run + 40) < gone * 1.4) {
                continue;
            }
            let bx = x0 + span * (i as f64 + 0.55) / eff;
            let b = (bx, y(bx));
            let up = ((i + run) % 2 == 0) ^ (hh(i, run * 3 + 1) < 0.2);
            let l = h * (0.06 + 0.05 * hh(i, run + 11)) * if up { -1.0 } else { 1.0 };
            let lean = -l.abs() * (0.25 + 0.3 * hh(i, run + 21));
            let end = (bx + lean, b.1 + l);
            let c = (bx + lean * 0.1, b.1 + l * 0.7);
            let mix = |a: (f64, f64), b: (f64, f64)| (lerp(a.0, b.0, t), lerp(a.1, b.1, t));
            let q1 = mix(b, c);
            let q2 = mix(c, end);
            let cur = !old && i == k;
            cv.trail(&curve(b, q1, mix(q1, q2)), if cur { 1.3 } else { 1.0 }, INK.a(if cur { 0.9 } else { 0.55 } * a));
            if t < 0.97 {
                continue;
            }
            let word = &f[ra + i].t;
            let sh = cv.g.shape(Font::Semi, word);
            let (z, c, g) = if cur { ((h * 0.026).max(16.0), Col::WHITE.a(a), 10.0) } else { (small, INK.a(0.42 * a), 6.0) };
            if cur {
                cv.ring(end.0, end.1, 5.0, 5.0, 1.2, INK.a(a));
                cv.dot(end.0, end.1, 1.8, 1.8, INK.a(a));
            } else {
                cv.dot(end.0, end.1, 1.6, 1.6, INK.a(0.55 * a));
            }
            let ty = if up { end.1 - g - (sh.h - sh.base) * z / 100.0 } else { end.1 + g - 1.0 + sh.base * z / 100.0 };
            cv.text_mid(Font::Semi, word, end.0, ty, z, c);
        }
    }
}
impl Show for Branches {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        if self.song != x.song.id {
            self.song = x.song.id;
            self.runs = runs(x.song, 11);
        }
        for i in 0..26 {
            let q = i as f64;
            cv.dot(
                hh(i, 1) * x.w + (x.p / 4000.0 + q).sin() * 6.0,
                hh(i, 2) * x.h,
                0.9,
                0.9,
                Col::hex(0xEEEFF2).a(0.08 + 0.08 * (x.p / 1500.0 + q).sin()),
            );
        }
        let Some(wi) = x.song.at(x.p) else { return };
        let Some(r) = self.runs.iter().position(|r| wi >= r.0 && wi <= r.1) else { return };
        let f = &x.song.words;
        if r > 0 {
            Self::run(cv, x, self.runs[r - 1], r - 1, true, eoc((x.p - f[self.runs[r].0].a) / 900.0));
        }
        Self::run(cv, x, self.runs[r], r, false, sm((x.p - f[self.runs[r].1].b - 2200.0) / 900.0));
    }
}

// ---------------------------------------------------------------- atelier

#[derive(Default)]
pub struct Atelier {
    laid: HashMap<usize, (Vec<Put>, f64, f64)>,
    key: (u64, i64, i64),
}
impl Atelier {
    fn line(&mut self, cv: &mut Cv, x: &Cx, li: usize, y: f64, al: f64, spread: f64, scale: f64, done: bool) {
        const IVORY: Col = Col::hex(0xF6F0E4);
        const FEEL: &str = " love heart forever never always baby dream dreams night tonight soul fire gold beautiful alone home stars light kiss remember goodbye only everything nothing dance ";
        let (w, h, p) = (x.w, x.h, x.p);
        let l = &x.song.lines[li];
        let ease = |v: f64| 1.0 - (1.0 - v.clamp(0.0, 1.0)).powi(4);
        let g = cv.g;
        let (v, wide, tall) = self.laid.entry(li).or_insert_with(|| {
            let z = h * 0.068;
            let mut key = None;
            let mut best = 0;
            if l.words.len() > 2 {
                for (i, q) in l.words.iter().enumerate() {
                    let b = bare(&q.t).to_lowercase();
                    let n = b.chars().count();
                    let s = n + if FEEL.contains(&format!(" {b} ")) { 20 } else { 0 };
                    if n >= 4 && s > best {
                        best = s;
                        key = Some(i);
                    }
                }
            }
            set(
                g,
                l.words
                    .iter()
                    .enumerate()
                    .map(|(i, q)| {
                        if Some(i) == key {
                            (q, bare(&q.t).to_string(), Font::Flow, z * 1.75, true)
                        } else {
                            (q, q.t.clone(), Font::Fine, z, false)
                        }
                    })
                    .collect(),
                w * 0.8,
                z * 0.36,
                z * 1.7,
                3,
                Some(z * 1.7 * 0.62),
            )
        });
        let ac = gilded(if x.cover.is_some() { x.ex.glow[0] } else { x.pal[0] });
        let br = scale * (1.0 + 0.004 * (p / 1900.0).sin());
        cv.push(Mat::sc(br, br).then(Mat::mv(w / 2.0, y)));
        cv.fade(al);
        let age = p - l.a;
        // a hairline rule draws itself out beneath, with a small lozenge in its middle
        let half = *wide * 0.32 * if done { 1.0 } else { ease(age / 1400.0) };
        let ry = *tall / 2.0 + h * 0.02;
        if half > 1.0 {
            for i in 0..24 {
                let a = (i as f64 - 11.5).abs() / 12.0;
                cv.rect(-half + half * i as f64 / 12.0, ry, half / 12.0, 1.0, ac.a(0.59 * (1.0 - a)));
            }
            let d = 4.5 * ease(age / 900.0 - 0.3);
            if d > 0.2 {
                cv.push(Mat::rot(45.0).then(Mat::sc(0.7, 1.0)).then(Mat::mv(0.0, ry + 0.5)));
                let q = d * 0.7071;
                cv.rect(-q, -q, q * 2.0, q * 2.0, ac.a(0.78));
                cv.pop();
            }
        }
        let sweep = (p / 4200.0).fract() * (*wide + 600.0) - 300.0 - *wide / 2.0;
        for q in v.iter() {
            let a = if done { 1.0 } else { ease((p - q.a + 140.0) / if q.key { 1250.0 } else { 950.0 }) };
            if a <= 0.001 {
                continue;
            }
            let dx = q.mid() * ((1.0 - a) * 0.06 + spread - 1.0);
            let r = 1.0 / q.k;
            let m = |dy: f64| {
                let mut m = q.m();
                m.e += dx;
                m.f += (1.0 - a) * q.h * 0.55 + dy;
                m
            };
            let to = |c: f64, d: f64| ((sweep + c - q.x - dx) * r, (d - q.y) * r);
            cv.fade(a);
            if q.key {
                cv.push(m(0.0));
                cv.halo(&q.s, 14.0 * r, ac.a(0.10));
                cv.halo(&q.s, 6.0 * r, ac.a(0.157));
                cv.shape_sheen(&q.s, to(-200.0, -80.0), to(200.0, 80.0), ac, ac.mix(Col::WHITE, 0.55));
                cv.pop();
            } else {
                cv.push(m(1.5));
                cv.shape(&q.s, Col::BLACK.a(0.27));
                cv.pop();
                cv.push(m(0.0));
                cv.shape_sheen(&q.s, to(-160.0, -60.0), to(160.0, 60.0), IVORY, Col::WHITE);
                cv.pop();
            }
            cv.unfade();
        }
        cv.unfade();
        cv.pop();
    }
}
impl Show for Atelier {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        let key = (x.song.id, x.w as i64, x.h as i64);
        if key != self.key || self.laid.len() > 30 {
            self.key = key;
            self.laid.clear();
        }
        let Some(li) = x.song.line_at(x.p) else { return };
        let since = x.p - x.song.lines[li].a;
        let cy = x.h * 0.5;
        if li > 0 && since < 1100.0 {
            let e = sm(since / 1100.0);
            self.line(cv, x, li - 1, cy - x.h * 0.07 * e, 1.0 - e, 1.0 + 0.08 * e, 1.0 - 0.03 * e, true);
        }
        let f = 1.0 - sm((x.p - x.song.lines[li].b - 2500.0) / 1200.0);
        if f > 0.01 {
            self.line(cv, x, li, cy, f, 1.0, 1.0, false);
        }
    }
}

// ---------------------------------------------------------------- handwriting and neon

fn h16(i: usize) -> f64 {
    let mut h = (i as u32).wrapping_mul(2654435761);
    h ^= h >> 15;
    h = h.wrapping_mul(2246822519);
    h ^= h >> 13;
    (h & 0xFFFF) as f64 / 65535.0
}
/// A neon line whose tubes, unlit and lit, are drawn once and then only copied.
struct Sign {
    pic: Tex,
    hue: Col,
    /// for each word: where it is on the screen, and its two places in the picture, in pixels (x, y; x, y; x, y; width, height)
    at: Vec<[f64; 8]>,
    done: usize,
}
pub struct Pen {
    signs: HashMap<usize, Sign>,
    px: f64,
    neon: bool,
    laid: HashMap<usize, (Vec<Put>, f64, f64)>,
    key: (u64, i64, i64),
}
impl Pen {
    pub fn new(neon: bool) -> Pen {
        Pen { signs: HashMap::new(), px: 1.0, neon, laid: HashMap::new(), key: (0, 0, 0) }
    }
    fn lay(&mut self, g: &Gfx, x: &Cx, li: usize) {
        let key = (x.song.id, x.w as i64, x.h as i64);
        if key != self.key || self.laid.len() > 8 {
            self.key = key;
            self.laid.clear();
            self.signs.clear();
        }
        let (f, z, wm, lm) = if self.neon { (Font::Script, x.h * 0.095, 0.82, 1.35) } else { (Font::Pen, x.h * 0.072, 0.78, 1.25) };
        self.laid.entry(li).or_insert_with(|| {
            set(g, x.song.lines[li].words.iter().map(|w| (w, w.t.clone(), f, z, false)).collect(), x.w * wm, z * 0.32, z * lm, 3, None)
        });
    }
    /// Draws up to `xe` with a soft edge there, as if it had just got that far.
    fn upto(cv: &mut Cv, q: &Put, xe: f64, soft: f64, f: impl Fn(&mut Cv)) {
        let (l, t, h) = (q.x - 30.0, q.top - 60.0, q.h + 120.0);
        cv.clip(l, t, (xe - soft - l).max(0.0), h);
        f(cv);
        cv.unclip();
        let n = 6;
        for i in 0..n {
            let s = soft / n as f64;
            cv.clip(xe - soft + s * i as f64, t, s, h);
            cv.fade(1.0 - (i as f64 + 0.5) / n as f64);
            f(cv);
            cv.unfade();
            cv.unclip();
        }
    }
}
impl Pen {
    fn hue(x: &Cx, li: usize) -> Col {
        if x.cover.is_some() {
            neon(x.ex.glow[li % 3])
        } else {
            Col::hex([0xFF3EA5, 0x3EE6FF, 0xFFD23E, 0x9B5BFF, 0x5BFF8C, 0xFF6A3E][li % 6])
        }
    }
    /// The line on show, and whether its words are still to come.
    fn line(x: &Cx) -> (usize, bool) {
        let l = &x.song.lines;
        let li = x.song.line_at(x.p).unwrap_or(0);
        let after = x.p > l[li].b + 2500.0 && li + 1 < l.len();
        (li + after as usize, after)
    }
    /// Draws up to `n` more words of a line's sign.
    fn sign(&mut self, g: &Gfx, x: &Cx, li: usize, mut n: usize) {
        self.lay(g, x, li);
        let hue = Self::hue(x, li);
        let (v, ..) = &self.laid[&li];
        if self.signs.get(&li).is_none_or(|s| s.hue != hue) {
            let px = self.px;
            let (ox, oy) = (x.w / 2.0, x.h * 0.47);
            let mut at = vec![];
            let (mut cx, mut cy, mut tall, mut wide) = (0.0, 0.0, 0.0f64, 0.0f64);
            for q in v {
                let e = 11.0;
                let (l, t) = (((ox + q.x + q.s.left * q.k - e) * px).floor(), ((oy + q.y + q.s.top * q.k - e) * px).floor());
                let (w, h) = (((ox + q.x + q.s.right * q.k + e) * px).ceil() - l, ((oy + q.y + q.s.bottom * q.k + e) * px).ceil() - t);
                let mut cell = || {
                    if cx > 0.0 && cx + w > 3000.0 {
                        cy += tall + 2.0;
                        (cx, tall) = (0.0, 0.0);
                    }
                    let c = (cx, cy);
                    cx += w + 2.0;
                    wide = wide.max(cx);
                    tall = tall.max(h);
                    c
                };
                let (a, b) = (cell(), cell());
                at.push([l, t, a.0, a.1, b.0, b.1, w, h]);
            }
            let Ok(pic) = g.texture((wide as u32).clamp(1, 16000), ((cy + tall) as u32).clamp(1, 16000)) else { return };
            g.begin(Some(&pic), Some(Col::BLACK.a(0.0)));
            let _ = g.end();
            self.signs.insert(li, Sign { pic, hue, at, done: 0 });
        }
        let px = self.px;
        let (ox, oy) = (x.w / 2.0, x.h * 0.47);
        let s = self.signs.get_mut(&li).unwrap();
        if s.done >= v.len() || n == 0 {
            return;
        }
        let core = hue.mix(Col::WHITE, 0.7);
        g.begin(Some(&s.pic), None);
        let mut cv = Cv::new(g, Mat::ID);
        while n > 0 && s.done < v.len() {
            let (q, c) = (&v[s.done], s.at[s.done]);
            let r = 1.0 / q.k;
            for (cx, cy, lit) in [(c[2], c[3], false), (c[4], c[5], true)] {
                cv.push(q.m().then(Mat::mv(ox, oy)).then(Mat::sc(px, px)).then(Mat::mv(cx - c[0], cy - c[1])));
                if lit {
                    for (t, c, a) in [(16.0, hue, 0.086), (8.0, hue, 0.216), (3.6, hue, 0.9), (1.3, core, 0.863)] {
                        cv.stroke(&q.s, t * r, c.a(a));
                    }
                } else {
                    cv.stroke(&q.s, 2.2 * r, Col::hex(0x9696A5).a(0.275));
                }
                cv.pop();
            }
            s.done += 1;
            n -= 1;
        }
        let _ = g.end();
    }
}
impl Show for Pen {
    fn prepare(&mut self, g: &Gfx, x: &Cx, px: f64) {
        if !self.neon || x.song.lines.is_empty() {
            return;
        }
        if px != self.px {
            self.px = px;
            self.signs.clear();
        }
        let (li, _) = Self::line(x);
        self.signs.retain(|k, _| *k + 1 >= li && *k <= li + 1);
        self.sign(g, x, li, 99);
        // the next one a word at a time, long before it is needed
        if li + 1 < x.song.lines.len() {
            self.sign(g, x, li + 1, 1);
        }
    }
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        if x.song.lines.is_empty() {
            return;
        }
        let (w, h, p) = (x.w, x.h, x.p);
        let lines = &x.song.lines;
        if self.neon {
            let (li, after) = Self::line(x);
            self.lay(cv.g, x, li);
            let (v, _, tall) = &self.laid[&li];
            let Some(sign) = self.signs.get(&li).filter(|s| s.done == v.len()) else { return };
            let wide = w * 0.82;
            let hue = sign.hue;
            let (cx, cy) = (w / 2.0, h * 0.47);
            let lit = v.iter().filter(|q| p >= q.a).count();
            if lit > 0 && !after {
                cv.pool(cx, cy, wide * 0.75, tall * 1.6 + h * 0.08, hue, (40.0 + 50.0 * lit as f64 / v.len() as f64) / 255.0);
            }
            let wave = -wide / 2.0 - 200.0 + (p / 2600.0).fract() * (wide + 400.0);
            let px = self.px;
            for (i, q) in v.iter().enumerate() {
                let c = sign.at[i];
                // a part of the word, from one pixel column to another
                let part = |cv: &mut Cv, lit: bool, a: f64, b: f64, o: f64| {
                    if b > a && o > 0.0 {
                        let (sx, sy) = if lit { (c[4], c[5]) } else { (c[2], c[3]) };
                        cv.image_part(&sign.pic.bmp, (sx + a, sy, b - a, c[7]), ((c[0] + a) / px, c[1] / px, (b - a) / px, c[7] / px), o);
                    }
                };
                part(cv, false, 0.0, c[6], 1.0);
                if after || p < q.a {
                    continue;
                }
                let u = 1.0 - (1.0 - ((p - q.a) / (q.b - q.a).clamp(180.0, 1100.0)).clamp(0.0, 1.0)).powi(2);
                let a = p - q.a;
                // the spark catching, the transformer's hum, and the odd stutter
                let mut on = if a < 35.0 {
                    0.85
                } else if a < 70.0 {
                    0.3
                } else {
                    1.0
                };
                on *= 0.94 + 0.06 * (p * 0.06 + i as f64 * 1.7).sin();
                if h16((p / 90.0) as usize * 31 + i * 7 + li) > 0.996 {
                    on *= 0.4;
                }
                if u >= 1.0 {
                    on *= 1.0 + 0.22 * (-((q.mid() - wave) / 140.0).powi(2)).exp();
                }
                if u < 1.0 {
                    // it fills with light from the left, with a soft edge
                    let xe = (((cx + q.x + q.w * u) * px - c[0]).round()).clamp(0.0, c[6]);
                    let st = (8.0 * px / 6.0).round().max(1.0);
                    let from = (xe - st * 6.0).max(0.0);
                    part(cv, true, 0.0, from, on);
                    for k in 0..6 {
                        let a = from + st * k as f64;
                        part(cv, true, a, (a + st).min(xe), on * (1.0 - (k as f64 + 0.5) / 6.0));
                    }
                } else {
                    part(cv, true, 0.0, c[6], on.min(1.0));
                    part(cv, true, 0.0, c[6], on - 1.0);
                }
            }
            return;
        }
        let Some(li) = x.song.line_at(p) else { return };
        let mv = sm((p - lines[li].a) / 450.0);
        let ink = Col::hex(0xF6F1E7);
        let gap = h * 0.17;
        for k in (0..=3.min(li)).rev() {
            let j = li - k;
            self.lay(cv.g, x, j);
            let (v, ..) = &self.laid[&j];
            let kf = k as f64;
            let y = h * 0.55 - kf * gap + (1.0 - mv) * gap;
            let al = if k == 0 { 1.0 } else { (0.78 - 0.24 * (kf - 1.0 + mv)).max(0.0) * 0.92 };
            if al <= 0.01 {
                continue;
            }
            let sc = if k == 0 { 1.0 } else { 1.0 - 0.14 * (kf - 1.0 + mv).min(1.0) };
            cv.push(Mat::sc(sc, sc).then(Mat::rot((h16(j * 7 + 1) - 0.5) * 2.4)).then(Mat::mv(w / 2.0 + (h16(j * 13 + 5) - 0.5) * w * 0.05, y)));
            cv.fade(al);
            for q in v {
                let full = |cv: &mut Cv| {
                    cv.push(q.m());
                    cv.shape(&q.s, ink);
                    cv.pop();
                };
                if k > 0 {
                    full(cv);
                    continue;
                }
                let u = ((p - q.a) / (q.b - q.a).clamp(160.0, 900.0)).clamp(0.0, 1.0);
                if u >= 1.0 {
                    full(cv);
                } else if u > 0.0 {
                    let xe = q.x + q.w * u;
                    Self::upto(cv, q, xe, 18.0, full);
                    cv.dot(xe, q.top + q.h * (0.45 + 0.18 * (u * 23.0 + q.a).sin()), 2.6, 2.6, ink.a(0.78));
                }
            }
            cv.unfade();
            cv.pop();
        }
    }
}
