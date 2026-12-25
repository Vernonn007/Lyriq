//! What the words mean, as far as the styles care: which ones shake, burn or fall, and which have an emoji.

use crate::song::Line;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const NAMES: [&str; 20] = [
    "Shake", "Rise", "Fall", "Punch", "Whisper", "Spin", "Fire", "Ice", "Pulse", "Stretch", "Wave", "Glitch", "Box", "Big", "Bounce", "Swing",
    "Flicker", "Float", "Jelly", "Slam",
];
pub const SHAKE: u32 = 1;
pub const RISE: u32 = 1 << 1;
pub const FALL: u32 = 1 << 2;
pub const PUNCH: u32 = 1 << 3;
pub const WHISPER: u32 = 1 << 4;
pub const SPIN: u32 = 1 << 5;
pub const FIRE: u32 = 1 << 6;
pub const ICE: u32 = 1 << 7;
pub const PULSE: u32 = 1 << 8;
pub const STRETCH: u32 = 1 << 9;
pub const WAVE: u32 = 1 << 10;
pub const GLITCH: u32 = 1 << 11;
pub const BIG: u32 = 1 << 13;
pub const BOUNCE: u32 = 1 << 14;
pub const SWING: u32 = 1 << 15;
pub const FLICKER: u32 = 1 << 16;
pub const FLOAT: u32 = 1 << 17;
pub const JELLY: u32 = 1 << 18;
pub const SLAM: u32 = 1 << 19;

/// A word without its punctuation and case, and Arabic without its vowel marks.
pub fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| {
            (c.is_alphabetic() || unicode_normalization::char::is_combining_mark(*c))
                && !matches!(*c, '\u{640}' | '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{6D6}'..='\u{6ED}')
        })
        .map(|c| match c {
            '\u{623}' | '\u{625}' | '\u{622}' | '\u{671}' => '\u{627}',
            '\u{649}' => '\u{64A}',
            '\u{6C0}' => '\u{647}',
            _ => c,
        })
        .flat_map(|c| c.to_lowercase())
        .collect()
}
pub fn is_rtl(s: &str) -> bool {
    s.chars().find(|c| c.is_alphabetic()).is_some_and(|c| matches!(c, '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}'))
}
pub fn mostly_rtl<'a>(w: impl Iterator<Item = &'a str>) -> bool {
    let (mut n, mut r) = (0, 0);
    for s in w {
        n += 1;
        r += is_rtl(s) as i32;
    }
    n > 0 && r * 2 > n
}
/// The word itself, then what is left of it without its usual endings.
pub fn variants(w: &str) -> Vec<String> {
    let mut v = vec![w.to_string()];
    let n = w.chars().count();
    let cut = |s: &str, k: usize| s.chars().take(s.chars().count() - k).collect::<String>();
    if n == 0 {
        return v;
    }
    if w.chars().all(|c| c <= '\u{24F}') {
        for (e, min) in [("ing", 5), ("in", 4), ("ed", 4), ("es", 4), ("s", 3)] {
            if w.ends_with(e) && n > min {
                v.push(cut(w, e.len()));
            }
        }
        return v;
    }
    if matches!(w.chars().next(), Some('\u{600}'..='\u{6FF}')) {
        for p in ["وال", "بال", "كال", "فال", "لل", "ال", "و", "ب", "ل", "ف", "ك", "س"] {
            if let Some(r) = w.strip_prefix(p) {
                if r.chars().count() >= 2 {
                    v.push(r.into());
                    break;
                }
            }
        }
        for b in v.clone() {
            for s in ["ات", "ون", "ين", "ان", "ها", "هم", "نا", "ني", "ك", "ه", "ي", "ة", "ا"] {
                if let Some(r) = b.strip_suffix(s) {
                    if r.chars().count() >= 2 {
                        v.push(r.into());
                        break;
                    }
                }
            }
        }
        return v;
    }
    for k in 1..n.saturating_sub(2) {
        v.push(cut(w, k));
    }
    v
}
struct Lex {
    fx: HashMap<String, u32>,
    sets: HashMap<&'static str, HashSet<String>>,
}
fn lex() -> &'static Lex {
    static L: OnceLock<Lex> = OnceLock::new();
    L.get_or_init(|| {
        let mut l = Lex { fx: HashMap::new(), sets: HashMap::new() };
        for r in include_str!("../assets/lexicon.txt").lines() {
            let Some((n, ws)) = r.split_once('\t') else { continue };
            for w in ws.split(' ').map(plain).filter(|w| !w.is_empty()) {
                if let Some(s) = n.strip_prefix('@') {
                    l.sets.entry(s).or_default().insert(w);
                } else if let Some(i) = NAMES.iter().position(|x| *x == n) {
                    *l.fx.entry(w).or_default() |= 1 << i;
                }
            }
        }
        l
    })
}
/// What a word does: the flags above.
pub fn fx(w: &str) -> u32 {
    let p = plain(w);
    if p.is_empty() {
        return 0;
    }
    variants(&p).iter().find_map(|v| lex().fx.get(v)).copied().unwrap_or(0)
}
/// True if a word is in one of the lists: Arc, Burst, Funnel, Pyramid.
pub fn within(w: &str, set: &str) -> bool {
    let p = plain(w);
    lex().sets.get(set).is_some_and(|s| variants(&p).iter().any(|v| s.contains(v)))
}
/// Small words that carry little: the, of, my...
pub fn small(w: &str) -> bool {
    lex().sets["Stop"].contains(&plain(w))
}

