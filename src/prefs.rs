//! The settings window: Simple and Advanced, every page, live preview, search, shortcuts. What is on screen is in assets/settings.xaml.

use crate::{
    app::{self, In},
    audio::Level,
    gfx::*,
    keys,
    scene::*,
    settings::{folder, Settings},
    song::Song,
    styles::*,
    ui::*,
    win,
};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

/// A style's number in settings.json, its button on the Lyrics page, and its category in Simple mode.
pub const STYLES: [(i64, Style, &str, usize); 31] = [
    (0, Style::FlipBounce, "FlipBounceRadio", 0),
    (1, Style::Adaptive, "AdaptiveMotionRadio", 0),
    (7, Style::Glide, "GlideRadio", 0),
    (6, Style::Cascade, "CascadeRadio", 0),
    (11, Style::Ripple, "RippleRadio", 0),
    (16, Style::FullWord, "FullWordRadio", 0),
    (27, Style::Focus, "FocusRadio", 1),
    (12, Style::Perspective, "PerspectiveRadio", 1),
    (32, Style::Slant, "SlantRadio", 1),
    (18, Style::Depth, "DepthRadio", 1),
    (9, Style::Orbit, "OrbitRadio", 1),
    (14, Style::Orb, "OrbRadio", 1),
    (8, Style::Slot, "SpindleRadio", 1),
    (5, Style::Hinge, "HingeRadio", 1),
    (10, Style::Twist, "TwistRadio", 1),
    (4, Style::Kinetic, "KineticRadio", 2),
    (29, Style::Poster, "PosterRadio", 2),
    (30, Style::Needle, "NeedleRadio", 2),
    (31, Style::News, "NewsRadio", 2),
    (23, Style::Liquid, "LiquidRadio", 2),
    (3, Style::LiquidMetal, "LiquidMetalRadio", 2),
    (15, Style::Droplet, "DropletRadio", 2),
    (28, Style::Book, "BookRadio", 3),
    (19, Style::Messages, "MessagesRadio", 3),
    (22, Style::Atelier, "AtelierRadio", 3),
    (24, Style::Code, "CodeRadio", 3),
    (21, Style::Handwritten, "HandwrittenRadio", 3),
    (20, Style::Neon, "NeonRadio", 3),
    (25, Style::Web, "WebRadio", 3),
    (26, Style::Branches, "BranchesRadio", 3),
    (13, Style::Constellation, "ConstellationRadio", 3),
];
pub const BACKS: [(i64, Back, &str); 9] = [
    (0, Back::Default, "BgDefaultRadio"),
    (1, Back::Black, "BgPlainBlackRadio"),
    (2, Back::Album, "BgAlbumArtRadio"),
    (3, Back::Animated, "BgAlbumArtAnimatedRadio"),
    (4, Back::LightFlow, "BgLightFlowRadio"),
    (14, Back::Afterglow, "BgAfterglowRadio"),
    (6, Back::Rain, "BgRainRadio"),
    (7, Back::Aurora, "BgAuroraRadio"),
    (13, Back::MilkyWay, "BgMilkyWayRadio"),
];
/// The style with this number; retired ones become what replaced them.
pub fn style_of(id: i64, focus: i64) -> Style {
    let id = match (id, focus) {
        (2, _) => 7,
        (27, 1) => 29,
        (27, 2) => 30,
        _ => id,
    };
    STYLES.iter().find(|s| s.0 == id).map_or(Style::FlipBounce, |s| s.1)
}
pub fn back_of(id: i64) -> Back {
    let id = match id {
        5 | 12 => 2,
        8..=11 => 7,
        15 => 0,
        _ => id,
    };
    BACKS.iter().find(|s| s.0 == id).map_or(Back::Default, |s| s.1)
}

/// The numbers starred so far: styles, or backgrounds.
pub fn favourites(set: &Settings, backs: bool) -> Vec<i64> {
    let v = set.all().get(FAVS[backs as usize]).and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let real = |i: &i64| if backs { BACKS.iter().any(|b| b.0 == *i) } else { STYLES.iter().any(|s| s.0 == *i) };
    v.iter().filter_map(|v| v.as_i64()).filter(real).collect()
}
pub const FAVS: [&str; 2] = ["FavouriteStyles", "FavouriteBackgrounds"];
/// What a style or background is called, as the settings have it.
pub fn called(radio: &str) -> String {
    let t = include_str!("../assets/settings.xaml");
    let from = |s: &str, k: &str| s.find(k).map(|i| i + k.len());
    let name = from(t, &format!("x:Name=\"{radio}\""))
        .and_then(|i| from(&t[i..], "<TextBlock Text=\"").map(|j| &t[i + j..]))
        .and_then(|s| s.split('"').next());
    name.unwrap_or("").replace("&amp;", "&")
}

