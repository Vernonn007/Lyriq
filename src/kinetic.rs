//! Kinetic: each line laid out by what it says, its words acting out their meaning.

use crate::{
    gfx::*,
    song::*,
    styles::*,
    words::{self as wd, *},
};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq)]
enum Set {
    Wide,
    Stack,
    Pyramid,
    Funnel,
    Stagger,
    Arc,
    Burst,
    Echo,
    Stairs,
}
#[derive(Clone, Copy, PartialEq)]
enum In {
    Pop,
    Left,
    Right,
    Drop,
    Lift,
    Flip,
    Zoom,
    Burst,
}
struct Item {
    i: usize,
    fx: u32,
    enter: In,
    boxed: bool,
    role: usize,
    x: f64,
    y: f64,
    size: f64,
    long: f64,
    rot: f64,
    seed: f64,
}
struct Plan {
    v: Vec<Item>,
    exit: i32,
    enter: f64,
    shakes: Vec<(f64, f64)>,
    page: usize,
    size: (f64, f64),
}

fn h01(i: usize) -> f64 {
    let x = (i as f64 * 12.9898 + 4.1414).sin() * 43758.5453;
    x - x.floor()
}
const ROW: f64 = 138.0;
fn plan(g: &Gfx, ws: &[Word], page: usize, sw: f64, sh: f64) -> Plan {
    let n = ws.len();
    let seed = page * 97 + 11;
    let mut v = vec![];
    for (i, w) in ws.iter().enumerate() {
        let (f, small) = (fx(&w.t), wd::small(&w.t));
        let cap = i > 0 && w.t.starts_with(|c: char| c.is_uppercase()) && plain(&w.t) != "i";
        let h = h01(seed + i * 7);
        let mut s = if f & (BIG | PUNCH) != 0 {
            1.3
        } else if small {
            0.62
        } else {
            1.0
        };
        if f & WHISPER != 0 {
            s = 0.7;
        }
        if i == n - 1 && !small {
            s *= 1.12;
        }
        s *= 1.0 + (h01(seed + i * 13 + 5) - 0.5) * 0.28;
        if w.t.chars().count() >= 9 {
            s *= 0.88;
        }
        let e = h01(seed + i * 29 + 2);
        let enter = if f & FALL != 0 {
            In::Drop
        } else if f & RISE != 0 {
            In::Lift
        } else if f & (PUNCH | SPIN) != 0 {
            In::Zoom
        } else if e < 0.30 {
            In::Pop
        } else if e < 0.45 {
            In::Left
        } else if e < 0.60 {
            In::Right
        } else if e < 0.76 {
            In::Flip
        } else if e < 0.88 {
            In::Lift
        } else {
            In::Drop
        };
        v.push(Item {
            i,
            fx: f,
            enter,
            boxed: (cap && !small) || (small && n >= 3 && h < 0.16),
            role: if f & (PUNCH | BIG) != 0 || h < 0.58 {
                0
            } else if h < 0.84 {
                1
            } else {
                2
            },
            x: 0.0,
            y: 0.0,
            size: s,
            long: if f & STRETCH != 0 { 1.35 } else { 1.0 },
            rot: 0.0,
            seed: h,
        });
    }
    let any = |l: &str| ws.iter().any(|w| within(&w.t, l));
    let wild = v.iter().any(|w| w.fx & (SHAKE | PUNCH) != 0);
    let r = h01(seed + 3);
    let set = if n >= 3 && any("Arc") {
        Set::Arc
    } else if (2..=6).contains(&n) && any("Burst") {
        Set::Burst
    } else if n >= 3 && any("Funnel") {
        Set::Funnel
    } else if n >= 3 && any("Pyramid") {
        Set::Pyramid
    } else if !wild && (3..=5).contains(&n) && page % 5 == 3 && r < 0.65 {
        Set::Stairs
    } else if !wild && (2..=6).contains(&n) && page % 5 == 1 && r < 0.5 {
        Set::Echo
    } else if (4..=10).contains(&n) && r < 0.45 {
        Set::Pyramid
    } else if (3..=6).contains(&n) && r < 0.62 {
        Set::Stagger
    } else if n <= 4 && r < 0.86 {
        Set::Stack
    } else {
        Set::Wide
    };
    let wps = n as f64 / ((ws[n - 1].a - ws[0].a + 500.0).max(600.0) / 1000.0);
    let mut shakes = vec![];
    for (q, w) in v.iter_mut().zip(ws) {
        let a = if q.fx & SHAKE != 0 {
            11.0
        } else if q.fx & PUNCH != 0 {
            8.0
        } else if q.fx & SLAM != 0 {
            5.0
        } else {
            0.0
        };
        if a > 0.0 {
            shakes.push((w.a, a));
        }
        if set == Set::Echo {
            q.enter = In::Zoom;
        }
        if set == Set::Burst {
            q.enter = In::Burst;
        }
        if matches!(set, Set::Pyramid | Set::Funnel) {
            q.size = if q.fx & (BIG | PUNCH) != 0 {
                1.12
            } else if wd::small(&w.t) {
                0.8
            } else {
                1.0
            };
        }
    }
    let base: Vec<f64> = ws.iter().map(|w| g.wide(Font::Pop, &w.t)).collect();
    let wide = |q: &Item| base[q.i] * q.long * q.size;
    let rows = |v: &mut Vec<Item>, counts: &[usize], air: f64| {
        let mut y = 0.0;
        let mut at = 0;
        let hs: Vec<f64> = {
            let mut a = 0;
            counts
                .iter()
                .map(|c| {
                    let m = v[a..a + c].iter().map(|q| q.size).fold(0.0, f64::max) * ROW;
                    a += c;
                    m
                })
                .collect()
        };
        y -= (hs.iter().sum::<f64>() + air * (counts.len() - 1) as f64) / 2.0;
        for (c, h) in counts.iter().zip(&hs) {
            let r = at..at + c;
            let rw = v[r.clone()].iter().map(&wide).sum::<f64>() + 64.0 * (c - 1) as f64;
            let mut x = -rw / 2.0;
            for q in &mut v[r] {
                let w = wide(q);
                q.x = x + w / 2.0;
                q.y = y + h / 2.0;
                x += w + 64.0;
            }
            y += h + air;
            at += c;
        }
    };
    let ones = vec![1; n];
    match set {
        Set::Pyramid | Set::Funnel => {
            let mut k = 1;
            while (k + 1) * (k + 2) / 2 <= n {
                k += 1;
            }
            let mut c: Vec<usize> = (1..=k).collect();
            let mut left = n - k * (k + 1) / 2;
            let mut j = k - 1;
            while left > 0 {
                c[j] += 1;
                j = (j + k - 1) % k;
                left -= 1;
            }
            if set == Set::Funnel {
                c.reverse();
            }
            rows(&mut v, &c, 18.0);
        }
        Set::Stack => rows(&mut v, &ones, 20.0),
        Set::Stagger => {
            rows(&mut v, &ones, 20.0);
            for q in &mut v {
                q.x += if q.i % 2 == 0 { -1.0 } else { 1.0 } * (0.55 * wide(q) + 40.0);
            }
        }
        Set::Stairs => {
            rows(&mut v, &ones, 14.0);
            let st = (0.28 * v.iter().map(&wide).fold(0.0, f64::max)).min(130.0);
            for q in &mut v {
                q.x += (q.i as f64 - (n - 1) as f64 / 2.0) * st;
            }
        }
        Set::Arc => {
            let all = v.iter().map(&wide).sum::<f64>() + 40.0 * (n - 1) as f64;
            let r = (all / 1.5).max(520.0);
            let mut at = -all / 2.0;
            for q in &mut v {
                let w = wide(q);
                let t = (at + w / 2.0) / r;
                q.x = r * t.sin();
                q.y = r * (1.0 - t.cos()) - 40.0;
                q.rot = t.to_degrees();
                at += w + 40.0;
            }
        }
        Set::Burst => {
            let a0 = -PI / 2.0 + h01(seed + 9) - 0.5;
            for q in &mut v {
                let a = a0 + q.i as f64 * 2.0 * PI / n as f64;
                q.x = 340.0 * a.cos() * if n == 2 { 1.2 } else { 1.0 };
                q.y = 170.0 * a.sin() * if n == 2 { 0.3 } else { 1.0 };
                q.rot = (h01(seed + q.i * 5) - 0.5) * 16.0;
            }
        }
        _ => {
            let mut c = vec![];
            let (mut k, mut w) = (0, 0.0);
            for q in &v {
                let ww = wide(q);
                if k > 0 && w + 64.0 + ww > sw * 0.66 {
                    c.push(k);
                    k = 0;
                    w = 0.0;
                }
                w += if k > 0 { 64.0 } else { 0.0 } + ww;
                k += 1;
            }
            c.push(k);
            rows(&mut v, &c, 24.0);
        }
    }
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for q in &v {
        let (w, h) = (wide(q), q.size * ROW);
        let (s, c) = q.rot.to_radians().sin_cos();
        let (hw, hh) = ((c.abs() * w + s.abs() * h) / 2.0 + 20.0, (s.abs() * w + c.abs() * h) / 2.0 + 14.0);
        b = [b[0].min(q.x - hw), b[1].min(q.y - hh), b[2].max(q.x + hw), b[3].max(q.y + hh)];
    }
    let up = if matches!(set, Set::Wide | Set::Stack | Set::Echo) { 1.3 } else { 1.1 };
    let f = (sw * 0.70 / (b[2] - b[0]).max(1.0)).min(sh * 0.48 / (b[3] - b[1]).max(1.0)).min(up).max(0.15);
    let flip = if mostly_rtl(ws.iter().map(|w| w.t.as_str())) { -1.0 } else { 1.0 };
    for q in &mut v {
        q.x = (q.x - (b[0] + b[2]) / 2.0) * f * flip;
        q.y = (q.y - (b[1] + b[3]) / 2.0) * f;
        q.size *= f;
    }
    Plan { v, exit: (h01(seed + 41) * 3.999) as i32, enter: 340.0 - 170.0 * ((wps - 1.5) / 4.0).clamp(0.0, 1.0), shakes, page, size: (sw, sh) }
}

