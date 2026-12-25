//! The older Lyriq's windows, drawn here. Their own XAML is read as it is and laid out by the same rules (stacks, docks, grids, cards, tiles),
//! so the settings look and read the same.

use crate::gfx::*;
use std::collections::HashMap;
use std::rc::Rc;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub type Id = usize;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    /// whatever the control it is in writes with
    Same,
    Accent,
    AccentSoft,
    AccentLight,
    Is(Col),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Stack,
    Dock,
    Grid,
    Uniform,
    Wrap,
    Border,
    Scroll,
    Text,
    Radio,
    Nav,
    Tile,
    Preset,
    Half,
    Check,
    Button,
    AccentButton,
    Link,
    Key,
    Slider,
    Combo,
    TextBox,
    Ellipse,
    /// a preset's moving picture; whoever owns the window draws it
    Picture,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Al {
    Fill,
    Near,
    Mid,
    Far,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Len {
    Auto,
    Star,
    Px(f64),
}

pub struct El {
    pub kind: Kind,
    pub kids: Vec<Id>,
    pub up: Id,
    pub text: String,
    pub tag: String,
    pub click: String,
    pub group: String,
    pub visible: bool,
    pub enabled: bool,
    pub on: bool,
    /// a slider's place, or which of a list is chosen (-1 for none)
    pub value: f64,
    pub items: Vec<String>,
    pub range: (f64, f64, f64),
    pub bg: Option<Paint>,
    pub edge: Option<Paint>,
    pub mark: u8, // a key's chip: 1 while it listens
    /// a preset's star: 0 for none, 1 when it could be a favourite, 2 when it is
    pub star: u8,
    fg: Paint,
    size: f64,
    face: u32,
    wrap: bool,
    m: [f64; 4],
    pad: [f64; 4],
    line: [f64; 4],
    round: f64,
    want: (Option<f64>, Option<f64>),
    min: (f64, f64),
    max: (f64, f64),
    al: (Al, Al),
    dock: u8,
    cell: (usize, usize),
    cols: Vec<Len>,
    rows: Vec<Len>,
    many: usize,
    side: bool,
    des: (f64, f64),
    pub r: (f64, f64, f64, f64),
    caret: (usize, usize), // a text box: where the caret is, and the other end of what is selected
    shift: f64,
    read_only: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ev {
    Click(Id),
    Check(Id),
    Star(Id),
    Slide(Id),
    Pick(Id),
    Text(Id),
}

pub struct Ui {
    pub els: Vec<El>,
    pub names: HashMap<String, Id>,
    pub accent: Col,
    pub scroll: f64,
    aim: f64,
    deep: f64,
    view: (f64, f64, f64, f64),
    hits: Vec<(Id, (f64, f64, f64, f64))>,
    pub mouse: (f64, f64),
    pub hover: Option<Id>,
    down: Option<Id>,
    grab: Option<f64>,
    pub focus: Option<Id>,
    keys: bool, // the focus came from the keyboard, so it is shown
    open: Option<(Id, f64)>,
    pub events: Vec<Ev>,
    pub dirty: bool,
}

const MAIN: Col = Col::hex(0xECECF1);
const DIM: Col = Col::hex(0x9A9AA6);
const INK: Col = Col::hex(0x101014);

fn nums(s: &str) -> [f64; 4] {
    let v: Vec<f64> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    match v[..] {
        [a] => [a; 4],
        [a, b] => [a, b, a, b],
        [a, b, c, d] => [a, b, c, d],
        _ => [0.0; 4],
    }
}
fn paint(s: &str) -> Option<Paint> {
    Some(match s {
        "Transparent" => return None,
        "White" => Paint::Is(Col::WHITE),
        _ if s.contains("AccentSoft") => Paint::AccentSoft,
        _ if s.contains("AccentLight") => Paint::AccentLight,
        _ if s.contains("Accent}") => Paint::Accent,
        _ if s.contains("TextMain") => Paint::Is(MAIN),
        _ if s.contains("TextDim") => Paint::Is(DIM),
        _ if s.contains("OptBg") => Paint::Is(Col::hex(0x202027)),
        _ if s.contains("OptBorder") => Paint::Is(Col::hex(0x30303A)),
        _ => {
            let h = s.strip_prefix('#')?;
            let v = u32::from_str_radix(h, 16).ok()?;
            Paint::Is(if h.len() == 8 { Col::hex(v & 0xFFFFFF).a((v >> 24) as f64 / 255.0) } else { Col::hex(v) })
        }
    })
}
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find(';') else { break };
        let e = &rest[i + 1..i + j];
        match e {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                if let Some(c) = e.strip_prefix("#x").and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
                    out.push(c)
                }
            }
        }
        rest = &rest[i + j + 1..];
    }
    out + rest
}
/// Makes text safe to put into markup.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn blank(kind: Kind) -> El {
    El {
        kind,
        kids: vec![],
        up: 0,
        text: String::new(),
        tag: String::new(),
        click: String::new(),
        group: String::new(),
        visible: true,
        enabled: true,
        on: false,
        value: if kind == Kind::Combo { -1.0 } else { 0.0 },
        items: vec![],
        range: (0.0, 10.0, 0.0),
        bg: None,
        edge: None,
        mark: 0,
        star: 0,
        fg: Paint::Same,
        size: 0.0,
        face: 0,
        wrap: false,
        m: [0.0; 4],
        pad: [0.0; 4],
        line: [0.0; 4],
        round: 0.0,
        want: (None, None),
        min: (0.0, 0.0),
        max: (1e9, 1e9),
        al: (Al::Fill, Al::Fill),
        dock: 0,
        cell: (0, 0),
        cols: vec![],
        rows: vec![],
        many: 1,
        side: false,
        des: (0.0, 0.0),
        r: (0.0, 0.0, 0.0, 0.0),
        caret: (0, 0),
        shift: 0.0,
        read_only: false,
    }
}

impl Ui {
    pub fn new(xaml: &str) -> Ui {
        let mut u = Ui {
            els: vec![blank(Kind::Grid)],
            names: HashMap::new(),
            accent: Col::hex(0x8B8CFF),
            scroll: 0.0,
            aim: 0.0,
            deep: 0.0,
            view: (0.0, 0.0, 0.0, 0.0),
            hits: vec![],
            mouse: (-1.0, -1.0),
            hover: None,
            down: None,
            grab: None,
            focus: None,
            keys: false,
            open: None,
            events: vec![],
            dirty: true,
        };
        u.add(0, xaml);
        u
    }

