//! Plays a silent film in a loop, as pictures to draw with. Windows' own decoder reads it on a thread of its own.

use crate::gfx::Pic;
use std::sync::{
    atomic::{AtomicBool, Ordering::*},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    pause: AtomicBool,
    next: Mutex<Option<Pic>>,
    glow: Mutex<Option<Pic>>,
    shape: Mutex<(f64, f64, bool)>,
    bad: AtomicBool,
}
pub struct Film {
    pub path: String,
    s: Arc<Shared>,
}
impl Film {
    pub fn open(path: &str) -> Film {
        let s = Arc::new(Shared::default());
        let (q, p) = (s.clone(), path.to_string());
        std::thread::spawn(move || unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
            if p == "lyriq:test" {
                return pretend(&q);
            }
            if let Err(e) = run(&p, &q) {
                crate::log(&format!("film {p}: {e}"));
                q.bad.store(true, SeqCst);
            }
        });
        Film { path: path.into(), s }
    }
    /// The newest picture, if there is one since the last time.
    pub fn frame(&self) -> Option<Pic> {
        self.s.next.lock().unwrap().take()
    }
    /// The blurred picture behind it, a few times a second.
    pub fn glow(&self) -> Option<Pic> {
        self.s.glow.lock().unwrap().take()
    }
    /// How that picture is made: blur, the window's shape, and whether the film is enlarged to fill it.
    pub fn shape(&self, v: (f64, f64, bool)) {
        *self.s.shape.lock().unwrap() = v;
    }
    pub fn pause(&self, on: bool) {
        self.s.pause.store(on, Relaxed);
    }
    pub fn failed(&self) -> bool {
        self.s.bad.load(Relaxed)
    }
}
impl Drop for Film {
    fn drop(&mut self) {
        self.s.stop.store(true, SeqCst);
    }
}

/// A made-up film, for looking at the app without one.
fn pretend(s: &Shared) {
    let mut n = 0;
    while !s.stop.load(Relaxed) {
        let (w, h) = (600, 600);
        let mut px = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let on = (x + y + n * 6) / 60 % 2 == 0;
                px.extend(if on { [60, 90, 240, 255] } else { [220, 200, 40, 255] });
            }
        }
        let p = Pic { w, h, px };
        let v = *s.shape.lock().unwrap();
        if n % 5 == 0 && v.1 > 0.0 {
            *s.glow.lock().unwrap() = Some(crate::art::backdrop(&p, v.0, v.1, v.2));
        }
        *s.next.lock().unwrap() = Some(p);
        n += 1;
        std::thread::sleep(Duration::from_millis(33));
    }
}
unsafe fn run(path: &str, s: &Shared) -> Result<()> {
    let mut a = None;
    MFCreateAttributes(&mut a, 2)?;
    let a = a.unwrap();
    a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
    a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
    let r = MFCreateSourceReaderFromURL(&HSTRING::from(path), &a)?;
    const V: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    let t = MFCreateMediaType()?;
    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
    r.SetCurrentMediaType(V, None, &t)?;
    let size = |r: &IMFSourceReader| -> Result<(usize, usize, i32)> {
        let t = r.GetCurrentMediaType(V)?;
        let v = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (w, h) = ((v >> 32) as usize, (v & 0xFFFF_FFFF) as usize);
        Ok((w, h, t.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(w as i32 * 4, |s| s as i32)))
    };
    let (mut w, mut h, mut stride) = size(&r)?;
    let (mut t0, mut base, mut lit) = (Instant::now(), 0i64, None::<Instant>);
    while !s.stop.load(Relaxed) {
        if s.pause.load(Relaxed) {
            let p = Instant::now();
            while s.pause.load(Relaxed) && !s.stop.load(Relaxed) {
                std::thread::sleep(Duration::from_millis(60));
            }
            t0 += p.elapsed();
        }
        let (mut fl, mut at, mut smp) = (0u32, 0i64, None);
        r.ReadSample(V, 0, None, Some(&mut fl), Some(&mut at), Some(&mut smp))?;
        if fl & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
            (w, h, stride) = size(&r)?;
        }
        if fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            r.SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(0i64))?;
            t0 = Instant::now();
            base = 0;
            continue;
        }
        let Some(smp) = smp else { continue };
        if base == 0 {
            base = at.max(1);
        }
        let due = Duration::from_nanos((at - base).max(0) as u64 * 100);
        let now = t0.elapsed();
        if due > now {
            std::thread::sleep((due - now).min(Duration::from_millis(200)));
        } else if now - due > Duration::from_millis(500) {
            t0 = Instant::now() - due;
        }
        let b = smp.ConvertToContiguousBuffer()?;
        let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
        b.Lock(&mut p, None, Some(&mut n))?;
        let src = std::slice::from_raw_parts(p, n as usize);
        let row = stride.unsigned_abs() as usize;
        let mut px = Vec::with_capacity(w * h * 4);
        if src.len() >= row * h {
            for y in 0..h {
                let y = if stride < 0 { h - 1 - y } else { y };
                px.extend_from_slice(&src[y * row..][..w * 4]);
            }
        }
        let _ = b.Unlock();
        if px.len() == w * h * 4 {
            for a in px.iter_mut().skip(3).step_by(4) {
                *a = 255;
            }
            let p = Pic { w, h, px };
            if lit.is_none_or(|t| t.elapsed().as_millis() > 160) {
                lit = Some(Instant::now());
                let v = *s.shape.lock().unwrap();
                if v.1 > 0.0 {
                    *s.glow.lock().unwrap() = Some(crate::art::backdrop(&p, v.0, v.1, v.2));
                }
            }
            *s.next.lock().unwrap() = Some(p);
        }
    }
    Ok(())
}
