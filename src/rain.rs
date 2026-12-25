//! Rain on a window: every drop is followed from where it lands: it grows, slides, meets others and leaves a trail. What comes out is a map
//! of the water: how thick it is at each point (blue) and where the light passing through comes from (red, green).

use crate::gfx::*;

use std::sync::{
    atomic::{AtomicBool, Ordering::Relaxed},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
struct Drop_ {
    x: f64,
    y: f64,
    r: f64,
    vy: f64,
    vx: f64,
    wide: f64,
    trail: f64,
    stick: f64,
    a2: (f64, f64),
    a3: f64,
    wob: f64,
    ph: f64,
    last: [f64; 4],
    tiles: Option<[i32; 4]>,
    dead: bool,
}
struct Form {
    rx: f64,
    up: f64,
    down: f64,
    r: [i32; 4],
    t: [i32; 4],
}
const TS: i32 = 16;
const EXT: f64 = 1.5;
pub struct Sim {
    pub w: i32,
    pub h: i32,
    pub map: Vec<u8>,
    cov: Vec<[f32; 3]>,
    mist: Vec<[f32; 3]>,
    wet: Vec<f32>,
    drops: Vec<Drop_>,
    seed: u64,
    t: f64,
    spawn: f64,
    fine: f64,
    dry: f64,
    until: f64,
    boost: f64,
    s: f64,
    tw: i32,
    th: i32,
    dirty: Vec<bool>,
    all: bool,
    /// the squares drawn again in the last step
    pub fresh: Vec<usize>,
    band: i32,
}
impl Sim {
    pub fn new(w: i32, h: i32) -> Sim {
        let (w, h) = (w.max(64), h.max(64));
        let n = (w * h) as usize;
        let (tw, th) = ((w + TS - 1) / TS, (h + TS - 1) / TS);
        let mut m = Sim {
            w,
            h,
            map: vec![0; n * 4],
            cov: vec![[0.0; 3]; n],
            mist: vec![[0.0; 3]; n],
            wet: vec![0.0; n],
            drops: vec![],
            seed: 0x9E3779B97F4A7C15,
            t: 0.0,
            spawn: 0.0,
            fine: 0.0,
            dry: 0.0,
            until: -1.0,
            boost: 0.0,
            s: h as f64 / 540.0,
            tw,
            th,
            dirty: vec![false; (tw * th) as usize],
            all: true,
            fresh: vec![],
            band: 0,
        };
        for _ in 0..n / 150 {
            m.haze();
        }
        for _ in 0..70 {
            let (x, y, r) = (m.rnd(0.0, w as f64), m.rnd(0.0, h as f64), m.rnd(3.0, 11.0) * m.s);
            m.land(x, y, r);
        }
        m
    }
    fn rnd(&mut self, a: f64, b: f64) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        a + (b - a) * ((self.seed >> 11) as f64 / (1u64 << 53) as f64)
    }
    fn shaped(&mut self, x: f64, y: f64, r: f64, wide: f64, stick: f64, k: f64) -> Drop_ {
        Drop_ {
            x,
            y,
            r,
            wide,
            stick,
            a2: (self.rnd(-0.14, 0.14) * k, self.rnd(-0.14, 0.14) * k),
            a3: self.rnd(-0.09, 0.09) * k,
            ph: self.rnd(0.0, 6.28),
            ..Default::default()
        }
    }
    fn land(&mut self, x: f64, y: f64, r: f64) {
        let (w, s) = (self.rnd(0.88, 1.12), self.t + self.rnd(0.5, 4.0));
        let d = self.shaped(x, y, r, w, s, 1.0);
        self.drops.push(d);
    }
    /// One of the fine droplets that mist the glass; they stay until a drop wipes them away.
    fn haze(&mut self) {
        let (x, y) = (self.rnd(0.0, self.w as f64), self.rnd(0.0, self.h as f64));
        let r = (0.7 + self.rnd(0.0, 1.0).powf(2.2) * 2.4) * self.s;
        let (x0, x1, y0, y1) = ((x - r - 1.0) as i32, (x + r + 1.0) as i32, (y - r - 1.0) as i32, (y + r + 1.0) as i32);
        self.mark(x0, y0, x1, y1);
        for py in y0.max(0)..=y1.min(self.h - 1) {
            for px in x0.max(0)..=x1.min(self.w - 1) {
                let (ex, ey) = (px as f64 + 0.5 - x, py as f64 + 0.5 - y);
                let q = (ex * ex + ey * ey) / (r * r);
                if q >= 1.3 {
                    continue;
                }
                let c = (1.0 - q / 1.3) as f32;
                let c = c * c * 1.5;
                let m = &mut self.mist[(py * self.w + px) as usize];
                if c > m[0] {
                    *m = [c, (-ex / r * 16.0 * self.s) as f32, (-ey / r * 16.0 * self.s) as f32];
                }
            }
        }
    }
    fn mark(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.tiles([(x0 / TS).max(0), (y0 / TS).max(0), (x1 / TS).min(self.tw - 1), (y1 / TS).min(self.th - 1)]);
    }
    fn tiles(&mut self, t: [i32; 4]) {
        for y in t[1]..=t[3] {
            for x in t[0]..=t[2] {
                self.dirty[(y * self.tw + x) as usize] = true;
            }
        }
    }
    fn wipe(&mut self, x: f64, y: f64, r: f64) {
        let (x0, x1, y0, y1) = ((x - r) as i32, (x + r) as i32, (y - r * 1.4) as i32, (y + r) as i32);
        self.mark(x0, y0, x1, y1);
        for py in y0.max(0)..=y1.min(self.h - 1) {
            for px in x0.max(0)..=x1.min(self.w - 1) {
                let (ex, ey) = (px as f64 - x, py as f64 - y);
                if ex * ex + ey * ey * 0.5 < r * r {
                    let i = (py * self.w + px) as usize;
                    self.mist[i][0] = 0.0;
                    let f = (1.0 - ex.abs() / (r * 0.7)).max(0.0) as f32;
                    self.wet[i] = self.wet[i].max(0.12 * f * f * (3.0 - 2.0 * f));
                }
            }
        }
    }
    pub fn step(&mut self, dt: f64, rain: f64, burst: f64) {
        let (dt, s, w, h) = (dt.clamp(0.0, 0.05), self.s, self.w as f64, self.h as f64);
        self.t += dt;
        self.spawn += dt * (7.0 + 9.0 * rain) * (w / (h * 1.78));
        if burst > 0.0 {
            // a knock on the glass: more water lands, and what is there shivers and starts to run
            for _ in 0..(18.0 + 40.0 * burst) as i32 {
                if self.drops.len() < 1500 {
                    let r = self.rnd(0.0, 1.0).powf(2.2) * 7.0 + 1.4;
                    let (x, y) = (self.rnd(0.0, w), self.rnd(-5.0, h * 0.97));
                    self.land(x, y, r * s);
                }
            }
            for _ in 0..(w * h / 900.0 * burst) as i32 {
                self.haze();
            }
            self.until = self.t + 1.0;
            self.boost = self.boost.max(burst);
            let big = 7.5 * s;
            let mut l = std::mem::take(&mut self.drops);
            for d in &mut l {
                let k = burst * self.rnd(0.6, 1.0);
                d.wob = d.wob.max(k * 0.9);
                if d.r > big * 0.55 {
                    d.stick = self.t;
                    d.vy += self.rnd(20.0, 60.0) * s * k * (d.r / big);
                }
            }
            self.drops = l;
        }
        let boost = if self.t < self.until { self.boost * ((self.until - self.t) / 0.4).clamp(0.0, 1.0) } else { 0.0 };
        if boost <= 0.0 {
            self.boost = 0.0;
        }
        while self.spawn >= 1.0 && self.drops.len() < 1500 {
            self.spawn -= 1.0;
            let r = self.rnd(0.0, 1.0).powi(3) * 9.0 + 1.6;
            let (x, y) = (self.rnd(0.0, w), self.rnd(-10.0, h * 0.95));
            self.land(x, y, r * s);
        }
        self.spawn = self.spawn.min(1.0);
        self.fine += dt * (w * h / 2600.0) * (0.5 + 0.7 * rain);
        while self.fine >= 1.0 {
            self.fine -= 1.0;
            self.haze();
        }
        self.dry += dt;
        // the glass dries a strip at a time, all of it once a second, so that no single step has much to do
        while self.dry > 1.0 / self.th as f64 {
            self.dry -= 1.0 / self.th as f64;
            let (k, q) = ((-1.0f64 / 45.0).exp() as f32, (-1.0f64 / 3.0).exp() as f32);
            let y = self.band;
            self.band = (y + 1) % self.th;
            let (a, b) = ((y * TS * self.w) as usize, ((y * TS + TS).min(self.h) * self.w) as usize);
            for m in &mut self.mist[a..b] {
                m[0] = if m[0] * k < 0.3 { 0.0 } else { m[0] * k };
            }
            for v in &mut self.wet[a..b] {
                *v = if *v * q < 0.02 { 0.0 } else { *v * q };
            }
            self.tiles([0, y, self.tw - 1, y]);
        }
        let slide = 7.5 * s * (1.0 - 0.35 * boost);
        let mut l = std::mem::take(&mut self.drops);
        let mut new = vec![];
        let have = l.len();
        for d in &mut l {
            if d.vy < 5.0 * s && d.r > 2.5 * s && d.r < slide * 1.2 {
                d.r += dt * (0.04 + 0.08 * rain) * s * self.rnd(0.0, 1.0);
            }
            if d.r > slide && (self.t > d.stick || boost > 0.3) {
                let pull = (d.r - slide) / (9.0 * s);
                d.vy += (90.0 * pull + 25.0) * s * dt * self.rnd(0.2, 1.8) * (1.0 + 2.2 * boost);
                if boost < 0.2 && self.rnd(0.0, 1.0) < dt * 0.6 / (1.0 + pull) {
                    d.vy *= 0.2;
                    d.stick = self.t + self.rnd(0.05, 0.4) / (1.0 + pull);
                }
                d.vx += self.rnd(-1.0, 1.0) * 25.0 * s * dt;
            }
            d.wob *= (-dt / 0.35).exp();
            d.ph += dt * 26.0 / (d.r / s).max(1.0).sqrt();
            d.vy = (d.vy * 0.35f64.powf(dt)).min(260.0 * s * (1.0 + boost));
            d.vx *= 0.05f64.powf(dt);
            let dy = d.vy * dt;
            d.y += dy;
            d.x += d.vx * dt;
            if dy > 0.01 {
                self.wipe(d.x, d.y, d.r * 0.9);
                if self.t > d.trail && d.vy > 20.0 * s {
                    d.trail = self.t + self.rnd(0.02, 0.08) * (12.0 * s / d.r.max(1.0));
                    let tr = d.r * self.rnd(0.14, 0.34);
                    if tr > 1.2 * s && have + new.len() < 1500 {
                        let (x, y) = (d.x + self.rnd(-0.3, 0.3) * d.r, d.y - d.r * self.rnd(0.9, 1.3));
                        new.push(self.shaped(x, y, tr, 1.0, self.t + 999.0, 0.8));
                        d.r = (d.r * d.r - tr * tr * 0.5).max(0.0).sqrt();
                    }
                }
            }
            if d.y - d.r > h || d.r < 0.7 * s {
                d.dead = true;
            }
        }
        l.append(&mut new);
        l.sort_by(|a, b| a.y.total_cmp(&b.y));
        for i in 0..l.len() {
            if l[i].dead {
                continue;
            }
            for j in i + 1..l.len() {
                if l[j].y - l[i].y > l[i].r + 30.0 * s {
                    break;
                }
                if l[j].dead {
                    continue;
                }
                let (dx, dy, rr) = (l[j].x - l[i].x, l[j].y - l[i].y, (l[i].r + l[j].r) * 0.7);
                if dx * dx + dy * dy > rr * rr {
                    continue;
                }
                let (b, q) = if l[i].r >= l[j].r { (i, j) } else { (j, i) };
                let m = l[q].clone();
                l[q].dead = true;
                let turn = self.rnd(-0.05, 0.05);
                let g = &mut l[b];
                let area = g.r * g.r + m.r * m.r * 0.85;
                g.x = (g.x * g.r + m.x * m.r * 0.5) / (g.r + m.r * 0.5);
                g.vy = g.vy.max(m.vy) + 8.0 * s;
                g.r = area.sqrt().min(26.0 * s);
                g.stick = g.stick.min(self.t);
                g.wob = g.wob.max(0.45);
                g.a2.0 = g.a2.0 * 0.6 + (m.x - g.x) / g.r.max(1.0) * 0.08;
                g.a3 = g.a3 * 0.7 + turn;
                if q == i {
                    break;
                }
            }
        }
        if l.len() > 1350 {
            let mut n = l.len() - 1200;
            for k in 0..l.len() {
                if n == 0 {
                    break;
                }
                let i = k * 7919 % l.len();
                if !l[i].dead && l[i].r < 2.2 * s && l[i].vy < 5.0 * s {
                    l[i].dead = true;
                    n -= 1;
                }
            }
        }
        for d in &l {
            if d.dead {
                if let Some(t) = d.tiles {
                    self.tiles(t);
                }
            }
        }
        l.retain(|d| !d.dead);
        self.render(&mut l);
        self.drops = l;
    }
    fn form(&self, d: &Drop_) -> Form {
        let long = 1.0 + ((d.vy - 30.0 * self.s) / (150.0 * self.s)).clamp(0.0, 0.55);
        let wob = 0.2 * d.wob * d.ph.sin();
        let (rx, up, down) = (d.r * d.wide * (1.0 + wob), d.r * long * 1.05 * (1.0 - wob * 0.8), d.r * 0.92 * (1.0 - wob * 0.8));
        let r = [
            (d.x - rx * EXT - 1.0).floor() as i32,
            (d.y - up * EXT - 1.0).floor() as i32,
            (d.x + rx * EXT + 1.0) as i32,
            (d.y + down * EXT + 1.0) as i32,
        ];
        let c = |v: i32, n: i32| (v / TS).clamp(0, n - 1);
        let mut t = [c(r[0], self.tw), c(r[1], self.th), c(r[2], self.tw), c(r[3], self.th)];
        if r[2] < 0 {
            t[2] = -1;
        }
        if r[3] < 0 {
            t[3] = -1;
        }
        Form { rx, up, down, r, t }
    }
    fn render(&mut self, l: &mut [Drop_]) {
        // only the squares of the map in which something changed are drawn again
        if self.all {
            self.dirty.fill(true);
        }
        let f: Vec<Form> = l.iter().map(|d| self.form(d)).collect();
        for (d, f) in l.iter_mut().zip(&f) {
            let n = [d.x, d.y, d.r, d.wob];
            if d.tiles.is_some()
                && (n[0] - d.last[0]).abs() <= 0.12
                && (n[1] - d.last[1]).abs() <= 0.12
                && (n[2] - d.last[2]).abs() <= 0.06
                && n[3] <= 0.03
                && d.last[3] <= 0.03
            {
                continue;
            }
            if let Some(t) = d.tiles {
                self.tiles(t);
            }
            self.tiles(f.t);
            d.last = n;
            d.tiles = Some(f.t);
        }
        let (w, h) = (self.w, self.h);
        let clean: Vec<usize> = (0..self.dirty.len()).filter(|i| self.dirty[*i]).collect();
        let area = |i: usize| {
            let (x, y) = (i as i32 % self.tw * TS, i as i32 / self.tw * TS);
            (x, y, (x + TS).min(w), (y + TS).min(h))
        };
        for i in &clean {
            let (x0, y0, x1, y1) = area(*i);
            for y in y0..y1 {
                self.cov[(y * w + x0) as usize..(y * w + x1) as usize].fill([0.0; 3]);
            }
        }
        for (d, f) in l.iter().zip(&f) {
            let lens = (d.r * 1.2).min(30.0 * self.s) + 18.0 * self.s;
            for ty in f.t[1]..=f.t[3] {
                for tx in f.t[0]..=f.t[2] {
                    if !self.dirty[(ty * self.tw + tx) as usize] {
                        continue;
                    }
                    for py in f.r[1].max(ty * TS)..=f.r[3].min(ty * TS + TS - 1).min(h - 1) {
                        let ey = py as f64 + 0.5 - d.y;
                        let ny = ey / if ey < 0.0 { f.up } else { f.down };
                        for px in f.r[0].max(tx * TS)..=f.r[2].min(tx * TS + TS - 1).min(w - 1) {
                            let nx = (px as f64 + 0.5 - d.x) / f.rx;
                            let mut q = nx * nx + ny * ny;
                            if q >= EXT * EXT {
                                continue;
                            }
                            if q > 1e-6 {
                                let (c2, s2, c3) = ((nx * nx - ny * ny) / q, 2.0 * nx * ny / q, nx * (nx * nx - 3.0 * ny * ny) / (q * q.sqrt()));
                                let m = 1.0 + d.a2.0 * c2 + d.a2.1 * s2 + d.a3 * c3;
                                q /= m * m;
                                if q >= 1.5625 {
                                    continue;
                                }
                            }
                            let c = (1.0 - q / 1.5625) as f32;
                            let c = c * c * 1.6;
                            let v = &mut self.cov[(py * w + px) as usize];
                            if c > v[0] {
                                v[1] = (-nx * lens) as f32;
                                v[2] = (-ny * lens) as f32;
                            }
                            v[0] = v[0].max(c) + v[0].min(c) * 0.35;
                        }
                    }
                }
            }
        }
        for i in &clean {
            let (x0, y0, x1, y1) = area(*i);
            for y in y0..y1 {
                for i in (y * w + x0) as usize..(y * w + x1) as usize {
                    let (c, m) = (self.cov[i], self.mist[i]);
                    let (mut th, mut ox, mut oy) = if c[0] >= m[0] { (c[0] + m[0] * 0.3, c[1], c[2]) } else { (m[0], m[1], m[2]) };
                    if th < 0.22 && self.wet[i] > th {
                        th = self.wet[i];
                        ox = 0.0;
                        oy = 0.0;
                    }
                    if th <= 0.001 {
                        ox = 0.0;
                        oy = 0.0;
                    }
                    self.map[i * 4..i * 4 + 4].copy_from_slice(&[(th * 160.0) as u8, (128.0 + oy * 2.0) as u8, (128.0 + ox * 2.0) as u8, 255]);
                }
            }
        }
        self.fresh = clean;
        self.all = false;
        self.dirty.fill(false);
    }
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    rain: Mutex<(f64, f64, Option<Instant>)>,
    /// the map, and which of its squares the graphics card hasn't been given yet
    out: Mutex<(Vec<u8>, Vec<bool>)>,
}
/// The rain at work on a thread of its own, and its map on the graphics card.
pub struct Rain {
    s: Arc<Shared>,
    pub map: Tex,
    size: (u32, u32),
    knock: Instant,
    bass: Instant,
}
impl Rain {
    pub fn new(g: &Gfx, w: u32, h: u32) -> Option<Rain> {
        let map = g.texture(w, h).ok()?;
        let s = Arc::new(Shared::default());
        let q = s.clone();
        std::thread::spawn(move || {
            unsafe {
                use windows::Win32::System::Threading::*;
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
            }
            let mut m = Sim::new(w as i32, h as i32);
            let mut t = Instant::now();
            m.step(0.01, 0.4, 0.0);
            *q.out.lock().unwrap() = (m.map.clone(), vec![true; m.dirty.len()]);
            while !q.stop.load(Relaxed) {
                let (rain, burst, asked) = {
                    let mut r = q.rain.lock().unwrap();
                    let v = *r;
                    r.1 = 0.0;
                    v
                };
                if asked.is_none_or(|a| a.elapsed().as_millis() > 300) {
                    std::thread::sleep(Duration::from_millis(60));
                    t = Instant::now();
                    continue;
                }
                let dt = t.elapsed().as_secs_f64();
                t = Instant::now();
                m.step(dt, rain, burst);
                {
                    let mut o = q.out.lock().unwrap();
                    for i in &m.fresh {
                        let (x, y) = (*i as i32 % m.tw * TS, *i as i32 / m.tw * TS);
                        for y in y..(y + TS).min(m.h) {
                            let (a, b) = (((y * m.w + x) * 4) as usize, ((y * m.w + (x + TS).min(m.w)) * 4) as usize);
                            o.0[a..b].copy_from_slice(&m.map[a..b]);
                        }
                        o.1[*i] = true;
                    }
                }
                std::thread::sleep(Duration::from_secs_f64((1.0 / 90.0 - t.elapsed().as_secs_f64()).max(0.001)));
            }
        });
        let now = Instant::now();
        Some(Rain { s, map, size: (w, h), knock: now, bass: now })
    }
    /// True while this map still suits a picture that wants one of `w` by `h`: a change of detail alone doesn't start the rain afresh.
    pub fn suits(&self, w: u32, h: u32) -> bool {
        let (a, b) = (self.size.0 as f64 / self.size.1 as f64, w as f64 / h as f64);
        (a / b - 1.0).abs() < 0.012 && (0.62..1.62).contains(&(self.size.0 as f64 / w as f64))
    }
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
    pub fn tick(&mut self, g: &Gfx, rain: f64, beat: Option<f64>, bass: f64) {
        // a strong beat, or a heavy stretch of bass, knocks on the glass
        let mut b = beat.filter(|b| *b > 0.7).map_or(0.0, |b| 0.6 * b);
        if b == 0.0 && bass > 0.6 && self.bass.elapsed().as_secs_f64() > 1.2 {
            self.bass = Instant::now();
            b = 0.45 * bass;
        }
        if b > 0.0 {
            if self.knock.elapsed().as_secs_f64() < 0.6 {
                b = 0.0;
            } else {
                self.knock = Instant::now();
            }
        }
        {
            let mut r = self.s.rain.lock().unwrap();
            *r = (rain, r.1.max(b), Some(Instant::now()));
        }
        // if the rain is just being written down, last frame's will do: the picture never waits for it
        let Ok(mut o) = self.s.out.try_lock() else { return };
        let (w, h, ts) = (self.size.0 as usize, self.size.1 as usize, TS as usize);
        let tw = w.div_ceil(ts);
        let (map, new) = &mut *o;
        for (y, row) in new.chunks_mut(tw).enumerate() {
            let mut x = 0;
            while x < tw {
                if !row[x] {
                    x += 1;
                    continue;
                }
                // squares close to each other go together
                let (a, mut b) = (x, x + 1);
                while (b..(b + 3).min(tw)).any(|i| row[i]) {
                    b += 1;
                }
                row[a..b].fill(false);
                g.renew(&self.map, map, a * ts, y * ts, (b * ts).min(w), (y * ts + ts).min(h));
                x = b;
            }
        }
    }
}
impl Drop for Rain {
    fn drop(&mut self) {
        self.s.stop.store(true, Relaxed);
    }
}
