//! The show for Michael Jackson's songs: six stages, picked by the song, and a dancer who comes up for the famous lines.

use crate::{gfx::*, styles::*, words::plain};
use std::f64::consts::{PI, TAU};

type P = (f64, f64);
fn h(n: i64) -> f64 {
    let mut x = (n as u32).wrapping_mul(2654435761);
    x ^= x >> 15;
    x = x.wrapping_mul(2246822519);
    x ^= x >> 13;
    (x & 0xFFFFFF) as f64 / 0x1000000 as f64
}
fn tidy(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect()
}
/// 1 moonwalk stage, 2 noir, 3 thriller fog, 4 beat machine, 5 disco, 6 gold record.
fn look_of(title: &str) -> i64 {
    let t = tidy(title);
    let any = |k: &[&str]| k.iter().any(|k| t.contains(k));
    if any(&["thriller", "ghosts", "is it scary", "threatened", "heartbreak hotel", "this place hotel", "morphine"]) {
        3
    } else if any(&["smooth criminal", "dangerous", "dirty diana", "leave me alone", "who is it", "they dont care", "in the closet"]) {
        2
    } else if any(&[
        "beat it",
        "bad",
        "jam",
        "scream",
        "speed demon",
        "black or white",
        "the way you make me feel",
        "just good friends",
        "blood on the dance floor",
        "slave to the rhythm",
    ]) {
        4
    } else if any(&[
        "dont stop",
        "rock with you",
        "wanna be startin",
        "off the wall",
        "blame it on the boogie",
        "shake your body",
        "can you feel it",
        "love never felt so good",
        "you rock my world",
        "workin day and night",
        "get on the floor",
    ]) {
        5
    } else if t == "ben"
        || any(&[
            "man in the mirror",
            "human nature",
            "heal the world",
            "you are not alone",
            "earth song",
            "gone too soon",
            "out of my life",
            "childhood",
            "will you be there",
            "remember the time",
            "stranger in moscow",
            "butterflies",
            "cant stop loving",
            "girlfriend",
            "one more chance",
            "got to be there",
        ])
    {
        6
    } else {
        1
    }
}
/// A shout between the words: "hee-hee", "ow", "shamone".
fn shout(s: &str) -> bool {
    let low = s.to_lowercase();
    let mut w = String::new();
    for c in low.chars().filter(|c| c.is_alphabetic()) {
        if !w.ends_with(c) {
            w.push(c);
        }
    }
    low.contains("hee") || ["shamone", "cmon", "aow", "ow", "wo", "ho", "hoho", "chika", "tcha", "haha", "hehe"].contains(&w.as_str())
}
/// The lines the dancer comes up for: the song, the words, his move, and which time they are sung.
const CUES: [(&str, &str, usize, usize); 14] = [
    ("billie jean", "billie jean is not my lover", 1, 1),
    ("billie jean", "billie jean is not my lover", 4, 3),
    ("thriller", "cause this is thriller", 3, 1),
    ("thriller", "thriller night", 3, 2),
    ("smooth criminal", "annie are you ok", 2, 1),
    ("smooth criminal", "youve been hit by", 2, 1),
    ("dont stop", "dont stop til you get enough", 4, 1),
    ("rock with you", "rock with you", 4, 2),
    ("beat it", "just beat it", 5, 1),
    ("beat it", "showdown", 5, 1),
    ("bad", "bad bad really really bad", 6, 1),
    ("black or white", "its black or white", 6, 1),
    ("the way you make me feel", "hee hee", 6, 1),
    ("jam", "jam", 5, 3),
];
fn cues(x: &Cx) -> Vec<(f64, usize)> {
    let t = tidy(x.title);
    let w: Vec<String> = x.song.words.iter().map(|w| plain(&w.t)).collect();
    let mut out = vec![];
    for (song, line, mv, nth) in CUES {
        if !(t == song || t.starts_with(&format!("{song} ")) || song.len() > 5 && t.contains(song)) {
            continue;
        }
        let k: Vec<&str> = line.split(' ').collect();
        let (mut i, mut seen) = (0, 0);
        while i + k.len() <= w.len() {
            if k.iter().zip(&w[i..]).all(|(a, b)| a == b) {
                seen += 1;
                if seen == nth {
                    out.push((x.song.words[i].a, mv));
                    break;
                }
                i += k.len();
            } else {
                i += 1;
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
fn poly(cv: &Cv, p: &[P], c: Col) {
    if let Some(s) = cv.g.outline_of(&[p.to_vec()], true) {
        cv.shape(&s, c);
    }
}
fn beam(cv: &Cv, p: &[P], from: P, len: f64, c: Col, a: f64) {
    if let Some(s) = cv.g.outline_of(&[p.to_vec()], true) {
        cv.shape_lit(&s, from, (len, len), &[(0.0, c.a(a)), (1.0, c.a(0.0))]);
    }
}
fn oval(g: &Gfx) -> Option<Shape> {
    g.outline_of(
        &[(0..120)
            .map(|i| {
                let a = i as f64 / 120.0 * TAU;
                (a.cos(), a.sin())
            })
            .collect()],
        true,
    )
}
fn spark(cv: &mut Cv, x: f64, y: f64, r: f64, a: f64, c: Col) {
    if r < 0.5 || a < 0.01 {
        return;
    }
    const K: f64 = 0.16;
    cv.push(Mat::new(r, 0.0, 0.0, r, x, y));
    poly(cv, &[(0.0, -1.0), (K, -K), (1.0, 0.0), (K, K), (0.0, 1.0), (-K, K), (-1.0, 0.0), (-K, -K)], c.a(a));
    cv.pop();
}
/// Each letter and how far its middle is from the word's, at 100 units.
fn spread(g: &Gfx, t: &str) -> Vec<(String, f64)> {
    let l = letters(t);
    let (mut s, mut cum) = (String::new(), vec![0.0]);
    for c in &l {
        s += c;
        cum.push(g.shape(Font::Pop, &s).w);
    }
    let all = cum[l.len()];
    l.into_iter().enumerate().map(|(i, c)| (c, (cum[i] + cum[i + 1]) / 2.0 - all / 2.0)).collect()
}

#[derive(Default)]
pub struct King {
    song: u64,
    title: String,
    cues: Vec<(f64, usize)>,
}
#[derive(Default)]
struct Pose {
    lean: f64,
    head: f64,
    hip: [f64; 2],
    knee: [f64; 2],
    sh: [f64; 2],
    el: [f64; 2],
    toe: f64,
    x: f64,
    xs: f64,
    rot: f64,
    spark: bool,
}
struct Now {
    p: f64,
    e: f64,
    hit: f64,
    i: i64,
    spot: f64,
    accent: Col,
}

impl Show for King {
    fn draw(&mut self, cv: &mut Cv, x: &Cx) {
        let s = x.song;
        if s.words.is_empty() {
            return;
        }
        if self.song != s.id || self.title != x.title {
            self.song = s.id;
            self.title = x.title.into();
            self.cues = cues(x);
        }
        let (w, hh, p) = (x.w, x.h, x.p);
        let look = match x.ex.set.int("MjLook", 0) {
            v @ 1..=6 => v,
            _ => look_of(x.title),
        };
        let n = s.words.len();
        let i = s.at(p).unwrap_or(0);
        let ad = shout(&s.words[i].t);
        let m = if ad { (0..i).rev().find(|k| !shout(&s.words[*k].t)).unwrap_or(i) } else { i };
        let e = (p - s.words[i].a).max(0.0);
        let em = (p - s.words[m].a).max(0.0);
        let hit = (-e / 170.0).exp().max(x.ex.level.beat * 0.8);
        let t = s.words[m].t.as_str();
        let tw = cv.g.wide(Font::Pop, t);
        let (cx, cy) = (w / 2.0, hh / 2.0);
        let c0 = x.c[0];
        let plate = x.chip.then_some(CHIP);
        let f = Font::Pop;
        let mi = m as i64;
        let mut now = Now { p, e, hit, i: i as i64, spot: cx, accent: c0 };
        match look {
            1 => {
                // the moonwalk stage: words glide in and stop, mirrored in the glossy floor
                moon(cv, w, hh, &now);
                let fy = cy + hh * 0.16;
                let fit = (hh * 0.002).min(0.8 * w / tw);
                let d = if m % 2 == 0 { 1.0 } else { -1.0 };
                let g = eoc(em / 520.0);
                let px = cx - d * 0.2 * w * (1.0 - g);
                let k = fit * (1.0 + 0.05 * hit);
                let op = sm(em / 120.0);
                let c = c0.mix(Col::WHITE, 0.15);
                let up = 40.0 * fit;
                cv.word(f, t, px, fy - up, k, k, d * -5.0 * (1.0 - g), 0.0, op, c, plate);
                cv.word_m(f, t, Mat::sc(k, -k).then(Mat::mv(px, fy + up)), op * 0.2, c, None);
            }
            2 => {
                // noir: the light snaps to each word
                const SIDE: [f64; 6] = [-1.0, 1.0, 0.0, 1.0, -1.0, 0.0];
                let fit = (hh * 0.0019).min(0.5 * w / tw);
                let lim = (w * 0.5 - tw * fit * 0.5 - 24.0).max(0.0);
                let at = |k: usize| (SIDE[k % 6] * 0.17 * w).clamp(-lim, lim);
                let (a, b) = (at(m), at(m + 5));
                let px = a + (b - a) * (-em / 65.0).exp();
                now.spot = cx + px;
                noir(cv, w, hh, &now);
                let k = fit * (1.0 + 0.03 * hit);
                cv.word(f, t, cx + px, cy - hh * 0.06, k, k, 0.0, 0.0, sm(em / 80.0), Col::hex(0xF0F0F0), plate);
            }
            3 => {
                // thriller: words crawl up out of the ground and leave ghosts behind
                fog(cv, w, hh, &now);
                let fit = (hh * 0.002).min(0.8 * w / tw);
                let y = cy + hh * 0.17 * (1.0 - eoc(em / 650.0)) - hh * 0.02;
                let a = sm(em / 220.0);
                let g = ((em - 120.0) / 600.0).clamp(0.0, 1.0);
                for k in (1..5).rev() {
                    let kf = k as f64;
                    let z = fit * (1.0 + 0.035 * kf * g);
                    cv.word(f, t, cx, y - kf * hh * 0.034 * g, z, z, 0.0, 0.0, a * 0.2 / kf * g, Col::hex(0xAAFFC8), None);
                }
                cv.word(f, t, cx, y, fit, fit, 0.0, 0.0, a, c0.mix(Col::hex(0xD7FFE6), 0.65), plate);
            }
            4 => {
                // the beat machine: hard slams
                beaty(cv, w, hh, &now);
                let up = t.to_uppercase();
                let fit = (hh * 0.003).min(0.9 * w / cv.g.wide(f, &up));
                let k = fit * (1.0 + 0.45 * (-em / 70.0).exp() + 0.06 * hit);
                let (px, py) = (cx + (p * 0.09).sin() * w * 0.006 * hit, cy + (p * 0.11).cos() * w * 0.004 * hit);
                let op = sm(em / 40.0);
                let sp = w * 0.02 * hit;
                cv.word(f, &up, px - sp, py, k, k, 0.0, 0.0, op * 0.35 * hit, Col::hex(0x3CE6FF), None);
                cv.word(f, &up, px + sp, py, k, k, 0.0, 0.0, op * 0.35 * hit, Col::hex(0xFF3CC8), None);
                cv.word(f, &up, px, py, k, k, 0.0, 0.0, op, if m % 2 == 0 { c0 } else { Col::WHITE }.mix(Col::WHITE, hit * 0.6), plate);
            }
            5 => {
                // disco: every letter spins in under the mirror ball
                disco(cv, w, hh, &now);
                let fit = (hh * 0.002).min(0.86 * w / tw);
                let u = em / 380.0;
                if u < 1.0 {
                    let k = fit * (1.0 + 0.5 * u);
                    cv.word(f, t, cx, cy - 0.02 * hh, k, k, 0.0, 0.0, 0.3 * (1.0 - u), Col::WHITE, None);
                }
                for (j, (c, off)) in spread(cv.g, t).into_iter().enumerate() {
                    let j = j as f64;
                    let ph = ((em - j * 45.0) / 420.0).clamp(0.0, 1.0);
                    let sx = ((1.0 - eoc(ph)) * 2.5 * PI).cos().abs().max(0.03);
                    let y = -(PI * ph).sin() * 0.05 * hh + (p / 260.0 + j * 0.6).sin() * 0.006 * hh * ph;
                    cv.word(
                        f,
                        &c,
                        cx + off * fit,
                        cy - 0.02 * hh + y,
                        fit * sx,
                        fit,
                        0.0,
                        0.0,
                        sm(ph * 3.0),
                        Col::hex(0xECEEF8).mix(Col::hex(0xFFE2AA), 0.5 + 0.5 * (p / 900.0 + j * 0.5).sin()),
                        None,
                    );
                }
            }
            _ => {
                // the gold record: the last and the next word curve round its rim
                gold(cv, w, hh, &now);
                let r = hh * 0.4;
                let fit = (hh * 0.0016).min(1.5 * r / tw);
                let k = fit * (0.9 + 0.1 * eob(em / 300.0));
                let op = sm(em / 90.0);
                cv.word(f, t, cx + hh * 0.004, cy + hh * 0.007, k, k, 0.0, 0.0, op * 0.7, Col::BLACK, None);
                cv.word(f, t, cx, cy, k, k, 0.0, 0.0, op, Col::hex(0xFFFBEE), None);
                let z = (hh * 0.00074).min(1.0);
                let rr = r * 1.07;
                for (k, top) in [(m.checked_sub(1), true), (Some(m + 1).filter(|k| *k < n), false)] {
                    let Some(q) = k.map(|k| s.words[k].t.as_str()).filter(|t| !shout(t)) else { continue };
                    for (c, off) in spread(cv.g, q) {
                        let u = off * z / rr;
                        let a = if top { -PI / 2.0 + u } else { PI / 2.0 - u };
                        cv.word(
                            f,
                            &c,
                            cx + rr * a.cos(),
                            cy + rr * a.sin(),
                            z,
                            z,
                            a.to_degrees() + if top { 90.0 } else { -90.0 },
                            0.0,
                            0.92,
                            Col::hex(0xFFEEC4),
                            None,
                        );
                    }
                }
            }
        }
        if ad && e < 900.0 {
            // the shout, on a yellow plate
            let q = eob(e / 260.0);
            let a = &s.words[i].t;
            let k = (hh * 0.0007).min(0.3 * w / cv.g.wide(f, a)) * q;
            let sx = if h(now.i + 9) > 0.5 { 1.0 } else { -1.0 };
            cv.word(
                f,
                a,
                cx + w * 0.27 * sx,
                cy - hh * 0.24,
                k,
                k,
                (h(now.i) - 0.5) * 26.0,
                0.0,
                1.0 - sm((e - 650.0) / 250.0),
                Col::hex(0x181208),
                Some(Col::hex(0xFFD65C).a(0.95)),
            );
        }
        if let Some((from, mv)) = self.cues.iter().find(|c| {
            let d = [0.0, 3.6, 3.4, 4.0, 3.4, 3.2, 3.0][c.1] * 1000.0;
            p >= c.0 - 1200.0 && p < c.0 + d + 600.0
        }) {
            let d = [0.0, 3.6, 3.4, 4.0, 3.4, 3.2, 3.0][*mv];
            let t = (p - from + 1200.0) / 1000.0;
            let rise = (t / 0.9).min((d + 1.8 - t) / 0.9).clamp(0.0, 1.0);
            dancer(cv, w, hh, p, *mv, (t - 0.9).clamp(0.0, d), d, rise);
        }
    }
}

fn pose(w: f64, mv: usize, t: f64, u: f64) -> Pose {
    let mut q = Pose { xs: 1.0, x: w * 0.8, ..Default::default() };
    match mv {
        1 => {
            q.x = w * (0.8 - 0.52 * u);
            let f = TAU * 1.25 * t;
            for k in 0..2 {
                let a = f + k as f64 * PI;
                q.hip[k] = 0.33 * a.sin();
                q.knee[k] = 0.1 + 0.4 * (a + 1.2).sin().max(0.0);
            }
            q.lean = -0.04;
            q.sh = [0.35, -0.25];
            q.el = [0.9, 0.3];
        }
        2 => {
            let a = sm((PI * u).sin() * 1.35);
            q.rot = 45.0 * a + if a > 0.95 { (t * 32.0).sin() * 0.5 } else { 0.0 };
            q.sh = [-0.2, 0.15];
            q.el = [0.2, 0.1];
        }
        3 => {
            q.x = w * (0.22 + 0.55 * u);
            let a = (t * 2.2 * PI).sin() * 0.4;
            q.hip = [a, -a];
            q.knee = [0.35 + 0.3 * (-a).max(0.0), 0.35 + 0.3 * a.max(0.0)];
            q.lean = 0.2;
            q.head = 0.22 + 0.15 * ((t * 5.0).floor() % 2.0);
            q.sh = [1.5, 1.35];
            q.el = [-1.3, -1.2];
        }
        4 if t < 1.3 => {
            q.xs = (TAU * 2.0 * sm(t / 1.3)).cos();
            q.sh = [0.5, 0.4];
            q.el = [1.8, 1.9];
            q.toe = 4.0;
            q.hip = [0.05, -0.05];
        }
        4 => {
            q.toe = 5.0;
            q.lean = -0.05;
            q.head = -0.1;
            q.sh = [-0.4, 3.0];
            q.el = [2.0, 0.0];
            q.hip = [0.03, -0.03];
            q.spark = true;
        }
        5 => {
            let l = (PI * (t % 1.0 * 1.6).min(1.0)).sin();
            q.hip[0] = 1.15 * l;
            q.knee = [1.5 * l, 0.1];
            q.sh = [2.2, -0.5];
            q.el = [1.8, 0.6];
            q.lean = -0.05 * l;
        }
        _ => {
            let a = (PI * (t * 0.9 % 1.0)).sin().powi(2);
            q.sh = [-0.3, 0.3 + 2.2 * a];
            q.el = [0.4, 0.4 + 1.5 * a];
            q.head = 0.15 * a;
            q.hip = [0.1, -0.08];
            q.lean = 0.06;
        }
    }
    q
}
fn dancer(cv: &mut Cv, w: f64, hh: f64, p: f64, mv: usize, t: f64, d: f64, rise: f64) {
    let fade = (rise * 1.6).min(1.0);
    if fade < 0.01 {
        return;
    }
    let q = pose(w, mv, t, t / d);
    let s = hh * 0.0031;
    let fy = hh * 0.9;
    let go = |o: P, a: f64, l: f64| (o.0 + a.sin() * l * s, o.1 + a.cos() * l * s);
    let leg = |o: P, k: usize| {
        let a = go(o, q.hip[k], 28.0);
        (a, go(a, q.hip[k] - q.knee[k], 28.0))
    };
    let low = leg((0.0, 0.0), 0).1 .1.max(leg((0.0, 0.0), 1).1 .1);
    let hip = (q.x, fy - low - q.toe * s);
    let top = (hip.0 + q.lean.sin() * 34.0 * s, hip.1 - q.lean.cos() * 34.0 * s);
    let legs = [leg(hip, 0), leg(hip, 1)];
    let arms = [0, 1].map(|k| {
        let e = go(top, q.sh[k], 18.0);
        (e, go(e, q.sh[k] + q.el[k], 18.0))
    });
    let ang = q.lean + q.head;
    let head = (top.0 + ang.sin() * 17.0 * s, top.1 - ang.cos() * 17.0 * s);
    let mut limbs = vec![(hip, top, 12.0)];
    for l in legs {
        limbs.push((hip, l.0, 7.5));
        limbs.push((l.0, l.1, 6.0));
    }
    for a in arms {
        limbs.push((top, a.0, 5.0));
        limbs.push((a.0, a.1, 4.6));
    }
    let body = Col::hex(0x09090C);
    let rim = Col::hex(0x606064);
    let white = Col::WHITE.a(0.92);
    cv.pool(q.x, fy, w * 0.1, hh * 0.03, Col::WHITE, 0.2 * fade * rise);
    cv.fade(fade);
    cv.push(
        Mat::mv(-q.x, -hip.1)
            .then(Mat::sc(q.xs, 1.0))
            .then(Mat::mv(0.0, hip.1 - fy))
            .then(Mat::rot(q.rot))
            .then(Mat::mv(q.x, fy + (1.0 - sm(rise)) * hh * 0.26)),
    );
    for (a, b, t) in &limbs {
        cv.trail(&[*a, *b], t * s + 2.6, rim);
    }
    cv.dot(head.0, head.1, 8.0 * s + 1.3, 8.0 * s + 1.3, rim);
    for (a, b, t) in &limbs {
        cv.trail(&[*a, *b], t * s, body);
    }
    cv.dot(head.0, head.1, 8.0 * s, 8.0 * s, body);
    // white socks, loafers, the glove and its glitter
    for (k, f) in legs {
        let l = (f.0 - k.0).hypot(f.1 - k.1).max(1.0);
        cv.trail(&[(f.0 - (f.0 - k.0) / l * 5.0 * s, f.1 - (f.1 - k.1) / l * 5.0 * s), f], 5.0 * s, white);
        let c = (f.0 + 3.0 * s, f.1 + 1.2 * s);
        cv.dot(c.0, c.1, 6.5 * s, 2.6 * s, body);
        cv.ring(c.0, c.1, 6.5 * s, 2.6 * s, 1.0, rim);
    }
    let g = arms[1].1;
    cv.dot(g.0, g.1, 3.6 * s, 3.6 * s, white);
    let tw = 0.5 + 0.5 * (p / 120.0).sin();
    spark(cv, g.0 + 4.0 * s, g.1 - 4.0 * s, 6.0 * s * (0.4 + tw) * if q.spark { 1.4 } else { 1.0 }, 0.9, Col::WHITE);
    cv.push(Mat::rot(ang.to_degrees()).then(Mat::mv(head.0, head.1)));
    let line = Col::WHITE.a(0.35);
    cv.dot(0.0, -5.5 * s, 14.0 * s, 3.0 * s, body);
    cv.ring(0.0, -5.5 * s, 14.0 * s, 3.0 * s, 1.0, line);
    cv.rrect(-7.5 * s, -15.0 * s, 15.0 * s, 10.5 * s, 2.5 * s, body);
    cv.rring(-7.5 * s, -15.0 * s, 15.0 * s, 10.5 * s, 2.5 * s, 1.0, line);
    cv.rect(-7.5 * s, -8.5 * s, 15.0 * s, 2.2 * s, Col::WHITE.a(0.3));
    cv.pop();
    cv.pop();
    cv.unfade();
}

fn moon(cv: &mut Cv, w: f64, hh: f64, n: &Now) {
    let (cx, fy) = (w / 2.0, hh * 0.66);
    let o = Col::WHITE.a(0.0);
    cv.rect(0.0, 0.0, w, hh, Col::BLACK.a(0.38));
    cv.slope(0.0, fy, w, hh - fy, Col::BLACK.a(0.0), Col::BLACK.a(0.59));
    cv.sweep(0.0, fy - 1.0, w, 2.0, &[(0.0, o), (0.5, Col::WHITE.a(0.353)), (1.0, o)]);
    let c = Col::WHITE.a(0.07);
    for i in -8..=8 {
        let i = i as f64;
        cv.line((cx + i * w * 0.012, fy), (cx + i * w * 0.16, hh), 1.0, c);
    }
    for k in 1..7 {
        let t = k as f64 / 6.0;
        let y = fy + (hh - fy) * t * t;
        cv.line((0.0, y), (w, y), 1.0, c);
    }
    let sx = cx + (n.p / 2200.0).sin() * w * 0.05;
    beam(cv, &[(sx - w * 0.015, 0.0), (sx + w * 0.015, 0.0), (sx + w * 0.17, fy), (sx - w * 0.17, fy)], (sx, 0.0), fy * 1.15, Col::WHITE, 0.3);
    cv.pool(sx, fy + (hh - fy) * 0.18, w * 0.2, (hh - fy) * 0.32, Col::WHITE, 0.3 + 0.12 * n.hit);
}
fn noir(cv: &mut Cv, w: f64, hh: f64, n: &Now) {
    let (p, sx) = (n.p, n.spot);
    cv.rect(0.0, 0.0, w, hh, Col::BLACK.a(0.5 + 0.04 * (p / 37.0).sin() + 0.03 * (p / 91.0).sin()));
    beam(
        cv,
        &[(sx - w * 0.02, -hh * 0.05), (sx + w * 0.02, -hh * 0.05), (sx + w * 0.2, hh * 0.8), (sx - w * 0.2, hh * 0.8)],
        (sx, 0.0),
        hh * 0.9,
        Col::WHITE,
        0.42 + 0.15 * n.hit,
    );
    cv.pool(sx, hh * 0.8, w * 0.22, hh * 0.09, Col::WHITE, 0.4 + 0.15 * n.hit);
    cv.wash((0.0, 0.0, w, hh), (w / 2.0, hh / 2.0), (w * 0.75, hh * 0.75), &[(0.45, Col::BLACK.a(0.0)), (1.0, Col::BLACK.a(0.843))]);
    let f = (p / 70.0) as i64;
    for i in 0..45 {
        cv.rect(h(f * 131 + i * 7) * w, h(f * 71 + i * 13 + 5) * hh, 1.6, 1.6, Col::WHITE.a(0.1));
    }
    if h(f / 7 + 99) < 0.35 {
        let x = h(f / 7) * w;
        cv.line((x, 0.0), (x + 4.0, hh), 1.0, Col::WHITE.a(0.12));
    }
}
fn fog(cv: &mut Cv, w: f64, hh: f64, n: &Now) {
    let p = n.p;
    cv.rect(0.0, 0.0, w, hh, Col::hex(0x081A10).a(0.42));
    cv.pool(w * 0.8, hh * 0.18, hh * 0.24, hh * 0.24, Col::hex(0xBEFFD7), 0.3);
    cv.dot(w * 0.8, hh * 0.18, hh * 0.065, hh * 0.065, Col::hex(0xE1FFEB).a(0.85));
    let mut hill = vec![(0.0, hh), (0.0, hh * 0.84)];
    for i in 1..25 {
        hill.push((w * i as f64 / 24.0, hh * (0.84 - 0.02 * (i as f64 * 0.6 + 1.0).sin() - 0.012 * h(i))));
    }
    hill.push((w, hh));
    poly(cv, &hill, Col::hex(0x0A1811).a(0.8));
    for i in 0..16 {
        let x = w * (i as f64 + 0.5) / 16.0 + (h(i + 200) - 0.5) * w * 0.03;
        stone(
            cv,
            Col::hex(0x0E2018).a(0.78),
            None,
            if i % 5 == 2 {
                1
            } else if i % 7 == 3 {
                2
            } else {
                0
            },
            x,
            hh * 0.855,
            hh * (0.022 + 0.014 * h(i + 240)),
            hh * (0.035 + 0.035 * h(i + 220)),
        );
    }
    let mut l = vec![];
    branch(&mut l, p, (w * 0.09, hh * 0.86), -PI / 2.0 + 0.08, hh * 0.12, hh * 0.012, 7, 1);
    branch(&mut l, p, (w * 0.92, hh * 0.86), -PI / 2.0 - 0.1, hh * 0.1, hh * 0.01, 7, 5);
    for d in 1..8 {
        let v: Vec<_> = l.iter().filter(|b| b.0 == d).collect();
        if v.is_empty() {
            continue;
        }
        let t = v.iter().map(|b| b.1).sum::<f64>() / v.len() as f64;
        let p: Vec<_> = v.into_iter().map(|b| b.2.clone()).collect();
        if let Some(s) = cv.g.outline_of(&p, false) {
            cv.stroke(&s, t, Col::hex(0x050C09).a(0.92));
        }
    }
    for i in 0..7 {
        let i = i as f64;
        cv.pool(
            w * 0.5 + (p / 4000.0 * (1.0 + i * 0.3) + i).sin() * w * 0.5,
            hh * (0.55 + 0.05 * i) + (p / 3000.0 + i * 2.0).sin() * hh * 0.03,
            w * 0.35,
            hh * 0.18,
            Col::hex(0xAAD2B9),
            0.22,
        );
    }
    let dark = Col::hex(0x030806).a(0.96);
    for (i, x) in [0.17, 0.32, 0.5, 0.66, 0.82].iter().enumerate() {
        let k = i as i64;
        stone(
            cv,
            dark,
            Some(Col::hex(0xBEFFD7).a(0.22)),
            [0, 1, 0, 2, 0][i],
            w * x + (h(k + 300) - 0.5) * w * 0.04,
            hh * 0.97,
            hh * (0.055 + 0.025 * h(k + 340)),
            hh * (0.1 + 0.07 * h(k + 320)),
        );
    }
    let top = hh * 0.915;
    for y in [0.03, 0.065] {
        cv.line((0.0, top + hh * y), (w, top + hh * y), 3.0, dark);
    }
    let gap = (w / 70.0).max(16.0);
    let mut x = gap / 2.0;
    let mut tips = vec![];
    while x < w {
        cv.line((x, top), (x, hh), 2.2, dark);
        tips.push(vec![(x - 3.5, top + 1.0), (x, top - hh * 0.018), (x + 3.5, top + 1.0)]);
        x += gap;
    }
    if let Some(s) = cv.g.outline_of(&tips, true) {
        cv.shape(&s, dark);
    }
    let mist = Col::hex(0x96CDAF);
    cv.slope(0.0, hh * 0.72, w, hh * 0.28, mist.a(0.0), mist.a(0.373));
    for i in 0..3 {
        let i = i as f64;
        cv.pool(w * (0.2 + 0.3 * i) + (p / 3500.0 + i * 2.0).sin() * w * 0.08, hh * 0.93, w * 0.25, hh * 0.07, Col::hex(0xAAD7BE), 0.2);
    }
    // lightning, now and then
    let b = (p / 1000.0) as i64;
    let mut fl = 0.0;
    if h(b + 777) < 0.2 {
        let d = p - b as f64 * 1000.0 - h(b + 31) * 500.0;
        if (0.0..400.0).contains(&d) {
            fl = (-d / 110.0).exp() * (0.6 + 0.4 * (d / 14.0).sin());
        }
    }
    if h(n.i * 3 + 5) < 0.2 {
        fl = f64::max(fl, (-n.e / 120.0).exp() * 0.9);
    }
    if fl <= 0.02 {
        return;
    }
    cv.rect(0.0, 0.0, w, hh, Col::hex(0xDCFFEB).a(fl * 0.5));
    if fl > 0.25 {
        let s = b * 17 + n.i;
        let mut x = w * (0.2 + 0.6 * h(s + 4));
        let mut l = vec![(x, 0.0)];
        for k in 1..9 {
            x += (h(s + k * 5) - 0.5) * w * 0.06;
            l.push((x, hh * 0.6 * k as f64 / 8.0));
        }
        cv.trail(&l, 12.0, Col::WHITE.a(fl * 0.25));
        cv.trail(&l, 3.0, Col::WHITE.a(fl));
    }
}
fn stone(cv: &mut Cv, c: Col, rim: Option<Col>, kind: i32, x: f64, y: f64, w: f64, h: f64) {
    match kind {
        0 => {
            cv.rrect(x - w / 2.0, y - h, w, h + w, w / 2.0, c);
            if let Some(r) = rim {
                cv.rring(x - w / 2.0, y - h, w, h + w, w / 2.0, 1.2, r);
            }
        }
        1 => {
            for b in [(x - w * 0.12, y - h, w * 0.24, h + w * 0.3), (x - w * 0.45, y - h * 0.78, w * 0.9, w * 0.22)] {
                cv.rrect(b.0, b.1, b.2, b.3, 0.0, c);
                if let Some(r) = rim {
                    cv.rring(b.0, b.1, b.2, b.3, 0.0, 1.2, r);
                }
            }
        }
        _ => {
            if let Some(s) = cv.g.outline_of(
                &[vec![
                    (x - w * 0.36, y + w * 0.3),
                    (x - w * 0.28, y - h * 0.85),
                    (x, y - h),
                    (x + w * 0.28, y - h * 0.85),
                    (x + w * 0.36, y + w * 0.3),
                ]],
                true,
            ) {
                cv.shape(&s, c);
                if let Some(r) = rim {
                    cv.stroke(&s, 1.2, r);
                }
            }
        }
    }
}
fn branch(l: &mut Vec<(i64, f64, Vec<P>)>, p: f64, o: P, a: f64, len: f64, t: f64, depth: i64, seed: i64) {
    if depth <= 0 || len < 4.0 {
        return;
    }
    let e = (o.0 + a.cos() * len, o.1 + a.sin() * len);
    l.push((depth, t.max(1.0), vec![o, e]));
    let sway = (p / 2600.0 + seed as f64).sin() * 0.02;
    let sp = 0.34 + 0.45 * h(seed * 7 + depth);
    branch(l, p, e, a - sp + sway, len * 0.74, t * 0.68, depth - 1, seed * 3 + 1);
    branch(l, p, e, a + sp * 0.9 + sway, len * 0.7, t * 0.66, depth - 1, seed * 3 + 2);
    if depth > 3 && h(seed * 11 + depth) > 0.55 {
        branch(
            l,
            p,
            (o.0 + (e.0 - o.0) * 0.55, o.1 + (e.1 - o.1) * 0.55),
            a + if h(seed) > 0.5 { 1.1 } else { -1.1 },
            len * 0.5,
            t * 0.5,
            depth - 2,
            seed * 3 + 3,
        );
    }
}
fn beaty(cv: &mut Cv, w: f64, hh: f64, n: &Now) {
    let (cx, cy) = (w / 2.0, hh / 2.0);
    cv.rect(0.0, 0.0, w, hh, Col::BLACK.a(0.45));
    cv.rect(0.0, 0.0, w, hh, Col::WHITE.a(0.16 * n.hit));
    for k in 0..2 {
        let u = (n.e - k as f64 * 90.0) / 520.0;
        if u <= 0.0 || u >= 1.0 {
            continue;
        }
        let r = hh * (0.12 + 0.75 * (1.0 - (1.0 - u) * (1.0 - u)));
        cv.ring(cx, cy, r, r, 3.0 + 5.0 * (1.0 - u), if k == 0 { n.accent } else { Col::WHITE }.a((1.0 - u) * 0.5));
    }
    for i in 0..14 {
        let (s, c) = (i as f64 * TAU / 14.0 + n.i as f64 * 0.3).sin_cos();
        let (a, b) = (hh * 0.3, hh * (0.45 + 0.35 * n.hit));
        cv.line((cx + c * a, cy + s * a), (cx + c * b, cy + s * b), 2.0, Col::WHITE.a(0.25 * n.hit));
    }
}
fn disco(cv: &mut Cv, w: f64, hh: f64, n: &Now) {
    let p = n.p;
    cv.rect(0.0, 0.0, w, hh, Col::hex(0x06060E).a(0.5));
    let (bx, by, br) = (w / 2.0, hh * 0.14, hh * 0.085);
    let at = |a: f64, l: f64| (bx + a.cos() * l, by + a.sin() * l);
    for i in 0..8 {
        let a = p / 3400.0 + i as f64 * PI / 4.0;
        let l = hh * 1.25;
        beam(
            cv,
            &[(bx, by), at(a - 0.04, l), at(a + 0.04, l)],
            (bx, by),
            l,
            Col::hex(if i % 2 == 0 { 0xE1EBFF } else { 0xFFE9C8 }),
            0.13 + 0.07 * n.hit,
        );
    }
    for i in 0..24 {
        let k = i as f64;
        let a = k * 0.262 + p / 7000.0 * if i % 2 == 0 { 1.0 } else { -1.0 };
        let r = hh * (0.2 + 0.75 * h(i + 7));
        let (x, y) = (bx + a.cos() * r * 1.7, by + a.sin() * r * 0.95);
        if y < by + br * 1.4 || x < 0.0 || x > w || y > hh {
            continue;
        }
        let z = hh * (0.01 + 0.012 * h(i + 70));
        cv.pool(x, y, z * 2.2, z * 1.6, Col::WHITE, 0.4 * (0.45 + 0.55 * (p / 320.0 + k * 1.3).sin()).max(0.0));
    }
    cv.pool(bx, by, br * 3.4, br * 3.4, Col::WHITE, 0.2);
    cv.line((bx, 0.0), (bx, by - br), 1.5, Col::WHITE.a(0.35));
    cv.dot(bx, by, br, br, Col::hex(0x0E0E14));
    // the mirror ball: rows of little flat tiles, turning
    let (bands, segs) = (13, 26);
    let rot = p / 3000.0;
    let l = {
        let v: [f64; 3] = [-0.5, -0.55, 0.67];
        let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        v.map(|x| x / n)
    };
    let pt = |t: f64, f: f64| (bx + br * t.sin() * f.sin(), by - br * t.cos());
    for a in 0..bands {
        let (t0, t1) = (PI * a as f64 / bands as f64, PI * (a + 1) as f64 / bands as f64);
        let tm = (t0 + t1) / 2.0;
        for s in 0..segs {
            let (f0, f1) = (rot + TAU * s as f64 / segs as f64, rot + TAU * (s + 1) as f64 / segs as f64);
            let fm = (f0 + f1) / 2.0;
            let nz = tm.sin() * fm.cos();
            if nz < 0.03 {
                continue;
            }
            let lit = (tm.sin() * fm.sin() * l[0] - tm.cos() * l[1] + nz * l[2]).max(0.0);
            let v = if h(a * 97 + s * 13 + (p / 150.0) as i64) > 0.968 { 1.0 } else { (0.16 + 0.62 * lit) * (0.4 + 0.6 * nz) } as f32;
            let c = Col { r: v * 0.94, g: v, b: (v * 1.06 + 0.016).min(1.0), a: 1.0 };
            let k = 0.06;
            poly(
                cv,
                &[
                    pt(lerp(t0, t1, k), lerp(f0, f1, k)),
                    pt(lerp(t0, t1, k), lerp(f1, f0, k)),
                    pt(lerp(t1, t0, k), lerp(f1, f0, k)),
                    pt(lerp(t1, t0, k), lerp(f0, f1, k)),
                ],
                c,
            );
        }
    }
    cv.pool(bx - br * 0.38, by - br * 0.42, br * 0.35, br * 0.28, Col::WHITE, 0.35);
    for i in 0..9 {
        let tw = 0.5 + 0.5 * (p / (260.0 + i as f64 * 31.0) + i as f64).sin();
        spark(cv, h(i + 1) * w, h(i + 40) * hh, hh * 0.012 * (0.4 + tw), 0.5 * tw, Col::hex(0xFFF4E1));
    }
    let u = n.e / 450.0;
    if u < 1.0 {
        for i in 0..8 {
            let a = i as f64 * PI / 4.0 + h(n.i) * 3.0;
            let r = hh * (0.08 + 0.36 * (1.0 - (1.0 - u) * (1.0 - u)));
            spark(cv, w / 2.0 + a.cos() * r * 1.6, hh / 2.0 + a.sin() * r, hh * 0.022 * (1.0 - u), 0.8 * (1.0 - u), Col::WHITE);
        }
    }
}
fn gold(cv: &mut Cv, w: f64, hh: f64, n: &Now) {
    let (cx, cy, r) = (w / 2.0, hh / 2.0, hh * 0.4);
    let g = Col::hex(0xFFD678);
    cv.rect(0.0, 0.0, w, hh, Col::hex(0x140C04).a(0.38));
    cv.pool(cx - w * 0.12, hh * 0.1, w * 0.45, hh * 0.6, g, 0.38);
    let Some(o) = oval(cv.g) else { return };
    let disc = |cv: &mut Cv, r: f64, a: Col, b: Col| {
        cv.push(Mat::new(r, 0.0, 0.0, r, cx, cy));
        cv.shape_lit(&o, (0.0, 0.0), (1.0, 1.0), &[(0.0, a), (1.0, b)]);
        cv.pop();
    };
    disc(cv, r, Col::hex(0x1C140A).a(0.92), Col::hex(0x060503).a(0.92));
    cv.ring(cx, cy, r, r, 2.0, g.a(0.35));
    for k in 1..10 {
        let q = r * (0.36 + k as f64 * 0.065);
        cv.ring(cx, cy, q, q, 1.0, Col::WHITE.a(0.05));
    }
    for s in 0..2 {
        let a = n.p / 2400.0 + s as f64 * PI;
        let mut p = vec![(cx, cy)];
        for k in 0..8 {
            let t = a - 0.35 + 0.1 * k as f64;
            p.push((cx + t.cos() * r, cy + t.sin() * r));
        }
        beam(cv, &p, (cx, cy), r, Col::WHITE, 0.09 + 0.06 * n.hit);
    }
    disc(cv, r * 0.2, Col::hex(0x966822), Col::hex(0x523610));
    cv.dot(cx, cy, r * 0.03, r * 0.03, Col::BLACK.a(0.9));
}
pub fn test() -> Vec<(&'static str, bool)> {
    vec![
        (
            "king: looks",
            look_of("Smooth Criminal (2012 Remaster)") == 2
                && look_of("Don't Stop 'Til You Get Enough") == 5
                && look_of("Billie Jean") == 1
                && look_of("Ben") == 6,
        ),
        ("king: shouts", shout("Hee-hee!") && shout("Owww") && !shout("jean")),
    ]
}
