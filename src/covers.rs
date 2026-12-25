//! "Manage animated covers": which film belongs to which album.

use crate::{
    app::{self, Got, In},
    fetch,
    gfx::*,
    keys,
    lyrics::Track,
    settings::Settings,
    ui::*,
    win,
};
use std::sync::mpsc::Sender;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

pub struct Window {
    pub hwnd: HWND,
    ui: Ui,
    surf: Surface,
    last: Instant,
    t0: Instant,
    quiet: u32,
    link: bool,
}
impl Window {
    pub fn open(g: &Gfx, owner: HWND, t: Option<&Track>, set: &Settings) -> Result<Window> {
        let k = app::scale(owner);
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(owner, &mut r);
        }
        let (w, h) = ((640.0 * k) as i32, (760.0 * k) as i32);
        let (x, y) = ((r.left + r.right - w) / 2, ((r.top + r.bottom - h) / 2).max(0));
        let hwnd = app::window(
            w!("LyriqCovers"),
            w!("Animated Artwork Videos"),
            Some(owner),
            RECT { left: x, top: y, right: x + w, bottom: y + h },
            (460, 420),
        )?;
        let mut ui = Ui::new(include_str!("../assets/covers.xaml"));
        ui.accent = Col::hex(0x8B8CFF);
        if let Some(t) = t {
            let a = if t.album.trim().is_empty() { &t.title } else { &t.album };
            ui.write("ArtistBox", &t.artist);
            ui.write("AlbumBox", a);
            ui.write("CurrentTrackHint", &format!("Currently playing: {} \u{2014} {a} (pre-filled below)", t.artist));
        } else {
            ui.write("CurrentTrackHint", "Nothing is playing right now -- fill in the artist and album/title manually.");
        }
        let mut c = RECT::default();
        unsafe {
            GetClientRect(hwnd, &mut c)?;
        }
        let mut surf = Surface::default();
        g.swap_window(&mut surf);
        let ok = g.attach(hwnd, c.right as u32, c.bottom as u32);
        g.swap_window(&mut surf);
        ok?;
        let n = Instant::now();
        let mut s = Window { hwnd, ui, surf, last: n, t0: n, quiet: 0, link: false };
        s.list(set);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        Ok(s)
    }
    fn list(&mut self, set: &Settings) {
        let l = self.ui.id("EntriesList");
        self.ui.clear(l);
        for (k, v) in set.map("AnimatedArtworkVideos").into_iter().flatten() {
            let (a, b) = k.split_once('|').unwrap_or((k, ""));
            self.ui.add(l, &format!("<Border Background=\"#202020\" CornerRadius=\"6\" Padding=\"10\" Margin=\"0,0,0,8\"><Grid><Grid.ColumnDefinitions><ColumnDefinition Width=\"*\"/><ColumnDefinition Width=\"Auto\"/></Grid.ColumnDefinitions><StackPanel><TextBlock FontWeight=\"Bold\" Foreground=\"#EEEEEE\" Wrap=\"1\" Text=\"{} \u{2014} {}\"/><TextBlock Text=\"{}\" Foreground=\"#777777\" FontSize=\"11\" Wrap=\"1\"/></StackPanel><Button Grid.Column=\"1\" Content=\"Remove\" Padding=\"8,3\" VerticalAlignment=\"Center\" Tag=\"{}\" Click=\"OnRemove\"/></Grid></Border>", esc(a), esc(b), esc(v.as_str().unwrap_or("")), esc(k)));
        }
        self.quiet = 0;
    }
    pub fn say(&mut self, t: &str) {
        self.ui.write("StatusText", t);
        self.quiet = 0;
    }
    pub fn done(&mut self, _k: &str, ok: bool, set: &Settings) {
        for n in ["AddButton", "FetchFromUrlButton"] {
            let i = self.ui.id(n);
            self.ui.els[i].enabled = true;
        }
        if ok {
            self.ui.write(if self.link { "AppleMusicUrlBox" } else { "VideoPathBox" }, "");
            self.say("Saved.");
            self.list(set);
        } else {
            self.say(if self.link {
                "Couldn't get an animated cover from that link. Check %LocalAppData%\\Lyriq\\lyriq-rust.log for details."
            } else {
                "Couldn't convert that file. Check %LocalAppData%\\Lyriq\\lyriq-rust.log for details, or try a different file."
            });
        }
    }
    /// True when the window has been closed.
    pub fn frame(&mut self, g: &Gfx, input: Vec<In>, set: &mut Settings, tx: &Sender<Got>, main: isize) -> bool {
        let k = app::scale(self.hwnd);
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let dt = self.last.elapsed().as_secs_f64().min(0.1);
        self.last = Instant::now();
        let mut close = false;
        if !input.is_empty() {
            self.quiet = 0;
        }
        for i in input {
            match i {
                In::Move(x, y) => self.ui.moved(x / k, y / k),
                In::Down => self.ui.press(g),
                In::Up => self.ui.release(),
                In::Wheel(d) => self.ui.wheel(d),
                In::Char(c) => self.ui.typed(c),
                In::Close => close = true,
                In::Key(v) => {
                    let (c, _, s) = keys::held();
                    let v = VIRTUAL_KEY(v);
                    if !self.ui.key(g, v, c, s) && v == VK_ESCAPE {
                        close = true;
                    }
                }
                _ => {}
            }
        }
        for e in std::mem::take(&mut self.ui.events) {
            let Ev::Click(id) = e else { continue };
            let c = self.ui.els[id].click.clone();
            let (a, b) = (self.ui.text("ArtistBox").trim().to_string(), self.ui.text("AlbumBox").trim().to_string());
            match c.as_str() {
                "OnClose" => close = true,
                "OnBrowseVideo" => {
                    if let Some(p) = win::choose_video(self.hwnd) {
                        self.ui.write("VideoPathBox", &p);
                    }
                }
                "OnRemove" => {
                    let k = self.ui.els[id].tag.clone();
                    let mut m = set.map("AnimatedArtworkVideos").cloned().unwrap_or_default();
                    m.remove(&k);
                    set.set("AnimatedArtworkVideos", serde_json::Value::Object(m));
                    set.save("AnimatedArtworkVideos");
                    self.list(set);
                    break;
                }
                "OnAdd" | "OnFetchFromAppleMusicUrl" => {
                    let link = c != "OnAdd";
                    let from = self.ui.text(if link { "AppleMusicUrlBox" } else { "VideoPathBox" }).trim().to_string();
                    if a.is_empty() || b.is_empty() || from.is_empty() {
                        self.say(if link {
                            "Fill in artist and album/title above, then paste the Apple Music link."
                        } else {
                            "Fill in artist, album/title, and a video file first."
                        });
                        continue;
                    }
                    self.link = link;
                    for n in ["AddButton", "FetchFromUrlButton"] {
                        let i = self.ui.id(n);
                        self.ui.els[i].enabled = false;
                    }
                    self.say("Starting...");
                    let (tx, q) = (tx.clone(), set.int("ArtworkQuality", 1));
                    std::thread::spawn(move || {
                        let wake = || unsafe {
                            let _ = PostMessageW(Some(HWND(main as _)), WM_NULL, WPARAM(0), LPARAM(0));
                        };
                        let say = |s: String| {
                            let _ = tx.send(Got::Note(s));
                            wake();
                        };
                        let r = if link { fetch::from_link(&from, &a, &b, q, &say) } else { fetch::from_file(&from, &a, &b, q, &say) };
                        let _ = tx.send(Got::Video(fetch::key(&a, &b), r.map(|p| p.to_string_lossy().into_owned())));
                        wake();
                    });
                }
                _ => {}
            }
        }
        if close {
            g.swap_window(&mut self.surf);
            g.detach();
            g.swap_window(&mut self.surf);
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            return true;
        }
        if r.right < 8 || r.bottom < 8 {
            return false;
        }
        g.swap_window(&mut self.surf);
        if g.resize(r.right as u32, r.bottom as u32).is_ok() {
            let moving = self.ui.arrange(g, r.right as f64 / k, r.bottom as f64 / k, dt);
            if moving || self.ui.focus.is_some_and(|f| self.ui.els[f].kind == Kind::TextBox) {
                self.quiet = 0;
            }
            self.quiet += 1;
            if self.quiet < 4 {
                g.begin(None, Some(Col::hex(0x181818)));
                self.ui.draw(&mut Cv::new(g, Mat::sc(k, k)), &mut |_, _, _| {}, self.t0.elapsed().as_millis() % 1060 < 530);
                let _ = g.end();
                g.show();
            }
        }
        g.swap_window(&mut self.surf);
        false
    }
}