const CATS: [(&str, &str); 8] = [
    ("CatGeneral", "Clean, easy to read, and at home with any song. Hover over a preset to see it move."),
    ("CatMovement", "The camera flies, spins or swings from word to word. Hover over a preset to see it move."),
    ("CatAnimation", "The words themselves put on the show. Hover over a preset to see it move."),
    ("CatScenes", "The lyrics as something else: a page, a chat, a neon sign. Hover over a preset to see it move."),
    ("CatBackgrounds", "What plays behind the words. Most of them take their colours from the album cover."),
    (
        "CatFavourites",
        "The styles and backgrounds you have starred. Press F while the lyrics are in front to go to the next style, B for the next background.",
    ),
    ("CatScreens", "Where the lyrics are shown, and what a second monitor shows."),
    ("CatMusic", "Where Lyriq reads the song from, and the accounts and apps it connects to."),
];
/// The cards the Monitors and Music source categories show; in Advanced they are on their own pages.
const CARDS: [(&str, &str); 3] = [("MonitorsCard", "SimpleGrid6"), ("SecondCard", "SimpleGrid6"), ("SourceCard", "SimpleGrid7")];
/// What a second monitor shows before anything is chosen for it.
pub const SECOND: i64 = 20;
const CHECKS: [(&str, &str, bool); 32] = [
    ("EmojisCheckBox", "EmojisEnabled", true),
    ("LightFlowWaveCheckBox", "LightFlowWave", true),
    ("StartFullscreenCheckBox", "StartFullscreen", false),
    ("WaitingDotsCheckBox", "WaitingDotsInStyles", true),
    ("MjAutoCheckBox", "MjAutoArtist", true),
    ("SettingsOnPrimaryCheckBox", "SettingsOnPrimary", false),
    ("ExtendAnimatedCheckBox", "ExtendAnimatedBackgrounds", false),
    ("LightFlowShimmerCheckBox", "LightFlowShimmer", true),
    ("LightFlowShowCoverCheckBox", "LightFlowShowCover", true),
    ("MessagesClockCheckBox", "MessagesShowClock", false),
    ("VibeAutoCheckBox", "VibeAuto", false),
    ("SceneSharpCheckBox", "SceneSharp", false),
    ("BatterySaverCheckBox", "BatterySaver", false),
    ("UseDirect3DCheckBox", "UseDirect3D", true),
    ("UseDirectPresentationCheckBox", "UseDirectPresentation", true),
    ("PosterBackdropCheckBox", "PosterBackdrop", true),
    ("PosterCardCheckBox", "PosterCard", true),
    ("PosterFlashesCheckBox", "PosterFlashes", true),
    ("PosterChoreoCheckBox", "PosterChoreo", true),
    ("PosterClockCheckBox", "PosterClock", true),
    ("PosterScenesCheckBox", "PosterScenes", true),
    ("PosterClock24CheckBox", "PosterClock24", false),
    ("GradientBackgroundCheckBox", "GradientBackgroundEnabled", false),
    ("AutoFetchCheckBox", "AutoFetchAnimatedArtwork", true),
    ("HeldNotesCheckBox", "HeldNotes", true),
    ("AutoUpscaleCheckBox", "AutoUpscaleArtwork", false),
    ("AccentFollowCoverCheckBox", "AccentFollowsCover", true),
    ("SecondScreenCheckBox", "SecondScreen", false),
    ("SecondFullscreenCheckBox", "SecondFullscreen", true),
    ("", "", false),
    ("", "", false),
    ("", "", false),
];
/// Drop-downs: the setting, its value for the first item, its default, and the items (none when the markup has them).
const LISTS: [(&str, &str, i64, i64, &str); 18] = [
    ("LightFlowLookBox", "LightFlowLook", -1, -1, "Random for every song|Look 1|Look 2|Look 3|Look 4|Look 5|Look 6|Look 7|Look 8|Look 9|Look 10|Look 11|Look 12"), ("LightFlowReactStrengthBox", "LightFlowReactStrength", 0, 1, ""),
    ("MjLookBox", "MjLook", 0, 0, "Pick by song|Moonwalk stage|Noir spotlight|Thriller fog|Beat machine|Disco mirror ball|Gold record"), ("LightFlowColorBox", "LightFlowColorMode", 0, 0, "Follow the cover's gradient|One colour from the cover"),
    ("LightFlowQualityBox", "LightFlowQuality", 0, 2, "Low (lightest on your graphics card)|Medium|High (full resolution, finest detail)"), ("ConstellationStyleBox", "ConstellationStyle", 0, 0, "Real when it fits, otherwise made up|Real constellations only|Made up only"),
    ("DepthStyleBox", "DepthStyle", 0, 0, "Tunnel: words fly towards you|Ribbon: words ride a flowing wave"), ("MessagesStyleBox", "MessagesStyle", 0, 0, "Lockscreen: iOS notification banners|iMessage: an in-app chat"),
    ("GraphicsQualityBox", "GraphicsQuality", 0, 0, "Auto (recommended)|Low (integrated graphics)|Medium|High|Max"), ("PosterPresetBox", "PosterPreset", 0, 0, "Custom (the settings below)|Minimal|Calm|Balanced|Hype|Chaos"),
    ("PosterCameraBox", "PosterCamera", 0, 0, "Auto (canvas, some verses as a stream)|Follow (camera travels across the lines)|Stream (word by word along a path)|Edit moves (punch-ins)|Off"),
    ("PosterLayoutBox", "PosterLayout", 0, 0, "Auto (chosen by the line)|Stack|Caps|Hero|Headline|Staircase|Diagonal|Billboard|Centered|Split|Mirror|Zigzag|Arc|Pyramid|Big initial|Climb|Wave|Sandwich|Echo|Quote|Typewriter|Pillars|Tilt|Bookends|Diamond|Ring|Fan|Ransom|Flow"),
    ("PosterEntranceBox", "PosterEntrance", 0, 0, "Mixed|Slam|Drop|Zoom|Whirl|Pop|Rise|Fade|Whip|Fly|Wipe|Flip|Swing|Stretch|Squash|Rubber|Skew|Iris"), ("PosterIdleBox", "PosterIdle", 0, 0, "Varied (changes every break)|Title card (ghost outline)|Title poster|Title, left aligned|Clock|Nothing"),
    ("LiquidMetalsCombo", "LiquidMetals", 0, 1, ""), ("FocusLookBox", "", 0, 0, ""), ("MonitorBox", "", 0, 0, ""), ("LiquidBackgroundCombo", "", 0, 0, ""),
];
const SLIDERS: [(&str, &str, f64); 7] = [
    ("PosterReactSlider", "PosterReact", 60.0),
    ("PosterCamSlider", "PosterCamAmount", 50.0),
    ("PosterChaosSlider", "PosterChaos", 35.0),
    ("PosterDimSlider", "PosterDim", 55.0),
    ("PosterInfoSlider", "PosterInfoSize", 100.0),
    ("BackgroundBlurSlider", "BackgroundBlurAmount", 0.65),
    ("TimingOffsetSlider", "TimingOffsetMs", 0.0),
];
const RADIOS: [(&str, i64, &[&str]); 6] = [
    ("ColorMode", 0, &["SolidRadio", "AlbumArtRadio"]),
    ("Source", 0, &["SmtcSourceRadio", "SpotifySourceRadio", "CiderSourceRadio"]),
    ("ArtworkQuality", 1, &["ArtworkQualityHighRadio", "ArtworkQualityMediumRadio", "ArtworkQualityLowRadio"]),
    ("BackdropStyle", 0, &["BackdropExtendedRadio", "BackdropFillRadio"]),
    ("StorageMode", 0, &["StorageSaveLocallyRadio", "StorageMinimizeRadio"]),
    ("CloseToTray", 1, &["CloseQuitRadio", "CloseToTrayRadio"]),
];
const FPS: [i64; 7] = [30, 60, 120, 144, 165, 240, 0];
const ACCENTS: [u32; 10] = [0x8B8CFF, 0x6EA8FF, 0x4FD1C5, 0x5EDC8A, 0xC6E060, 0xFFC857, 0xFF9F5A, 0xFF6B6B, 0xFF7AB6, 0xC084FC];
const PAGES: [(&str, &str); 6] = [
    ("NavLyrics", "PageLyrics"),
    ("NavBackground", "PageBackground"),
    ("NavPlayback", "PagePlayback"),
    ("NavAppearance", "PageAppearance"),
    ("NavPerformance", "PagePerformance"),
    ("NavControls", "PageControls"),
];

/// What the settings ask of the app.
pub enum Ask {
    Preview(Map<String, Value>),
    Save(Map<String, Value>),
    Undo(Map<String, Value>),
    Move,
    Full(String),
    Windowed,
    Connect(String),
    Disconnect,
    Covers,
    /// the starred styles and backgrounds: kept straight away, without waiting for Save
    Favourites([Vec<i64>; 2]),
}