type Map = HashMap<String, &'static str>;
fn table() -> &'static (Map, Map) {
    static T: OnceLock<(Map, Map)> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = (Map::new(), Map::new());
        for r in include_str!("../assets/emoji.txt").lines() {
            let mut p = r.split('\t');
            let (Some(k), Some(e), Some(ws)) = (p.next(), p.next(), p.next()) else { continue };
            for w in ws.split(' ') {
                if k == "1" {
                    t.0.entry(w.into()).or_insert(e);
                } else {
                    t.1.insert(plain(w), e);
                }
            }
        }
        t
    })
}
/// The emoji for a word on its own.
pub fn emoji(w: &str) -> Option<&'static str> {
    let p = plain(w);
    if p.is_empty() {
        return None;
    }
    let t = table();
    if let Some(e) = t.0.get(&p) {
        return Some(e);
    }
    for cut in ["ing", "ed", "es", "s", "in"] {
        if let Some(r) = p.strip_suffix(cut) {
            if r.chars().count() >= 3 {
                if let Some(e) = t.0.get(r) {
                    return Some(e);
                }
            }
        }
    }
    variants(&p).iter().find_map(|v| t.1.get(v)).copied()
}
/// The emoji for a word in the languages that aren't in the big list (it knows a little of many).
pub fn emoji_abroad(w: &str) -> Option<&'static str> {
    variants(&plain(w)).iter().find_map(|v| table().1.get(v)).copied()
}

