//! What is behind the words.

use crate::{app::Got, art, audio::Level, fetch, film::Film, flow::Flow, gfx::*, lyrics::Track, rain::Rain, settings::Settings, styles::*};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    mpsc::*,
    Arc, Mutex,
};
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Direct3D11::{ID3D11PixelShader, ID3D11ShaderResourceView};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Back {
    Default,
    Black,
    Album,
    Animated,
    LightFlow,
    Afterglow,
    Rain,
    Aurora,
    MilkyWay,
}
impl Back {
    /// True for the ones a shader draws.
    pub fn is_scene(self) -> bool {
        matches!(self, Back::LightFlow | Back::Afterglow | Back::Rain | Back::Aurora | Back::MilkyWay)
    }
    /// How tall a picture is enough for it: soft scenes are drawn smaller and scaled up.
    pub fn lines(self, q: f64) -> f64 {
        match self {
            Back::Afterglow => 540.0,
            Back::Aurora => 420.0 + 420.0 * q,
            Back::Rain => 600.0 + 600.0 * q,
            Back::LightFlow => 380.0 + 700.0 * q,
            _ => 1000.0 + 1160.0 * q,
        }
    }
}

/// Shaders by name, made on a thread of their own so that nothing stops while they are.
#[derive(Default)]
pub struct Shaders {
    have: HashMap<String, Option<ID3D11PixelShader>>,
    wait: HashMap<String, Receiver<Result<Vec<u8>, String>>>,
}
impl Shaders {
    pub fn get(&mut self, g: &Gfx, name: &str, src: impl FnOnce() -> String) -> Option<ID3D11PixelShader> {
        if let Some(s) = self.have.get(name) {
            return s.clone();
        }
        let Some(w) = self.wait.get(name) else {
            let (tx, rx) = channel();
            let s = modern(&src());
            std::thread::spawn(move || {
                let _ = tx.send(compile(&s, "ps", "ps_4_0"));
            });
            self.wait.insert(name.into(), rx);
            return None;
        };
        let r = match w.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return None,
            Err(_) => Err("gave up".into()),
        };
        self.wait.remove(name);
        let s = r.and_then(|c| g.pixel_code(&c));
        if let Err(e) = &s {
            crate::log(&format!("{name}: {e}"));
        }
        self.have.insert(name.into(), s.ok());
        self.have[name].clone()
    }
}

/// A cover, ready to draw in all the ways it is needed.
pub struct Look {
    pub id: u64,
    pub back: ID2D1Bitmap1,
    pub cover: ID2D1Bitmap1,
    pub w: f64,
    pub h: f64,
    pub sharp: ID3D11ShaderResourceView,
    soft: ID3D11ShaderResourceView,
    pub glow: [Col; 4],
    pub light: [[f32; 3]; 4],
}
impl Look {
    pub fn new(g: &Gfx, cover: &Pic, back: &Pic) -> windows::core::Result<Look> {
        static N: AtomicU64 = AtomicU64::new(1);
        let k = (1400.0 / cover.w.max(cover.h) as f64).min(1.0);
        let big = if k < 1.0 { &art::shrink(cover, (cover.w as f64 * k) as usize, (cover.h as f64 * k) as usize) } else { cover };
        let mut s = art::shrink(cover, 256, 256);
        let (w, h) = (s.w, s.h);
        art::blur(&mut s.px, w, h, 9);
        Ok(Look {
            id: N.fetch_add(1, Ordering::Relaxed),
            back: g.bitmap(back)?,
            cover: g.bitmap(big)?,
            w: cover.w as f64,
            h: cover.h as f64,
            sharp: g.picture(big)?,
            soft: g.picture(&s)?,
            glow: art::scene(cover),
            light: crate::flow::colours(&art::shrink(cover, 40, 40)),
        })
    }
}

