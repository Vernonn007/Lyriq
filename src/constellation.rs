//! Constellation: every word a star, joined to the ones before it. A pair of lines draws a real constellation, or one made up for it.

use crate::{gfx::*, poster::Dice, scene, song::*, styles::*};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

fn ch(a: usize, b: usize) -> f64 {
    let v = (a as f64 * 12.9898 + b as f64 * 78.233 + 1.7).sin() * 43758.5453;
    v - v.floor()
}
struct Real {
    name: &'static str,
    w: f64,
    h: f64,
    st: Vec<(f64, f64, i32)>,
    ex: Vec<(usize, usize)>,
}
fn sky() -> &'static Vec<Real> {
    static S: std::sync::OnceLock<Vec<Real>> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        include_str!("../assets/sky.txt")
            .lines()
            .map(|l| {
                let p: Vec<&str> = l.split('|').collect();
                let n = |s: &str| s.parse::<f64>().unwrap_or(0.0);
                Real {
                    name: p[0],
                    w: n(p[1]),
                    h: n(p[2]),
                    st: p[3]
                        .split(';')
                        .map(|s| {
                            let q: Vec<&str> = s.split(',').collect();
                            (n(q[0]), n(q[1]), q[2].parse().unwrap_or(-1))
                        })
                        .collect(),
                    ex: p[4].split(',').filter_map(|e| e.split_once('-')).map(|(a, b)| (n(a) as usize, n(b) as usize)).collect(),
                }
            })
            .collect()
    })
}
#[derive(Default)]
struct Page {
    a: usize,
    n: usize,
    start: f64,
    exit: f64,
    lens: Vec<usize>,
}
#[derive(Default)]
struct Chart {
    at: Vec<(f64, f64)>,
    par: Vec<i32>,
    part: Vec<usize>,
    mid: Vec<(f64, f64)>,
    extra: Vec<(usize, usize)>,
    unlit: Vec<(f64, f64, usize)>,
    names: Vec<(String, f64, usize)>,
}

