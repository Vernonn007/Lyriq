//! Liquid Metal: a blob of chrome (or gold, or black glass) that flows out into each line as ornate lettering and melts back again.
//! Where the drops go is worked out here; adding them up, softening them and giving them their shine is the graphics card's job.

use crate::{gfx::*, poster::Dice, scene::Shaders, song::Song, styles::*};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use windows::Win32::Graphics::Direct3D11::{ID3D11ShaderResourceView, ID3D11Texture2D};

type P = (f64, f64);
#[derive(Clone, Copy, PartialEq)]
enum O {
    Random,
    XSweep,
    RadialOut,
    RadialIn,
    Angle,
    TopDown,
    BottomUp,
    Diagonal,
    Stripes,
    Cells,
    Whirl,
}
#[derive(Clone, Copy, PartialEq)]
enum W {
    Straight,
    Arc,
    Spiral,
    Fountain,
    Fall,
    Burst,
    Wave,
    Slide,
    Pour,
    Bounce,
    Zigzag,
    Orbit,
    Tendril,
    Explode,
}
/// How the settled lettering melts; the shader knows these by number.
#[derive(Clone, Copy, PartialEq)]
enum M {
    Melt,
    Sweep,
    Ribbon,
    Glitter,
    Implode,
    Bloom,
    Wipe,
    Shatter,
    Wave,
    Vortex,
    Rain,
    Rise,
    Burst,
    Slide,
    Pour,
}
type Way = (O, W, f64, f64, M);
/// In which order the drops leave, the path they take, how spread out in time, how much they swirl, and the melt that goes with it.
const WAYS: [Way; 29] = [
    (O::Random, W::Fall, 0.45, 0.0, M::Melt),
    (O::XSweep, W::Arc, 0.55, 0.0, M::Sweep),
    (O::Angle, W::Wave, 0.45, 0.0, M::Ribbon),
    (O::Random, W::Burst, 0.55, 0.0, M::Glitter),
    (O::RadialIn, W::Straight, 0.5, 0.0, M::Implode),
    (O::RadialOut, W::Burst, 0.5, 0.0, M::Bloom),
    (O::XSweep, W::Straight, 0.35, 0.0, M::Wipe),
    (O::Cells, W::Explode, 0.4, 0.0, M::Shatter),
    (O::XSweep, W::Wave, 0.55, 0.0, M::Wave),
    (O::Angle, W::Spiral, 0.5, 0.0, M::Vortex),
    (O::TopDown, W::Fall, 0.55, 0.0, M::Rain),
    (O::BottomUp, W::Fountain, 0.55, 0.0, M::Rise),
    (O::RadialOut, W::Explode, 0.3, 0.0, M::Burst),
    (O::Stripes, W::Slide, 0.45, 0.0, M::Slide),
    (O::TopDown, W::Pour, 0.5, 0.0, M::Pour),
    (O::Diagonal, W::Arc, 0.55, 0.0, M::Sweep),
    (O::Whirl, W::Orbit, 0.5, 0.0, M::Vortex),
    (O::Random, W::Tendril, 0.5, 0.0, M::Ribbon),
    (O::XSweep, W::Bounce, 0.5, 0.0, M::Wave),
    (O::Stripes, W::Zigzag, 0.45, 0.0, M::Slide),
    (O::RadialIn, W::Orbit, 0.55, 0.0, M::Implode),
    (O::Cells, W::Fountain, 0.45, 0.0, M::Rise),
    (O::Diagonal, W::Pour, 0.5, 0.0, M::Pour),
    (O::Angle, W::Straight, 0.5, 3.4, M::Vortex),
    (O::RadialOut, W::Wave, 0.5, -1.8, M::Bloom),
    (O::BottomUp, W::Tendril, 0.5, 0.0, M::Melt),
    (O::Cells, W::Bounce, 0.4, 0.0, M::Glitter),
    (O::Whirl, W::Arc, 0.55, 2.2, M::Wipe),
    (O::Diagonal, W::Zigzag, 0.45, 0.0, M::Shatter),
];
fn way(line: usize, forming: bool) -> Way {
    WAYS[(line * 11 + if forming { 5 } else { 18 }) % 29]
}
const N: usize = 6007;
const SEEN: f64 = 0.38;
const CHROME: [(f64, u32); 12] = [
    (0.0, 0xF4F6F8),
    (0.16, 0xD9DEE4),
    (0.27, 0x9AA3AD),
    (0.36, 0x3A3F47),
    (0.43, 0x6C737D),
    (0.5, 0xEEF2F6),
    (0.58, 0xFFFFFF),
    (0.66, 0x9AA2AC),
    (0.76, 0x40444C),
    (0.86, 0xB7BEC7),
    (0.94, 0xF6F8FA),
    (1.0, 0xF4F6F8),
];
const GOLD: [(f64, u32); 12] = [
    (0.0, 0xFFF3B8),
    (0.15, 0xF2C94C),
    (0.27, 0xC4891A),
    (0.36, 0x4A2C00),
    (0.43, 0x8A5A08),
    (0.5, 0xFFE58A),
    (0.58, 0xFFFBE0),
    (0.66, 0xD9A52B),
    (0.76, 0x583400),
    (0.86, 0xE8B63C),
    (0.94, 0xFFF0A8),
    (1.0, 0xFFF3B8),
];
const GLASS: [(f64, u32); 12] = [
    (0.0, 0x18191D),
    (0.2, 0x0B0B0D),
    (0.34, 0x050506),
    (0.41, 0xB9BBC4),
    (0.45, 0xF4F5F8),
    (0.5, 0x0A0A0C),
    (0.66, 0x1E2025),
    (0.76, 0x050506),
    (0.82, 0xDCDDE3),
    (0.86, 0x0A0A0C),
    (0.94, 0x202228),
    (1.0, 0x18191D),
];
/// What each metal mirrors, a row for each: 1024 steps round.
fn mirrors(light: bool) -> Pic {
    let mut px = vec![];
    for (ramp, lift, gain) in [(&CHROME, if light { 0.04 } else { 0.3 }, if light { 0.84 } else { 1.0 }), (&GOLD, 0.1, 1.0), (&GLASS, 0.1, 1.0)] {
        for _ in 0..3 {
            for i in 0..1024 {
                let t = i as f64 / 1024.0;
                let k = ramp.windows(2).position(|w| t <= w[1].0).unwrap_or(10);
                let (a, b) = (ramp[k], ramp[k + 1]);
                let c = Col::hex(a.1).mix(Col::hex(b.1), sm((t - a.0) / (b.0 - a.0)));
                for v in [c.b, c.g, c.r] {
                    px.push(((v as f64 * 255.0 * (1.0 - lift) + 214.0 * lift) * gain).clamp(0.0, 255.0) as u8);
                }
                px.push(255);
            }
        }
    }
    Pic { w: 1024, h: 9, px }
}
fn row(m: usize) -> f32 {
    (m as f32 * 3.0 + 1.5) / 9.0
}