    /// Reads markup into `to` and gives back the first element made.
    pub fn add(&mut self, to: Id, xaml: &str) -> Id {
        let mut at = vec![(to, 14.0f64, 400u32, String::new())]; // element, inherited size and weight, tag name
        let mut first = 0;
        let mut rest = xaml;
        while let Some(i) = rest.find('<') {
            let end = {
                // (a '>' inside quotes doesn't end the tag)
                let mut q = false;
                rest[i..]
                    .char_indices()
                    .find(|(_, c)| {
                        if *c == '"' {
                            q = !q;
                        }
                        *c == '>' && !q
                    })
                    .map_or(rest.len(), |(j, _)| i + j)
            };
            let tag = &rest[i + 1..end];
            rest = rest.get(end + 1..).unwrap_or("");
            if tag.starts_with('/') {
                at.pop();
                continue;
            }
            let (tag, single) = tag.strip_suffix('/').map_or((tag, false), |t| (t, true));
            let (name, mut a) = tag.split_once(' ').unwrap_or((tag, ""));
            let mut at_v: Vec<(&str, String)> = vec![];
            while let Some((k, r)) = a.split_once("=\"") {
                let (v, r) = r.split_once('"').unwrap_or((r, ""));
                at_v.push((k.trim(), plain(v)));
                a = r;
            }
            let get = |k: &str| at_v.iter().find(|x| x.0 == k).map(|x| x.1.as_str());
            let (up, isize, iface, _) = at.last().unwrap().clone();
            match name {
                "Grid.ColumnDefinitions" | "Grid.RowDefinitions" => {
                    if !single {
                        at.push((up, isize, iface, name.into()));
                    }
                    continue;
                }
                "ColumnDefinition" | "RowDefinition" => {
                    let l = match get("Width").or(get("Height")).unwrap_or("*") {
                        "Auto" => Len::Auto,
                        "*" => Len::Star,
                        v => Len::Px(v.parse().unwrap_or(0.0)),
                    };
                    if name.starts_with('C') {
                        self.els[up].cols.push(l)
                    } else {
                        self.els[up].rows.push(l)
                    }
                    continue;
                }
                "ComboBoxItem" => {
                    self.els[up].items.push(get("Content").unwrap_or("").into());
                    continue;
                }
                _ => {}
            }
            let style = get("Style").unwrap_or("");
            let st = |s: &str| style.contains(&format!(" {s}}}"));
            let kind = match name {
                "StackPanel" => Kind::Stack,
                "DockPanel" => Kind::Dock,
                "Grid" => Kind::Grid,
                "UniformGrid" => Kind::Uniform,
                "WrapPanel" => Kind::Wrap,
                "Border" => Kind::Border,
                "ScrollViewer" => Kind::Scroll,
                "RadioButton" => {
                    if st("NavItem") {
                        Kind::Nav
                    } else if st("Tile") {
                        Kind::Tile
                    } else if st("PresetTile") {
                        Kind::Preset
                    } else if st("ModeHalf") {
                        Kind::Half
                    } else {
                        Kind::Radio
                    }
                }
                "CheckBox" => Kind::Check,
                "Button" => {
                    if st("AccentButton") {
                        Kind::AccentButton
                    } else if st("SmallLink") {
                        Kind::Link
                    } else if st("KeyChip") {
                        Kind::Key
                    } else {
                        Kind::Button
                    }
                }
                "Slider" => Kind::Slider,
                "ComboBox" => Kind::Combo,
                "TextBox" => Kind::TextBox,
                "Ellipse" => Kind::Ellipse,
                "Picture" => Kind::Picture,
                _ => Kind::Text,
            };
            let mut e = blank(kind);
            e.up = up;
            e.size = isize;
            e.face = iface;
            let dim = Paint::Is(DIM);
            let (mut inner, mut inner_face) = (isize, iface);
            match kind {
                Kind::Text => {
                    if self.els[up].kind != Kind::Check && !matches!(self.els[up].kind, Kind::Button | Kind::Nav | Kind::Half) {
                        e.size = 12.0;
                    }
                    for (s, fg, size, face, m) in [
                        ("PageTitle", Paint::Accent, 24.0, 600, [0.0, 0.0, 0.0, 4.0]),
                        ("PageSub", dim, 13.0, 400, [0.0, 0.0, 0.0, 18.0]),
                        ("CardTitle", Paint::AccentLight, 15.0, 600, [0.0, 0.0, 0.0, 4.0]),
                        ("Hint", dim, 12.0, 400, [0.0, 0.0, 0.0, 10.0]),
                        ("OptTitle", Paint::Is(MAIN), 14.0, 600, [0.0; 4]),
                        ("OptDesc", dim, 12.0, 400, [0.0, 2.0, 0.0, 0.0]),
                        ("Label", Paint::Is(MAIN), 13.0, 400, [0.0, 0.0, 0.0, 6.0]),
                        ("TileDesc", dim, 11.5, 400, [0.0, 3.0, 0.0, 0.0]),
                        ("GroupLabel", dim, 11.0, 600, [2.0, 8.0, 0.0, 8.0]),
                        ("NavGroup", Paint::Is(Col::hex(0x6C6C7A)), 11.0, 600, [14.0, 14.0, 0.0, 6.0]),
                    ] {
                        if st(s) {
                            (e.fg, e.size, e.face, e.m) = (fg, size, face, m);
                            e.wrap = matches!(s, "PageSub" | "Hint" | "OptTitle" | "OptDesc" | "TileDesc");
                        }
                    }
                }
                Kind::Border if st("Card") => {
                    e.bg = Some(Paint::Is(Col::hex(0x1A1A1F)));
                    e.edge = Some(Paint::Is(Col::hex(0x2A2A32)));
                    (e.line, e.round, e.pad, e.m) = ([1.0; 4], 14.0, [20.0; 4], [0.0, 0.0, 0.0, 14.0]);
                }
                Kind::Radio => (e.pad, e.m, inner) = ([14.0, 11.0, 14.0, 11.0], [0.0, 0.0, 0.0, 8.0], 14.0),
                Kind::Nav => (e.pad, e.m, inner) = ([14.0, 10.0, 14.0, 10.0], [0.0, 0.0, 0.0, 4.0], 14.0),
                Kind::Tile => (e.pad, e.m, e.min.1) = ([13.0, 11.0, 13.0, 11.0], [0.0, 0.0, 8.0, 8.0], 68.0),
                Kind::Preset => e.m = [0.0, 0.0, 12.0, 14.0],
                Kind::Half => (e.pad, inner, inner_face) = ([0.0, 7.0, 0.0, 7.0], 13.0, 600),
                Kind::Check => (e.m, inner) = ([0.0, 0.0, 0.0, 10.0], 14.0),
                Kind::Button | Kind::AccentButton => {
                    (e.pad, inner) = ([16.0, 8.0, 16.0, 8.0], 13.0);
                    if kind == Kind::AccentButton {
                        inner_face = 600;
                    }
                }
                Kind::Link => (e.pad, inner) = ([10.0, 6.0, 10.0, 6.0], 12.0),
                Kind::Key => (e.pad, inner, inner_face, e.min.0) = ([14.0, 7.0, 14.0, 7.0], 13.0, 600, 128.0),
                Kind::Slider => e.want.1 = Some(26.0),
                Kind::Combo => e.want.1 = Some(38.0),
                Kind::TextBox => {
                    (e.pad, e.size, e.line) = ([10.0, 7.0, 10.0, 7.0], 13.0, [1.0; 4]);
                    e.bg = Some(Paint::Is(Col::hex(0x202027)));
                    e.edge = Some(Paint::Is(Col::hex(0x30303A)));
                }
                _ => {}
            }
            for (k, v) in &at_v {
                let n = || v.parse::<f64>().unwrap_or(0.0);
                let al = || match v.as_str() {
                    "Left" | "Top" => Al::Near,
                    "Center" => Al::Mid,
                    "Right" | "Bottom" => Al::Far,
                    _ => Al::Fill,
                };
                match *k {
                    "x:Name" => {
                        self.names.insert(v.clone(), self.els.len());
                    }
                    "Margin" => e.m = nums(v),
                    "Padding" if kind != Kind::Link => e.pad = nums(v),
                    "Padding" => e.pad = [0.0; 4],
                    "Width" => e.want.0 = v.parse().ok(),
                    "Height" => e.want.1 = v.parse().ok(),
                    "MinWidth" => e.min.0 = n(),
                    "MinHeight" => e.min.1 = n(),
                    "MaxWidth" => e.max.0 = n(),
                    "HorizontalAlignment" => e.al.0 = al(),
                    "VerticalAlignment" => e.al.1 = al(),
                    "DockPanel.Dock" => {
                        e.dock = match v.as_str() {
                            "Top" => 1,
                            "Right" => 2,
                            "Bottom" => 3,
                            _ => 0,
                        }
                    }
                    "Grid.Column" => e.cell.0 = n() as usize,
                    "Grid.Row" => e.cell.1 = n() as usize,
                    "Columns" => e.many = n().max(1.0) as usize,
                    "Orientation" => e.side = v == "Horizontal",
                    "Visibility" => e.visible = v != "Collapsed",
                    "Text" => {
                        e.text = v.clone();
                        let n = e.text.chars().count();
                        e.caret = (n, n);
                    }
                    "Content" => e.text = v.clone(),
                    "Tag" => e.tag = v.clone(),
                    "Click" => e.click = v.clone(),
                    "GroupName" => e.group = v.clone(),
                    "IsChecked" => e.on = v == "True",
                    "IsReadOnly" => e.read_only = v == "True",
                    "FontSize" => {
                        e.size = n();
                        inner = n();
                    }
                    "FontWeight" => {
                        e.face = if v == "Normal" {
                            400
                        } else if v == "SemiBold" {
                            600
                        } else {
                            700
                        };
                        inner_face = e.face;
                    }
                    "FontFamily" => {
                        e.face = 1;
                        inner_face = 1;
                    }
                    "Foreground" => e.fg = paint(v).unwrap_or(Paint::Same),
                    "Background" | "Fill" => e.bg = paint(v),
                    "BorderBrush" => e.edge = paint(v),
                    "BorderThickness" => e.line = nums(v),
                    "CornerRadius" => e.round = nums(v)[0],
                    "Minimum" => e.range.0 = n(),
                    "Maximum" => e.range.1 = n(),
                    "TickFrequency" => e.range.2 = n(),
                    "Value" | "SelectedIndex" => e.value = n(),
                    "Wrap" => e.wrap = true,
                    _ => {}
                }
            }
            let id = self.els.len();
            if first == 0 {
                first = id;
            }
            let words = (!matches!(kind, Kind::Text | Kind::TextBox) && !e.text.is_empty()).then(|| std::mem::take(&mut e.text));
            self.els.push(e);
            self.els[up].kids.push(id);
            if let Some(t) = words {
                // a control's plain words become a piece of text inside it
                let mut c = blank(Kind::Text);
                (c.text, c.up, c.size, c.face, c.wrap) = (t, id, inner, inner_face, matches!(kind, Kind::Check | Kind::Radio));
                let k = self.els.len();
                self.els.push(c);
                self.els[id].kids.push(k);
            }
            if !single {
                at.push((id, inner, inner_face, name.into()));
            }
        }
        self.dirty = true;
        first
    }
    /// Takes everything out of an element.
    pub fn clear(&mut self, id: Id) {
        self.els[id].kids.clear();
        (self.hover, self.down) = (None, None);
        self.dirty = true;
    }

