//! Kinetic Poster: every line set as a poster of its own, with a camera that travels from one to the next. Its backdrop, song card and idle
//! looks also serve Focus.

use crate::{gfx::*, kinetic::bounce, song::*, styles::*};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

pub struct Dice(pub u64);
impl Dice {
    pub fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let z = self.0;
        let z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn n(&mut self, n: usize) -> usize {
        (self.f() * n as f64) as usize
    }
    pub fn of<T: Copy>(&mut self, l: &[T]) -> T {
        l[self.n(l.len())]
    }
}
pub fn hash_of(s: &str, i: usize) -> u32 {
    let mut h = 2166136261u32;
    for c in s.encode_utf16() {
        h = (h ^ c as u32).wrapping_mul(16777619);
    }
    h ^= (i as u32).wrapping_mul(7919).wrapping_add(13);
    h = h.wrapping_mul(2246822519);
    h ^ (h >> 15)
}

use Font::{Black, Cond, Impact, Mono, SerifI as Serif};
#[derive(Clone)]
struct Unit {
    t: String,
    f: Font,
    fs: f64,
    w: f64,
    h: f64,
    x: f64,
    y: f64,
    rot: f64,
    alpha: f64,
    a: f64,
    ang: f64,
    outline: bool,
    accent: bool,
    deco: bool,
    flip: bool,
}
struct Comp {
    u: Vec<Unit>,
    trans: usize,
    a: f64,
    b: f64,
    tilt: f64,
}
fn prep(t: &str, f: Font) -> String {
    match f {
        Cond | Impact => t.to_uppercase(),
        Mono => t.to_uppercase().chars().map(String::from).collect::<Vec<_>>().join(" "),
        _ => t.into(),
    }
}
/// A line's height at 100 units.
fn tall(f: Font) -> f64 {
    match f {
        Black => 133.0,
        Cond => 120.0,
        Impact => 122.0,
        Serif => 113.6,
        Mono => 117.0,
        _ => 120.0,
    }
}

