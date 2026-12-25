//! Light flow: a sheet of light in the cover's colours that never stops moving, with the cover itself riding on its wave.

use crate::{audio::Level, gfx::*, scene::*, settings::Settings, styles::sm};
use serde_json::Value;

const LOOKS: &str = include_str!("../assets/flow.json");
/// The cover's four telling colours, for the light: the strongest first, none too dark.
pub fn colours(p: &Pic) -> [[f32; 3]; 4] {
    let n = p.w * p.h;
    let pt: Vec<[f32; 3]> = (0..n).map(|i| [p.px[i * 4 + 2] as f32 / 255.0, p.px[i * 4 + 1] as f32 / 255.0, p.px[i * 4] as f32 / 255.0]).collect();
    let d2 = |a: &[f32; 3], b: &[f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>();
    let mut c = vec![pt[n / 2]];
    while c.len() < 4 {
        let far = pt
            .iter()
            .max_by(|a, b| {
                let d = |p: &[f32; 3]| c.iter().map(|q| d2(p, q)).fold(f32::MAX, f32::min);
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        c.push(*far);
    }
    let mut cnt = [0usize; 4];
    for _ in 0..8 {
        let mut s = [[0f32; 3]; 4];
        cnt = [0; 4];
        for p in &pt {
            let k = (0..4).min_by(|a, b| d2(p, &c[*a]).total_cmp(&d2(p, &c[*b]))).unwrap();
            cnt[k] += 1;
            for i in 0..3 {
                s[k][i] += p[i];
            }
        }
        for k in 0..4 {
            if cnt[k] > 0 {
                for i in 0..3 {
                    c[k][i] = s[k][i] / cnt[k] as f32;
                }
            }
        }
    }
    let hi = |c: &[f32; 3]| c[0].max(c[1]).max(c[2]);
    let lo = |c: &[f32; 3]| c[0].min(c[1]).min(c[2]);
    let mut o = [0, 1, 2, 3];
    let score = |k: usize| (hi(&c[k]) - lo(&c[k])) * 1.3 + cnt[k] as f32 / n as f32;
    o.sort_by(|a, b| score(*b).total_cmp(&score(*a)));
    o.map(|k| {
        let m = hi(&c[k]);
        let v = m.max(0.38);
        std::array::from_fn(|i| {
            let x = if m > 1e-4 { c[k][i] * v / m } else { v };
            (v + (x - v) * 1.12).clamp(0.0, 1.0)
        })
    })
}

struct Look1 {
    regs: Vec<[f32; 4]>,
    pace: f64,
    secs: f64,
    start: f64,
    speed: f64,
    phase: f64,
}
/// One of the looks, in these colours, as the numbers the shader takes.
fn make(i: usize, col: Option<&[[f32; 3]; 4]>, one: bool, random: Option<u64>, grain: bool) -> Look1 {
    let all: Value = serde_json::from_str(LOOKS).unwrap();
    let r = &all[i % 12];
    let p = &r["p"];
    let n = |k: &str, d: f64| p[k].as_f64().unwrap_or(d);
    let s = |k: &str| p[k].as_str().unwrap_or("");
    let yes = |k: &str| p[k].as_bool().unwrap_or(true);
    let (mut phase, mut start, mut bend, mut place, mut second) =
        (n("phase", 0.0), r["start"].as_f64().unwrap_or(0.0), n("bend", 50.0), n("position", 50.0), n("secondaryMotion", 38.0));
    let secs = r["duration"].as_f64().unwrap_or(60.0).max(1.0);
    let mut turn = 0;
    if let Some(q) = random {
        let f = |k: u32| (q.rotate_left(k * 11).wrapping_mul(0x9E3779B97F4A7C15) >> 40) as f64 / (1u64 << 24) as f64;
        phase = f(1) * 100.0;
        start = f(2) * secs;
        bend = (bend + f(3) * 16.0 - 8.0).clamp(30.0, 70.0);
        place = (place + f(4) * 12.0 - 6.0).clamp(35.0, 65.0);
        second = (second + f(5) * 16.0 - 8.0).clamp(15.0, 70.0);
        turn = (f(6) * 4.0) as usize;
    }
    let mut c: [[f64; 3]; 4] = std::array::from_fn(|i| std::array::from_fn(|k| p["customColors"][i][k].as_f64().unwrap_or(0.5)));
    let mut bg: [f64; 3] = std::array::from_fn(|k| r["background"][k].as_f64().unwrap_or(0.02));
    if let Some(v) = col {
        for i in 0..4 {
            for k in 0..3 {
                c[i][k] = if one {
                    let m = [1.0, 0.82, 1.12, 0.68][i];
                    (v[0][k] as f64 * m + if m > 1.0 { 0.04 } else { 0.0 }).clamp(0.0, 1.0)
                } else {
                    v[(i + turn) % 4][k] as f64
                };
            }
        }
        bg = std::array::from_fn(|k| 0.014 + c.iter().map(|q| q[k]).sum::<f64>() / 4.0 * 0.075);
    }
    let (mut gs, mut tilt, mut w1a, mut w1f, mut wh, mut ys, mut zoom) = (1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0);
    match s("mode") {
        "diagonal" => tilt = 0.34,
        "edge" => {
            gs = 0.9;
            wh = 0.5;
            ys = 0.62;
            zoom = 0.92;
        }
        "halo" => {
            gs = 0.85;
            w1a = 1.2;
            w1f = 1.3;
            wh = 1.7;
            zoom = 1.55;
        }
        "ripple" => {
            w1a = 1.6;
            w1f = 2.2;
            wh = 0.85;
        }
        _ => {}
    }
    let (mut amp, mut amp2, mut base, mut ph) = ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3]);
    for k in 0..3 {
        let q = c.map(|c| c[k] * 2.0);
        let (l, d) = ((q[0] - q[2]) / 2.0, (q[1] - q[3]) / 2.0);
        amp[k] = l.hypot(d);
        amp2[k] = (q[0] - q[1] + q[2] - q[3]) / 4.0;
        base[k] = q.iter().sum::<f64>() / 4.0;
        ph[k] = (-d).atan2(l);
    }
    let cl = |v: f64| v.clamp(0.0, 1.0);
    let soft = cl(n("softness", 62.0) / 100.0);
    let pts: Vec<f64> = p["path"].as_array().map(|a| a.iter().filter_map(|v| v.as_f64()).collect()).unwrap_or_default();
    let path = s("form") == "path" && pts.len() >= 4;
    let refr = n("refraction", 42.0) / 80.0 * 0.26667;
    let mut g = vec![[0f64; 4]; 65];
    g[0] = [1.0, 1.0, zoom, 0.0];
    g[1] = [
        (50.0 - place) / 100.0 * 1.6 + ys,
        (bend - 50.0) / 50.0 * 0.45 + tilt,
        0.5,
        n("wobble", 42.0) / 21.0 * wh * if s("form") != "flow" && s("form") != "path" { 0.55 } else { 1.0 },
    ];
    g[2] = [3.0 * w1f, second / 100.0 * 0.10526 * w1a, 0.4, -refr];
    g[3] = [-0.7, -0.7, refr, n("chromaSplit", 0.0) / 100.0 * 0.12];
    g[4] = [20.0, 0.104 + soft * 0.014, soft, n("glow", 42.0) / 72.0 * 0.011 * (1.0 + 0.3 * (soft - 0.44))];
    let curve = match s("curve") {
        "arch" => 2.0,
        "cradle" => 5.0,
        "drape" => 4.0,
        "scurve" => 3.0,
        "valley" => 1.0,
        _ => 0.0,
    };
    g[5] = [
        4.0 * 2f64.powf((36.0 - n("height", 50.0)) / 24.0) * gs,
        curve,
        if s("form") == "path" { 0.0 } else { cl(n("curveDepth", 0.0) / 100.0).powf(1.2) * 2.4 },
        cl(n("shading", 0.0) / 100.0),
    ];
    g[6] = [
        n("spread", 70.0) / 58.0 * 3.0,
        1.0,
        (n("lightTravel", 50.0) - 52.0) / 100.0 * std::f64::consts::TAU,
        0.55 + cl(n("saturation", 86.0) / 88.0) * 0.45,
    ];
    let area = match s("effectArea") {
        "bands" => 3.0,
        "core" => 1.0,
        "glow" => 2.0,
        "veil" => 4.0,
        _ => 0.0,
    };
    g[7] = [n("balanceX", 0.0), n("balanceY", 0.0), (n("inset", 0.0).max(0.0) / 40.0).powf(1.6) * 0.25, area];
    let masks: Vec<&Value> =
        if yes("masksEnabled") { p["masks"].as_array().map(|a| a.iter().take(12).collect()).unwrap_or_default() } else { vec![] };
    g[8] = [path as i32 as f64, (pts.len() / 2).min(48) as f64, masks.len() as f64, 0.0];
    let v = |a: [f64; 3]| [a[0], a[1], a[2], 0.0];
    g[9] = v(ph);
    g[10] = v(base);
    g[11] = v(amp);
    g[12] = v(amp2);
    g[13] = [bg[0], bg[1], bg[2], 0.85];
    g[14] = [
        if grain && yes("grainEnabled") { cl(n("grainAmount", 35.0) / 100.0 * 0.8) } else { 0.0 },
        yes("surfaceGrain") as i32 as f64,
        1.6 * (0.5 + n("grainScale", 70.0) / 100.0),
        n("grainSoftness", 50.0) / 100.0,
    ];
    g[15] = [n("grainDistortion", 50.0) / 100.0, n("grainDrift", 35.0) / 100.0, 0.0, 0.0];
    if path {
        for (i, v) in pts.iter().take(96).enumerate() {
            g[17 + i / 4][i % 4] = *v;
        }
    }
    for (i, m) in masks.iter().enumerate() {
        let q = |k: &str| m[k].as_f64().unwrap_or(0.0);
        g[41 + 2 * i] = [q("centerX"), q("centerY"), q("width"), q("height")];
        g[42 + 2 * i] = [q("rotation"), q("blur"), 0.0, 0.0];
    }
    Look1 {
        regs: g.into_iter().map(|r| r.map(|v| v as f32)).collect(),
        pace: r["pace"].as_f64().unwrap_or(0.5),
        secs,
        start,
        speed: n("speed", 3.0),
        phase,
    }
}

pub struct Flow {
    sh: Shaders,
    look: Option<Look1>,
    key: (String, i64, bool, u64, bool),
    roll: u64,
    index: usize,
    t: f64,
    since: f64,
    boost: f64,
    gain: f64,
    beat: f64,
    curve: [Option<Tex>; 2],
    wave: Option<Tex>,
}
impl Default for Flow {
    fn default() -> Flow {
        Flow {
            sh: Shaders::default(),
            look: None,
            key: Default::default(),
            roll: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64),
            index: 99,
            t: 0.0,
            since: 0.0,
            boost: 0.0,
            gain: 1.0,
            beat: 0.0,
            curve: [None, None],
            wave: None,
        }
    }
}
impl Flow {
    pub fn draw(&mut self, g: &Gfx, to: &Tex, k: Option<&Look>, song: &str, dt: f64, l: &Level, set: &Settings, q: f64) -> bool {
        let steps = if q < 0.25 {
            16
        } else if q < 0.5 {
            24
        } else if q < 0.8 {
            30
        } else {
            38
        };
        let grain = set.on("LightFlowShimmer", true) && q >= 0.3;
        let Some(ps) = self.sh.get(g, &format!("flow{steps}{grain}"), || {
            format!("#define STEPS {steps}\n#define GRAIN {}\n{}", grain as i32, include_str!("../shaders/flow.hlsl"))
        }) else {
            return false;
        };
        let (want, one) = (set.int("LightFlowLook", -1), set.int("LightFlowColorMode", 0) == 1);
        let key = (song.to_string(), want, one, k.map_or(0, |k| k.id), grain);
        if key != self.key || self.look.is_none() {
            // a song keeps the look it was given; only its colours come later, with the cover
            let fresh = self.look.is_none() || key.0 != self.key.0 || key.1 != self.key.1;
            if fresh {
                self.roll = self.roll.rotate_left(17).wrapping_mul(0xD1B54A32D192ED03) ^ 0x1234567;
                self.since = 0.0;
                self.t = 0.0;
                let was = self.index;
                self.index = if want >= 0 { want as usize } else { (self.roll >> 33) as usize % 12 };
                if want < 0 && was == self.index {
                    self.index = (was + 5) % 12;
                }
            }
            self.look = Some(make(self.index, k.map(|k| &k.light), one, (want < 0).then_some(self.roll), grain));
            self.key = key;
        }
        let react = set.on("LightFlowAudioReactive", false);
        let s = [0.6, 1.0, 1.5][set.int("LightFlowReactStrength", 1).clamp(0, 2) as usize];
        let go = |c: f64, to: f64, up: f64, down: f64| c + (to - c) * (1.0 - (-dt / if to > c { up } else { down }).exp());
        if react {
            self.boost = go(self.boost, s * (1.9 * l.bass + 0.7 * l.mid + 2.4 * l.beat), 0.09, 0.45);
            self.beat = go(self.beat, l.beat, 0.03, 0.16);
            self.gain = go(self.gain, (0.84 + 0.16 * s.min(1.2) * (0.5 * l.bass + 0.5 * self.beat).clamp(0.0, 1.0)).clamp(0.8, 1.0), 0.06, 0.35);
        } else {
            self.boost = 0.0;
            self.gain = 1.0;
        }
        let v = self.look.as_mut().unwrap();
        self.t += dt * v.pace * (1.0 + self.boost.clamp(0.0, 8.0));
        self.since += dt;
        let t0 = (250.0 * 2f64.powf((60.0 - v.speed.clamp(0.0, 100.0)) / 25.0)).clamp(40.0, 900.0);
        let round = (v.secs * 15.0 / t0).round().clamp(1.0, 200.0);
        let at = (((v.start + self.t) / v.secs).fract() + (v.phase / 100.0).clamp(0.0, 1.0)) * round % 1.0 * 20.0 * std::f64::consts::PI;
        let (w, h) = (to.w as f32, to.h as f32);
        v.regs[0] = [w, h, v.regs[0][2], at as f32];
        v.regs[16] = [0.0, 0.0, w, h];
        g.shade(Some(to), &ps, &v.regs, &[None], false);
        true
    }
    /// Over the light: the cover, bent by the wave behind it, and whatever dims the light.
    pub fn over(&mut self, cv: &mut Cv, k: Option<&Look>, w: f64, h: f64, set: &Settings) {
        let a = sm(self.since / 1.2) * self.gain;
        if a < 0.995 {
            cv.rect(0.0, 0.0, w, h, Col::BLACK.a(1.0 - a));
        }
        if !set.on("LightFlowShowCover", true) {
            return;
        }
        let Some(k) = k else { return };
        let side = w.min(h) * 0.36;
        let s = (side / k.w).min(side / k.h);
        let (cw, ch) = (k.w * s, k.h * s);
        let (x, y) = ((w - cw) / 2.0, (h - ch) / 2.0);
        if let Some(t) = self.wave.as_ref().filter(|_| set.on("LightFlowWave", true)) {
            cv.image(&t.bmp, x, y - ch * 0.22, cw, ch * 1.44, 1.0);
        } else {
            cv.image(&k.cover, x, y, cw, ch, 1.0);
        }
    }
    /// Finds where the bright wave crosses the cover, column by column, and bends the cover's picture along it.
    pub fn bend(&mut self, g: &Gfx, scene: &Tex, k: Option<&Look>, set: &Settings, w: f64, h: f64) {
        if !set.on("LightFlowWave", true) || !set.on("LightFlowShowCover", true) {
            return;
        }
        let Some(k) = k else { return };
        let side = w.min(h) * 0.36;
        let s = (side / k.w).min(side / k.h);
        let (cw, ch) = (k.w * s, k.h * s);
        let r = [((w - cw) / 2.0 / w) as f32, ((h - ch * 1.44) / 2.0 / h) as f32, (cw / w) as f32, (ch * 1.44 / h) as f32];
        let ps: Vec<_> = ["trace", "calm", "warp"]
            .iter()
            .filter_map(|e| self.sh.get(g, e, || format!("#define {}\n{}", e.to_uppercase(), include_str!("../shaders/wave.hlsl"))))
            .collect();
        if ps.len() < 3 {
            self.wave = None;
            return;
        }
        for c in &mut self.curve {
            if c.is_none() {
                *c = g.texture(96, 1).ok();
            }
        }
        let size = ((cw.round() as u32).clamp(32, 1400), ((ch * 1.44).round() as u32).clamp(32, 2000));
        if self.wave.as_ref().is_none_or(|t| (t.w, t.h) != size) {
            self.wave = g.texture(size.0, size.1).ok();
        }
        let ([Some(a), Some(b)], Some(t)) = (&self.curve, &self.wave) else { return };
        g.shade(Some(a), &ps[0], &[r], &[Some(&scene.srv)], false);
        g.shade(Some(b), &ps[1], &[r], &[Some(&a.srv)], false);
        g.shade(Some(t), &ps[2], &[r], &[Some(&b.srv), Some(&k.sharp)], false);
    }
}