enum Shown {
    Style(Style, Box<Stage>),
    Back(Back),
}
struct Tile {
    what: Shown,
    pic: Option<Tex>,
    t: f64,
    settled: bool,
    play: bool,
    real: Id,
}
pub struct Prefs {
    pub hwnd: HWND,
    surf: Surface,
    ui: Ui,
    tiles: HashMap<Id, Tile>,
    made: [bool; 8],
    favs: [Vec<i64>; 2],
    /// where the cards that Simple borrows belong
    homes: [(Id, usize); 3],
    /// the pictures on the Favourites page, which is made again when a star changes
    starred: Vec<Id>,
    was: Map<String, Value>,
    base: Map<String, Value>,
    colour: String,
    accent: String,
    binds: HashMap<&'static str, String>,
    listen: Option<&'static str>,
    chips: Vec<(&'static str, Id, Id)>,
    change: Option<Instant>,
    simple: bool,
    find: bool,
    cards: Vec<(Id, String, usize)>,
    page: i64,
    verse: Song,
    short: Song,
    pub done: bool,
    previewed: bool,
    t0: Instant,
    last: Instant,
    screens: Vec<win::Screen>,
    swatch: Vec<(u32, Id)>,
    pub device: (String, String),
    quiet: u32,
}
const REST: f64 = 4250.0;

impl Prefs {
    pub fn open(g: &Gfx, set: &Settings, near: HWND, cover_accent: Col, device: (String, String), spotify: bool) -> Result<Prefs> {
        let mut u = Ui::new(include_str!("../assets/settings.xaml"));
        for (n, k, d) in CHECKS {
            if !n.is_empty() {
                let i = u.id(n);
                u.check(i, set.on(k, d));
            }
        }
        for (n, k, first, d, items) in LISTS {
            let i = u.id(n);
            if !items.is_empty() {
                u.els[i].items = items.split('|').map(String::from).collect();
            }
            if !k.is_empty() {
                let n = u.els[i].items.len() as i64;
                u.els[i].value = (set.int(k, d) - first).clamp(0, n - 1) as f64;
            }
        }
        for (n, k, d) in SLIDERS {
            u.set(n, set.num(k, d));
        }
        for (k, d, names) in RADIOS {
            let v = if k == "CloseToTray" { set.on(k, true) as i64 } else { set.int(k, d) };
            let i = u.id(names[v.clamp(0, names.len() as i64 - 1) as usize]);
            u.check(i, true);
        }
        u.set("LightFlowMotionBox", set.on("LightFlowAudioReactive", false) as i64 as f64);
        u.set(
            "LiquidBackgroundCombo",
            match set.int("LiquidBackground", 0) {
                1 => 1.0,
                3 => 2.0,
                _ => 0.0,
            },
        );
        u.set("FrameRateCombo", FPS.iter().position(|f| *f == set.int("FrameRateLimit", 240)).unwrap_or(5) as f64);
        if set.on("LowGraphics", false) {
            u.set("GraphicsQualityBox", 1.0);
        }
        u.write("CiderTokenBox", &set.text("CiderToken", ""));
        u.write("ClientIdBox", &set.text("SpotifyClientId", ""));
        let st = style_of(set.int("TransitionStyle", 0), set.int("FocusLook", 0));
        let i = u.id(STYLES.iter().find(|s| s.1 == st).unwrap().2);
        u.check(i, true);
        let bk = back_of(set.int("BackgroundMode", 0));
        let i = u.id(BACKS.iter().find(|s| s.1 == bk).unwrap().2);
        u.check(i, true);
        let screens = win::screens();
        let chosen = set.text("DisplayMonitor", "");
        let mut items = vec!["Automatic".to_string()];
        let mut sel = 0;
        for (i, s) in screens.iter().enumerate() {
            items.push(format!("Monitor {}: {} x {}{}", i + 1, s.r.right - s.r.left, s.r.bottom - s.r.top, if s.main { " (main)" } else { "" }));
            if s.name.eq_ignore_ascii_case(&chosen) {
                sel = i + 1;
            }
        }
        let i = u.id("MonitorBox");
        u.els[i].items = items;
        u.els[i].value = sel as f64;
        // the second monitor's list is the same one; what it shows is chosen by name
        let mut items = u.els[i].items.clone();
        items[0] = "Automatic (the one the lyrics aren't on)".into();
        let chosen = set.text("SecondMonitor", "");
        let sel = screens.iter().position(|s| s.name.eq_ignore_ascii_case(&chosen)).map_or(0, |i| i + 1);
        let i = u.id("SecondMonitorBox");
        u.els[i].items = items;
        u.els[i].value = sel as f64;
        let i = u.id("SecondStyleBox");
        u.els[i].items = STYLES.iter().map(|s| called(s.2)).collect();
        let st = style_of(set.int("SecondStyle", SECOND), 0);
        u.els[i].value = STYLES.iter().position(|s| s.1 == st).unwrap() as f64;
        let i = u.id("SecondBackgroundBox");
        u.els[i].items = std::iter::once("Same as main".to_string()).chain(BACKS.iter().map(|b| called(b.2))).collect();
        let b = set.int("SecondBackground", -1);
        u.els[i].value = if b < 0 { 0 } else { BACKS.iter().position(|x| x.1 == back_of(b)).unwrap() + 1 } as f64;
        u.show("SecondNote", screens.len() < 2);
        u.write("SpotifyStatusText", if spotify { "Connected. Switch to Spotify above and hit Save to use it." } else { "Not connected yet." });
        u.write(
            "TimingDeviceText",
            &if device.1.is_empty() {
                "Lyriq remembers this setting for each audio output you use.".to_string()
            } else {
                format!("Remembered for: {}. Switch to other speakers or headphones and Lyriq restores their own timing.", device.1)
            },
        );
        let mut swatch = vec![];
        let panel = u.id("AccentSwatches");
        for c in ACCENTS {
            swatch.push((c, u.add(panel, &format!("<Border Width=\"36\" Height=\"36\" CornerRadius=\"18\" Margin=\"0,0,10,10\" Background=\"#{c:06X}\" BorderThickness=\"2.5\" Click=\"accent\"/>"))));
        }
        let mut binds = HashMap::new();
        let mut chips = vec![];
        for a in &keys::ACTIONS {
            binds.insert(a.id, keys::of(set, a).to_string());
            let p = u.id(a.group);
            let card = u.add(p, &format!("<Border Background=\"#202027\" BorderBrush=\"#30303A\" BorderThickness=\"1\" CornerRadius=\"10\" Padding=\"14,10,10,10\" Margin=\"0,0,0,8\"><Grid><Grid.ColumnDefinitions><ColumnDefinition Width=\"*\"/><ColumnDefinition Width=\"Auto\"/><ColumnDefinition Width=\"Auto\"/></Grid.ColumnDefinitions><StackPanel VerticalAlignment=\"Center\" Margin=\"0,0,16,0\"><TextBlock Text=\"{}\" Style=\"{{StaticResource OptTitle}}\"/><TextBlock Text=\"{}\" Style=\"{{StaticResource OptDesc}}\"/></StackPanel><Button Content=\"-\" Style=\"{{StaticResource KeyChip}}\" VerticalAlignment=\"Center\" Grid.Column=\"1\" Click=\"key {}\"/><Button Content=\"Reset\" Style=\"{{StaticResource SmallLink}}\" VerticalAlignment=\"Center\" Margin=\"6,0,0,0\" Grid.Column=\"2\" Click=\"unkey {}\"/></Grid></Border>", esc(a.title), esc(a.text), a.id, a.id));
            let grid = u.els[card].kids[0];
            chips.push((a.id, u.els[grid].kids[1], u.els[grid].kids[2]));
        }
        let read = |n: &str| std::fs::read_to_string(folder().join(n)).unwrap_or_default().trim().to_string();
        let page = read("settings-page.txt").parse().unwrap_or(0i64).clamp(0, 5);
        // placed over the middle of the lyrics' screen, or the main one if asked for
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(near, &mut r);
        }
        let mid = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let on = screens
            .iter()
            .find(|s| {
                if set.on("SettingsOnPrimary", false) {
                    s.main
                } else {
                    mid.0 >= s.r.left && mid.0 < s.r.right && mid.1 >= s.r.top && mid.1 < s.r.bottom
                }
            })
            .or(screens.first());
        let work = on.map_or(RECT { left: 0, top: 0, right: 1280, bottom: 800 }, |s| s.work);
        let (mut area, kept) = {
            let k = app::scale(near);
            let (ww, wh) = ((work.right - work.left) as f64 / k, (work.bottom - work.top) as f64 / k);
            let (w, h) = ((ww * 0.46).clamp(700.0, 820.0), (wh - 90.0).max(520.0));
            let x = work.right as f64 / k - w - 28.0;
            let y = work.top as f64 / k + (wh - h) / 2.0;
            ([x, y, w, h].map(|v| v * k), false)
        };
        let _ = kept;
        if let Some(v) = std::fs::read_to_string(folder().join("settings-window.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            let k = app::scale(near);
            let v = ["Left", "Top", "Width", "Height"].map(|n| v[n].as_f64().unwrap_or(f64::NAN) * k);
            if v.iter().all(|x| x.is_finite())
                && v[2] > 200.0
                && screens.iter().any(|s| {
                    v[0] + v[2] * 0.5 > s.work.left as f64
                        && v[0] + v[2] * 0.5 < s.work.right as f64
                        && v[1] + 20.0 > s.work.top as f64
                        && v[1] + 60.0 < s.work.bottom as f64
                })
            {
                area = v;
            }
        }
        let area = RECT { left: area[0] as i32, top: area[1] as i32, right: (area[0] + area[2]) as i32, bottom: (area[1] + area[3]) as i32 };
        let hwnd = app::window(w!("LyriqSettings"), w!("Lyriq Settings"), Some(near), area, (680, 520))?;
        let mut surf = Surface::default();
        let mut c = RECT::default();
        unsafe {
            GetClientRect(hwnd, &mut c)?;
        }
        g.swap_window(&mut surf);
        let ok = g.attach(hwnd, c.right as u32, c.bottom as u32);
        g.swap_window(&mut surf);
        ok?;
        let accent = set.text("AccentColor", "#8B8CFF");
        let now = Instant::now();
        let mut p = Prefs {
            hwnd,
            surf,
            ui: u,
            tiles: HashMap::new(),
            made: [false, false, false, false, false, false, true, true],
            favs: [favourites(set, false), favourites(set, true)],
            starred: vec![],
            homes: [(0, 0); 3],
            was: set.all().clone(),
            base: Map::new(),
            colour: set.text("SolidColorHex", "#F0E6D2"),
            accent,
            binds,
            listen: None,
            chips,
            change: None,
            simple: false,
            find: false,
            cards: vec![],
            page,
            verse: Song::sample(false),
            short: Song::sample(true),
            done: false,
            previewed: false,
            t0: now,
            last: now,
            screens,
            swatch,
            device,
            quiet: 0,
        };
        for (i, (_, page)) in PAGES.iter().enumerate() {
            let id = p.ui.id(page);
            for k in p.ui.els[id].kids.clone() {
                if p.ui.els[k].kind == Kind::Border {
                    let t = p.ui.harvest(k);
                    p.cards.push((k, t, i));
                }
            }
        }
        p.stars();
        p.base = p.build();
        p.paint_accent(cover_accent);
        p.keys();
        p.details();
        let nav = p.ui.id(PAGES[page as usize].0);
        p.ui.check(nav, true);
        // opens where it was left; the first time, at the style in use
        let v = serde_json::from_str::<Value>(&read("settings-place.json")).unwrap_or(Value::Null);
        let cat = v["cat"].as_u64().map_or_else(|| STYLES.iter().find(|s| p.ui.on(s.2)).unwrap().3, |c| c as usize).min(CATS.len() - 1);
        let i = p.ui.id(CATS[cat].0);
        p.ui.check(i, true);
        if read("settings-mode.txt") == "advanced" {
            p.pages()
        } else {
            let i = p.ui.id("ModeSimple");
            p.ui.check(i, true);
            p.mode();
        }
        p.ui.to(v["scroll"].as_f64().unwrap_or(0.0));
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        Ok(p)
    }