const DARK: &str = " die dies died dying dead death kill killed killing grave bury buried suicide lonely hell blood bleed bleeding drown drowning cry cried crying tears hurt hurts pain goodbye gone lost hate hated cruel nightmare darkness dark ";
const NOT: &str = " not no never dont wont cant cannot nothing nobody without aint isnt didnt wouldnt neither nor ";
const SOFT: &str = "🥺😊😍🥰😘☺😄😁😂🤩😎🎉🥳🌈☀💕💖💗💓😇🙏✨🌸🌹🎶🎵😉😌💋❤🤗😀😃";
/// The emoji for every word of a song. A phrase gets two at most, none twice; sayings are taken as a whole, and nothing cheerful lands in a sad line.
pub fn emojis(lines: &[Line]) -> Vec<Option<&'static str>> {
    static I: OnceLock<Vec<(Regex, &str, Option<&str>)>> = OnceLock::new();
    let idioms = I.get_or_init(|| {
        [
            (
                r"\b(break|breaks|breaking|broke|broken)\b.*\bhearts?\b|\bhearts?\b.*\b(break|breaks|breaking|broke|broken)\b|\bheartbreak",
                "heart",
                Some("💔"),
            ),
            (r"\bfall(ing|s)? in love\b|\bfell in love\b", "love", Some("💘")),
            (r"\bhot (and|n) cold\b", "hot", None),
            (r"\bhot (and|n) cold\b", "cold", None),
            (r"\bcold (heart|hearted|blooded)\b", "heart", None),
            (r"\b(light|lit) (it )?up\b", "light", None),
            (r"\b(in|into) the (dark|darkness)\b", "dark", Some("🌑")),
            (r"\bsweet (dreams|talk|lies)\b", "sweet", None),
            (r"\b(fall|falling|fell) (apart|down|asleep)\b", "fall", None),
            (r"\b(fall|falling|fell) (apart|down|asleep)\b", "falling", None),
        ]
        .into_iter()
        .map(|(r, w, e)| (Regex::new(r).unwrap(), w, e))
        .collect()
    });
    let mut all = vec![];
    for (i, l) in lines.iter().enumerate() {
        for (k, w) in l.words.iter().enumerate() {
            let last = k + 1 == l.words.len();
            let raw = w.t.trim_end_matches(['"', '\'', ')', ']', '”', '’', ' ']);
            let stop = raw.ends_with(['.', ',', '!', '?', ';', ':', '—', '–', '…']);
            all.push((w.t.as_str(), stop || (last && lines.get(i + 1).is_none_or(|n| n.a - w.b > 2500.0))));
        }
    }
    let mut out = vec![None; all.len()];
    let mut from = 0;
    for i in 0..all.len() {
        if !all[i].1 && i + 1 < all.len() && i - from < 13 {
            continue;
        }
        let t: Vec<String> = all[from..=i].iter().map(|w| plain(w.0)).collect();
        let text = t.join(" ");
        let has = |l: &str, w: &str| !w.is_empty() && l.contains(&format!(" {w} "));
        let sad = t.iter().any(|w| has(DARK, w));
        let mut seen: Vec<&str> = vec![];
        for (k, w) in t.iter().enumerate() {
            let Some(mut e) = emoji(all[from + k].0) else { continue };
            if let Some(x) = idioms.iter().find(|x| x.1 == w && x.0.is_match(&text)) {
                match x.2 {
                    Some(n) => e = n,
                    None => continue,
                }
            }
            let soft = SOFT.contains(e.trim_end_matches('\u{FE0F}'));
            if (soft && ((sad && !has(DARK, w)) || t[k.saturating_sub(3)..k].iter().any(|w| has(NOT, w)))) || seen.contains(&e) || seen.len() >= 2 {
                continue;
            }
            seen.push(e);
            out[from + k] = Some(e);
        }
        from = i + 1;
    }
    out
}
pub fn test() -> Vec<(&'static str, bool)> {
    let line = |t: &str| Line { a: 0.0, b: 1000.0, words: t.split(' ').map(|w| crate::song::Word { t: w.into(), a: 0.0, b: 1.0 }).collect() };
    let e = |t: &str| emojis(&[line(t)]).into_iter().flatten().collect::<Vec<_>>();
    vec![
        (
            "words are known by their meaning",
            fx("Burning!") & FIRE != 0 && fx("falling") & FALL != 0 && fx("table") == 0 && within("rainbow", "Arc") && small("The"),
        ),
        ("emoji: a plain word", e("the fire is out") == ["🔥"]),
        ("emoji: a saying", e("you broke my heart") == ["💔"] || e("you broke my heart").contains(&"💔")),
        ("emoji: other languages", emoji("നക്ഷത്രം").is_some() && emoji("corazón").is_some()),
    ]
}