/// How one line looks once it has been formed.
struct Phrase {
    metal: usize,
    ring: bool,
    ink: Tex,
    map: Option<Plane>,
    w: f64,
    h: f64,
    words: Vec<P>,
    ask: Option<ID3D11Texture2D>,
    drops: Vec<P>,
    area: f64,
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    seed: usize,
    turned: bool,
    specks: Vec<[f64; 8]>,
    gave_up: bool,
}

fn star(cv: &mut Cv, x: f64, y: f64, s: f64, t: f64) {
    let p: Vec<P> = [(0.0, -1.0), (0.2, -0.2), (1.0, 0.0), (0.2, 0.2), (0.0, 1.0), (-0.2, 0.2), (-1.0, 0.0), (-0.2, -0.2)]
        .iter()
        .map(|p: &P| (x + p.0 * s, y + p.1 * s))
        .collect();
    if let Some(g) = cv.g.outline_of(&[p], true) {
        cv.shape(&g, Col::WHITE);
        cv.stroke(&g, t * 0.5, Col::WHITE);
    }
    for d in [-1.45, 1.45] {
        cv.dot(x, y + d * s, t * 0.9, t * 0.9, Col::WHITE);
    }
}
fn fleuron(cv: &mut Cv, x: f64, y: f64, size: f64, down: bool, t: f64) {
    let s = size * 0.5;
    let p = |a: f64, b: f64| (x + a * s, y + if down { -b } else { b } * s);
    let c = Col::WHITE;
    if let Some(g) = cv.g.outline_of(&[vec![p(0.0, -1.0), p(0.14, -0.8), p(0.0, -0.58), p(-0.14, -0.8)]], true) {
        cv.shape(&g, c);
    }
    for (a, b) in [(0.13, -0.34), (-0.13, -0.34), (0.0, -0.47), (0.0, -0.21)] {
        let q = p(a, b);
        cv.dot(q.0, q.1, 0.13 * s, 0.13 * s, c);
    }
    for l in [
        [p(0.0, -0.2), p(0.0, 1.0)],
        [p(0.0, 0.35), p(-0.42, -0.02)],
        [p(0.0, 0.35), p(0.42, -0.02)],
        [p(-0.16, 0.75), p(-0.3, 0.55)],
        [p(0.16, 0.75), p(0.3, 0.55)],
    ] {
        cv.trail(&l, t, c);
    }
    for a in [-0.42, 0.42] {
        let q = p(a, -0.02);
        cv.dot(q.0, q.1, t * 0.9, t * 0.9, c);
    }
}
fn arrow(cv: &mut Cv, x: f64, y: f64, d: f64, s: f64) {
    if let Some(g) = cv.g.outline_of(&[vec![(x + d * s * 1.4, y), (x - d * s * 0.4, y - s), (x - d * s * 0.1, y), (x - d * s * 0.4, y + s)]], true) {
        cv.shape(&g, Col::WHITE);
    }
}