/// What a layout is made with: measuring, and the page.
struct Set<'a> {
    g: &'a Gfx,
    w: f64,
    h: f64,
    wd: Vec<(String, f64)>,
    r: Dice,
}
impl Set<'_> {
    fn wide(&self, t: &str, f: Font, fs: f64) -> f64 {
        self.g.shape(f, &prep(t, f)).w.max(1.0) * fs / 100.0
    }
    fn fit(&self, t: &str, f: Font, w: f64, h: f64) -> f64 {
        (100.0 * w / self.wide(t, f, 100.0)).min(100.0 * h / tall(f))
    }
    fn u(&mut self, t: &str, f: Font, fs: f64, x: f64, y: f64, a: f64) -> Unit {
        let t = prep(t, f);
        Unit {
            w: self.g.shape(f, &t).w * fs / 100.0,
            h: tall(f) * fs / 100.0,
            t,
            f,
            fs,
            x,
            y,
            rot: 0.0,
            alpha: 1.0,
            a,
            ang: self.r.f() * TAU,
            outline: false,
            accent: false,
            deco: false,
            flip: false,
        }
    }
    fn join(&self, r: std::ops::Range<usize>) -> String {
        self.wd[r].iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ")
    }
    fn longest(&self) -> usize {
        let l = |i: usize| self.wd[i].0.chars().count();
        (1..self.wd.len()).fold(0, |k, i| if l(i) > l(k) { i } else { k })
    }
    fn groups(&self, n: usize) -> Vec<std::ops::Range<usize>> {
        let m = self.wd.len();
        let per = m.div_ceil(n.clamp(1, m));
        (0..m).step_by(per).map(|i| i..(i + per).min(m)).collect()
    }
    fn stack(&mut self, ar: (f64, f64, f64, f64), mixed: bool) -> Vec<Unit> {
        let max = if self.wd.len() > 6 { 14 } else { 9 };
        let mut rows = vec![];
        let (mut at, mut len) = (0, 0);
        for i in 0..self.wd.len() {
            let l = self.wd[i].0.chars().count();
            if i > at && len + l > max {
                rows.push(at..i);
                at = i;
                len = 0;
            }
            len += l + 1;
        }
        rows.push(at..self.wd.len());
        let f0 = self.r.of(&[Cond, Impact, Black]);
        let bw = ar.2 * (0.62 + 0.2 * self.r.f());
        let mut v = vec![];
        for (i, r) in rows.iter().enumerate() {
            let t = self.join(r.clone());
            let f = if mixed { [Cond, Serif, Black, Impact][(i + self.r.n(2)) % 4] } else { f0 };
            let fs = (100.0 * bw / self.wide(&t, f, 100.0)).min(ar.3 * 0.34);
            v.push((t, f, fs, tall(f) * fs / 100.0));
        }
        let all: f64 = v.iter().map(|q| q.3).sum();
        let k = (ar.3 * 0.8 / all).min(1.0);
        let (al, acc) = (self.r.n(3), self.r.n(rows.len()));
        let left = ar.0 + (ar.2 - bw * k) / 2.0;
        let mut y = ar.1 + (ar.3 - all * k) / 2.0;
        v.into_iter()
            .enumerate()
            .map(|(i, (t, f, fs, hh))| {
                let (fs, hh) = (fs * k, hh * k);
                let ww = self.wide(&t, f, fs);
                let x = match al {
                    0 => left + ww / 2.0,
                    2 => left + bw * k - ww / 2.0,
                    _ => ar.0 + ar.2 / 2.0,
                };
                let a = self.wd[rows[i].start].1;
                let mut u = self.u(&t, f, fs, x, y + hh / 2.0, a);
                u.outline = i != acc && i % 2 == 1 && self.r.f() < 0.6;
                u.accent = i == acc;
                y += hh;
                u
            })
            .collect()
    }
    /// The words side by side.
    fn row(&mut self, f: Font, hmax: f64, wmax: f64) -> (f64, Vec<(usize, f64)>) {
        let n = self.wd.len();
        let t = self.join(0..n);
        let fs = self.fit(&t, f, self.w * wmax, hmax);
        let sp = fs * 0.28;
        let ws: Vec<f64> = self.wd.iter().map(|q| self.wide(&q.0, f, fs)).collect();
        let mut x = (self.w - ws.iter().sum::<f64>() - sp * (n - 1) as f64) / 2.0;
        (
            fs,
            ws.iter()
                .enumerate()
                .map(|(i, w)| {
                    let c = x + w / 2.0;
                    x += w + sp;
                    (i, c)
                })
                .collect(),
        )
    }
    fn hero(&mut self, headline: bool) -> Vec<Unit> {
        let (w, h) = (self.w, self.h);
        let k = self.longest();
        let f = if headline { self.r.of(&[Black, Impact, Cond]) } else { self.r.of(&[Impact, Cond, Black, Serif]) };
        let (t, a) = self.wd[k].clone();
        let fs = if headline { self.fit(&t, f, w * 0.86, h * 0.42) } else { self.fit(&t, f, w * 0.84, h * 0.5) };
        let mut u = self.u(&t, f, fs, w / 2.0, h / 2.0, a);
        u.accent = headline || self.r.f() < 0.5;
        if !headline {
            u.rot = self.r.of(&[0.0, 0.0, -4.0, 4.0]);
        }
        let hh = u.h;
        let mut v = vec![u];
        for (r, d) in [(0..k, -1.0), (k + 1..self.wd.len(), 1.0)] {
            if r.is_empty() {
                continue;
            }
            let a = self.wd[r.start].1;
            let t = self.join(r);
            let f = if headline && d > 0.0 { Serif } else { Mono };
            let (s, off) = if headline {
                let s = (h * 0.07).min(self.fit(&t, f, w * 0.7, h * 0.08));
                (s, hh * 0.45 + s * 1.2)
            } else {
                let s = (h * 0.045).min(self.fit(&t, f, w * 0.7, h * 0.06));
                (s, hh * 0.42 + s * 1.3)
            };
            v.push(self.u(&t, f, s, w / 2.0, h / 2.0 + d * off, a));
        }
        v
    }
    fn make(&mut self, kind: usize) -> Vec<Unit> {
        let (w, h, n) = (self.w, self.h, self.wd.len());
        let full = (w * 0.05, h * 0.06, w * 0.9, h * 0.88);
        let a0 = self.wd[0].1;
        let mut v: Vec<Unit> = vec![];
        let spread = |i: usize, n: usize, from: f64, len: f64| if n == 1 { h / 2.0 } else { h * from + i as f64 * (h * len / (n - 1) as f64) };
        match kind {
            0 => v = self.stack(full, false),
            9 => v = self.stack(full, true),
            1 => v = self.hero(false),
            2 => v = self.hero(true),
            3 => {
                let f = self.r.of(&[Black, Cond]);
                let g = self.groups(6);
                let m = g.len();
                for (i, r) in g.into_iter().enumerate() {
                    let a = self.wd[r.start].1;
                    let t = self.join(r);
                    let mut fs = h * (0.10 + 0.09 * i as f64 / (m as f64 - 1.0).max(1.0));
                    let left = w * 0.07 + i as f64 * (w * 0.28 / m as f64);
                    let ww = self.wide(&t, f, fs);
                    if left + ww > w * 0.94 {
                        fs *= (w * 0.94 - left) / ww;
                    }
                    let ww = self.wide(&t, f, fs);
                    let mut u = self.u(&t, f, fs, left + ww / 2.0, spread(i, m, 0.18, 0.64), a);
                    u.accent = i == m - 1;
                    v.push(u);
                }
            }
            4 => {
                let f = self.r.of(&[Black, Cond, Impact]);
                let t = self.join(0..n);
                let fs = self.fit(&t, f, w * 0.86, h * 0.22);
                let rot = self.r.of(&[-9.0, 9.0]);
                for e in [2.0, 1.0, 0.0] {
                    let mut u = self.u(&t, f, fs, w / 2.0, h / 2.0 + e * fs * 0.95, a0);
                    u.rot = rot;
                    if e > 0.0 {
                        u.outline = true;
                        u.alpha = 0.42 - 0.14 * e;
                    } else {
                        u.accent = true;
                    }
                    v.push(u);
                }
            }
            5 => {
                let t = self.wd[self.longest()].0.clone();
                let fs = self.fit(&t, Black, w * 0.96, h * 0.7);
                let mut u = self.u(&t, Black, fs, w / 2.0, h / 2.0, a0);
                u.outline = true;
                u.deco = true;
                u.alpha = 0.18;
                v.push(u);
                v.append(&mut self.stack((w * 0.07, h * 0.19, w * 0.86, h * 0.62), false));
            }
            7 => {
                let f = self.r.of(&[Black, Cond, Impact]);
                let half = (n / 2).max(1);
                let t = self.join(0..half);
                let fs = self.fit(&t, f, w * 0.72, h * 0.26);
                let x = w * 0.07 + self.wide(&t, f, fs) / 2.0;
                v.push(self.u(&t, f, fs, x, h * 0.3, a0));
                if n > half {
                    let a = self.wd[half].1;
                    let t = self.join(half..n);
                    let fs = self.fit(&t, f, w * 0.72, h * 0.26);
                    let x = w * 0.93 - self.wide(&t, f, fs) / 2.0;
                    let mut u = self.u(&t, f, fs, x, h * 0.7, a);
                    u.accent = true;
                    v.push(u);
                }
            }
            10 => {
                let f = self.r.of(&[Black, Cond]);
                let g = self.groups(5);
                let m = g.len();
                for (i, r) in g.into_iter().enumerate() {
                    let a = self.wd[r.start].1;
                    let t = self.join(r);
                    let fs = self.fit(&t, f, w * 0.62, h * 0.15);
                    let ww = self.wide(&t, f, fs);
                    let x = if i % 2 == 0 { w * 0.07 + ww / 2.0 } else { w * 0.93 - ww / 2.0 };
                    let mut u = self.u(&t, f, fs, x, spread(i, m, 0.16, 0.68), a);
                    u.accent = i == m - 1;
                    v.push(u);
                }
            }
            11 | 25 => {
                let f = if kind == 11 { self.r.of(&[Black, Cond, Impact]) } else { self.r.of(&[Cond, Black]) };
                let r = w * 0.62;
                let span = if kind == 11 { (16.0 + n as f64 * 11.0).min(80.0) } else { (20.0 + n as f64 * 16.0).min(110.0) }.to_radians();
                for i in 0..n {
                    let (t, a) = self.wd[i].clone();
                    let q = if n == 1 { 0.0 } else { (i as f64 / (n - 1) as f64 - 0.5) * span };
                    let mut u = if kind == 11 {
                        let fs = self.fit(&t, f, w * 1.1 / n.max(2) as f64, h * 0.2);
                        self.u(&t, f, fs, w / 2.0 + r * q.sin(), h * 0.5 + r * 0.92 - r * q.cos(), a)
                    } else {
                        let fs = self.fit(&t, f, w * 0.55, h * 0.16);
                        let rad = w * 0.08 + self.wide(&t, f, fs) / 2.0;
                        self.u(&t, f, fs, w * 0.15 + q.cos() * rad, h / 2.0 + q.sin() * (rad + h * 0.12), a)
                    };
                    u.rot = q.to_degrees();
                    u.accent = i == n - 1;
                    v.push(u);
                }
            }
            12 | 23 => {
                let f = self.r.of(&[Cond, Black, Impact]);
                let mut c = vec![];
                let (mut left, mut k, mut up) = (n, 1usize, true);
                while left > 0 {
                    let q = k.min(left);
                    c.push(q);
                    left -= q;
                    if kind == 12 || up {
                        k += 1;
                        if kind == 23 && k > 3 {
                            up = false;
                        }
                    } else {
                        k = (k - 1).max(1);
                    }
                }
                let m = c.len();
                let top = *c.iter().max().unwrap();
                let big = c.iter().position(|q| *q == top).unwrap();
                let mut at = 0;
                for (i, q) in c.into_iter().enumerate() {
                    let a = self.wd[at].1;
                    let t = self.join(at..at + q);
                    at += q;
                    let wm = if kind == 12 { (0.2 + 0.2 * (i + 1) as f64).min(0.86) } else { 0.2 + 0.17 * q as f64 };
                    let fs = self.fit(&t, f, w * wm, h * 0.8 / m as f64);
                    let mut u = self.u(&t, f, fs, w / 2.0, spread(i, m, 0.14, 0.72), a);
                    u.accent = if kind == 12 { i == m - 1 } else { i == big };
                    v.push(u);
                }
            }
            13 => {
                let first = self.wd[0].0.clone();
                let mut it = first.chars();
                let c = it.next().unwrap().to_string();
                let rest = it.as_str().to_string();
                let fs = (h * 0.7).min(self.fit(&c, Serif, w * 0.3, h * 0.7));
                let mut u = self.u(&c, Serif, fs, w * 0.2, h / 2.0, a0);
                u.accent = true;
                v.push(u);
                if rest.is_empty() {
                    self.wd.remove(0);
                } else {
                    self.wd[0].0 = rest;
                }
                if !self.wd.is_empty() {
                    v.append(&mut self.stack((w * 0.36, h * 0.14, w * 0.58, h * 0.72), false));
                }
            }
            14 => {
                let f = self.r.of(&[Black, Impact]);
                let g = self.groups(6);
                let m = g.len();
                for (i, r) in g.into_iter().enumerate() {
                    let a = self.wd[r.start].1;
                    let t = self.join(r);
                    let mut fs = h * (0.06 + 0.13 * i as f64 / (m as f64 - 1.0).max(1.0));
                    let ww = self.wide(&t, f, fs);
                    if ww > w * 0.88 {
                        fs *= w * 0.88 / ww;
                    }
                    let ww = ww.min(w * 0.88);
                    let mut u = self.u(&t, f, fs, w * 0.94 - ww / 2.0, spread(i, m, 0.12, 0.76), a);
                    u.accent = i == m - 1;
                    v.push(u);
                }
            }
            15 => {
                let f = self.r.of(&[Black, Cond, Serif]);
                let (fs, l) = self.row(f, h * 0.2, 0.86);
                for (i, x) in l {
                    let (t, a) = self.wd[i].clone();
                    let q = i as f64 * 0.9;
                    let mut u = self.u(&t, f, fs, x, h / 2.0 + q.sin() * fs * 0.6, a);
                    u.rot = q.cos() * 9.0;
                    u.accent = i == n - 1;
                    v.push(u);
                }
            }
            16 | 22 => {
                let f = self.r.of(&[Impact, Black]);
                let (p, q) = (self.wd[0].clone(), self.wd[n - 1].clone());
                let (mw, mh) = if kind == 16 { (0.9, 0.3) } else { (0.3, 0.5) };
                let (f1, f2) = (self.fit(&p.0, f, w * mw, h * mh), self.fit(&q.0, f, w * mw, h * mh));
                let (w1, w2) = (self.wide(&p.0, f, f1), self.wide(&q.0, f, f2));
                let ((x1, y1), (x2, y2)) = if kind == 16 {
                    ((w / 2.0, h * 0.24), (w / 2.0, h * 0.76))
                } else {
                    ((w * 0.05 + w1 / 2.0, h / 2.0), (w * 0.95 - w2 / 2.0, h / 2.0))
                };
                v.push(self.u(&p.0, f, f1, x1, y1, p.1));
                if n > 2 {
                    let a = self.wd[1].1;
                    let t = self.join(1..n - 1);
                    let fs = (h * 0.05).min(self.fit(&t, Mono, w * if kind == 16 { 0.8 } else { 0.34 }, h * 0.06));
                    v.push(self.u(&t, Mono, fs, w / 2.0, h / 2.0, a));
                }
                let mut u = self.u(&q.0, f, f2, x2, y2, q.1);
                u.accent = true;
                v.push(u);
            }
            17 => {
                let f = self.r.of(&[Black, Cond, Impact]);
                let t = self.join(0..n);
                let fs = self.fit(&t, f, w * 0.82, h * 0.2);
                for e in [2.0, 1.0, 0.0] {
                    let mut u = self.u(&t, f, fs * (1.0 - 0.2 * e), w / 2.0, h / 2.0 + if e > 0.0 { -e * fs * 0.8 } else { fs * 0.1 }, a0);
                    if e > 0.0 {
                        u.outline = true;
                        u.alpha = 0.58 - 0.18 * e;
                    } else {
                        u.accent = true;
                    }
                    v.push(u);
                }
            }
            18 => {
                for (q, x, y) in [("\u{201C}", 0.13, 0.42), ("\u{201D}", 0.87, 0.82)] {
                    let mut u = self.u(q, Serif, h * 0.9, w * x, h * y, a0);
                    u.outline = true;
                    u.deco = true;
                    u.alpha = 0.3;
                    v.push(u);
                }
                v.append(&mut self.stack((w * 0.18, h * 0.2, w * 0.64, h * 0.6), false));
            }
            19 => {
                let t = self.join(0..n);
                let fs = self.fit(&t, Mono, w * 0.76, h * 0.08);
                let ww = self.wide(&t, Mono, fs);
                v.push(self.u(&t, Mono, fs, w * 0.1 + ww / 2.0, h / 2.0, a0));
                let a = self.wd[n - 1].1;
                let mut u = self.u("\u{2588}", Mono, fs * 1.1, w * 0.1 + ww + fs * 1.2, h / 2.0, a);
                u.accent = true;
                v.push(u);
            }
            20 => {
                let f = self.r.of(&[Cond, Impact]);
                let half = n.div_ceil(2);
                for c in 0..2 {
                    let r = if c == 0 { 0..half } else { half..n };
                    let m = r.len();
                    for (i, k) in r.enumerate() {
                        let (t, a) = self.wd[k].clone();
                        let fs = self.fit(&t, f, w * 0.4, h * 0.8 / m as f64).min(h * 0.2);
                        let mut u = self.u(&t, f, fs, w * if c == 0 { 0.27 } else { 0.73 }, spread(i, m, 0.15, 0.7), a);
                        u.accent = c == 1 && i == m - 1;
                        v.push(u);
                    }
                }
            }
            21 => {
                v = self.stack((w * 0.06, h * 0.08, w * 0.88, h * 0.84), true);
                for (i, u) in v.iter_mut().enumerate() {
                    u.rot = if i % 2 == 0 { -4.5 } else { 4.5 };
                }
            }
            24 => {
                let f = self.r.of(&[Black, Impact]);
                let t = self.wd[0].0.clone();
                let fs = self.fit(&t, f, w * 0.4, h * 0.3);
                let mut u = self.u(&t, f, fs, w / 2.0, h / 2.0, a0);
                u.accent = true;
                v.push(u);
                for i in 1..n {
                    let (t, a) = self.wd[i].clone();
                    let q = -PI / 2.0 + (i - 1) as f64 * TAU / (n - 1) as f64;
                    let fs = self.fit(&t, Cond, w * 0.18, h * 0.07);
                    v.push(self.u(&t, Cond, fs, w / 2.0 + q.cos() * w * 0.34, h / 2.0 + q.sin() * h * 0.36, a));
                }
            }
            26 | 27 => {
                let flow = kind == 27;
                let mut rows: Vec<Vec<(usize, Font, f64, f64)>> = vec![vec![]];
                let mut rw = 0.0;
                for i in 0..n {
                    let t = self.wd[i].0.clone();
                    let f = if flow { Black } else { self.r.of(&[Black, Impact, Cond, Serif, Mono]) };
                    let fs = h * if flow { 0.05 + 0.025 * t.chars().count().min(8) as f64 } else { 0.07 + 0.09 * self.r.f() };
                    let ww = self.wide(&t, f, fs) + fs * 0.3;
                    if !rows.last().unwrap().is_empty() && rw + ww > w * 0.86 {
                        rows.push(vec![]);
                        rw = 0.0;
                    }
                    rows.last_mut().unwrap().push((i, f, fs, ww));
                    rw += ww;
                }
                let rh = (h * 0.8 / rows.len().max(2) as f64).min(h * 0.2);
                let mut y = h / 2.0 - rh * (rows.len() - 1) as f64 / 2.0;
                for r in rows {
                    let mut x = (w - r.iter().map(|q| q.3).sum::<f64>()) / 2.0;
                    for (i, f, fs, ww) in r {
                        let s = fs.min(rh * 1.05);
                        let (t, a) = self.wd[i].clone();
                        let mut u = self.u(&t, f, s, x + (ww - s * 0.3) / 2.0, y, a);
                        u.accent = i == n - 1;
                        if !flow {
                            u.rot = (self.r.f() - 0.5) * 12.0;
                        }
                        v.push(u);
                        x += ww;
                    }
                    y += rh;
                }
            }
            _ => {
                let mirror = kind == 8;
                let f = self.r.of(&[Serif, Black, Cond]);
                let (fs, l) = self.row(f, h * if n <= 3 { 0.3 } else { 0.2 }, 0.84);
                let y = h * if mirror { 0.42 } else { 0.5 };
                for (i, x) in l {
                    let (t, a) = self.wd[i].clone();
                    let mut u = self.u(&t, f, fs, x, y, a);
                    u.accent = i == n - 1 && n > 1;
                    let mut m = u.clone();
                    v.push(u);
                    if mirror {
                        m.y += m.h * 0.92;
                        m.flip = true;
                        m.alpha = 0.2;
                        m.accent = false;
                        v.push(m);
                    }
                }
            }
        }
        v
    }
}

