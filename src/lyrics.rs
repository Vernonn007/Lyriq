//! Finding the words of a song: LRCLIB and NetEase are both asked, every answer is scored against the song that is playing, and the versions that
//! fit are merged into one. Found lyrics are kept in the same cache as the older Lyriq.

use crate::{net, settings::folder, song::*};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::LazyLock;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub secs: f64,
}

#[derive(Clone)]
struct Cand {
    score: f64,
    word: bool,
    lines: Vec<Line>,
    label: String,
}

macro_rules! rx {
    ($n:ident, $s:expr) => {
        static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap());
    };
}
rx!(LEAD, r"^\s*((?:\[\d{1,3}:\d{2}(?:[.:]\d{1,3})?\]\s*)+)(.*)$");
rx!(STAMP, r"\[(\d{1,3}):(\d{2})(?:[.:](\d{1,3}))?\]");
rx!(WORDTAG, r"<\d{1,3}:\d{2}(?:[.:]\d{1,3})?>");
rx!(FEAT, r"(?i)\s*[\(\[](feat\.?|ft\.?|with)\s+[^\)\]]+[\)\]]");
rx!(
    TAIL,
    r"(?i)\s*[-\u{2013}\u{2014}]\s*(\d{4}\s+)?(re-?master(ed)?|mono|stereo|single|radio|live|deluxe|bonus|anniversary|explicit|album|original|remix|acoustic|edit|version)\b.*$|\s*[-–—:]\s*(from|music from|theme from|soundtrack|original (motion picture )?soundtrack|feat\.?|ft\.?|with)\b.*$"
);
rx!(
    PAREN,
    r"(?i)\s*[\(\[]\s*(\d{4}\s+)?(re-?master(ed)?|mono|stereo|single|radio|live|deluxe|bonus|explicit|remix|acoustic|edit|version|from\b)[^\)\]]*[\)\]]"
);
rx!(ARTISTS, r"(?i)\s*(?:,|;|&|\bfeat\.?|\bft\.?|\bfeaturing\b|\bwith\b|\band\b|\bx\b)\s*");
rx!(REMIX, r"(?i)\b(re-?mix(ed|es)?|rmx|re-?work(ed)?|bootleg|mash-?up|vip mix|club mix|dub mix)\b");
rx!(BRACKETS, r"[\(\[][^\)\]]*[\)\]]");
rx!(YLINE, r"^\[(\d+),(\d+)\](.*)$");
rx!(YWORD, r"\((\d+),(\d+),-?\d+\)([^\(]*)");

