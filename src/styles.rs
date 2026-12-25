//! The lyric styles. Each takes a moment of the song and draws it; the same code runs on the big screen and in the small previews.

use crate::audio::Level;
use crate::gfx::*;
use crate::settings::Settings;
use crate::song::*;
use std::collections::HashMap;
use std::f64::consts::PI;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use Style::*;
pub const ALL: [Style; 32] = [
    FlipBounce,
    Adaptive,
    Glide,
    Cascade,
    Ripple,
    FullWord,
    Perspective,
    Slant,
    Depth,
    Orbit,
    Orb,
    Slot,
    Hinge,
    Twist,
    Needle,
    News,
    Droplet,
    Book,
    Kinetic,
    Focus,
    Poster,
    Liquid,
    LiquidMetal,
    Messages,
    Atelier,
    Code,
    Handwritten,
    Neon,
    Web,
    Branches,
    Constellation,
    King,
];
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Style {
    FlipBounce,
    Adaptive,
    Glide,
    Cascade,
    Ripple,
    FullWord,
    Perspective,
    Slant,
    Depth,
    Orbit,
    Orb,
    Slot,
    Hinge,
    Twist,
    Needle,
    News,
    Droplet,
    Book,
    Kinetic,
    Focus,
    Poster,
    Liquid,
    LiquidMetal,
    Messages,
    Atelier,
    Code,
    Handwritten,
    Neon,
    Web,
    Branches,
    Constellation,
    King,
}

/// Everything a style may look at.
pub struct Cx<'a> {
    pub song: &'a Song,
    pub p: f64,
    pub dt: f64,
    pub now: f64,
    pub w: f64,
    pub h: f64,
    pub c: [Col; 3],
    pub pal: &'a [Col],
    pub chip: bool,
    pub bass: f64,
    pub title: &'a str,
    pub artist: &'a str,
    pub cover: Option<&'a ID2D1Bitmap1>,
    pub clock: &'a (String, String),
    pub ribbon: bool,
    pub dots: bool,
    pub ex: &'a Extra,
}
/// What only a few styles need to know.
#[derive(Clone, Default)]
pub struct Extra {
    pub set: Settings,
    pub level: Level,
    /// the cover's three strongest colours and its darkest
    pub glow: [Col; 4],
    pub time: f64,
    pub playing: bool,
    pub secs: f64,
    pub quality: f64,
    /// with the night sky behind: how it lies, and where a style lights it up (x, y, how strongly, how far the light has come)
    pub sky: Option<crate::scene::Sky>,
    pub link: std::rc::Rc<std::cell::RefCell<[f64; 4]>>,
}
/// A style that lives in a file of its own.
pub trait Show {
    /// Work that needs pictures of its own; comes before the frame is begun. `px` is how many pixels a unit has.
    fn prepare(&mut self, _g: &Gfx, _x: &Cx, _px: f64) {}
    fn draw(&mut self, cv: &mut Cv, x: &Cx);
}

pub const DARK: Col = Col::hex(0x121215);
pub const CHIP: Col = Col { r: 0.063, g: 0.063, b: 0.078, a: 0.6 };

pub fn sm(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
pub fn eoc(x: f64) -> f64 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}
pub fn eob(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.70158 * t * t * t + 1.70158 * t * t
}
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t.clamp(0.0, 1.0)
}
pub fn pw(d: f64, ds: &[f64], vs: &[f64]) -> f64 {
    if d <= ds[0] {
        return vs[0];
    }
    for i in 1..ds.len() {
        if d <= ds[i] {
            return vs[i - 1] + (vs[i] - vs[i - 1]) * (d - ds[i - 1]) / (ds[i] - ds[i - 1]);
        }
    }
    vs[vs.len() - 1]
}
pub fn hash(a: i64, b: i64, c: i64) -> u32 {
    let mut h = (a.wrapping_mul(73856093) as u32) ^ (b.wrapping_mul(19349663) as u32) ^ (c.wrapping_mul(83492791) as u32);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^= h >> 15;
    h = h.wrapping_mul(0x27d4eb2d);
    h ^= h >> 13;
    h
}
pub fn rnd(a: i64, b: i64) -> f64 {
    (hash(a, b, 0) & 0xFFFF) as f64 / 65535.0
}
pub fn jitter(i: i64) -> f64 {
    let x = (i as f64 * 12.9898).sin() * 43758.5453;
    (x - x.floor() - 0.5) * 2.0
}

struct Lay {
    x: Vec<f64>,
    y: Vec<f64>,
    s: Vec<f64>,
    row: Vec<usize>,
}

/// One lyric style at work, with whatever it has to remember from frame to frame.
pub struct Stage {
    style: Style,
    song: u64,
    pos: f64,
    vel: f64,
    live: bool, // where the stream styles are, in words
    orb: [f64; 4],
    cam: HashMap<usize, (f64, f64)>,
    gap: f64,
    news: News,
    book: Book,
    show: Option<Box<dyn Show>>,
    specks: (String, Vec<(f64, f64)>, usize),
}

impl Stage {
    pub fn new(style: Style) -> Stage {
        Stage {
            style,
            song: 0,
            pos: 0.0,
            vel: 0.0,
            live: false,
            orb: [0.0; 4],
            cam: HashMap::new(),
            gap: 0.0,
            news: News::default(),
            book: Book::default(),
            show: crate::shows::make(style),
            specks: Default::default(),
        }
    }
    pub fn style(&self) -> Style {
        self.style
    }
    /// True for the styles that fill the whole screen themselves.
    pub fn covers(style: Style, set: &Settings) -> bool {
        matches!(style, Style::Book | Style::News | Style::Needle) || (style == Style::LiquidMetal && set.int("LiquidBackground", 0) != 3)
    }
    /// True for the styles that move with nothing playing.
    pub fn idles(style: Style) -> bool {
        matches!(style, Style::LiquidMetal | Style::Liquid | Style::Neon | Style::King | Style::Constellation)
    }
    /// How strongly the words light up the drops of the rain: fully when they are lights themselves.
    pub fn shine(style: Style) -> f64 {
        match style {
            Style::Neon => 1.0,
            Style::Constellation | Style::Web | Style::Branches | Style::Orbit | Style::Orb | Style::King | Style::LiquidMetal => 0.9,
            _ => 0.5,
        }
    }
    /// True for the styles that move with the sound.
    pub fn hears(style: Style) -> bool {
        matches!(style, Style::Orb | Style::Poster | Style::Focus | Style::LiquidMetal | Style::Liquid | Style::King | Style::Kinetic)
    }
    /// True when the style shows the song's name itself.
    pub fn has_card(style: Style, set: &Settings, have: bool) -> bool {
        have && (matches!(style, Style::Book | Style::News) || (matches!(style, Style::Poster | Style::Focus) && set.on("PosterCard", true)))
    }

    /// Work that needs pictures of its own; comes before the frame is begun.
    pub fn prepare(&mut self, g: &Gfx, fx: &Fx, x: &Cx, px: f64) {
        if self.song != x.song.id {
            *self = Stage::new(self.style);
            self.song = x.song.id;
        }
        if let Some(s) = &mut self.show {
            return s.prepare(g, x, px);
        }
        match self.style {
            Style::News => self.news.prepare(g, fx, x, px),
            Style::Book => self.book.prepare(g, fx, x, px),
            _ => {}
        }
    }

