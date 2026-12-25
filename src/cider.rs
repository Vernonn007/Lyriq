//! What is playing, straight from Cider's own local interface.

use crate::{
    lyrics::Track,
    media::{Clock, News},
    net,
};
use serde_json::Value;
use std::sync::{
    atomic::{AtomicBool, Ordering::SeqCst},
    mpsc::Sender,
    Arc,
};
use std::time::{Duration, Instant};

pub fn watch(token: String, clock: Arc<Clock>, tx: Sender<News>, stop: Arc<AtomicBool>, wake: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let (mut old, mut told, mut secs) = (false, None::<Track>, 0.0);
        let head = if token.trim().is_empty() { String::new() } else { format!("apptoken: {}\r\n", token.trim()) };
        let ask = |old: bool, new: &str, was: &str| {
            net::get(&if old { format!("http://127.0.0.1:10769{was}") } else { format!("http://127.0.0.1:10767{new}") }, &head)
                .filter(|r| r.0 == 200)
                .and_then(|r| serde_json::from_slice::<Value>(&r.1).ok())
        };
        while !stop.load(SeqCst) {
            let t0 = Instant::now();
            let now = |o| ask(o, "/api/v1/playback/now-playing", "/currentPlayingSong");
            let mut v = now(old);
            if v.is_none() {
                old = !old;
                v = now(old);
            }
            if let Some(i) = v.as_ref().map(|v| &v["info"]).filter(|i| i.is_object()) {
                // Cider read its playhead somewhere in the middle of the round trip
                let trip = t0.elapsed().as_secs_f64() * 500.0;
                let on = i["isPlaying"]
                    .as_bool()
                    .or_else(|| ask(old, "/api/v1/playback/is-playing", "/isPlaying").and_then(|v| v["is_playing"].as_bool()))
                    .unwrap_or(clock.playing());
                let pos = i["currentPlaybackTime"].as_f64().unwrap_or(0.0).max(0.0) * 1000.0 + if on { trip } else { 0.0 };
                let s = |k: &str| i[k].as_str().unwrap_or("").to_string();
                secs = i["durationInMillis"].as_f64().unwrap_or(0.0) / 1000.0;
                let t = Track { title: s("name"), artist: s("artistName"), album: s("albumName"), secs };
                if !t.title.trim().is_empty() && told.as_ref() != Some(&t) {
                    told = Some(t.clone());
                    clock.hard(pos, on, 1.0);
                    let _ = tx.send(News::Track(t.clone()));
                    wake();
                    if let Some(u) = i["artwork"]["url"].as_str() {
                        if let Some((200, b)) = net::get(&u.replace("{w}", "1200").replace("{h}", "1200"), "") {
                            let _ = tx.send(News::Cover(t, b));
                            wake();
                        }
                    }
                } else {
                    clock.report(pos, on, 1.0);
                }
            }
            let near = secs > 0.0 && clock.playing() && clock.now() > secs * 1000.0 - 1500.0;
            std::thread::sleep(Duration::from_millis(if v.is_none() {
                1500
            } else if near {
                120
            } else {
                250
            }));
        }
    });
}