fn norm(s: &str) -> String {
    let s = FEAT.replace_all(s, "").to_lowercase().replace('&', " and ");
    let t: String = s.nfd().filter(|c| !is_combining_mark(*c)).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn dice(a: &str, b: &str) -> f64 {
    let (x, y): (HashSet<_>, HashSet<_>) = (a.split_whitespace().collect(), b.split_whitespace().collect());
    if x.is_empty() || y.is_empty() {
        0.0
    } else {
        2.0 * x.intersection(&y).count() as f64 / (x.len() + y.len()) as f64
    }
}
pub fn clean(t: &str) -> String {
    let a = FEAT.replace_all(t, "");
    let b = PAREN.replace_all(a.trim(), "");
    let c = TAIL.replace(&b, "").trim().to_string();
    if c.is_empty() {
        t.to_string()
    } else {
        c
    }
}
pub fn first_artist(a: &str) -> String {
    let mut a = a.to_string();
    for sep in [",", ";", " & ", " feat.", " ft.", " featuring ", " x ", " with "] {
        if let Some(i) = a.to_ascii_lowercase().find(sep) {
            if i > 0 {
                a.truncate(i);
            }
        }
    }
    a.trim().to_string()
}
fn title_sim(a: &str, b: &str) -> f64 {
    let (a, b) = (norm(&clean(a)), norm(&clean(b)));
    if a.is_empty() || b.is_empty() {
        0.0
    } else if a == b {
        1.0
    } else {
        dice(&a, &b)
    }
}
fn artist_sim(a: &str, b: &str) -> f64 {
    let l = |s: &str| ARTISTS.split(s).map(norm).filter(|q| !q.is_empty()).collect::<Vec<_>>();
    let (a, b) = (l(a), l(b));
    if a.is_empty() || b.is_empty() {
        return 0.5;
    }
    a.iter().flat_map(|x| b.iter().map(move |y| if x == y { 1.0 } else { dice(x, y) })).fold(0.0, f64::max)
}
fn album_sim(a: &str, b: &str) -> f64 {
    let (a, b) = (norm(&clean(a)), norm(&clean(b)));
    if a.is_empty() || b.is_empty() {
        0.0
    } else if a == b {
        1.0
    } else if a.contains(&b) || b.contains(&a) {
        0.6
    } else {
        0.0
    }
}
/// Studio, live, remix, acoustic: a tag the playing song hasn't got is wrong, one that both have is right.
fn version(a: &str, b: &str) -> f64 {
    static WORDS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        [
            "live",
            "acoustic",
            "remix",
            "instrumental",
            "karaoke",
            "demo",
            "sped up",
            "slowed",
            "reverb",
            "cover",
            "unplugged",
            "orchestral",
            "piano",
            "stripped",
            "radio edit",
            "extended",
        ]
        .iter()
        .map(|w| Regex::new(&format!(r"(?i)\b{w}\b")).unwrap())
        .collect()
    });
    WORDS
        .iter()
        .map(|r| match (r.is_match(a), r.is_match(b)) {
            (true, true) => 0.5,
            (false, true) => -1.0,
            (true, false) => -0.6,
            _ => 0.0,
        })
        .sum()
}
/// How well an answer fits the song; None for a different song.
fn fit(t: &Track, name: &str, art: &str, alb: &str, secs: f64) -> Option<f64> {
    // a remix only gets the words of a remix: the original's are timed to another recording
    if REMIX.is_match(&format!("{} {} {}", t.title, t.artist, t.album)) && !REMIX.is_match(&format!("{name} {art} {alb}")) {
        return None;
    }
    let (ts, a) = (title_sim(&t.title, name), artist_sim(&t.artist, art));
    let both = t.secs > 5.0 && secs > 5.0;
    let d = (t.secs - secs).abs();
    if ts < 0.85 || (a < 0.6 && !(ts >= 0.95 && both && d <= 2.5 && a >= 0.15)) {
        return None;
    }
    let mut s = 2.0 * ts + 1.5 * if a < 0.6 { a.max(0.4) } else { a } + 0.5 * album_sim(&t.album, alb);
    if both {
        s += if d <= 1.5 {
            1.0
        } else if d <= 3.0 {
            0.7
        } else if d <= 6.0 {
            0.2
        } else if d <= 12.0 {
            -0.3
        } else {
            -1.0
        };
    }
    Some(s + version(&format!("{} {}", t.title, t.album), &format!("{name} {alb}")))
}

// ---------------------------------------------------------------- reading the formats

