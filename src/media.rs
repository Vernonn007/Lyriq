//! What is playing, from Windows' media controls, and a clock that turns the players' late and stale reports into a steady position.

use crate::lyrics::Track;
use std::sync::{
    atomic::{AtomicBool, Ordering::*},
    mpsc::Sender,
    Arc, Mutex,
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::*;

/// Every report is late by an unknown amount and never early, so the freshest one is the one that puts the song furthest on. The clock glides
/// towards that and only jumps for a seek, which it believes once a second report agrees.
pub struct Clock {
    base: Instant,
    s: Mutex<Inner>,
}
#[derive(Default)]
struct Inner {
    seen: Vec<(f64, f64)>,
    playing: bool,
    rate: f64,
    paused: f64,
    off: f64,
    aim: f64,
    last: f64,
    pending: Option<f64>,
}
impl Inner {
    fn hard(&mut self, pos: f64, t: f64, playing: bool, rate: f64) {
        self.rate = if rate <= 0.0 { 1.0 } else { rate };
        self.playing = playing;
        self.paused = pos.max(0.0);
        self.off = self.paused - t * self.rate;
        self.aim = self.off;
        self.last = t;
        self.pending = None;
        self.seen = vec![(t, self.off)];
    }
    fn at(&mut self, now: f64) -> f64 {
        if !self.playing {
            return self.paused;
        }
        let dt = now - self.last;
        self.last = now;
        let d = self.aim - self.off;
        if d.abs() < 0.5 || d.abs() > 400.0 {
            self.off = self.aim;
        } else if dt > 0.0 {
            self.off += (d * (1.0 - (-dt / 350.0).exp())).clamp(-dt * 0.08, dt * 0.08);
        }
        (self.off + now * self.rate).max(0.0)
    }
    fn report(&mut self, pos: f64, t: f64, playing: bool, rate: f64) {
        let rate = if rate <= 0.0 { 1.0 } else { rate };
        if playing != self.playing || !playing || (rate - self.rate).abs() > 1e-6 {
            return self.hard(pos, t, playing, rate);
        }
        let u = pos - t * self.rate;
        if (u - self.aim).abs() > 1500.0 {
            if self.pending.is_some_and(|q| (u - q).abs() < 400.0) {
                self.hard(pos, t, true, rate);
            } else {
                self.pending = Some(u);
            }
            return;
        }
        self.pending = None;
        self.seen.push((t, u));
        self.seen.retain(|s| s.0 >= t - 4000.0);
        let best = |from: f64, s: &[(f64, f64)]| s.iter().filter(|q| q.0 >= from).map(|q| q.1).fold(f64::MIN, f64::max);
        let (all, new) = (best(f64::MIN, &self.seen), best(t - 1500.0, &self.seen));
        if all - new > 700.0 {
            self.seen.retain(|s| s.0 >= t - 1500.0);
            self.aim = new;
        } else {
            self.aim = all;
        } // a small step back: the old ones no longer count
    }
}
impl Clock {
    pub fn new() -> Clock {
        Clock { base: Instant::now(), s: Default::default() }
    }
    fn t(&self) -> f64 {
        self.base.elapsed().as_secs_f64() * 1000.0
    }
    pub fn now(&self) -> f64 {
        let t = self.t();
        self.s.lock().unwrap().at(t)
    }
    pub fn playing(&self) -> bool {
        self.s.lock().unwrap().playing
    }
    pub fn hard(&self, pos: f64, playing: bool, rate: f64) {
        let t = self.t();
        self.s.lock().unwrap().hard(pos, t, playing, rate);
    }
    pub fn report(&self, pos: f64, playing: bool, rate: f64) {
        let t = self.t();
        self.s.lock().unwrap().report(pos, t, playing, rate);
    }
}

pub enum News {
    Track(Track),
    Cover(Track, Vec<u8>),
    Nothing,
}

type Session = GlobalSystemMediaTransportControlsSession;
struct Reader {
    live: bool,
    prev: Option<(i64, i64)>,
}
impl Reader {
    /// Where the song is now: players tell where it was at some moment, so the time since is added, unless the player keeps the position live.
    fn read(&mut self, s: &Session) -> Result<(f64, bool, f64)> {
        let info = s.GetPlaybackInfo()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let rate = info.PlaybackRate().and_then(|r| r.Value()).unwrap_or(1.0);
        let tl = s.GetTimelineProperties()?;
        let (raw, at) = (tl.Position()?.Duration, tl.LastUpdatedTime()?.UniversalTime);
        if let Some(p) = self.prev {
            if at != p.1 {
                self.live = false;
            } else if raw != p.0 {
                self.live = true;
            }
        }
        self.prev = Some((raw, at));
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as i64 / 100 + 116_444_736_000_000_000;
        let age = (now - at) as f64 / 10_000.0;
        Ok((raw as f64 / 10_000.0 + if playing && !self.live && age > 0.0 && age < 600_000.0 { age * rate } else { 0.0 }, playing, rate))
    }
}
fn props(s: &Session) -> Result<(Track, Option<IRandomAccessStreamReference>)> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let t = s.GetTimelineProperties()?;
    Ok((
        Track {
            title: p.Title()?.to_string(),
            artist: p.Artist()?.to_string(),
            album: p.AlbumTitle()?.to_string(),
            secs: (t.EndTime()?.Duration - t.StartTime()?.Duration) as f64 / 1e7,
        },
        p.Thumbnail().ok(),
    ))
}
fn bytes(r: &IRandomAccessStreamReference) -> Result<Vec<u8>> {
    let s = r.OpenReadAsync()?.join()?;
    let n = s.Size()? as u32;
    let d = DataReader::CreateDataReader(&s)?;
    d.LoadAsync(n)?.join()?;
    let mut b = vec![0u8; n as usize];
    d.ReadBytes(&mut b)?;
    Ok(b)
}
fn same(a: &Track, b: &Track) -> bool {
    a.title == b.title && a.artist == b.artist && a.album == b.album && a.secs.round() == b.secs.round()
}