    /// The settings as they stand in the window.
    fn build(&self) -> Map<String, Value> {
        let u = &self.ui;
        let mut m = self.was.clone();
        let mut put = |k: &str, v: Value| {
            m.insert(k.into(), v);
        };
        for (n, k, _) in CHECKS {
            if !n.is_empty() {
                put(k, u.on(n).into());
            }
        }
        for (n, k, first, _, _) in LISTS {
            if !k.is_empty() {
                put(k, (u.value(n).max(0.0) as i64 + first).into());
            }
        }
        for (n, k, _) in SLIDERS {
            let v = u.value(n);
            if k == "BackgroundBlurAmount" {
                put(k, ((v * 1000.0).round() / 1000.0).into())
            } else {
                put(k, (v.round() as i64).into())
            }
        }
        for (k, _, names) in RADIOS {
            let v = names.iter().position(|n| u.on(n)).unwrap_or(0) as i64;
            if k == "CloseToTray" {
                put(k, (v == 1).into())
            } else {
                put(k, v.into())
            }
        }
        put("LightFlowAudioReactive", (u.value("LightFlowMotionBox") == 1.0).into());
        put("LiquidBackground", [0, 1, 3][u.value("LiquidBackgroundCombo").max(0.0) as usize].into());
        put("FrameRateLimit", FPS[u.value("FrameRateCombo").max(0.0) as usize].into());
        put("LowGraphics", false.into());
        put("FocusLook", 0.into());
        put("CiderToken", u.text("CiderTokenBox").trim().into());
        put("SpotifyClientId", u.text("ClientIdBox").trim().into());
        put("SolidColorHex", self.colour.clone().into());
        put("AccentColor", self.accent.clone().into());
        put("DisplayMonitor", self.monitor().into());
        put("SecondMonitor", self.chosen("SecondMonitorBox").into());
        put("SecondStyle", self.second().0.into());
        put("SecondBackground", self.second().1.into());
        put("TransitionStyle", STYLES.iter().find(|s| u.on(s.2)).map_or(0, |s| s.0).into());
        put("BackgroundMode", BACKS.iter().find(|s| u.on(s.2)).map_or(0, |s| s.0).into());
        put("KeyBinds", Value::Object(self.binds.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()));
        let ms = u.value("TimingOffsetSlider") as i64;
        let mut d = self.was.get("DeviceOffsets").and_then(|v| v.as_object()).cloned().unwrap_or_default();
        if !self.device.0.is_empty() {
            d.insert(self.device.0.clone(), ms.into());
        }
        put("DeviceOffsets", Value::Object(d));
        m
    }
    /// The style and the background chosen for the second monitor, by number (-1: the same background as the main one).
    fn second(&self) -> (i64, i64) {
        let b = self.ui.value("SecondBackgroundBox") as usize;
        (STYLES[self.ui.value("SecondStyleBox").max(0.0) as usize].0, if b == 0 { -1 } else { BACKS[b - 1].0 })
    }
    /// True while the presets are being chosen for the second monitor.
    fn aside(&self) -> bool {
        self.ui.on("SecondScreenCheckBox") && self.ui.on("TargetSecond")
    }
    /// A setting that was changed at the lyrics while this window is open.
    pub fn told(&mut self, check: &str, k: &str, on: bool) {
        let i = self.ui.id(check);
        self.ui.check(i, on);
        self.was.insert(k.into(), on.into());
        self.base.insert(k.into(), on.into());
        self.details();
        self.quiet = 0;
    }
    /// Remembers the page and how far down it is.
    fn place(&self) {
        let cat = CATS.iter().position(|c| self.ui.on(c.0)).unwrap_or(0);
        let _ = std::fs::create_dir_all(folder());
        let _ = std::fs::write(folder().join("settings-place.json"), json!({ "cat": cat, "scroll": self.ui.scroll.round() }).to_string());
    }
    fn monitor(&self) -> String {
        self.chosen("MonitorBox")
    }
    fn chosen(&self, list: &str) -> String {
        let i = self.ui.value(list) as usize;
        if i == 0 {
            String::new()
        } else {
            self.screens.get(i - 1).map_or(String::new(), |s| s.name.clone())
        }
    }
    fn changed(&mut self) {
        self.change = Some(Instant::now());
    }

    // ---- what is shown