/// Gives each word its share of the line: by its syllables, and a little by its letters.
fn split(text: &str, a: f64, b: f64) -> Vec<Word> {
    let ts: Vec<&str> = text.split_whitespace().collect();
    let weight = |t: &str| {
        let (mut n, mut was) = (0, false);
        for c in t.chars() {
            let v = "aeiouyAEIOUYàáâäèéêëìíîïòóôöùúûü".contains(c);
            if v && !was {
                n += 1;
            }
            was = v;
        }
        let l = t.encode_utf16().count();
        if n == 0 {
            l.max(1) as f64
        } else {
            n as f64 * 3.0 + l as f64 * 0.5
        }
    };
    let tot: f64 = ts.iter().map(|t| weight(t)).sum();
    let mut x = a;
    ts.iter()
        .map(|t| {
            let e = x + (b - a) * weight(t) / tot;
            let w = Word { t: t.to_string(), a: x, b: e };
            x = e;
            w
        })
        .collect()
}
pub fn lrc(s: &str) -> Vec<Line> {
    let mut raw: Vec<(f64, String)> = vec![];
    for l in s.lines() {
        let Some(m) = LEAD.captures(l) else { continue };
        let t = WORDTAG.replace_all(&m[2], "").trim().to_string();
        if t.is_empty() {
            continue;
        }
        for q in STAMP.captures_iter(&m[1]) {
            let f = q.get(3).map_or("0", |x| x.as_str());
            let ms = f.parse::<f64>().unwrap_or(0.0) * [100.0, 10.0, 1.0][f.len().clamp(1, 3) - 1];
            raw.push((q[1].parse::<f64>().unwrap_or(0.0) * 60000.0 + q[2].parse::<f64>().unwrap_or(0.0) * 1000.0 + ms, t.clone()));
        }
    }
    raw.sort_by(|a, b| a.0.total_cmp(&b.0));
    (0..raw.len())
        .map(|i| {
            // sung across most of the way to the next line, but never stretched over a long instrumental
            let (a, t) = (raw[i].0, &raw[i].1);
            let gap = raw.get(i + 1).map_or(5000.0, |n| n.0 - a);
            let est = (t.encode_utf16().count() as f64 * 110.0).clamp(700.0, 6000.0);
            let b = a + (gap * 0.88).min(est * 1.8).max(est.min(gap));
            Line { a, b, words: split(t, a, b) }
        })
        .collect()
}
fn yrc(s: &str) -> Vec<Line> {
    let mut out = vec![];
    for l in s.lines() {
        let Some(m) = YLINE.captures(l) else { continue };
        let ps: Vec<(f64, f64, String)> = YWORD
            .captures_iter(&m[3])
            .filter(|w| !w[3].is_empty())
            .map(|w| {
                let a: f64 = w[1].parse().unwrap_or(0.0);
                (a, a + w[2].parse::<f64>().unwrap_or(0.0), w[3].to_string())
            })
            .collect();
        let (mut words, mut t, mut a) = (vec![], String::new(), 0.0);
        for (i, p) in ps.iter().enumerate() {
            if t.is_empty() {
                a = p.0;
            }
            t.push_str(&p.2);
            if p.2.ends_with(' ') || ps.get(i + 1).is_none_or(|n| n.2.starts_with(' ')) {
                let q = t.trim();
                if !q.is_empty() {
                    words.push(Word { t: q.into(), a, b: p.1.max(a + 60.0) });
                }
                t.clear();
            }
        }
        if !words.is_empty() {
            out.push(Line { a: words[0].a, b: words.last().unwrap().b, words });
        }
    }
    out.sort_by(|a: &Line, b| a.a.total_cmp(&b.a));
    out
}
/// Words without times, spread over the song by how long each line is to sing.
fn plain(text: &str, secs: f64) -> Vec<Line> {
    let ls: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !(l.starts_with(['[', '(']) && l.ends_with([']', ')']) && l[1..l.len() - 1].find([']', ')']).is_none()))
        .collect();
    if ls.is_empty() {
        return vec![];
    }
    let wt = |l: &str| (l.encode_utf16().count() as f64).max(8.0);
    let sum: f64 = ls.iter().map(|l| wt(l)).sum();
    let known = secs > 20.0;
    let tot = if known { secs } else { ls.len() as f64 * 3.5 } * 1000.0;
    let (from, span) = if known { (tot * 0.07, tot * 0.86) } else { (0.0, tot) };
    let mut acc = 0.0;
    ls.iter()
        .map(|l| {
            let a = from + span * acc / sum;
            acc += wt(l);
            let b = a + (from + span * acc / sum - a) * 0.92;
            Line { a, b, words: split(l, a, b) }
        })
        .collect()
}

// ---------------------------------------------------------------- merging the versions

