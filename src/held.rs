//! Held notes: a lyric file only knows where lines start, so a held "loooove" gets a guessed, short slot. While the song plays, the sound is
//! watched: when a word's slot is about to end but the voice is still on the same steady note, the next word waits until a new note begins or
//! the sound dies away. What is learnt is kept for the song.

use crate::{app::roaming, audio::Audio, song::*};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Held {
    key: String,
    saved: Option<HashMap<String, Vec<[i64; 2]>>>,
    song: u64,
    line: Option<usize>,
    skip: bool,
    from: usize,
    refer: f64,
    done: HashSet<usize>,
    gave: Option<usize>,
    hold: Option<Hold>,
}
struct Hold {
    word: usize,
    base: Vec<(f64, f64)>,
    end: f64,
    shift: f64,
    at: f64,
}
const SMALL: [&str; 55] = [
    "the", "a", "an", "and", "or", "but", "so", "if", "as", "of", "to", "in", "on", "at", "by", "for", "from", "with", "is", "it", "its", "be", "am",
    "are", "was", "i", "i'm", "im", "i'll", "ill", "my", "your", "we", "he", "she", "they", "them", "this", "that", "these", "those", "do", "did",
    "don't", "dont", "not", "no", "oh", "uh", "yeah", "", "", "", "", "",
];

fn lengthen(l: &mut [Line], words: &mut [Word], k: usize, g0: usize, i: usize, base: &[(f64, f64)], end: f64, by: f64) {
    let w = &mut l[k].words;
    w[i].b = base[i].1 + by;
    for j in i + 1..w.len() {
        w[j].a = base[j].0 + by;
        w[j].b = base[j].1 + by;
    }
    for (j, q) in w.iter().enumerate().skip(i) {
        if let Some(x) = words.get_mut(g0 + j) {
            *x = q.clone();
        }
    }
    l[k].b = end.max(l[k].words.last().unwrap().b);
}
impl Held {
    fn all(&mut self) -> &mut HashMap<String, Vec<[i64; 2]>> {
        self.saved.get_or_insert_with(|| {
            std::fs::read_to_string(roaming().join("holds.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
        })
    }
    pub fn song(&mut self, key: &str) {
        self.key = key.into();
        self.done.clear();
        self.line = None;
        self.hold = None;
        self.gave = None;
    }
    /// Puts in what was learnt the last times the song was heard.
    pub fn saved(&mut self, l: &mut [Line]) {
        let k = self.key.clone();
        for [g, by] in self.all().get(&k).cloned().unwrap_or_default() {
            let (g, mut g0) = (g.max(0) as usize, 0);
            for k in 0..l.len() {
                let n = l[k].words.len();
                if g < g0 + n {
                    let base: Vec<_> = l[k].words.iter().map(|w| (w.a, w.b)).collect();
                    let end = l[k].b;
                    lengthen(l, &mut [], k, 0, g - g0, &base, end, by as f64);
                    self.done.insert(g);
                    break;
                }
                g0 += n;
            }
        }
    }
    pub fn tick(&mut self, s: &mut Song, p: f64, a: &Audio) {
        if s.id != self.song {
            self.song = s.id;
            self.line = None;
            self.hold = None;
            self.gave = None;
        }
        let Some(k) = s.line_at(p) else { return };
        if self.line != Some(k) {
            self.line = Some(k);
            self.hold = None;
            self.gave = None;
            self.skip = k == 0 || s.lines[k].a - s.lines[k - 1].b > 3000.0;
            self.from = s.lines[..k].iter().map(|l| l.words.len()).sum();
            self.refer = a.flux(8000.0);
        }
        let ws = &s.lines[k].words;
        let i = match &self.hold {
            Some(h) => h.word,
            None => match ws.iter().rposition(|w| w.a <= p) {
                Some(i) => i,
                None => return,
            },
        };
        let g = self.from + i;
        let thr = 0.6 * self.refer;
        if self.hold.is_none() {
            if self.skip || self.done.contains(&g) || self.gave == Some(g) {
                return;
            }
            let (st, end) = (ws[i].a, ws[i].b);
            let t = ws[i].t.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
            if t.chars().count() < 2 || SMALL.contains(&t.as_str()) {
                self.gave = Some(g);
                return;
            }
            if p < end - 80.0 {
                return;
            }
            let Some((new, peak, cur)) = a.probe(p - (st + ((end - st) * 0.35).min(180.0)), thr) else { return };
            if new.is_some() || cur <= 0.6 || cur < peak - 0.6 {
                self.gave = Some(g);
                return;
            }
            self.hold = Some(Hold { word: i, base: ws.iter().map(|w| (w.a, w.b)).collect(), end: s.lines[k].b, shift: 0.0, at: p - 40.0 });
        }
        let next = s.lines.get(k + 1).map_or(f64::INFINITY, |l| l.a);
        let h = self.hold.as_mut().unwrap();
        let n = h.base.len();
        let most = (if n - 1 == i { 2200.0f64 } else { 2500.0 }).min(next - 120.0 - h.base[n - 1].1).max(0.0);
        let mut free = match a.probe(p - h.at, thr) {
            Some((Some(ago), ..)) => Some((p - ago).max(h.at)),
            Some((None, peak, cur)) if cur < peak - 0.9 && p - h.at > 150.0 => Some(p),
            _ => None,
        };
        let want = p + 80.0 - h.base[i].1;
        if free.is_none() && want >= most {
            free = Some(h.base[i].1 + most);
        }
        let Some(f) = free else {
            if want > h.shift + 15.0 {
                h.shift = want;
                lengthen(&mut s.lines, &mut s.words, k, self.from, i, &h.base, h.end, want);
            }
            return;
        };
        let by = (f - h.base[i].1).clamp(0.0, most);
        lengthen(&mut s.lines, &mut s.words, k, self.from, i, &h.base, h.end, by);
        self.hold = None;
        self.done.insert(g);
        self.gave = Some(g);
        if by >= 150.0 {
            let key = self.key.clone();
            let m = self.all();
            if m.len() > 1500 {
                m.clear();
            }
            let l = m.entry(key).or_default();
            l.retain(|x| x[0] != g as i64);
            l.push([g as i64, by.round() as i64]);
            let t = serde_json::to_string(&*m).unwrap_or_default();
            let _ = std::fs::create_dir_all(roaming());
            let _ = std::fs::write(roaming().join("holds.json"), t);
        }
    }
}
pub fn test() -> Vec<(&'static str, bool)> {
    let w = |t: &str, a: f64, b: f64| Word { t: t.into(), a, b };
    let mut l = vec![Line { a: 0.0, b: 900.0, words: vec![w("a", 0.0, 300.0), w("love", 300.0, 600.0), w("you", 600.0, 900.0)] }];
    let mut all = l[0].words.clone();
    let base: Vec<_> = all.iter().map(|w| (w.a, w.b)).collect();
    lengthen(&mut l, &mut all, 0, 0, 1, &base, 900.0, 500.0);
    vec![("a held word pushes the next ones back", all[1].b == 1100.0 && all[2].a == 1100.0 && l[0].b == 1400.0 && all[0].b == 300.0)]
}