    fn title(&self, radio: Id) -> (String, String) {
        let u = &self.ui;
        let t = |i: usize| u.els[radio].kids.first().and_then(|s| u.els[*s].kids.get(i)).map_or(String::new(), |k| u.els[*k].text.clone());
        (t(0), t(1))
    }
    fn details(&mut self) {
        let u = &mut self.ui;
        let vis = [
            ("OptConstellation", u.on("ConstellationRadio")),
            ("OptDepth", u.on("DepthRadio")),
            ("OptMessages", u.on("MessagesRadio")),
            ("OptPoster", u.on("FocusRadio") || u.on("PosterRadio")),
            ("PosterKinetic", u.on("PosterRadio")),
            ("LiquidOptionsPanel", u.on("LiquidMetalRadio")),
            ("OptBgDefault", u.on("BgDefaultRadio")),
            ("CiderPanel", u.on("CiderSourceRadio")),
            ("SpotifyPanel", u.on("SpotifySourceRadio")),
        ];
        for (n, v) in vis {
            u.show(n, v);
        }
        let i = u.id("ChooseColorButton");
        u.els[i].enabled = u.on("SolidRadio");
        let i = u.id("ColorPreview");
        u.els[i].bg = app::hex(&self.colour).map(Paint::Is);
        if !self.find {
            let u = &mut self.ui;
            let (still, moving) = (u.on("BgAlbumArtRadio"), u.on("BgAlbumArtAnimatedRadio"));
            let l = u.on("BgLightFlowRadio");
            u.show("LightFlowPanel", l);
            u.show("BlurPanel", still || moving);
            u.show("ArtworkPanel", still || moving);
            u.show("AnimatedPanel", moving);
        }
        let (s, b) = (self.ui.id(STYLES.iter().find(|s| self.ui.on(s.2)).unwrap().2), self.ui.id(BACKS.iter().find(|s| self.ui.on(s.2)).unwrap().2));
        for (r, t, x) in [(s, "StyleDetailTitle", "StyleDetailText"), (b, "BgDetailTitle", "BgDetailText")] {
            let n = self.title(r).0;
            let tag = self.ui.els[r].tag.clone();
            self.ui.write(t, &n);
            self.ui.write(x, &tag);
        }
        // the presets show what is chosen for the monitor they are being chosen for
        let on = self.ui.on("SecondScreenCheckBox");
        self.ui.show("SecondPanel", on);
        let presets = !self.ui.on("CatScreens") && !self.ui.on("CatMusic");
        let aside = self.aside();
        self.ui.show("SimpleTarget", on && presets);
        self.ui.show("SimpleVibeCard", presets && !aside);
        self.ui.show("SimplePicked", presets);
        let (s, b) = if aside {
            let (x, y) = self.second();
            let back = BACKS.iter().find(|b| b.0 == y).map_or(b, |b| self.ui.id(b.2));
            (self.ui.id(STYLES.iter().find(|s| s.0 == x).unwrap().2), back)
        } else {
            (s, b)
        };
        let r = if self.ui.on("CatBackgrounds") { b } else { s };
        let n = format!("Selected{}: {}", if aside { " for the second monitor" } else { "" }, self.title(r).0);
        let tag = self.ui.els[r].tag.clone();
        self.ui.write("SimplePickTitle", &n);
        self.ui.write("SimplePickText", &tag);
        for (id, t) in &self.tiles {
            let up = self.ui.els[*id].up;
            let up = self.ui.els[up].up;
            let on = t.real == s || t.real == b;
            self.ui.els[up].on = on;
        }
        let v = self.ui.on("VibeAutoCheckBox");
        let i = self.ui.id("SimpleVibeCheckBox");
        self.ui.check(i, v);
        let ms = self.ui.value("TimingOffsetSlider") as i64;
        self.ui.write(
            "TimingOffsetLabel",
            &match ms {
                0 => "In sync".to_string(),
                1.. => format!("{ms}ms earlier"),
                _ => format!("{}ms later", -ms),
            },
        );
    }
    fn paint_accent(&mut self, cover: Col) {
        let c = if self.ui.on("AccentFollowCoverCheckBox") { cover } else { app::hex(&self.accent).unwrap_or(Col::hex(ACCENTS[0])) };
        self.ui.accent = c;
        for (v, id) in &self.swatch {
            self.ui.els[*id].edge = Some(Paint::Is(if Col::hex(*v) == c { Col::WHITE } else { Col::WHITE.a(0.0) }));
        }
    }
    pub fn cover(&mut self, c: Col) {
        if self.ui.on("AccentFollowCoverCheckBox") {
            self.paint_accent(c);
        }
        self.quiet = 0;
    }
    fn pages(&mut self) {
        if self.find || self.simple {
            return;
        }
        for (i, (nav, page)) in PAGES.iter().enumerate() {
            let on = self.ui.on(nav);
            self.ui.show(page, on);
            if on {
                self.place();
            }
            if on && self.page != i as i64 {
                self.page = i as i64;
                let _ = std::fs::write(folder().join("settings-page.txt"), i.to_string());
            }
        }
    }
    fn mode(&mut self) {
        let s = self.ui.on("ModeSimple");
        if s == self.simple {
            return;
        }
        if s && !self.ui.text("SearchBox").is_empty() {
            self.ui.write("SearchBox", "");
            self.search();
        }
        self.listen = None;
        self.keys();
        self.simple = s;
        for n in ["SimpleNav", "PageSimple"] {
            self.ui.show(n, s);
        }
        for n in ["AdvancedNav", "SearchPanel"] {
            self.ui.show(n, !s);
        }
        if s {
            self.homes = CARDS.map(|(c, to)| {
                let (c, to) = (self.ui.id(c), self.ui.id(to));
                (self.ui.els[c].up, self.ui.move_to(c, to, 99))
            });
        } else {
            for (c, h) in CARDS.iter().zip(self.homes).rev() {
                let c = self.ui.id(c.0);
                self.ui.move_to(c, h.0, h.1);
            }
        }
        if s {
            for p in PAGES {
                self.ui.show(p.1, false);
            }
            self.category();
        } else {
            self.pages();
        }
        self.ui.top();
        let _ = std::fs::create_dir_all(folder());
        let _ = std::fs::write(folder().join("settings-mode.txt"), if s { "simple" } else { "advanced" });
    }
    /// Marks every preset that has a star.
    fn stars(&mut self) {
        let mut marks: HashMap<Id, u8> = HashMap::new();
        for (backs, list) in [(false, STYLES.map(|s| (s.0, s.2)).to_vec()), (true, BACKS.map(|b| (b.0, b.2)).to_vec())] {
            for (n, radio) in list {
                marks.insert(self.ui.id(radio), 1 + self.favs[backs as usize].contains(&n) as u8);
            }
        }
        for t in &self.tiles {
            let body = self.ui.els[*t.0].up;
            let tile = self.ui.els[body].up;
            self.ui.els[tile].star = marks[&t.1.real];
        }
        for (id, m) in marks {
            self.ui.els[id].star = m;
        }
        self.quiet = 0;
    }
    fn star(&mut self, id: Id, asks: &mut Vec<Ask>) {
        let real = if self.ui.els[id].kind == Kind::Preset { self.ui.els[id].tag.parse().unwrap() } else { id };
        let name = self.ui.name(real).to_string();
        let (list, n) = match STYLES.iter().find(|s| s.2 == name) {
            Some(s) => (0, s.0),
            None => match BACKS.iter().find(|b| b.2 == name) {
                Some(b) => (1, b.0),
                None => return,
            },
        };
        let f = &mut self.favs[list];
        if let Some(i) = f.iter().position(|v| *v == n) {
            f.remove(i);
        } else {
            f.push(n);
        }
        for i in 0..2 {
            let v = json!(self.favs[i]);
            self.was.insert(FAVS[i].into(), v.clone());
            self.base.insert(FAVS[i].into(), v);
        }
        asks.push(Ask::Favourites(self.favs.clone()));
        self.made[5] = false;
        if self.simple && self.ui.on("CatFavourites") {
            self.category();
        }
        self.stars();
    }
    /// The Favourites page: what is starred, styles first.
    fn favourites(&mut self) {
        if !self.ui.names.contains_key("SimpleGrid5") {
            let host = self.ui.id("SimpleHost");
            self.ui.add(host, "<StackPanel x:Name=\"SimpleGrid5\" VerticalAlignment=\"Top\"/>");
        }
        let page = self.ui.id("SimpleGrid5");
        self.ui.clear(page);
        self.ui.focus = None;
        let mut old = HashMap::new();
        for p in std::mem::take(&mut self.starred) {
            if let Some(t) = self.tiles.remove(&p) {
                old.insert(t.real, t);
            }
        }
        if self.favs.iter().all(|f| f.is_empty()) {
            self.ui.add(page, "<TextBlock Text=\"Nothing here yet. Click the star on any style or background and it shows up here.\" Foreground=\"#9A9AA6\" FontSize=\"14\" Wrap=\"1\" Margin=\"0,10,0,24\"/>");
        }
        for (title, i) in [("Styles", 0), ("Backgrounds", 1)] {
            if self.favs[i].is_empty() {
                continue;
            }
            self.ui.add(page, &format!("<TextBlock Text=\"{title}\" Style=\"{{StaticResource GroupLabel}}\"/>"));
            let grid = self.ui.add(page, "<UniformGrid Columns=\"3\" VerticalAlignment=\"Top\"/>");
            for n in self.favs[i].clone() {
                let (what, radio) = if i == 0 {
                    let s = STYLES.iter().find(|s| s.0 == n).unwrap();
                    (Shown::Style(s.1, Box::new(Stage::new(s.1))), s.2)
                } else {
                    let b = BACKS.iter().find(|b| b.0 == n).unwrap();
                    (Shown::Back(b.1), b.2)
                };
                let pic = self.preset(grid, what, radio, i == 1);
                // one that was here before keeps its picture
                let real = self.tiles[&pic].real;
                if let Some(t) = old.remove(&real) {
                    self.tiles.insert(pic, t);
                }
                self.starred.push(pic);
            }
        }
    }
    /// Adds a preset with a moving picture to a grid; gives back the picture.
    fn preset(&mut self, grid: Id, what: Shown, radio: &str, back: bool) -> Id {
        let real = self.ui.id(radio);
        let (t, d) = self.title(real);
        let tile = self.ui.add(grid, &format!("<RadioButton Style=\"{{StaticResource PresetTile}}\" GroupName=\"Simple{back}\" Tag=\"{real}\"><StackPanel><Picture/><StackPanel Margin=\"13,10,13,13\"><TextBlock Text=\"{}\" Style=\"{{StaticResource OptTitle}}\"/><TextBlock Text=\"{}\" Style=\"{{StaticResource TileDesc}}\"/></StackPanel></StackPanel></RadioButton>", esc(&t), esc(&d)));
        let body = self.ui.els[tile].kids[0];
        let pic = self.ui.els[body].kids[0];
        self.tiles.insert(pic, Tile { what, pic: None, t: REST - 1300.0, settled: false, play: false, real });
        pic
    }
    fn category(&mut self) {
        if self.ui.on("CatFavourites") && !self.made[5] {
            self.made[5] = true;
            self.favourites();
            self.stars();
        }
        for (c, (nav, sub)) in CATS.iter().enumerate() {
            let on = self.ui.on(nav);
            let grid = format!("SimpleGrid{c}");
            if on && !self.made[c] {
                self.made[c] = true;
                let host = self.ui.id("SimpleHost");
                let gid = self.ui.add(host, &format!("<UniformGrid Columns=\"3\" x:Name=\"{grid}\" VerticalAlignment=\"Top\"/>"));
                let list: Vec<(Shown, &str)> = if c == 4 {
                    BACKS.iter().map(|b| (Shown::Back(b.1), b.2)).collect()
                } else {
                    STYLES.iter().filter(|s| s.3 == c).map(|s| (Shown::Style(s.1, Box::new(Stage::new(s.1))), s.2)).collect()
                };
                for (what, real) in list {
                    self.preset(gid, what, real, c == 4);
                }
            }
            if c < 5 && on {
                self.stars();
            }
            if self.made[c] || self.ui.names.contains_key(&grid) {
                self.ui.show(&grid, on);
            }
            if on {
                let n = self.ui.id(nav);
                let n = self.ui.els[n].kids[0];
                let t = self.ui.els[n].text.clone();
                self.ui.write("SimpleTitle", &t);
                self.ui.write("SimpleSub", sub);
            }
        }
        self.details();
        self.place();
    }
    fn search(&mut self) {
        self.listen = None;
        self.keys();
        let q = self.ui.text("SearchBox").trim().to_lowercase();
        let empty = self.ui.text("SearchBox").is_empty();
        self.ui.show("SearchHint", empty);
        self.ui.show("SearchClear", !empty);
        self.find = !q.is_empty();
        let mut seen = [false; 6];
        for (id, t, p) in &self.cards {
            let hit = q.split_whitespace().all(|w| t.contains(w));
            self.ui.els[*id].visible = hit;
            if hit {
                seen[*p] = true;
            }
        }
        for (i, (_, page)) in PAGES.iter().enumerate() {
            if self.find {
                self.ui.show(page, seen[i]);
            }
            let id = self.ui.id(page);
            let sub = self.ui.els[id].kids[1];
            self.ui.els[sub].visible = !self.find;
        }
        self.ui.show("KeysFooter", !self.find);
        self.ui.show("NoResultsText", self.find && !seen.contains(&true));
        if !self.find {
            self.pages();
        }
        self.details();
        self.ui.top();
    }
    fn keys(&mut self) {
        for (id, chip, reset) in self.chips.clone() {
            let a = keys::ACTIONS.iter().find(|a| a.id == id).unwrap();
            let cur = &self.binds[id];
            let l = self.listen == Some(id);
            let t = self.ui.els[chip].kids[0];
            self.ui.els[t].text = if l { "Press a key...".into() } else { keys::display(cur) };
            self.ui.els[chip].mark = if l {
                1
            } else if cur.is_empty() {
                2
            } else {
                0
            };
            self.ui.els[reset].enabled = !cur.eq_ignore_ascii_case(a.key);
        }
        self.ui.dirty = true;
    }
    /// A key pressed while a shortcut is waiting for its new one.
    fn record(&mut self, vk: u16) {
        let Some(id) = self.listen else { return };
        if keys::is_modifier(vk) {
            return;
        }
        let (c, a, s) = keys::held();
        let bare = !c && !a && !s;
        let k = VIRTUAL_KEY(vk);
        if k == VK_ESCAPE && bare {
            self.ui.write("KeysNote", "");
            self.listen = None;
            self.keys();
            return;
        }
        if (k == VK_BACK || k == VK_DELETE) && bare {
            self.binds.insert(id, String::new());
            self.ui.write("KeysNote", "");
            self.listen = None;
            self.keys();
            self.changed();
            return;
        }
        let me = keys::ACTIONS.iter().find(|x| x.id == id).unwrap();
        let t = keys::format((vk, c, a, s && !me.any_shift));
        let Some(p) = keys::parse(&t) else { return };
        let clash = keys::ACTIONS.iter().find(|x| {
            x.id != id
                && keys::parse(&self.binds[x.id])
                    .is_some_and(|o| o.0 == p.0 && o.1 == p.1 && o.2 == p.2 && (o.3 == p.3 || x.any_shift || me.any_shift))
        });
        self.ui.write("KeysNote", &clash.map_or(String::new(), |x| format!("\"{}\" used that key, so it is now unset.", x.title)));
        if let Some(x) = clash {
            self.binds.insert(x.id, String::new());
        }
        self.binds.insert(id, t);
        self.listen = None;
        self.keys();
        self.changed();
    }