impl Phrase {
    fn new(g: &Gfx, song: &Song, li: usize, metal: usize, sw: f64, sh: f64, px: f64) -> Option<Phrase> {
        let l = &song.lines[li];
        let text = l.text();
        let (n, chars) = (l.words.len(), text.chars().count());
        let r = (jitter(li as i64 * 31 + 7) + 1.0) / 2.0;
        // a ring for longer lines, a straight line with ornaments for short ones
        let kind = if n <= 2 || chars <= 13 {
            if r < 0.5 {
                1
            } else {
                2
            }
        } else if n >= 5 || chars > 24 || r < 0.6 {
            0
        } else if r < 0.8 {
            1
        } else {
            2
        };
        let f = Font::Calli;
        let s = g.shape(f, &text);
        let mut pos = vec![];
        let mut head = String::new();
        for w in &l.words {
            let a = if head.is_empty() { 0.0 } else { g.shape(f, &head).w };
            head += &w.t;
            let b = g.shape(f, &head).w;
            pos.push((a + b) / 2.0);
            head.push(' ');
        }
        let pad = 70.0;
        let make = |w: f64, h: f64| {
            g.texture(((w + pad * 2.0) * px).ceil().clamp(64.0, 4096.0) as u32, ((h + pad * 2.0) * px).ceil().clamp(64.0, 4096.0) as u32).ok()
        };
        let mut words: Vec<P>;
        let ink;
        if kind > 0 {
            let mut fs = (sh * 0.085).max(20.0);
            fs *= (sw * 0.62 / (s.w * fs / 100.0)).min(1.0);
            let k = fs / 100.0;
            let (wt, ht) = (s.w * k, s.h * k);
            let t = (fs * 0.05).max(1.4);
            let o = fs * 0.9;
            ink = make(wt + o * 4.2, ht + o * 2.4)?;
            g.begin(Some(&ink), Some(Col::BLACK.a(0.0)));
            let mut cv = Cv::new(g, Mat::sc(px, px).then(Mat::mv(ink.w as f64 / 2.0, ink.h as f64 / 2.0)));
            cv.push(Mat::new(k, 0.0, 0.0, k, -wt / 2.0, -ht / 2.0 + s.base * k));
            cv.shape(&s, Col::WHITE);
            if !wine() {
                cv.halo(&s, 1.2f64.max(50.0 / fs), Col::WHITE);
            }
            cv.pop();
            words = pos.iter().map(|p| (p * k - wt / 2.0, ht * 0.05)).collect();
            if kind == 1 {
                fleuron(&mut cv, 0.0, -ht / 2.0 - o * 0.45, o, false, t);
                fleuron(&mut cv, 0.0, ht / 2.0 + o * 0.45, o, true, t);
                for d in [-1.0, 1.0] {
                    star(&mut cv, d * (wt / 2.0 + o * 0.7), 0.0, o * 0.28, t);
                }
            } else {
                for d in [-1.0, 1.0] {
                    let (a, b) = (wt / 2.0 + o * 0.35, wt / 2.0 + o * 1.9);
                    cv.trail(&[(d * a, 0.0), (d * b, 0.0)], t, Col::WHITE);
                    arrow(&mut cv, d * a, 0.0, -d, o * 0.22);
                    let y = ht / 2.0 + o * 0.55;
                    if wt * 0.42 > o * 0.5 {
                        cv.trail(&[(d * wt * 0.42, y), (d * o * 0.5, y)], t, Col::WHITE);
                    }
                }
                fleuron(&mut cv, 0.0, -ht / 2.0 - o * 0.35, o * 0.8, false, t);
                star(&mut cv, 0.0, ht / 2.0 + o * 0.55, o * 0.3, t);
            }
        } else {
            const FLAT: f64 = 0.88;
            let top = 82f64.to_radians();
            let arc_k: f64 = (0..400)
                .map(|i| {
                    let a = -top + 2.0 * top * (i as f64 + 0.5) / 400.0;
                    (FLAT * a.cos()).hypot(a.sin()) * 2.0 * top / 400.0
                })
                .sum();
            let mut fs = (sh * 0.052).max(16.0);
            let mut ry = s.w * fs / 100.0 / (0.9 * arc_k);
            let most = (sh * 0.34).min(sw * 0.3 / FLAT);
            if ry > most {
                fs *= most / ry;
                ry = most;
            }
            let ry = ry.max(sh * 0.12);
            let rx = ry * FLAT;
            let k = fs / 100.0;
            let wt = s.w * k;
            let t = (fs * 0.05).max(1.3);
            let cap = s.base * k * 0.95;
            // how far round the ring a length along it reaches
            let (mut ph, mut arc) = (vec![0.0], vec![0.0]);
            for i in 0..300 {
                let (a, b) = (105f64.to_radians() * i as f64 / 300.0, 105f64.to_radians() * (i + 1) as f64 / 300.0);
                let m = (a + b) / 2.0;
                ph.push(b);
                arc.push(arc[i] + (rx * m.cos()).hypot(ry * m.sin()) * (b - a));
            }
            let map = move |u: f64, v: f64, under: bool| -> P {
                let l = u.abs();
                let i = arc.partition_point(|a| *a <= l).clamp(1, 300);
                let f = ((l - arc[i - 1]) / (arc[i] - arc[i - 1])).clamp(0.0, 1.0);
                let a = (ph[i - 1] + (ph[i] - ph[i - 1]) * f).copysign(u);
                let (x, mut y) = (rx * a.sin(), -ry * a.cos());
                let (tx, mut ty) = (rx * a.cos(), ry * a.sin());
                let q = tx.hypot(ty);
                if under {
                    y = -y;
                    ty = -ty;
                }
                (x + v * ty / q, y - v * tx / q)
            };
            ink = make(2.0 * (rx + cap + fs), 2.0 * (ry + cap + fs * 1.5))?;
            g.begin(Some(&ink), Some(Col::BLACK.a(0.0)));
            let mut cv = Cv::new(g, Mat::sc(px, px).then(Mat::mv(ink.w as f64 / 2.0, ink.h as f64 / 2.0)));
            words = pos.iter().map(|p| map(p * k - wt / 2.0, s.base * k * 0.4, false)).collect();
            for under in [false, true] {
                let m = map.clone();
                let b = g.bend(&s, move |x, y| m(x * k - wt / 2.0, -y * k, under));
                cv.shape(&b, Col::WHITE);
                if !wine() {
                    cv.halo(&b, (fs * 0.012).max(0.45), Col::WHITE);
                }
            }
            for d in [-1.0, 1.0] {
                let p: Vec<P> = (0..17)
                    .map(|i| {
                        let a = (78.0 + 1.5 * i as f64).to_radians();
                        (d * rx * a.sin(), -ry * a.cos())
                    })
                    .collect();
                cv.trail(&p, t, Col::WHITE);
                star(&mut cv, d * rx, 0.0, fs * 0.31, t);
            }
            fleuron(&mut cv, 0.0, -ry - cap - fs * 0.75, fs * 1.15, false, t);
            fleuron(&mut cv, 0.0, ry + fs * 0.75, fs * 1.15, true, t);
        }
        g.end().ok()?;
        let (w, h) = (ink.w as f64, ink.h as f64);
        for p in &mut words {
            *p = (p.0 * px + w / 2.0, p.1 * px + h / 2.0);
        }
        let ask = g.fetch(&ink);
        Some(Phrase {
            metal,
            ring: kind == 0,
            map: None,
            w,
            h,
            words,
            ask,
            ink,
            drops: vec![],
            area: 1.0,
            x0: 0.0,
            x1: w,
            y0: 0.0,
            y1: h,
            seed: li,
            turned: Dice(li as u64 * 7919 + 13).f() < 0.5,
            specks: vec![],
            gave_up: false,
        })
    }
    fn ready(&self) -> bool {
        self.map.is_some()
    }
    /// Once the drawing's pixels are here: where the drops will go, and the soft copies its shine is made from.
    fn finish(&mut self, g: &Gfx, sh: &[windows::Win32::Graphics::Direct3D11::ID3D11PixelShader; 4], px: f64) {
        if self.map.is_some() || self.gave_up {
            return;
        }
        let Some(p) = self.ask.as_ref().and_then(|a| g.fetched(a)) else { return };
        self.ask = None;
        let (w, h) = (p.w, p.h);
        let on = |i: usize| p.px[i * 4 + 3] > 127;
        let mut ink = vec![];
        let mut edge = 0usize;
        let (mut a, mut b) = ((w, h), (0, 0));
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                if !on(i) {
                    continue;
                }
                ink.push(i);
                a = (a.0.min(x), a.1.min(y));
                b = (b.0.max(x), b.1.max(y));
                if !on(i - 1) || !on(i + 1) || !on(i - w) || !on(i + w) {
                    edge += 1;
                }
            }
        }
        if ink.is_empty() {
            self.gave_up = true;
            return;
        }
        (self.x0, self.x1, self.y0, self.y1) = (a.0 as f64, (b.0 as f64).max(a.0 as f64 + 1.0), a.1 as f64, (b.1 as f64).max(a.1 as f64 + 1.0));
        let mut r = Dice(self.seed as u64 * 31 + 5);
        self.area = ink.len() as f64 / px / px;
        self.drops = (0..N)
            .map(|j| {
                let i = ink[(((j as f64 + r.f()) * ink.len() as f64 / N as f64) as usize).min(ink.len() - 1)];
                (((i % w) as f64 - w as f64 / 2.0) / px, ((i / w) as f64 - h as f64 / 2.0) / px)
            })
            .collect();
        // the few drops that fall off while it melts: where, which way, how big, for how long, and a number of its own
        self.specks = (0..(ink.len() / 90).clamp(60, 260))
            .map(|_| {
                let i = ink[r.n(ink.len())];
                let a = r.f() * TAU;
                let v = (14.0 + r.f() * 60.0) * px;
                [
                    (i % w) as f64,
                    (i / w) as f64,
                    a.cos() * v,
                    a.sin() * v * 0.6 - 8.0 * px,
                    (0.9 + r.f().powf(2.4) * 3.2) * px,
                    0.35 + r.f() * 0.45,
                    r.f(),
                    r.f(),
                ]
            })
            .collect();
        let thick = 2.0 * ink.len() as f64 / edge.max(1) as f64;
        let boxes = |r: f64, n: f64| (n * ((2.0 * r + 1.0).powi(2) - 1.0) / 12.0).sqrt();
        let r1 = (thick * 0.5).round().clamp(1.0, 6.0);
        let r2 = (thick * 1.5 + 2.0).round().clamp(3.0, 16.0);
        let (w, h) = (w as u32, h as u32);
        let made = (|| -> windows::core::Result<Plane> {
            let (t, a, b, c, m) = (g.plane(w, h, false)?, g.plane(w, h, false)?, g.plane(w, h, false)?, g.plane(w, h, false)?, g.plane(w, h, true)?);
            soft(g, &sh[0], &self.ink.srv, &t, &a, boxes(r1, 3.0), 2.0);
            soft(g, &sh[0], &self.ink.srv, &t, &b, boxes(r2, 2.0), 2.0);
            soft(g, &sh[0], &b.srv, &t, &c, boxes(3.0, 2.0), 3.0);
            g.work(&m, &sh[2], &[[w as f32, h as f32, 0.0, 0.0]], &[Some(&a.srv), Some(&b.srv), Some(&c.srv)]);
            Ok(m)
        })();
        self.gave_up = made.is_err();
        self.map = made.ok();
    }
}
/// Blurs a picture across, then down; `t` is for the half-way state.
fn soft(
    g: &Gfx,
    ps: &windows::Win32::Graphics::Direct3D11::ID3D11PixelShader,
    from: &ID3D11ShaderResourceView,
    t: &Plane,
    to: &Plane,
    sigma: f64,
    read: f32,
) {
    let n = (sigma * 2.6).ceil().clamp(1.0, 10.0);
    let st = (sigma * 2.6 / n).max(1.0);
    let s = (sigma / st) as f32;
    g.work(t, ps, &[[(st / t.w as f64) as f32, 0.0, n as f32, read], [s, 0.0, 0.0, 0.0]], &[Some(from)]);
    g.work(to, ps, &[[0.0, (st / to.h as f64) as f32, n as f32, 0.0], [s, 0.0, 0.0, 0.0]], &[Some(&t.srv)]);
}

