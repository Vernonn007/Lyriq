//! The shortcuts: what there is, what each is set to, and how a key is written down (by the names the older version uses).

use crate::settings::Settings;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub struct Action {
    pub id: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    pub key: &'static str,
    pub any_shift: bool,
}
const fn a(id: &'static str, group: &'static str, title: &'static str, text: &'static str, key: &'static str, any_shift: bool) -> Action {
    Action { id, group, title, text, key, any_shift }
}
pub const ACTIONS: [Action; 14] = [
    a(
        "nudge-earlier",
        "KeysLyricsPanel",
        "Lyrics earlier",
        "Show the words sooner when they feel late. Hold Shift for bigger steps.",
        "OemOpenBrackets",
        true,
    ),
    a(
        "nudge-later",
        "KeysLyricsPanel",
        "Lyrics later",
        "Show the words later when they feel early. Hold Shift for bigger steps.",
        "OemCloseBrackets",
        true,
    ),
    a("nudge-reset", "KeysLyricsPanel", "Reset the timing", "Put this device's timing nudge back to zero.", "OemPipe", false),
    a(
        "next-version",
        "KeysLyricsPanel",
        "Next lyrics version",
        "Switch to the next synced version of the lyrics when there is more than one.",
        "V",
        false,
    ),
    a("next-favourite", "KeysLyricsPanel", "Next favourite style", "Go to the next style you have starred.", "F", false),
    a("next-favourite-background", "KeysLyricsPanel", "Next favourite background", "Go to the next background you have starred.", "B", false),
    a("star", "KeysLyricsPanel", "Star this style", "Make the style on screen a favourite, or take it off the list.", "Shift+F", false),
    a("fullscreen", "KeysWindowPanel", "Fullscreen", "Switch fullscreen on and off on the monitor the window is on.", "F11", false),
    a(
        "hide",
        "KeysWindowPanel",
        "Leave fullscreen / hide",
        "Leaves fullscreen first; in a normal window it hides Lyriq to the tray.",
        "Escape",
        false,
    ),
    a("debug", "KeysDebugPanel", "Show the debug menu", "The frame rate, timings and graphics details in the corner.", "F3", false),
    a("debug-backgrounds", "KeysDebugPanel", "Backgrounds on / off", "Hide the background to see if it is what slows things down.", "F4", false),
    a("debug-shadow", "KeysDebugPanel", "Cover shadow on / off", "Turn the shadow behind the cover off and on.", "F5", false),
    a("debug-chips", "KeysDebugPanel", "Word chips on / off", "Hide the rounded chips behind words.", "F6", false),
    a("debug-lyrics", "KeysDebugPanel", "Lyrics on / off", "Hide the lyrics themselves.", "F7", false),
];

/// Windows' number for a key, the older version's name for it, and what is shown.
const NAMES: [(u16, &str, &str); 45] = [
    (219, "OemOpenBrackets", "["),
    (221, "OemCloseBrackets", "]"),
    (220, "OemPipe", "\\"),
    (188, "OemComma", ","),
    (190, "OemPeriod", "."),
    (191, "OemQuestion", "/"),
    (186, "OemSemicolon", ";"),
    (222, "OemQuotes", "'"),
    (192, "OemTilde", "`"),
    (189, "OemMinus", "-"),
    (187, "OemPlus", "="),
    (27, "Escape", "Esc"),
    (13, "Return", "Enter"),
    (8, "Back", "Backspace"),
    (33, "Prior", "Page Up"),
    (34, "Next", "Page Down"),
    (32, "Space", "Space"),
    (9, "Tab", "Tab"),
    (46, "Delete", "Delete"),
    (45, "Insert", "Insert"),
    (36, "Home", "Home"),
    (35, "End", "End"),
    (37, "Left", "Left"),
    (38, "Up", "Up"),
    (39, "Right", "Right"),
    (40, "Down", "Down"),
    (106, "Multiply", "Multiply"),
    (107, "Add", "Add"),
    (109, "Subtract", "Subtract"),
    (110, "Decimal", "Decimal"),
    (111, "Divide", "Divide"),
    (19, "Pause", "Pause"),
    (44, "Snapshot", "Snapshot"),
    (93, "Apps", "Apps"),
    (96, "NumPad0", "NumPad0"),
    (97, "NumPad1", "NumPad1"),
    (98, "NumPad2", "NumPad2"),
    (99, "NumPad3", "NumPad3"),
    (100, "NumPad4", "NumPad4"),
    (101, "NumPad5", "NumPad5"),
    (102, "NumPad6", "NumPad6"),
    (103, "NumPad7", "NumPad7"),
    (104, "NumPad8", "NumPad8"),
    (105, "NumPad9", "NumPad9"),
    (226, "OemBackslash", "OemBackslash"),
];
fn named(vk: u16) -> Option<String> {
    match vk {
        48..=57 => Some(format!("D{}", vk - 48)),
        65..=90 => Some((vk as u8 as char).to_string()),
        112..=135 => Some(format!("F{}", vk - 111)),
        _ => NAMES.iter().find(|n| n.0 == vk).map(|n| n.1.to_string()),
    }
}
fn number(n: &str) -> Option<u16> {
    let u = n.to_uppercase();
    if u.len() == 1 && u.as_bytes()[0].is_ascii_uppercase() {
        return Some(u.as_bytes()[0] as u16);
    }
    if let Some(d) = u.strip_prefix('D').and_then(|d| d.parse::<u16>().ok()).filter(|d| *d < 10) {
        return Some(48 + d);
    }
    if let Some(f) = u.strip_prefix('F').and_then(|d| d.parse::<u16>().ok()).filter(|d| (1..=24).contains(d)) {
        return Some(111 + f);
    }
    let u = match u.as_str() {
        "OEM4" => "OEMOPENBRACKETS",
        "OEM6" => "OEMCLOSEBRACKETS",
        "OEM5" => "OEMPIPE",
        "ENTER" => "RETURN",
        "PAGEUP" => "PRIOR",
        "PAGEDOWN" => "NEXT",
        u => u,
    }
    .to_string();
    NAMES.iter().find(|x| x.1.to_uppercase() == u).map(|x| x.0)
}