/// How the night sky lies behind the window at the moment.
#[derive(Clone, Copy, Default, Debug)]
pub struct Sky {
    pub turn: f64,
    pub x: f64,
    pub y: f64,
}
const ZOOM: f64 = 0.82;
const SKY: (f64, f64) = (5120.0, 2880.0);
/// The sky's bright stars where they are on a window of this size, from its middle: x, y, brightness.
pub fn stars(s: &Sky, w: f64, h: f64) -> Vec<(f64, f64, f64)> {
    let b: &[u8] = include_bytes!("../assets/stars.bin");
    let f = |i: usize| f32::from_le_bytes(b[8 + i * 4..12 + i * 4].try_into().unwrap()) as f64;
    let a = w / h;
    let k = (w / SKY.0).max(h / SKY.1);
    let (sx, sy) = (SKY.0 * k / w, SKY.1 * k / h);
    let (sn, c) = (-s.turn).sin_cos();
    (0..(b.len() - 8) / 12)
        .map(|i| {
            let (px, py) = (0.5 + (f(i * 3) / SKY.0 - 0.5) * sx, 0.5 + (f(i * 3 + 1) / SKY.1 - 0.5) * sy);
            let (qx, qy) = ((px - 0.5) * a, py - 1.35);
            let (ux, uy) = (0.5 + (c * qx - sn * qy) / a, 1.35 + sn * qx + c * qy);
            ((ux - s.x - 0.5) / ZOOM * w, (uy - s.y - 0.5) / ZOOM * h, f(i * 3 + 2))
        })
        .collect()
}