    pub fn id(&self, n: &str) -> Id {
        *self.names.get(n).unwrap_or_else(|| panic!("no control called {n}"))
    }
    pub fn name(&self, id: Id) -> &str {
        self.names.iter().find(|x| *x.1 == id).map_or("", |x| x.0.as_str())
    }
    pub fn on(&self, n: &str) -> bool {
        self.els[self.id(n)].on
    }
    pub fn value(&self, n: &str) -> f64 {
        self.els[self.id(n)].value
    }
    pub fn text(&self, n: &str) -> &str {
        &self.els[self.id(n)].text
    }
    pub fn show(&mut self, n: &str, on: bool) {
        let i = self.id(n);
        if self.els[i].visible != on {
            self.els[i].visible = on;
            self.dirty = true;
        }
    }
    pub fn write(&mut self, n: &str, t: &str) {
        let i = self.id(n);
        let e = &mut self.els[i];
        if e.text != t {
            e.text = t.into();
            let n = t.chars().count();
            e.caret = (n, n);
            self.dirty = true;
        }
    }
    pub fn set(&mut self, n: &str, v: f64) {
        let i = self.id(n);
        self.els[i].value = v;
        self.dirty = true;
    }
    /// Ticks a box, or picks a radio button (and lets go of the rest of its group).
    pub fn check(&mut self, id: Id, on: bool) {
        self.dirty = true;
        let e = &self.els[id];
        if e.kind != Kind::Check && on {
            let g = e.group.clone();
            for o in &mut self.els {
                if o.group == g && !matches!(o.kind, Kind::Check) {
                    o.on = false;
                }
            }
        }
        self.els[id].on = on;
    }
    /// Takes an element out of where it is and puts it into another as kid number `at`; gives back which one it was.
    pub fn move_to(&mut self, id: Id, to: Id, at: usize) -> usize {
        let from = self.els[id].up;
        let was = self.els[from].kids.iter().position(|k| *k == id).unwrap();
        self.els[from].kids.remove(was);
        let n = self.els[to].kids.len();
        self.els[to].kids.insert(at.min(n), id);
        self.els[id].up = to;
        self.dirty = true;
        was
    }
    pub fn to(&mut self, y: f64) {
        self.scroll = y;
        self.aim = y;
        self.dirty = true;
    }
    pub fn top(&mut self) {
        self.scroll = 0.0;
        self.aim = 0.0;
        self.dirty = true;
    }
    /// Every word in an element, its kids' and tags' too, for the search.
    pub fn harvest(&self, id: Id) -> String {
        let e = &self.els[id];
        let mut s = format!("{} {} ", e.text, if e.kind == Kind::Tile { &e.tag } else { "" });
        for i in &e.items {
            s += i;
            s.push(' ');
        }
        for k in &e.kids {
            s += &self.harvest(*k);
        }
        s.to_lowercase()
    }
    pub fn shade(&self, p: Paint, same: Col) -> Col {
        match p {
            Paint::Same => same,
            Paint::Is(c) => c,
            Paint::Accent => self.accent,
            Paint::AccentSoft => self.accent.a(0.149),
            Paint::AccentLight => self.accent.mix(Col::WHITE, 0.78),
        }
    }

    // ------------------------------------------------------------ layout