/// Keeps the times strictly in order.
fn tidy(l: Vec<Line>) -> Vec<Line> {
    let mut l: Vec<Line> = l.into_iter().filter(|l| !l.words.is_empty()).collect();
    l.sort_by(|a, b| a.words[0].a.total_cmp(&b.words[0].a));
    let mut prev = 0.0;
    for i in 0..l.len() {
        let next = l.get(i + 1).map_or(f64::INFINITY, |n| n.words[0].a);
        for w in &mut l[i].words {
            let a = w.a.max(prev);
            let mut b = w.b.max(a + 40.0);
            if b > next {
                b = (a + 40.0).max(next);
            }
            w.a = a;
            w.b = b;
            prev = a;
        }
        l[i].a = l[i].words[0].a;
        l[i].b = l[i].words.last().unwrap().b;
    }
    l
}
fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}
fn shift(l: &Line, d: f64) -> Line {
    Line { a: l.a + d, b: l.b + d, words: l.words.iter().map(|w| Word { t: w.t.clone(), a: w.a + d, b: w.b + d }).collect() }
}
fn pair(a: &[Line], b: &[Line]) -> Vec<(usize, usize)> {
    let n = |l: &Line| norm(&BRACKETS.replace_all(&l.text(), " "));
    let (na, nb): (Vec<_>, Vec<_>) = (a.iter().map(n).collect(), b.iter().map(n).collect());
    let mut out = vec![];
    let mut from = 0;
    for (i, x) in na.iter().enumerate() {
        if x.chars().count() < 3 {
            continue;
        }
        let mut best = None;
        let mut bs = 0.8;
        for j in from..nb.len().min(from + 8) {
            if nb[j].chars().count() < 3 {
                continue;
            }
            let s = if *x == nb[j] { 1.0 } else { dice(x, &nb[j]) };
            if s > bs + 1e-9 {
                bs = s;
                best = Some(j);
            }
        }
        if let Some(j) = best {
            out.push((i, j));
            from = j + 1;
        }
    }
    out
}
/// The best version gives the words; the versions then vote on the times, and one with real word times lends them.
fn combine(c: &[Cand]) -> Vec<Line> {
    let base = &c[0].lines;
    let mut lines = base.clone();
    let votes: Vec<(&Cand, Vec<(usize, usize)>, f64)> = c[1..]
        .iter()
        .filter_map(|o| {
            let m = pair(base, &o.lines);
            if m.len() < 4 {
                return None;
            }
            let d = median(m.iter().map(|p| o.lines[p.1].a - base[p.0].a).collect());
            Some((o, m, d))
        })
        .collect();
    if votes.len() >= 2 {
        // the whole song moves only when two others agree with each other, and more of them do than agree with the base
        let near = |v: f64| votes.iter().map(|q| q.2).filter(|x| (x - v).abs() <= 200.0).collect::<Vec<_>>();
        let own = 1 + near(0.0).len();
        let (mut n, mut at) = (0, 0.0);
        for v in &votes {
            let g = near(v.2);
            if g.len() > n {
                n = g.len();
                at = median(g);
            }
        }
        if n >= 2 && n > own && (120.0..=4000.0).contains(&at.abs()) {
            lines = lines.iter().map(|l| shift(l, at)).collect();
        }
        // single lines that the others put somewhere else
        let mut per = vec![vec![]; lines.len()];
        for (o, m, d) in &votes {
            for p in m {
                per[p.0].push(o.lines[p.1].a - d - base[p.0].a);
            }
        }
        for (i, d) in per.into_iter().enumerate() {
            if d.len() < 2 {
                continue;
            }
            let m = median(d.clone());
            if (300.0..=1500.0).contains(&m.abs()) && d.iter().all(|x| (x - m).abs() <= 250.0) {
                lines[i] = shift(&lines[i], m);
            }
        }
    }
    if let Some(d) = c.iter().find(|c| c.word) {
        if !c[0].word {
            let m = pair(&lines, &d.lines);
            if m.len() >= 4 {
                let mut adj = median(m.iter().map(|p| d.lines[p.1].a - lines[p.0].a).collect());
                if adj.abs() < 200.0 {
                    adj = 0.0;
                }
                for (a, b) in m {
                    if let Some(l) = lend(&lines[a], &d.lines[b], adj) {
                        lines[a] = l;
                    }
                }
            }
        }
    }
    lines
}
/// Times a line letter by letter from the matching line of another version.
fn lend(to: &Line, from: &Line, adj: f64) -> Option<Line> {
    let n = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).count();
    let mut cs = vec![];
    for w in &from.words {
        let k = n(&w.t);
        for i in 0..k {
            let q = |i: usize| w.a - adj + (w.b - w.a) * i as f64 / k as f64;
            cs.push((q(i), q(i + 1)));
        }
    }
    let tot: usize = to.words.iter().map(|w| n(&w.t)).sum();
    if cs.is_empty() || tot == 0 {
        return None;
    }
    let k = cs.len() as f64 / tot as f64;
    if !(0.8..=1.25).contains(&k) {
        return None;
    }
    let (mut at, mut prev) = (0, f64::NEG_INFINITY);
    let words: Vec<Word> = to
        .words
        .iter()
        .map(|w| {
            let c = n(&w.t);
            if c == 0 {
                return w.clone();
            }
            let i = ((at as f64 * k) as usize).min(cs.len() - 1);
            let j = ((((at + c) as f64 * k).ceil() as usize).max(1) - 1).clamp(i, cs.len() - 1);
            let a = cs[i].0.max(prev - 1.0);
            let b = cs[j].1.max(a + 60.0);
            prev = b;
            at += c;
            Word { t: w.t.clone(), a, b }
        })
        .collect();
    Some(Line { a: words[0].a, b: words.last()?.b, words })
}