type Badge = Arc<Mutex<(String, String, Option<Instant>)>>;
pub struct Scenes {
    sh: Shaders,
    none: Tex,
    energy: f64,
    bass: f64,
    rainy: f64,
    beat: (f64, Option<f64>),
    rain: Option<Rain>,
    flow: Flow,
    mini: Flow,
    song: String,
    night: Option<ID3D11ShaderResourceView>,
    night_rx: Option<Receiver<Pic>>,
    nb: f64,
    flash: f64,
    high: f64,
    meteor: (f64, f64, f64, f64),
    seed: u64,
    pub sky: Sky,
    pub link: Rc<RefCell<[f64; 4]>>,
    /// the light of the words, softened: near them, and far around
    gleam: Option<[Tex; 4]>,
    /// how strongly the words light up what is behind them
    pub shine: f64,
    /// with a moving cover under the afterglow: half its width and height, as parts of the window's
    pub under: Option<(f64, f64)>,
}
/// The song's moving cover: looks for it, plays it, and draws it.
pub struct Reel {
    tx: Option<(Sender<Got>, isize)>,
    tried: HashSet<String>,
    badge: Badge,
    film: Option<Film>,
    shot: Option<(ID2D1Bitmap1, f64, f64)>,
    glow: [Option<ID2D1Bitmap1>; 2],
    glow_at: Instant,
}
impl Scenes {
    pub fn new(g: &Gfx) -> windows::core::Result<Scenes> {
        let none = g.texture(4, 4)?;
        g.begin(Some(&none), Some(Col::BLACK.a(0.0)));
        g.end()?;
        Ok(Scenes {
            sh: Default::default(),
            none,
            energy: 0.0,
            bass: 0.0,
            rainy: 0.4,
            beat: (0.0, None),
            rain: None,
            flow: Flow::default(),
            mini: Flow::default(),
            song: String::new(),
            night: None,
            night_rx: None,
            nb: 0.0,
            flash: 0.0,
            high: 0.0,
            meteor: (-1.0, 0.0, 0.0, 4.0),
            seed: 0x51F0A3,
            sky: Sky::default(),
            link: Default::default(),
            gleam: None,
            shine: 0.0,
            under: None,
        })
    }
    pub fn song(&mut self, t: &Track) {
        self.song = format!("{}|{}", t.title, t.artist);
    }
    pub fn feel(&mut self, l: &Level, dt: f64) {
        let loud = ((l.bass * 0.6 + l.mid * 0.3 + l.treb * 0.1) * 1.6).clamp(0.0, 1.0);
        self.energy += (loud - self.energy) * (dt * 1.2).min(1.0);
        let b = (l.bass * 1.2).clamp(0.0, 1.0);
        self.bass += (b - self.bass) * (dt * if b > self.bass { 3.0 } else { 0.6 }).min(1.0);
        let r = (0.35 + self.energy * 0.25 + self.bass * 0.15).clamp(0.0, 1.0);
        self.rainy += (r - self.rainy) * (dt * if r > self.rainy { 1.6 } else { 0.5 }).min(1.0);
        self.beat = (l.beat, (l.beat > self.beat.0 + 0.1).then_some(l.beat));
    }
    /// Draws a scene into `to`. The aurora's lake mirrors the words in `words`. False while it is being got ready.
    pub fn shade(
        &mut self,
        g: &Gfx,
        kind: Back,
        to: &Tex,
        look: Option<&Look>,
        words: Option<&Tex>,
        t: f64,
        dt: f64,
        l: &Level,
        set: &Settings,
        q: f64,
    ) -> bool {
        const COMMON: &str = include_str!("../shaders/common.hlsl");
        if kind != Back::Rain {
            self.rain = None;
        }
        if kind == Back::LightFlow {
            let ok = self.flow.draw(g, to, look, &self.song, dt, l, set, q);
            if ok {
                self.flow.bend(g, to, look, set, to.w as f64, to.h as f64);
            }
            return ok;
        }
        let (name, src) = match kind {
            Back::Aurora => ("aurora", include_str!("../shaders/aurora.hlsl")),
            Back::Rain => ("rain", include_str!("../shaders/rain.hlsl")),
            Back::MilkyWay => ("milky way", include_str!("../shaders/milkyway.hlsl")),
            _ => ("afterglow", include_str!("../shaders/afterglow.hlsl")),
        };
        let Some(ps) = self.sh.get(g, name, || format!("{COMMON}{src}")) else { return false };
        let own = [Col::hex(0x5AC8FA), Col::hex(0xAF52DE), Col::hex(0xFF7A90), Col::hex(0x101018)];
        let mut c = look.map_or(own, |k| k.glow);
        if kind == Back::Aurora {
            c = [Col::hex(0x30FF9A).mix(c[0], 0.55), Col::hex(0x8A5CFF).mix(c[1], 0.6), Col::hex(0xFF5C9E).mix(c[2], 0.6), c[3]];
        }
        let v = |c: Col, w: f64| [c.r, c.g, c.b, w as f32];
        let (w, h) = (to.w as f32, to.h as f32);
        let mut regs = vec![
            [w, h, (t % 3600.0) as f32, w / h],
            [l.bass as f32, l.mid as f32, l.treb as f32, l.beat as f32],
            v(c[0], self.energy),
            v(c[1], self.rainy),
            v(c[2], 0.0),
            v(c[3], self.under.is_some() as u8 as f64),
        ];
        regs.resize(11, [0.0; 4]);
        if let (Back::Afterglow, Some(u)) = (kind, self.under) {
            regs[6] = [u.0 as f32, u.1 as f32, 0.0, 0.0];
        }
        let none = self.none.srv.clone();
        let pics: Vec<Option<ID3D11ShaderResourceView>> = match kind {
            Back::Aurora => vec![Some(words.map_or(none, |w| w.srv.clone()))],
            Back::Rain => {
                let mw = ((to.w as f64 / 1.7).round() as u32).clamp(320, 1100) / 4 * 4;
                let mh = ((mw as f64 * h as f64 / w as f64).round() as u32).clamp(180, 1100);
                if self.rain.as_ref().is_none_or(|r| !r.suits(mw, mh)) {
                    self.rain = Rain::new(g, mw, mh);
                }
                let lit = words.is_some_and(|w| self.shine > 0.0 && self.soften(g, w));
                let Some(r) = &mut self.rain else { return false };
                r.tick(g, self.rainy, self.beat.1.take(), self.bass);
                regs[7] = [r.size().0 as f32, r.size().1 as f32, 0.0, 0.0];
                regs[8] = [if lit { self.shine as f32 } else { 0.0 }, 0.0, 0.0, 0.0];
                let l = |i: usize| self.gleam.as_ref().filter(|_| lit).map_or(none.clone(), |g| g[i].srv.clone());
                let (near, far) = (l(0), l(2));
                vec![
                    Some(look.map_or(none.clone(), |k| k.soft.clone())),
                    Some(look.map_or(none.clone(), |k| k.sharp.clone())),
                    Some(r.map.srv.clone()),
                    Some(near),
                    Some(far),
                ]
            }
            Back::MilkyWay => {
                let Some(n) = self.night(g, to.h) else { return false };
                self.nb += (self.bass - self.nb) * (dt * 4.0).min(1.0);
                self.high += ((l.treb * 2.0).clamp(0.0, 1.0) - self.high) * (dt * 5.0).min(1.0);
                let m = &mut self.meteor;
                m.3 -= dt;
                if let Some(b) = self.beat.1.take() {
                    if b > 0.55 {
                        self.flash = self.flash.max(b);
                    }
                    if b > 0.8 && m.0 < 0.0 && m.3 < 0.0 {
                        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                        let r = (self.seed >> 40) as f64 / (1u64 << 24) as f64;
                        *m = (0.0, r, 0.7 + 0.3 * b, 8.0 + 10.0 * (r * 17.0).fract());
                    }
                }
                self.flash *= (-dt / 0.3).exp();
                if m.0 >= 0.0 {
                    m.0 += dt / 0.9;
                    if m.0 > 1.0 {
                        m.0 = -1.0;
                    }
                }
                let s = t % 3600.0;
                self.sky = Sky {
                    turn: 0.055 * (s * 0.045).sin() + 0.025 * (s * 0.0731 + 1.3).sin(),
                    x: 0.025 * (s * 0.031 + 0.4).sin(),
                    y: 0.018 * (s * 0.027).cos(),
                };
                let f = |a: [f64; 4]| a.map(|v| v as f32);
                regs[6] = f([m.0, m.1, m.2, 0.0]);
                regs[7] = f([self.nb * 0.8, self.flash * 0.7, self.high, 0.0]);
                let mut k = self.link.borrow_mut();
                regs[8] = f(*k);
                k[2] *= (-dt / 0.15).exp();
                regs[9] = f([self.sky.turn, self.sky.x, self.sky.y, ZOOM]);
                let z = (w as f64 / SKY.0).max(h as f64 / SKY.1);
                regs[10] = f([SKY.0 * z / w as f64, SKY.1 * z / h as f64, 0.0, 0.0]);
                vec![Some(n)]
            }
            _ => vec![Some(look.map_or(none.clone(), |k| k.soft.clone())), Some(look.map_or(none, |k| k.sharp.clone()))],
        };
        let r: Vec<Option<&ID3D11ShaderResourceView>> = pics.iter().map(|p| p.as_ref()).collect();
        g.shade(Some(to), &ps, &regs, &r, false);
        true
    }
    /// Makes the two soft copies of the words' picture. False while the shader for it is being got ready.
    fn soften(&mut self, g: &Gfx, words: &Tex) -> bool {
        let Some(ps) = self.sh.get(g, "gleam", || include_str!("../shaders/gleam.hlsl").into()) else { return false };
        let size = ((words.w / 4).max(8), (words.h / 4).max(8));
        if self.gleam.as_ref().is_none_or(|t| (t[0].w, t[0].h) != size) {
            let t = |k: u32| g.texture((words.w / k).max(8), (words.h / k).max(8));
            self.gleam = (|| -> windows::core::Result<[Tex; 4]> { Ok([t(4)?, t(4)?, t(32)?, t(32)?]) })().ok();
        }
        let Some(t) = &self.gleam else { return false };
        // from, to, the step across and down in the source's pixels, how many steps to each side, how wide the bell is
        let go = |a: &Tex, b: &Tex, x: f64, y: f64, n: f64, s: f64| {
            g.shade(Some(b), &ps, &[[(x / a.w as f64) as f32, (y / a.h as f64) as f32, n as f32, s as f32]], &[Some(&a.srv)], false)
        };
        go(words, &t[1], 1.0, 1.0, 0.0, 1.0);
        go(&t[1], &t[0], 1.0, 0.0, 4.0, 1.7);
        go(&t[0], &t[1], 0.0, 1.0, 4.0, 1.7);
        go(&t[1], &t[0], 0.0, 0.0, 0.0, 1.0);
        go(&t[0], &t[3], 2.0, 2.0, 0.0, 1.0);
        go(&t[3], &t[2], 1.0, 0.0, 9.0, 4.0);
        go(&t[2], &t[3], 0.0, 1.0, 9.0, 4.0);
        go(&t[3], &t[2], 0.0, 0.0, 0.0, 1.0);
        true
    }
    /// The photograph of the sky, no larger than this screen can show.
    fn night(&mut self, g: &Gfx, h: u32) -> Option<ID3D11ShaderResourceView> {
        if self.night.is_none() {
            if self.night_rx.is_none() {
                let (tx, rx) = channel();
                self.night_rx = Some(rx);
                std::thread::spawn(move || {
                    unsafe {
                        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
                    }
                    if let Ok(p) = decode(include_bytes!("../assets/milkyway.jpg")) {
                        let to = ((h.max(1080) as f64 * 1.45) as usize).min(p.h);
                        let _ = tx.send(if to < p.h { art::shrink(&p, p.w * to / p.h, to) } else { p });
                    }
                });
            }
            if let Ok(p) = self.night_rx.as_ref().unwrap().try_recv() {
                self.night = g.picture(&p).ok();
            }
        }
        self.night.clone()
    }
    /// What lies over a scene but under the words.
    pub fn over(&mut self, cv: &mut Cv, kind: Back, look: Option<&Look>, w: f64, h: f64, set: &Settings) {
        if kind == Back::LightFlow {
            self.flow.over(cv, look, w, h, set);
        }
    }
    /// A preset's small picture of a background; false while it isn't ready.
    pub fn preview(&mut self, g: &Gfx, kind: Back, to: &Tex, look: Option<&Look>, t: f64, l: &Level, pal: &[Col]) -> bool {
        let (w, h) = (to.w as f64, to.h as f64);
        let set = Settings::default();
        let mut ok = true;
        g.begin(Some(to), Some(Col::BLACK));
        let mut cv = Cv::new(g, Mat::ID);
        match kind {
            Back::Default => soft_glow(&mut Cv::new(g, Mat::sc(w / 960.0, w / 960.0)), 960.0, h * 960.0 / w, pal, t),
            Back::Album | Back::Animated => {
                if let Some(k) = look {
                    album(&mut cv, k, w, h, 1.0, h * 0.1, true, if kind == Back::Animated { 1.05 - 0.05 * (t * 0.6).cos() } else { 1.0 });
                } else {
                    soft_glow(&mut cv, w, h, pal, t);
                }
            }
            _ => {}
        }
        let _ = g.end();
        if kind == Back::LightFlow {
            ok = self.mini.draw(g, to, look, "", 1.0 / 60.0, l, &set, 0.45);
            if ok {
                self.mini.bend(g, to, look, &set, w, h);
                g.begin(Some(to), None);
                self.mini.over(&mut Cv::new(g, Mat::ID), look, w, h, &set);
                let _ = g.end();
            }
        } else if kind.is_scene() {
            let (sky, rain) = (self.sky, self.rain.take());
            let under = self.under.take();
            ok = self.shade(g, kind, to, look, None, t, 1.0 / 60.0, l, &set, 0.5);
            (self.sky, self.under) = (sky, under);
            if rain.is_some() {
                self.rain = rain;
            }
        }
        ok
    }
}
impl Reel {
    pub fn new(tx: &Sender<Got>, h: isize) -> Reel {
        Reel {
            tx: Some((tx.clone(), h)),
            tried: HashSet::new(),
            badge: Default::default(),
            film: None,
            shot: None,
            glow: [None, None],
            glow_at: Instant::now(),
        }
    }
    /// Keeps the song's film going, looks for one if there is none yet.
    pub fn play(&mut self, g: &Gfx, t: Option<&Track>, set: &Settings, playing: bool, aspect: f64) {
        let Some(t) = t else {
            self.film = None;
            self.shot = None;
            return;
        };
        let k = fetch::key_of(t);
        let path = set
            .map("AnimatedArtworkVideos")
            .and_then(|m| m.get(&k))
            .and_then(|v| v.as_str())
            .filter(|p| std::path::Path::new(p).exists() || *p == "lyriq:test")
            .map(String::from);
        let shape = (set.num("BackgroundBlurAmount", 0.65), aspect, set.int("BackdropStyle", 0) == 1);
        let q = set.int("ArtworkQuality", 1);
        if let Some(p) = path {
            if self.film.as_ref().is_none_or(|f| f.path != p) {
                self.film = Some(Film::open(&p));
                self.shot = None;
                self.glow = [None, None];
                if fetch::plain(&p) && self.tried.insert(p.clone()) {
                    if let Some((tx, h)) = self.tx.clone() {
                        std::thread::spawn(move || {
                            if let Some(n) = fetch::there_and_back(&p, q) {
                                let _ = tx.send(Got::Video(k, Some(n.to_string_lossy().into_owned())));
                                nudge(h);
                            }
                        });
                    }
                }
            }
        } else {
            self.film = None;
            self.shot = None;
            if set.on("AutoFetchAnimatedArtwork", true) && self.tried.insert(k.clone()) {
                if let Some((tx, h)) = self.tx.clone() {
                    let (a, b, keep, m) = (
                        t.artist.clone(),
                        if t.album.trim().is_empty() { t.title.clone() } else { t.album.clone() },
                        set.int("StorageMode", 0) == 0,
                        self.badge.clone(),
                    );
                    std::thread::spawn(move || {
                        let r = fetch::find(&a, &b, q, keep, &|s| {
                            *m.lock().unwrap() = (k.clone(), s, None);
                            nudge(h);
                        });
                        let _ = tx.send(Got::Video(k, r.map(|p| p.to_string_lossy().into_owned())));
                        nudge(h);
                    });
                }
            }
        }
        if let Some(f) = &self.film {
            f.pause(!playing);
            f.shape(shape);
            if let Some(p) = f.frame() {
                match &self.shot {
                    Some((b, w, h)) if (*w, *h) == (p.w as f64, p.h as f64) => {
                        let _ = unsafe { b.CopyFromMemory(None, p.px.as_ptr() as _, p.w as u32 * 4) };
                    }
                    _ => self.shot = g.bitmap(&p).ok().map(|b| (b, p.w as f64, p.h as f64)),
                }
            }
            if let Some(p) = f.glow() {
                self.glow.swap(0, 1);
                self.glow[1] = g.bitmap(&p).ok();
                self.glow_at = Instant::now();
            }
        }
    }
    pub fn stop(&mut self) {
        self.film = None;
        self.shot = None;
        self.glow = [None, None];
    }
    pub fn playing(&self) -> bool {
        self.shot.is_some() && !self.film.as_ref().is_some_and(|f| f.failed())
    }
    /// Half the film's width and height as parts of a window's, when there is one to show.
    pub fn half(&self, w: f64, h: f64, margin: f64) -> Option<(f64, f64)> {
        let (_, fw, fh) = self.shot.as_ref().filter(|_| self.playing())?;
        let s = ((w - margin * 2.0) / fw).min((h - margin * 2.0) / fh).max(0.0);
        Some((fw * s / 2.0 / w, fh * s / 2.0 / h))
    }
    pub fn found(&mut self, k: &str, f: Option<String>) {
        let mut b = self.badge.lock().unwrap();
        if b.0 == k {
            *b = if f.is_some() { Default::default() } else { (k.into(), "No animated cover found for this album".into(), Some(Instant::now())) };
        }
    }
    /// What the search for a moving cover is doing, for the corner of the window.
    pub fn badge(&self, t: Option<&Track>) -> Option<String> {
        let b = self.badge.lock().unwrap();
        (t.is_some_and(|t| fetch::key_of(t) == b.0) && !b.1.is_empty() && b.2.is_none_or(|t| t.elapsed().as_secs() < 10)).then(|| b.1.clone())
    }
    pub fn film(&self, cv: &mut Cv, k: &Look, w: f64, h: f64, margin: f64, shadow: bool) {
        cv.image(&k.back, 0.0, 0.0, w, h, 1.0);
        if let Some(b) = &self.glow[0] {
            cv.image(b, 0.0, 0.0, w, h, 1.0);
        }
        if let Some(b) = &self.glow[1] {
            cv.image(b, 0.0, 0.0, w, h, if self.glow[0].is_some() { self.glow_at.elapsed().as_secs_f64() / 0.16 } else { 1.0 });
        }
        if let Some((b, fw, fh)) = &self.shot {
            centre(cv, b, *fw, *fh, w, h, 1.0, margin, shadow, 1.0);
        }
    }
}
fn nudge(h: isize) {
    use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
    unsafe {
        let _ = PostMessageW(Some(HWND(h as _)), WM_NULL, WPARAM(0), LPARAM(0));
    }
}