    pub fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        if let Some(s) = &mut self.show {
            return s.draw(cv, x);
        }
        match self.style {
            Style::Needle => return self.needle(cv, x),
            Style::News => return self.news.draw(cv, x),
            Style::Book => return self.book.draw(cv, x),
            _ => {}
        }
        if x.song.words.is_empty() {
            return;
        }
        cv.marks = x.ex.set.on("EmojisEnabled", true).then(Vec::new);
        cv.push(Mat::mv(x.w / 2.0, x.h / 2.0));
        let gap = x.song.in_gap(x.p);
        match self.style {
            Style::FlipBounce | Style::Adaptive if gap => {} // the dots stand alone
            Style::Glide | Style::Cascade | Style::Ripple | Style::Perspective | Style::Depth | Style::Hinge => self.pages(cv, x),
            Style::Slant => self.slant(cv, x),
            _ => self.stream(cv, x),
        }
        if gap && self.style != Style::Slot && (x.dots || matches!(self.style, Style::FlipBounce | Style::Adaptive)) {
            let y = match self.style {
                Style::FlipBounce | Style::Adaptive | Style::Orbit => 0.0,
                Style::Orb => 0.22,
                Style::FullWord => 0.40,
                Style::Droplet => 0.26,
                _ => 0.34,
            } * x.h;
            for i in 0..3 {
                cv.dot(-40.0 + 40.0 * i as f64, y - (x.now * 4.0 - 0.6 * i as f64).sin().max(0.0) * 12.0, 10.0, 10.0, x.c[0]);
            }
        }
        cv.pop();
        if let Some(m) = cv.marks.take() {
            emojis(cv, x, self.style, &m);
        }
    }

    // ================= a line at a time =================

    fn pages(&mut self, cv: &mut Cv, x: &Cx) {
        let list = if self.style == Style::Perspective { &x.song.verses } else { &x.song.pages };
        let cur = list.partition_point(|g| g.start <= x.p) as i64 - 1;
        for idx in [cur - 1, cur] {
            if idx < 0 {
                continue;
            }
            let i = idx as usize;
            let pg = list[i];
            // a page stays until the next one takes over, then has 380 ms to go
            let exit = if i + 1 < list.len() { pg.exit.max(list[i + 1].start) } else { f64::MAX };
            if x.p >= exit + 380.0 {
                continue;
            }
            let eu = if x.p > exit { ((x.p - exit) / 380.0).clamp(0.0, 1.0) } else { 0.0 };
            let ws = &x.song.words[pg.from..pg.to];
            let n = ws.partition_point(|w| w.a <= x.p);
            if n == 0 {
                continue;
            }
            match self.style {
                Style::Hinge => hinge(cv, x, ws, n, eu),
                Style::Depth if x.ribbon => ribbon(cv, x, ws, n, eu),
                Style::Depth => tunnel(cv, x, ws, n, eu),
                Style::Cascade => cascade(cv, x, ws, n, eu),
                Style::Glide => glide(cv, x, ws, n, eu, i),
                Style::Ripple => ripple(cv, x, ws, n, eu, i),
                _ => self.wall(cv, x, ws, n, eu, i),
            }
        }
    }

    /// Perspective: words stacked on a tilted wall; the camera glides to each new word, which folds down into place.
    fn wall(&mut self, cv: &mut Cv, x: &Cx, ws: &[Word], n: usize, eu: f64, page: usize) {
        let (w, h) = (x.w, x.h);
        let up: Vec<String> = ws.iter().map(|q| q.t.to_uppercase()).collect();
        let hh = h * 0.118;
        let s0 = hh / 100.0;
        let ww: Vec<(f64, f64)> = up
            .iter()
            .map(|t| {
                let q = cv.g.wide(Font::Pop, t);
                let s = s0.min(0.40 * w / q);
                (q * s, s)
            })
            .collect();
        let (mut cx, mut left) = (vec![0.0; ws.len()], 0.0);
        for c in (0..ws.len()).step_by(3) {
            let e = (c + 3).min(ws.len());
            let mx = ww[c..e].iter().map(|q| q.0).fold(0.0, f64::max);
            for i in c..e {
                cx[i] = left + ww[i].0 / 2.0;
            }
            left += mx + hh * 0.5;
        }
        let cy = |i: usize| ((i % 3) as f64 - 1.0) * hh * 1.12;
        let last = n - 1;
        let e = ((x.p - ws[last].a) / 760.0).clamp(0.0, 1.0);
        let (tx, ty) = (cx[last] - (ww[last].0 * 0.5 - w * 0.04), cy(last));
        if self.cam.len() > 6 {
            self.cam.clear();
        }
        let cam = self.cam.entry(page).or_insert((tx, ty));
        let k = 1.0 - (-x.dt * 4.2).exp();
        cam.0 += (tx - cam.0) * k;
        cam.1 += (ty - cam.1) * k;
        let cam = *cam;
        let ((sa, ca), (sb, cb)) = (0.50f64.sin_cos(), (-0.36f64).sin_cos());
        let f = w.max(h) * 1.05;
        let see = |x: f64, y: f64| {
            let (x1, z1) = (x * cb, -x * sb);
            let (y2, z2) = (y * ca - z1 * sa, y * sa + z1 * ca);
            let s = f / (f * 0.35).max(f + z2);
            (x1 * s, y2 * s)
        };
        for i in 0..n {
            let new = i == last;
            let fold = if new { eoc(e).max(0.03) } else { 1.0 };
            let (wx, wy) = (cx[i] - cam.0, cy(i) - cam.1 + hh / 2.0 * (fold - 1.0));
            let (o, a, b) = (see(wx, wy), see(wx + 1.0, wy), see(wx, wy + 1.0));
            let k = ww[i].1;
            let op = if new { sm(e * 2.5) } else { 1.0 } * sm((1.25 - wx.hypot(wy) / (w * 0.95)) / 0.6) * (1.0 - eu);
            if op <= 0.01 || o.0.abs() > w * 0.62 || o.1.abs() > h * 0.62 {
                continue;
            }
            let m = Mat::new((a.0 - o.0) * k, (a.1 - o.1) * k, (b.0 - o.0) * k * fold, (b.1 - o.1) * k * fold, o.0, o.1 - eu * h * 0.03);
            cv.word_m(
                Font::Pop,
                &up[i],
                m,
                op,
                if new {
                    x.c[0]
                } else if i % 2 == 0 {
                    x.c[1]
                } else {
                    x.c[2]
                },
                (x.chip && ww[i].0 > w * 0.12).then_some(CHIP),
            );
        }
    }

    // ================= an endless stream of words =================

    fn follow(&mut self, target: f64, dt: f64, k: f64, c: f64) {
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.vel += ((target - self.pos) * k - self.vel * c) * h;
            self.pos += self.vel * h;
        }
    }

    fn slant(&mut self, cv: &mut Cv, x: &Cx) {
        let ws = &x.song.words;
        let at = x.song.at(x.p).map_or(-1, |i| i as i64);
        let since = if at < 0 { 0.0 } else { x.p - ws[at as usize].a };
        let target = at.max(0) as f64;
        if !self.live || (self.pos - target).abs() > 5.0 {
            self.pos = target;
            self.vel = 0.0;
            self.live = true;
        }
        self.follow(target, x.dt.min(0.05), 121.0, 22.0);
        let (size, pitch) = (x.h * 0.20, x.h * 0.207);
        cv.push(Mat::new(0.94, -0.20, 0.30, 0.92, 0.0, 0.0));
        for i in (self.pos as i64 - 4).max(0)..=(at + 1).min(ws.len() as i64 - 1) {
            let y = (i as f64 - self.pos) * pitch;
            let far = (1.0 - y.abs() / (x.h * 0.85)).clamp(0.0, 1.0);
            let shown = if i > at {
                0.16
            } else if i == at {
                0.16 + 0.84 * (since / 180.0).min(1.0)
            } else if i == at - 1 {
                1.0 - 0.62 * (since / 260.0).min(1.0)
            } else {
                0.38
            };
            let s = cv.g.shape(Font::Pop, &ws[i as usize].t);
            let k = size.min(x.w * 0.72 / s.w * 100.0) / 100.0;
            let fold = if i == at { 1.0 - 0.75 * (-since * 0.009).exp() * (since * 0.012).cos() * (-since / 500.0).exp() } else { 1.0 };
            cv.fade(shown * far);
            cv.push(Mat::new(
                k,
                0.0,
                0.0,
                k * fold,
                if i % 2 == 0 { -0.05 } else { 0.058 } * x.w - s.w * k / 2.0,
                y - size * 0.35 * (1.0 - fold) + 35.0 * k * fold,
            ));
            cv.shape(&s, x.c[0]);
            cv.pop();
            cv.unfade();
        }
        cv.pop();
    }

    fn stream(&mut self, cv: &mut Cv, x: &Cx) {
        let ws = &x.song.words;
        let ni = x.song.at(x.p).unwrap_or(0);
        let t = ni as f64;
        let far = if self.style == Style::FlipBounce { 3.5 } else { 8.0 };
        if !self.live || (t - self.pos).abs() > far {
            self.pos = t;
            self.vel = 0.0;
            self.live = true;
        } else {
            match self.style {
                Style::FlipBounce => {
                    let gap = if ni > 0 { ws[ni].a - ws[ni - 1].a } else { 600.0 };
                    let o = lerp(36.0, 21.0, (gap - 150.0) / 600.0);
                    self.follow(t, x.dt.min(0.05), o * o, 1.48 * o);
                }
                Style::Slot => self.follow(t, x.dt, 520.0, 28.0),
                Style::Orbit => {
                    self.follow(t, x.dt, 64.0, 16.0);
                    self.pos = self.pos.max(t - 1.6);
                }
                _ => self.pos += (t - self.pos) * (1.0 - (-x.dt * 8.5).exp()),
            }
        }
        match self.style {
            Style::FlipBounce => self.flip(cv, x),
            Style::Adaptive => adaptive(cv, x, ni),
            Style::Slot => self.reel(cv, x, ni),
            Style::Orbit => self.orbit(cv, x, ni),
            Style::Orb => self.ball(cv, x, ni),
            Style::Twist => self.twist(cv, x, ni),
            Style::FullWord => full(cv, x, ni),
            _ => droplet(cv, x),
        }
    }

    fn flip(&mut self, cv: &mut Cv, x: &Cx) {
        // each word's place follows from the distance to it alone, so nothing pops in or out while the spring settles around a word
        if (self.pos - self.pos.round()).abs() < 0.0015 && self.vel.abs() < 0.02 {
            self.pos = self.pos.round();
            self.vel = 0.0;
        }
        let pos = self.pos.clamp(-0.45, x.song.words.len() as f64 - 0.55);
        let mid = pos.round() as i64;
        let pal = |k: usize| x.pal[k % x.pal.len()];
        for wi in mid - 2..=mid + 2 {
            if wi < 0 || wi as usize >= x.song.words.len() {
                continue;
            }
            let off = wi as f64 - pos;
            let d = off.abs();
            let s = (PI * (pos - pos.floor())).sin();
            let fold = 1.0 - 0.9 * s * s;
            let sc = (140.0 - d * 70.0).max(50.0) / 100.0 * (1.0 + jitter(wi * 7 + 3) * 0.16);
            let o = off.clamp(-1.0, 1.0);
            let c = if o <= 0.0 { pal(1).mix(pal(0), o + 1.0) } else { pal(0).mix(pal(2), o) };
            // the outermost words fade in and out as they come and go
            let op = (1.0 - d * 0.55).max(0.08) * (1.0 - sm((d - 1.05) / 0.4));
            let word = &x.song.words[wi as usize].t;
            cv.word(Font::Pop, word, jitter(wi) * d * 200.0, off * 230.0, sc, sc * fold, 0.0, 0.0, op, c, x.chip.then_some(CHIP));
        }
    }

    fn orbit(&mut self, cv: &mut Cv, x: &Cx, ni: usize) {
        let (w, h) = (x.w, x.h);
        let (rx, ry) = (w * 0.39, h * 0.274);
        let ws = &x.song.words;
        cv.push(Mat::rot(-10.0));
        cv.ring(0.0, 0.0, rx, ry, 2.0, x.c[1].a(0.29));
        let a = ((x.p / 5200.0).rem_euclid(1.0) + 0.82) * 2.0 * PI;
        let r = (h * 0.016).max(6.0) / 2.0;
        cv.dot(a.cos() * rx, a.sin() * ry, r, r, x.c[0]);
        cv.pop();
        let (st, ct) = (-10f64).to_radians().sin_cos();
        for i in ni.saturating_sub(5)..=(ni + 4).min(ws.len() - 1) {
            let d = i as f64 - self.pos;
            let ad = d.abs();
            if ad > 3.4 {
                continue;
            }
            let k = sm(ad.min(1.0));
            let a = PI / 2.0 + d * 0.92;
            let front = (a.sin() + 1.0) / 2.0;
            let wd = cv.g.wide(Font::Pop, &ws[i].t);
            let (big, small) = ((h * 0.0020).min(0.52 * w / wd), (h * (0.048 + 0.030 * front) / 100.0).min(0.16 * w / wd));
            let sc = big + (small - big) * k;
            let (x0, y0) = (-a.cos() * rx * k, a.sin() * ry * k);
            let op = (1.0 + (0.45 * front - 0.70) * k) * sm((3.4 - ad) / 0.5);
            cv.word(
                Font::Pop,
                &ws[i].t,
                x0 * ct - y0 * st,
                x0 * st + y0 * ct,
                sc,
                sc,
                -10.0 * k,
                0.0,
                op,
                if ad < 0.5 { x.c[0] } else { x.c[1] },
                (x.chip && ad < 0.5).then_some(CHIP),
            );
        }
    }

    fn reel(&mut self, cv: &mut Cv, x: &Cx, ni: usize) {
        const A: [f64; 4] = [0.0, 1.0, 2.0, 3.0];
        let (h, ws) = (x.h, &x.song.words);
        let resting = x.dots && x.song.in_gap(x.p);
        self.gap = (self.gap + if resting { x.dt } else { -x.dt } / 0.35).clamp(0.0, 1.0);
        let g = sm(self.gap);
        let blur = (self.vel.abs() / 6.0).min(1.0);
        let cur = if x.p >= ws[ni].a { ni as f64 } else { ni as f64 - 1.0 };
        for i in ni.saturating_sub(4)..=(ni + 4).min(ws.len() - 1) {
            let fi = i as f64;
            let mut d = self.pos - fi;
            if g > 0.001 {
                let dg = if fi <= cur { cur - fi + 1.0 } else { cur - fi };
                d += (dg - d) * g;
            }
            let ad = d.abs();
            if ad > 3.0 {
                continue;
            }
            let t = ws[i].t.to_uppercase();
            let sc = (h * 0.0013).min(0.80 * x.w / cv.g.wide(Font::Pop, &t)) * pw(ad, &A, &[1.0, 0.56, 0.38, 0.25]);
            let y = -d.signum() * pw(ad, &A, &[0.0, 0.185, 0.29, 0.34]) * h;
            let op = pw(ad, &A, &[1.0, 0.85, 0.30, 0.0]);
            let c = if ad < 0.5 { x.c[0] } else { x.c[2] };
            if blur > 0.12 {
                cv.word(
                    Font::Pop,
                    &t,
                    0.0,
                    y + h * 0.05 * blur * self.vel.signum(),
                    sc,
                    sc * (1.0 + 0.1 * blur),
                    0.0,
                    0.0,
                    op * 0.35 * blur,
                    c,
                    None,
                );
            }
            cv.word(Font::Pop, &t, 0.0, y, sc, sc, 0.0, 0.0, op, c, (x.chip && ad < 0.5).then_some(CHIP));
        }
        if g > 0.001 {
            let k = h * 0.0013 * (0.9 + (x.now * 2.38).sin() * 0.03);
            cv.word(Font::Pop, "\u{2022} \u{2022} \u{2022}", 0.0, 0.0, k, k, 0.0, 0.0, g, x.c[0], x.chip.then_some(CHIP));
        }
    }

    fn twist(&mut self, cv: &mut Cv, x: &Cx, ni: usize) {
        for i in ni.saturating_sub(1)..=ni {
            let q = &x.song.words[i];
            let new = i == ni;
            let g = if new { 0.0 } else { sm(self.pos - i as f64) };
            let k = (x.h * 0.0019).min(0.64 * x.w / cv.g.wide(Font::Pop, &q.t)) * lerp(1.0, 0.36, g);
            let y = lerp(x.h * 0.03, -x.h * 0.17, g);
            let e = if new { ((x.p - q.a) / 720.0).clamp(0.0, 1.0) } else { 1.0 };
            let op = lerp(1.0, 0.5, g) * (e * 4.0).min(1.0);
            let c = x.c[0].mix(x.c[1], g);
            let cs = ((1.0 - eoc(e)) * PI / 2.0).cos().max(0.03);
            let sway = if new { (x.p / 1100.0).sin() * 0.8 * sm(e) } else { 0.0 };
            let deep = k * 16.0 * (1.0 - g) * cs;
            if g < 0.95 {
                for l in (1..=6).rev() {
                    let f = l as f64 / 6.0;
                    cv.word(Font::Pop, &q.t, deep * f * 0.6, y + deep * f * 0.6, k * cs, k, -2.0, 0.0, op, c.mix(Col::BLACK, 0.30 + 0.5 * f), None);
                }
            }
            cv.word(Font::Pop, &q.t, 0.0, y, k * cs, k, -2.0 + sway, 0.0, op, c, None);
        }
    }

    /// Orb: words on the inside of a glass ball that rolls a new way for every set of one or two words.
    fn ball(&mut self, cv: &mut Cv, x: &Cx, ni: usize) {
        let (h, ws, sets) = (x.h, &x.song.words, &x.song.pairs);
        let r = h * 0.47;
        cv.glass(0.0, 0.0, r);
        cv.ring(0.0, 0.0, r, r, 2.0, x.c[1].a(0.4));
        let a0 = ((x.p / 7000.0).rem_euclid(1.0) + 0.82) * 2.0 * PI;
        let pt = |k: i32| {
            let a = a0 + 0.11 * 2.0 * PI * k as f64 / 28.0;
            (a.cos() * r, a.sin() * r)
        };
        for k in 0..28 {
            cv.line(pt(k), pt(k + 1), 4.0, x.c[0]);
        }
        for k in [0, 28] {
            let q = pt(k);
            cv.dot(q.0, q.1, 2.0, 2.0, x.c[0]);
        }

        let of = |i: usize| sets.partition_point(|s| s.0 <= i) - 1;
        let soon = if ni + 1 < ws.len() && ws[ni + 1].a - x.p < 140.0 { ni + 1 } else { ni };
        let (t, now, dt) = (of(soon) as f64, of(ni), x.dt.clamp(0.0, 0.05));
        if self.song_new(t) {
            self.orb = [t, 0.0, t, 0.0];
        } else {
            let o = &mut self.orb; // two springs in a row: position and speed of each
            o[1] += (576.0 * (t - o[0]) - 48.0 * o[1]) * dt;
            o[0] += o[1] * dt;
            o[3] += (289.0 * (o[0] - o[2]) - 34.0 * o[3]) * dt;
            o[2] += o[3] * dt;
        }
        let f = self.orb[2];
        for s in (f.floor() as i64 - 2).max(0)..=(f.ceil() as i64 + 2).min(sets.len() as i64 - 1) {
            let d = s as f64 - f;
            let ad = d.abs();
            if ad > 1.5 {
                continue;
            }
            let dk = if d >= 0.0 { s } else { s + 1 };
            let phi = ((dk * 3) % 8) as f64 * PI / 4.0;
            let sg = if d >= 0.0 { 1.0 } else { -1.0 };
            let t = sm(ad.min(1.0));
            let rr = r * t - 14.0 * sm(t);
            let (px, py) = (sg * phi.cos() * rr, -sg * phi.sin() * rr);
            let thin = 1.0 - 0.965 * sm(sm(t));
            let mut tang = if ad < 1e-3 { 0.0 } else { py.atan2(px).to_degrees() + 90.0 };
            if tang > 180.0 {
                tang -= 360.0;
            }
            let (s0, len) = sets[s as usize];
            let cur = s as usize == now;
            let pq = if len < 2 {
                0.0
            } else if (s as usize) < now {
                1.0
            } else if cur && ni == s0 + 1 {
                sm((x.p - ws[ni].a) / 230.0)
            } else {
                0.0
            };
            let rot = tang * t + if cur { 4.0 * (PI * pq).sin() * (1.0 - t) } else { 0.0 };
            let (sr, cr) = rot.to_radians().sin_cos();
            let fade = 1.0 - sm((ad - 1.0) / 0.5);
            let c = x.c[0].mix(x.c[1], t * 0.6).mix(Col::WHITE, t * 0.85);
            for m in 0..len {
                let q = &ws[s0 + m];
                let wide = cv.g.wide(Font::Pop, &q.t);
                let mut k = (h * if len == 2 { 0.0013 } else { 0.0015 }).min((0.62 * x.w).min(0.70 * h) / wide) * (1.0 - 0.5 * t);
                let cap = lerp(1e9, 0.60 * r, sm(t));
                if wide * k > cap {
                    k = cap / wide;
                }
                let row = if len == 2 {
                    if m == 0 {
                        -0.062
                    } else {
                        0.062
                    }
                } else {
                    0.0
                };
                let yr = (row * h - pq * (1.0 - t) * h * 0.052) * (1.0 - 0.5 * t) * thin;
                let (wx, wy) = (px - yr * sr, py + yr * cr);
                let op = fade * lerp(if s0 + m <= ni { 1.0 } else { 0.62 }, 0.9, t);
                if t <= 0.06 {
                    cv.word(Font::Pop, &q.t, wx, wy, k, k * thin, rot, 0.0, op, c, None);
                    continue;
                }
                // towards the rim every letter follows the curve of the glass
                let bend = sm(t) / wx.hypot(wy).max(1.0);
                let all = cv.g.shape(Font::Pop, &q.t).w;
                let mut acc = String::new();
                let mut from = 0.0;
                for l in letters(&q.t) {
                    acc.push_str(&l);
                    let to = cv.g.shape(Font::Pop, &acc).w;
                    let u = ((from + to) / 2.0 - all / 2.0) * k;
                    from = to;
                    let (along, drop) = if bend < 1e-7 { (u, 0.0) } else { ((bend * u).sin() / bend, (1.0 - (bend * u).cos()) / bend) };
                    cv.word(
                        Font::Pop,
                        &l,
                        wx + cr * along - sr * drop,
                        wy + sr * along + cr * drop,
                        k,
                        k * thin,
                        rot + (bend * u).to_degrees(),
                        0.0,
                        op,
                        c,
                        None,
                    );
                }
            }
        }
    }
    fn song_new(&mut self, t: f64) -> bool {
        let n = self.gap == 0.0 || (t - self.orb[2]).abs() > 3.5;
        self.gap = 1.0;
        n
    }

    // ================= Needle =================

    fn needle(&mut self, cv: &mut Cv, x: &Cx) {
        let (w, h, p) = (x.w, x.h, x.p);
        let bass = x.bass.clamp(0.0, 1.0);
        let paper = |cv: &Cv, dark: bool| {
            let (a, b) = if dark { (Col::hex(0x4A4742), Col::hex(0x0B0B0B)) } else { (Col::hex(0xF2F1EE), Col::hex(0xCFCECA)) };
            cv.wash((0.0, 0.0, w, h), (w / 2.0, h / 2.0), (w * 0.85, h * 0.85), &[(0.0, a), (1.0, b)]);
            if dark {
                cv.glow(w / 2.0, h / 2.0, w * 0.6, h * 0.6, 0.05 + 0.06 * bass);
            }
        };
        let tone = |dark: bool| if dark { Col::hex(0xF3F1EA) } else { Col::hex(0x0F1014) };
        let clock = |cv: &mut Cv, dark: bool, a: f64, k: f64| {
            let y = h * 0.05 * if k > 1.0 { 2.2 } else { 1.0 };
            let (big, small) = (h * 0.034 * k, h * 0.0145 * k);
            cv.text_mid(Font::Serif, &x.clock.1, w / 2.0, y + small * 0.7, small, tone(dark).a(a));
            cv.text_mid(Font::Serif, &x.clock.0, w / 2.0, y + small * 1.5 + big * 0.7, big, tone(dark).a(a));
        };
        let thumb = |cv: &Cv| {
            if let Some(b) = x.cover {
                let s = h * 0.05;
                cv.image_round(b, w - s - h * 0.025, h - s - h * 0.025, s, s, s * 0.22, 0.9);
            }
        };
        let flicker = |cv: &Cv, g: f64, seed: i64| {
            if g <= 0.03 {
                return;
            }
            let cell = w / 30.0;
            let rows = (h / cell).ceil() as u32;
            let tick = (p / 55.0) as i64;
            for k in 0..(g * 26.0) as i64 {
                let q = hash(seed * 131 + k, tick, 0);
                let c = [0xDDDDDA, 0xC3C3C1, 0x9A9A9B, 0xB7CDE4][((q >> 20) % if (q >> 26) & 7 == 0 { 4 } else { 3 }) as usize];
                cv.rect(
                    (q % 30) as f64 * cell,
                    ((q >> 8) % rows) as f64 * cell,
                    (3 + (q >> 16) % 9) as f64 * cell,
                    cell,
                    Col::hex(c).a(0.18 + 0.3 * g),
                );
            }
        };
        let lines = &x.song.lines;
        let at = x.song.line_at(p);
        let rest = match at {
            None => true,
            Some(i) => p > lines[i].b + 1500.0 && lines.get(i + 1).map_or(true, |n| n.a - p > 900.0),
        };
        if rest {
            paper(cv, false);
            clock(cv, false, 0.5, 2.6);
            if let Some(b) = x.cover {
                let s = h * 0.34;
                let (bx, by) = ((w - s) / 2.0, h * 0.3);
                cv.wash(
                    (bx - s * 0.2, by - s * 0.1, s * 1.4, s * 1.4),
                    (w / 2.0, by + s * 0.6),
                    (s * 1.05, s * 1.05),
                    &[(0.0, Col::BLACK.a(0.27)), (0.66, Col::BLACK.a(0.0))],
                );
                cv.image_round(b, bx, by, s, s, s * 0.03, 1.0);
                cv.text_mid(Font::Semi, x.title, w / 2.0, by + s + h * 0.056, h * 0.022, tone(false).a(0.8));
                cv.text_mid(Font::Semi, x.artist, w / 2.0, by + s + h * 0.088, h * 0.0176, tone(false).a(0.45));
            }
            return;
        }
        let li = at.unwrap();
        let ln = &lines[li];
        let ws = &ln.words;
        let n = ws.len();
        let id = li as i64;
        let cw = ws.iter().rposition(|q| q.a - 40.0 <= p).unwrap_or(0);
        // short lines are always giant; longer ones often are too, unless they go by too fast to be read that way
        let pace = if n > 1 { (ws[n - 1].a - ws[0].a) / (n - 1) as f64 } else { 1000.0 };
        let pick = hash(id, 5, 0) % 10;
        let mode = if n <= 3 {
            0
        } else if pace < 210.0 {
            if pick < 3 {
                1
            } else {
                2
            }
        } else if n <= 8 {
            if pick < 6 {
                0
            } else if pick < 8 {
                1
            } else {
                2
            }
        } else if pick < 4 {
            0
        } else {
            2
        };
        if mode == 1 {
            // one black band for the whole line: the words fill in along it and stay
            paper(cv, false);
            clock(cv, false, 0.28, 1.0);
            let y = h * [0.5, 0.38, 0.62][(hash(id, 3, 0) % 3) as usize];
            let open = eoc((p - ws[0].a + 40.0) / 200.0);
            let t: Vec<String> = ws.iter().map(|q| q.t.to_lowercase()).collect();
            let wide: Vec<f64> = t.iter().map(|q| cv.g.shape(Font::SerifI, q).w / 100.0).collect();
            let tot = wide.iter().sum::<f64>() + 0.28 * (n - 1) as f64;
            let fs = (h * 0.088).min(w * 0.86 / tot);
            let bh = (h * 0.12).max(fs * 1.9);
            cv.rect(-10.0, y - bh * open / 2.0, w + 20.0, bh * open, tone(false));
            let mut tx = (w - tot * fs) / 2.0;
            for i in 0..n {
                if i <= cw {
                    let e = eoc((p - ws[i].a + 40.0) / 180.0) * open;
                    cv.text(Font::SerifI, &t[i], tx, y + fs * 0.24 + fs * 0.12 * (1.0 - e), fs, tone(true).a(e * if i == cw { 1.0 } else { 0.78 }));
                }
                tx += (wide[i] + 0.28) * fs;
            }
            if cw == 0 {
                flicker(cv, (1.0 - (p - ws[0].a) / 160.0).clamp(0.0, 1.0) * 0.6, id * 17);
            }
            thumb(cv);
            return;
        }
        if mode == 2 {
            let dark = hash(id, 11, 0) % 3 == 0;
            paper(cv, dark);
            clock(cv, dark, if dark { 0.55 } else { 0.28 }, 1.0);
            let (f, fs) = if dark { (Font::Serif, h * 0.034) } else { (Font::Semi, h * 0.031) };
            let t: Vec<String> = ws[..=cw].iter().map(|q| q.t.to_lowercase()).collect();
            let wide = t.iter().map(|q| cv.g.shape(f, q).w + 26.0).sum::<f64>() * fs / 100.0;
            let rows: Vec<&[String]> = if wide > w * 0.5 && t.len() > 3 {
                let k = (t.len() + 1) / 2;
                vec![&t[..k], &t[k..]]
            } else {
                vec![&t[..]]
            };
            let y0 = h * if dark { 0.62 } else { 0.5 } - (rows.len() - 1) as f64 * fs * 0.75;
            for (r, row) in rows.iter().enumerate() {
                let sp = 26.0 * fs / 100.0;
                let tot: f64 = row.iter().map(|q| cv.g.shape(f, q).w * fs / 100.0).sum::<f64>() + sp * (row.len() - 1) as f64;
                let mut tx = (w - tot) / 2.0;
                let last = r + 1 == rows.len();
                for (i, q) in row.iter().enumerate() {
                    let a = if last && i + 1 == row.len() { 0.3 + 0.7 * eoc((p - ws[cw].a) / 140.0) } else { 1.0 };
                    tx += cv.text(f, q, tx, y0 + r as f64 * fs * 1.5 + fs * 0.24, fs, tone(dark).a(a)) + sp;
                }
            }
            thumb(cv);
            return;
        }
        // giant words. A short opener joins the word after it ("A CHANCE"), everything else stands alone
        let up: Vec<String> = ws
            .iter()
            .map(|q| {
                let s = q.t.trim_end_matches([',', '.', '!', '?', ';', ':', '"', ')']).trim_start_matches(['(', '"']).to_uppercase();
                if s.is_empty() {
                    q.t.clone()
                } else {
                    s
                }
            })
            .collect();
        let mut segs: Vec<(usize, usize)> = vec![];
        for i in 0..n {
            if let Some(l) = segs.last_mut() {
                if l.1 - l.0 == 1 && up[l.0].chars().count() <= 2 && up[l.0].chars().count() + 1 + up[i].chars().count() <= 9 {
                    l.1 = i + 1;
                    continue;
                }
            }
            segs.push((i, i + 1));
        }
        let si = segs.iter().position(|s| cw >= s.0 && cw < s.1).unwrap_or(0);
        let sg = segs[si];
        let sid = si as i64;
        let full = up[sg.0..sg.1].join(" ");
        let part = up[sg.0..=cw.max(sg.0)].join(" ");
        let q = hash(id, sid, 17);
        let dark = q & 1 == 0;
        let start = ws[sg.0].a;
        let end = ws[sg.1 - 1].b + 1500.0;
        let until = if si + 1 < segs.len() { ws[segs[si + 1].0].a } else { lines.get(li + 1).map_or(end, |l| l.a) }.min(end);
        let stay = until - start;
        let age = p - start;
        let alive = dark && stay > 520.0 && q % 6 < 2;
        let g = if hash(id, sid, 23) % 3 == 0 { (1.0 - age / 180.0).clamp(0.0, 1.0) } else { 0.0 };
        paper(cv, dark);
        clock(cv, dark, 0.3, 1.0);
        let s = cv.g.shape(Font::Hero, &full);
        let (bw, bh) = ((s.right - s.left).max(1.0), (s.bottom - s.top).max(1.0));
        let k = (w * 0.88 / bw).min(h * 0.8 / bh);
        let mid = Mat::mv(-(s.left + s.right) / 2.0, -(s.top + s.bottom) / 2.0);
        if alive {
            // blue speckle gathers out of the page into the letters, and keeps flowing over them
            // where the specks belong is worked out a few hundred at a time, so that no frame is held up by it
            if self.specks.0 != full {
                self.specks = (full.clone(), vec![], 0);
            }
            let step = (bw * bh * 0.55 / 1700.0).sqrt().max(1.0);
            let (nx, ny) = ((bw / step).ceil() as usize, (bh / step).ceil() as usize);
            for i in self.specks.2..(self.specks.2 + 350).min(nx * ny) {
                // (in an order that covers the whole word evenly)
                let j = i * 7919 % (nx * ny);
                let j = if nx * ny % 7919 == 0 { i } else { j };
                let (ix, iy) = (j % nx, j / nx);
                let o = hash(ix as i64, iy as i64, 5);
                let (a, b) = (
                    s.left + step * ix as f64 + ((o & 255) as f64 / 255.0 - 0.5) * step,
                    s.top + step * iy as f64 + ((o >> 8 & 255) as f64 / 255.0 - 0.5) * step,
                );
                if cv.inside(&s, a, b) {
                    self.specks.1.push((a, b));
                }
            }
            self.specks.2 += 350;
            let (t, a) = (p / 1000.0, age / (stay * 0.42).clamp(220.0, 620.0));
            let mut sets: [Vec<(f32, f32, f32)>; 3] = Default::default();
            let amp0 = 1.1 * (0.7 + 1.8 * bass);
            for (i, &(tx, ty)) in self.specks.1.iter().enumerate() {
                let o = hash(i as i64, 77, 0);
                let ph = (o & 1023) as f64 / 1023.0 * 2.0 * PI;
                let e = eoc((a - (o >> 10 & 255) as f64 / 255.0 * 0.4) / 0.6);
                let sx = s.left + (o >> 4 & 0xFFF) as f64 / 4095.0 * bw * 1.8 - bw * 0.4;
                let sy = s.top + (o >> 12 & 0xFFF) as f64 / 4095.0 * bh * 2.2 - bh * 0.6;
                let m = amp0 * e;
                let (ux, uy) = (tx * k, ty * k);
                let px = sx
                    + (tx - sx) * e
                    + m * ((t * 1.7 + uy * 0.017 + ux * 0.005).sin() + 0.5 * (t * 3.1 + ux * 0.02 + ph * 0.2).sin() + 0.3 * (t * 9.0 + ph).sin());
                let py = sy
                    + (ty - sy) * e
                    + m * ((t * 1.4 + ux * 0.015 - uy * 0.006).cos() + 0.5 * (t * 2.6 + uy * 0.019).cos() + 0.3 * (t * 8.0 + ph).cos());
                let z = (0.65 + 0.8 * (o >> 24 & 7) as f64 / 7.0) * (1.0 + 0.5 * bass) * (0.4 + 0.6 * e);
                let shine = 0.5 + 0.5 * (t * 2.4 + (ux + uy) * 0.009 + ph * 0.3 + bass * 2.0).sin();
                sets[if shine > 0.86 {
                    2
                } else if shine > 0.32 {
                    1
                } else {
                    0
                }]
                .push((px as f32, py as f32, z as f32));
            }
            let fade = eoc(a / 0.75);
            let z = k * (1.0 + 0.012 * bass);
            cv.push(mid.then(Mat::sc(z, z)).then(Mat::skew_x(-9.0)).then(Mat::mv(w / 2.0, h / 2.0)));
            cv.halo(&s, 10.0, Col::hex(0x3B94F2).a((0.14 + 0.08 * bass) * fade));
            cv.shape_slope(&s, Col::hex(0x2E86F0).a(fade * 0.98), Col::hex(0x12459C).a(fade * 0.98));
            for (v, c) in sets.iter().zip([0x1F5FB8, 0x3B94F2, 0xD6ECFF]) {
                cv.specks(v, Col::hex(c).a(0.95));
            }
            cv.pop();
            thumb(cv);
            return;
        }
        let z = k * (0.93 + 0.07 * eoc(age / 140.0)) * (1.0 + 0.012 * bass);
        let shown = if part == full { s.right + 40.0 } else { cv.g.shape(Font::Hero, &part).w - 2.0 };
        let strips = if g > 0.15 { 5 } else { 1 };
        for i in 0..strips {
            let off = if strips == 1 { 0.0 } else { (rnd(id * 7 + i, (p / 60.0) as i64) - 0.5) * g * w * 0.018 };
            cv.clip(0.0, h * i as f64 / strips as f64, w, h / strips as f64);
            cv.push(mid.then(Mat::sc(z, z)).then(Mat::skew_x(-9.0)).then(Mat::mv(w / 2.0 + off, h / 2.0)));
            let cut = part != full;
            if cut {
                cv.layer_clip(s.left - 20.0, s.top - 20.0, shown - s.left + 20.0, bh + 40.0);
            }
            if dark {
                cv.halo(&s, 14.0, tone(true).a(0.07 + 0.05 * bass));
                cv.halo(&s, 5.0, tone(true).a(0.12));
            }
            cv.shape(&s, tone(dark));
            if cut {
                cv.layer_end();
            }
            cv.pop();
            cv.unclip();
        }
        flicker(cv, g, id * 31 + sid);
        thumb(cv);
    }
}