struct Drop {
    rho: f64,
    th: f64,
    h: f64,
    k: f64,
    moon: Option<f64>,
    seen: bool,
}
struct Grid {
    w: f64,
    h: f64,
    k: f64,
    field: Plane,
    soft: [Plane; 2],
    full: [Plane; 2],
    half: [Plane; 2],
    low: [Plane; 2],
    out: Tex,
}
#[derive(Default)]
pub struct LiquidMetal {
    sign: String,
    have: HashMap<usize, Phrase>,
    drops: Vec<Drop>,
    grid: Option<Grid>,
    lut: Option<ID3D11ShaderResourceView>,
    out: Option<Tex>,
    sh: Shaders,
    flow: f64,
    crisp: Option<(usize, f64, f64, M, bool)>,
    spots: Vec<[f32; 4]>,
}

fn spring(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let z = 0.72f64;
    let d = (1.0 - z * z).sqrt();
    let v = 1.0 - (-z * 9.0 * x).exp() * ((9.0 * d * x).cos() + z / d * (9.0 * d * x).sin());
    let k = sm((x - 0.85) / 0.15);
    v * (1.0 - k) + k
}
fn smoother(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}
/// When line k melts and the next one forms: (melt from, to, form from, to).
fn between(s: &Song, k: usize) -> [f64; 4] {
    let end = s.lines[k].b;
    let start = s.lines[k].a;
    let next = s.lines[k + 1].a;
    if next - end >= 4400.0 {
        return [end + 600.0, end + 2100.0, next - 2000.0, next - 60.0];
    }
    let len = (next - start).max(300.0);
    let mut to = next - 60.0;
    let mut span = (len - f64::min(1500.0, len * 0.45) - 60.0).clamp(900.0, 3600.0);
    let mut from = to - span;
    let first = start + len * 0.25;
    if from < first {
        from = first;
        span = (to - from).max(600.0);
        to = from + span;
    }
    let mid = from + span * 0.5;
    [from, mid, mid, to]
}
/// When line k forms, is there, and melts: (form from, to, melt from, to).
fn times(s: &Song, k: usize) -> [f64; 4] {
    let (a, b) = if k == 0 {
        (s.lines[0].a - 2060.0, s.lines[0].a - 60.0)
    } else {
        let g = between(s, k - 1);
        (g[2], g[3])
    };
    let (c, d) = if k + 1 == s.lines.len() {
        (s.lines[k].b + 600.0, s.lines[k].b + 2100.0)
    } else {
        let g = between(s, k);
        (g[0], g[1])
    };
    let c = c.max(b);
    [a, b, c, d.max(c + 600.0)]
}