/// A key with what is held down: (key, ctrl, alt, shift).
pub type Press = (u16, bool, bool, bool);
pub fn parse(t: &str) -> Option<Press> {
    let mut p = (0, false, false, false);
    for q in t.split('+').map(str::trim).filter(|q| !q.is_empty()) {
        match q.to_lowercase().as_str() {
            "ctrl" => p.1 = true,
            "alt" => p.2 = true,
            "shift" => p.3 = true,
            _ => {
                if let Some(n) = number(q) {
                    p.0 = n
                }
            }
        }
    }
    (p.0 != 0).then_some(p)
}
pub fn format(p: Press) -> String {
    let mut v = vec![];
    if p.1 {
        v.push("Ctrl".into());
    }
    if p.2 {
        v.push("Alt".into());
    }
    if p.3 {
        v.push("Shift".into());
    }
    match named(p.0) {
        Some(n) => v.push(n),
        None => return String::new(),
    }
    v.join("+")
}
pub fn display(t: &str) -> String {
    let Some(p) = parse(t) else { return "Not set".into() };
    let mut v = vec![];
    if p.1 {
        v.push("Ctrl".to_string());
    }
    if p.2 {
        v.push("Alt".into());
    }
    if p.3 {
        v.push("Shift".into());
    }
    v.push(match p.0 {
        48..=57 => (p.0 - 48).to_string(),
        k => NAMES.iter().find(|n| n.0 == k).map_or_else(|| named(k).unwrap_or_default(), |n| n.2.into()),
    });
    v.join(" + ")
}
pub fn is_modifier(vk: u16) -> bool {
    matches!(
        VIRTUAL_KEY(vk),
        VK_SHIFT
            | VK_CONTROL
            | VK_MENU
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_LCONTROL
            | VK_RCONTROL
            | VK_LMENU
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
            | VK_CAPITAL
            | VK_NUMLOCK
            | VK_SCROLL
    )
}
pub fn held() -> (bool, bool, bool) {
    let d = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) < 0 };
    (d(VK_CONTROL), d(VK_MENU), d(VK_SHIFT))
}
pub fn of<'a>(s: &'a Settings, act: &'a Action) -> &'a str {
    s.map("KeyBinds").and_then(|m| m.get(act.id)).and_then(|v| v.as_str()).unwrap_or(act.key)
}
/// The action a key press means, if any.
pub fn meant(s: &Settings, vk: u16) -> Option<&'static str> {
    let h = held();
    ACTIONS.iter().find(|x| parse(of(s, x)).is_some_and(|p| p.0 == vk && p.1 == h.0 && p.2 == h.1 && (x.any_shift || p.3 == h.2))).map(|x| x.id)
}

pub fn test() -> Vec<(&'static str, bool)> {
    vec![
        ("shortcuts read back", ["Ctrl+Shift+D5", "F11", "OemPipe", "V", "Alt+NumPad3"].iter().all(|t| parse(t).map(format).as_deref() == Some(*t))),
        ("shortcuts are shown plainly", display("Ctrl+OemOpenBrackets") == "Ctrl + [" && display("") == "Not set" && display("D7") == "7"),
    ]
}