/// The emojis beside the words that have one: the last three words of a page, or the word being sung.
fn emojis(cv: &mut Cv, x: &Cx, st: Style, marks: &[(String, Mat, f64, f64)]) {
    let Some(ni) = x.song.at(x.p) else { return };
    let paged = matches!(st, Style::Glide | Style::Cascade | Style::Ripple | Style::Perspective | Style::Depth | Style::Hinge | Style::Slant);
    let beside = matches!(st, Style::FlipBounce | Style::Adaptive | Style::Slot);
    for i in (ni.saturating_sub(if paged { 2 } else { 0 })..=ni).rev() {
        let Some(e) = x.song.emoji.get(i).copied().flatten() else { continue };
        let t = x.song.words[i].t.to_lowercase();
        // the same word may be on screen twice: the one that is most there is meant
        let Some(m) = marks.iter().filter(|m| m.0.to_lowercase() == t).max_by(|a, b| a.3.total_cmp(&b.3)).filter(|m| m.3 > 0.05) else { continue };
        let k = eob((x.p - x.song.words[i].a) / 420.0);
        let (sx, sy) = (m.1.a.hypot(m.1.b), m.1.c.hypot(m.1.d));
        let wob = (x.p / 800.0 + i as f64).sin() * 8.0;
        let bob = (x.p / 600.0 + i as f64).sin() * 4.0;
        if beside {
            // next to the word, before it or after it in turn
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let size = (sy * 0.8).clamp(0.3, 1.6);
            let px = (m.1.e + side * (m.2 * sx / 2.0 + size * 66.0)).clamp(size * 52.0, x.w - size * 52.0);
            cv.emoji(e, px, m.1.f, size * k, m.3, 0.0);
        } else {
            let size = if paged { (sy * 0.45).clamp(0.3, 0.9) } else { x.h * 0.0011 } * k;
            let px = (m.1.e + m.2 * sx / 2.0 + size * 22.0).clamp(x.w * 0.04, x.w * 0.96);
            cv.emoji(e, px, (m.1.f - 50.0 * sy + bob).max(size * 50.0), size, m.3 * k.min(1.0), wob);
        }
    }
}
pub fn letters(t: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for c in t.chars() {
        if (unicode_normalization::char::is_combining_mark(c) || c == '\u{200d}') && !v.is_empty() {
            v.last_mut().unwrap().push(c);
        } else {
            v.push(c.to_string());
        }
    }
    v
}