pub fn watch(clock: Arc<Clock>, tx: Sender<News>, stop: Arc<AtomicBool>, wake: impl Fn() + Send + 'static) {
    std::thread::Builder::new()
        .name("media".into())
        .spawn(move || {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            while !stop.load(SeqCst) {
                if let Err(e) = run(&clock, &tx, &stop, &wake) {
                    crate::log(&format!("media controls: {e}"));
                }
                let _ = tx.send(News::Nothing);
                clock.hard(0.0, false, 1.0);
                std::thread::sleep(Duration::from_secs(3));
            }
        })
        .unwrap();
}
fn run(clock: &Clock, tx: &Sender<News>, stop: &AtomicBool, wake: &impl Fn()) -> Result<()> {
    let man = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
    let (mut from, mut told, mut art) = (String::new(), None::<Track>, 0u64);
    let mut rd = Reader { live: false, prev: None };
    let (mut looking, mut seen, mut next, mut fails): (Option<Instant>, Option<Track>, Instant, u32) =
        (Some(Instant::now()), None, Instant::now(), 0);
    let changed = Arc::new(AtomicBool::new(true));
    let mut held: Option<(Session, i64)> = None;
    while !stop.load(SeqCst) {
        std::thread::sleep(Duration::from_millis(if clock.playing() || looking.is_some() { 80 } else { 200 }));
        let Ok(s) = man.GetCurrentSession() else {
            if told.take().is_some() {
                from.clear();
                held = None;
                clock.hard(0.0, false, 1.0);
                let _ = tx.send(News::Nothing);
                wake();
            }
            continue;
        };
        let id = s.SourceAppUserModelId().map(|i| i.to_string()).unwrap_or_default();
        if id != from || held.is_none() {
            if let Some((o, k)) = held.take() {
                let _ = o.RemoveMediaPropertiesChanged(k);
            }
            let c = changed.clone();
            let k = s
                .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    c.store(true, SeqCst);
                    Ok(())
                }))
                .unwrap_or(0);
            held = Some((s.clone(), k));
            from = id;
            rd = Reader { live: false, prev: None };
            changed.store(true, SeqCst);
        }
        let s = &held.as_ref().unwrap().0;
        match rd.read(s) {
            Ok((p, on, r)) => {
                fails = 0;
                clock.report(p, on, r)
            }
            Err(_) => {
                fails += 1;
                if fails > 20 {
                    held = None;
                    fails = 0;
                }
                continue;
            }
        }
        // players change the title, artist, length and cover one by one: wait until two looks agree
        if changed.swap(false, SeqCst) {
            looking = Some(Instant::now());
            seen = None;
            next = Instant::now() + Duration::from_millis(200);
        }
        let Some(since) = looking else { continue };
        if Instant::now() < next {
            continue;
        }
        next = Instant::now() + Duration::from_millis(250);
        let Ok((t, thumb)) = props(s) else {
            if since.elapsed() > Duration::from_secs(4) {
                looking = None;
            }
            continue;
        };
        let settled = seen.as_ref().is_some_and(|q| same(q, &t)) && t.secs > 0.0;
        seen = Some(t.clone());
        if !settled && since.elapsed() < Duration::from_millis(1800) {
            continue;
        }
        if t.title.trim().is_empty() {
            looking = None;
            continue;
        }
        if !told.as_ref().is_some_and(|o| same(o, &t)) {
            if let Ok((p, on, r)) = rd.read(s) {
                clock.hard(p, on, r);
            }
            told = Some(t.clone());
            art = 0;
            let _ = tx.send(News::Track(t.clone()));
            wake();
        }
        if let Some(b) = thumb.and_then(|r| bytes(&r).ok()).filter(|b| b.len() > 100) {
            let h = b.iter().fold(0xcbf29ce484222325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100000001b3));
            if h != art {
                art = h;
                let _ = tx.send(News::Cover(t, b));
                wake();
            }
        }
        // some players show the last song's cover for a moment: look once more before resting
        if since.elapsed() > Duration::from_millis(2500) {
            looking = None;
        } else {
            next = Instant::now() + Duration::from_millis(900);
        }
    }
    Ok(())
}

pub fn test() -> Vec<(&'static str, bool)> {
    let mut c = Inner::default();
    c.hard(1000.0, 0.0, true, 1.0);
    let mut worst = 0.0f64;
    let mut t = 0.0;
    let mut n = 0u32;
    while t < 20000.0 {
        t += 16.0;
        n += 1;
        if n % 6 == 0 {
            let late = (n * 37 % 900) as f64;
            c.report(1000.0 + t - late, t, true, 1.0);
        }
        let e = c.at(t) - (1000.0 + t);
        worst = worst.max(e.abs());
    }
    let steady = worst < 100.0;
    if !steady {
        println!("  off by up to {worst:.0} ms");
    }
    let was = c.at(t);
    c.report(90000.0, t, true, 1.0);
    let once = (c.at(t) - was).abs() < 1.0;
    c.report(90100.0, t + 100.0, true, 1.0);
    let twice = (c.at(t + 100.0) - 90100.0).abs() < 1.0;
    c.report(90500.0, t + 500.0, false, 1.0);
    vec![
        ("late reports hardly move the clock", steady),
        ("one odd report isn't a seek", once),
        ("two are", twice),
        ("a pause is exact", c.at(t + 9000.0) == 90500.0),
    ]
}