/// Cuts a page's words into groups the size of a constellation.
fn groups(lens: &[usize], n: usize) -> Vec<usize> {
    let mut c: Vec<usize> = vec![];
    for &l in lens {
        if l < 3 && c.last().is_some_and(|x| x + l <= 12) {
            *c.last_mut().unwrap() += l;
            continue;
        }
        let k = l.div_ceil(12);
        for i in 0..k {
            c.push(l / k + (i < l % k) as usize);
        }
    }
    let mut i = 0;
    while i + 1 < c.len() {
        if c[i] < 3 && c[i] + c[i + 1] <= 12 {
            c[i + 1] += c[i];
            c.remove(i);
        } else {
            i += 1;
        }
    }
    let sum: usize = c.iter().sum();
    if c.is_empty() {
        c.push(n);
    } else if sum < n {
        *c.last_mut().unwrap() += n - sum;
    }
    c
}
impl Chart {
    fn real(&mut self, part: usize, w: usize, salt: usize, sw: f64, sh: f64) {
        let g = self.at.len();
        let s = sky();
        let best = s.iter().map(|t| t.st.len()).filter(|m| *m >= w).min().unwrap_or(0);
        let slack = if w <= 8 { 1 } else { 3 };
        let c: Vec<&Real> = s.iter().filter(|t| t.st.len() >= w && t.st.len() <= best + slack).collect();
        let t = c[(ch(salt, 5) * c.len() as f64) as usize % c.len()];
        let k = (sw * 0.60 / t.w.max(0.05)).min(sh * 0.52 / t.h.max(0.05));
        let cy = -sh * 0.04;
        let mut m = (0.0, 0.0);
        for (i, q) in t.st.iter().enumerate() {
            let p = ((q.0 - t.w / 2.0) * k, cy + (q.1 - t.h / 2.0) * k);
            if i < w {
                self.at.push(p);
                self.part.push(part);
                self.par.push(if q.2 < 0 { -1 } else { g as i32 + q.2 });
                m = (m.0 + p.0 / w as f64, m.1 + p.1 / w as f64);
            } else {
                self.unlit.push((p.0, p.1, part));
            }
        }
        for e in &t.ex {
            if e.0 < w && e.1 < w {
                self.extra.push((g + e.0, g + e.1));
            }
        }
        self.mid.push(m);
        self.names.push((t.name.to_uppercase().chars().map(String::from).collect::<Vec<_>>().join("\u{200A}"), cy + t.h * k / 2.0 + 30.0, g));
    }
    /// Made up: grows like a branching tree, a drift, a ribbon or a spiral, with a few closing loops.
    fn dreamt(&mut self, n: usize, salt: usize, sw: f64, sh: f64) {
        let mut r = Dice((salt * 7919 + n * 31 + 17) as u64);
        let (ax, ay) = (0.40 * sw, 0.29 * sh);
        let unit = (4.0 * ax * ay / n.max(4) as f64).sqrt() * 0.95;
        let kind = r.n(4);
        let mut dir = match kind {
            1 => 0.0,
            2 => -0.55,
            _ => r.f() * TAU,
        };
        if r.n(2) == 0 && kind != 0 {
            dir = PI - dir;
        }
        let wob = [3.4, 1.5, 1.6, 1.2][kind];
        let first = match kind {
            1 => (-ax * 0.85, (r.f() - 0.5) * ay),
            2 => (-ax * 0.7, ay * 0.6),
            3 => (0.0, 0.0),
            _ => ((r.f() - 0.5) * ax, (r.f() - 0.5) * ay),
        };
        let mut v = vec![first];
        self.par.push(-1);
        let mut turn = 0.0;
        for i in 1..n {
            let (mut p, mut b) = (i - 1, v[i - 1]);
            for t in 0..80 {
                p = if t < 25 {
                    if r.f() < 0.7 {
                        i - 1
                    } else {
                        (i - 1).saturating_sub(r.n(i.min(4)))
                    }
                } else {
                    r.n(i)
                };
                let a = if t < 10 { dir + turn } else { r.f() * TAU } + (r.f() - 0.5) * wob;
                let d = unit * (0.85 + r.f() * 0.7);
                b = (v[p].0 + a.cos() * d, v[p].1 + a.sin() * d);
                if b.0.abs() <= ax && b.1.abs() <= ay && v.iter().all(|q| (q.0 - b.0).powi(2) + (q.1 - b.1).powi(2) >= unit * unit * 0.55) {
                    break;
                }
            }
            v.push(b);
            self.par.push(p as i32);
            if kind == 3 {
                turn += 0.38;
            }
        }
        let f = |f: fn(f64, f64) -> f64, s: f64, y: bool| v.iter().map(|q| if y { q.1 } else { q.0 }).fold(s, f);
        let (x0, x1, y0, y1) = (f(f64::min, 1e9, false), f(f64::max, -1e9, false), f(f64::min, 1e9, true), f(f64::max, -1e9, true));
        let k = (2.0 * ax * 0.96 / (x1 - x0).max(1.0)).min(2.0 * ay * 0.96 / (y1 - y0).max(1.0)).clamp(1.0, 1.35);
        let mut m = (0.0, 0.0);
        for q in &v {
            let p = ((q.0 - (x0 + x1) / 2.0) * k, (q.1 - (y0 + y1) / 2.0) * k - 0.02 * sh);
            m = (m.0 + p.0 / n as f64, m.1 + p.1 / n as f64);
            self.at.push(p);
            self.part.push(0);
        }
        self.mid.push(m);
        let mut loops = 0;
        for i in 3..n {
            if loops >= (n / 4).max(1) {
                break;
            }
            let mut best = None;
            let mut bd = unit * k * 1.45;
            for j in 0..i - 1 {
                if self.par[i] == j as i32 || self.par[j] == i as i32 {
                    continue;
                }
                let d = (self.at[j].0 - self.at[i].0).hypot(self.at[j].1 - self.at[i].1);
                if d < bd {
                    bd = d;
                    best = Some(j);
                }
            }
            if let Some(j) = best {
                if r.f() < 0.4 {
                    self.extra.push((j, i));
                    loops += 1;
                }
            }
        }
    }
}
#[derive(Default)]
pub struct Constellation {
    song: u64,
    pages: Vec<Page>,
    made: HashMap<usize, Chart>,
    key: (i64, i64, i64),
    spark: Option<Shape>,
}
impl Constellation {
    /// Two lines to a page, and a new one after a pause.
    fn learn(&mut self, s: &Song) {
        self.pages.clear();
        let l = &s.lines;
        let mut g: Vec<f64> = l.windows(2).map(|w| w[1].a - w[0].a).collect();
        g.sort_by(f64::total_cmp);
        let typ = g.get(g.len() / 2).copied().unwrap_or(3000.0);
        let brk = (typ * 1.7).max(typ + 1800.0);
        let (mut at, mut ps, mut pe) = (0, 0.0, 0.0);
        for q in l {
            let (st, z) = (q.words[0].a, q.words.last().unwrap());
            let new = self.pages.last().is_none_or(|p| p.lens.len() >= 2 || st - ps > brk || st - pe > 3500.0 || p.n + q.words.len() > 48);
            if new {
                if let Some(p) = self.pages.last_mut() {
                    p.exit = p.exit.min(st).max(p.start + 300.0);
                }
                self.pages.push(Page { a: at, n: 0, start: st, exit: 0.0, lens: vec![] });
            }
            let p = self.pages.last_mut().unwrap();
            p.n += q.words.len();
            p.lens.push(q.words.len());
            at += q.words.len();
            ps = st;
            pe = z.b.max(z.a + 250.0);
            p.exit = pe + 2200.0;
        }
    }
    fn page(&mut self, cv: &mut Cv, x: &Cx, i: usize) {
        let (w, h, p) = (x.w, x.h, x.p);
        let pg = &self.pages[i];
        let mode = x.ex.set.int("ConstellationStyle", 0);
        let c = self.made.entry(i).or_insert_with(|| {
            let mut c = Chart::default();
            let most = sky().iter().map(|t| t.st.len()).max().unwrap();
            if mode == 1 || (mode != 2 && pg.n <= most) {
                for (k, n) in (if pg.n <= most { vec![pg.n] } else { groups(&pg.lens, pg.n) }).into_iter().enumerate() {
                    c.real(k, n, i * 13 + k, w, h);
                }
            } else {
                c.dreamt(pg.n, i, w, h);
            }
            c
        });
        let ws = &x.song.words[pg.a..pg.a + pg.n];
        let Some(last) = ws.partition_point(|q| q.a <= p).checked_sub(1) else { return };
        let spark = self.spark.as_ref().unwrap();
        let fade = 1.0 - ((p - pg.exit) / 380.0).clamp(0.0, 1.0);
        let line = x.c[1].mix(Col::WHITE, 0.5);
        let ac = x.c[0].mix(Col::WHITE, 0.6);
        let star = |cv: &mut Cv, x: f64, y: f64, s: f64, c: Col| {
            cv.push(Mat::new(s, 0.0, 0.0, s, x, y));
            cv.shape(spark, c);
            cv.pop();
        };
        let w1 = Col::WHITE;
        let cur = c.part[last];
        let first = (0..=last).rev().take_while(|k| c.part[*k] == cur).last().unwrap_or(last);
        let ca = |part: usize| {
            if part == cur {
                1.0
            } else if part + 1 == cur {
                1.0 - sm((p - ws[first].a) / 700.0)
            } else {
                0.0
            }
        };
        let begun = |part: usize| (0..=last).find(|k| c.part[*k] == part).map(|k| ws[k].a);
        let age_of = |k: usize| ((p - ws[k].a) / 1000.0).max(0.0);
        let real = x.ex.sky;
        if real.is_none() {
            let a = sm((p - ws[0].a) / 700.0) * fade;
            for k in 0..70 {
                let r = 0.9 + 0.5 * ch(k, 3);
                cv.dot(
                    (ch(k, i + 3) - 0.5) * w * 0.96,
                    (ch(k + 200, i + 3) - 0.5) * h * 0.88,
                    r,
                    r,
                    w1.a(a * (0.18 + 0.14 * (p / 1400.0 + ch(k + 400, i) * 6.28).sin())),
                );
            }
        }
        for u in &c.unlit {
            if let Some(t) = begun(u.2) {
                cv.dot(u.0, u.1, 2.0, 2.0, w1.a(fade * ca(u.2) * 0.35 * sm((p - t) / 600.0)));
            }
        }
        // over the Milky Way: threads to the real stars nearby, which flare; and a wave through the sky round the newest
        if let Some(s) = real {
            let all = scene::stars(&s, w, h);
            let reach = (h * 0.16).max(90.0);
            let mut flares = vec![];
            for k in 0..=last {
                let a = ca(c.part[k]);
                let ap = sm((age_of(k) - 0.15) / 0.6);
                if a <= 0.001 || ap <= 0.01 {
                    continue;
                }
                let o = c.at[k];
                let mut near: Vec<(f64, usize)> = all
                    .iter()
                    .enumerate()
                    .filter_map(|(j, q)| {
                        let d = (q.0 - o.0).hypot(q.1 - o.1);
                        (d > 14.0 && d < reach).then_some((d / (0.7 + 0.3 * (q.2 / 2.0).min(1.0)), j))
                    })
                    .collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, j) in near.into_iter().take(2) {
                    let q = all[j];
                    let e = (lerp(o.0, q.0, ap), lerp(o.1, q.1, ap));
                    let a = fade * a * ap;
                    cv.line(o, e, 2.6, ac.a(a * 0.19));
                    cv.line(o, e, 0.7, line.a(a * 0.385));
                    flares.push((
                        q.0,
                        q.1,
                        3.2 + 1.5 * (q.2 / 3.0).min(1.0),
                        a * (0.75 + 0.25 * (p / 420.0 + j as f64 * 1.7).sin()) * if k == last { 1.0 } else { 0.6 },
                    ));
                }
            }
            let wt = age_of(last) / 1.8;
            let rad = 30.0 + h * 0.42 * eoc(wt.min(1.0));
            let wa = fade * (1.0 - wt).max(0.0);
            let o = c.at[last];
            if wa > 0.01 {
                for q in &all {
                    let b = 1.0 - ((q.0 - o.0).hypot(q.1 - o.1) - rad).abs() / 26.0;
                    if b > 0.0 {
                        flares.push((q.0, q.1, 2.4 + 1.2 * (q.2 / 3.0).min(1.0), wa * b * 0.9));
                    }
                }
            }
            for f in flares {
                cv.pool(f.0, f.1, f.2 * 3.2, f.2 * 3.2, ac, f.3 * 0.7);
                star(cv, f.0, f.1, f.2, w1.a((f.3 * 1.2).min(1.0)));
            }
            let mut l = x.ex.link.borrow_mut();
            *l = [0.5 + o.0 / w, 0.5 + o.1 / h, l[2].max(fade * (0.25 + 0.75 * (1.0 - wt).max(0.0))), rad / h];
        }
        let link = |cv: &mut Cv, a: (f64, f64), b: (f64, f64), al: f64| cv.line(a, b, 1.4, line.a(al * 0.9));
        let mut heads = vec![];
        for k in 0..=last {
            let a = ca(c.part[k]) * fade;
            let Ok(q) = usize::try_from(c.par[k]) else { continue };
            if a <= 0.001 {
                continue;
            }
            let age = age_of(k);
            let d = sm(age / 0.5);
            let (o, t) = (c.at[q], c.at[k]);
            let e = (lerp(o.0, t.0, d), lerp(o.1, t.1, d));
            let g = a * (1.0 - sm((age - 0.45) / 0.9));
            if g > 0.01 {
                cv.line(o, e, 7.0, ac.a(g * 0.20));
                cv.line(o, e, 3.0, ac.a(g * 0.45));
            }
            link(cv, o, e, a * (0.35 + d).min(1.0));
            if d < 0.995 {
                heads.push((e, a * (age / 0.08).min(1.0)));
            }
        }
        for e in &c.extra {
            let hi = e.0.max(e.1);
            if hi <= last {
                link(cv, c.at[e.0], c.at[e.1], fade * ca(c.part[hi]) * sm((p - ws[hi].a) / 500.0) * 0.85);
            }
        }
        for (e, a) in heads {
            cv.pool(e.0, e.1, 13.0, 13.0, ac, a * 0.85);
            cv.dot(e.0, e.1, 2.2, 2.2, w1.a(a));
        }
        for k in 0..=last {
            let a = ca(c.part[k]) * fade;
            if a <= 0.001 {
                continue;
            }
            let age = age_of(k);
            let o = c.at[k];
            if k == last {
                for r in 0..2 {
                    let t = age - r as f64 * 0.28;
                    if t > 0.0 && t < 1.0 {
                        let q = 8.0 + 34.0 * eoc(t);
                        cv.ring(o.0, o.1, q, q, 1.6, ac.a(a * (1.0 - t) * 0.75));
                    }
                }
                continue;
            }
            let base = if k + 1 == last { 5.5 + 4.5 * (1.0 - sm(age_of(last) / 0.5)) } else { 5.5 };
            star(cv, o.0, o.1, base * (1.0 + 0.18 * (p / 650.0 + k as f64 * 1.9).sin()) * (0.35 + 0.65 * sm(age / 0.35)), w1.a(a));
        }
        for n in &c.names {
            if n.2 <= last {
                cv.text_mid(Font::Semi, &n.0, 0.0, n.1 + 4.0, 11.0, line.a(fade * ca(c.part[n.2]) * 0.55 * sm((p - ws[n.2].a) / 900.0)));
            }
        }
        // the newest star wears a ring with fine cross lines, which glides over from the one before
        {
            let age = age_of(last);
            let m = eoc(age / 0.45);
            let o = c.at[last];
            let f = if last > 0 && c.part[last - 1] == cur { c.at[last - 1] } else { o };
            let (rx, ry) = (lerp(f.0, o.0, m), lerp(f.1, o.1, m));
            let r = 17.0 + 16.0 * (1.0 - m) + (p / 500.0).sin() * 1.2;
            let a = fade * sm(age / 0.2);
            cv.pool(rx, ry, r * 3.4, r * 3.4, ac, a * 0.55);
            cv.ring(rx, ry, r, r, 1.8, ac.a(a));
            let q = r * 3.2;
            cv.line((rx - q, ry), (rx + q, ry), 1.0, ac.a(a * 0.45));
            cv.line((rx, ry - q), (rx, ry + q), 1.0, ac.a(a * 0.45));
            star(cv, rx, ry, r * 0.62, ac.a(a));
        }
        // where the small labels go: the first free place round each star
        let ls = (h * 0.020).clamp(12.0, 24.0) / 100.0;
        let big = h * 0.095 / 100.0;
        let lim = 0.46 * w;
        let wide = |k: usize| cv.g.wide(Font::Pop, &ws[k].t);
        let hit = |a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)| (a.0 - b.0).abs() < a.2 + b.2 && (a.1 - b.1).abs() < a.3 + b.3;
        let mut lab: Vec<Option<(f64, f64, f64, f64)>> = vec![None; last + 1];
        for k in 0..last {
            if ca(c.part[k]) <= 0.001 {
                continue;
            }
            let (hw, hh) = (wide(k) * ls / 2.0 + 3.0, 50.0 * ls * 0.85 + 2.0);
            let m = c.mid[c.part[k]];
            let o = c.at[k];
            let d = (o.0 - m.0, o.1 - m.1);
            let a0 = if d.0.hypot(d.1) < 1.0 { PI / 2.0 } else { d.1.atan2(d.0) };
            'f: for ring in [1.0, 1.9] {
                for da in [0.0, 0.785, -0.785, 1.571, -1.571, 2.356, -2.356, PI] {
                    let (s, q) = (a0 + da).sin_cos();
                    let b = (o.0 + q * (11.0 * ring + hw * q.abs()), o.1 + s * (11.0 * ring + hh * s.abs()), hw, hh);
                    if b.0.abs() + hw > lim || b.1.abs() + hh > 0.47 * h || lab.iter().flatten().any(|z| hit(b, *z)) {
                        continue;
                    }
                    lab[k] = Some(b);
                    break 'f;
                }
            }
        }
        let lw = wide(last);
        let bs = big.min(0.34 * w / lw);
        let o = c.at[last];
        let bx = o.0.clamp(-lim + lw * bs / 2.0, lim - lw * bs / 2.0);
        let bb = |y: f64| (bx, y, lw * bs / 2.0 + 6.0, 50.0 * bs);
        let (below, above) = (o.1 + 30.0 + 50.0 * bs, o.1 - 30.0 - 50.0 * bs);
        let hits = |y: f64| lab.iter().flatten().filter(|q| hit(bb(y), **q)).count();
        let by = if o.1 > 0.22 * h {
            if hits(above) <= hits(below) + 1 {
                above
            } else {
                below
            }
        } else if hits(below) <= hits(above) + 1 {
            below
        } else {
            above
        }
        .clamp(-0.42 * h, 0.42 * h);
        let bin = sm(age_of(last) / 0.25);
        for k in 0..=last {
            let a = ca(c.part[k]);
            if a <= 0.001 {
                continue;
            }
            let wd = wide(k);
            let bs = big.min(0.34 * w / wd);
            let age = age_of(k);
            let o = c.at[k];
            let px = o.0.clamp(-lim + wd * bs / 2.0, lim - wd * bs / 2.0);
            if k == last {
                let s = (bs * eob(age / 0.42)).max(0.02);
                cv.word(Font::Pop, &ws[k].t, px, by, s, s, 0.0, 0.0, sm(age / 0.10) * fade * a, x.c[0].mix(w1, 0.8), x.chip.then_some(CHIP));
                continue;
            }
            let py = if o.1 > 0.22 * h { o.1 - 30.0 - 50.0 * bs } else { o.1 + 30.0 + 50.0 * bs };
            let mut so = (0.8 - 0.06 * (last - k) as f64).max(0.35);
            let to = lab[k].unwrap_or((o.0, o.1, 0.0, 0.0));
            if lab[k].is_none() {
                so = 0.0;
            } else if hit(bb(by), to) {
                so *= 1.0 - 0.92 * bin;
            }
            let t = sm((p - ws[k + 1].a) / 450.0);
            let s = lerp(bs, ls, t);
            cv.word(
                Font::Pop,
                &ws[k].t,
                lerp(px, to.0, t),
                lerp(py, to.1, t),
                s,
                s,
                0.0,
                0.0,
                lerp(1.0, so, t) * fade * a,
                x.c[0].mix(w1, 0.8).mix(x.c[2], t),
                (x.chip && t < 0.5).then_some(CHIP),
            );
        }
    }
}
impl Show for Constellation {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        let key = (x.w as i64, x.h as i64, x.ex.set.int("ConstellationStyle", 0));
        if self.song != x.song.id || key != self.key {
            self.song = x.song.id;
            self.key = key;
            self.made.clear();
            self.learn(x.song);
        }
        if self.made.len() > 12 {
            self.made.clear();
        }
        if self.spark.is_none() {
            const K: f64 = 0.17;
            self.spark = cv.g.outline_of(&[vec![(0.0, -1.0), (K, -K), (1.0, 0.0), (K, K), (0.0, 1.0), (-K, K), (-1.0, 0.0), (-K, -K)]], true);
        }
        if self.spark.is_none() {
            return;
        }
        let cur = self.pages.partition_point(|g| g.start <= x.p);
        cv.push(Mat::mv(x.w / 2.0, x.h / 2.0));
        for i in cur.saturating_sub(2)..cur {
            let e = self.pages[i].exit;
            if x.p < e + 380.0 {
                self.page(cv, x, i);
            }
        }
        cv.pop();
    }
}