fn rows(cv: &Cv, x: &Cx, ws: &[Word], size: f64, max: f64, tall: f64) -> Lay {
    let wide: Vec<f64> = ws.iter().map(|q| cv.g.wide(Font::Pop, &q.t)).collect();
    let widest = wide.iter().cloned().fold(0.0, f64::max);
    let max = x.w * max;
    let mut s = x.h * size / 100.0;
    let mut rs: Vec<Vec<usize>> = vec![];
    for _ in 0..24 {
        rs = vec![vec![]];
        let mut cur = 0.0;
        for (i, q) in wide.iter().enumerate() {
            if !rs.last().unwrap().is_empty() && cur + q * s > max {
                rs.push(vec![]);
                cur = 0.0;
            }
            rs.last_mut().unwrap().push(i);
            cur += q * s + 30.0 * s;
        }
        if rs.len() as f64 * 110.0 * s <= x.h * tall && widest * s <= max {
            break;
        }
        s *= 0.93;
    }
    let n = ws.len();
    let mut l = Lay { x: vec![0.0; n], y: vec![0.0; n], s: vec![s; n], row: vec![0; n] };
    for (r, row) in rs.iter().enumerate() {
        let tot: f64 = row.iter().map(|&i| wide[i] * s + 30.0 * s).sum::<f64>() - 30.0 * s;
        let mut at = -tot / 2.0;
        let rtl = row.iter().filter(|&&i| ws[i].t.chars().any(|c| matches!(c, '\u{590}'..='\u{8FF}'))).count() * 2 > row.len();
        for &i in row {
            l.x[i] = (at + wide[i] * s / 2.0) * if rtl { -1.0 } else { 1.0 };
            l.y[i] = (r as f64 - (rs.len() - 1) as f64 / 2.0) * 110.0 * s + x.h * 0.02;
            l.row[i] = r;
            at += wide[i] * s + 30.0 * s;
        }
    }
    l
}

