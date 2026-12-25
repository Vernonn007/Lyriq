//! A song's lyrics on the clock, and the ways the styles cut them up.

use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub t: String,
    pub a: f64,
    pub b: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub a: f64,
    pub b: f64,
    pub words: Vec<Word>,
}
impl Line {
    pub fn text(&self) -> String {
        self.words.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ")
    }
}

/// A run of words shown together: from word `from` up to (not including) `to`.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub start: f64,
    pub exit: f64,
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Song {
    pub id: u64,
    pub lines: Vec<Line>,
    /// every word in order, and the line it is in
    pub words: Vec<Word>,
    pub line_of: Vec<usize>,
    pub pages: Vec<Page>,
    pub verses: Vec<Page>,
    /// the words two at a time, as the Orb shows them: (first word, how many)
    pub pairs: Vec<(usize, usize)>,
    pub gaps: Vec<(f64, f64)>,
    /// the emoji of every word that has one
    pub emoji: Vec<Option<&'static str>>,
}

static NEXT: AtomicU64 = AtomicU64::new(1);

impl Song {
    pub fn new(lines: Vec<Line>, duration: f64) -> Song {
        let lines: Vec<Line> = lines.into_iter().filter(|l| !l.words.is_empty()).collect();
        let mut s = Song { id: NEXT.fetch_add(1, Ordering::Relaxed), ..Default::default() };
        for (i, l) in lines.iter().enumerate() {
            let base = s.words.len();
            for w in &l.words {
                s.words.push(w.clone());
                s.line_of.push(i);
            }
            let n = l.words.len();
            // long lines are shown in parts of at most nine words
            let parts = n.div_ceil(9);
            let per = n.div_ceil(parts);
            let mut at = 0;
            while at < n {
                let to = (at + per).min(n);
                s.pages.push(Page { start: s.words[base + at].a, exit: 0.0, from: base + at, to: base + to });
                at = to;
            }
            let mut k = 0;
            while k < n {
                s.pairs.push((base + k, 2.min(n - k)));
                k += 2;
            }
        }
        // a verse ends at a real pause: the gap before the next line is clearly longer than usual
        let starts: Vec<f64> = lines.iter().map(|l| l.words[0].a).collect();
        let mut g: Vec<f64> = starts.windows(2).map(|w| w[1] - w[0]).collect();
        g.sort_by(f64::total_cmp);
        let typical = if g.is_empty() { 3000.0 } else { g[g.len() / 2] };
        let brk = (typical * 1.7).max(typical + 1800.0);
        let (mut at, mut ps, mut pe) = (0usize, 0.0, 0.0);
        for l in &lines {
            let (st, last) = (l.words[0].a, l.words.last().unwrap());
            let en = last.b.max(last.a + 250.0);
            let new = match s.verses.last() {
                None => true,
                Some(v) => st - ps > brk || st - pe > 3500.0 || v.to - v.from + l.words.len() > 48,
            };
            if new {
                s.verses.push(Page { start: st, exit: 0.0, from: at, to: at });
            }
            at += l.words.len();
            s.verses.last_mut().unwrap().to = at;
            ps = st;
            pe = en;
        }
        for list in [&mut s.pages, &mut s.verses] {
            for i in 0..list.len() {
                let last = &s.words[list[i].to - 1];
                let mut x = last.b.max(last.a + 250.0) + 2200.0;
                if i + 1 < list.len() {
                    x = x.min(list[i + 1].start);
                }
                list[i].exit = x.max(list[i].start + 300.0);
            }
        }
        if let Some(f) = lines.first() {
            if f.a > 4000.0 {
                s.gaps.push((0.0, f.a));
            }
        }
        for w in lines.windows(2) {
            if w[1].a - w[0].b > 4000.0 {
                s.gaps.push((w[0].b, w[1].a));
            }
        }
        if let Some(l) = lines.last() {
            if duration - l.b > 4000.0 {
                s.gaps.push((l.b, duration));
            }
        }
        s.emoji = crate::words::emojis(&lines);
        s.lines = lines;
        s
    }
    /// The last word that has begun by `p`.
    pub fn at(&self, p: f64) -> Option<usize> {
        self.words.partition_point(|w| w.a <= p).checked_sub(1)
    }
    pub fn line_at(&self, p: f64) -> Option<usize> {
        self.lines.partition_point(|l| l.a <= p).checked_sub(1)
    }
    pub fn in_gap(&self, p: f64) -> bool {
        self.gaps.iter().any(|g| p >= g.0 && p < g.1)
    }

    /// The made-up verse the previews sing; it fits in eight seconds.
    pub fn sample(short: bool) -> Song {
        let mut lines: Vec<Line> =
            [("Hold on to the light", 500.0, 2700.0), ("We are running all night", 2950.0, 5150.0), ("Never letting you go", 5400.0, 7500.0)]
                .iter()
                .map(|(t, a, b)| {
                    let ws: Vec<&str> = t.split(' ').collect();
                    let tot: f64 = ws.iter().map(|w| w.len() as f64 + 2.0).sum();
                    let mut x = *a;
                    let words = ws
                        .iter()
                        .map(|w| {
                            let d = (b - a) * (w.len() as f64 + 2.0) / tot;
                            let q = Word { t: w.to_string(), a: x, b: x + d * 0.92 };
                            x += d;
                            q
                        })
                        .collect();
                    Line { a: *a, b: *b, words }
                })
                .collect();
        if short {
            lines = lines
                .iter()
                .flat_map(|l| l.words.clone())
                .collect::<Vec<_>>()
                .chunks(2)
                .map(|c| Line { a: c[0].a, b: c.last().unwrap().b, words: c.to_vec() })
                .collect();
        }
        Song::new(lines, 8000.0)
    }
}