    // ---- what is done

    fn event(&mut self, e: Ev, asks: &mut Vec<Ask>, cover: Col) {
        self.quiet = 0;
        match e {
            Ev::Star(id) => self.star(id, asks),
            Ev::Check(id) => {
                let n = self.ui.name(id).to_string();
                let e = &self.ui.els[id];
                if e.kind == Kind::Preset {
                    let real: Id = e.tag.parse().unwrap();
                    if self.aside() {
                        let name = self.ui.name(real).to_string();
                        if let Some(i) = STYLES.iter().position(|s| s.2 == name) {
                            self.ui.set("SecondStyleBox", i as f64);
                        } else if let Some(i) = BACKS.iter().position(|b| b.2 == name) {
                            self.ui.set("SecondBackgroundBox", i as f64 + 1.0);
                        }
                        self.details();
                        return self.changed();
                    }
                    let v = self.ui.id("VibeAutoCheckBox");
                    self.ui.check(v, false);
                    self.ui.check(real, true);
                    self.details();
                    return self.changed();
                }
                match n.as_str() {
                    "ModeSimple" | "ModeAdvanced" => return self.mode(),
                    "TargetMain" | "TargetSecond" => return self.details(),
                    "SimpleVibeCheckBox" => {
                        let on = self.ui.on("SimpleVibeCheckBox");
                        let i = self.ui.id("VibeAutoCheckBox");
                        self.ui.check(i, on);
                    }
                    "AccentFollowCoverCheckBox" => self.paint_accent(cover),
                    _ if n.starts_with("Cat") => {
                        self.category();
                        return self.ui.top();
                    }
                    _ if n.starts_with("Nav") => {
                        if self.find {
                            self.ui.write("SearchBox", "");
                            self.search();
                        }
                        self.listen = None;
                        self.keys();
                        self.pages();
                        return self.ui.top();
                    }
                    _ => {}
                }
                self.details();
                self.changed();
            }
            Ev::Slide(_) => {
                self.details();
                self.changed();
            }
            Ev::Pick(_) => {
                self.details();
                self.changed();
            }
            Ev::Text(id) => {
                if self.ui.name(id) == "SearchBox" {
                    self.search()
                } else {
                    self.changed()
                }
            }
            Ev::Click(id) => {
                let c = self.ui.els[id].click.clone();
                match c.as_str() {
                    "OnCancel" => self.close(asks),
                    "OnSave" => {
                        asks.push(Ask::Save(self.build()));
                        self.done = true;
                    }
                    "OnSearchClear" => {
                        self.ui.write("SearchBox", "");
                        self.search();
                        self.ui.focus_text("SearchBox");
                    }
                    "OnFineTune" => {
                        let i = self.ui.id(if self.ui.on("CatBackgrounds") { "NavBackground" } else { "NavLyrics" });
                        self.ui.check(i, true);
                        let i = self.ui.id("ModeAdvanced");
                        self.ui.check(i, true);
                        self.mode();
                    }
                    "OnChooseColor" => {
                        let v = app::hex(&self.colour).map_or(0xF0E6D2, |c| {
                            ((c.r * 255.0).round() as u32) << 16 | ((c.g * 255.0).round() as u32) << 8 | (c.b * 255.0).round() as u32
                        });
                        if let Some(n) = win::colour(self.hwnd, v) {
                            self.colour = format!("#{n:06X}");
                            self.details();
                            self.changed();
                        }
                    }
                    "accent" => {
                        if let Some(q) = self.swatch.iter().find(|q| q.1 == id) {
                            self.accent = format!("#{:06X}", q.0);
                            let i = self.ui.id("AccentFollowCoverCheckBox");
                            self.ui.check(i, false);
                            self.paint_accent(cover);
                            self.changed();
                        }
                    }
                    "OnMoveToMonitor" | "OnFullscreenOnMonitor" | "OnWindowedOnMonitor" => {
                        self.was.insert("DisplayMonitor".into(), self.monitor().into());
                        let mut m = self.was.clone();
                        m.insert("DisplayMonitor".into(), self.monitor().into());
                        asks.push(Ask::Save(m));
                        asks.push(Ask::Preview(self.build()));
                        self.previewed = true;
                        asks.push(match c.as_str() {
                            "OnMoveToMonitor" => Ask::Move,
                            "OnFullscreenOnMonitor" => {
                                let i = self.ui.value("MonitorBox") as usize;
                                let s = if i > 0 { self.screens.get(i - 1) } else { self.screens.iter().find(|s| !s.main).or(self.screens.first()) };
                                Ask::Full(s.map_or(String::new(), |s| s.name.clone()))
                            }
                            _ => Ask::Windowed,
                        });
                    }
                    "OnConnectSpotify" => {
                        let t = self.ui.text("ClientIdBox").trim().to_string();
                        if t.is_empty() {
                            self.ui.write("SpotifyStatusText", "Enter your Client ID first.");
                        } else {
                            let i = self.ui.id("ConnectButton");
                            self.ui.els[i].enabled = false;
                            self.ui.write("SpotifyStatusText", "Opening your browser -- approve access there, then come back...");
                            asks.push(Ask::Connect(t));
                        }
                    }
                    "OnDisconnectSpotify" => {
                        asks.push(Ask::Disconnect);
                        self.ui.write("SpotifyStatusText", "Not connected yet.");
                    }
                    "OnManageAnimatedArtwork" => asks.push(Ask::Covers),
                    "OnResetAllKeys" => {
                        self.listen = None;
                        for a in &keys::ACTIONS {
                            self.binds.insert(a.id, a.key.into());
                        }
                        self.ui.write("KeysNote", "");
                        self.keys();
                        self.changed();
                    }
                    _ => {
                        if let Some((what, id)) = c.split_once(' ') {
                            let a = keys::ACTIONS.iter().find(|a| a.id == id).unwrap();
                            if what == "key" {
                                self.listen = Some(a.id);
                                self.ui.write("KeysNote", "Press the new keys. Esc cancels, Backspace clears the shortcut.");
                                self.keys();
                            } else {
                                self.binds.insert(a.id, a.key.into());
                                self.listen = None;
                                self.ui.write("KeysNote", "");
                                self.keys();
                                self.changed();
                            }
                        }
                    }
                }
            }
        }
    }
    /// Closing the window keeps what was chosen, like Save; Cancel and Esc take it back.
    pub fn keep(&mut self, asks: &mut Vec<Ask>) {
        let m = self.build();
        if m != self.base || self.previewed {
            asks.push(Ask::Save(m));
        }
        self.done = true;
    }
    pub fn close(&mut self, asks: &mut Vec<Ask>) {
        if self.previewed {
            asks.push(Ask::Undo(self.was.clone()));
        }
        self.done = true;
    }
    /// Remembers where the window was, and takes it away.
    pub fn shut(&mut self, g: &Gfx) {
        self.place();
        unsafe {
            let mut r = RECT::default();
            if !IsIconic(self.hwnd).as_bool() && !IsZoomed(self.hwnd).as_bool() && GetWindowRect(self.hwnd, &mut r).is_ok() {
                let k = app::scale(self.hwnd);
                let v = |x: i32| x as f64 / k;
                let _ = std::fs::write(
                    folder().join("settings-window.json"),
                    json!({ "Left": v(r.left), "Top": v(r.top), "Width": v(r.right - r.left), "Height": v(r.bottom - r.top) }).to_string(),
                );
            }
            g.swap_window(&mut self.surf);
            g.detach();
            g.swap_window(&mut self.surf);
            let _ = DestroyWindow(self.hwnd);
        }
    }
    pub fn connected(&mut self, r: std::result::Result<(), String>) {
        let i = self.ui.id("ConnectButton");
        self.ui.els[i].enabled = true;
        self.ui.write(
            "SpotifyStatusText",
            &match r {
                Ok(()) => "Connected! Save to start using it.".to_string(),
                Err(e) => format!("Couldn't connect: {e}"),
            },
        );
        self.quiet = 0;
    }