fn hinge(cv: &mut Cv, x: &Cx, ws: &[Word], n: usize, eu: f64) {
    let l = rows(cv, x, ws, 0.16, 0.74, 0.54);
    for i in 0..n {
        let age = (x.p - ws[i].a) / 1000.0;
        let ang = -82.0 * (-9.5 * age).exp() * (6.6 * age).cos();
        let half = cv.g.wide(Font::Pop, &ws[i].t) * l.s[i] / 2.0;
        let (s, c) = ang.to_radians().sin_cos();
        cv.word(
            Font::Pop,
            &ws[i].t,
            l.x[i] - half + c * half,
            l.y[i] + s * half + eu * 14.0,
            l.s[i],
            l.s[i],
            ang,
            0.0,
            sm(age * 7.0) * (1.0 - eu),
            if i + 1 == n {
                x.c[0]
            } else if i + 3 >= n {
                x.c[1]
            } else {
                x.c[2]
            },
            x.chip.then_some(CHIP),
        );
    }
}

fn tunnel(cv: &mut Cv, x: &Cx, ws: &[Word], n: usize, eu: f64) {
    for i in 0..n {
        let age = x.p - ws[i].a;
        let e = (age / 440.0).clamp(0.0, 1.0);
        let z = 0.05 + 0.40 * eoc(e) + (age - 440.0).max(0.0) * 0.00012 + eu * 0.22;
        let f = 0.10 + 2.6 * z * z;
        let wide = cv.g.wide(Font::Pop, &ws[i].t);
        let sc = (x.h * 0.0021 * f).min(0.702 * x.w * f / wide);
        let th = i as f64 * 2.399963;
        let r = z.powf(1.5) * x.w * 0.46;
        let new = i + 1 == n;
        let op = (e * 3.2).min(1.0) * (1.0 - sm((z - 0.72) / 0.22)) * (1.0 - eu) * if new { 1.0 } else { 0.92 };
        cv.word(
            Font::Pop,
            &ws[i].t,
            th.cos() * r,
            th.sin() * r * 0.62,
            sc,
            sc,
            (th * 1.7).sin() * 7.0 * z,
            0.0,
            op,
            if new {
                x.c[0]
            } else if i % 2 == 0 {
                x.c[1]
            } else {
                x.c[2]
            },
            (x.chip && sc * wide > x.w * 0.08).then_some(CHIP),
        );
    }
}

fn ribbon(cv: &mut Cv, x: &Cx, ws: &[Word], n: usize, eu: f64) {
    let l = rows(cv, x, ws, 0.12, 0.86, 0.45);
    let (a, k) = (x.h * 0.06, 2.0 * PI / (x.w * 0.95));
    for i in 0..n {
        let e = ((x.p - ws[i].a) / 520.0).clamp(0.0, 1.0);
        let eo = eoc(e);
        let new = i + 1 == n;
        let bx = l.x[i] + (1.0 - eo) * x.w * 0.07;
        let ph = k * bx + x.p * 0.0017 + l.row[i] as f64 * 1.1;
        let twist = 0.80 + 0.20 * (ph * 0.7 + i as f64 * 0.5).cos();
        cv.word(
            Font::Pop,
            &ws[i].t,
            bx,
            (l.y[i] - x.h * 0.02) * 1.73 + a * ph.sin() - eu * x.h * 0.02,
            l.s[i] * if new { 0.9 + 0.1 * eo } else { 1.0 },
            l.s[i] * if new { 0.25 + 0.75 * eo } else { twist },
            (a * k * ph.cos()).atan().to_degrees() * 0.9,
            0.0,
            (e * 4.0).min(1.0) * (1.0 - eu),
            if new {
                x.c[0]
            } else if i % 2 == 0 {
                x.c[1]
            } else {
                x.c[2]
            },
            x.chip.then_some(CHIP),
        );
    }
}

fn cascade(cv: &mut Cv, x: &Cx, ws: &[Word], n: usize, eu: f64) {
    let (w, h, c) = (x.w, x.h, ws.len());
    let g = if c <= 4 { 0.25 } else { 0.14 };
    let f = |i: usize| 1.0 + g * i as f64;
    let wide: Vec<f64> = ws.iter().map(|q| cv.g.wide(Font::Pop, &q.t)).collect();
    let k = f(c - 1) + (1..c).map(|i| (f(i - 1) + f(i)) / 2.0 * 1.45).sum::<f64>();
    let mut b = (h * 0.00062).min(h * 0.0078 / k);
    for i in 0..c {
        b = b.min(0.40 * w / (wide[i] * f(i)));
    }
    let step = (0.11 * w).min(0.5 * w / (c.max(2) - 1) as f64);
    let ys: Vec<f64> = (0..c)
        .scan(0.0, |y, i| {
            if i > 0 {
                *y += 72.5 * b * (f(i - 1) + f(i));
            }
            Some(*y)
        })
        .collect();
    let mid = ys[c - 1] / 2.0;
    for i in 0..n {
        let e = ((x.p - ws[i].a) / 420.0).clamp(0.0, 1.0);
        let eo = eoc(e);
        let block = c >= 3 && i + 1 == c;
        let s = b * f(i);
        let lim = (w * 0.47 - wide[i] * s / 2.0).max(0.0);
        let px = ((i as f64 - (c - 1) as f64 / 2.0) * step).clamp(-lim, lim) - (1.0 - eo) * w * 0.025;
        let py = ys[i] - mid + h * 0.02 - (1.0 - eo) * h * 0.03 - eu * h * 0.03;
        let op = (e * 4.0).min(1.0) * (1.0 - eu);
        if block {
            let s = s * (0.7 + 0.3 * eob(e));
            cv.word(Font::Pop, &ws[i].t, px, py, s, s, -4.0, 0.0, op, DARK, Some(x.c[0].a(0.93)));
        } else {
            let new = i + 1 == n;
            cv.word(
                Font::Pop,
                &ws[i].t,
                px,
                py,
                s,
                s,
                0.0,
                0.0,
                op * if new { 1.0 } else { 0.9 },
                if new {
                    x.c[0]
                } else if i % 2 == 0 {
                    x.c[1]
                } else {
                    x.c[2]
                },
                x.chip.then_some(CHIP),
            );
        }
    }
}

fn glide(cv: &mut Cv, x: &Cx, ws: &[Word], n: usize, eu: f64, page: usize) {
    const LEAD: [&str; 22] =
        ["i", "we", "you", "they", "he", "she", "it", "my", "our", "your", "the", "a", "to", "in", "on", "and", "so", "oh", "no", "but", "if", "i'm"];
    let c = ws.len();
    let lc = if c > 2 && LEAD.contains(&ws[0].t.trim_matches(['\'', ',', '.', '!', '?', '"']).to_lowercase().as_str()) { 2 } else { 1 };
    let (mut sl, mut sb) = (x.h * 0.0015, x.h * 0.00135);
    let wide: Vec<f64> = ws.iter().enumerate().map(|(i, q)| cv.g.wide(if i < lc { Font::Light } else { Font::Pop }, &q.t)).collect();
    let row = |a: usize, b: usize, sp: f64| wide[a..b].iter().sum::<f64>() + sp * (b - a).saturating_sub(1) as f64;
    let (rl, rb) = (row(0, lc.min(c), 22.0), row(lc.min(c), c, 20.0));
    let fit = (0.84 * x.w / (rl * sl).max(rb * sb).max(1.0)).min(1.0);
    sl *= fit;
    sb *= fit;
    let (hl, hb, gap) = (100.0 * sl, if rb > 0.0 { 100.0 * sb } else { 0.0 }, if rb > 0.0 { x.h * 0.012 } else { 0.0 });
    let tot = hl + hb + gap;
    let (yl, yb) = (-tot / 2.0 + hl / 2.0, tot / 2.0 - hb / 2.0);
    let blend = if n > lc { sm((x.p - ws[lc].a) / 450.0) } else { 0.0 };
    let tilt = [-4.0, 3.0, -2.5, 4.0, -3.0][page % 5];
    let (sn, cs) = f64::to_radians(tilt).sin_cos();
    let (mut al, mut ab) = (-rl * sl / 2.0, -rb * sb / 2.0);
    for i in 0..n {
        let li = i < lc;
        let e = ((x.p - ws[i].a) / if li { 380.0 } else { 520.0 }).clamp(0.0, 1.0);
        let (px, py, s) = if li {
            let q = al + wide[i] * sl / 2.0;
            al += (wide[i] + 22.0) * sl;
            (q, yl * blend + (1.0 - eoc(e)) * x.h * 0.025, sl)
        } else {
            let q = ab + wide[i] * sb / 2.0;
            ab += (wide[i] + 20.0) * sb;
            (q, yb, sb * (0.3 + 0.7 * eob(e)))
        };
        let s = s * (1.0 + 0.03 * eu);
        cv.word(
            if li { Font::Light } else { Font::Pop },
            &ws[i].t,
            px * cs - py * sn,
            px * sn + py * cs,
            s,
            s,
            tilt,
            0.0,
            (e * if li { 3.0 } else { 4.0 }).min(1.0) * (1.0 - eu),
            if li { x.c[2] } else { x.c[0] },
            (x.chip && !li).then_some(CHIP),
        );
    }
}

