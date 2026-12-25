//! Focus: one word at a time, big, and a camera that flies to each. The words stay where they are; the next ones wait small ahead of it.

use crate::{
    gfx::*,
    poster::{Dice, Poster},
    styles::*,
};

fn h(i: usize) -> u32 {
    let mut h = (i as u32 + 1).wrapping_mul(2654435761);
    h ^= h >> 15;
    h = h.wrapping_mul(2246822519);
    h ^ (h >> 13)
}
fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}
fn persp(d: f64) -> f64 {
    if d >= 0.0 {
        1.0 / (1.0 + 0.9 * d)
    } else {
        1.0 / (1.0 + 0.92 * d.max(-1.0))
    }
}
struct Speck {
    a: f64,
    r: f64,
    v: f64,
    len: f64,
    dot: bool,
}
pub struct Focus {
    under: Poster,
    song: u64,
    z: Vec<f64>,
    col: Vec<i32>,
    cz: f64,
    vz: f64,
    kx: f64,
    vk: f64,
    at: f64,
    live: bool,
    last: usize,
    surge: f64,
    specks: Vec<Speck>,
    r: Dice,
}
impl Focus {
    pub fn new() -> Focus {
        Focus {
            under: Poster::new(true),
            song: 0,
            z: vec![],
            col: vec![],
            cz: 0.0,
            vz: 0.0,
            kx: 0.0,
            vk: 0.0,
            at: 0.0,
            live: false,
            last: usize::MAX,
            surge: 0.0,
            specks: vec![],
            r: Dice(7),
        }
    }
    fn speck(r: &mut Dice, any: bool) -> Speck {
        Speck {
            a: r.f() * std::f64::consts::TAU,
            r: if any { r.f() } else { r.f() * 0.12 },
            v: 0.10 + r.f() * 0.22,
            len: 0.02 + r.f() * 0.07,
            dot: r.f() < 0.35,
        }
    }
    fn wx(&self, i: usize, w: f64) -> f64 {
        ((self.col[i] - 1) as f64 * 0.125 + ((h(i) >> 12 & 255) as f64 / 255.0 - 0.5) * 0.02) * w
    }
    /// Where word `i` is on the screen at this scale.
    fn put(&self, i: usize, w: f64, hh: f64, sc: f64) -> (f64, f64) {
        let hy = hh * 0.46 + ((h(i) >> 20 & 255) as f64 / 255.0 - 0.5) * 0.04 * hh;
        let vy = hh * 0.18;
        (w * 0.52 + (self.wx(i, w) - self.kx) * sc, vy + (hy - vy) * sc)
    }
}
impl Show for Focus {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        self.under.draw(cv, x);
        let (w, hh) = (x.w, x.h);
        let s = x.song;
        if self.song != s.id {
            self.song = s.id;
            self.live = false;
            self.last = usize::MAX;
            self.z = vec![0.0];
            self.col = vec![];
            for i in 1..s.words.len() {
                let more = if s.line_of[i] != s.line_of[i - 1] {
                    if s.words[i].a - s.words[i - 1].b > 700.0 {
                        0.9
                    } else {
                        0.3
                    }
                } else {
                    0.0
                };
                self.z.push(self.z[i - 1] + 1.0 + more);
            }
            for k in 0..s.words.len() {
                let v = h(k + 101);
                let c = if k == 0 {
                    if v % 2 == 0 {
                        0
                    } else {
                        2
                    }
                } else if self.col[k - 1] == 1 {
                    if (v >> 3) & 1 == 0 {
                        0
                    } else {
                        2
                    }
                } else if v % 5 == 0 {
                    1
                } else {
                    2 - self.col[k - 1]
                };
                self.col.push(c);
            }
        }
        let Some(cur) = s.at(x.p) else { return };
        let q = &s.words[cur];
        let gone = x.p - q.b - 2200.0;
        let fade = if gone > 0.0 { 1.0 - ease(gone / 900.0) } else { 1.0 };
        if fade <= 0.01 {
            return;
        }
        let dt = x.dt.min(0.05);
        if cur != self.last {
            self.last = cur;
            self.surge = 1.0;
        }
        let (bass, beat) = (x.ex.level.bass.clamp(0.0, 1.0), x.ex.level.beat.clamp(0.0, 1.0));
        // thin streaks of light flying past
        if self.specks.is_empty() {
            for _ in 0..56 {
                let p = Self::speck(&mut self.r, true);
                self.specks.push(p);
            }
        }
        self.surge = (self.surge - dt * 1.6).max(0.0);
        let speed = 1.0 + self.surge * 5.0 + beat * 1.5;
        let (ox, oy, rr) = (w * 0.5, hh * 0.47, w.hypot(hh) * 0.5);
        for i in 0..56 {
            let r1 = self.specks[i].r + self.specks[i].v * speed * dt;
            if r1 > 1.05 {
                self.specks[i] = Self::speck(&mut self.r, false);
                continue;
            }
            let p = &mut self.specks[i];
            p.r = r1;
            let (sa, ca) = p.a.sin_cos();
            let a = (r1 * 1.8).min(1.0) * (1.0 - ((r1 - 0.8) / 0.25).clamp(0.0, 1.0)) * (0.4 + 0.08 * beat + 0.15 * self.surge) * fade;
            if a <= 0.02 {
                continue;
            }
            let e = (ox + ca * r1 * rr, oy + sa * r1 * rr);
            if p.dot {
                let d = 1.2 + r1 * 1.6;
                cv.dot(e.0, e.1, d, d, Col::WHITE.a(a));
            } else {
                let b = (r1 - p.len * (1.0 + self.surge * 3.0) * r1.max(0.4)).max(0.0);
                cv.line((ox + ca * b * rr, oy + sa * b * rr), e, 1.3, Col::WHITE.a(a));
            }
        }
        // the camera: a spring that catches up faster when the words come fast
        let next = s.words.get(cur + 1);
        let out =
            if next.is_none_or(|n| s.line_of[cur + 1] != s.line_of[cur] && n.a - q.b > 700.0) { ease((x.p - q.b - 420.0) / 700.0) } else { 0.0 };
        let (tz, tk) = (self.z[cur] + out * 0.8, self.wx(cur, w));
        if !self.live || (tz - self.cz).abs() > 7.0 || (x.p - self.at).abs() > 2500.0 {
            self.cz = tz;
            self.vz = 0.0;
            self.kx = tk;
            self.vk = 0.0;
            self.live = true;
        }
        self.at = x.p;
        let om = 6.4 + 3.0 * ((380.0 - (q.b - q.a)) / 380.0).clamp(0.0, 1.0);
        let n = (dt / 0.012).ceil().max(1.0);
        let sd = dt / n;
        for _ in 0..n as usize {
            self.vz += (-2.0 * om * self.vz - om * om * (self.cz - tz)) * sd;
            self.cz += self.vz * sd;
            self.vk += (-2.0 * om * self.vk - om * om * (self.kx - tk)) * sd;
            self.kx += self.vk * sd;
        }
        let ac = if x.cover.is_some() { x.ex.glow[0] } else { x.pal[0] };
        let tint = Col::WHITE.mix(ac, 0.12);
        let size = hh * 0.12;
        let moving = (self.vz.abs() / 5.0).min(1.0) * 0.5;
        let lift = 0.7 + bass * 0.10;
        for i in (cur.saturating_sub(2)..(cur + 7).min(s.words.len())).rev() {
            let d = self.z[i] - self.cz;
            if d > 4.6 {
                continue;
            }
            let mut al = if d > 1.0 {
                lerp(0.62, 0.30, ((d - 1.0) / 3.0).min(1.0))
            } else if d > 0.0 {
                lerp(1.0, 0.62, d)
            } else {
                1.0 - ease(-d / 0.38)
            };
            if d > 3.6 {
                al *= 4.6 - d;
            }
            al *= fade * if i > cur { 0.85 } else { 1.0 };
            if al <= 0.01 {
                continue;
            }
            let hero = i == cur;
            let streak = if d < 0.0 {
                (-d * 2.2 + 0.1).min(1.0) * 0.8
            } else if hero {
                moving * 0.5
            } else {
                0.0
            };
            let sh = cv.g.shape(Font::Pop, &s.words[i].t);
            let fit = (w * 0.86 / (sh.w * size / 100.0).max(1.0)).min(1.0);
            let sc = persp(d);
            let k = size / 100.0 * fit;
            let at = |sc: f64, dy: f64| {
                let (px, py) = self.put(i, w, hh, sc);
                Mat::mv(-sh.w / 2.0, sh.drop).then(Mat::sc(k * sc, k * sc)).then(Mat::mv(px, py + dy))
            };
            if (0.0..0.6).contains(&d) {
                cv.fade(al * (1.0 - d / 0.6) * (0.5 + bass * 0.2));
                cv.push(at(sc, 0.0));
                cv.halo(&sh, 2200.0 / size, ac.a(0.086 * lift));
                cv.pop();
                cv.unfade();
            }
            if streak > 0.04 {
                for g in (0..6).rev() {
                    let f = g as f64 / 5.0;
                    cv.fade(al * (1.0 - f) * (0.30 + 0.12 * (1.0 - f)));
                    cv.push(at(sc * (1.0 - f * streak * 0.40), 0.0));
                    cv.shape(&sh, tint);
                    cv.pop();
                    cv.unfade();
                }
                al *= (1.0 - streak * 0.8).max(0.3);
            }
            if al > 0.06 && sc > 0.35 {
                let (px, py) = self.put(i, w, hh, sc);
                let (rx, ry) = ((sh.w * k * sc * 0.62).max(40.0), (size * 1.5 * sc * 1.05).max(30.0));
                let a = al * if hero { 0.47 } else { 0.28 };
                cv.pool(px, py, rx, ry, Col::BLACK, a);
                for (n, a) in [(1.0, 0.55), (2.0, 0.28)] {
                    cv.fade(al * a);
                    cv.push(at(sc, size * 0.035 * n * sc));
                    cv.shape(&sh, Col::BLACK);
                    cv.pop();
                    cv.unfade();
                }
            }
            cv.fade(al);
            cv.push(at(sc, 0.0));
            cv.shape(&sh, if hero || d < 0.0 { tint } else { Col::WHITE });
            cv.pop();
            cv.unfade();
            if hero {
                if let Some(e) = s.emoji[i].filter(|_| x.ex.set.on("EmojisEnabled", true)) {
                    let a = ease((x.p - q.a - 160.0) / 260.0) * fade * (1.0 - out);
                    let (px, py) = self.put(i, w, hh, sc);
                    let hgt = size * 1.5 * fit * sc;
                    let es = hgt * 0.5 * lerp(0.6, 1.0, a);
                    cv.emoji(e, px + sh.w * k * sc / 2.0 + es * 0.6, py - hgt * 0.55 + es / 2.0, es / 100.0, a, 0.0);
                }
            }
        }
    }
}
