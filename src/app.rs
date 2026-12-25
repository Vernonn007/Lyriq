//! The windows, the tray, the keys, and everything put together on every frame.

use crate::{
    art,
    audio::*,
    gfx::*,
    held::Held,
    keys,
    lyrics::{self, Track},
    media::{self, Clock, News},
    prefs::{self, Ask, Prefs},
    scene::*,
    settings::{folder, Settings},
    song::*,
    styles::*,
    vibe, win,
};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::*,
    Arc,
};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime};
use windows::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

pub enum In {
    Move(f64, f64),
    Down,
    Up,
    Wheel(f64),
    Key(u16),
    Char(char),
    Size,
    Settings,
    Close,
    Tray(u32),
    Menu(usize),
    Screens,
}
pub enum Got {
    Lyrics(Track, Vec<(String, Vec<Line>)>, bool),
    Cover(Track, Pic, Pic),
    Back(Pic),
    Spotify(std::result::Result<(), String>),
    Video(String, Option<String>),
    Note(String),
}

thread_local! { static INPUT: RefCell<Vec<(isize, In)>> = const { RefCell::new(vec![]) }; static APP: Cell<*mut App> = const { Cell::new(std::ptr::null_mut()) }; static BUSY: Cell<bool> = const { Cell::new(false) }; }
const TRAY: u32 = WM_APP + 1;
const WM_MOUSELEAVE: u32 = 0x02A3;

pub struct App {
    hwnd: HWND,
    pub g: Gfx,
    fx: Fx,
    /// what the main window shows, and the window on a second monitor when there is one
    v: View,
    twin: Option<Twin>,
    /// the second window has to be looked at again: settings or monitors have changed
    seat: bool,
    reel: Reel,
    set: Settings,
    clock: Arc<Clock>,
    audio: Audio,
    news: Receiver<News>,
    ntx: Sender<News>,
    stop: Arc<AtomicBool>,
    source: i64,
    tx: Sender<Got>,
    rx: Receiver<Got>,
    song: Song,
    track: Option<Track>,
    done: Option<Instant>,
    versions: Vec<(String, Vec<Line>)>,
    version: usize,
    held: Held,
    pal: Vec<Col>,
    pal_was: (Vec<Col>, Instant),
    cover: Option<Pic>,
    look: Option<Look>,
    was: Option<(Look, Instant)>,
    blur: (f64, f64, i64, bool),
    ex: Extra,
    vibe: Option<vibe::Pick>,
    vibe_at: Option<Instant>,
    prefs: Option<Prefs>,
    covers: Option<crate::covers::Window>,
    /// what it says, since when, and whether it is for the second window
    toast: Option<(String, Instant, bool)>,
    aside: bool,
    t0: Instant,
    last: Instant,
    now: f64,
    moved: Instant,
    full: Option<(WINDOWPLACEMENT, i32)>,
    frames: Frames,
    diag: [bool; 5],
    demo: bool,
    dirty: bool,
    place: Option<Instant>,
    device: (String, String),
    offs: HashMap<String, i64>,
    fps: f64,
    pace: Pace,
    quality: Quality,
}
/// What belongs to one window of lyrics.
struct View {
    stage: Stage,
    sc: Scenes,
    words: Option<Tex>,
    scene: Option<Tex>,
    mouse: (f64, f64),
    stir: Instant,
}
impl View {
    fn new(g: &Gfx, s: Style) -> Result<View> {
        Ok(View { stage: Stage::new(s), sc: Scenes::new(g)?, words: None, scene: None, mouse: (-1.0, -1.0), stir: Instant::now() })
    }
}
/// The lyrics on a second monitor: a window with a style and a background of its own, for the same song.
struct Twin {
    hwnd: HWND,
    surf: Surface,
    v: View,
    screen: String,
    full: bool,
}
/// What a window shows in this frame.
#[derive(Clone, Copy)]
struct Plan {
    style: Style,
    want: Back,
    back: Back,
    /// the style paints its own background
    own: bool,
    shader: bool,
    film: bool,
}
/// What the windows share in a frame.
struct Now {
    p: f64,
    dt: f64,
    time: f64,
    q: f64,
    lv: Level,
    pal: Vec<Col>,
    clock: (String, String),
    playing: bool,
}
struct Frames {
    n: u32,
    from: Instant,
    sum: f64,
    worst: f64,
    gap: f64,
    last: Instant,
    text: String,
}
/// The time between two pictures on the screen is always the same, but the moment a frame starts to be drawn is not. Moving things by the
/// second makes them tremble, so they are moved by the first, and drawn back towards the true time little by little.
struct Pace {
    gaps: [f64; 31],
    i: usize,
    /// the song's time and the app's, as last shown
    at: [f64; 2],
}
impl Pace {
    /// Takes in how long ago the last frame began, in ms; gives how much time this frame stands for.
    fn beat(&mut self, gap: f64) -> f64 {
        if gap < 100.0 {
            self.gaps[self.i] = gap;
            self.i = (self.i + 1) % self.gaps.len();
        }
        let mut v = self.gaps;
        v.sort_by(f64::total_cmp);
        let one = v[v.len() / 2].max(1.0);
        (gap / one).round().max(1.0) * one
    }
    fn at(&mut self, k: usize, true_time: f64, step: f64, runs: bool) -> f64 {
        let next = self.at[k] + step;
        let off = true_time - next;
        self.at[k] = if !runs || off.abs() > 45.0 { true_time } else { next + off * 0.1 };
        self.at[k]
    }
}
/// How much detail the backgrounds get: with Auto it goes down when frames take too long and comes back when there is room.
struct Quality {
    q: f64,
    slow: u32,
    fine: u32,
}
impl Quality {
    fn step(&mut self, choice: i64, gap: f64, goal: f64) -> f64 {
        match choice {
            1 => return 0.4,
            2 => return 0.65,
            3 => return 0.85,
            4 => return 1.0,
            _ => {}
        }
        if gap > goal * 1.6 && gap < 200.0 {
            self.slow += 1;
            self.fine = 0;
        } else {
            self.fine += 1;
            if self.fine % 30 == 0 {
                self.slow = self.slow.saturating_sub(1);
            }
        }
        if self.slow > 12 {
            self.q = (self.q - 0.12).max(0.35);
            self.slow = 0;
        }
        if self.fine > 1500 {
            self.q = (self.q + 0.08).min(0.85);
            self.fine = 0;
        }
        self.q
    }
}

pub fn say(t: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(t), w!("Lyriq"), MB_OK | MB_ICONERROR);
    }
}
pub fn roaming() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Lyriq")
}
pub fn hex(s: &str) -> Option<Col> {
    let s = s.trim_start_matches('#');
    let s = if s.len() == 8 { &s[2..] } else { s };
    if s.len() == 6 {
        u32::from_str_radix(s, 16).ok().map(Col::hex)
    } else {
        None
    }
}
/// The key the older version files a song under.
pub fn song_key(t: &Track) -> String {
    format!("{}|{}|{}|{:.0}", t.title, t.artist, t.album, t.secs)
}

/// Makes a window of this app; what happens in it comes to `App::frame` as input. `r` is in pixels.
pub fn window(class: PCWSTR, title: PCWSTR, owner: Option<HWND>, r: RECT, min: (i32, i32)) -> Result<HWND> {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: class,
            ..Default::default()
        });
        let h = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            title,
            WS_OVERLAPPEDWINDOW,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            owner,
            None,
            Some(inst),
            None,
        )?;
        SetWindowLongPtrW(h, GWLP_USERDATA, ((min.0 as isize) << 16) | min.1 as isize);
        let dark = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        Ok(h)
    }
}
/// How many pixels a unit is on the screen a window is on.
pub fn scale(h: HWND) -> f64 {
    (unsafe { GetDpiForWindow(h) }).max(48) as f64 / 96.0
}

fn wants_restart(set: &Settings) -> bool {
    // laptops with two graphics chips: Windows is told which one this app is for, and reads it when the app starts
    let Ok(exe) = std::env::current_exe() else { return false };
    let want = if set.on("BatterySaver", false) { "GpuPreference=1;" } else { "GpuPreference=2;" };
    win::prefer_gpu(&exe.to_string_lossy(), want) && std::env::var_os("LYRIQ_GPU_RESTART").is_none()
}

pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let set = Settings::load();
        let demo = args.iter().any(|a| a == "--demo");
        if !demo && wants_restart(&set) {
            if let Ok(x) = std::env::current_exe() {
                if std::process::Command::new(x).args(args).env("LYRIQ_GPU_RESTART", "1").spawn().is_ok() {
                    return Ok(());
                }
            }
        }
        win::full_speed(!set.on("BatterySaver", false));
        let hwnd = window(
            w!("LyriqWindow"),
            w!("Lyriq"),
            None,
            RECT { left: CW_USEDEFAULT, top: CW_USEDEFAULT, right: CW_USEDEFAULT + 1100, bottom: CW_USEDEFAULT + 600 },
            (480, 280),
        )?;
        let k = scale(hwnd);
        let _ = SetWindowPos(hwnd, None, 0, 0, (1100.0 * k) as i32, (600.0 * k) as i32, SWP_NOMOVE | SWP_NOZORDER);
        let g = Gfx::new()?;
        let fx = Fx::new(&g).map_err(|e| Error::new(E_FAIL, e))?;
        let v = View::new(&g, Style::FlipBounce)?;
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r)?;
        g.attach(hwnd, r.right as u32, r.bottom as u32)?;
        let (ntx, news) = channel();
        let (tx, rx) = channel();
        let now = Instant::now();
        let offs = std::fs::read_to_string(roaming().join("songoffsets.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<HashMap<String, i64>>(&t).ok())
            .unwrap_or_default();
        let mut app = Box::new(App {
            hwnd,
            g,
            fx,
            v,
            twin: None,
            seat: true,
            reel: Reel::new(&tx, hwnd.0 as isize),
            clock: Arc::new(Clock::new()),
            audio: Audio::new(),
            news,
            ntx,
            stop: Arc::new(AtomicBool::new(false)),
            source: -1,
            tx,
            rx,
            song: Song::default(),
            track: None,
            done: None,
            versions: vec![],
            version: 0,
            held: Held::default(),
            pal: vec![],
            pal_was: (vec![], now),
            cover: None,
            look: None,
            was: None,
            blur: (-1.0, 0.0, 0, false),
            ex: Extra::default(),
            vibe: None,
            vibe_at: None,
            prefs: None,
            covers: None,
            toast: None,
            aside: false,
            t0: now,
            last: now,
            now: 0.0,
            moved: now,
            full: None,
            frames: Frames { n: 0, from: now, sum: 0.0, worst: 0.0, gap: 0.0, last: now, text: String::new() },
            diag: [false; 5],
            demo,
            dirty: true,
            place: None,
            device: Default::default(),
            offs,
            fps: 0.0,
            pace: Pace { gaps: [16.7; 31], i: 0, at: [0.0; 2] },
            quality: Quality { q: 0.85, slow: 0, fine: 0 },
            set,
        });
        APP.set(&mut *app);
        app.applied();
        if demo {
            app.demo(args);
        } else {
            app.listen();
            tray(hwnd, NIM_ADD);
            let _ = RegisterHotKey(Some(hwnd), 0x2A17, MOD_CONTROL | MOD_NOREPEAT, VK_OEM_COMMA.0 as u32);
        }
        if app.set.on("StartFullscreen", false) && !demo {
            app.restore();
            let n = app.set.text("DisplayMonitor", "");
            app.enter_full(&n);
        } else if !app.restore() && !app.set.text("DisplayMonitor", "").is_empty() {
            app.to_monitor();
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = windows::Win32::Media::timeBeginPeriod(1);
        let mut m = MSG::default();
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    if !demo {
                        tray(hwnd, NIM_DELETE);
                    }
                    APP.set(std::ptr::null_mut());
                    return Ok(());
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let t = Instant::now();
            let seen = frame();
            let app = &*APP.get();
            let shown = app.twin.is_some() || on_screen(hwnd);
            // nothing on screen moves: sleep until something happens. Otherwise the screen's own rhythm sets the pace
            let cap = |f: f64| (1000.0 / f - t.elapsed().as_secs_f64() * 1000.0).max(0.0) as u32;
            let wait = if app.prefs.is_some() || app.covers.is_some() {
                if seen && shown {
                    0
                } else {
                    cap(60.0)
                }
            } else if !shown {
                250
            } else if !seen {
                60
            } else if app.fps > 0.0 {
                cap(app.fps)
            } else {
                0
            };
            if wait > 0 {
                MsgWaitForMultipleObjects(None, false, wait, QS_ALLINPUT);
            }
        }
    }
}
fn on_screen(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() }
}
/// Puts a window somewhere. On its way to a monitor with another scale Windows resizes it, so it is put there twice.
fn put(h: HWND, r: RECT, on: SET_WINDOW_POS_FLAGS) {
    for _ in 0..2 {
        unsafe {
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, on);
        }
    }
}
/// Draws a frame; false when nothing needed drawing, or nobody can see it.
fn frame() -> bool {
    let p = APP.get();
    if p.is_null() || BUSY.replace(true) {
        return false;
    }
    let r = unsafe { &mut *p }.frame();
    BUSY.set(false);
    match r {
        Ok(b) => b,
        Err(e) => {
            let a = unsafe { &*p };
            crate::log(&format!("drawing: {e} {:?}", unsafe { a.g.dev.GetDeviceRemovedReason() }));
            if a.t0.elapsed() > Duration::from_secs(10) {
                if let Ok(x) = std::env::current_exe() {
                    let _ = std::process::Command::new(x).spawn();
                }
            }
            unsafe {
                PostQuitMessage(1);
            }
            false
        }
    }
}
fn tray(h: HWND, what: NOTIFY_ICON_MESSAGE) {
    unsafe {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            ..Default::default()
        };
        d.hIcon = GetModuleHandleW(None)
            .ok()
            .and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _)).ok())
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
            .unwrap_or_default();
        for (a, b) in d.szTip.iter_mut().zip("Lyriq".encode_utf16()) {
            *a = b;
        }
        let _ = Shell_NotifyIconW(what, &d);
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let put = |i: In| INPUT.with_borrow_mut(|v| v.push((h.0 as isize, i)));
    let xy = || ((l.0 & 0xFFFF) as i16 as f64, (l.0 >> 16 & 0xFFFF) as i16 as f64);
    let p = APP.get();
    let main = !p.is_null() && (*p).hwnd == h;
    match m {
        WM_CLOSE => {
            put(In::Close);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
            put(In::Size);
            return LRESULT(0);
        }
        WM_SIZE | WM_MOVE => put(In::Size),
        WM_ENTERSIZEMOVE => {
            SetTimer(Some(h), 1, 10, None);
        }
        WM_EXITSIZEMOVE => {
            let _ = KillTimer(Some(h), 1);
        }
        WM_TIMER => {
            frame();
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let r = &*(l.0 as *const RECT);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            return LRESULT(0);
        }
        WM_DISPLAYCHANGE if main => put(In::Screens),
        WM_GETMINMAXINFO => {
            let v = GetWindowLongPtrW(h, GWLP_USERDATA);
            if v != 0 {
                let k = scale(h);
                let i = &mut *(l.0 as *mut MINMAXINFO);
                i.ptMinTrackSize = POINT { x: ((v >> 16) as f64 * k) as i32, y: ((v & 0xFFFF) as f64 * k) as i32 };
                return LRESULT(0);
            }
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy();
            put(In::Move(x, y));
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
        }
        WM_MOUSELEAVE => put(In::Move(-9999.0, -9999.0)),
        WM_LBUTTONDOWN => {
            SetCapture(h);
            let (x, y) = xy();
            put(In::Move(x, y));
            put(In::Down);
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            put(In::Up);
        }
        WM_MOUSEWHEEL => put(In::Wheel((w.0 >> 16 & 0xFFFF) as i16 as f64 / 120.0)),
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            put(In::Key(w.0 as u16));
            if m == WM_KEYDOWN {
                return LRESULT(0);
            }
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(w.0 as u32) {
                put(In::Char(c));
            }
            return LRESULT(0);
        }
        WM_HOTKEY => put(In::Settings),
        TRAY => match (l.0 & 0xFFFF) as u32 {
            WM_LBUTTONDBLCLK => put(In::Tray(0)),
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                let i = menu(h, !p.is_null() && (*p).set.on("SecondScreen", false));
                if i > 0 {
                    put(In::Menu(i));
                }
            }
            _ => {}
        },
        WM_SETCURSOR if !p.is_null() && (l.0 & 0xFFFF) as u32 == HTCLIENT => {
            let twin = (*p).twin.as_ref().filter(|t| t.hwnd == h);
            let still = |v: &View| v.stir.elapsed() > Duration::from_secs(3);
            if (main && (*p).full.is_some() && still(&(*p).v)) || twin.is_some_and(|t| t.full && still(&t.v)) {
                SetCursor(None);
                return LRESULT(1);
            }
        }
        _ => {
            if main && m == RegisterWindowMessageW(w!("TaskbarCreated")) {
                tray(h, NIM_ADD);
            }
        }
    }
    DefWindowProcW(h, m, w, l)
}
/// The tray's menu; gives back which entry was chosen.
unsafe fn menu(h: HWND, second: bool) -> usize {
    let Ok(m) = CreatePopupMenu() else { return 0 };
    let add = |i: usize, t: &str| {
        let _ = AppendMenuW(m, MF_STRING, i, &HSTRING::from(t));
    };
    let gap = || {
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
    };
    add(1, "Show");
    add(2, "Hide");
    gap();
    for (i, s) in win::screens().iter().enumerate() {
        add(100 + i, &format!("Fullscreen on Monitor {}{}", i + 1, if s.main { " (Primary)" } else { "" }));
    }
    add(3, "Windowed Mode");
    let _ = AppendMenuW(m, if second { MF_STRING | MF_CHECKED } else { MF_STRING }, 6, w!("Lyrics on a second monitor too"));
    gap();
    add(4, "Settings...");
    gap();
    add(5, "Exit");
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let _ = SetForegroundWindow(h);
    let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None);
    let _ = DestroyMenu(m);
    r.0 as usize
}