fn ripple(cv: &mut Cv, x: &Cx, ws: &[Word], n: usize, eu: f64, page: usize) {
    let (w, h, p) = (x.w, x.h, x.p);
    let l = rows(cv, x, ws, 0.15, 0.72, 0.50);
    let kind = page % 5;
    let (amp, lam) = (h * 0.032, w * 0.16);
    for (i, s) in [-1.0, 1.0].iter().enumerate() {
        let y = s * h * 0.33 + (p / 900.0 + i as f64 * 2.0).sin() * 10.0;
        cv.word(Font::Ui, if i == 0 { "\u{266A}" } else { "\u{266B}" }, s * w * 0.40, y, 0.6, 0.6, s * 10.0, 0.0, 0.45, x.c[1], None);
    }
    for i in 0..n {
        let e = ((p - ws[i].a) / 480.0).clamp(0.0, 1.0);
        let eo = eoc(e);
        let (mut px, mut y, mut sc, fi) = (l.x[i], l.y[i], l.s[i], i as f64);
        let (rot, mut block) = (
            match kind {
                0 => {
                    let ph = px / lam + p / 650.0 + y * 0.004;
                    y += ph.sin() * amp + (1.0 - eo) * 46.0;
                    sc *= 0.82 + 0.18 * eo;
                    (ph.cos() * amp / lam).atan().to_degrees() * 0.9
                }
                1 => {
                    y += (1.0 - eo) * 30.0;
                    sc *= 0.7 + 0.3 * eob(e);
                    -2.0
                }
                2 => {
                    let u = px / (w * 0.45);
                    y += u * u * h * 0.045 - h * 0.02 + (1.0 - eo) * h * 0.14;
                    sc *= 0.9 + 0.1 * eo;
                    u * 9.0
                }
                3 => {
                    let s = if i % 2 == 0 { -1.0 } else { 1.0 };
                    px += (1.0 - eo) * w * 0.20 * s;
                    s * 3.0 + (1.0 - eo) * 12.0 * s
                }
                _ => {
                    sc *= 0.5 + 0.5 * eob(e);
                    y += (p / 500.0 + fi * 0.9).sin() * h * 0.01;
                    (p / 280.0 + fi).sin() * 3.0
                }
            },
            false,
        );
        let len = ws[i].t.chars().count();
        if kind == 0 {
            block = len <= 3 && i % 2 == 0
        } else if kind == 1 {
            block = i % 3 != 1
        } else if kind == 3 {
            block = len <= 4 && i % 3 == 1
        }
        y -= eu * 26.0;
        if kind == 4 && e < 1.0 {
            cv.word(Font::Pop, &ws[i].t, px - 14.0 * (1.0 - eo), y, sc, sc, rot, 0.0, 0.35 * (1.0 - e) * (1.0 - eu), x.c[1], None);
        }
        let c = if block {
            DARK
        } else if i + 1 == n {
            x.c[0]
        } else if i % 2 == 0 {
            x.c[2]
        } else {
            x.c[1]
        };
        cv.word(
            Font::Pop,
            &ws[i].t,
            px,
            y,
            sc,
            sc,
            rot,
            0.0,
            (e * 3.5).min(1.0) * (1.0 - eu),
            c,
            if block { Some(x.c[if kind == 1 { 0 } else { 1 }].a(0.9)) } else { x.chip.then_some(CHIP) },
        );
    }
}

fn adaptive(cv: &mut Cv, x: &Cx, ni: usize) {
    let l = x.song.line_of[ni];
    let ws = &x.song.lines[l].words;
    let first = x.song.line_of.partition_point(|&q| q < l);
    let max = 1000f64.min(x.w);
    let wide: Vec<f64> = ws.iter().map(|q| cv.g.shape(Font::Pop, &q.t).w * 0.54 + 24.0).collect();
    let mut at = vec![(0.0, 0usize)];
    let (mut cx, mut row, mut most) = (0.0, 0usize, 0.0f64);
    at.clear();
    for q in &wide {
        if cx > 0.0 && cx + q > max {
            row += 1;
            cx = 0.0;
        }
        at.push((cx, row));
        cx += q;
        most = most.max(cx);
    }
    for (i, q) in ws.iter().enumerate() {
        if x.p < q.a {
            continue;
        }
        let e = eoc((x.p - q.a) / 220.0);
        let s = 0.54 * lerp(0.7, 1.0, e);
        let c = x.pal[i % x.pal.len()];
        cv.word(
            Font::Pop,
            &q.t,
            at[i].0 + wide[i] / 2.0 - most / 2.0,
            (at[i].1 as f64 - row as f64 / 2.0) * 93.0,
            s,
            s,
            0.0,
            0.0,
            e * if first + i == ni { 1.0 } else { 0.5 },
            c,
            x.chip.then_some(CHIP),
        );
    }
}

fn droplet(cv: &mut Cv, x: &Cx) {
    let (ws, p, h) = (&x.song.words, x.p, x.h);
    let n = ws.len() as i64;
    let i = x.song.at(p).map_or(-1, |q| q as i64);
    let st = |j: i64| ws[j as usize].a;
    let a = if i >= 0 { p - st(i) } else { 0.0 };
    let (q, q2) = (sm(a / 450.0), sm((a - 450.0) / 550.0));
    let s = if i + 1 < n {
        let nx = st(i + 1);
        let span = if i < 0 { 1200.0 } else { (nx - st(i)).min(1200.0) }.max(200.0);
        sm((p - (nx - span)) / span)
    } else {
        0.0
    };
    let q2p = sm(((if i >= 1 { st(i) - st(i - 1) } else { 0.0 }) - 450.0) / 550.0);
    for j in (i - 2).max(0)..=(i + 1).min(n - 1) {
        let (sc, y, op) = match j - i {
            1 => (lerp(0.14, 0.88, s), lerp(0.150, 0.066, s), lerp(0.60, 0.95, s)),
            0 => (lerp(lerp(0.88, 1.0, q), 0.88, s), lerp(lerp(0.066, 0.0, q), -0.066, s), lerp(lerp(0.95, 1.0, q), 0.95, s)),
            -1 => (lerp(0.88, 0.34, q), lerp(-0.066, -0.135, q), lerp(0.95, 0.42, q) * (1.0 - q2)),
            _ => (lerp(0.34, 0.20, q), lerp(-0.135, -0.20, q), 0.42 * (1.0 - q2p) * (1.0 - q)),
        };
        let t = &ws[j as usize].t;
        let fit = (h * 0.0015).min(0.72 * x.w / cv.g.wide(Font::Pop, t));
        let (tt, ph) = (p / 1000.0, j as f64 * 1.7);
        let amp = 0.65 + 0.35 * sm((sc - 0.6) / 0.28);
        cv.word(
            Font::Pop,
            t,
            x.w * 0.030 * amp * ((tt * 2.2 + ph).sin() + 0.35 * (tt * 4.1 + ph * 2.0).sin()),
            y * h,
            fit * sc,
            fit * sc,
            6.5 * amp * (tt * 2.7 + ph).sin() + 2.0 * amp * (tt * 5.3 + ph).sin(),
            9.0 * amp * (tt * 1.9 + ph * 1.3).sin(),
            op,
            x.c[0].mix(x.c[2], ((0.95 - sc) * 2.2).clamp(0.0, 1.0) * 0.6),
            None,
        );
    }
}

/// A held note stretches its word: away, awayyyyy.
fn held(t: &str, extra: usize) -> String {
    let c: Vec<char> = t.chars().collect();
    let v = |i: usize| "aeiouyAEIOUY".contains(c[i]);
    let Some(end) = c.iter().rposition(|q| q.is_alphabetic()) else { return t.into() };
    if extra == 0 {
        return t.into();
    }
    let mut pos = end;
    if !v(pos) || (c[pos].eq_ignore_ascii_case(&'e') && pos >= 2 && !v(pos - 1)) {
        let from = if v(pos) { pos - 1 } else { pos };
        if let Some(i) = (0..=from).rev().find(|&i| v(i)) {
            pos = i;
        }
    }
    c[..pos].iter().chain(std::iter::repeat_n(&c[pos], extra)).chain(&c[pos..]).collect()
}
fn full(cv: &mut Cv, x: &Cx, ni: usize) {
    let ws = &x.song.words;
    let e = (x.p - ws[ni].a).max(0.0);
    let more = |i: usize, t: f64| {
        let d = (ws[i].b - ws[i].a).max(1.0);
        if d < 800.0 {
            0.0
        } else {
            ((t.min(d.min(3000.0)) - 380.0) / 110.0).clamp(0.0, 10.0)
        }
    };
    if ni > 0 && e < 190.0 {
        let t = held(&ws[ni - 1].t, more(ni - 1, 1e9) as usize);
        let q = sm(e / 150.0);
        let k = (0.94 * x.w / cv.g.wide(Font::Pop, &t)).min(x.h * 0.0078) * (1.0 + 0.22 * q);
        cv.word(Font::Pop, &t, 0.0, 0.0, k, k, 0.0, 0.0, 1.0 - q, x.c[0], None);
    }
    let ex = more(ni, e);
    let n0 = ex as usize;
    let fr = ex - n0 as f64;
    let (t0, t1) = (held(&ws[ni].t, n0), held(&ws[ni].t, n0 + 1));
    let k =
        (0.94 * x.w / (cv.g.wide(Font::Pop, &t0) * (1.0 - fr) + cv.g.wide(Font::Pop, &t1) * fr)).min(x.h * 0.0078) * (1.14 - 0.14 * eoc(e / 170.0));
    let (tr, rot) = if ex > 0.0 { (0.010 * (x.p / 55.0).sin(), 0.5 * (x.p / 90.0).sin()) } else { (0.0, 0.0) };
    cv.word(Font::Pop, &t0, 0.0, 0.0, k * (1.0 + tr), k * (1.0 - tr), rot, 0.0, sm(e / 110.0), x.c[0], None);
}

// ================= shaders the styles share =================