// ---------------------------------------------------------------- the two sources

fn st<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}
fn mmss(s: f64) -> String {
    if s > 0.0 {
        format!("{}:{:02}", s as i64 / 60, s as i64 % 60)
    } else {
        String::new()
    }
}

fn netease(t: &Track) -> Vec<Cand> {
    let ask = |u: &str| {
        net::text(u, "Referer: https://music.163.com/\r\nUser-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36\r\n").and_then(|s| serde_json::from_str::<Value>(&s).ok())
    };
    let (ct, ar) = (clean(&t.title), first_artist(&t.artist));
    let mut qs = vec![format!("{ar} {ct}")];
    if ct.to_lowercase() != t.title.to_lowercase() {
        qs.push(format!("{ar} {}", t.title));
    }
    let mut found: Vec<(i64, f64, String, f64)> = vec![];
    for q in qs {
        let Some(v) = ask(&format!("https://music.163.com/api/search/get?type=1&limit=8&offset=0&s={}", net::esc(q.trim()))) else { continue };
        for s in v["result"]["songs"].as_array().into_iter().flatten() {
            let Some(id) = s["id"].as_i64() else { continue };
            if found.iter().any(|f| f.0 == id) {
                continue;
            }
            let arts = s["artists"]
                .as_array()
                .or(s["ar"].as_array())
                .map(|a| a.iter().map(|q| st(q, "name")).filter(|q| !q.is_empty()).collect::<Vec<_>>().join(", "))
                .unwrap_or_default();
            let alb = s.get("album").or(s.get("al")).map_or("", |a| st(a, "name"));
            let secs = s["duration"].as_f64().or(s["dt"].as_f64()).unwrap_or(0.0) / 1000.0;
            if let Some(f) = fit(t, st(s, "name"), &arts, alb, secs) {
                found.push((id, f, alb.to_string(), secs));
            }
        }
    }
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.truncate(3);
    let mut out = vec![];
    for (id, f, alb, secs) in found {
        let Some(v) = ask(&format!("https://music.163.com/api/song/lyric?id={id}&lv=-1&kv=-1&tv=-1&yv=-1")) else { continue };
        let mut lines = yrc(st(&v["yrc"], "lyric"));
        let word = !lines.is_empty();
        if !word {
            lines = lrc(st(&v["lrc"], "lyric"));
        }
        if lines.len() < 3 {
            continue;
        }
        let mut s = f + if word { 0.3 } else { 0.0 };
        if t.secs > 5.0 && lines.last().unwrap().a / 1000.0 > t.secs + 3.0 {
            s -= 2.0;
        }
        out.push(Cand { score: s, word, lines, label: format!("NetEase{} - {alb} {}", if word { " (word-timed)" } else { "" }, mmss(secs)) });
    }
    out
}

