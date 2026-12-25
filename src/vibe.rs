//! "Match the vibe": the background and the lyric style each song asks for, from its words, how fast they come, and the cover's colours.

use crate::{gfx::Col, scene::Back, song::Song, styles::Style};
use regex::Regex;

pub struct Pick {
    pub back: Back,
    pub style: Style,
    pub name: String,
}

pub fn pick(song: &Song, title: &str, glow: Option<[Col; 4]>) -> Pick {
    use Style::*;
    let text = format!("{title} {}", song.lines.iter().map(|l| l.text()).collect::<Vec<_>>().join(" ")).to_lowercase().replace('\u{2019}', "'");
    let words = song.words.len().max(1) as f64;
    let count = |p: &str| Regex::new(&format!(r"\b({p})\b")).unwrap().find_iter(&text).count() as f64 * 100.0 / words; // hits in a hundred words
    let sad = count("cry|cryin'?|crying|tears?|rain|rainin'?|alone|lonely|hurt|broken|goodbye|miss|missing|cold|pain|sorry|empty|lost|fade|gone");
    let sky = count("night|nights|stars?|sky|skies|moon|dream|dreams|dreamin'?|heaven|space|light|glow|forever|universe|galaxy");
    let road = count(
        "drive|drivin'?|driving|road|ride|ridin'?|car|cars|highway|city|street|streets|town|speed|fast|wheel|miles|lights|lane|cruise|cruisin'?",
    );
    let love = count("love|lovin'?|heart|baby|babe|kiss|touch|feel|hold|body|darling|sweet|honey|mine");
    let hype = count("money|party|bands|gang|club|dance|dancin'?|lit|fire|crazy|wild|turn up|bounce|jump|drip|ice|racks");
    let span = song.lines.last().map_or(1.0, |l| l.b) - song.lines.first().map_or(0.0, |l| l.a);
    let pace = words / (span / 1000.0).max(10.0);
    let (fast, slow) = (pace > 2.4, pace < 1.3);
    let b = |x: bool, v: f64| if x { v } else { 0.0 };
    let (mut bright, mut warm, mut cool) = (0.5, 0.0, 0.0);
    if let Some(g) = glow {
        bright = (g[3].r + g[3].g + g[3].b) as f64 / (3.0 * 0.35);
        for c in &g[..3] {
            warm += (c.r - c.b).max(0.0) as f64 / 3.0;
            cool += (c.b - c.r).max(0.0) as f64 / 3.0;
        }
    }
    let mut v = [
        (Back::Rain, "rain on glass", sad + b(slow, 0.6) + b(bright < 0.35, 0.3) + cool * 0.4),
        (Back::Aurora, "aurora", sky + cool * 0.6 + b(!fast, 0.3)),
        (Back::LightFlow, "light flow", hype * 0.9 + road * 0.4 + b(fast, 0.7)),
        (Back::Album, "album art", 0.55 + love * 0.4 + warm * 0.3),
        (Back::Afterglow, "afterglow", hype * 0.5 + warm * 0.6 + love * 0.3 + b(fast, 0.2)),
        (Back::MilkyWay, "milky way", love * 0.5 + warm * 0.5 + b(slow, 0.25) + b(hype < 0.5, 0.15)),
    ];
    v.sort_by(|a, b| b.2.total_cmp(&a.2));
    let h = text.bytes().fold(0xcbf29ce484222325u64, |h, x| (h ^ x as u64).wrapping_mul(0x100000001b3)) >> 20;
    // a near tie goes either way, but the same way every time this song plays
    let c = if v[1].2 > v[0].2 * 0.9 && h % 2 == 1 { &v[1] } else { &v[0] };
    let l: &[(Style, &str)] = match c.0 {
        Back::Rain => &[(Neon, "neon sign"), (Glide, "slow glide"), (Perspective, "perspective"), (Messages, "lockscreen")],
        Back::Aurora => &[(Constellation, "constellation"), (Perspective, "perspective"), (Glide, "slow glide")],
        Back::Afterglow => &[(Focus, "focus"), (Kinetic, "kinetic"), (Glide, "slow glide")],
        Back::MilkyWay => &[(Constellation, "constellation"), (Branches, "branches"), (Web, "web")],
        Back::LightFlow if fast => &[(Kinetic, "kinetic"), (Poster, "poster"), (Depth, "depth tunnel"), (Ripple, "ripple")],
        Back::LightFlow => &[(Kinetic, "kinetic"), (Hinge, "hinge")],
        _ if fast => &[(Poster, "poster"), (Kinetic, "kinetic"), (Cascade, "cascade")],
        _ => &[(Atelier, "atelier"), (Handwritten, "handwritten"), (Adaptive, "adaptive"), (Glide, "slow glide"), (Messages, "lockscreen")],
    };
    let s = l[(h / 7) as usize % l.len()];
    Pick { back: c.0, style: s.0, name: format!("{} + {}", c.1, s.1) }
}