    pub fn frame(&mut self, g: &Gfx, fx: &Fx, sc: &mut Scenes, look: Option<&Look>, input: Vec<In>, cover: Col) -> Vec<Ask> {
        let mut asks = vec![];
        let k = unsafe { GetDpiForWindow(self.hwnd) }.max(48) as f64 / 96.0;
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let dt = self.last.elapsed().as_secs_f64().min(0.1);
        self.last = Instant::now();
        if !input.is_empty() {
            self.quiet = 0;
        }
        for i in input {
            let (ctrl, _, shift) = keys::held();
            match i {
                In::Move(x, y) => self.ui.moved(x / k, y / k),
                In::Down => {
                    if self.listen.take().is_some() {
                        self.keys();
                    }
                    self.ui.press(g)
                }
                In::Up => self.ui.release(),
                In::Wheel(d) => self.ui.wheel(d),
                In::Char(c) => {
                    if self.listen.is_none() {
                        self.ui.typed(c)
                    }
                }
                In::Key(vk) => {
                    let v = VIRTUAL_KEY(vk);
                    if self.listen.is_some() {
                        self.record(vk)
                    } else if v == VK_F && ctrl {
                        let i = self.ui.id("ModeAdvanced");
                        self.ui.check(i, true);
                        self.mode();
                        self.ui.focus_text("SearchBox");
                    } else if v == VK_ESCAPE && self.find {
                        self.ui.write("SearchBox", "");
                        self.search();
                    } else if !self.ui.key(g, v, ctrl, shift) && v == VK_ESCAPE {
                        self.close(&mut asks);
                    }
                }
                In::Close => self.keep(&mut asks),
                _ => {}
            }
        }
        for e in std::mem::take(&mut self.ui.events) {
            self.event(e, &mut asks, cover);
        }
        if self.done {
            return asks;
        }
        if self.change.is_some_and(|t| t.elapsed().as_millis() > 180) {
            // every change shows in the running app straight away; the music source waits for Save
            self.change = None;
            let mut m = self.build();
            let dirty = m != self.base;
            self.ui.show("DirtyDot", dirty);
            self.ui.write("FooterText", if dirty { "Changed. Cancel undoes it." } else { "Changes show live as you pick." });
            m.insert("Source".into(), self.was.get("Source").cloned().unwrap_or(0.into()));
            self.previewed = true;
            self.quiet = 0;
            asks.push(Ask::Preview(m));
        }
        if r.right < 8 || r.bottom < 8 {
            return asks;
        }
        g.swap_window(&mut self.surf);
        if g.resize(r.right as u32, r.bottom as u32).is_err() {
            g.swap_window(&mut self.surf);
            return asks;
        }
        let (w, h) = (r.right as f64 / k, r.bottom as f64 / k);
        let moving = self.ui.arrange(g, w, h, dt);
        let live = self.previews(g, fx, sc, look, k, dt);
        let text = self.ui.focus.is_some_and(|f| self.ui.els[f].kind == Kind::TextBox);
        // with nothing moving in the window there is nothing to draw again
        if moving || live || text || self.change.is_some() {
            self.quiet = 0;
        }
        self.quiet += 1;
        if self.quiet < 4 {
            let _ = sc;
            g.begin(None, Some(Col::hex(0x121214)));
            let mut cv = Cv::new(g, Mat::sc(k, k));
            let tiles = &self.tiles;
            let blink = self.t0.elapsed().as_millis() % 1060 < 530;
            self.ui.draw(
                &mut cv,
                &mut |cv, id, r| {
                    if let Some(p) = tiles.get(&id).and_then(|t| t.pic.as_ref()) {
                        cv.image_round(&p.bmp, r.0, r.1, r.2, r.3 + 11.0, 11.0, 1.0);
                        cv.rect(r.0, r.1 + r.3, r.2, 12.0, Col::hex(0x1A1A1F));
                    }
                },
                blink,
            );
            let _ = g.end();
            g.show();
        }
        g.swap_window(&mut self.surf);
        asks
    }
    /// The presets' pictures: each rests on one moment of a sample verse and plays while the mouse or the keyboard is on it.
    fn previews(&mut self, g: &Gfx, fx: &Fx, sc: &mut Scenes, look: Option<&Look>, px: f64, dt: f64) -> bool {
        if !self.simple {
            return false;
        }
        let mut any = false;
        let h = self.ui.els[0].r.3;
        let time = self.t0.elapsed().as_secs_f64();
        let pal = [Col::hex(0x9A9BFF), Col::hex(0xFFB46B), Col::hex(0x7CE0C0)];
        let clock = ("7:58".to_string(), "Thu 24 Dec".to_string());
        let extra = Extra::default();
        let mut settling = 0;
        for (id, t) in &mut self.tiles {
            let r = self.ui.els[*id].r;
            if r.2 < 4.0 || r.1 > h || r.1 + r.3 < 0.0 {
                continue;
            }
            let body = self.ui.els[*id].up;
            let tile = self.ui.els[body].up;
            let play = self.ui.hover == Some(tile) || self.ui.focus == Some(tile);
            let size = ((r.2 * px).round() as u32, (r.3 * px).round() as u32);
            let fresh = t.pic.as_ref().is_none_or(|p| (p.w, p.h) != size);
            if fresh {
                t.pic = g.texture(size.0, size.1).ok();
            }
            let Some(pic) = &t.pic else { continue };
            let still = matches!(t.what, Shown::Back(Back::Black));
            if !play && t.settled && !t.play && !fresh {
                continue;
            }
            // no more than a few get ready at once, so that opening a category stays smooth
            if !t.settled && !play {
                settling += 1;
                if settling > 3 {
                    any = true;
                    continue;
                }
            }
            if t.play && !play && t.settled {
                t.t = REST;
            }
            t.play = play;
            t.t += dt * 1000.0;
            if t.t >= REST {
                if !t.settled || !play {
                    t.t = if t.settled && !play { REST } else { t.t };
                }
                t.settled = true;
            }
            any |= !still || fresh;
            let beat = (-(time * 1000.0 % 520.0) / 104.0).exp() * 0.7;
            let k = size.0 as f64 / 960.0;
            let at = t.t % 8000.0;
            match &mut t.what {
                Shown::Style(s, st) => {
                    let short = matches!(s, Style::Needle | Style::Poster | Style::Focus | Style::Liquid);
                    let z = match s {
                        Style::News => 1.45,
                        Style::Handwritten | Style::Code => 1.25,
                        _ => 1.0,
                    };
                    let x = Cx {
                        song: if short { &self.short } else { &self.verse },
                        p: at,
                        dt: dt.min(0.1),
                        now: time,
                        w: 960.0,
                        h: 540.0,
                        c: [pal[0], pal[1], Col::hex(0xF2F2F4)],
                        pal: &pal,
                        chip: false,
                        bass: if play { beat } else { 0.0 },
                        title: "Lyriq",
                        artist: "A sample verse",
                        cover: None,
                        clock: &clock,
                        ribbon: false,
                        dots: true,
                        ex: &extra,
                    };
                    st.prepare(g, fx, &x, k);
                    g.begin(Some(pic), Some(Col::BLACK));
                    st.draw(&mut Cv::new(g, Mat::mv(-480.0, -270.0).then(Mat::sc(z, z)).then(Mat::mv(480.0, 270.0)).then(Mat::sc(k, k))), &x);
                    let _ = g.end();
                }
                Shown::Back(b) => {
                    if !sc.preview(g, *b, pic, look, time, &Level { bass: beat, mid: beat * 0.6, treb: beat * 0.4, beat }, &pal) {
                        t.settled = false;
                        t.t = REST - 200.0;
                        any = true;
                    }
                }
            }
        }
        any
    }
}