/// Every version found, the best first. Empty when there is nothing for this song.
pub fn find(t: &Track, keep: bool) -> Vec<(String, Vec<Line>)> {
    if keep {
        if let Some(l) = cached(t) {
            return vec![("Saved".into(), l)];
        }
    }
    let (ct, fa) = (clean(&t.title), first_artist(&t.artist));
    let e = net::esc;
    const L: &str = "https://lrclib.net/api/";
    let exact =
        |ti: &str, ar: &str, al: &str| format!("{L}get?track_name={}&artist_name={}&album_name={}&duration={}", e(ti), e(ar), e(al), t.secs as i64);
    let by = |ti: &str, ar: &str| format!("{L}search?track_name={}&artist_name={}", e(ti), e(ar));
    let any = |q: &str| format!("{L}search?q={}", e(q.trim()));
    let mut urls = vec![exact(&t.title, &t.artist, &t.album), by(&t.title, &t.artist), any(&format!("{} {}", t.artist, t.title))];
    if ct != t.title || fa != t.artist {
        urls.extend([exact(&ct, &fa, ""), by(&ct, &fa), any(&format!("{fa} {ct}"))]);
    }
    urls.extend([any(&ct), format!("{L}search?track_name={}", e(&ct))]);
    let (answers, mut cands) = std::thread::scope(|s| {
        let ne = s.spawn(|| netease(t));
        let hs: Vec<_> = urls.iter().map(|u| s.spawn(move || net::text(u, "").and_then(|b| serde_json::from_str::<Value>(&b).ok()))).collect();
        (hs.into_iter().filter_map(|h| h.join().ok().flatten()).collect::<Vec<Value>>(), ne.join().unwrap_or_default())
    });
    let mut own = vec![];
    let mut texts: Vec<(f64, String, String)> = vec![];
    let mut seen = HashSet::new();
    for v in answers.iter().flat_map(|v| match v {
        Value::Array(a) => a.iter().collect(),
        v @ Value::Object(_) => vec![v],
        _ => vec![],
    }) {
        let (n, a, al) = (st(v, "trackName"), st(v, "artistName"), st(v, "albumName"));
        let secs = v["duration"].as_f64().unwrap_or(0.0);
        if v["instrumental"].as_bool() == Some(true) || !seen.insert(format!("{n}|{a}|{al}|{}", secs as i64)) {
            continue;
        }
        let Some(mut f) = fit(t, n, a, al, secs) else { continue };
        let lines = lrc(st(v, "syncedLyrics"));
        if lines.is_empty() {
            let p = st(v, "plainLyrics");
            if p.len() > 40 {
                texts.push((f, p.into(), format!("LRCLIB plain text - {al} {}", mmss(secs))));
            }
            continue;
        }
        if t.secs > 5.0 && lines.last().unwrap().a / 1000.0 > t.secs + 3.0 {
            f -= 2.0;
        }
        own.push(Cand { score: f, word: false, lines, label: format!("LRCLIB - {al} {}", mmss(secs)) });
    }
    own.append(&mut cands);
    own.retain(|c| c.score >= 2.3);
    own.sort_by(|a, b| b.score.total_cmp(&a.score));
    if own.is_empty() {
        texts.retain(|q| q.0 >= 2.3);
        texts.sort_by(|a, b| b.0.total_cmp(&a.0));
        if let Some((score, p, label)) = texts.into_iter().next() {
            let lines = plain(&p, t.secs);
            if !lines.is_empty() {
                own.push(Cand { score, word: false, lines, label });
            }
        }
    }
    if own.is_empty() {
        crate::log(&format!("Lyrics: nothing found for '{}' by '{}' ({:.0}s)", t.title, t.artist, t.secs));
        return vec![];
    }
    let mut out = vec![];
    if own.len() > 1 {
        out.push((format!("Combined from {} versions", own.len()), tidy(combine(&own))));
    }
    out.extend(own.into_iter().take(12).map(|c| (c.label, tidy(c.lines))));
    crate::log(&format!("Lyrics: '{}' by '{}': {}", t.title, t.artist, out[0].0));
    if keep {
        store(t, &out[0].1);
    }
    out
}

// ---------------------------------------------------------------- the cache, shared with the older version