fn centre(cv: &mut Cv, b: &ID2D1Bitmap1, bw: f64, bh: f64, w: f64, h: f64, a: f64, margin: f64, shadow: bool, zoom: f64) {
    let s = ((w - margin * 2.0) / bw).min((h - margin * 2.0) / bh).max(0.0) * zoom;
    let (cw, ch) = (bw * s, bh * s);
    let (x, y) = ((w - cw) / 2.0, (h - ch) / 2.0);
    let m = margin * 0.9;
    if shadow {
        for i in 0..14 {
            let q = m * (1.0 - i as f64 / 14.0);
            cv.rrect(x - q, y - q, cw + q * 2.0, ch + q * 2.0, q + 2.0, Col::BLACK.a(0.042 * a));
        }
    }
    cv.image(b, x, y, cw, ch, a);
    cv.rect(0.0, 0.0, w, h, Col::BLACK.a(0.165 * a));
}
/// The cover, sharp in the middle, over its own blurred picture.
pub fn album(cv: &mut Cv, k: &Look, w: f64, h: f64, a: f64, margin: f64, shadow: bool, zoom: f64) {
    cv.image(&k.back, 0.0, 0.0, w, h, a);
    centre(cv, &k.cover, k.w, k.h, w, h, a, margin, shadow, zoom);
}
/// Two soft pools of the palette's colours that breathe with the words.
pub fn soft_glow(cv: &mut Cv, w: f64, h: f64, pal: &[Col], t: f64) {
    for (i, r) in [375.0, 325.0].into_iter().enumerate() {
        let q = t * 0.23 + i as f64 * 2.6;
        let (x, y, c) = (w / 2.0 + q.sin() * w * 0.16, h / 2.0 + (q * 1.3).cos() * h * 0.14, pal[i % pal.len()]);
        cv.tinted(x, y, r * (1.0 + 0.06 * (t * 0.9 + i as f64).sin()), c, 0.4);
    }
}