    fn fit(e: &El, w: f64, h: f64) -> (f64, f64) {
        (e.want.0.unwrap_or(w).max(e.min.0).min(e.max.0), e.want.1.unwrap_or(h).max(e.min.1).min(e.max.1))
    }
    fn measure(&mut self, g: &Gfx, id: Id, aw: f64, ah: f64) -> (f64, f64) {
        if !self.els[id].visible {
            self.els[id].des = (0.0, 0.0);
            return (0.0, 0.0);
        }
        let e = &self.els[id];
        let m = e.m;
        let p = [e.pad[0] + e.line[0], e.pad[1] + e.line[1], e.pad[2] + e.line[2], e.pad[3] + e.line[3]];
        let (iw, ih) = Self::fit(e, (aw - m[0] - m[2]).max(0.0), (ah - m[1] - m[3]).max(0.0));
        let (kind, kids) = (e.kind, e.kids.clone());
        let one =
            |u: &mut Self, w: f64| kids.iter().map(|k| u.measure(g, *k, w.max(0.0), 1e6)).fold((0.0f64, 0.0f64), |a, b| (a.0.max(b.0), a.1.max(b.1)));
        let (w, h) = match kind {
            Kind::Stack => {
                let (mut a, mut b) = (0.0, 0.0f64);
                let side = self.els[id].side;
                for k in &kids {
                    let d = if side { self.measure(g, *k, 1e6, ih) } else { self.measure(g, *k, iw, 1e6) };
                    if side {
                        a += d.0;
                        b = b.max(d.1)
                    } else {
                        a += d.1;
                        b = b.max(d.0)
                    }
                }
                if side {
                    (a, b)
                } else {
                    (b, a)
                }
            }
            Kind::Dock => {
                let (mut rw, mut rh, mut uw, mut uh, mut mw, mut mh) = (iw, ih, 0.0, 0.0, 0.0f64, 0.0f64);
                let n = kids.len();
                for (i, k) in kids.iter().enumerate() {
                    let d = self.measure(g, *k, rw, rh);
                    let dock = self.els[*k].dock;
                    if i + 1 == n {
                        mw = mw.max(uw + d.0);
                        mh = mh.max(uh + d.1);
                    } else if dock % 2 == 1 {
                        mw = mw.max(uw + d.0);
                        uh += d.1;
                        rh = (rh - d.1).max(0.0);
                    } else {
                        mh = mh.max(uh + d.1);
                        uw += d.0;
                        rw = (rw - d.0).max(0.0);
                    }
                }
                (mw.max(uw), mh.max(uh))
            }
            Kind::Grid => {
                let (cw, rh) = self.tracks(g, id, iw, ih);
                (cw.iter().sum(), rh.iter().sum())
            }
            Kind::Uniform => {
                let n = self.els[id].many;
                let mut c = (0.0f64, 0.0f64);
                let mut seen = 0usize;
                for k in &kids {
                    let d = self.measure(g, *k, iw / n as f64, 1e6);
                    c = (c.0.max(d.0), c.1.max(d.1));
                    if self.els[*k].visible {
                        seen += 1;
                    }
                }
                (if iw < 1e5 { iw } else { c.0 * n as f64 }, c.1 * seen.div_ceil(n) as f64)
            }
            Kind::Wrap => {
                let (mut x, mut y, mut row, mut most) = (0.0, 0.0, 0.0f64, 0.0f64);
                for k in &kids {
                    let d = self.measure(g, *k, iw, 1e6);
                    if x > 0.0 && x + d.0 > iw {
                        y += row;
                        x = 0.0;
                        row = 0.0;
                    }
                    x += d.0;
                    row = row.max(d.1);
                    most = most.max(x);
                }
                (most, y + row)
            }
            Kind::Border | Kind::Key => {
                let d = one(self, iw - p[0] - p[2]);
                (d.0 + p[0] + p[2], d.1 + p[1] + p[3] + if kind == Kind::Key { 4.0 } else { 0.0 })
            }
            Kind::Button | Kind::AccentButton | Kind::Link | Kind::Half => {
                let d = one(self, iw - p[0] - p[2]);
                (d.0 + p[0] + p[2], d.1 + p[1] + p[3])
            }
            Kind::Scroll => {
                one(self, iw - 12.0);
                (iw, 0.0)
            }
            Kind::Radio => {
                let d = one(self, iw - p[0] - p[2] - 32.0);
                (d.0 + p[0] + p[2] + 32.0, d.1.max(19.0) + p[1] + p[3] + 2.0)
            }
            Kind::Nav => {
                let d = one(self, iw - p[0] - p[2] - 26.0);
                (d.0 + p[0] + p[2] + 26.0, d.1.max(16.0) + p[1] + p[3])
            }
            Kind::Tile => {
                let d = one(self, iw - p[0] - p[2] - 16.0);
                (d.0 + p[0] + p[2] + 16.0, d.1 + p[1] + p[3] + 2.0)
            }
            Kind::Preset => {
                let d = one(self, iw - 4.0);
                (d.0 + 4.0, d.1 + 4.0)
            }
            Kind::Check => {
                let d = one(self, iw - 58.0);
                (d.0 + 58.0, d.1.max(24.0))
            }
            Kind::Text => {
                let e = &self.els[id];
                if e.text.is_empty() {
                    (0.0, 0.0)
                } else {
                    let l = g.label(&e.text, e.size, e.face, 0.0);
                    if e.wrap && l.w > iw && iw > 1.0 {
                        let l = g.label(&e.text, e.size, e.face, iw);
                        (l.w.min(iw), l.h)
                    } else {
                        (l.w, l.h)
                    }
                }
            }
            Kind::TextBox => (60.0, g.label("Ay", self.els[id].size, 400, 0.0).h + p[1] + p[3]),
            Kind::Combo => {
                let e = &self.els[id];
                (e.items.get(e.value as usize).map_or(0.0, |t| g.label(t, 13.0, 400, 0.0).w) + 50.0, 38.0)
            }
            Kind::Slider => (18.0, 26.0),
            Kind::Picture => (0.0, (iw * 9.0 / 16.0).round()),
            Kind::Ellipse => (0.0, 0.0),
        };
        let d = Self::fit(&self.els[id], w, h);
        let d = ((d.0 + m[0] + m[2]).max(0.0), (d.1 + m[1] + m[3]).max(0.0));
        self.els[id].des = d;
        d
    }
    /// The widths of a grid's columns and the heights of its rows.
    fn tracks(&mut self, g: &Gfx, id: Id, w: f64, h: f64) -> (Vec<f64>, Vec<f64>) {
        let e = &self.els[id];
        let one = vec![Len::Star];
        let cols = if e.cols.is_empty() { one.clone() } else { e.cols.clone() };
        let rows = if e.rows.is_empty() { one } else { e.rows.clone() };
        let kids = e.kids.clone();
        let mut cw: Vec<f64> = cols.iter().map(|c| if let Len::Px(v) = c { *v } else { 0.0 }).collect();
        for k in &kids {
            let c = self.els[*k].cell.0.min(cols.len() - 1);
            if cols[c] == Len::Auto {
                cw[c] = cw[c].max(self.measure(g, *k, 1e6, h).0);
            }
        }
        let stars = cols.iter().filter(|c| **c == Len::Star).count().max(1) as f64;
        let left = (w - cw.iter().sum::<f64>()).max(0.0);
        for (i, c) in cols.iter().enumerate() {
            if *c == Len::Star {
                if w < 1e5 {
                    cw[i] = left / stars;
                } else {
                    for k in &kids {
                        if self.els[*k].cell.0.min(cols.len() - 1) == i {
                            cw[i] = cw[i].max(self.measure(g, *k, 1e6, h).0);
                        }
                    }
                }
            }
        }
        let mut rh: Vec<f64> = rows.iter().map(|c| if let Len::Px(v) = c { *v } else { 0.0 }).collect();
        for auto in [true, false] {
            let rest = (h - rh.iter().sum::<f64>()).max(0.0);
            for k in &kids {
                let (c, r) = (self.els[*k].cell.0.min(cols.len() - 1), self.els[*k].cell.1.min(rows.len() - 1));
                if (rows[r] == Len::Auto) != auto {
                    continue;
                }
                let d = self.measure(g, *k, cw[c], if auto { 1e6 } else { rest });
                if !matches!(rows[r], Len::Px(_)) {
                    rh[r] = rh[r].max(d.1);
                }
            }
        }
        // on its own a starred column is only as wide as what is in it, but it always takes what it is given when it is placed
        (cw, rh)
    }
    fn place(&mut self, g: &Gfx, id: Id, x: f64, y: f64, w: f64, h: f64) {
        if !self.els[id].visible {
            self.els[id].r = (0.0, 0.0, 0.0, 0.0);
            return;
        }
        let e = &self.els[id];
        let m = e.m;
        let (sw, sh) = ((w - m[0] - m[2]).max(0.0), (h - m[1] - m[3]).max(0.0));
        let (dw, dh) = (e.des.0 - m[0] - m[2], e.des.1 - m[1] - m[3]);
        let axis = |al: Al, room: f64, des: f64, want: Option<f64>, max: f64, min: f64| {
            let s = if al == Al::Fill && want.is_none() { room.min(max).max(min) } else { want.unwrap_or(des.min(room)).max(min).min(max) };
            (
                match al {
                    Al::Near => 0.0,
                    Al::Far => room - s,
                    _ => (room - s) / 2.0,
                }
                .max(if al == Al::Far { -1e9 } else { 0.0 }),
                s,
            )
        };
        let (ox, cw) = axis(e.al.0, sw, dw, e.want.0, e.max.0, e.min.0);
        let (oy, ch) = axis(e.al.1, sh, dh, e.want.1, e.max.1, e.min.1);
        let (x, y) = (x + m[0] + ox, y + m[1] + oy);
        self.els[id].r = (x, y, cw, ch);
        let e = &self.els[id];
        let kids = e.kids.clone();
        let p = [e.pad[0] + e.line[0], e.pad[1] + e.line[1], e.pad[2] + e.line[2], e.pad[3] + e.line[3]];
        let kind = e.kind;
        let mid = |u: &mut Self, x: f64, y: f64, w: f64, h: f64| {
            for k in &kids {
                let d = u.els[*k].des;
                u.place(g, *k, x, y + (h - d.1) / 2.0, w, d.1);
            }
        };
        match kind {
            Kind::Stack => {
                let side = self.els[id].side;
                let mut a = 0.0;
                for k in &kids {
                    let d = self.els[*k].des;
                    if side {
                        self.place(g, *k, x + a, y, d.0, ch);
                        a += d.0;
                    } else {
                        self.place(g, *k, x, y + a, cw, d.1);
                        a += d.1;
                    }
                }
            }
            Kind::Dock => {
                let (mut l, mut t, mut r, mut b) = (x, y, x + cw, y + ch);
                let n = kids.len();
                for (i, k) in kids.iter().enumerate() {
                    let d = self.els[*k].des;
                    let dock = self.els[*k].dock;
                    if i + 1 == n {
                        self.place(g, *k, l, t, (r - l).max(0.0), (b - t).max(0.0));
                        break;
                    }
                    match dock {
                        1 => {
                            self.place(g, *k, l, t, r - l, d.1);
                            t += d.1;
                        }
                        2 => {
                            self.place(g, *k, r - d.0, t, d.0, b - t);
                            r -= d.0;
                        }
                        3 => {
                            self.place(g, *k, l, b - d.1, r - l, d.1);
                            b -= d.1;
                        }
                        _ => {
                            self.place(g, *k, l, t, d.0, b - t);
                            l += d.0;
                        }
                    }
                }
            }
            Kind::Grid => {
                let (cs, mut rs) = self.tracks(g, id, cw, ch);
                let e = &self.els[id];
                if e.rows.is_empty() {
                    rs = vec![ch];
                } else {
                    let used: f64 = rs.iter().zip(&e.rows).filter(|q| *q.1 != Len::Star).map(|q| *q.0).sum();
                    let n = e.rows.iter().filter(|q| **q == Len::Star).count().max(1) as f64;
                    for (r, l) in rs.iter_mut().zip(&e.rows) {
                        if *l == Len::Star {
                            *r = ((ch - used) / n).max(0.0);
                        }
                    }
                }
                for k in &kids {
                    let (c, r) = (self.els[*k].cell.0.min(cs.len() - 1), self.els[*k].cell.1.min(rs.len() - 1));
                    self.place(g, *k, x + cs[..c].iter().sum::<f64>(), y + rs[..r].iter().sum::<f64>(), cs[c], rs[r]);
                }
            }
            Kind::Uniform => {
                let n = self.els[id].many;
                let seen: Vec<Id> = kids.iter().cloned().filter(|k| self.els[*k].visible).collect();
                let rh = seen.iter().map(|k| self.els[*k].des.1).fold(0.0, f64::max);
                for (i, k) in seen.iter().enumerate() {
                    self.place(g, *k, x + (i % n) as f64 * cw / n as f64, y + (i / n) as f64 * rh, cw / n as f64, rh);
                }
            }
            Kind::Wrap => {
                let (mut a, mut b, mut row) = (0.0, 0.0, 0.0f64);
                for k in &kids {
                    let d = self.els[*k].des;
                    if a > 0.0 && a + d.0 > cw {
                        b += row;
                        a = 0.0;
                        row = 0.0;
                    }
                    self.place(g, *k, x + a, y + b, d.0, d.1);
                    a += d.0;
                    row = row.max(d.1);
                }
            }
            Kind::Border => {
                for k in &kids {
                    self.place(g, *k, x + p[0], y + p[1], cw - p[0] - p[2], ch - p[1] - p[3]);
                }
            }
            Kind::Preset => {
                for k in &kids {
                    self.place(g, *k, x + 2.0, y + 2.0, cw - 4.0, ch - 4.0);
                }
            }
            Kind::Scroll => {
                self.view = (x, y, cw, ch);
                let d = kids.first().map_or(0.0, |k| self.els[*k].des.1);
                self.deep = (d - ch).max(0.0);
                self.aim = self.aim.clamp(0.0, self.deep);
                self.scroll = self.scroll.clamp(0.0, self.deep);
                for k in &kids {
                    self.place(g, *k, x, y - self.scroll, cw - 12.0, d.max(ch));
                }
            }
            Kind::Radio => {
                let s = kids.first().map_or(0.0, |k| self.els[*k].des.1);
                mid(self, x + p[0] + 31.0, y + 1.0 + p[1], cw - p[0] - p[2] - 32.0, (ch - 2.0 - p[1] - p[3]).max(s));
            }
            Kind::Nav => mid(self, x + p[0] + 26.0, y, cw - p[0] - p[2] - 26.0, ch),
            Kind::Tile => mid(self, x + p[0] + 1.0, y, cw - p[0] - p[2] - 16.0, ch),
            Kind::Check => mid(self, x, y, cw - 58.0, ch),
            Kind::Button | Kind::AccentButton | Kind::Link | Kind::Half | Kind::Key => {
                for k in &kids {
                    let d = self.els[*k].des;
                    self.place(g, *k, x + (cw - d.0) / 2.0, y + (ch - d.1) / 2.0 - if kind == Kind::Key { 1.0 } else { 0.0 }, d.0, d.1);
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ drawing

    /// Lays everything out if something changed. True while something is still moving.
    pub fn arrange(&mut self, g: &Gfx, w: f64, h: f64, dt: f64) -> bool {
        let d = self.aim - self.scroll;
        let moving = d.abs() > 0.3;
        if moving {
            self.scroll += d * (1.0 - (-dt * 20.0).exp());
            self.dirty = true;
        } else if d != 0.0 {
            self.scroll = self.aim;
            self.dirty = true;
        }
        if self.dirty || self.els[0].want != (Some(w), Some(h)) {
            self.dirty = false;
            self.els[0].want = (Some(w), Some(h));
            self.measure(g, 0, w, h);
            self.place(g, 0, 0.0, 0.0, w, h);
            self.hits.clear();
            let all = (0.0, 0.0, w, h);
            self.find(0, all);
            self.point();
        }
        moving
    }
    fn find(&mut self, id: Id, clip: (f64, f64, f64, f64)) {
        let e = &self.els[id];
        if !e.visible {
            return;
        }
        if !matches!(
            e.kind,
            Kind::Stack | Kind::Dock | Kind::Grid | Kind::Uniform | Kind::Wrap | Kind::Scroll | Kind::Text | Kind::Ellipse | Kind::Picture
        ) && (e.kind != Kind::Border || !e.click.is_empty())
            && e.enabled
        {
            let (x, y) = (e.r.0.max(clip.0), e.r.1.max(clip.1));
            let (r, b) = ((e.r.0 + e.r.2).min(clip.0 + clip.2), (e.r.1 + e.r.3).min(clip.1 + clip.3));
            if r > x && b > y {
                self.hits.push((id, (x, y, r - x, b - y)));
            }
        }
        let clip = if e.kind == Kind::Scroll { e.r } else { clip };
        for k in e.kids.clone() {
            self.find(k, clip);
        }
    }
    /// Draws it all. `pics` draws a moving picture into its place.
    pub fn draw(&mut self, cv: &mut Cv, pics: &mut dyn FnMut(&mut Cv, Id, (f64, f64, f64, f64)), blink: bool) {
        self.paint(cv, 0, MAIN, pics, blink);
        let v = self.view;
        if self.deep > 1.0 {
            let k = v.3 / (v.3 + self.deep);
            let hot = self.grab.is_some();
            cv.rrect(
                v.0 + v.2 - 9.0,
                v.1 + v.3 * (1.0 - k) * self.scroll / self.deep,
                6.0,
                v.3 * k,
                3.0,
                if hot {
                    self.accent
                } else {
                    Col::hex(if self.mouse.0 > v.0 + v.2 - 12.0 && self.mouse.0 < v.0 + v.2 { 0x5A5A6C } else { 0x3A3A46 })
                },
            );
        }
        if let Some((id, _)) = self.open {
            let (x, y, w, h, n) = self.list(cv.g, id);
            cv.rrect(x, y, w, h, 8.0, Col::hex(0x202027));
            cv.rring(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 8.0, 1.0, Col::hex(0x3A3A46));
            cv.clip(x + 2.0, y + 5.0, w - 4.0, h - 10.0);
            let e = &self.els[id];
            let s = self.open.unwrap().1;
            for (i, t) in e.items.iter().enumerate() {
                let iy = y + 5.0 + i as f64 * ROW - s;
                if iy + ROW < y || iy > y + h {
                    continue;
                }
                let hot = self.over_item(cv.g) == Some(i);
                if hot {
                    cv.rrect(x + 5.0, iy, w - 10.0, ROW, 6.0, Col::hex(0x2E2E3A));
                }
                if i == e.value as usize && e.value >= 0.0 {
                    cv.rrect(x + 5.0, iy, w - 10.0, ROW, 6.0, self.accent.a(0.149));
                }
                let l = cv.g.label(t, 13.0, 400, 0.0);
                cv.label(&l, x + 17.0, iy + (ROW - l.h) / 2.0, MAIN);
            }
            cv.unclip();
            if n > h - 10.0 {
                let k = (h - 10.0) / n;
                cv.rrect(x + w - 9.0, y + 5.0 + (h - 10.0) * s / n, 5.0, (h - 10.0) * k, 2.5, Col::hex(0x4A4A58));
            }
        }
    }
    fn paint(&self, cv: &mut Cv, id: Id, fg: Col, pics: &mut dyn FnMut(&mut Cv, Id, (f64, f64, f64, f64)), blink: bool) {
        let e = &self.els[id];
        if !e.visible {
            return;
        }
        let (x, y, w, h) = e.r;
        let v = self.view;
        let inner = self.up_scroll(id);
        if inner && (y > v.1 + v.3 || y + h < v.1) && e.kind != Kind::Uniform {
            return;
        }
        let hot = self.hover == Some(id) && self.open.is_none();
        let acc = self.accent;
        let soft = acc.a(0.149);
        let mut fg = self.shade(e.fg, fg);
        let dull = !e.enabled;
        if dull {
            cv.fade(if e.kind == Kind::Link { 0.35 } else { 0.45 });
        }
        let card = |cv: &Cv, bg: Col, edge: Col, r: f64, t: f64| {
            cv.rrect(x, y, w, h, r, bg);
            if t > 0.0 {
                cv.rring(x + t / 2.0, y + t / 2.0, w - t, h - t, r - t / 2.0, t, edge);
            }
        };
        let edge = if e.on { acc } else { Col::hex(if hot { 0x4A4A5A } else { 0x30303A }) };
        match e.kind {
            Kind::Border => {
                if let Some(b) = e.bg {
                    if e.round > 0.0 {
                        cv.rrect(x, y, w, h, e.round, self.shade(b, fg));
                    } else {
                        cv.rect(x, y, w, h, self.shade(b, fg));
                    }
                }
                if let Some(b) = e.edge {
                    let c = self.shade(b, fg);
                    let t = e.line;
                    if t[0] > 0.0 {
                        cv.rring(x + t[0] / 2.0, y + t[0] / 2.0, w - t[0], h - t[0], (e.round - t[0] / 2.0).max(0.0), t[0], c);
                    } else if t[1] > 0.0 {
                        cv.rect(x, y, w, t[1], c);
                    }
                }
            }
            Kind::Text => {
                if !e.text.is_empty() {
                    let l0 = cv.g.label(&e.text, e.size, e.face, 0.0);
                    let l: Rc<Label> = if e.wrap && l0.w > w + 0.5 && w > 1.0 { cv.g.label(&e.text, e.size, e.face, w) } else { l0 };
                    let b = self.els[e.up].r;
                    let room = (x + w).min(b.0 + b.2) - x;
                    if !e.wrap && l.w > room + 1.0 {
                        cv.clip(x, y - 2.0, room.max(0.0), l.h + 4.0);
                        cv.label(&l, x, y, fg);
                        cv.unclip();
                    } else {
                        cv.label(&l, x, y, fg);
                    }
                }
            }
            Kind::Ellipse => cv.dot(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, self.shade(e.bg.unwrap_or(Paint::Accent), fg)),
            Kind::Radio => {
                card(cv, Col::hex(0x202027), edge, 10.0, 1.0);
                if e.on {
                    cv.rrect(x, y, w, h, 10.0, soft);
                }
                let (cx, cy) = (x + 24.0, y + 22.0);
                cv.ring(cx, cy, 8.2, 8.2, 1.6, if e.on { acc } else { Col::hex(0x6A6A78) });
                if e.on {
                    cv.dot(cx, cy, 4.0, 4.0, acc);
                }
                fg = MAIN;
            }
            Kind::Tile => {
                card(cv, Col::hex(0x202027), edge, 10.0, 1.0);
                if e.on {
                    cv.rrect(x, y, w, h, 10.0, soft);
                    cv.dot(x + w - 18.5, y + 18.5, 4.5, 4.5, acc);
                }
                fg = MAIN;
            }
            Kind::Preset => card(cv, Col::hex(0x1A1A1F), if e.on { acc } else { Col::hex(if hot { 0x5A5A6C } else { 0x2A2A32 }) }, 13.0, 2.0),
            Kind::Nav => {
                if e.on || hot {
                    cv.rrect(x, y, w, h, 8.0, Col::hex(if e.on { 0x25252E } else { 0x1C1C22 }));
                }
                if e.on {
                    cv.rrect(x, y + 6.0, 3.0, h - 12.0, 1.5, acc);
                }
                let l = cv.g.label(&e.tag, 16.0, 1, 0.0);
                cv.label(&l, x + 14.0, y + (h - l.h) / 2.0, if e.on { acc } else { Col::hex(0x7C7C8A) });
                fg = if e.on { Col::WHITE } else { Col::hex(0xB4B4C0) };
            }
            Kind::Half => {
                if e.on {
                    cv.rrect(x, y, w, h, 7.0, acc);
                }
                fg = if e.on {
                    INK
                } else if hot {
                    Col::WHITE
                } else {
                    DIM
                };
            }
            Kind::Check => {
                let (tx, ty) = (x + w - 42.0, y + (h - 24.0) / 2.0);
                cv.rrect(tx, ty, 42.0, 24.0, 12.0, if e.on { acc } else { Col::hex(0x2C2C36) });
                cv.rring(tx + 0.5, ty + 0.5, 41.0, 23.0, 11.5, 1.0, if e.on { acc } else { Col::hex(if hot { 0x6A6A7C } else { 0x4A4A58 }) });
                cv.dot(if e.on { tx + 30.0 } else { tx + 12.0 }, ty + 12.0, 8.0, 8.0, if e.on { INK } else { Col::hex(0x9A9AA8) });
                fg = MAIN;
            }
            Kind::Button => {
                cv.rrect(x, y, w, h, 8.0, Col::hex(if hot { 0x363642 } else { 0x2A2A33 }));
                fg = MAIN;
            }
            Kind::AccentButton => {
                cv.rrect(x, y, w, h, 8.0, acc.a(if hot { 0.88 } else { 1.0 }));
                fg = INK;
            }
            Kind::Link => {
                if hot {
                    cv.rrect(x, y, w, h, 6.0, Col::hex(0x26262E));
                }
                fg = if hot { Col::WHITE } else { DIM };
            }
            Kind::Key => {
                let c = if e.mark == 1 { acc } else { Col::hex(if hot { 0x5A5A6C } else { 0x3A3A46 }) };
                cv.rrect(x, y, w, h, 8.0, c);
                cv.rrect(x + 1.0, y + 1.0, w - 2.0, h - 4.0, 7.0, Col::hex(0x202027));
                if e.mark == 1 {
                    cv.rrect(x + 1.0, y + 1.0, w - 2.0, h - 4.0, 7.0, soft);
                }
                fg = if e.mark == 2 { DIM } else { MAIN };
            }
            Kind::Slider => {
                let u = ((e.value - e.range.0) / (e.range.1 - e.range.0)).clamp(0.0, 1.0);
                let (cy, kx) = (y + h / 2.0, x + 9.0 + (w - 18.0) * u);
                cv.rrect(x, cy - 2.0, w, 4.0, 2.0, Col::hex(0x33333D));
                cv.rrect(x, cy - 2.0, kx - x, 4.0, 2.0, acc);
                cv.dot(kx, cy, 9.0, 9.0, acc);
                cv.dot(kx, cy, 6.0, 6.0, Col::WHITE);
            }
            Kind::Combo => {
                card(cv, Col::hex(0x202027), Col::hex(if hot || self.open.is_some_and(|o| o.0 == id) { 0x4A4A5A } else { 0x30303A }), 8.0, 1.0);
                let (ax, ay) = (x + w - 25.0, y + h / 2.0 - 2.5);
                for s in [0.0, 10.0] {
                    cv.line((ax + s, ay), (ax + 5.0, ay + 5.0), 1.8, DIM);
                }
                if let Some(t) = e.items.get(e.value as usize) {
                    let l = cv.g.label(t, 13.0, 400, 0.0);
                    cv.clip(x, y, w - 32.0, h);
                    cv.label(&l, x + 14.0, y + (h - l.h) / 2.0, MAIN);
                    cv.unclip();
                }
            }
            Kind::TextBox => {
                if let Some(b) = e.bg {
                    cv.rect(x, y, w, h, self.shade(b, fg));
                }
                let on = self.focus == Some(id);
                if e.line[0] > 0.0 {
                    cv.rring(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 0.0, 1.0, if on { Col::hex(0x569DE5) } else { Col::hex(0x30303A) });
                }
                let (px, py) = (x + e.pad[0] + e.line[0], y + e.pad[1] + e.line[1]);
                cv.clip(px - 1.0, y, w - e.pad[0] - e.pad[2] + 2.0, h);
                let at = |n: usize| cv.g.label(&e.text.chars().take(n).collect::<String>(), e.size, 400, 0.0).w * (n > 0) as u8 as f64;
                let l = cv.g.label(if e.text.is_empty() { " " } else { &e.text }, e.size, 400, 0.0);
                if on && e.caret.0 != e.caret.1 {
                    let (a, b) = (at(e.caret.0.min(e.caret.1)), at(e.caret.0.max(e.caret.1)));
                    cv.rect(px + a - e.shift, py, b - a, l.h, acc.a(0.4));
                }
                cv.label(&l, px - e.shift, py, MAIN);
                if on && blink {
                    cv.rect(px + at(e.caret.0) - e.shift, py, 1.2, l.h, Col::WHITE);
                }
                cv.unclip();
            }
            Kind::Picture => pics(cv, id, e.r),
            _ => {}
        }
        if self.keys && self.focus == Some(id) && e.kind != Kind::TextBox {
            cv.rring(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 11.0, 1.5, Col::WHITE.a(0.55));
        }
        if e.kind == Kind::Scroll {
            cv.clip(x, y, w, h);
        }
        for k in &e.kids {
            self.paint(cv, *k, fg, pics, blink);
        }
        if e.star > 0 {
            let c = Self::star(e);
            let near = self.hover == Some(id) && (self.mouse.0 - c.0).hypot(self.mouse.1 - c.1) < 17.0;
            let on = e.star == 2;
            if e.kind == Kind::Preset {
                cv.dot(c.0, c.1, 13.0, 13.0, Col::hex(0x101014).a(if near { 0.85 } else { 0.55 }));
            }
            let r = if near { 8.6 } else { 7.6 };
            let p = (0..10)
                .map(|i| {
                    let (a, r) = (i as f64 * std::f64::consts::PI / 5.0, if i % 2 == 0 { r } else { r * 0.44 });
                    (c.0 + a.sin() * r, c.1 - a.cos() * r)
                })
                .collect();
            if let Some(s) = cv.g.outline_of(&[p], true) {
                let c = if on {
                    Col::hex(0xFFC83D)
                } else {
                    Col::WHITE.a(if near {
                        0.95
                    } else if hot {
                        0.7
                    } else {
                        0.35
                    })
                };
                if on {
                    cv.shape(&s, c);
                }
                cv.stroke(&s, 1.3, c);
            }
        }
        if e.kind == Kind::Scroll {
            cv.unclip();
        }
        if e.kind == Kind::Preset && e.on {
            cv.dot(x + w - 21.0, y + 21.0, 11.0, 11.0, acc);
            cv.line((x + w - 26.0, y + 21.5), (x + w - 22.5, y + 25.0), 1.8, INK);
            cv.line((x + w - 22.5, y + 25.0), (x + w - 16.0, y + 17.0), 1.8, INK);
        }
        if dull {
            cv.unfade();
        }
    }
    fn up_scroll(&self, mut id: Id) -> bool {
        while id != 0 {
            id = self.els[id].up;
            if self.els[id].kind == Kind::Scroll {
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------ mouse and keys

    /// A drop-down's list: its place, and how tall all of it is.
    fn list(&self, g: &Gfx, id: Id) -> (f64, f64, f64, f64, f64) {
        let e = &self.els[id];
        let all = e.items.len() as f64 * ROW;
        let h = (all + 10.0).min(300.0);
        let w = e.items.iter().map(|t| g.label(t, 13.0, 400, 0.0).w + 40.0).fold(e.r.2, f64::max);
        let (ww, wh) = (self.els[0].r.2, self.els[0].r.3);
        let below = e.r.1 + e.r.3 + 4.0;
        (e.r.0.min(ww - w - 6.0), if below + h > wh { (e.r.1 - h - 4.0).max(4.0) } else { below }, w, h, all)
    }
    fn over_item(&self, g: &Gfx) -> Option<usize> {
        let (id, s) = self.open?;
        let (x, y, w, h, _) = self.list(g, id);
        let m = self.mouse;
        if m.0 < x || m.0 > x + w || m.1 < y + 5.0 || m.1 > y + h - 5.0 {
            return None;
        }
        let i = ((m.1 - y - 5.0 + s) / ROW) as usize;
        (i < self.els[id].items.len()).then_some(i)
    }
    fn point(&mut self) {
        let m = self.mouse;
        self.hover = self.hits.iter().rev().find(|h| m.0 >= h.1 .0 && m.0 < h.1 .0 + h.1 .2 && m.1 >= h.1 .1 && m.1 < h.1 .1 + h.1 .3).map(|h| h.0);
    }
    pub fn moved(&mut self, x: f64, y: f64) {
        self.mouse = (x, y);
        if let Some(a) = self.grab {
            let v = self.view;
            let k = v.3 / (v.3 + self.deep);
            self.aim = ((y - v.1 - a) / (v.3 * (1.0 - k)) * self.deep).clamp(0.0, self.deep);
            self.scroll = self.aim;
            self.dirty = true;
            return;
        }
        match self.down {
            Some(id) if self.els[id].kind == Kind::Slider => self.slide(id),
            Some(_) => {}
            None => self.point(),
        }
    }
    fn slide(&mut self, id: Id) {
        let (r, m) = (self.els[id].r, self.mouse.0);
        let e = &mut self.els[id];
        let u = ((m - r.0 - 9.0) / (r.2 - 18.0)).clamp(0.0, 1.0);
        let mut v = e.range.0 + (e.range.1 - e.range.0) * u;
        if e.range.2 >= 1.0 {
            v = (v / e.range.2).round() * e.range.2;
        }
        if v != e.value {
            e.value = v;
            self.events.push(Ev::Slide(id));
        }
    }
    pub fn press(&mut self, g: &Gfx) {
        self.keys = false;
        if let Some((id, _)) = self.open {
            if let Some(i) = self.over_item(g) {
                if self.els[id].value != i as f64 {
                    self.els[id].value = i as f64;
                    self.dirty = true;
                    self.events.push(Ev::Pick(id));
                }
            }
            self.open = None;
            return;
        }
        let v = self.view;
        let m = self.mouse;
        if self.deep > 1.0 && m.0 >= v.0 + v.2 - 12.0 && m.0 < v.0 + v.2 && m.1 >= v.1 && m.1 < v.1 + v.3 {
            let k = v.3 / (v.3 + self.deep);
            let t = v.1 + v.3 * (1.0 - k) * self.scroll / self.deep;
            self.grab = Some(if m.1 >= t && m.1 < t + v.3 * k { m.1 - t + v.1 - v.1 } else { v.3 * k / 2.0 });
            self.moved(m.0, m.1);
            return;
        }
        self.point();
        self.focus = self.hover;
        self.down = self.hover;
        let Some(id) = self.hover else { return };
        match self.els[id].kind {
            Kind::Slider => self.slide(id),
            Kind::Combo => self.drop_open(id),
            Kind::TextBox => {
                let e = &self.els[id];
                let x = m.0 - e.r.0 - e.pad[0] - e.line[0] + e.shift;
                let n = e.text.chars().count();
                let i = (0..=n)
                    .min_by(|a, b| {
                        let w = |k: &usize| {
                            ((if *k == 0 { 0.0 } else { g.label(&e.text.chars().take(*k).collect::<String>(), e.size, 400, 0.0).w }) - x).abs()
                        };
                        w(a).total_cmp(&w(b))
                    })
                    .unwrap_or(0);
                self.els[id].caret = (i, i);
            }
            _ => {}
        }
    }
    fn drop_open(&mut self, id: Id) {
        let e = &self.els[id];
        let all = e.items.len() as f64 * ROW;
        self.open = Some((id, (e.value * ROW - 120.0).clamp(0.0, (all - 290.0).max(0.0))));
    }
    pub fn release(&mut self) {
        self.grab = None;
        if let Some(id) = self.down.take() {
            self.point();
            if self.hover == Some(id) {
                self.act(id);
            }
        }
    }
    /// Where a preset's star is.
    fn star(e: &El) -> (f64, f64) {
        let (x, y, w, h) = e.r;
        if e.kind == Kind::Preset {
            (x + 21.0, y + 21.0)
        } else {
            (x + w - 18.5, y + h - 19.0)
        }
    }
    fn on_star(&self, id: Id) -> bool {
        let e = &self.els[id];
        let c = Self::star(e);
        !self.keys && e.star > 0 && (self.mouse.0 - c.0).hypot(self.mouse.1 - c.1) < 17.0
    }
    fn act(&mut self, id: Id) {
        match self.els[id].kind {
            Kind::Check => {
                let on = !self.els[id].on;
                self.check(id, on);
                self.events.push(Ev::Check(id));
            }
            Kind::Tile | Kind::Preset if self.on_star(id) => self.events.push(Ev::Star(id)),
            Kind::Radio | Kind::Nav | Kind::Tile | Kind::Preset | Kind::Half => {
                self.check(id, true);
                self.events.push(Ev::Check(id));
            }
            Kind::Button | Kind::AccentButton | Kind::Link | Kind::Key | Kind::Border => self.events.push(Ev::Click(id)),
            _ => {}
        }
    }
    pub fn wheel(&mut self, d: f64) {
        if let Some((id, s)) = &mut self.open {
            let all = self.els[*id].items.len() as f64 * ROW;
            *s = (*s - d * 66.0).clamp(0.0, (all - 290.0).max(0.0));
            return;
        }
        self.aim = (self.aim - d * 96.0).clamp(0.0, self.deep);
    }
    pub fn focus_text(&mut self, n: &str) {
        let id = self.id(n);
        self.focus = Some(id);
        let n = self.els[id].text.chars().count();
        self.els[id].caret = (n, 0);
    }
    pub fn typed(&mut self, c: char) {
        if let Some(id) = self.focus.filter(|i| self.els[*i].kind == Kind::TextBox && !self.els[*i].read_only) {
            if !c.is_control() {
                self.insert(id, &c.to_string());
            }
        }
    }
    fn insert(&mut self, id: Id, t: &str) {
        let e = &mut self.els[id];
        let (a, b) = (e.caret.0.min(e.caret.1), e.caret.0.max(e.caret.1));
        let c: Vec<char> = e.text.chars().collect();
        e.text = c[..a].iter().chain(&t.chars().filter(|c| !c.is_control()).collect::<Vec<_>>()).chain(&c[b..]).collect();
        let n = a + t.chars().filter(|c| !c.is_control()).count();
        e.caret = (n, n);
        self.dirty = true;
        self.events.push(Ev::Text(id));
    }
    /// A key; false when it means nothing here.
    pub fn key(&mut self, g: &Gfx, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if let Some((id, _)) = self.open {
            match k {
                VK_ESCAPE | VK_RETURN => self.open = None,
                VK_UP | VK_DOWN => self.step(id, if k == VK_UP { -1.0 } else { 1.0 }),
                _ => {}
            }
            return true;
        }
        if k == VK_TAB {
            let o: Vec<Id> = self.hits.iter().map(|h| h.0).collect();
            if o.is_empty() {
                return true;
            }
            let i = self.focus.and_then(|f| o.iter().position(|x| *x == f));
            let n = o.len();
            let i = match i {
                None => 0,
                Some(i) => {
                    if shift {
                        (i + n - 1) % n
                    } else {
                        (i + 1) % n
                    }
                }
            };
            self.focus = Some(o[i]);
            self.keys = true;
            let (r, v) = (self.els[o[i]].r, self.view);
            if self.up_scroll(o[i]) && (r.1 < v.1 || r.1 + r.3 > v.1 + v.3) {
                self.aim = (self.scroll + r.1 - v.1 - v.3 / 3.0).clamp(0.0, self.deep);
            }
            return true;
        }
        let Some(id) = self.focus else { return self.page(k) };
        match self.els[id].kind {
            Kind::TextBox => {
                let ro = self.els[id].read_only;
                let e = &mut self.els[id];
                let n = e.text.chars().count();
                let sel = e.caret.0 != e.caret.1;
                let (a, b) = (e.caret.0.min(e.caret.1), e.caret.0.max(e.caret.1));
                let part: String = e.text.chars().skip(a).take(b - a).collect();
                let go = |e: &mut El, to: usize| {
                    e.caret.0 = to;
                    if !shift {
                        e.caret.1 = to;
                    }
                };
                match k {
                    VK_LEFT => {
                        let t = if sel && !shift { a } else { e.caret.0.saturating_sub(1) };
                        go(e, t)
                    }
                    VK_RIGHT => {
                        let t = if sel && !shift { b } else { (e.caret.0 + 1).min(n) };
                        go(e, t)
                    }
                    VK_HOME => go(e, 0),
                    VK_END => go(e, n),
                    VK_BACK if !ro => {
                        if !sel && e.caret.0 > 0 {
                            e.caret.1 = e.caret.0 - 1;
                        }
                        if sel || n > 0 {
                            self.insert(id, "");
                        }
                    }
                    VK_DELETE if !ro => {
                        if !sel && e.caret.0 < n {
                            e.caret.1 = e.caret.0 + 1;
                        }
                        self.insert(id, "");
                    }
                    VK_A if ctrl => e.caret = (n, 0),
                    VK_C if ctrl => crate::win::copy(&part),
                    VK_X if ctrl && !ro => {
                        crate::win::copy(&part);
                        self.insert(id, "");
                    }
                    VK_V if ctrl && !ro => {
                        let t = crate::win::paste();
                        self.insert(id, t.trim());
                    }
                    VK_ESCAPE | VK_RETURN => return false,
                    _ => {}
                }
                let e = &mut self.els[id];
                let w = e.r.2 - e.pad[0] - e.pad[2] - 4.0;
                let at = if e.caret.0 == 0 { 0.0 } else { g.label(&e.text.chars().take(e.caret.0).collect::<String>(), e.size, 400, 0.0).w };
                e.shift = e.shift.clamp((at - w).max(0.0), at);
                true
            }
            Kind::Slider if matches!(k, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) => {
                let e = &mut self.els[id];
                let s = if e.range.2 >= 1.0 { e.range.2 } else { (e.range.1 - e.range.0) / 50.0 };
                e.value = (e.value + if matches!(k, VK_LEFT | VK_DOWN) { -s } else { s }).clamp(e.range.0, e.range.1);
                self.events.push(Ev::Slide(id));
                true
            }
            Kind::Combo if matches!(k, VK_UP | VK_DOWN) => {
                self.step(id, if k == VK_UP { -1.0 } else { 1.0 });
                true
            }
            Kind::Combo if matches!(k, VK_SPACE | VK_RETURN) => {
                self.drop_open(id);
                true
            }
            _ if self.keys && matches!(k, VK_SPACE | VK_RETURN) => {
                self.act(id);
                true
            }
            _ => self.page(k),
        }
    }
    fn page(&mut self, k: VIRTUAL_KEY) -> bool {
        let h = self.view.3 * 0.85;
        self.aim = (match k {
            VK_NEXT => self.aim + h,
            VK_PRIOR => self.aim - h,
            VK_HOME => 0.0,
            VK_END => self.deep,
            VK_DOWN => self.aim + 60.0,
            VK_UP => self.aim - 60.0,
            _ => return false,
        })
        .clamp(0.0, self.deep);
        true
    }
    fn step(&mut self, id: Id, d: f64) {
        let e = &mut self.els[id];
        let v = (e.value + d).clamp(0.0, e.items.len() as f64 - 1.0);
        if v != e.value {
            e.value = v;
            self.dirty = true;
            self.events.push(Ev::Pick(id));
        }
    }
}
const ROW: f64 = 33.3;