fn file(t: &Track) -> std::path::PathBuf {
    let k = format!(
        "v5_{}_{}_{}_{}",
        t.artist.trim().to_lowercase(),
        t.title.trim().to_lowercase(),
        t.album.trim().to_lowercase(),
        (t.secs / 4.0) as i64
    );
    folder().join("LyricsCache").join(k.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect::<String>() + ".json")
}
fn span(ms: f64) -> String {
    let t = (ms.max(0.0) * 10000.0).round() as i64;
    let s = t / 10_000_000;
    let f = t % 10_000_000;
    let h = format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
    if f == 0 {
        h
    } else {
        format!("{h}.{f:07}")
    }
}
fn unspan(v: &Value) -> Option<f64> {
    let mut p = v.as_str()?.split(':');
    let (h, m, s) = (p.next()?.parse::<f64>().ok()?, p.next()?.parse::<f64>().ok()?, p.next()?.parse::<f64>().ok()?);
    Some((h * 3600.0 + m * 60.0 + s) * 1000.0)
}
fn cached(t: &Track) -> Option<Vec<Line>> {
    unpack(&std::fs::read_to_string(file(t)).ok()?)
}
fn unpack(s: &str) -> Option<Vec<Line>> {
    let v: Value = serde_json::from_str(s).ok()?;
    v.as_array()?
        .iter()
        .map(|l| {
            Some(Line {
                a: unspan(&l["Start"])?,
                b: unspan(&l["End"])?,
                words: l["Words"]
                    .as_array()?
                    .iter()
                    .map(|w| Some(Word { t: st(w, "Text").into(), a: unspan(&w["Start"])?, b: unspan(&w["End"])? }))
                    .collect::<Option<_>>()?,
            })
        })
        .collect()
}
fn pack(l: &[Line]) -> String {
    Value::Array(l.iter().map(|l| json!({ "Start": span(l.a), "End": span(l.b), "Words": l.words.iter().map(|w| json!({ "Text": w.t, "Start": span(w.a), "End": span(w.b) })).collect::<Vec<_>>(), "PlainText": l.text() })).collect()).to_string()
}
pub fn store(t: &Track, l: &[Line]) {
    let f = file(t);
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    let _ = std::fs::write(f, pack(l));
}

/// Checks that need no network: `lyriq --self-test`.
pub fn test() -> Vec<(&'static str, bool)> {
    let l = lrc("[00:01.50]Hold on to the light\n[ar:x]\n[00:04.00][00:20.5]Never <00:04.20>letting go\r\n[01:00.123]End");
    let y = yrc("{\"t\":0}\n[1000,2000](1000,300,0)Hold (1300,200,0)on(1500,400,0)ly");
    let t = Track { title: "Hello (feat. Someone) - 2011 Remaster".into(), artist: "Adele & Friend".into(), album: "25".into(), secs: 295.0 };
    let mk = |d: f64, word: bool| {
        Cand { score: 5.0, word, label: "".into(), lines: tidy(lrc("[00:10.00]first line here\n[00:14.00]second line there\n[00:18.00]third line of it\n[00:22.00]fourth and the last\n[00:26.00]fifth for luck")).iter().map(|l| shift(l, d)).collect() }
    };
    let voted = combine(&[mk(0.0, false), mk(700.0, false), mk(720.0, false)]);
    let s = tidy(vec![l[1].clone(), l[0].clone()]);
    vec![
        ("LRC lines and times", l.len() == 4 && l[0].a == 1500.0 && l[1].a == 4000.0 && l[2].a == 20500.0 && l[3].a == 60123.0 && l[1].text() == "Never letting go"),
        ("words follow each other", l.iter().all(|l| l.words.windows(2).all(|w| (w[0].b - w[1].a).abs() < 1e-6))),
        ("word-timed lines", y.len() == 1 && y[0].text() == "Hold only" && y[0].words[1].b == 1900.0),
        ("titles are cleaned", clean(&t.title) == "Hello" && first_artist(&t.artist) == "Adele"),
        ("the right song is accepted", fit(&t, "Hello", "Adele", "25", 295.4).is_some_and(|s| s > 4.0)),
        ("another song is not", fit(&t, "Someone Like You", "Adele", "21", 285.0).is_none()),
        ("a remix never gets the original's words", fit(&Track { title: "Hello (Club Remix)".into(), ..t.clone() }, "Hello", "Adele", "25", 295.0).is_none()),
        ("versions outvote a late one", (voted[0].a - 10710.0).abs() < 1.0),
        ("order is put right", s[0].a == 1500.0),
        ("the cache reads back", unpack(&pack(&l)).is_some_and(|q| q.iter().zip(&l).all(|(a, b)| (a.a - b.a).abs() < 0.001 && a.words.len() == b.words.len() && a.text() == b.text()))),
        ("the older version's cache is read", unpack(r#"[{"Start":"00:00:12.3400000","End":"00:00:15","Words":[{"Text":"Hi","Start":"00:00:12.3400000","End":"00:00:13"}],"PlainText":"Hi"}]"#).is_some_and(|l| l[0].a == 12340.0 && l[0].b == 15000.0)),
        ("plain text is spread out", plain("one line of words\n[Chorus]\nanother line of words", 100.0).len() == 2),
    ]
}