pub fn bounce(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let (n, d) = (7.5625, 2.75);
    if t < 1.0 / d {
        n * t * t
    } else if t < 2.0 / d {
        let t = t - 1.5 / d;
        n * t * t + 0.75
    } else if t < 2.5 / d {
        let t = t - 2.25 / d;
        n * t * t + 0.9375
    } else {
        let t = t - 2.625 / d;
        n * t * t + 0.984375
    }
}

#[derive(Default)]
pub struct Kinetic {
    made: Vec<Plan>,
    song: u64,
}
impl Show for Kinetic {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        if self.song != x.song.id {
            self.song = x.song.id;
            self.made.clear();
        }
        let cur = x.song.pages.partition_point(|g| g.start <= x.p);
        cv.push(Mat::mv(x.w / 2.0, x.h / 2.0));
        for i in cur.saturating_sub(2)..(cur + 1).min(x.song.pages.len()) {
            let pg = x.song.pages[i];
            let ws = &x.song.words[pg.from..pg.to];
            if !self.made.iter().any(|m| m.page == i && m.size == (x.w, x.h)) {
                self.made.retain(|m| m.page != i && m.page + 4 > i);
                self.made.push(plan(cv.g, ws, i, x.w, x.h));
            }
            if i >= cur || x.p > pg.exit + 400.0 {
                continue;
            }
            let m = self.made.iter().find(|m| m.page == i).unwrap();
            page(cv, x, m, ws, pg.exit, pg.from);
        }
        cv.pop();
    }
}
fn page(cv: &mut Cv, x: &Cx, m: &Plan, ws: &[Word], exit: f64, from: usize) {
    let p = x.p;
    let eu = ((p - exit) / 380.0).clamp(0.0, 1.0);
    let jolt = m.shakes.iter().filter(|s| p >= s.0).map(|s| s.1 * (-(p - s.0) / 430.0).exp()).sum::<f64>().min(24.0);
    let mut emo = vec![];
    for (k, w) in m.v.iter().enumerate() {
        let q = &ws[k];
        let tw = p - q.a;
        if tw < 0.0 {
            continue;
        }
        let s = tw / 1000.0;
        let i = k as f64;
        let next = ws.get(k + 1).map_or(q.b.max(q.a + 250.0) + 400.0, |n| n.a);
        let dur = (next - q.a).max(220.0);
        let act = if tw < dur { 1.0 } else { 1.0 - sm((tw - dur) / 280.0) };
        let e = (tw / m.enter).clamp(0.0, 1.0);
        let eo = eoc(e);
        let f = w.fx;
        let (mut ox, mut oy, mut sc, mut sx, mut sy, mut rot, mut op) = (0.0, 0.0, 1.0, 1.0, 1.0, 0.0, (e * 5.0).min(1.0));
        match w.enter {
            In::Pop => sc = 0.25 + 0.75 * eob(e),
            In::Left | In::Right => {
                ox = 150.0 * (1.0 - eo) * if w.enter == In::Left { -1.0 } else { 1.0 };
                op = (e * 3.0).min(1.0);
            }
            In::Drop => oy = -190.0 * (1.0 - bounce(e)),
            In::Lift => {
                oy = 170.0 * (1.0 - eo);
                op = (e * 3.0).min(1.0);
            }
            In::Flip => {
                sy = eob(e).max(0.02);
                op = (e * 6.0).min(1.0);
            }
            In::Zoom => {
                sc = 1.0 + 1.5 * (1.0 - eo);
                op = (e * 2.5).min(1.0);
            }
            In::Burst => {
                ox = -w.x * (1.0 - eo);
                oy = -w.y * (1.0 - eo);
                sc = 0.4 + 0.6 * eo;
                rot = (1.0 - eo) * (w.seed - 0.5) * 180.0;
            }
        }
        let role = x.c[w.role];
        let mut c = role;
        oy += (p / 1000.0 * 1.3 + i * 1.7).sin() * 3.0;
        ox += (p / 1000.0 * 1.1 + i).cos() * 2.0;
        op *= 0.82 + 0.18 * act;
        sc *= 1.0 + 0.08 * act;
        if f & SHAKE != 0 {
            let a = (10.0 * if tw < dur { 1.0 } else { (-(tw - dur) / 500.0).exp() }).max(2.5);
            ox += ((s * 97.0).sin() + 0.6 * (s * 61.0 + 2.0).sin()) * a * 0.6;
            oy += ((s * 89.0).cos() + 0.5 * (s * 53.0).sin()) * a * 0.5;
            rot += (s * 83.0).sin() * a * 0.35;
        }
        if f & PUNCH != 0 {
            sc *= 1.0 + 0.5 * (-tw / 170.0).exp();
        }
        if f & RISE != 0 {
            let r = sm(tw / 700.0);
            oy -= 36.0 * r;
            sc *= 1.0 + 0.08 * r;
        }
        if f & FALL != 0 {
            oy += 22.0 * sm(tw / 900.0);
        }
        if f & WHISPER != 0 {
            op *= 0.72 + 0.12 * (s * 2.2).sin();
        }
        if f & SPIN != 0 {
            rot += 360.0 * eoc(tw / 800.0);
        }
        if f & FIRE != 0 {
            c = role.mix(Col::hex(0xFF9628), 0.85);
            sc *= 1.0 + 0.03 * (s * 31.0).sin();
            oy += (s * 23.0).sin() * 1.5;
        }
        if f & ICE != 0 {
            c = role.mix(Col::hex(0xAAE1FF), 0.85);
            ox += (s * 70.0).sin() * 1.6;
        }
        if f & PULSE != 0 {
            sc *= 1.0 + 0.14 * (s * 7.5).sin().max(0.0).powi(6);
        }
        if f & WAVE != 0 {
            rot += (s * 5.0 + i).sin() * 6.0;
            oy += (s * 4.0 + i).sin() * 9.0;
        }
        if f & BOUNCE != 0 {
            let hop = (s * 5.2 + i * 0.6).sin().abs();
            oy -= hop * 28.0;
            let l = (1.0 - hop).powi(2);
            sy *= 1.0 - 0.10 * l;
            sx *= 1.0 + 0.06 * l;
        }
        if f & SWING != 0 {
            rot += (s * 3.1 + i).sin() * 12.0;
        }
        if f & FLICKER != 0 {
            if h01((s * 13.0) as usize * 19 + k * 5) > 0.84 {
                op *= 0.35;
            }
            c = c.mix(Col::hex(0xFFF3B0), 0.35);
        }
        if f & FLOAT != 0 {
            oy += (s * 1.1 + i).sin() * 14.0;
            ox += (s * 0.8 + i * 1.3).cos() * 10.0;
            op *= 0.9;
        }
        if f & JELLY != 0 {
            let a = (0.05 + 0.14 * (-tw / 700.0).exp()) * (s * 8.5 + i).sin();
            sx *= 1.0 + a;
            sy *= 1.0 - a;
        }
        if f & SLAM != 0 {
            sc *= 1.0 + 1.1 * (1.0 - tw / 190.0).max(0.0);
            rot += (w.seed - 0.5) * 10.0 * (1.0 - tw / 300.0).max(0.0);
        }
        if f & GLITCH != 0 {
            let q = (s * 18.0) as usize;
            let h = h01(q * 31 + k * 7);
            if h > 0.55 {
                ox += (h - 0.78) * 44.0;
                rot += (h - 0.78) * 10.0;
                op *= 0.55 + 0.45 * h01(q * 17 + k);
            }
        }
        if jolt > 0.05 {
            ox += ((p * 0.11 + i * 1.3).sin() + 0.6 * (p * 0.173 + i * 0.7).sin()) * jolt;
            oy += ((p * 0.13 + i * 0.9).cos() + 0.5 * (p * 0.19 + i).sin()) * jolt * 0.8;
            rot += (p * 0.09 + i).sin() * jolt * 0.25;
        }
        if eu > 0.0 {
            let u = eu * eu;
            let (mut dx, mut dy) = (w.x, w.y);
            if dx.hypot(dy) < 1.0 {
                dx = w.seed - 0.5;
                dy = -0.5;
            }
            let l = dx.hypot(dy);
            match m.exit {
                0 => {
                    oy += 240.0 * u;
                    rot += (w.seed - 0.5) * 40.0 * u;
                }
                1 => {
                    ox += dx / l * 520.0 * u;
                    oy += dy / l * 520.0 * u;
                    rot += (w.seed - 0.5) * 160.0 * u;
                }
                2 => oy -= 220.0 * u,
                _ => {
                    sc *= 1.0 - 0.8 * u;
                    ox -= w.x * u;
                    oy -= w.y * u;
                }
            }
            op *= 1.0 - eu;
        }
        let (ink, plate) = if w.boxed {
            (
                DARK,
                Some(if f & (FIRE | ICE) != 0 {
                    c
                } else if w.role == 2 {
                    x.c[0]
                } else {
                    role
                }),
            )
        } else {
            (c, x.chip.then_some(CHIP))
        };
        let (kx, ky) = (sc * w.size * w.long * sx, sc * w.size * sy);
        let op = op.clamp(0.0, 1.0);
        cv.word(Font::Pop, &q.t, w.x + ox, w.y + oy, kx, ky, w.rot + rot, 0.0, op, ink, plate);
        if let Some(e) = x.song.emoji[from + k].filter(|_| op > 0.05 && x.ex.set.on("EmojisEnabled", true)) {
            let a = (tw / 420.0).clamp(0.0, 1.0);
            let z = (ky * 0.4).clamp(0.3, 0.9) * eob(a);
            emo.push((
                e,
                w.x + ox + kx * cv.g.wide(Font::Pop, &q.t) / 2.0 + z * 14.0,
                w.y + oy - 45.0 * ky + (p / 600.0 + i).sin() * 4.0,
                z,
                op * a,
                (p / 800.0 + i).sin() * 8.0,
            ));
        }
    }
    for (e, ex, ey, z, op, r) in emo {
        cv.emoji(e, ex, ey, z, op, r);
    }
}