const IVORY: Col = Col::hex(0xF6F1E8);
fn back(t: f64) -> f64 {
    let u = t - 1.0;
    1.0 + 2.70158 * u.powi(3) + 1.70158 * u * u
}
fn enter(tr: usize, k: usize, u: &Unit, t: f64, w: f64, h: f64) -> (f64, f64, f64, f64, f64, f64) {
    let t = t.clamp(0.0, 1.0);
    let e = 1.0 - (1.0 - t).powi(3);
    let i = 1.0 - e;
    let s = if k % 2 == 0 { -1.0 } else { 1.0 };
    let (mut dx, mut dy, mut rot, mut sx, mut sy, mut a) = (0.0, 0.0, 0.0, 1.0, 1.0, (t * 3.5).min(1.0));
    let quick = (t * 6.0).min(1.0);
    match tr {
        0 => dx = s * w * 0.7 * i,
        1 => {
            dy = -(u.y + u.h) * (1.0 - bounce(t));
            a = quick;
        }
        2 => {
            sx = 1.0 + 2.2 * i;
            sy = sx;
        }
        3 => {
            rot = s * 160.0 * i;
            sx = 1.0 - 0.85 * i;
            sy = sx;
        }
        4 => {
            sx = 0.3 + 0.7 * back(t);
            sy = sx;
        }
        5 => dy = h * 0.06 * i,
        6 => {
            dy = h * 0.03 * i;
            sx = 1.04 - 0.04 * e;
            sy = sx;
        }
        7 => {
            dx = s * w * 0.25 * i;
            sx = 1.0 + 2.2 * i;
            sy = 1.0 - 0.65 * i;
        }
        9 => {
            sx = 0.04 + 0.96 * e;
            a = quick;
        }
        10 => {
            sy = e.max(0.03);
            dy = -u.h * 0.2 * i;
        }
        11 => {
            rot = -70.0 * i;
            sx = 0.4 + 0.6 * e;
        }
        12 => {
            sx = 1.0 + 2.8 * i;
            sy = 1.0 - 0.8 * i;
        }
        13 => {
            sy = 0.05 + 0.95 * back(t);
            sx = 1.0 + 0.4 * i;
        }
        14 => {
            let q = (t * 14.0).sin() * (1.0 - t).powi(2);
            sx = 1.0 + 0.5 * q;
            sy = 1.0 - 0.4 * q;
        }
        15 => {
            dx = s * w * 0.3 * i;
            rot = s * 18.0 * i;
        }
        16 => {
            sx = 0.1 + 0.9 * e;
            sy = sx;
        }
        _ => {
            let m = w.max(h) * 0.8 * i;
            dx = u.ang.cos() * m;
            dy = u.ang.sin() * m;
            rot = (u.ang - PI) * 25.0 * i;
            sx = 0.6 + 0.4 * e;
            sy = sx;
        }
    }
    (dx, dy, rot, sx, sy, a)
}
fn put(cv: &mut Cv, u: &Unit, k: usize, tr: usize, t: f64, alpha: f64, accent: bool, dy2: f64, sc: f64, ac: Col, w: f64, h: f64) {
    let (dx, dy, rot, sx, sy, a) = enter(tr, k, u, t, w, h);
    let a = (a * alpha * u.alpha).min(1.0);
    if a <= 0.01 {
        return;
    }
    let s = cv.g.shape(u.f, &u.t);
    let z = u.fs / 100.0;
    cv.fade(a);
    cv.push(
        Mat::mv(-s.w / 2.0, s.drop)
            .then(Mat::sc(z * sx * sc, z * sc * if u.flip { -sy } else { sy }))
            .then(Mat::rot(u.rot + rot))
            .then(Mat::mv(u.x + dx, u.y + dy + dy2)),
    );
    if u.deco || u.outline {
        cv.halo(&s, 2.8f64.max(1.5 / z), IVORY);
    } else {
        cv.push(Mat::mv(0.0, 4.0));
        cv.shape(&s, Col::BLACK.a(0.47));
        cv.pop();
        if u.accent || accent {
            cv.halo(&s, 10.0, ac.a(0.275));
            cv.shape(&s, ac.mix(Col::WHITE, 0.35));
        } else {
            cv.shape(&s, IVORY);
        }
    }
    cv.pop();
    cv.unfade();
}
fn letters_of(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect()
}
fn shift(c: Col, deg: f64, sat: f64) -> Col {
    let (r, g, b) = (c.r as f64, c.g as f64, c.b as f64);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let mut h = if d > 1e-6 {
        if mx == r {
            (g - b) / d % 6.0
        } else if mx == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        }
    } else {
        0.0
    };
    h = (h * 60.0 + deg).rem_euclid(360.0);
    let s = if mx <= 0.0 { 0.0 } else { (d / mx * sat).clamp(0.0, 1.0) };
    let k = mx * s;
    let x = k * (1.0 - (h / 60.0 % 2.0 - 1.0).abs());
    let m = mx - k;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (k, x, 0.0),
        1 => (x, k, 0.0),
        2 => (0.0, k, x),
        3 => (0.0, x, k),
        4 => (x, 0.0, k),
        _ => (k, 0.0, x),
    };
    Col { r: (r + m) as f32, g: (g + m) as f32, b: (b + m) as f32, a: 1.0 }
}
/// Text cut short so that it fits.
pub fn trimmed(g: &Gfx, f: Font, s: &str, size: f64, max: f64) -> String {
    if g.shape(f, s).w * size / 100.0 <= max {
        return s.into();
    }
    let mut c: Vec<char> = s.chars().collect();
    while c.len() > 1 {
        c.pop();
        let t: String = c.iter().collect::<String>().trim_end().to_string() + "\u{2026}";
        if g.shape(f, &t).w * size / 100.0 <= max {
            return t;
        }
    }
    s.into()
}