impl LiquidMetal {
    fn metal(x: &Cx, i: usize) -> usize {
        let base = |i: usize| {
            let r = (jitter(i as i64 * 13 + 5) + 1.0) / 2.0;
            if r < 0.45 {
                0
            } else if r < 0.75 {
                1
            } else {
                2
            }
        };
        let m = match x.ex.set.int("LiquidMetals", 1) {
            2 => 1,
            3 => 2,
            0 => {
                let b = base(i);
                if i > 0 && b == base(i - 1) {
                    (b + 1 + (i & 1)) % 3
                } else {
                    b
                }
            }
            _ => 0,
        };
        if m == 2 && matches!(x.ex.set.int("LiquidBackground", 0), 0 | 2) {
            0
        } else {
            m
        }
    }
    /// Where every drop is now, and how big: resting in the blob, or on its way to or from a line's lettering.
    fn place(&mut self, t: f64, w: f64, h: f64, ph: Option<usize>, forming: bool, u: f64, way: Way, seed: usize) {
        if self.drops.is_empty() {
            let mut r = Dice(20261025);
            self.drops = (0..N)
                .map(|i| {
                    let (rho, th, h, k) = (r.f().sqrt(), r.f() * TAU, r.f(), r.f());
                    let moon = (i % 12 == 5).then_some(((i / 12) % 7) as f64);
                    Drop { rho, th, h, k, moon, seen: moon.is_some() || h < SEEN }
                })
                .collect();
        }
        let rb = (0.125 * w.min(h)).clamp(48.0, 150.0);
        let r_blob = (PI * rb * rb / (N as f64 * SEEN)).sqrt() * 1.9;
        let ph = ph.and_then(|i| self.have.get(&i)).filter(|p| p.ready() && p.drops.len() == N);
        let (order, path, spread, swirl, _) = way;
        let flip = seed & 1 == 0;
        let fl = if flip { 1.0 } else { -1.0 };
        let rise = h * 0.22;
        let px = self.grid.as_ref().map_or(1.0, |g| g.k);
        let (gx, gy) = (w * 0.5, h * 0.5);
        let (cx, cy) = (rb * 0.12 * (t * 0.37).sin(), rb * 0.10 * (t * 0.31).cos());
        let st = 0.12 * (t * 0.5).sin();
        let (x0, x1, y0, y1, area) = ph.map_or((0.0, 1.0, 0.0, 1.0, 1.0), |p| {
            let f = |i: fn(&P) -> f64| p.drops.iter().step_by(3).fold((f64::MAX, f64::MIN), |a, q| (a.0.min(i(q)), a.1.max(i(q))));
            let (a, b) = (f(|q| q.0), f(|q| q.1));
            (a.0, a.1.max(a.0 + 1.0), b.0, b.1.max(b.0 + 1.0), p.area)
        });
        let r_ink = (area.max(1.0) / N as f64).sqrt() * 1.55;
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let most = (x1 - x0).hypot(y1 - y0) * 0.5 + 1.0;
        self.spots.clear();
        for (i, d) in self.drops.iter().enumerate() {
            let (bx, by, mut r) = match d.moon {
                None => {
                    let a = d.th + t * (0.55 / (0.35 + d.rho));
                    let ro = 1.0 + 0.16 * (3.0 * a + 0.9 * t).sin() + 0.11 * (2.0 * a - 0.6 * t + 1.3).sin() + 0.07 * (5.0 * a + 1.4 * t).sin();
                    let q = d.rho * ro * rb * 0.92;
                    (cx + a.cos() * q * (1.0 + st), cy + a.sin() * q * (1.0 - st), if d.seen { r_blob } else { 0.0 })
                }
                Some(g) => {
                    let a = t * 0.5 * (0.6 + 0.15 * g) + g * 2.4;
                    let far = rb * (0.95 + 0.6 * (0.5 + 0.5 * (t * 0.55 + g * 1.9).sin()));
                    let q = d.rho * rb * 0.13;
                    let (s, c) = (d.th + t * 1.3).sin_cos();
                    (cx + a.cos() * far + c * q, cy + a.sin() * far * 0.85 + s * q, r_blob * 0.78)
                }
            };
            let (mut x, mut y) = (bx, by);
            if let Some(ph) = ph {
                let (tx, ty) = ph.drops[(i * 7 + seed * 131) % N];
                let (fx, fy) = ((tx - x0) / (x1 - x0), (ty - y0) / (y1 - y0));
                let away = || (tx - mx).hypot(ty - my) / most;
                let round = || ((ty - my).atan2(tx - mx) + PI) / TAU;
                let turn = |o: f64| if flip { 1.0 - o } else { o };
                let o = match order {
                    O::Random => d.h,
                    O::XSweep => turn(fx),
                    O::RadialOut => away(),
                    O::RadialIn => 1.0 - away(),
                    O::Angle => turn(round()),
                    O::TopDown => fy,
                    O::BottomUp => 1.0 - fy,
                    O::Diagonal => turn((fx + fy) * 0.5),
                    O::Stripes => 0.8 * if (fy * 5.0) as i32 & 1 == 0 { fx } else { 1.0 - fx } + 0.2 * fy,
                    O::Cells => {
                        ((((tx - x0) / 46.0).floor() * 12.9898 + ((ty - y0) / 46.0).floor() * 78.233 + seed as f64).sin() * 43758.5453 % 1.0).abs()
                    }
                    O::Whirl => (round() * 0.5 + away() * 0.5) % 1.0,
                };
                let ui = ((u - (0.85 * o + 0.15 * d.k).clamp(0.0, 1.0) * spread) / (1.0 - spread)).clamp(0.0, 1.0);
                let s = if forming { spring(ui) } else { 1.0 - smoother(ui).powf(1.15) };
                let sc = s.clamp(0.0, 1.0);
                let env = (PI * sc).sin();
                let (dx, dy) = (tx - bx, ty - by);
                let len = dx.hypot(dy) + 1e-3;
                let (nx, ny) = (-dy / len, dx / len);
                x = bx + dx * s;
                y = by + dy * s;
                let sg = if d.h < 0.5 { -1.0 } else { 1.0 };
                let k1 = 0.5 + d.k;
                match path {
                    W::Straight => {}
                    W::Arc => {
                        let q = sg * len * 0.32 * env * k1;
                        x += nx * q;
                        y += ny * q;
                    }
                    W::Spiral => {
                        let (sa, ca) = (fl * 2.6 * env * (0.7 + 0.3 * d.h)).sin_cos();
                        (x, y) = (x * ca - y * sa, x * sa + y * ca);
                    }
                    W::Fountain => y -= rise * env * (0.35 + 0.65 * d.k),
                    W::Fall => y += rise * env * (0.3 + 0.7 * d.k),
                    W::Pour => {
                        y += rise * 0.9 * env * (0.4 + 0.6 * d.k);
                        x += 6.0 * (t * 3.0 + i as f64).sin() * env;
                    }
                    W::Burst => {
                        let k = 1.0 + 0.6 * env * k1;
                        x *= k;
                        y *= k;
                    }
                    W::Wave => {
                        let q = (len * 0.03 + t * 6.0 + x * 0.02).sin() * (14.0 + 0.06 * len) * env;
                        x += nx * q;
                        y += ny * q;
                    }
                    W::Slide => x += if ((ty - y0) / 18.0) as i32 & 1 == 0 { 1.0 } else { -1.0 } * w * 0.22 * env * k1,
                    W::Bounce => y -= rise * 0.7 * (sc * PI * 2.5).sin().abs() * (1.0 - sc) * (0.5 + 0.5 * d.k),
                    W::Zigzag => {
                        x += if ((ty - y0) / 24.0) as i32 & 1 == 0 { 1.0 } else { -1.0 } * (sc * PI * 3.0).sin() * w * 0.05 * (1.0 - sc * 0.4) * k1;
                        y += (sc * PI * 6.0).sin() * 14.0 * env;
                    }
                    W::Orbit => {
                        let a = fl * (1.0 - sc) * 5.2 * (0.8 + 0.4 * d.h) + d.th;
                        let q = rb * 1.6 * env * (1.0 - sc) * 0.6;
                        x += a.cos() * q;
                        y += a.sin() * q;
                    }
                    W::Tendril => {
                        let l = sc.powf(1.0 + 1.8 * d.k);
                        let q = sg * len * 0.12 * env;
                        x = bx + dx * l + nx * q;
                        y = by + dy * l + ny * q;
                    }
                    W::Explode => {
                        let k = 1.0 + 1.6 * env * k1;
                        x = bx + (x - bx) * k;
                        y = by + (y - by) * k;
                    }
                }
                if swirl != 0.0 {
                    let (sn, cs) = (swirl * fl * env * (0.7 + 0.3 * d.h) * 0.5).sin_cos();
                    let (a, b) = (x - mx, y - my);
                    x = mx + a * cs - b * sn;
                    y = my + a * sn + b * cs;
                }
                let wp = bx * 0.021 + by * 0.017;
                x += ((t * 2.4 + wp).sin() + (t * 1.7 + wp * 1.3).cos()) * 2.2 * env;
                y += ((t * 2.1 + wp * 0.9).cos() + (t * 1.4 + wp * 1.1).sin()) * 2.2 * env;
                r = (r + (r_ink - r) * sm(sc * 2.4)) * (1.0 + 0.35 * env);
            }
            if r > 0.4 {
                self.spots.push([((gx + x) * px) as f32, ((gy + y) * px) as f32, (r * 1.84 * px) as f32, 0.0]);
            }
        }
        self.spots.resize(N, [0.0; 4]);
    }
}
impl Show for LiquidMetal {
    fn prepare(&mut self, g: &Gfx, x: &Cx, px: f64) {
        self.flow = 0.0;
        self.crisp = None;
        let src = |d: &'static str| move || format!("#define {d}\n{}", include_str!("../shaders/metal.hlsl"));
        let (a, b, c, d) = (
            self.sh.get(g, "metal soft", src("SOFT")),
            self.sh.get(g, "metal flow", src("FLOW")),
            self.sh.get(g, "metal map", src("MAP")),
            self.sh.get(g, "metal melt", src("MELT")),
        );
        let (Some(a), Some(b), Some(c), Some(d)) = (a, b, c, d) else { return };
        let sh = [a, b, c, d];
        let set = &x.ex.set;
        let light = set.int("LiquidBackground", 0) == 1;
        let (w, h, s, p) = (x.w, x.h, x.song, x.p);
        let sign = format!("{w:.0}x{h:.0}@{px:.3}|{}|{}|{}", set.int("LiquidMetals", 1), set.int("LiquidBackground", 0), s.id);
        if sign != self.sign {
            self.sign = sign;
            self.have.clear();
            self.lut = g.picture(&mirrors(light)).ok();
        }
        let Some(lut) = self.lut.clone() else { return };
        // the lines around this one, made ready ahead of time, one a frame
        let n = s.lines.len();
        let cur = s.line_at(p).unwrap_or(0);
        let on = s.line_at(p + 4400.0);
        if n > 0 {
            self.have.retain(|k, _| *k + 2 >= cur && *k <= cur + 6);
            if let Some(k) = (cur..(cur + 5).min(n)).chain(cur.checked_sub(1)).find(|k| !self.have.contains_key(k)) {
                if let Some(q) = Phrase::new(g, s, k, Self::metal(x, k), w, h, px) {
                    self.have.insert(k, q);
                }
            }
            for q in self.have.values_mut() {
                q.finish(g, &sh, px);
            }
        }
        let (mut act, mut phase, mut u) = (0, 0, 0.0);
        if let Some(c) = on {
            for k in c.saturating_sub(2)..=c {
                let q = times(s, k);
                act = k;
                if p >= q[2] && p < q[3] {
                    phase = 3;
                    u = (p - q[2]) / (q[3] - q[2]);
                } else if p >= q[0] && p < q[1] {
                    phase = 1;
                    u = (p - q[0]) / (q[1] - q[0]);
                } else if p >= q[1] && p < q[2] {
                    phase = 2;
                }
                if phase != 0 {
                    break;
                }
            }
        }
        let ready = phase != 0 && self.have.get(&act).is_some_and(|q| q.ready());
        let ma = if n == 0 {
            Self::metal(x, 0)
        } else if phase == 0 {
            Self::metal(x, s.line_at(p).map_or(0, |i| (i + 1).min(n - 1)))
        } else {
            Self::metal(x, act)
        };
        let (mut mb, mut mix) = (ma, 0.0);
        let mut way = way(act, phase == 1);
        match phase {
            1 => {
                self.flow = 1.0 - sm((u - 0.72) / 0.28);
                if ready {
                    self.crisp = Some((act, sm((u - 0.3) / 0.3), 0.75 * (1.0 - sm((u - 0.35) / 0.65)), way.4, false));
                } else {
                    self.flow = 1.0;
                }
            }
            2 => {
                if ready {
                    self.crisp = Some((act, 1.0, 0.0, M::Melt, true));
                } else {
                    self.flow = 1.0;
                }
            }
            3 => {
                self.flow = sm(u / 0.18);
                mb = Self::metal(x, (act + 1).min(n - 1));
                mix = sm(u);
                if ready {
                    self.crisp = Some((act, 1.0 - sm((u - 0.25) / 0.35), 0.75 * sm(u / 0.6), way.4, false));
                } else {
                    self.flow = 1.0;
                }
            }
            _ => {
                self.flow = 1.0;
                way = WAYS[0];
            }
        }
        let t = x.ex.time;
        if self.flow > 0.003 {
            if self.grid.as_ref().is_none_or(|q| q.w != w || q.h != h) {
                let gw = (w * 0.7).clamp(1000.0, 1400.0).round();
                let gh = (gw * h / w).round().max(64.0);
                let (a, b) = (gw as u32, gh as u32);
                let two = |k: u32| -> windows::core::Result<[Plane; 2]> { Ok([g.plane(a / k, b / k, false)?, g.plane(a / k, b / k, false)?]) };
                self.grid = (|| -> windows::core::Result<Grid> {
                    Ok(Grid {
                        w,
                        h,
                        k: gw / w,
                        field: g.plane(a, b, false)?,
                        soft: two(1)?,
                        full: two(1)?,
                        half: two(2)?,
                        low: two(4)?,
                        out: g.texture(a, b)?,
                    })
                })()
                .ok();
            }
            self.place(t, w, h, (ready && phase != 2).then_some(act), phase == 1, u, way, act);
            let Some(q) = &self.grid else { return };
            if let Err(e) = g.spots(&q.field, &self.spots) {
                crate::log(&format!("liquid metal: {e}"));
                self.flow = 0.0;
                return;
            }
            let ku = q.k / 0.38;
            let v = |r: f64, least: f64| ((2.0 * (r * ku).round().max(least) + 1.0).powi(2) - 1.0) / 12.0;
            soft(g, &sh[0], &q.field.srv, &q.soft[0], &q.soft[1], (2.0 * v(1.0, 1.0)).sqrt(), 1.0);
            soft(g, &sh[0], &q.soft[1].srv, &q.full[0], &q.full[1], v(2.0, 2.0).sqrt(), 0.0);
            soft(g, &sh[0], &q.full[1].srv, &q.half[0], &q.half[1], v(7.0, 4.0).sqrt() / 2.0, 0.0);
            soft(g, &sh[0], &q.half[1].srv, &q.low[0], &q.low[1], v(16.0, 8.0).sqrt() / 4.0, 0.0);
            g.shade(
                Some(&q.out),
                &sh[1],
                &[[q.out.w as f32, q.out.h as f32, row(ma), row(mb)], [ku as f32, t as f32, 0.0, mix as f32]],
                &[Some(&q.soft[1].srv), Some(&q.full[1].srv), Some(&q.half[1].srv), Some(&q.low[1].srv), Some(&lut)],
                false,
            );
        }
        if let Some((k, ghost, d, m, _)) = self.crisp {
            if ghost < 0.001 {
                self.crisp = None;
                return;
            }
            let q = &self.have[&k];
            if self.out.as_ref().is_none_or(|t| (t.w, t.h) != (q.ink.w, q.ink.h)) {
                self.out = g.texture(q.ink.w, q.ink.h).ok();
            }
            let Some(out) = &self.out else {
                self.crisp = None;
                return;
            };
            let seed = Dice(q.seed as u64 * 7919 + 13).f();
            let lump = match m {
                M::Glitter => 0.35,
                M::Bloom | M::Rain | M::Rise | M::Pour => 0.6,
                M::Wipe => 0.0,
                M::Shatter => 0.2,
                M::Wave => 0.5,
                M::Vortex | M::Burst | M::Slide => 0.3,
                _ => 1.0,
            };
            let ord = match m {
                M::Sweep | M::Wipe => 1,
                M::Ribbon | M::Wave | M::Slide | M::Pour => 2,
                M::Glitter | M::Bloom => 3,
                M::Shatter => 4,
                _ => 0,
            };
            let flash = if m == M::Glitter { 1.0 + 0.7 * (PI * (d / 0.35).clamp(0.0, 1.0)).sin() } else { 1.0 };
            let white = if m == M::Bloom { sm(d / 0.35) * 0.92 } else { 0.0 };
            let ph = seed + t * 0.05 + 0.04 * (t * 0.9 + seed * 6.0).sin();
            let rip = (0.05 + 0.02 * (t * 0.7 + 1.3).sin() + (d * 3.0).min(1.0) * 0.1) / 127.0 * (t * 1.3 + seed * 9.0).sin();
            let mid = ((t * 0.22 + seed) % 1.7 - 0.35) * q.w;
            let f = |v: [f64; 4]| v.map(|v| v as f32);
            g.shade(
                Some(out),
                &sh[3],
                &[
                    [q.w as f32, q.h as f32, row(q.metal), 0.0],
                    f([d, sm(ghost), px, 0.0]),
                    f([m as i32 as f64, ord as f64, lump, 1.0]),
                    f([ph, rip, flash, white]),
                    f([mid, q.w * 0.09, t % 1000.0, (q.seed % 97) as f64]),
                    f([q.x0, q.x1 - q.x0, q.turned as u8 as f64, q.ring as u8 as f64]),
                    f([(q.x0 + q.x1) / 2.0, (q.y0 + q.y1) / 2.0, 0.0, 0.0]),
                ],
                &[Some(&q.ink.srv), q.map.as_ref().map(|m| &m.srv), None, None, Some(&lut)],
                false,
            );
        }
    }
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        let (w, h) = (x.w, x.h);
        if self.flow > 0.003 {
            if let Some(q) = &self.grid {
                cv.image(&q.out.bmp, 0.0, 0.0, w, h, self.flow);
            }
        }
        let (Some((k, ghost, d, m, still)), Some(out)) = (self.crisp, &self.out) else { return };
        let Some(q) = self.have.get(&k) else { return };
        if out.w != q.ink.w {
            return;
        }
        // the lettering's own pixels from here on
        let px = q.w / (q.w / self.sign.split('@').nth(1).and_then(|s| s.split('|').next()).and_then(|s| s.parse::<f64>().ok()).unwrap_or(1.0));
        cv.push(Mat::mv(-q.w / 2.0, -q.h / 2.0).then(Mat::sc(1.0 / px, 1.0 / px)).then(Mat::mv(w / 2.0, h / 2.0)));
        let fly = sm(d / 0.85).powi(2);
        let shard = |x: f64, y: f64| {
            let (i, j) = ((x / (36.0 * px)).floor(), (y / (36.0 * px)).floor());
            let s = (i * 71.0 + j * 1013.0) as i64 + q.seed as i64 * 7;
            let a = rnd(s, 1) * TAU;
            let v = (70.0 + rnd(s, 2) * 190.0) * px * fly;
            (a.cos() * v, a.sin() * v * 0.8 - 30.0 * px * fly)
        };
        if m == M::Shatter && d > 0.0 {
            let c = 36.0 * px;
            let (mut i, mut j);
            j = (q.y0 / c).floor();
            while j * c < q.y1 {
                i = (q.x0 / c).floor();
                while i * c < q.x1 {
                    let v = shard((i + 0.5) * c, (j + 0.5) * c);
                    cv.image_part(&out.bmp, (i * c, j * c, c, c), (i * c + v.0, j * c + v.1, c, c), 1.0);
                    i += 1.0;
                }
                j += 1.0;
            }
        } else {
            cv.image(&out.bmp, 0.0, 0.0, q.w, q.h, 1.0);
        }
        if d > 0.001 {
            let (cx, cy) = ((q.x0 + q.x1) / 2.0, (q.y0 + q.y1) / 2.0);
            let tint = [Col::hex(0xE8ECF0), Col::hex(0xF2CE5A), Col::hex(0x4A4C54)][q.metal];
            let at = |v: &[f64; 8]| {
                let f = (v[0] - q.x0) / (q.x1 - q.x0);
                let o = match m {
                    M::Sweep | M::Wipe => 0.82 * if q.turned { 1.0 - f } else { f } + 0.18 * v[6],
                    M::Ribbon | M::Wave | M::Slide | M::Pour => 0.88 * f + 0.12 * v[6],
                    _ => v[6],
                };
                (1.55 * d - 0.9 * o) / 0.5
            };
            for v in &q.specks {
                let age = at(v) - 0.55;
                if age < 0.0 || age > v[5] {
                    continue;
                }
                let f = age / v[5];
                let far = age * 1.4;
                let (mut ox, mut oy) = (v[0], v[1]);
                match m {
                    M::Ribbon => oy = cy + (oy - cy) * (1.0 - 0.93 * sm(d / 0.55)),
                    M::Implode => {
                        let s = 1.0 - 0.93 * sm(d / 0.65);
                        ox = cx + (ox - cx) * s;
                        oy = cy + (oy - cy) * s;
                    }
                    M::Shatter => {
                        let s = shard(ox, oy);
                        ox += s.0;
                        oy += s.1;
                    }
                    _ => {}
                }
                let (x, y) = (ox + (v[2] + if m == M::Ribbon { 90.0 * px } else { 0.0 }) * far, oy + v[3] * far + 70.0 * px * far * far);
                let r = v[4] * (1.0 - f * 0.5);
                let a = (1.0 - f) * (1.0 - f * 0.3) * sm(ghost);
                cv.dot(x, y, r, r, tint.mix(Col::BLACK, 0.35).a(a));
                cv.dot(x - r * 0.12, y - r * 0.2, r * 0.72, r * 0.7, tint.a(a));
                cv.dot(x - r * 0.25, y - r * 0.35, r * 0.3, r * 0.26, Col::WHITE.a(a * 0.9));
            }
            if matches!(m, M::Glitter | M::Bloom) {
                for (i, v) in q.specks.iter().enumerate() {
                    let p = at(v);
                    if !(-0.15..=0.95).contains(&p) {
                        continue;
                    }
                    let tw = 0.5 + 0.5 * (x.ex.time * 17.0 + i as f64 * 1.9).sin();
                    let a = tw * (1.0 - ((p - 0.45) / 0.5).clamp(0.0, 1.0)) * sm(ghost);
                    let l = (5.0 + 5.0 * tw) * px;
                    for k in [1.0, 0.5] {
                        cv.line((v[0] - l * k, v[1]), (v[0] + l * k, v[1]), px, Col::WHITE.a(a * 0.5));
                        cv.line((v[0], v[1] - l * k), (v[0], v[1] + l * k), px, Col::WHITE.a(a * 0.5));
                    }
                }
            }
        }
        // a glint on the word being sung
        if still {
            let l = &x.song.lines[k];
            if let Some(i) = l.words.iter().rposition(|w| w.a <= x.p) {
                let age = (x.p - l.words[i].a) / 700.0;
                if age < 1.0 {
                    let g = (1.0 - age).powf(1.4);
                    let (gx, gy) = q.words[i];
                    let len = 34.0 * px * (0.45 + 0.55 * g);
                    let ray = |cv: &mut Cv, l: f64, a: f64, p: i32| {
                        let s: Vec<_> = (0..13)
                            .map(|i| {
                                let f = i as f64 / 12.0;
                                (f, Col::WHITE.a((1.0 - (f * 2.0 - 1.0f64).abs()).powi(p) * a))
                            })
                            .collect();
                        cv.sweep(-l, -px * 0.6, l * 2.0, px * 1.2, &s);
                    };
                    cv.push(Mat::mv(gx, gy));
                    ray(cv, len, g, 3);
                    ray(cv, len * 2.0, g * 0.5, 4);
                    cv.push(Mat::rot(90.0));
                    ray(cv, len, g * 0.75, 3);
                    cv.pop();
                    cv.pool(0.0, 0.0, 9.0 * px, 9.0 * px, Col::WHITE, g * 0.8);
                    cv.pop();
                }
            }
        }
        cv.pop();
    }
}
pub fn test() -> Vec<(&'static str, bool)> {
    let s = crate::messages::trial();
    let ok = (0..s.lines.len()).all(|k| {
        let t = times(&s, k);
        t[0] < t[1] && t[1] <= t[2] && t[2] < t[3] && (k == 0 || times(&s, k - 1)[3] <= t[0] + 1.0)
    });
    vec![("liquid metal: one line after another", ok), ("liquid metal: mirrors", mirrors(false).px.len() == 1024 * 9 * 4)]
}