pub struct Fx {
    smear: windows::Win32::Graphics::Direct3D11::ID3D11PixelShader,
    focus: windows::Win32::Graphics::Direct3D11::ID3D11PixelShader,
}
const HEAD: &str = "cbuffer C : register(b0) { float4 A, B, D; }; Texture2D T : register(t0); SamplerState S : register(s0);\n";
/// Turns one of the older version's scene shaders into one for Direct3D 11; what it draws stays the same.
pub fn modern(src: &str) -> String {
    let (mut regs, mut pics, mut body) = (String::new(), String::new(), String::new());
    for l in src.lines() {
        let t = l.trim_start();
        let name = |s: &str| s.split_whitespace().next().unwrap_or("").to_string();
        let slot = |t: &str| t.split("register(").nth(1).map(|q| q[1..].split(')').next().unwrap().to_string()).unwrap_or_default();
        if let Some(r) = t.strip_prefix("float4 ").filter(|r| r.contains("register(c")) {
            regs += &format!("    float4 {} : packoffset(c{});\n", name(r), slot(t));
        } else if let Some(r) = t.strip_prefix("sampler2D ") {
            let (n, k) = (name(r), slot(t));
            pics += &format!("Texture2D {n} : register(t{k}); SamplerState smp_{n} : register(s{k});\n");
        } else {
            body += l;
            body.push('\n');
        }
    }
    let body = body.replace("float4 main(", "float4 scene(");
    format!("cbuffer R : register(b0)\n{{\n{regs}}};\n{pics}#define tex2Dlod(s, c) s.SampleLevel(smp_##s, (c).xy, (c).w)\n#define tex2D(s, c) s.SampleLevel(smp_##s, c, 0)\n{body}\nfloat4 ps(float4 p : SV_Position, float2 uv : TEXCOORD0) : SV_Target {{ return scene(uv); }}\n")
}

impl Fx {
    pub fn new(g: &Gfx) -> Result<Fx, String> {
        // A.xy: the way and length of the smear, A.z: contrast to put back, B.rgb: the colour contrast turns about
        let smear = g.pixel_shader(&format!("{HEAD}float4 main(float4 p : SV_Position, float2 uv : TEXCOORD0) : SV_Target {{ float3 c = 0; [loop] for (int i = 0; i < 16; i++) c += T.SampleLevel(S, uv + A.xy * ((i + 0.5) / 16.0 - 0.5), 0).rgb; c /= 16.0; return float4(saturate(B.rgb + (c - B.rgb) * A.z), 1); }}"), "main")?;
        // soft focus, more of it the further a line is from the middle. A: size in heights (1/w, 1/h), the middle, the size of a letter
        let focus = g.pixel_shader(&format!("{HEAD}float4 main(float4 p : SV_Position, float2 uv : TEXCOORD0) : SV_Target {{ float d = abs(uv.y - A.y) * A.x; float r = A.z * clamp((d - 0.12) * 2.0, 0.0, 0.62); float3 c = 0; [loop] for (int i = 0; i < 40; i++) {{ float a = i * 2.399963, k = sqrt((i + 0.5) / 40.0) * r; c += T.SampleLevel(S, uv + float2(cos(a) * k * 0.42 * A.w, sin(a) * k), 0).rgb; }} return float4(c / 40.0, 1); }}"), "main")?;
        Ok(Fx { smear, focus })
    }
}

// ================= Dramatic News =================

#[derive(Default)]
struct News {
    cut: i64,
    group: i64,
    size: (u32, u32),
    pic: Option<(Tex, Tex)>,
    flip: bool,
}

impl News {
    fn at(x: &Cx) -> (i64, bool) {
        let ws = &x.song.words;
        let i = x.song.at(x.p + 25.0).map_or(-1, |i| i as i64);
        (i, i < 0 || (x.p > ws[i as usize].b + 1800.0 && ws.get(i as usize + 1).map_or(true, |n| n.a > x.p + 250.0)))
    }
    fn unit(x: &Cx) -> f64 {
        x.h.min(x.w * 0.68)
    }
    /// Sets one cutting of newsprint and puts it out of focus; every one is used for a dozen frames or so.
    fn prepare(&mut self, g: &Gfx, fx: &Fx, x: &Cx, px: f64) {
        let (wi, idle) = Self::at(x);
        let group = if idle { -1 } else { wi };
        let cut = (x.p / if idle { 240.0 } else { 82.0 }).floor() as i64;
        let size = ((x.w * px) as u32, (x.h * px) as u32);
        if self.pic.is_some() && self.size == size && cut == self.cut && group == self.group {
            return;
        }
        if self.pic.is_none() || self.size != size {
            let (Ok(a), Ok(b)) = (g.texture(size.0, size.1), g.texture(size.0, size.1)) else { return };
            self.pic = Some((a, b));
            self.size = size;
        }
        self.cut = cut;
        self.group = group;
        self.flip = !self.flip;
        let (w, h, u) = (x.w, x.h, Self::unit(x));
        let small = u * 0.043;
        let col = (w * 0.84).min(u * 1.12);
        let left = (w - col) / 2.0;
        let (a, b) = self.pic.as_ref().unwrap();
        g.begin(Some(a), None);
        let mut cv = Cv::new(g, Mat::sc(px, px));
        cv.wash(
            (0.0, 0.0, w, h),
            (w * 0.5, h * 0.46),
            (w * 0.8, h * 0.72),
            &[(0.0, Col::hex(0xBCB6FF)), (0.45, Col::hex(0xABA5F8)), (0.75, Col::hex(0x8C87DC)), (1.0, Col::hex(0x6C68AE))],
        );
        let ws = &x.song.words;
        let n = ws.len();
        if n >= 4 {
            let mut at = (rnd(cut, 11) * (n - 1) as f64) as usize;
            let sp = small * 0.27;
            let cy = h * 0.47;
            let mut row = |y: f64, share: f64| {
                let mut tx = 0.0;
                for _ in 0..40 {
                    let i = at % n;
                    if i as i64 == group {
                        at += 1;
                        continue;
                    }
                    let q = g.shape(Font::NewsText, &ws[i].t);
                    let wd = q.w * small / 100.0;
                    if tx > 0.0 && tx + wd > col * share {
                        break;
                    }
                    cv.text(Font::NewsText, &ws[i].t, left - y * u * 0.03 + tx, cy + y * u + q.drop * small / 100.0, small, Col::hex(0x0C0A1E));
                    tx += wd + sp;
                    at += 1;
                }
            };
            let top = hash(cut, 3, 0) % 2 * 2 + self.flip as u32;
            let foot = if group < 0 { 1 } else { hash(cut, 5, 0) % 2 * 2 + !self.flip as u32 };
            let j = (rnd(cut, 7) - 0.5) * 0.03;
            let l = 0.25 + 0.5 * rnd(cut, 13);
            match top {
                0 => {
                    row(-0.265 + j, 1.0);
                    row(-0.150 + j, l)
                }
                1 => row(-0.345 + j, 0.86),
                2 => row(-0.285 + j, 1.0),
                _ => {
                    row(-0.385 + j, 0.8);
                    row(-0.225 + j, 1.0)
                }
            }
            let l = 0.2 + 0.6 * rnd(cut, 17);
            match foot {
                0 => {
                    row(0.108, 1.0);
                    row(0.205, l)
                }
                1 => {
                    row(0.215 + j, 1.0);
                    row(0.310 + j, 1.0);
                    row(0.405 + j, l)
                }
                2 => row(0.115, 1.0),
                _ => {
                    row(0.140 + j, 1.0);
                    row(0.238 + j, 1.0)
                }
            }
        }
        let _ = g.end();
        g.shade(Some(b), &fx.focus, &[[(h / u) as f32, 0.47, (small / h) as f32, (h / w) as f32]], &[Some(&a.srv)], false);
    }
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        let (w, h, u) = (x.w, x.h, Self::unit(x));
        let Some((_, pic)) = &self.pic else { return };
        cv.image(&pic.bmp, 0.0, 0.0, w, h, 1.0);
        let (wi, idle) = Self::at(x);
        let ws = &x.song.words;
        let near = |a: i64, b: i64| (a..=b).filter_map(|i| ws.get(usize::try_from(i).ok()?).map(|q| q.t.as_str())).collect::<Vec<_>>().join(" ");
        let (mark, before, after, since) = if idle {
            (x.title.to_string(), String::new(), String::new(), 5000.0)
        } else {
            (ws[wi as usize].t.clone(), near(wi - 2, wi - 1), near(wi + 1, wi + 2), x.p - ws[wi as usize].a)
        };
        let (small, big, cx, cy) = (u * 0.043, u * 0.108, w / 2.0, h * 0.47);
        let ink = Col::hex(0x0C0A1E);
        if !mark.is_empty() {
            let s = cv.g.shape(Font::NewsWide, &mark);
            let mw = s.w * big / 100.0;
            let z = (w * 0.62 / mw).min(1.0) * (0.90 + 0.12 * (1.0 - (-since.max(0.0) / 420.0).exp()) + (rnd(self.cut, 71) - 0.5) * 0.035);
            let (bw, bh) = (mw + big * 0.20, big * 1.10);
            cv.push(Mat::new(z, 0.0, 0.0, z, cx, cy));
            cv.rect(-bw / 2.0, -bh / 2.0 + big * 0.06, bw, bh, Col::hex(0xB4EE12));
            cv.text(Font::NewsWide, &mark, -mw / 2.0, big * 0.343, big, Col::hex(0x160CB4));
            cv.pop();
            let edge = bw / 2.0 * z + u * 0.018;
            let y = cy + small * 0.343;
            let b = cv.g.shape(Font::NewsText, &before).w * small / 100.0;
            if !before.is_empty() {
                cv.text(Font::NewsText, &before, cx - edge - b, y, small, ink);
            }
            if !after.is_empty() {
                cv.text(Font::NewsText, &after, cx + edge, y, small, ink);
            }
            if idle {
                cv.text_mid(Font::NewsText, x.artist, cx, cy + bh / 2.0 + big * 0.12 + small, small, ink);
            }
        }
        cv.wash(
            (0.0, 0.0, w, h),
            (w * 0.5, h * 0.44),
            (w * 0.74, h * 0.66),
            &[(0.45, Col::hex(0x121020).a(0.0)), (0.72, Col::hex(0x121020).a(0.41)), (1.0, Col::hex(0x100E1A).a(0.83))],
        );
    }
}

// ================= Book =================

struct Phrase {
    words: Vec<Word>,
    s: f64,
    e: f64,
    dx: f64,
    dy: f64,
    verse: bool,
}
enum Text {
    Wait(Font, String, bool),
    Set(std::rc::Rc<Shape>, f64),
} // a row of the page: still to be laid out, or ready (and its size)
struct Sheet {
    x: Vec<(f64, f64)>,
    width: f64,
    rows: Vec<(f64, f64, f64, Text)>,
    set: usize,
}
#[derive(Default)]
struct Book {
    ph: Vec<Phrase>,
    sheets: HashMap<usize, Sheet>,
    size: (f64, f64),
    pic: Option<(Tex, Tex)>,
    cam: f64,
    vel: f64,
    on: Option<usize>,
    look: Option<(usize, f64, f64, f64, f64)>,
}

const PAPER: Col = Col::hex(0x94C2FC);
const INK: Col = Col::hex(0x0C10A8);
/// The room round the screen in the smeared picture, in screen heights, and how much smaller than the screen it is made.
const ROOM: f64 = 0.30;
const SHRINK: f64 = 2.0;

