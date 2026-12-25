//! The installer. LyriqSetup.exe is the app itself with a mark at its end: started like that it copies itself, without the mark, to where
//! programs live, makes the shortcuts, and tells Windows how to take it away again. Nothing needs an administrator.

use crate::{app, art, audio::Level, check, gfx::*, prefs, scene::*, settings::Settings, song::*, styles::*, tune, win};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{atomic::Ordering::Relaxed, mpsc::*};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Registry::*, Threading::*};
use windows::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

const MARK: &[u8] = b"<<lyriq-setup-1>>";
const W: f64 = 900.0;
const H: f64 = 560.0;
const UNINSTALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Lyriq";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn is_setup() -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let end = || -> std::io::Result<Vec<u8>> {
        let mut f = std::fs::File::open(std::env::current_exe()?)?;
        f.seek(SeekFrom::End(-(MARK.len() as i64)))?;
        let mut b = vec![];
        f.read_to_end(&mut b)?;
        Ok(b)
    };
    end().is_ok_and(|b| b == MARK)
}

// ---------------------------------------------------------------- the work

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Programs").join("Lyriq")
}
fn known(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}
fn links() -> [Option<PathBuf>; 2] {
    [&FOLDERID_Programs, &FOLDERID_Desktop].map(|f| known(f).map(|p| p.join("Lyriq.lnk")))
}
fn link(at: &PathBuf, exe: &PathBuf) -> Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe.as_os_str()))?;
        l.SetWorkingDirectory(&HSTRING::from(home().as_os_str()))?;
        l.SetDescription(w!("Lyrics for whatever is playing"))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true)
    }
}
fn reg(key: &str, name: &str, v: &str) -> bool {
    let b: Vec<u16> = v.encode_utf16().chain([0]).collect();
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(b.as_ptr() as _), b.len() as u32 * 2).is_ok()
    }
}
fn unreg(key: &str, name: &str) {
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name));
    }
}
/// Ends the installed Lyriq if it is running, so that its file can be replaced or removed.
fn end_running() {
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL {
        let mut c = [0u16; 32];
        let n = GetClassNameW(h, &mut c) as usize;
        if String::from_utf16_lossy(&c[..n]) == "LyriqWindow" {
            let mut id = 0;
            GetWindowThreadProcessId(h, Some(&mut id));
            (*(l.0 as *mut Vec<u32>)).push(id);
        }
        true.into()
    }
    let mut v: Vec<u32> = vec![];
    let want = home().join("Lyriq.exe").to_string_lossy().to_lowercase();
    unsafe {
        let _ = EnumWindows(Some(one), LPARAM(&mut v as *mut _ as isize));
        for id in v {
            let Ok(p) = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, id) else { continue };
            let mut b = [0u16; 1024];
            let mut n = 1024;
            if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok()
                && String::from_utf16_lossy(&b[..n as usize]).to_lowercase() == want
            {
                let _ = TerminateProcess(p, 0);
                WaitForSingleObject(p, 4000);
            }
            let _ = CloseHandle(p);
        }
    }
}
fn install(desktop: bool, start: bool) -> std::result::Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    let mut b = std::fs::read(std::env::current_exe().map_err(e)?).map_err(e)?;
    if b.ends_with(MARK) {
        b.truncate(b.len() - MARK.len());
    }
    let dir = home();
    std::fs::create_dir_all(&dir).map_err(e)?;
    let (exe, new) = (dir.join("Lyriq.exe"), dir.join("Lyriq.exe.new"));
    std::fs::write(&new, &b).map_err(e)?;
    end_running();
    // the file can stay locked for a moment after the program has ended
    let mut r = std::fs::rename(&new, &exe);
    for _ in 0..20 {
        if r.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
        r = std::fs::rename(&new, &exe);
    }
    if r.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    r.map_err(e)?;
    let [menu, desk] = links();
    if let Some(m) = &menu {
        link(m, &exe).map_err(|e| e.message())?;
    }
    if let Some(d) = &desk {
        if desktop {
            let _ = link(d, &exe);
        } else {
            let _ = std::fs::remove_file(d);
        }
    }
    let q = format!("\"{}\"", exe.display());
    if start {
        reg(RUN, "Lyriq", &q);
    } else {
        unreg(RUN, "Lyriq");
    }
    for (k, v) in [
        ("DisplayName", "Lyriq".to_string()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
        ("Publisher", "Vernon".to_string()),
        ("DisplayIcon", exe.display().to_string()),
        ("InstallLocation", dir.display().to_string()),
        ("UninstallString", format!("{q} --uninstall")),
        ("QuietUninstallString", format!("{q} --uninstall --quiet")),
    ] {
        reg(UNINSTALL, k, &v);
    }
    unsafe {
        for (k, v) in [(w!("NoModify"), 1u32), (w!("NoRepair"), 1), (w!("EstimatedSize"), b.len() as u32 / 1024)] {
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL), k, REG_DWORD.0, Some(&v as *const _ as _), 4);
        }
    }
    Ok(())
}
/// Takes Lyriq away; its settings and saved lyrics only if asked to.
pub fn remove(data: bool) {
    end_running(); // this window is of another class, so it doesn't end itself
    let exe = home().join("Lyriq.exe");
    for l in links().into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    unreg(RUN, "Lyriq");
    unreg("Software\\Microsoft\\DirectX\\UserGpuPreferences", &exe.to_string_lossy());
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL));
    }
    if data {
        let _ = std::fs::remove_dir_all(crate::settings::folder());
        let _ = std::fs::remove_dir_all(app::roaming());
    }
}
/// Deletes the program's file. A running program can't do that to itself, so it is left to a command that keeps trying until this one has ended.
pub fn sweep() {
    use std::os::windows::process::CommandExt;
    let (d, exe) = (home(), home().join("Lyriq.exe"));
    let line = format!(
        "/d /c for /l %i in (1,1,60) do (ping -n 2 127.0.0.1 >nul & del /f /q \"{0}\" & if not exist \"{0}\" (rmdir \"{1}\" & exit))",
        exe.display(),
        d.display()
    );
    let _ = std::process::Command::new("cmd").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(0x0800_0000).spawn();
}