impl App {
    fn demo(&mut self, args: &[String]) {
        // the sample verse over a made-up cover, for looking at the app without music
        let mut px = vec![];
        for y in 0..600 {
            for x in 0..600 {
                let (u, v) = (x as f64 / 600.0, y as f64 / 600.0);
                let sun = (1.0 - ((u - 0.62).hypot(v - 0.38) * 3.2)).clamp(0.0, 1.0);
                let c = Col::hex(0x2A1B5A).mix(Col::hex(0xE0507A), v).mix(Col::hex(0xFFD08A), sun);
                px.extend([(c.b * 255.0) as u8, (c.g * 255.0) as u8, (c.r * 255.0) as u8, 255]);
            }
        }
        let t = Track { title: "Sample song".into(), artist: "Lyriq".into(), album: "Demo".into(), secs: 8.0 };
        self.track = Some(t.clone());
        self.song = Song::sample(false);
        self.done = Some(Instant::now());
        self.clock.hard(3700.0, true, 1.0);
        let p = Pic { w: 600, h: 600, px };
        let b = art::backdrop(&p, 0.65, 16.0 / 9.0, false);
        let _ = self.tx.send(Got::Cover(t, p, b));
        for a in args {
            if let Some((k, v)) = a.split_once('=') {
                let v: Value = serde_json::from_str(v).unwrap_or(json!(v));
                if k == "settings" {
                    self.settings();
                } else {
                    self.set.set(k, v);
                }
            }
        }
        self.applied();
    }
    fn wake(h: isize) {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as _)), WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
    /// Starts following the chosen source of music, and stops following the one before.
    fn listen(&mut self) {
        let s = self.set.int("Source", 0);
        if s == self.source {
            return;
        }
        self.source = s;
        self.stop.store(true, Ordering::SeqCst);
        self.stop = Arc::new(AtomicBool::new(false));
        self.clock = Arc::new(Clock::new());
        let (ntx, news) = channel();
        self.ntx = ntx;
        self.news = news;
        self.track = None;
        self.song = Song::default();
        self.done = None;
        self.versions.clear();
        let h = self.hwnd.0 as isize;
        let wake = move || Self::wake(h);
        let (c, t, q) = (self.clock.clone(), self.ntx.clone(), self.stop.clone());
        match s {
            1 => crate::spotify::watch(c, t, q, wake),
            2 => crate::cider::watch(self.set.text("CiderToken", ""), c, t, q, wake),
            _ => media::watch(c, t, q, wake),
        }
    }
    /// The settings have changed: takes them up.
    fn applied(&mut self) {
        self.seat = true;
        self.colours();
        self.ex.set = self.set.clone();
        self.dirty = true;
        win::full_speed(!self.set.on("BatterySaver", false));
        if !self.set.on("VibeAuto", false) {
            self.vibe = None;
            self.vibe_at = None;
        }
    }
    fn colours(&mut self) {
        let own = hex(&self.set.text("SolidColorHex", "#F0E6D2")).unwrap_or(Col::hex(0xF0E6D2));
        let p = if self.set.int("ColorMode", 0) == 1 { self.cover.as_ref().map(art::palette).unwrap_or_default() } else { vec![] };
        let p = if p.is_empty() { vec![own] } else { p };
        if p != self.pal {
            self.pal_was = (std::mem::replace(&mut self.pal, p), Instant::now());
            let a = self.accent();
            if let Some(s) = &mut self.prefs {
                s.cover(a);
            }
        }
        self.dirty = true;
    }
    /// The colours as they are now, on their way from the last song's to this one's.
    fn shown(&self) -> Vec<Col> {
        let k = sm(self.pal_was.1.elapsed().as_secs_f64() / 0.6);
        if k >= 1.0 || self.pal_was.0.is_empty() {
            return self.pal.clone();
        }
        let n = self.pal.len().max(self.pal_was.0.len());
        (0..n).map(|i| self.pal_was.0[i % self.pal_was.0.len()].mix(self.pal[i % self.pal.len()], k)).collect()
    }
    /// The settings window's accent when it follows the cover: the words' colour, made neither too pale nor too dark.
    pub fn accent(&self) -> Col {
        let c = self.pal.first().copied().unwrap_or(Col::hex(0x8B8CFF));
        let (r, g, b) = (c.r as f64, c.g as f64, c.b as f64);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let d = mx - mn;
        let l = (mx + mn) / 2.0;
        let (mut h, mut s) = (0.0, 0.0);
        if d > 1e-6 {
            s = d / (1.0 - (2.0 * l - 1.0f64).abs());
            h = 60.0
                * if mx == r {
                    ((g - b) / d) % 6.0
                } else if mx == g {
                    (b - r) / d + 2.0
                } else {
                    (r - g) / d + 4.0
                };
            if h < 0.0 {
                h += 360.0;
            }
        }
        let (s, l) = (s.clamp(0.5, 0.85), l.clamp(0.62, 0.72));
        let k = (1.0 - (2.0 * l - 1.0f64).abs()) * s;
        let x = k * (1.0 - (h / 60.0 % 2.0 - 1.0f64).abs());
        let m = l - k / 2.0;
        let (r, g, b) = match (h / 60.0) as i32 {
            0 => (k, x, 0.0),
            1 => (x, k, 0.0),
            2 => (0.0, k, x),
            3 => (0.0, x, k),
            4 => (x, 0.0, k),
            _ => (k, 0.0, x),
        };
        Col { r: (r + m) as f32, g: (g + m) as f32, b: (b + m) as f32, a: 1.0 }
    }
    fn toast(&mut self, t: impl Into<String>) {
        self.toast = Some((t.into(), Instant::now(), self.aside));
        self.dirty = true;
    }
    fn settings(&mut self) {
        if let Some(p) = &self.prefs {
            unsafe {
                if IsIconic(p.hwnd).as_bool() {
                    let _ = ShowWindow(p.hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(p.hwnd);
            }
            return;
        }
        match Prefs::open(&self.g, &self.set, self.hwnd, self.accent(), self.device.clone(), crate::spotify::connected()) {
            Ok(p) => self.prefs = Some(p),
            Err(e) => crate::log(&format!("settings: {e}")),
        }
    }

    /// Takes in what the other threads have found.
    fn poll(&mut self) {
        while let Ok(n) = self.news.try_recv() {
            self.dirty = true;
            let h = self.hwnd.0 as isize;
            match n {
                News::Nothing => {
                    if self.track.take().is_some() {
                        self.song = Song::default();
                        self.done = None;
                        self.versions.clear();
                    }
                }
                News::Track(t) => {
                    crate::log(&format!("song: '{}' by '{}' ({:.0}s)", t.title, t.artist, t.secs));
                    self.track = Some(t.clone());
                    self.song = Song::default();
                    self.done = None;
                    self.versions.clear();
                    self.version = 0;
                    self.vibe_at = None;
                    let tx = self.tx.clone();
                    let keep = self.set.int("StorageMode", 0) == 0;
                    self.v.sc.song(&t);
                    if let Some(w) = &mut self.twin {
                        w.v.sc.song(&t);
                    }
                    std::thread::spawn(move || {
                        let l = lyrics::find(&t, keep);
                        let _ = tx.send(Got::Lyrics(t, l, false));
                        Self::wake(h);
                    });
                }
                News::Cover(t, b) => {
                    let tx = self.tx.clone();
                    let (amount, aspect, fill) = (self.set.num("BackgroundBlurAmount", 0.65), self.aspect(), self.set.int("BackdropStyle", 0) == 1);
                    let more = self.set.on("UpscaleArtOnline", true);
                    std::thread::spawn(move || {
                        unsafe {
                            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
                        }
                        let send = |p: Pic| {
                            let b = art::backdrop(&p, amount, aspect, fill);
                            let _ = tx.send(Got::Cover(t.clone(), p, b));
                            Self::wake(h);
                        };
                        let w = match decode(&b) {
                            Ok(p) => {
                                let w = p.w;
                                send(p);
                                w
                            }
                            Err(e) => {
                                crate::log(&format!("cover: {e}"));
                                0
                            }
                        };
                        if more && w < 700 {
                            if let Some(p) = art::sharper(&t).and_then(|b| decode(&b).ok()).filter(|p| p.w > w) {
                                send(p);
                            }
                        }
                    });
                }
            }
        }
        while let Ok(g) = self.rx.try_recv() {
            self.dirty = true;
            match g {
                Got::Lyrics(t, l, asked) if self.track.as_ref() == Some(&t) => {
                    self.moved = Instant::now();
                    self.done = Some(Instant::now());
                    if asked {
                        if l.len() < 2 {
                            self.toast("No other lyric versions found");
                        } else {
                            self.versions = l;
                            self.version = 0;
                            self.next_version();
                        }
                        continue;
                    }
                    if let Some(f) = l.first() {
                        self.sing(f.1.clone(), &t);
                    }
                    self.versions = l;
                }
                Got::Cover(t, p, b) if self.track.as_ref() == Some(&t) => {
                    self.blur = (self.set.num("BackgroundBlurAmount", 0.65), self.aspect(), self.set.int("BackdropStyle", 0), false);
                    match Look::new(&self.g, &p, &b) {
                        Ok(k) => {
                            self.ex.glow = k.glow;
                            if let Some(o) = self.look.replace(k) {
                                self.was = Some((o, Instant::now()));
                            }
                        }
                        Err(e) => crate::log(&format!("cover: {e}")),
                    }
                    self.cover = Some(p);
                    self.colours();
                }
                Got::Back(b) => {
                    self.blur.3 = false;
                    if let (Some(k), Ok(b)) = (&mut self.look, self.g.bitmap(&b)) {
                        k.back = b;
                    }
                }
                Got::Spotify(r) => {
                    if let Some(p) = &mut self.prefs {
                        p.connected(r);
                    }
                }
                Got::Video(k, f) => {
                    if let Some(f) = &f {
                        let mut m = self.set.map("AnimatedArtworkVideos").cloned().unwrap_or_default();
                        m.insert(k.clone(), f.clone().into());
                        self.set.set("AnimatedArtworkVideos", Value::Object(m));
                        if self.prefs.is_none() {
                            self.set.save("AnimatedArtworkVideos");
                        }
                        self.applied();
                    }
                    if let Some(c) = &mut self.covers {
                        c.done(&k, f.is_some(), &self.set);
                    }
                    self.reel.found(&k, f);
                }
                Got::Note(t) => {
                    if let Some(c) = &mut self.covers {
                        c.say(&t);
                    }
                }
                _ => {}
            }
        }
        // each pair of speakers or headphones keeps its own timing
        let d = self.audio.device();
        if !d.0.is_empty() && d.0 != self.device.0 {
            self.device = d.clone();
            let mut m = self.set.map("DeviceOffsets").cloned().unwrap_or_default();
            let known = m.get(&d.0).and_then(|v| v.as_i64());
            let ms = known.unwrap_or_else(|| first_guess(&d.1));
            m.insert(d.0, ms.into());
            if known.is_none() || ms != self.set.int("TimingOffsetMs", 0) {
                self.set.set("DeviceOffsets", Value::Object(m));
                self.set.set("TimingOffsetMs", ms);
                if !self.demo {
                    self.set.save("DeviceOffsets");
                    self.set.save("TimingOffsetMs");
                }
                self.applied();
            }
        }
    }
    fn sing(&mut self, l: Vec<Line>, t: &Track) {
        self.held.song(&song_key(t));
        let mut l = l;
        self.held.saved(&mut l);
        self.song = Song::new(l, t.secs * 1000.0);
    }
    fn aspect(&self) -> f64 {
        let s = self.g.size.get();
        s.0 as f64 / s.1.max(1) as f64
    }
    fn reblur(&mut self) {
        // the blur, its shape or the window's has changed: make the picture behind the cover again
        let want = (self.set.num("BackgroundBlurAmount", 0.65), self.aspect(), self.set.int("BackdropStyle", 0));
        if self.blur.3 || ((self.blur.0 - want.0).abs() < 0.004 && (self.blur.1 - want.1).abs() < 0.02 && self.blur.2 == want.2) {
            return;
        }
        let Some(p) = self.cover.clone() else { return };
        self.blur = (want.0, want.1, want.2, true);
        let tx = self.tx.clone();
        let h = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let _ = tx.send(Got::Back(art::backdrop(&p, want.0, want.1, want.2 == 1)));
            Self::wake(h);
        });
    }

    // ---- the window

    fn show(&mut self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.seat = true;
    }
    /// The second monitor's window: made, moved or taken away, as the settings and the monitors want it.
    fn seated(&mut self) -> Result<()> {
        self.seat = false;
        if unsafe { IsIconic(self.hwnd).as_bool() } && self.twin.is_some() && self.set.on("SecondScreen", false) {
            return Ok(()); // where the main window is can't be told now
        }
        let full = self.set.on("SecondFullscreen", true);
        let (all, here, want) = (win::screens(), self.here(), self.set.text("SecondMonitor", ""));
        let named = |s: &&win::Screen| s.name.eq_ignore_ascii_case(&want);
        let other = |s: &&win::Screen| !s.name.eq_ignore_ascii_case(&here);
        // it never covers the main window; in a window of its own it may share its monitor
        let s = if full {
            all.iter().filter(other).find(named).or(all.iter().find(other))
        } else {
            all.iter().find(named).or(all.iter().find(other)).or(all.first())
        };
        let Some(s) = s.filter(|_| self.set.on("SecondScreen", false) && unsafe { IsWindowVisible(self.hwnd).as_bool() }) else {
            if let Some(mut t) = self.twin.take() {
                self.g.swap_window(&mut t.surf);
                self.g.detach();
                self.g.swap_window(&mut t.surf);
                unsafe {
                    let _ = DestroyWindow(t.hwnd);
                }
                self.dirty = true;
            }
            return Ok(());
        };
        let fresh = self.twin.is_none();
        if fresh {
            let hwnd = window(w!("LyriqSecond"), w!("Lyriq (second monitor)"), None, s.work, (480, 280))?;
            let mut surf = Surface::default();
            self.g.swap_window(&mut surf);
            let ok = self.g.attach(hwnd, 64, 64);
            self.g.swap_window(&mut surf);
            let mut v = View::new(&self.g, Style::FlipBounce)?;
            if let Some(t) = &self.track {
                v.sc.song(t);
            }
            self.twin = Some(Twin { hwnd, surf, v, screen: String::new(), full });
            ok?;
        }
        let t = self.twin.as_mut().unwrap();
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(t.hwnd, &mut r);
        }
        if t.screen != s.name || t.full != full || (full && r != s.r) {
            (t.screen, t.full) = (s.name.clone(), full);
            unsafe {
                let st = GetWindowLongW(t.hwnd, GWL_STYLE);
                let frame = WS_OVERLAPPEDWINDOW.0 as i32;
                SetWindowLongW(t.hwnd, GWL_STYLE, if full { st & !frame } else { st | frame });
                let _ = SetWindowPos(t.hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            let on = SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW;
            if full {
                put(t.hwnd, s.r, on);
            } else {
                let (w, h) = (s.work.right - s.work.left, s.work.bottom - s.work.top);
                let (l, t0) = (s.work.left + w / 5, s.work.top + h / 5);
                put(t.hwnd, RECT { left: l, top: t0, right: l + w * 3 / 5, bottom: t0 + h * 3 / 5 }, on);
            }
            // the settings stay in front of it
            if let Some(p) = &self.prefs {
                unsafe {
                    let _ = SetWindowPos(p.hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
        self.dirty = true;
        Ok(())
    }
    /// Changes one of the second monitor's switches at once, in the settings window too.
    fn second(&mut self, check: &str, k: &str, on: bool) {
        self.keep(k, on.into());
        if let Some(p) = &mut self.prefs {
            p.told(check, k, on);
        }
        self.applied();
    }
    fn enter_full(&mut self, monitor: &str) {
        let v = win::screens();
        let Some(s) = v.iter().find(|s| s.name.eq_ignore_ascii_case(monitor)).or(v.iter().find(|s| !s.main)).or(v.first()) else { return };
        let r = s.r;
        unsafe {
            if self.full.is_none() {
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(self.hwnd, &mut p);
                self.full = Some((p, GetWindowLongW(self.hwnd, GWL_STYLE)));
            }
            let st = self.full.as_ref().unwrap().1;
            SetWindowLongW(
                self.hwnd,
                GWL_STYLE,
                (st & !(WS_OVERLAPPEDWINDOW.0 as i32) & !(WS_MAXIMIZE.0 as i32)) | (GetWindowLongW(self.hwnd, GWL_STYLE) & WS_VISIBLE.0 as i32),
            );
            put(self.hwnd, r, SWP_NOZORDER | SWP_FRAMECHANGED);
        }
        self.dirty = true;
    }
    fn leave_full(&mut self) {
        if let Some((p, s)) = self.full.take() {
            unsafe {
                SetWindowLongW(self.hwnd, GWL_STYLE, s | (GetWindowLongW(self.hwnd, GWL_STYLE) & WS_VISIBLE.0 as i32));
                let _ = SetWindowPlacement(self.hwnd, &p);
                let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
            }
            self.dirty = true;
        }
    }
    /// The screen the window is on.
    fn here(&self) -> String {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut r);
        }
        let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        win::screens().iter().find(|s| x >= s.r.left && x < s.r.right && y >= s.r.top && y < s.r.bottom).map_or(String::new(), |s| s.name.clone())
    }
    fn to_monitor(&mut self) {
        let n = self.set.text("DisplayMonitor", "");
        let v = win::screens();
        let Some(s) = v.iter().find(|s| s.name.eq_ignore_ascii_case(&n)).or(v.iter().find(|s| !s.main)).or(v.first()) else { return };
        if self.full.is_some() {
            let n = s.name.clone();
            return self.enter_full(&n);
        }
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut r);
            let (w, h) = ((r.right - r.left).min(s.work.right - s.work.left), (r.bottom - r.top).min(s.work.bottom - s.work.top));
            let _ = SetWindowPos(self.hwnd, None, (s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2, w, h, SWP_NOZORDER);
        }
    }
    /// Puts the window back where it was the last time, if a screen is still there.
    fn restore(&mut self) -> bool {
        if self.demo {
            return true;
        }
        let Some(b) = std::fs::read_to_string(roaming().join("windowbounds.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<f64>>(&t).ok())
            .filter(|b| b.len() == 4 && b[2] >= 480.0 && b[3] >= 280.0)
        else {
            return false;
        };
        let k = scale(self.hwnd);
        let r = [b[0] * k, b[1] * k, b[2] * k, b[3] * k].map(|v| v as i32);
        if !win::screens()
            .iter()
            .any(|s| (r[0] + r[2]).min(s.work.right) - r[0].max(s.work.left) >= 200 && (r[1] + r[3]).min(s.work.bottom) - r[1].max(s.work.top) >= 120)
        {
            return false;
        }
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, r[0], r[1], r[2], r[3], SWP_NOZORDER);
        }
        true
    }
    fn remember(&mut self) {
        if self.full.is_some() || self.demo {
            return;
        }
        unsafe {
            if IsIconic(self.hwnd).as_bool() || IsZoomed(self.hwnd).as_bool() || !IsWindowVisible(self.hwnd).as_bool() {
                return;
            }
            let mut r = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut r);
            let k = scale(self.hwnd);
            let v = [r.left, r.top, r.right - r.left, r.bottom - r.top].map(|v| v as f64 / k);
            let _ = std::fs::create_dir_all(roaming());
            let _ = std::fs::write(roaming().join("windowbounds.json"), json!(v).to_string());
        }
    }
    fn quit(&mut self) {
        self.remember();
        // what was chosen in an open settings window is kept
        if let Some(mut p) = self.prefs.take() {
            let mut a = vec![];
            p.keep(&mut a);
            for a in a {
                if let Ask::Save(m) = a {
                    self.set.all_set(m);
                    if !self.demo {
                        self.set.save_all();
                    }
                }
            }
        }
        if self.set.int("StorageMode", 0) == 1 {
            crate::fetch::sweep(&self.set);
        }
        unsafe {
            PostQuitMessage(0);
        }
    }
    fn hide(&mut self) {
        if !self.demo {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.seat = true;
        }
    }

    fn nudge(&mut self, by: Option<i64>) {
        let Some(t) = &self.track else { return };
        let k = song_key(t);
        let v = by.map_or(0, |b| (self.offs.get(&k).copied().unwrap_or(0) + b).clamp(-5000, 5000));
        if v == 0 {
            self.offs.remove(&k);
        } else {
            self.offs.insert(k, v);
        }
        let _ = std::fs::create_dir_all(roaming());
        let _ = std::fs::write(roaming().join("songoffsets.json"), serde_json::to_string(&self.offs).unwrap_or_default());
        self.toast(if v == 0 {
            "This song: timing reset".to_string()
        } else {
            format!("This song: lyrics {} by {} ms", if v > 0 { "earlier" } else { "later" }, v.abs())
        });
    }
    /// Keeps the list of starred styles and backgrounds.
    fn starred(&mut self, f: [Vec<i64>; 2]) {
        for (k, v) in prefs::FAVS.into_iter().zip(f) {
            self.keep(k, json!(v));
        }
    }
    fn keep(&mut self, k: &str, v: Value) {
        self.set.set(k, v);
        if !self.demo {
            self.set.save(k);
        }
    }
    /// Goes to the next starred style or background.
    fn next_favourite(&mut self, backs: bool) {
        if self.prefs.is_some() {
            return; // the settings window has its own say in what is on screen
        }
        let f = prefs::favourites(&self.set, backs);
        let what = if backs { "background" } else { "style" };
        if f.is_empty() {
            return self.toast(format!("No favourite {what}s yet: click the star on one in Settings"));
        }
        let (style, back) = if self.aside { self.apart() } else { (self.style(), self.back()) };
        let is = |n: i64| if backs { prefs::back_of(n) == back } else { prefs::style_of(n, 0) == style };
        let next = f[f.iter().position(|n| is(*n)).map_or(0, |i| (i + 1) % f.len())];
        if self.aside {
            let list =
                if backs { prefs::BACKS.iter().find(|b| b.0 == next).map(|b| b.2) } else { prefs::STYLES.iter().find(|s| s.0 == next).map(|s| s.2) };
            self.keep(if backs { "SecondBackground" } else { "SecondStyle" }, next.into());
            self.applied();
            return self.toast(prefs::called(list.unwrap_or("")));
        }
        // choosing by hand ends "match the vibe", as it does in the settings; the other half stays as it is on screen
        if self.vibe.is_some() {
            if let Some(b) = prefs::BACKS.iter().find(|b| b.1 == back) {
                self.keep("BackgroundMode", b.0.into());
            }
            if let Some(s) = prefs::STYLES.iter().find(|s| s.1 == style) {
                self.keep("TransitionStyle", s.0.into());
            }
        }
        if self.set.on("VibeAuto", false) {
            self.keep("VibeAuto", false.into());
        }
        let radio = if backs {
            self.keep("BackgroundMode", next.into());
            prefs::BACKS.iter().find(|b| b.0 == next).map_or("", |b| b.2)
        } else {
            self.keep("FocusLook", 0.into());
            self.keep("TransitionStyle", next.into());
            prefs::STYLES.iter().find(|s| s.0 == next).map_or("", |s| s.2)
        };
        self.applied();
        self.toast(prefs::called(radio));
    }
    /// Stars the style on screen, or takes its star away.
    fn star(&mut self) {
        if self.prefs.is_some() {
            return;
        }
        let now = if self.aside { self.apart().0 } else { self.style() };
        let Some(s) = prefs::STYLES.iter().find(|s| s.1 == now) else { return self.toast("This show can't be a favourite") };
        let mut f = [prefs::favourites(&self.set, false), prefs::favourites(&self.set, true)];
        let there = f[0].iter().position(|n| *n == s.0);
        match there {
            Some(i) => {
                f[0].remove(i);
            }
            None => f[0].push(s.0),
        }
        self.starred(f);
        self.applied();
        let n = prefs::called(s.2);
        self.toast(if there.is_some() { format!("{n} is no longer a favourite") } else { format!("{n} is now a favourite") });
    }
    fn next_version(&mut self) {
        let Some(t) = self.track.clone() else { return };
        if self.versions.is_empty() || self.versions[0].0 == "Saved" {
            let tx = self.tx.clone();
            let h = self.hwnd.0 as isize;
            self.toast("Looking for other lyric versions...");
            std::thread::spawn(move || {
                let l = lyrics::find(&t, false);
                let _ = tx.send(Got::Lyrics(t, l, true));
                Self::wake(h);
            });
            return;
        }
        if self.versions.len() < 2 {
            return self.toast("No other lyric versions found");
        }
        self.version = (self.version + 1) % self.versions.len();
        let (n, l) = self.versions[self.version].clone();
        self.sing(l.clone(), &t);
        if self.set.int("StorageMode", 0) == 0 {
            lyrics::store(&t, &l);
        }
        self.toast(format!("Lyrics {}/{}: {n}", self.version + 1, self.versions.len()));
    }
    /// Hands out what has happened: to the lyrics' windows here, to the settings and the covers' window as what this gives back.
    fn input(&mut self) -> (Vec<In>, Vec<In>) {
        let (mut p, mut c, mut m, mut t) = (vec![], vec![], vec![], vec![]);
        for (h, i) in INPUT.take() {
            if self.prefs.as_ref().is_some_and(|s| s.hwnd.0 as isize == h) {
                p.push(i);
            } else if self.covers.as_ref().is_some_and(|s| s.hwnd.0 as isize == h) {
                c.push(i);
            } else if h == self.hwnd.0 as isize {
                m.push(i);
            } else if self.twin.as_ref().is_some_and(|s| s.hwnd.0 as isize == h) {
                t.push(i);
            }
        }
        self.hear(self.hwnd, m);
        if let Some(mut w) = self.twin.take_if(|_| !t.is_empty()) {
            let h = w.hwnd;
            std::mem::swap(&mut self.v, &mut w.v);
            self.aside = true;
            self.hear(h, t);
            self.aside = false;
            std::mem::swap(&mut self.v, &mut w.v);
            self.twin = Some(w);
        }
        (p, c)
    }
    /// What has happened in a window of lyrics; `self.aside` is true for the second one.
    fn hear(&mut self, hwnd: HWND, what: Vec<In>) {
        let k = scale(hwnd);
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut r);
        }
        let w = r.right as f64 / k;
        for i in what {
            self.dirty = true;
            match i {
                In::Move(x, y) => {
                    let m = (x / k, y / k);
                    if m != self.v.mouse {
                        self.v.mouse = m;
                        if x > -9000.0 {
                            self.v.stir = Instant::now();
                        }
                    }
                }
                In::Down => {
                    let (mx, my) = self.v.mouse;
                    if (24.0..=64.0).contains(&my) {
                        let i = ((w - 28.0 - mx) / 50.0).floor();
                        if (w - 28.0 - mx) - i * 50.0 <= 40.0 {
                            match i as i64 {
                                0 => self.settings(),
                                1 => self.toggle(),
                                2 if (if self.aside { self.apart().1 } else { self.back() }) == Back::Default => {
                                    let on = !self.set.on("GradientBackgroundEnabled", false);
                                    self.set.set("GradientBackgroundEnabled", on);
                                    if self.prefs.is_none() && !self.demo {
                                        self.set.save("GradientBackgroundEnabled");
                                    }
                                    self.applied();
                                }
                                _ => {}
                            }
                        }
                    }
                }
                In::Settings => self.settings(),
                In::Size if self.aside => {}
                In::Size => self.place = Some(Instant::now()),
                In::Close if self.aside => self.second("SecondScreenCheckBox", "SecondScreen", false),
                In::Close => {
                    if self.set.on("CloseToTray", true) && !self.demo {
                        self.hide()
                    } else {
                        self.quit()
                    }
                }
                In::Tray(_) => self.show(),
                In::Screens => {
                    self.seat = true;
                    if self.full.is_some() {
                        let h = self.here();
                        if h.is_empty() {
                            self.to_monitor();
                        }
                    }
                }
                In::Menu(i) => match i {
                    1 => self.show(),
                    2 => self.hide(),
                    3 => {
                        self.leave_full();
                        self.show();
                    }
                    4 => {
                        self.settings();
                    }
                    5 => self.quit(),
                    6 => {
                        let on = !self.set.on("SecondScreen", false);
                        self.second("SecondScreenCheckBox", "SecondScreen", on);
                    }
                    _ => {
                        if let Some(s) = win::screens().get(i - 100) {
                            let n = s.name.clone();
                            self.enter_full(&n);
                            self.show();
                        }
                    }
                },
                In::Key(c) => {
                    let big = keys::held().2;
                    let (ctrl, ..) = keys::held();
                    if c == VK_OEM_COMMA.0 && ctrl {
                        self.settings();
                        continue;
                    }
                    match keys::meant(&self.set, c) {
                        Some("fullscreen") => self.toggle(),
                        Some("hide") if self.aside => {
                            if self.set.on("SecondFullscreen", true) {
                                self.toggle()
                            } else {
                                self.second("SecondScreenCheckBox", "SecondScreen", false)
                            }
                        }
                        Some("hide") => {
                            if self.full.is_some() {
                                self.leave_full()
                            } else {
                                self.hide()
                            }
                        }
                        Some("nudge-earlier") => self.nudge(Some(if big { 250 } else { 50 })),
                        Some("nudge-later") => self.nudge(Some(if big { -250 } else { -50 })),
                        Some("nudge-reset") => self.nudge(None),
                        Some("next-version") => self.next_version(),
                        Some("next-favourite") => self.next_favourite(false),
                        Some("next-favourite-background") => self.next_favourite(true),
                        Some("star") => self.star(),
                        Some("debug") => {
                            self.diag[0] = !self.diag[0];
                            let n = Instant::now();
                            self.frames = Frames { n: 0, from: n, sum: 0.0, worst: 0.0, gap: 0.0, last: n, text: String::new() };
                        }
                        Some("debug-backgrounds") => self.diag[1] = !self.diag[1],
                        Some("debug-shadow") => self.diag[2] = !self.diag[2],
                        Some("debug-chips") => self.diag[3] = !self.diag[3],
                        Some("debug-lyrics") => self.diag[4] = !self.diag[4],
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    fn toggle(&mut self) {
        if self.aside {
            let on = !self.set.on("SecondFullscreen", true);
            return self.second("SecondFullscreenCheckBox", "SecondFullscreen", on);
        }
        if self.full.is_some() {
            self.leave_full()
        } else {
            let h = self.here();
            self.enter_full(&h)
        }
    }
    fn style(&self) -> Style {
        if self.set.on("MjAutoArtist", true)
            && self.track.as_ref().is_some_and(|t| t.artist.to_lowercase().contains("michael jackson"))
            && !self.song.words.is_empty()
        {
            return Style::King;
        }
        if let Some(v) = &self.vibe {
            return v.style;
        }
        prefs::style_of(self.set.int("TransitionStyle", 0), self.set.int("FocusLook", 0))
    }
    /// The second monitor's style and background.
    fn apart(&self) -> (Style, Back) {
        let b = self.set.int("SecondBackground", -1);
        (prefs::style_of(self.set.int("SecondStyle", prefs::SECOND), 0), if b < 0 { self.back() } else { prefs::back_of(b) })
    }
    fn plan(&self, style: Style, want: Back) -> Plan {
        let have = !self.song.words.is_empty();
        let own = Stage::covers(style, &self.set) && (have || style == Style::LiquidMetal);
        let needs = matches!(want, Back::Album | Back::Afterglow | Back::Animated | Back::Rain | Back::LightFlow);
        let back = if needs && self.look.is_none() { Back::Default } else { want };
        Plan {
            style,
            want,
            back,
            own,
            shader: !own && !self.diag[1] && back.is_scene(),
            film: !own && matches!(back, Back::Animated | Back::Afterglow),
        }
    }
    fn back(&self) -> Back {
        self.vibe.as_ref().map_or_else(|| prefs::back_of(self.set.int("BackgroundMode", 0)), |v| v.back)
    }
    fn ask(&mut self, asks: Vec<Ask>) {
        for a in asks {
            match a {
                Ask::Preview(m) | Ask::Undo(m) => {
                    self.set.all_set(m);
                    self.applied();
                }
                Ask::Save(m) => {
                    self.set.all_set(m);
                    if !self.demo {
                        self.set.save_all();
                    }
                    self.applied();
                    if !self.demo {
                        self.listen();
                    }
                }
                Ask::Favourites(f) => {
                    let now = self.set.all().clone();
                    self.starred(f);
                    // what is only being tried out stays on screen
                    for (k, v) in now {
                        if !prefs::FAVS.contains(&k.as_str()) {
                            self.set.set(&k, v);
                        }
                    }
                    self.applied();
                }
                Ask::Move => self.to_monitor(),
                Ask::Full(n) => self.enter_full(&n),
                Ask::Windowed => {
                    self.leave_full();
                    self.to_monitor();
                }
                Ask::Connect(id) => {
                    let tx = self.tx.clone();
                    let h = self.hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let _ = tx.send(Got::Spotify(crate::spotify::connect(&id)));
                        Self::wake(h);
                    });
                }
                Ask::Disconnect => crate::spotify::disconnect(),
                Ask::Covers => {
                    if self.covers.is_none() {
                        match crate::covers::Window::open(&self.g, self.prefs.as_ref().map_or(self.hwnd, |p| p.hwnd), self.track.as_ref(), &self.set)
                        {
                            Ok(c) => self.covers = Some(c),
                            Err(e) => crate::log(&format!("covers: {e}")),
                        }
                    }
                }
            }
        }
    }

    fn frame(&mut self) -> Result<bool> {
        let k = scale(self.hwnd);
        let mut r = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut r)?;
        }
        self.last = Instant::now();
        self.poll();
        let (pi, ci) = self.input();
        if self.place.is_some_and(|t| t.elapsed().as_millis() > 600) {
            self.place = None;
            self.seat = true;
            self.remember();
        }
        let accent = self.accent();
        if let Some(mut p) = self.prefs.take() {
            let a = p.frame(&self.g, &self.fx, &mut self.v.sc, self.look.as_ref(), pi, accent);
            let done = p.done;
            if done {
                p.shut(&self.g);
            } else {
                self.prefs = Some(p);
            }
            self.ask(a);
            if done {
                self.show();
            }
        }
        if let Some(mut c) = self.covers.take() {
            let done = c.frame(&self.g, ci, &mut self.set, &self.tx, self.hwnd.0 as isize);
            if !done {
                self.covers = Some(c);
            } else {
                self.applied();
            }
        }
        if self.seat {
            if let Err(e) = self.seated() {
                crate::log(&format!("second monitor: {e}"));
            }
        }
        let shown = on_screen(self.hwnd) && r.right >= 8 && r.bottom >= 8;
        let twin = self.twin.as_ref().map(|t| {
            let mut r = RECT::default();
            unsafe {
                let _ = GetClientRect(t.hwnd, &mut r);
            }
            ((r.right as u32, r.bottom as u32), scale(t.hwnd), on_screen(t.hwnd) && r.right >= 8 && r.bottom >= 8)
        });
        let twin = twin.filter(|t| t.2);
        if !shown && twin.is_none() {
            self.audio.want(false);
            return Ok(false);
        }
        if shown && (r.right as u32, r.bottom as u32) != self.g.size.get() {
            self.v.words = None;
            self.v.scene = None;
            self.g.resize(r.right as u32, r.bottom as u32)?;
            self.dirty = true;
        }
        self.reblur();
        if self.demo && self.clock.now() > 8000.0 {
            self.clock.hard(0.0, true, 1.0);
        }
        // the vibe waits a moment for the cover, its colours are part of it
        if self.set.on("VibeAuto", false)
            && self.vibe_at.is_none()
            && !self.song.words.is_empty()
            && (self.look.is_some() || self.done.is_some_and(|t| t.elapsed().as_secs_f64() > 2.5))
        {
            let v = vibe::pick(&self.song, self.track.as_ref().map_or("", |t| &t.title), self.look.as_ref().map(|l| l.glow));
            self.toast(format!("Vibe: {}", v.name));
            self.vibe = Some(v);
            self.vibe_at = Some(Instant::now());
        }

        let playing = self.clock.playing();
        if playing {
            self.moved = Instant::now();
        }
        let have = !self.song.words.is_empty();
        let main = self.plan(self.style(), self.back());
        let (style, back) = self.apart();
        let side = self.plan(style, back);
        let mut plans = vec![];
        if shown {
            plans.push(main);
        }
        if twin.is_some() {
            plans.push(side);
        }
        // once a pause has settled, or while nothing is playing, there is nothing to draw
        let fresh = |t: Instant, s: f64| t.elapsed().as_secs_f64() < s;
        let film = plans.iter().any(|p| p.film);
        let shader = plans.iter().any(|p| p.shader);
        let moving = playing
            || fresh(self.moved, 1.2)
            || fresh(self.v.stir, 3.6)
            || self.twin.as_ref().is_some_and(|t| fresh(t.v.stir, 3.6))
            || fresh(self.pal_was.1, 0.7)
            || self.toast.as_ref().is_some_and(|t| fresh(t.1, 2.8))
            || self.was.is_some()
            || shader
            || plans.iter().any(|p| (have && Stage::idles(p.style)) || p.film)
            || self.diag[0]
            || (self.track.is_some() && self.done.is_none())
            || (self.done.is_some_and(|t| fresh(t, 8.2)) && !have);
        self.audio.want(!self.demo && playing && (shader || plans.iter().any(|p| Stage::hears(p.style)) || (have && self.set.on("HeldNotes", true))));
        if !moving && !self.dirty {
            return Ok(false);
        }
        self.dirty = false;
        let choice = self.set.int("GraphicsQuality", 0);
        let saver = self.set.on("BatterySaver", false);
        let mut cap = self.set.int("FrameRateLimit", 240) as f64;
        if cap >= 240.0 {
            cap = 0.0;
        }
        let low = |c: f64, m: f64| if c == 0.0 { m } else { c.min(m) };
        if choice == 1 || saver {
            cap = low(cap, 60.0);
        }
        if saver && !playing {
            cap = low(cap, 30.0);
        }
        self.fps = cap;
        let gap = self.frames.last.elapsed().as_secs_f64() * 1000.0;
        self.frames.last = Instant::now();
        let step = self.pace.beat(gap);
        let dt = (step / 1000.0).min(0.1);
        if playing {
            self.now += dt;
        }
        let q = if saver { 0.4 } else { self.quality.step(choice, gap, if cap > 0.0 { 1000.0 / cap } else { 16.7 }) };
        let lv = if self.demo {
            let t = self.now * 1000.0 % 520.0;
            let b = (-t / 104.0).exp() * 0.8;
            Level { bass: b, mid: b * 0.6, treb: b * 0.5, beat: b }
        } else {
            self.audio.level()
        };
        self.v.sc.feel(&lv, dt);
        if let Some(t) = &mut self.twin {
            t.v.sc.feel(&lv, dt);
        }
        let time = self.pace.at(1, self.t0.elapsed().as_secs_f64() * 1000.0, step, true) / 1000.0;
        let pal = self.shown();
        let clock = {
            let t = unsafe { GetLocalTime() };
            let d = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][t.wDayOfWeek as usize % 7];
            let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(t.wMonth as usize + 11) % 12];
            let hr = if self.set.on("PosterClock24", false) { format!("{:02}", t.wHour) } else { format!("{}", (t.wHour + 11) % 12 + 1) };
            (format!("{hr}:{:02}", t.wMinute), format!("{d} {} {m}", t.wDay))
        };
        let nudge = self.track.as_ref().and_then(|t| self.offs.get(&song_key(t))).copied().unwrap_or(0) as f64;
        let p = self.pace.at(0, self.clock.now() + self.set.num("TimingOffsetMs", 0.0) + nudge, step, playing);
        if have && playing && self.set.on("HeldNotes", true) && !self.demo {
            self.held.tick(&mut self.song, p, &self.audio);
        }
        if film {
            let s = if shown { (r.right as f64, r.bottom as f64) } else { twin.map_or((16.0, 9.0), |t| (t.0 .0 as f64, t.0 .1 as f64)) };
            self.reel.play(&self.g, self.track.as_ref(), &self.set, playing, s.0 / s.1);
        } else {
            self.reel.stop();
        }
        let n = Now { p, dt, time, q, lv, pal, clock, playing };
        // the second monitor first, without waiting for it: the main one keeps the time
        let mut seen = true;
        if let Some((size, k, _)) = twin {
            let mut t = self.twin.take().unwrap();
            self.g.swap_window(&mut t.surf);
            std::mem::swap(&mut self.v, &mut t.v);
            let ok = (|| -> Result<()> {
                if size != self.g.size.get() {
                    self.v.words = None;
                    self.v.scene = None;
                    self.g.resize(size.0, size.1)?;
                }
                self.view(&n, &side, size, k, true)?;
                if shown {
                    self.g.show();
                } else {
                    seen = self.g.present()?;
                }
                Ok(())
            })();
            std::mem::swap(&mut self.v, &mut t.v);
            self.g.swap_window(&mut t.surf);
            self.twin = Some(t);
            ok?;
        }
        if shown {
            self.view(&n, &main, (r.right as u32, r.bottom as u32), k, false)?;
        }
        if self.was.as_ref().is_some_and(|q| q.1.elapsed().as_secs_f64() > 0.7) {
            self.was = None;
            self.dirty = true;
        }
        if self.toast.as_ref().is_some_and(|t| t.1.elapsed().as_secs_f64() > 2.6) {
            self.toast = None;
            self.dirty = true;
        }
        // the words of the next few seconds, one a frame
        let from = self.song.words.partition_point(|w| w.a < p);
        self.g.warm(self.song.words[from..].iter().take(24).map(|w| w.t.as_str()));
        let ms = self.last.elapsed().as_secs_f64() * 1000.0;
        let f = &mut self.frames;
        f.n += 1;
        f.sum += ms;
        f.worst = f.worst.max(ms);
        f.gap = f.gap.max(gap);
        if self.diag[0] && f.from.elapsed().as_secs_f64() > 1.0 {
            let key = |id: &str| {
                keys::ACTIONS.iter().find(|a| a.id == id).map_or(String::new(), |a| keys::display(keys::of(&self.set, a)).replace(" + ", "+"))
            };
            let o = |b: bool| if b { "OFF" } else { "on" };
            f.text = format!("fps {:.1}   worst frame {:.0} ms   graphics {} {q:.2}\ndraw avg {:.2} ms   worst {:.2} ms   {}x{}\nbackground {:?}   style {:?}{}\n{} backgrounds {}   {} cover shadow {}\n{} word chips {}   {} lyrics {}", f.n as f64 / f.from.elapsed().as_secs_f64(), f.gap, if choice == 0 { "auto" } else { "fixed" }, f.sum / f.n as f64, f.worst, r.right, r.bottom, main.back, main.style, twin.map_or(String::new(), |_| format!("\nsecond monitor: {:?}   {:?}", side.back, side.style)), key("debug-backgrounds"), o(self.diag[1]), key("debug-shadow"), o(self.diag[2]), key("debug-chips"), o(self.diag[3]), key("debug-lyrics"), o(self.diag[4]));
            (f.n, f.sum, f.worst, f.gap, f.from) = (0, 0.0, 0.0, 0.0, Instant::now());
        }
        if !shown {
            return Ok(seen);
        }
        // a window that is covered up isn't waited for; with a second one still in view the frames keep coming
        let main = self.g.present()?;
        if !main && twin.is_some() {
            std::thread::sleep(Duration::from_millis(8));
        }
        Ok(main || twin.is_some())
    }
    /// Draws one window of lyrics, and leaves it ready to be shown.
    fn view(&mut self, n: &Now, pl: &Plan, r: (u32, u32), k: f64, second: bool) -> Result<()> {
        let Now { p, dt, time, q, lv, ref pal, ref clock, playing } = *n;
        let Plan { style, want, back, own, shader, film: video } = *pl;
        let (w, h) = (r.0 as f64 / k, r.1 as f64 / k);
        let have = !self.song.words.is_empty();
        if style != self.v.stage.style() {
            self.v.stage = Stage::new(style);
        }
        let c0 = pal[0].readable();
        let c1 = pal.get(1).map_or(c0.mix(Col::WHITE, 0.55), |c| c.readable());
        let light = style == Style::LiquidMetal && self.set.int("LiquidBackground", 0) == 1;
        let (title, artist) = self.track.as_ref().map_or((String::new(), String::new()), |t| (t.title.clone(), t.artist.clone()));
        self.ex.level = lv;
        self.ex.time = time;
        self.ex.playing = playing;
        self.ex.secs = self.track.as_ref().map_or(0.0, |t| t.secs);
        self.ex.quality = q;
        self.ex.sky = (pl.shader && back == Back::MilkyWay).then_some(self.v.sc.sky);
        self.ex.link = self.v.sc.link.clone();
        let x = Cx {
            song: &self.song,
            p,
            dt,
            now: self.now,
            w,
            h,
            c: [c0, c1, Col::hex(0xF2F2F4)],
            pal,
            chip: back != Back::Default && back != Back::Black && !own && !self.diag[3],
            bass: lv.bass,
            title: &title,
            artist: &artist,
            cover: self.look.as_ref().map(|l| &l.cover),
            clock,
            ribbon: self.set.int("DepthStyle", 0) == 1,
            dots: self.set.on("WaitingDotsInStyles", true),
            ex: &self.ex,
        };
        let g = &self.g;
        let sing = (have || own) && !self.diag[4];
        if sing {
            self.v.stage.prepare(g, &self.fx, &x, k);
        }
        let over = (back == Back::Afterglow && !own).then(|| self.reel.half(w, h, 50.0)).flatten();
        self.v.sc.under = over;
        let mut lit = false;
        // the aurora's lake and the drops of the rain show the words, so these are drawn first, apart
        let mirror = shader && matches!(back, Back::Aurora | Back::Rain);
        if shader {
            // scenes are drawn smaller and scaled up: they are soft, and the graphics card has far less to do
            let s = (back.lines(q) / r.1 as f64).min(1.0);
            let size = ((r.0 as f64 * s) as u32, (r.1 as f64 * s) as u32);
            if self.v.scene.as_ref().is_none_or(|t| (t.w, t.h) != size) {
                self.v.scene = Some(g.texture(size.0, size.1)?);
            }
            self.v.sc.shine = if sing { Stage::shine(style) } else { 0.0 };
            if mirror {
                if self.v.words.is_none() {
                    self.v.words = Some(g.texture(r.0, r.1)?);
                }
                g.begin(self.v.words.as_ref(), Some(Col::BLACK.a(0.0)));
                if sing {
                    self.v.stage.draw(&mut Cv::new(g, Mat::sc(k, k)), &x);
                }
                g.end()?;
            }
            lit = self.v.sc.shade(g, back, self.v.scene.as_ref().unwrap(), self.look.as_ref(), self.v.words.as_ref(), time, dt, &lv, &self.set, q);
        }
        g.begin(None, Some(if light { Col::hex(0xF4F4F5) } else { Col::BLACK }));
        let mut cv = Cv::new(g, Mat::sc(k, k));
        let shadow = !self.diag[2] && q > 0.5;
        if !own && !self.diag[1] {
            match back {
                Back::Album | Back::Animated => {
                    let a = self.was.as_ref().map_or(1.0, |q| sm(q.1.elapsed().as_secs_f64() / 0.7));
                    if let Some((o, _)) = &self.was {
                        album(&mut cv, o, w, h, 1.0, 50.0, shadow, 1.0);
                    }
                    if let Some(l) = &self.look {
                        let z = if video && !self.reel.playing() { 1.05 - 0.05 * (time * std::f64::consts::PI / 20.0).cos() } else { 1.0 };
                        if video && self.reel.playing() {
                            self.reel.film(&mut cv, l, w, h, 50.0, shadow);
                        } else {
                            album(&mut cv, l, w, h, a, 50.0, shadow, z);
                        }
                    }
                }
                Back::Default if self.set.on("GradientBackgroundEnabled", false) => soft_glow(&mut cv, w, h, pal, self.now),
                _ if shader && lit => {
                    // a moving cover plays under the afterglow, which is a see-through wash there
                    if let (Some(_), Some(l)) = (over, &self.look) {
                        self.reel.film(&mut cv, l, w, h, 50.0, false);
                    }
                    cv.image(&self.v.scene.as_ref().unwrap().bmp, 0.0, 0.0, w, h, 1.0);
                    self.v.sc.over(&mut cv, back, self.look.as_ref(), w, h, &self.set);
                }
                _ => {}
            }
        }
        if sing {
            if mirror {
                cv.image(&self.v.words.as_ref().unwrap().bmp, 0.0, 0.0, w, h, 1.0);
            } else {
                self.v.stage.draw(&mut cv, &x);
            }
        }
        if let Some(b) = self.reel.badge(self.track.as_ref()).filter(|_| video) {
            let tw = g.shape(Font::Ui, &b).w * 0.13;
            cv.rrect(w - 52.0 - tw, h - 54.0, tw + 24.0, 30.0, 8.0, Col::BLACK.a(0.67));
            cv.text(Font::Ui, &b, w - 40.0 - tw, h - 34.5, 13.0, Col::WHITE.a(0.8));
            self.dirty = true;
        }
        let ink = if light { Col::BLACK } else { Col::WHITE };
        if !have {
            let mut t = ("", 1.0);
            if self.track.is_none() {
                t.0 = "Waiting for music... (no track detected from Spotify/Windows)";
            } else if let Some(d) = self.done {
                let left = 8.0 - d.elapsed().as_secs_f64();
                if left > 0.0 {
                    t = ("No lyrics found for this song", left.min(1.0));
                }
            }
            if !t.0.is_empty() {
                let (y, s) = if style == Style::LiquidMetal { (h - 42.0, 18.0) } else { (h / 2.0 + 10.0, 28.0) };
                let s = f64::min(s, w * 0.9 / g.shape(Font::Pop, t.0).w * 100.0);
                cv.text_mid(Font::Pop, t.0, w / 2.0, y, s, ink.a(0.4 * t.1));
            }
            if self.track.is_some() && self.done.is_none() {
                // the pill that turns while the next song's words are found
                let tw = g.shape(Font::Pop, "Changing").w * 0.42;
                let pw = tw + 64.0 + 56.0;
                let (px, py) = ((w - pw) / 2.0, h / 2.0 - 46.0);
                cv.rrect(px, py, pw, 92.0, 16.0, Col::hex(0xF0E6D2));
                cv.text(Font::Pop, "Changing", px + 32.0, h / 2.0 + 14.0, 42.0, Col::hex(0x151515));
                cv.push(Mat::rot(time * 300.0 % 360.0).then(Mat::mv(px + tw + 66.0, h / 2.0)));
                for i in 0..22 {
                    let a = |i: i32| {
                        let a = i as f64 * 0.24;
                        (a.cos() * 13.0, a.sin() * 13.0)
                    };
                    cv.line(a(i), a(i + 1), 4.0, Col::hex(0x151515));
                }
                let e = 22.0 * 0.24f64;
                let (ex, ey) = (e.cos() * 13.0, e.sin() * 13.0);
                cv.line((ex, ey), (ex - 9.0, ey - 1.5), 4.0, Col::hex(0x151515));
                cv.line((ex, ey), (ex + 2.0, ey - 9.0), 4.0, Col::hex(0x151515));
                cv.pop();
            }
        }
        if !title.is_empty() && !Stage::has_card(style, &self.set, have) {
            let mut tx = 28.0;
            if let Some(l) = &self.look {
                cv.image_round(&l.cover, 28.0, 24.0, 56.0, 56.0, 10.0, 1.0);
                tx = 98.0;
            }
            cv.text(Font::Pop, &title, tx, 49.0, 18.0, ink);
            cv.text(Font::Ui, &artist, tx, 71.0, 14.0, ink.a(if light { 0.67 } else { 0.6 }));
        }
        let on = (1.0 - (self.v.stir.elapsed().as_secs_f64() - 3.0) / 0.4).clamp(0.0, 1.0);
        if on > 0.0 {
            cv.fade(on);
            let n = if want == Back::Default { 3 } else { 2 };
            for i in 0..n {
                let bx = w - 48.0 - 50.0 * i as f64;
                let hot = (self.v.mouse.0 - bx).hypot(self.v.mouse.1 - 44.0) < 21.0;
                cv.dot(bx, 44.0, 20.0, 20.0, Col::hex(0x202027).a(0.85));
                cv.ring(bx, 44.0, 20.0, 20.0, 1.0, Col::WHITE.a(if hot { 0.5 } else { 0.15 }));
                match i {
                    0 => {
                        for a in 0..8 {
                            cv.push(Mat::rot(a as f64 * 45.0).then(Mat::mv(bx, 44.0)));
                            cv.rect(-1.7, -8.5, 3.4, 4.0, Col::WHITE);
                            cv.pop();
                        }
                        cv.ring(bx, 44.0, 4.6, 4.6, 2.6, Col::WHITE);
                    }
                    1 => {
                        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                            let (px, py) = (bx + a * 7.0, 44.0 + b * 7.0);
                            cv.line((px, py + b), (px, py - b * 4.5), 2.0, Col::WHITE);
                            cv.line((px + a, py), (px - a * 4.5, py), 2.0, Col::WHITE);
                        }
                    }
                    _ => {
                        cv.ring(bx, 44.0, 7.5, 7.5, 1.6, Col::WHITE);
                        cv.clip(bx, 30.0, 10.0, 28.0);
                        cv.dot(bx, 44.0, 7.5, 7.5, Col::WHITE);
                        cv.unclip();
                    }
                }
            }
            cv.unfade();
        }
        if let Some((t, at, _)) = self.toast.as_ref().filter(|t| t.2 == second) {
            let q = at.elapsed().as_secs_f64();
            let a = (q / 0.12).min(1.0) * (1.0 - (q - 2.2) / 0.3).clamp(0.0, 1.0);
            let tw = g.shape(Font::Ui, t).w * 0.15;
            cv.fade(a);
            cv.rrect((w - tw) / 2.0 - 18.0, h - 74.0, tw + 36.0, 38.0, 19.0, Col::hex(0x18181D).a(0.9));
            cv.text_mid(Font::Ui, t, w / 2.0, h - 50.0, 15.0, Col::WHITE.a(0.9));
            cv.unfade();
        }
        if self.diag[0] && !second {
            for (i, l) in self.frames.text.lines().enumerate() {
                let t = g.label(l, 14.0, 400, 0.0);
                cv.rect(28.0, 100.0 + i as f64 * 20.0, t.w + 16.0, 20.0, Col::BLACK.a(0.8));
                cv.label(&t, 36.0, 100.5 + i as f64 * 20.0, Col::hex(0x7CFF7C));
            }
        }
        g.end()?;
        Ok(())
    }
}
fn first_guess(name: &str) -> i64 {
    let n = name.to_lowercase();
    if ["bluetooth", "hands-free", "airpods", "buds", "wh-1000", "wf-1000", "headset"].iter().any(|k| n.contains(k)) {
        -200
    } else {
        0
    }
}
#[allow(dead_code)]
fn _f() -> PathBuf {
    folder()
}
