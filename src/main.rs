#![windows_subsystem = "windows"]
//! Lyriq: the words of whatever is playing, on the whole screen, in time.
mod app;
mod art;
mod audio;
mod check;
mod cider;
mod constellation;
mod covers;
mod fetch;
mod film;
mod flow;
mod focus;
mod gfx;
mod held;
mod keys;
mod kinetic;
mod king;
mod liquid;
mod lyrics;
mod maps;
mod media;
mod messages;
mod net;
mod poster;
mod prefs;
mod rain;
mod scene;
mod settings;
mod setup;
mod shows;
mod song;
mod spotify;
mod studio;
mod styles;
mod tune;
mod ui;
mod vibe;
mod win;
mod words;

/// Notes for when something goes wrong: %LocalAppData%\Lyriq\lyriq-rust.log, started afresh on every run.
pub fn log(s: &str) {
    use std::io::Write;
    static F: std::sync::OnceLock<Option<std::sync::Mutex<std::fs::File>>> = std::sync::OnceLock::new();
    let f = F.get_or_init(|| {
        let _ = std::fs::create_dir_all(settings::folder());
        std::fs::File::create(settings::folder().join("lyriq-rust.log")).ok().map(std::sync::Mutex::new)
    });
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    eprintln!("{s}");
    if let Some(f) = f {
        let _ = writeln!(f.lock().unwrap(), "{:02}:{:02}:{:02} {s}", t.wHour, t.wMinute, t.wSecond);
    }
}

fn main() {
    std::panic::set_hook(Box::new(|i| log(&format!("stopped: {i}"))));
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    if setup::is_setup() && a.is_empty() {
        return setup::run(false);
    }
    match a.first().map(String::as_str) {
        Some("--setup") => setup::run(false),
        Some("--uninstall") => {
            if a.get(1).is_some_and(|q| q == "--quiet") {
                setup::remove(false);
                setup::sweep();
            } else {
                setup::run(true)
            }
        }
        Some("--tune") => crate::tune::write(&a[1]),
        Some("--self-test") => {
            for (n, ok) in lyrics::test()
                .into_iter()
                .chain(media::test())
                .chain(audio::test())
                .chain(art::test())
                .chain(keys::test())
                .chain(words::test())
                .chain(held::test())
                .chain(fetch::test())
                .chain(spotify::test())
                .chain(maps::test())
                .chain(messages::test())
                .chain(king::test())
                .chain(liquid::test())
            {
                println!("{} {n}", if ok { "ok  " } else { "FAIL" });
            }
        }
        Some("--fetch") => match net::get(&a[1], "X-Test: yes\r\n") {
            Some((c, b)) => println!("{c} {} bytes: {}", b.len(), String::from_utf8_lossy(&b[..b.len().min(120)])),
            None => println!("no answer"),
        },
        Some("--sheet") => {
            if let Err(e) = check::sheet(&a[1..]) {
                println!("{e}");
            }
        }
        _ => {
            if let Err(e) = app::run(&a) {
                log(&format!("couldn't start: {e}"));
                app::say(&format!("Lyriq couldn't start on this PC's graphics.\n\n{e}"));
            }
        }
    }
}