// ---------------------------------------------------------------- the window

#[derive(Default)]
struct Hands {
    at: (f64, f64),
    down: bool,
    clicks: Vec<(f64, f64)>,
    keys: Vec<u16>,
    close: bool,
}
thread_local! { static IN: RefCell<Hands> = RefCell::default(); }

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let k = app::scale(h);
    let xy = || ((l.0 & 0xFFFF) as i16 as f64 / k, (l.0 >> 16 & 0xFFFF) as i16 as f64 / k);
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_CLOSE => {
            IN.with_borrow_mut(|i| i.close = true);
            return LRESULT(0);
        }
        // the upper part moves the window, except for the two buttons in its corner
        WM_NCHITTEST => {
            let mut p = POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: (l.0 >> 16 & 0xFFFF) as i16 as i32 };
            let _ = ScreenToClient(h, &mut p);
            let (x, y) = (p.x as f64 / k, p.y as f64 / k);
            return LRESULT(if y < 330.0 && !(x > W - 110.0 && y < 60.0) { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_NCLBUTTONDBLCLK => return LRESULT(0),
        WM_MOUSEMOVE => IN.with_borrow_mut(|i| i.at = xy()),
        WM_NCMOUSEMOVE => IN.with_borrow_mut(|i| i.at = (-99.0, -99.0)),
        WM_LBUTTONDOWN => IN.with_borrow_mut(|i| (i.at, i.down) = (xy(), true)),
        WM_LBUTTONUP => IN.with_borrow_mut(|i| {
            if std::mem::take(&mut i.down) {
                i.clicks.push(xy());
            }
        }),
        WM_KEYDOWN => IN.with_borrow_mut(|i| i.keys.push(w.0 as u16)),
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Ask,
    Work,
    Done,
    Failed,
}
/// The lines on the sign, sung over and over.
fn sung(lines: &[&str]) -> Song {
    let mut at = 500.0;
    let v = lines
        .iter()
        .map(|l| {
            let ws: Vec<&str> = l.split(' ').collect();
            let a = at;
            let words = ws
                .iter()
                .map(|w| {
                    let d = 260.0 + 70.0 * w.len() as f64;
                    let q = Word { t: w.to_string(), a: at, b: at + d * 0.92 };
                    at += d;
                    q
                })
                .collect();
            at += 2700.0;
            Line { a, b: at - 2750.0, words }
        })
        .collect();
    Song::new(v, at + 400.0)
}

pub fn run(gone: bool) {
    if let Err(e) = show(gone) {
        crate::log(&format!("setup: {e}"));
        // no graphics to draw the window with: the same thing with plain questions
        let ask = if gone { w!("Remove Lyriq from this PC? Your settings and saved lyrics stay.") } else { w!("Install Lyriq on this PC?") };
        unsafe {
            if MessageBoxW(None, ask, w!("Lyriq"), MB_YESNO | MB_ICONQUESTION) == IDYES {
                if gone {
                    remove(false);
                    sweep();
                } else if let Err(e) = install(true, false) {
                    app::say(&format!("Lyriq couldn't be installed.\n\n{e}"));
                }
            }
        }
    }
}
fn show(gone: bool) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("LyriqSetup"),
            ..Default::default()
        });
        let title = if gone { w!("Remove Lyriq") } else { w!("Lyriq Setup") };
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("LyriqSetup"),
            title,
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
            100,
            100,
            100,
            100,
            None,
            None,
            Some(inst),
            None,
        )?;
        let all = win::screens();
        if let Some(s) = all.iter().find(|s| s.main).or(all.first()) {
            // first onto the main screen, then as big as that one's scale makes it
            let _ = SetWindowPos(hwnd, None, s.work.left + 100, s.work.top + 100, 100, 100, SWP_NOZORDER);
            let k = app::scale(hwnd);
            let (w, h) = ((W * k) as i32, (H * k) as i32);
            let _ = SetWindowPos(hwnd, None, (s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2, w, h, SWP_NOZORDER);
        }
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
        let r = draw(hwnd, gone);
        let _ = DestroyWindow(hwnd);
        r
    }
}
fn draw(hwnd: HWND, gone: bool) -> Result<()> {
    let g = Gfx::new()?;
    let fx = Fx::new(&g).map_err(|e| Error::new(E_FAIL, e))?;
    let mut sc = Scenes::new(&g)?;
    let mut stage = Stage::new(Style::Ripple);
    let cover = check::made_up(1);
    let look = Look::new(&g, &cover, &art::backdrop(&cover, 0.65, W / H, false))?;
    let pal = [Col::WHITE, Col::hex(0x7CF5CF), Col::hex(0xFFE9A8)];
    let k = app::scale(hwnd);
    let size = ((W * k) as u32, (H * k) as u32);
    g.attach(hwnd, size.0, size.1)?;
    let (scene, words) = (g.texture(size.0, size.1)?, g.texture(size.0, size.1)?);
    let hello: &[&str] =
        if gone { &["Leaving so soon?", "Thanks for singing along"] } else { &["This is Lyriq", "Your music, word by word", "Turn it up"] };
    let mut song = sung(hello);
    let mut from = Instant::now();
    let music = tune::Player::start();
    let set = Settings::default();
    let mut ex_set = Settings::default();
    ex_set.set("EmojisEnabled", false);
    let mut ex = Extra { set: ex_set, glow: look.glow, quality: 1.0, playing: true, secs: 60.0, ..Default::default() };
    let clock = Default::default();
    let accent = Col::hex(0x7CF5CF);
    let ink = Col::hex(0x06161A);
    let (mut desktop, mut start, mut data) = (true, false, false);
    let mut step = Step::Ask;
    let mut why = String::new();
    let (tx, rx) = channel();
    let (t0, mut last) = (Instant::now(), Instant::now());
    let (mut began, mut bar, mut result) = (Instant::now(), 0.0f64, None);
    let mut glow = [0.0f64; 6];
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    loop {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        let (at, down, clicks, keys, close) =
            IN.with_borrow_mut(|i| (i.at, i.down, std::mem::take(&mut i.clicks), std::mem::take(&mut i.keys), std::mem::take(&mut i.close)));
        let dt = last.elapsed().as_secs_f64().min(0.1);
        last = Instant::now();
        let time = t0.elapsed().as_secs_f64();

        // what can be clicked: x, y, width, height
        let big = (W / 2.0 - 130.0, 398.0, 260.0, 54.0);
        let boxes = if gone {
            [(W / 2.0 - 180.0, 474.0, 360.0, 30.0), (0.0, 0.0, 0.0, 0.0)]
        } else {
            [(W / 2.0 - 228.0, 474.0, 200.0, 30.0), (W / 2.0 + 30.0, 474.0, 200.0, 30.0)]
        };
        let spots = [big, boxes[0], boxes[1], (W - 100.0, 14.0, 36.0, 36.0), (W - 54.0, 14.0, 36.0, 36.0)];
        let on = |p: (f64, f64), i: usize| {
            let r = spots[i];
            p.0 >= r.0 && p.0 < r.0 + r.2 && p.1 >= r.1 && p.1 < r.1 + r.3 && (i > 2 || step != Step::Work) && (i == 0 || i > 2 || step == Step::Ask)
        };
        for (i, v) in glow.iter_mut().enumerate().take(5) {
            *v += (on(at, i) as i32 as f64 - *v) * (dt * 14.0).min(1.0);
        }
        let mut hit: Option<usize> = clicks.iter().find_map(|c| (0..5).find(|i| on(*c, *i)));
        for v in keys {
            match VIRTUAL_KEY(v) {
                VK_RETURN if step != Step::Work => hit = Some(0),
                VK_ESCAPE if step != Step::Work => hit = Some(4),
                VK_M => hit = Some(3),
                _ => {}
            }
        }
        if close {
            hit = Some(4);
        }
        match hit {
            Some(0) if step == Step::Done => {
                if !gone {
                    let _ = std::process::Command::new(home().join("Lyriq.exe")).current_dir(home()).spawn();
                }
                break;
            }
            Some(0) => {
                (step, began, bar, result) = (Step::Work, Instant::now(), 0.0, None);
                (song, from) = (sung(&[if gone { "Packing up" } else { "Tuning in" }]), Instant::now());
                let tx = tx.clone();
                std::thread::spawn(move || {
                    unsafe {
                        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                    }
                    let _ = tx.send(if gone {
                        remove(data);
                        Ok(())
                    } else {
                        install(desktop, start)
                    });
                });
            }
            Some(1) if gone => data = !data,
            Some(1) => desktop = !desktop,
            Some(2) if !gone => start = !start,
            Some(3) => {
                music.on.fetch_xor(true, Relaxed);
            }
            Some(4) if step != Step::Work => break,
            _ => {}
        }
        if step == Step::Work {
            if let Ok(r) = rx.try_recv() {
                result = Some(r);
            }
            // most of the way while it works, the rest when it has worked; slowly enough to be seen
            let to = if result.is_some() { 1.0 } else { 0.8 };
            bar += (to - bar) * (dt * 2.6).min(1.0);
            if began.elapsed().as_secs_f64() > 1.8 && bar > 0.985 {
                match result.take() {
                    Some(Err(e)) => {
                        crate::log(&format!("setup: {e}"));
                        (step, why) = (Step::Failed, e);
                        song = sung(&["That didn't work"]);
                    }
                    _ => {
                        step = Step::Done;
                        song = sung(if gone { &["See you around"] } else { &["Ready when you are", "Press play"] });
                    }
                }
                from = Instant::now();
            }
        }

        let long = song.lines.last().map_or(1000.0, |l| l.b) + 2900.0;
        let mut p = from.elapsed().as_secs_f64() * 1000.0;
        if p > long {
            from = Instant::now();
            p = 0.0;
        }
        let beat = (0.5 + 0.5 * (time * 0.7).sin()) * 0.25;
        let lv = Level { bass: beat, mid: beat, treb: beat * 0.5, beat: 0.0 };
        (ex.level, ex.time) = (lv, time);
        let x = Cx {
            song: &song,
            p,
            dt,
            now: time,
            w: W,
            h: H,
            c: [pal[0], pal[1], pal[2]],
            pal: &pal,
            chip: false,
            bass: beat,
            title: "Lyriq",
            artist: "",
            cover: Some(&look.cover),
            clock: &clock,
            ribbon: false,
            dots: false,
            ex: &ex,
        };
        stage.prepare(&g, &fx, &x, k);
        sc.feel(&lv, dt);
        sc.shine = 0.0;
        g.begin(Some(&words), Some(Col::BLACK.a(0.0)));
        // the sign hangs above the buttons, a good deal bigger than in the app
        stage.draw(&mut Cv::new(&g, Mat::mv(-W / 2.0, -H / 2.0).then(Mat::sc(0.78, 0.78)).then(Mat::mv(W / 2.0, 205.0)).then(Mat::sc(k, k))), &x);
        g.end()?;
        let ready = sc.shade(&g, Back::Aurora, &scene, Some(&look), Some(&words), time, dt, &lv, &set, 1.0);

        g.begin(None, Some(Col::hex(0x06161A)));
        let mut cv = Cv::new(&g, Mat::sc(k, k));
        if ready {
            cv.image(&scene.bmp, 0.0, 0.0, W, H, (time / 1.2).min(1.0));
        }
        cv.image(&words.bmp, 0.0, 0.0, W, H, 1.0);
        cv.rrect_grad(0.0, 300.0, W, H - 300.0, 0.0, 0.0, &[(0.0, ink.a(0.0)), (0.35, ink.a(0.8)), (1.0, ink.a(0.96))]);
        cv.text(Font::Pop, "Lyriq", 28.0, 42.0, 20.0, Col::WHITE);
        cv.text(Font::Ui, env!("CARGO_PKG_VERSION"), 92.0, 42.0, 14.0, Col::WHITE.a(0.75));

        // the speaker and the cross
        let on = music.on.load(Relaxed);
        for (i, cx) in [(3, W - 82.0), (4, W - 36.0)] {
            cv.dot(cx, 32.0, 18.0, 18.0, Col::BLACK.a(0.28 + 0.25 * glow[i]));
            let c = Col::WHITE.a(0.75 + 0.25 * glow[i]);
            if i == 4 {
                cv.line((cx - 5.5, 26.5), (cx + 5.5, 37.5), 1.8, c);
                cv.line((cx + 5.5, 26.5), (cx - 5.5, 37.5), 1.8, c);
            } else {
                // four bars that dance while the music plays
                for b in 0..4 {
                    let h = if on { 5.0 + 6.0 * (0.5 + 0.5 * (time * (2.1 + b as f64 * 0.6) + b as f64 * 1.7).sin()) } else { 2.5 };
                    cv.rrect(cx - 8.0 + b as f64 * 4.4, 32.0 - h / 2.0 - 0.5, 2.6, h + 1.0, 1.3, c);
                }
                if !on {
                    cv.line((cx - 9.0, 41.0), (cx + 9.0, 23.0), 1.8, c);
                }
            }
        }
        if step == Step::Work {
            let (x, y, w) = (W / 2.0 - 190.0, 422.0, 380.0);
            cv.rrect(x, y, w, 8.0, 4.0, Col::WHITE.a(0.16));
            cv.rrect(x, y, (w * bar).max(8.0), 8.0, 4.0, accent);
            cv.tinted(x + w * bar, y + 4.0, 30.0, accent, 0.5);
            cv.text_mid(Font::Ui, if gone { "Removing Lyriq" } else { "Installing Lyriq" }, W / 2.0, 466.0, 17.0, Col::WHITE.a(0.92));
        } else {
            let press = if down && glow[0] > 0.5 { 1.0 } else { 0.0 };
            let (x, y, w, h) = (big.0 + press, big.1 + press, big.2 - press * 2.0, big.3 - press * 2.0);
            cv.tinted(W / 2.0, y + h / 2.0, 190.0, accent, 0.16 + 0.16 * glow[0]);
            cv.rrect(x, y, w, h, h / 2.0, accent.mix(Col::WHITE, 0.22 * glow[0]));
            let t = match (step, gone) {
                (Step::Ask, false) => "Install Lyriq",
                (Step::Ask, true) => "Remove Lyriq",
                (Step::Done, false) => "Open Lyriq",
                (Step::Done, true) => "Close",
                _ => "Try again",
            };
            cv.text_mid(Font::Pop, t, W / 2.0, y + h / 2.0 + 7.0, 20.0, ink);
        }
        if step == Step::Ask {
            let list: &[(&str, bool)] = if gone {
                &[("Delete my settings and saved lyrics too", data)]
            } else {
                &[("Desktop shortcut", desktop), ("Start with Windows", start)]
            };
            for (i, (t, v)) in list.iter().enumerate() {
                let (x, y) = (boxes[i].0 + 6.0, boxes[i].1 + 5.0);
                cv.rrect(x, y, 20.0, 20.0, 6.0, if *v { accent } else { Col::WHITE.a(0.10 + 0.10 * glow[i + 1]) });
                if *v {
                    cv.line((x + 5.0, y + 10.2), (x + 8.7, y + 14.0), 2.2, ink);
                    cv.line((x + 8.2, y + 14.0), (x + 15.0, y + 6.6), 2.2, ink);
                } else {
                    cv.rring(x + 0.75, y + 0.75, 18.5, 18.5, 5.5, 1.5, Col::WHITE.a(0.4));
                }
                cv.text(Font::Ui, t, x + 30.0, y + 16.0, 17.0, Col::WHITE.a(0.92 + 0.08 * glow[i + 1]));
            }
        }
        let foot = match (step, gone) {
            (Step::Ask, false) => "No administrator needed. Remove it any time in Windows Settings.".to_string(),
            (Step::Ask, true) => "Without the tick, your settings and lyrics stay for the next time.".into(),
            (Step::Done, false) => "It is in your Start menu. Play some music and it finds the words by itself.".into(),
            (Step::Done, true) => "Lyriq is gone from this PC.".into(),
            (Step::Failed, _) => why.chars().take(95).collect(),
            _ => String::new(),
        };
        cv.text_mid(Font::Ui, &foot, W / 2.0, 534.0, 15.0, Col::WHITE.a(0.82));
        g.end()?;
        if !g.present()? {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    // the music fades with the window
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
    drop(music);
    if gone && step == Step::Done {
        sweep();
    }
    std::thread::sleep(Duration::from_millis(900));
    Ok(())
}