struct Cfg {
    react: f64,
    cam: f64,
    chaos: f64,
    flash: bool,
}
pub struct Poster {
    only: bool,
    song: u64,
    size: (f64, f64),
    comps: HashMap<usize, Comp>,
    stream: Vec<(Unit, usize)>,
    verse: Vec<usize>,
    blocks: Vec<usize>,
    chorus: HashSet<String>,
    scene: usize,
    light: [f64; 4],
    burst: f64,
    dip: f64,
    avg: f64,
    kick: f64,
    drop: f64,
    line: (Option<usize>, f64, bool, bool),
    ac: Col,
}
impl Poster {
    /// `only`: just the backdrop, the card and the idle looks, for another style's words.
    pub fn new(only: bool) -> Poster {
        Poster {
            only,
            song: 0,
            size: (0.0, 0.0),
            comps: HashMap::new(),
            stream: vec![],
            verse: vec![],
            blocks: vec![],
            chorus: HashSet::new(),
            scene: 9,
            light: [1.0, 1.0, 0.0, 1.0],
            burst: -9.0,
            dip: -9.0,
            avg: 0.0,
            kick: -9.0,
            drop: -9.0,
            line: (None, -9.0, false, false),
            ac: Col::WHITE,
        }
    }
    fn cfg(x: &Cx) -> Cfg {
        let s = &x.ex.set;
        let c = |r: i32, k: i32, w: i32, flash: bool| Cfg { react: r as f64 / 100.0, cam: k as f64 / 100.0, chaos: w as f64 / 100.0, flash };
        match s.int("PosterPreset", 0) {
            1 => c(15, 15, 0, false),
            2 => c(30, 30, 10, false),
            3 => c(60, 50, 35, true),
            4 => c(85, 75, 55, true),
            5 => c(100, 100, 100, true),
            _ => {
                c(s.int("PosterReact", 60) as i32, s.int("PosterCamAmount", 50) as i32, s.int("PosterChaos", 35) as i32, s.on("PosterFlashes", true))
            }
        }
    }
    /// Works out the song's parts: its verses, what repeats (the chorus), what leads up to it, and the bridge.
    fn learn(&mut self, s: &Song) {
        let l = &s.lines;
        self.verse.clear();
        let mut v = 0;
        for i in 0..l.len() {
            if i > 0 && l[i].a - l[i - 1].b > 2500.0 {
                v += 1;
            }
            self.verse.push(v);
        }
        let t: Vec<String> = l.iter().map(|l| letters_of(&l.text())).collect();
        let mut n: HashMap<&str, (i32, HashSet<usize>)> = HashMap::new();
        for (i, t) in t.iter().enumerate() {
            let e = n.entry(t).or_default();
            e.0 += 1;
            e.1.insert(self.verse[i]);
        }
        self.chorus = n.iter().filter(|(k, v)| k.chars().count() >= 6 && v.0 >= 2).map(|(k, _)| k.to_string()).collect();
        let nb = v + 1;
        let has: Vec<Vec<usize>> = (0..nb).map(|b| (0..l.len()).filter(|i| self.verse[*i] == b).collect()).collect();
        let mut k = vec![0; nb];
        for b in 0..nb {
            let r = has[b].iter().filter(|i| t[**i].chars().count() >= 4 && n[t[**i].as_str()].1.len() > 1).count();
            if !has[b].is_empty() && r * 2 >= has[b].len() {
                k[b] = 2;
            }
        }
        for b in 0..nb {
            if k[b] == 0 {
                if b + 1 < nb && k[b + 1] == 2 && has[b].len() <= 4 {
                    k[b] = 1;
                } else if k[..b].contains(&2) && b >= nb / 2 && has[b].len() <= 6 {
                    k[b] = 3;
                }
            }
        }
        self.blocks = k;
    }
    fn comp(&mut self, g: &Gfx, x: &Cx, i: usize, chaos: f64) {
        if self.comps.contains_key(&i) {
            return;
        }
        if self.comps.len() > 40 {
            self.comps.clear();
        }
        let l = &x.song.lines[i];
        let s = &x.ex.set;
        let text = l.text();
        let seed = hash_of(&text, i) as usize;
        let n = l.words.len();
        let lock = s.int("PosterEntrance", 0);
        let mut trans = (seed >> 9) % 17;
        let opts: &[usize] = if n <= 2 {
            &[1, 2, 5, 6, 8]
        } else if n <= 5 {
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
        } else {
            &[0, 9, 3, 7, 4, 5]
        };
        let mut kind = opts[(seed >> 3) % opts.len()];
        if (((seed >> 11) % 100) as f64) < chaos * 100.0 {
            kind = 10 + (seed >> 4) % 18;
        }
        if s.on("PosterChoreo", true) && self.chorus.contains(&letters_of(&text)) {
            kind = [1, 2, 5, 4, 17][(seed >> 6) % 5];
            trans = [2, 3, 7, 0, 4][(seed >> 8) % 5];
        }
        let want = s.int("PosterLayout", 0);
        if (1..=28).contains(&want) {
            kind = [0, 9, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27][want as usize - 1];
        }
        if (1..=17).contains(&lock) {
            trans = lock as usize - 1;
        }
        if (n < 3 && matches!(kind, 12 | 16 | 22..=25)) || (n < 2 && matches!(kind, 10 | 14 | 20 | 21)) {
            kind = 1;
        }
        let u = Set { g, w: x.w, h: x.h, wd: l.words.iter().map(|w| (w.t.clone(), w.a)).collect(), r: Dice(seed as u64 + 1) }.make(kind);
        self.comps.insert(i, Comp { u, trans, a: l.a, b: l.b, tilt: ((seed >> 5) % 5) as f64 * 0.35 - 0.7 });
    }
    fn draw_comp(&self, cv: &mut Cv, x: &Cx, i: usize, exit: f64, fade: f64, still: bool) {
        let Some(c) = self.comps.get(&i) else { return };
        let dur = match c.trans {
            1 => 560.0,
            14 => 760.0,
            _ => 420.0,
        };
        for (k, u) in c.u.iter().enumerate() {
            let (t, a, dy, s) = if exit >= 0.0 {
                (1.0, fade * (1.0 - exit), -x.h * 0.04 * exit, 1.0 - 0.04 * exit)
            } else if still {
                (1.0, fade, 0.0, 1.0)
            } else if x.p >= u.a {
                ((x.p - u.a) / dur, fade, 0.0, 1.0)
            } else {
                continue;
            };
            put(cv, u, k, c.trans, t, a, false, dy, s, self.ac, x.w, x.h);
        }
    }
    fn zoom(cv: &mut Cv, x: &Cx, z: f64, rot: f64) {
        cv.push(Mat::mv(-x.w / 2.0, -x.h / 2.0).then(Mat::rot(rot)).then(Mat::sc(z, z)).then(Mat::mv(x.w / 2.0, x.h / 2.0)));
    }
    fn body(&mut self, cv: &mut Cv, x: &Cx, ci: usize, c: &Cfg) {
        let (w, h) = (x.w, x.h);
        let cam = x.ex.set.int("PosterCamera", 0);
        let v = self.verse[ci];
        let mode = if cam != 0 {
            cam
        } else if c.cam < 0.08 {
            4
        } else if c.cam < 0.3 {
            3
        } else if c.cam > 0.4 && (if c.cam > 0.85 { v % 2 == 1 } else { v % 3 == 2 }) {
            2
        } else {
            1
        };
        let bass = x.ex.level.bass.clamp(0.0, 1.0);
        if mode == 2 {
            // the words one after another along a path that turns, climbs and drops
            if self.stream.is_empty() {
                let (mut px, mut py) = (0.0, 0.0);
                for (i, l) in x.song.lines.iter().enumerate() {
                    let seed = hash_of(&l.text(), i);
                    let mut s = Set { g: cv.g, w, h, wd: vec![], r: Dice(seed as u64) };
                    let ph = (seed >> 7) % 6;
                    let (dx, dy, rot) = match ph {
                        1 => (0.0, 1.0, 0.0),
                        2 => (0.82, 0.57, 20.0),
                        5 => (0.82, -0.57, -20.0),
                        _ => (1.0f64, 0.0f64, 0.0),
                    };
                    let f = s.r.of(&[Black, Cond, Impact, Serif]);
                    let mut sz = h * 0.17;
                    let n = l.words.len();
                    for (j, q) in l.words.iter().enumerate() {
                        sz = h * 0.17 * (0.62 + 0.5 * (q.t.chars().count() as f64 / 7.0).min(1.0));
                        if ph == 4 {
                            sz *= 0.7 + 0.9 * j as f64 / (n as f64 - 1.0).max(1.0);
                        }
                        let wob = if ph == 3 { (j as f64 * 1.1).sin() * sz * 0.5 } else { 0.0 };
                        let adv = dx.abs() * s.wide(&q.t, f, sz) + dy.abs() * tall(f) * sz / 100.0 * 0.85;
                        let mut u = s.u(&q.t, f, sz, px + dx * adv / 2.0, py + dy * adv / 2.0 + wob, q.a);
                        u.rot = rot;
                        self.stream.push((u, i));
                        px += dx * (adv + sz * 0.18);
                        py += dy * (adv + sz * 0.18);
                    }
                    px += dx * sz * 0.9;
                    py += dy * sz * 0.9;
                }
            }
            let Some(k) = self.stream.partition_point(|u| u.0.a <= x.p).checked_sub(1) else { return };
            let (cur, prev) = (&self.stream[k].0, &self.stream[k.saturating_sub(1)].0);
            let e = sm((x.p - cur.a) / 450.0);
            let (cx, cy) = (lerp(prev.x, cur.x, e), lerp(prev.y, cur.y, e));
            Self::zoom(cv, x, 1.0 + 0.05 * (1.0 - e) + 0.008 * bass, 0.0);
            cv.push(Mat::mv(w / 2.0 - cx, h / 2.0 - cy));
            let lock = x.ex.set.int("PosterEntrance", 0);
            for i in k.saturating_sub(16)..=k {
                let (u, l) = &self.stream[i];
                if (u.x - cx).abs() > w * 1.3 || (u.y - cy).abs() > h * 1.3 {
                    continue;
                }
                let a = if i == k { 1.0 } else { (if *l == self.stream[k].1 { 0.8 } else { 0.5 }) * (1.0 - (k - i) as f64 / 18.0) };
                put(
                    cv,
                    u,
                    i,
                    if (1..=9).contains(&lock) { lock as usize - 1 } else { (hash_of("s", *l) >> 9) as usize % 9 },
                    if i == k { (x.p - u.a) / 420.0 } else { 1.0 },
                    a,
                    i == k,
                    0.0,
                    1.0,
                    self.ac,
                    w,
                    h,
                );
            }
            cv.pop();
            cv.pop();
        } else if mode == 1 {
            // the lines hang on one big canvas, the camera travels from one to the next
            for i in ci.saturating_sub(2)..=ci {
                self.comp(cv.g, x, i, c.chaos);
            }
            let pos = |i: usize| ((i as f64 * 1.9).sin() * w * 0.55, i as f64 * h + (i as f64 * 2.7).cos() * h * 0.08);
            let e = sm((x.p - self.comps[&ci].a) / 700.0);
            let (a, b) = (pos(ci.saturating_sub(1)), pos(ci));
            let (cx, cy) = (lerp(a.0, b.0, e), lerp(a.1, b.1, e));
            Self::zoom(cv, x, 1.0 - 0.16 * (PI * e).sin() + 0.008 * bass, 0.0);
            for i in ci.saturating_sub(2)..=ci {
                let q = pos(i);
                if (q.0 - cx).abs() > w * 1.6 || (q.1 - cy).abs() > h * 1.6 {
                    continue;
                }
                cv.push(Mat::mv(q.0 - cx, q.1 - cy));
                if i == ci {
                    self.draw_comp(cv, x, i, -1.0, 1.0, false);
                } else {
                    self.draw_comp(cv, x, i, -1.0, if i + 1 == ci { 0.3 } else { 0.16 }, true);
                }
                cv.pop();
            }
            cv.pop();
        } else {
            for i in ci.saturating_sub(1)..=ci {
                self.comp(cv.g, x, i, c.chaos);
            }
            let (a, b, tilt) = {
                let q = &self.comps[&ci];
                (q.a, q.b, q.tilt)
            };
            let since = x.p - a;
            let e = if mode == 3 { eoc(since / 700.0) } else { 1.0 };
            Self::zoom(cv, x, if mode == 3 { 1.0 + 0.045 * (1.0 - e) + 0.008 * bass } else { 1.0 }, if mode == 3 { tilt * (1.0 - e) } else { 0.0 });
            if ci > 0 && since < 450.0 {
                self.draw_comp(cv, x, ci - 1, since / 450.0, 1.0, false);
            }
            self.draw_comp(cv, x, ci, -1.0, 1.0 - ((x.p - b - 1600.0) / 500.0).clamp(0.0, 1.0), false);
            cv.pop();
        }
    }
    fn idle(&self, cv: &mut Cv, x: &Cx, idle: f64, ci: usize, bass: f64, react: f64) {
        let (w, h, s) = (x.w, x.h, &x.ex.set);
        let mut look = s.int("PosterIdle", 0);
        if look == 5 {
            return;
        }
        if x.title.is_empty() || look == 4 {
            if s.on("PosterClock", true) {
                self.clock(cv, x, idle, bass);
            }
            return;
        }
        if look == 0 {
            look = 1 + (ci as i64 + 3) * 2654435761 % 3;
        }
        let q = Set { g: cv.g, w, h, wd: vec![], r: Dice(1) };
        let br = 1.0 + 0.012 * bass * (react / 0.6);
        cv.fade(idle);
        let mut text = |cv: &mut Cv, t: &str, f: Font, fs: f64, x: f64, y: f64, sc: f64, rot: f64, how: u8, c: Col| {
            let sh = cv.g.shape(f, &prep(t, f));
            cv.push(Mat::mv(-sh.w / 2.0, sh.drop).then(Mat::sc(fs / 100.0 * sc, fs / 100.0 * sc)).then(Mat::rot(rot)).then(Mat::mv(x, y)));
            if how == 0 {
                cv.shape(&sh, c);
            } else {
                cv.halo(&sh, 12.0, self.ac.a(0.16 + 0.1 * bass));
                cv.shape(&sh, c.a(0.07));
                cv.halo(&sh, 2.0f64.max(140.0 / fs), c.a(0.7));
            }
            cv.pop();
            sh.w * fs / 100.0
        };
        if look == 1 {
            let fs = q.fit(x.title, Serif, w * 0.5, h * 0.16).max(h * 0.05).min(q.fit(x.title, Serif, w * 0.9, h));
            let hh = fs * 1.136;
            text(cv, x.title, Serif, fs, w / 2.0, h * 0.48, br, -1.5, 1, IVORY);
            if !x.artist.is_empty() {
                let a = (h * 0.03).min(q.fit(x.artist, Mono, w * 0.9, h));
                text(cv, x.artist, Mono, a, w / 2.0, h * 0.48 + hh / 2.0 + h * 0.025 + a * 0.585, 1.0, 0.0, 0, IVORY.a(0.6));
            }
        } else if look == 2 {
            let v: Vec<&str> = x.title.split_whitespace().collect();
            let n = v.len().div_ceil(2).clamp(1, 3);
            let l: Vec<String> = v.chunks(v.len().div_ceil(n)).map(|c| c.join(" ")).collect();
            let lh = (h * 0.26).min(h * 0.78 / l.len() as f64);
            let fs: Vec<f64> = l.iter().map(|t| q.fit(t, Cond, w * 0.84, lh)).collect();
            let mut y = (h - fs.iter().map(|f| f * 1.2 * 0.92).sum::<f64>()) / 2.0 - if x.artist.is_empty() { 0.0 } else { h * 0.03 };
            let sc = (0.94 + 0.06 * idle) * br;
            for (i, t) in l.iter().enumerate() {
                let hh = fs[i] * 1.2;
                text(cv, t, Cond, fs[i], w / 2.0, y + hh / 2.0 + h * 0.008, sc, 0.0, 0, Col::BLACK.a(0.47));
                text(cv, t, Cond, fs[i], w / 2.0, y + hh / 2.0, sc, 0.0, 0, if i == l.len() - 1 && l.len() > 1 { self.ac } else { IVORY });
                y += hh * 0.92;
            }
            if !x.artist.is_empty() {
                text(cv, x.artist, Mono, h * 0.03, w / 2.0, y + h * 0.038, 1.0, 0.0, 0, IVORY.a(0.65));
            }
        } else {
            let fs = q.fit(x.title, Black, w * 0.74, h * 0.2);
            let hh = fs * 1.33;
            let (ww, y) = (q.wide(x.title, Black, fs), h * 0.46 - hh / 2.0);
            cv.rect(w * 0.08, y - h * 0.04, w * 0.07, (h * 0.007).max(3.0), self.ac);
            text(cv, x.title, Black, fs, w * 0.08 + ww / 2.0, h * 0.466, 1.0, 0.0, 0, Col::BLACK.a(0.47));
            text(cv, x.title, Black, fs, w * 0.08 + ww * br / 2.0, h * 0.46, br, 0.0, 0, IVORY);
            if !x.artist.is_empty() {
                let a = h * 0.028;
                let aw = q.wide(x.artist, Mono, a);
                text(cv, x.artist, Mono, a, w * 0.08 + aw / 2.0, y + hh + h * 0.036, 1.0, 0.0, 0, self.ac);
            }
        }
        cv.unfade();
    }
    fn clock(&self, cv: &mut Cv, x: &Cx, idle: f64, bass: f64) {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let day = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][t.wDayOfWeek as usize % 7];
        let date = format!(
            "{} {}",
            t.wDay,
            ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
                [(t.wMonth as usize + 11) % 12]
        );
        let (w, h) = (x.w, x.h);
        let tm = &x.clock.0;
        let q = Set { g: cv.g, w, h, wd: vec![], r: Dice(1) };
        let br = 1.0 + 0.01 * bass;
        cv.fade(idle * 0.92);
        let put = |cv: &mut Cv, t: &str, f: Font, fs: f64, x: f64, y: f64, c: Col, line: bool| {
            let sh = cv.g.shape(f, &prep(t, f));
            cv.push(Mat::new(fs / 100.0, 0.0, 0.0, fs / 100.0, x - sh.w * fs / 200.0, y + sh.drop * fs / 100.0));
            if line {
                cv.halo(&sh, 2.0, c);
            } else {
                cv.shape(&sh, c);
            }
            cv.pop();
        };
        match (t.wHour + t.wMinute / 15) % 3 {
            0 => {
                let fs = q.fit(tm, Cond, w * 0.7, h * 0.34);
                let (a, b, c) = (h * 0.055 * 1.136, fs * 1.2, h * 0.028 * 1.17);
                let y = (h - a - b - c - h * 0.05) / 2.0;
                put(cv, day, Serif, h * 0.055, w / 2.0, y + a / 2.0, self.ac, false);
                put(cv, tm, Cond, fs * br, w / 2.0, y + a + h * 0.01 + b / 2.0, IVORY, false);
                put(cv, &date, Mono, h * 0.028, w / 2.0, y + a + b + h * 0.03 + c / 2.0, IVORY.a(0.6), false);
            }
            1 => {
                let fs = q.fit(tm, Black, w * 0.6, h * 0.3);
                let hh = fs * 1.33;
                let y = (h - hh) / 2.0 - h * 0.02;
                let ww = q.wide(tm, Black, fs);
                put(cv, tm, Black, fs * br, w * 0.08 + ww / 2.0, y + hh / 2.0, IVORY, false);
                let dw = q.wide(day, Serif, h * 0.05);
                put(cv, day, Serif, h * 0.05, w * 0.085 + dw / 2.0, y + hh + h * 0.04, self.ac, false);
                let nw = q.wide(&date, Mono, h * 0.026);
                put(cv, &date, Mono, h * 0.026, w * 0.085 + dw + h * 0.03 + nw / 2.0, y + hh + h * 0.04, IVORY.a(0.6), false);
            }
            _ => {
                let (a, b) = tm.split_once(':').unwrap_or((tm, ""));
                let fs = q.fit(a, Impact, w * 0.5, h * 0.34).min(q.fit("88", Impact, w * 0.5, h * 0.34));
                let hh = fs * 1.22;
                let y = (h - hh * 1.9) / 2.0 - h * 0.02;
                put(cv, a, Impact, fs * br, w / 2.0, y + hh / 2.0, IVORY, false);
                put(cv, b, Impact, fs * br, w / 2.0, y + hh * 1.4, IVORY, true);
                put(cv, &format!("{day} {date}"), Mono, h * 0.026, w / 2.0, y + hh * 1.9 + h * 0.025, self.ac, false);
            }
        }
        cv.unfade();
    }
    fn backdrop(&self, cv: &mut Cv, x: &Cx, bass: f64) {
        let (w, h) = (x.w, x.h);
        cv.rect(0.0, 0.0, w, h, Col::hex(0x040305).a((x.ex.set.num("PosterDim", 55.0) / 100.0).clamp(0.0, 0.96)));
        cv.pool(w * 0.32, h * 0.5, w * 0.55, h * 0.85, self.ac, ((34.0 + 26.0 * bass) / 255.0).min(0.25));
        if !x.title.is_empty() {
            let s = cv.g.shape(Cond, &format!("{} \u{2014} {}     ", x.title, x.artist).to_uppercase());
            let k = h * 0.27 / 100.0;
            let step = (s.w * k + h * 0.12).max(10.0);
            let mut at = -(x.now * 46.0 % step);
            while at < w {
                cv.push(Mat::new(k, 0.0, 0.0, k, at, h * 0.74 + h * 0.27 * 0.95));
                cv.halo(&s, (h * 0.0016).max(1.2) / k, Col::WHITE.a(0.1));
                cv.pop();
                at += step;
            }
        }
    }
    fn card(&self, cv: &mut Cv, x: &Cx) {
        if x.title.is_empty() {
            return;
        }
        let (w, h) = (x.w, x.h);
        let cs = (h * 0.052 * x.ex.set.num("PosterInfoSize", 100.0) / 100.0).clamp(30.0, 140.0);
        let (px, y) = (w * 0.032, h - h * 0.036 - cs);
        if let Some(b) = x.cover {
            cv.image_round(b, px, y, cs, cs, 7.0, 1.0);
        } else {
            cv.rrect(px, y, cs, cs, 7.0, Col::WHITE.a(0.235));
        }
        let t = trimmed(cv.g, Font::Semi, x.title, cs * 0.29, w * 0.3);
        cv.text(Font::Semi, &t, px + cs + 14.0, y + cs * 0.39, cs * 0.29, Col::WHITE);
        let t = trimmed(cv.g, Font::Ui, x.artist, cs * 0.23, w * 0.3);
        cv.text(Font::Ui, &t, px + cs + 14.0, y + cs * 0.80, cs * 0.23, Col::WHITE.a(0.59));
    }
}
impl Show for Poster {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        static RX: OnceLock<(Regex, Regex)> = OnceLock::new();
        let rx = RX.get_or_init(|| {
            (
                Regex::new(r"(?i)\b(shake|shaking|tremble|shiver|scared|nervous|rage|angry|fire|burn|burning|crazy|insane|wild|crime|danger)\b")
                    .unwrap(),
                Regex::new(r"(?i)\b(explode|exploding|boom|bang|blow|blowing|burst|blast|bomb|pop|down|hit|crash|thunder|loud)\b").unwrap(),
            )
        });
        let (w, h) = (x.w, x.h);
        if self.song != x.song.id {
            self.song = x.song.id;
            self.comps.clear();
            self.stream.clear();
            self.learn(x.song);
            self.line.0 = None;
        }
        if self.size != (w, h) {
            self.size = (w, h);
            self.comps.clear();
            self.stream.clear();
        }
        let l = &x.song.lines;
        let c = Self::cfg(x);
        let set = &x.ex.set;
        let ci = x.song.line_at(x.p);
        let (now, dt) = (x.now, x.dt);
        let mut idle = match ci {
            None => l.first().map_or(1.0, |l| ((l.a - x.p - 200.0) / 700.0).clamp(0.0, 1.0)),
            Some(i) => {
                ((x.p - l[i].b - if self.only { 2900.0 } else { 1900.0 }) / 800.0).clamp(0.0, 1.0)
                    * l.get(i + 1).map_or(1.0, |n| ((n.a - x.p - 300.0) / 700.0).clamp(0.0, 1.0))
            }
        };
        idle = sm(idle);
        let bass = x.ex.level.bass.clamp(0.0, 1.0);
        if self.avg <= 0.0 {
            self.avg = bass;
        }
        self.avg += (bass - self.avg) * (dt * 1.6).min(1.0);
        let scenes = set.on("PosterScenes", true);
        let sc = if scenes { ci.and_then(|i| self.blocks.get(self.verse[i])).copied().unwrap_or(0) } else { 0 };
        if sc != self.scene {
            if self.scene < 9 && scenes {
                if sc == 2 {
                    self.burst = now;
                } else if sc == 3 {
                    self.dip = now;
                }
            }
            self.scene = sc;
        }
        let want = [[0.85, 1.0, 1.4, 0.7][sc], [0.9, 1.0, 1.25, 0.8][sc], [0.0, -8.0, 0.0, -70.0][sc], [1.0, 1.0, 1.15, 0.8][sc]];
        for i in 0..4 {
            self.light[i] += (want[i] - self.light[i]) * (dt * 3.0).min(1.0);
        }
        let base = if x.cover.is_some() { x.ex.glow[0] } else { x.pal[0] };
        self.ac = if scenes { shift(base, self.light[2], self.light[3]) } else { base };
        let dipt = now - self.dip;
        let dip = if !(0.0..=3.0).contains(&dipt) {
            0.0
        } else if dipt < 0.35 {
            dipt / 0.35
        } else {
            (-(dipt - 0.35) / 0.55).exp()
        };
        let r = c.react / 0.6 * self.light[1];
        if bass - self.avg > 0.16 / r.max(0.3) && now - self.kick > 0.2 {
            self.kick = now;
        }
        if bass - self.avg > 0.42 / r.max(0.3) && now - self.drop > 1.2 {
            self.drop = now;
        }
        if ci != self.line.0 {
            let t = ci.map_or(String::new(), |i| l[i].text());
            self.line = (ci, now, rx.0.is_match(&t), t.len() < 40 && rx.1.is_match(&t));
        }
        let ago = |t: f64, k: f64| (-(now - t) / k).exp();
        let (kick, drop, age) = (ago(self.kick, 0.16), ago(self.drop, 0.45), now - self.line.1);
        if set.on("PosterBackdrop", true) {
            self.backdrop(cv, x, bass);
        }
        if idle > 0.02 {
            self.idle(cv, x, idle, ci.unwrap_or(0), bass, c.react);
        }
        if let Some(ci) = ci {
            let full = |cv: &mut Cv, c: Col, a: f64, rx: f64, ry: f64| cv.pool(w / 2.0, h / 2.0, w * rx, h * ry, c, a);
            let ga = if c.flash { ((0.03 + (0.09 * bass + 0.07 * kick) * r) * self.light[0]).clamp(0.0, 0.2) * (1.0 - idle) } else { 0.0 };
            if ga > 0.01 {
                full(cv, self.ac, ga, 0.7, 0.9);
            }
            if !self.only {
                let punch = (0.016 * kick + if self.line.3 { 0.05 * (-age / 0.28).exp() } else { 0.0 } + 0.02 * drop) * r;
                let sh = (0.012 * drop * r + if self.line.2 { 0.004 * (1.0 - age / 1.2).clamp(0.0, 1.0) } else { 0.0 }) * h;
                cv.push(
                    Mat::mv(-w / 2.0, -h / 2.0)
                        .then(Mat::sc(1.0 + punch, 1.0 + punch))
                        .then(Mat::mv(w / 2.0 + sh * (now * 71.0).sin(), h / 2.0 + sh * (now * 83.0).cos())),
                );
                cv.fade((1.0 - 0.85 * dip) * (1.0 - idle));
                let gl = if c.flash && age < 0.16 && ((ci as i64 * 2654435761 % 100) as f64) < 56.0 * c.cam * (0.4 + c.chaos) {
                    1.0 - age / 0.16
                } else {
                    0.0
                };
                if gl > 0.02 {
                    for k in 0..4 {
                        let dx = (((k * 37 + ci * 11) % 7) as f64 - 3.0) / 3.0 * w * 0.03 * gl;
                        cv.clip(0.0, h * k as f64 / 4.0, w, h / 4.0 + 1.0);
                        cv.push(Mat::mv(dx, 0.0));
                        self.body(cv, x, ci, &c);
                        cv.pop();
                        cv.unclip();
                    }
                } else if idle < 0.99 {
                    self.body(cv, x, ci, &c);
                }
                cv.unfade();
                cv.pop();
            }
            let fl = if c.flash {
                ((if self.line.3 { 0.22 * (-age / 0.25).exp() } else { 0.0f64 }).max(0.2 * drop) * r.min(1.2)).max(if scenes {
                    0.14 * ago(self.burst, 0.5)
                } else {
                    0.0
                })
            } else {
                0.0
            };
            if fl > 0.02 {
                let q = 0.25 + 0.5 * (1.0 - (-(if self.line.3 { age } else { now - self.drop }) / 0.25).exp());
                full(cv, self.ac.mix(Col::WHITE, 0.4), fl, q, q * w / h);
            }
        }
        if set.on("PosterCard", true) {
            self.card(cv, x);
        }
    }
}