impl Book {
    fn read(&mut self, song: &Song) {
        for l in &song.lines {
            let n = l.words.len();
            let parts = if n > 9 { n.div_ceil(8) } else { 1 };
            for k in 0..parts {
                let words = l.words[n * k / parts..n * (k + 1) / parts].to_vec();
                let (s, e) = (words[0].a, words.last().unwrap().b.max(words.last().unwrap().a + 60.0));
                let gap = self.ph.last().map_or(0.0, |q| s - q.e);
                if gap > 7000.0 {
                    let a = self.ph.last().unwrap().e;
                    self.ph.push(Phrase { words: vec![], s: a + 2200.0, e: s - 500.0, dx: 0.0, dy: 0.0, verse: true });
                }
                self.ph.push(Phrase { words, s, e, dx: 0.0, dy: 0.0, verse: gap > 2500.0 });
            }
        }
        // each page is reached by a whip up or down to the right, never the same way three times running
        let (mut run, mut was) = (0, false);
        for (i, q) in self.ph.iter_mut().enumerate() {
            let mut up = rnd(i as i64, 31) < 0.5;
            if run >= 2 && up == was {
                up = !up;
            }
            run = if up == was { run + 1 } else { 1 };
            was = up;
            let a = (24.0 + 36.0 * rnd(i as i64, 37)).to_radians();
            q.dx = a.cos();
            q.dy = if up { -a.sin() } else { a.sin() };
        }
    }
    fn letter(x: &Cx) -> f64 {
        (x.h * 0.104).min(x.w * 0.075).clamp(6.0, 220.0)
    }
    /// Plans a page: what its rows say. Laying them out comes later, a few at a time.
    fn plan(&self, g: &Gfx, x: &Cx, i: usize) -> Sheet {
        static PROSE: &str = include_str!("../assets/prose.txt");
        let pool: Vec<&str> = PROSE.split_whitespace().collect();
        let (ph, size, id, w, h) = (&self.ph[i], Self::letter(x), i as i64, x.w, x.h);
        let (pitch, space) = (size * 1.16, size * 0.26);
        let mut s = Sheet { x: vec![], width: 0.0, rows: vec![], set: 0 };
        let mut at = 0.0;
        for q in &ph.words {
            let q = g.shape(Font::Pop, &q.t);
            let wd = q.w * size * 0.0095;
            s.x.push((at, wd));
            s.rows.push((at, 0.0, wd, Text::Set(q, size * 0.0095)));
            at += wd + space;
        }
        s.width = (at - space).max(0.0);
        let mut n = (rnd(id, 1) * (pool.len() - 1) as f64) as usize;
        let slanted = rnd(id, 2) < 0.35;
        let (from, to) = (-w * 0.45 - h * 0.7, s.width * 0.6 + w * 1.2 + h * 0.7);
        let mut fill = |x0: f64, x1: f64, y: f64, f: Font, right: bool| {
            let mut t = String::new();
            let mut est = 0.0;
            while est < x1 - x0 + if right { size * 2.0 } else { 0.0 } {
                let q = pool[n % pool.len()];
                n += 1;
                if !t.is_empty() {
                    t.push(' ');
                }
                t.push_str(q);
                est += (q.len() + 1) as f64 * size * 0.44;
            }
            s.rows.push((if right { x1 } else { x0 }, y, 0.0, Text::Wait(f, t, right)));
        };
        let reach = (h * 1.22 / pitch).ceil() as i64;
        // from the lyric outwards, so that what is seen first is laid out first
        for r in (0..=reach * 2).map(|k| if k % 2 == 0 { k / 2 } else { -(k + 1) / 2 }) {
            let y = r as f64 * pitch;
            let f = if slanted && r <= 0 { Font::SerifI } else { Font::Serif };
            if r != 0 {
                if ph.verse && r == -1 && !ph.words.is_empty() {
                    continue;
                }
                fill(from - rnd(id, r + 40) * size * 4.0, to, y, if r < 0 { f } else { Font::Serif }, false);
            } else if ph.words.is_empty() {
                fill(from, to, y, Font::Serif, false);
            } else {
                if !ph.verse {
                    fill(from, -space * 1.45, y, f, true);
                }
                let e = at - space;
                fill(e + space, to.max(e + w), y, Font::Serif, false);
            }
        }
        s
    }
    fn lay(g: &Gfx, s: &mut Sheet, size: f64, most: usize) -> usize {
        let mut done = 0;
        while s.set < s.rows.len() && done < most {
            let r = &mut s.rows[s.set];
            s.set += 1;
            if let Text::Wait(f, t, right) = &r.3 {
                let q = std::rc::Rc::new(g.fresh(*f, t));
                r.2 = q.w * size / 100.0;
                if *right {
                    r.0 -= r.2;
                }
                r.3 = Text::Set(q, size / 100.0);
                done += 1;
            }
        }
        done
    }
    fn whip(&self, i: usize) -> f64 {
        (self.ph[i].s - self.ph[i - 1].e + 200.0).clamp(330.0, 560.0)
    }

    fn head(ph: &Phrase, s: &Sheet, p: f64) -> f64 {
        let ws = &ph.words;
        let Some(i) = ws.iter().rposition(|q| q.a <= p) else { return 0.0 };
        let next = ws.get(i + 1);
        let end = match next {
            Some(n) if n.a - ws[i].b < 700.0 => n.a,
            _ => ws[i].b,
        };
        let to = if next.is_some() { s.x[i + 1].0 } else { s.x[i].0 + s.x[i].1 };
        s.x[i].0 + (to - s.x[i].0) * ((p - ws[i].a) / (end - ws[i].a).max(60.0)).clamp(0.0, 1.0)
    }
    fn sheet(cv: &mut Cv, s: &Sheet, x: f64, y: f64, head: f64, size: f64, view: (f64, f64, f64, f64)) {
        if head >= 1.0 {
            cv.rrect(x - size * 0.10, y - size * 0.86, head + size * 0.17, size * 1.12, size * 0.13, Col::hex(0xBEFF12));
        }
        for r in &s.rows {
            let (rx, ry) = (x + r.0, y + r.1);
            if ry < view.1 - size || ry > view.3 + size * 1.2 || rx > view.2 || rx + r.2 < view.0 {
                continue;
            }
            if let Text::Set(q, k) = &r.3 {
                cv.push(Mat::new(*k, 0.0, 0.0, *k, rx, ry));
                cv.shape(q, INK);
                cv.pop();
            }
        }
    }

    fn prepare(&mut self, g: &Gfx, fx: &Fx, x: &Cx, px: f64) {
        let (w, h, p) = (x.w, x.h, x.p);
        self.look = None;
        if self.ph.is_empty() {
            self.read(x.song);
        }
        if self.ph.is_empty() {
            return;
        }
        if self.size != (w, h) {
            self.size = (w, h);
            self.sheets.clear();
            self.pic = None;
            self.on = None;
        }
        // which page, and how far through a whip: it changes page where it is fastest, and lands as the next line gets under way
        let (mut cur, mut way, mut off, mut speed, far) = (0, 0, 0.0, 0.0, h * 0.62);
        for i in 1..self.ph.len() {
            let d = self.whip(i);
            let t0 = self.ph[i].s + 90.0 - d;
            let cut = t0 + d * 0.45;
            if p < t0 {
                break;
            }
            way = i;
            if p < cut {
                let u = (p - t0) / (cut - t0);
                off = -far * u.powf(2.5);
                speed = far * 2.5 * u.powf(1.5) / (cut - t0);
                break;
            }
            cur = i;
            let v = ((p - cut) / (d * 0.55)).clamp(0.0, 1.0);
            off = far * (1.0 - v).powf(3.05);
            speed = far * 3.05 * (1.0 - v).powf(2.05) / (d * 0.55);
        }
        let size = Self::letter(x);
        self.sheets.retain(|k, _| *k + 2 >= cur && *k <= cur + 3);
        for i in cur..(cur + 3).min(self.ph.len()) {
            if !self.sheets.contains_key(&i) {
                let s = self.plan(g, x, i);
                self.sheets.insert(i, s);
            }
            // the page on show has to be whole; the ones to come are laid out a row a frame
            if Self::lay(g, self.sheets.get_mut(&i).unwrap(), size, if i == cur { usize::MAX } else { 1 }) > 0 {
                break;
            }
        }
        let s = &self.sheets[&cur];
        let head = Self::head(&self.ph[cur], s, p);
        let mut aim = (-w * 0.30 + head * 0.42).max(head - w * 0.76);
        if s.x.is_empty() {
            aim += ((p - self.ph[cur].s) * 0.00002).min(0.5) * w;
        }
        if self.on != Some(cur) || (self.cam - aim).abs() > w {
            self.cam = aim;
            self.vel = 0.0;
            self.on = Some(cur);
        }
        let n = (x.dt / 0.01).ceil().max(1.0);
        for _ in 0..n as usize {
            let d = x.dt / n;
            self.vel += (-11.0 * self.vel - 30.25 * (self.cam - aim)) * d;
            self.cam += self.vel * d;
        }
        let len = speed * 60.0 / h;
        let q = &self.ph[way];
        let (bx, by) = (-self.cam + q.dx * off, h * 0.53 + q.dy * off);
        let mix = if len <= 0.004 { 0.0 } else { ((len / 0.004).ln() / (0.028f64 / 0.004).ln()).min(1.0) };
        self.look = Some((cur, bx, by, head, mix));
        if mix <= 0.004 {
            return;
        }
        // the page, and as much round it as the smear can reach, drawn small and smeared along the way the camera is going
        let m = h * ROOM;
        let k = px / SHRINK;
        let (tw, th) = (((w + m * 2.0) * k) as u32, ((h + m * 2.0) * k) as u32);
        if self.pic.is_none() {
            let (Ok(a), Ok(b)) = (g.texture(tw, th), g.texture(tw, th)) else { return };
            self.pic = Some((a, b));
        }
        let (a, b) = self.pic.as_ref().unwrap();
        g.begin(Some(a), Some(PAPER));
        let mut cv = Cv::new(g, Mat::mv(m, m).then(Mat::sc(k, k)));
        Self::sheet(&mut cv, s, bx, by, head, size, (-m, -m, w + m, h + m));
        let _ = g.end();
        let l = len.min(0.52) * h;
        let (ux, uy) = ((q.dx * l / (w + m * 2.0)) as f32, (q.dy * l / (h + m * 2.0)) as f32);
        let mean = PAPER.mix(INK, 0.16);
        g.shade(Some(b), &fx.smear, &[[ux / 16.0, uy / 16.0, 1.0, 0.0], [0.0; 4]], &[Some(&a.srv)], false);
        g.shade(Some(a), &fx.smear, &[[ux, uy, (1.0 + (len * 1.7).min(0.85)) as f32, 0.0], [mean.r, mean.g, mean.b, 0.0]], &[Some(&b.srv)], false);
    }
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        let (w, h) = (x.w, x.h);
        cv.rect(0.0, 0.0, w, h, PAPER);
        if let Some((cur, bx, by, head, mix)) = self.look {
            if mix < 0.996 {
                Self::sheet(cv, &self.sheets[&cur], bx, by, head, Self::letter(x), (0.0, 0.0, w, h));
            }
            if let (true, Some((a, _))) = (mix > 0.004, &self.pic) {
                let m = h * ROOM;
                cv.image(&a.bmp, -m, -m, w + m * 2.0, h + m * 2.0, mix);
            }
        }
        cv.wash(
            (0.0, 0.0, w, h),
            (w / 2.0, h / 2.0),
            (w * 0.82, h * 0.86),
            &[(0.48, Col::hex(0x060828).a(0.0)), (0.78, Col::hex(0x060828).a(0.27)), (1.0, Col::hex(0x04051C).a(0.69))],
        );
    }
}
