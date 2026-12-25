//! Listens to what the PC is playing and tells how much bass, middle and treble there is, and when a beat lands.

use std::sync::{
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

const N: usize = 1024;
#[derive(Default)]
struct Shared {
    want: AtomicBool,
    v: [AtomicU32; 4],
    heard: AtomicU64,
    beat: AtomicU64,
    name: Mutex<(String, String)>,
    /// for held notes: when each moment was heard, how much the sound rose, and how loud it was
    past: Mutex<Vec<(f64, f64, f64)>>,
}
pub struct Audio {
    s: Arc<Shared>,
    t0: Instant,
}
#[derive(Clone, Copy, Default)]
pub struct Level {
    pub bass: f64,
    pub mid: f64,
    pub treb: f64,
    pub beat: f64,
}

impl Audio {
    pub fn new() -> Audio {
        let s = Arc::new(Shared::default());
        let t0 = Instant::now();
        let q = s.clone();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                let mut look = 0;
                loop {
                    while !q.want.load(Relaxed) {
                        // which speakers or headphones are in use: each keeps its own lyric timing
                        if look % 14 == 0 {
                            unsafe { name(&q) };
                        }
                        look += 1;
                        std::thread::sleep(Duration::from_millis(150));
                    }
                    if unsafe { listen(&q, t0) }.is_err() {
                        std::thread::sleep(Duration::from_millis(1200));
                    }
                }
            })
            .unwrap();
        Audio { s, t0 }
    }
    /// Listening costs a little, so it only runs while something on screen moves with the music.
    pub fn want(&self, on: bool) {
        self.s.want.store(on, Relaxed);
    }
    /// The sound device in use: its number, and its name.
    pub fn device(&self) -> (String, String) {
        self.s.name.lock().unwrap().clone()
    }
    fn since(&self, ms: f64) -> Vec<(f64, f64, f64)> {
        let from = self.t0.elapsed().as_secs_f64() * 1000.0 - ms;
        let p = self.s.past.lock().unwrap();
        p[p.partition_point(|x| x.0 < from)..].to_vec()
    }
    /// How much the sound rises when a new note begins, going by the last `ms`.
    pub fn flux(&self, ms: f64) -> f64 {
        let w = self.since(ms);
        if w.len() < 200 {
            return 0.5;
        }
        let mut v: Vec<f64> = (0..w.len()).map(|i| w[i.saturating_sub(3)..=i].iter().map(|x| x.1).sum()).filter(|x| *x > 0.1).collect();
        v.sort_by(|a, b| b.total_cmp(a));
        if v.len() < 8 {
            0.5
        } else {
            v[v.len().min(24) / 2].max(0.25)
        }
    }
    /// The last `ms` of sound: how long ago a new note began (if one did), the loudest it was, and how loud it is.
    pub fn probe(&self, ms: f64, rise: f64) -> Option<(Option<f64>, f64, f64)> {
        let w = self.since(ms);
        if w.len() < 4 {
            return None;
        }
        let now = self.t0.elapsed().as_secs_f64() * 1000.0;
        let (mut new, mut peak, mut cur) = (None, 0.0f64, 0.0);
        for i in 0..w.len() {
            if new.is_none() && w[i.saturating_sub(3)..=i].iter().map(|x| x.1).sum::<f64>() >= rise {
                new = Some(now - w[i.saturating_sub(2)].0);
            }
            let l = &w[i.saturating_sub(7)..=i];
            cur = l.iter().map(|x| x.2).sum::<f64>() / l.len() as f64;
            peak = peak.max(cur);
        }
        Some((new, peak, cur))
    }
    pub fn level(&self) -> Level {
        let now = self.t0.elapsed().as_millis() as f64;
        let fresh = (1.0 - (now - self.s.heard.load(Relaxed) as f64 - 120.0) / 350.0).clamp(0.0, 1.0);
        let g = |i: usize| f32::from_bits(self.s.v[i].load(Relaxed)) as f64 * fresh;
        Level { bass: g(0), mid: g(1), treb: g(2), beat: g(3) * (-(now - self.s.beat.load(Relaxed) as f64) / 230.0).exp() }
    }
}

unsafe fn name(s: &Shared) {
    let get = || -> Result<(String, String)> {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let d = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let v = d.OpenPropertyStore(STGM_READ)?.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName)?;
        Ok((d.GetId()?.to_string().unwrap_or_default(), v.to_string()))
    };
    if let Ok(n) = get() {
        *s.name.lock().unwrap() = n;
    }
}
unsafe fn listen(s: &Shared, t0: Instant) -> Result<()> {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
    let id = dev.GetId()?.to_string().unwrap_or_default();
    let c: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
    let f = c.GetMixFormat()?;
    let (ch, sr, bits) = ((*f).nChannels as usize, (*f).nSamplesPerSec as f64, (*f).wBitsPerSample);
    c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, f, None)?;
    CoTaskMemFree(Some(f as _));
    if bits != 32 || ch == 0 {
        return Err(Error::empty());
    }
    let cap: IAudioCaptureClient = c.GetService()?;
    c.Start()?;
    let mut a = Analyser::new(sr);
    let mut ring = vec![0f32; N];
    let mut fill = 0;
    let mut look = Instant::now();
    while s.want.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(12));
        // the sound may have moved to other speakers or headphones
        if look.elapsed() > Duration::from_secs(2) {
            look = Instant::now();
            name(s);
            if en.GetDefaultAudioEndpoint(eRender, eMultimedia)?.GetId()?.to_string().unwrap_or_default() != id {
                break;
            }
        }
        while cap.GetNextPacketSize()? > 0 {
            let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0, 0);
            cap.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
            let quiet = fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            let d = if quiet || p.is_null() { &[][..] } else { std::slice::from_raw_parts(p as *const f32, n as usize * ch) };
            for i in 0..n as usize {
                ring[fill] = if d.is_empty() { 0.0 } else { d[i * ch..(i + 1) * ch].iter().sum::<f32>() / ch as f32 };
                fill += 1;
                if fill == N {
                    let now = t0.elapsed().as_millis() as u64;
                    let hit = a.hear(&ring);
                    s.heard.store(now, Relaxed);
                    {
                        let mut p = s.past.lock().unwrap();
                        if p.len() > 4000 {
                            p.drain(..1000);
                        }
                        p.push((t0.elapsed().as_secs_f64() * 1000.0, a.voice.1, a.voice.0));
                    }
                    for k in 0..3 {
                        s.v[k].store((a.v[k] as f32).to_bits(), Relaxed);
                    }
                    if let Some(h) = hit {
                        s.v[3].store((h as f32).to_bits(), Relaxed);
                        s.beat.store(now, Relaxed);
                    }
                    ring.copy_within(N / 2.., 0);
                    fill = N / 2;
                }
            }
            cap.ReleaseBuffer(n)?;
        }
    }
    let _ = c.Stop();
    for v in &s.v {
        v.store(0, Relaxed);
    }
    Ok(())
}

pub struct Analyser {
    sr: f64,
    win: Vec<f32>,
    peak: [f64; 3],
    pub v: [f64; 3],
    avg: f64,
    t: f64,
    last: f64,
    /// how loud voices are, and how much louder than a moment ago
    pub voice: (f64, f64),
}
impl Analyser {
    pub fn new(sr: f64) -> Analyser {
        Analyser {
            sr,
            win: (0..N).map(|i| (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (N - 1) as f64).cos()) as f32).collect(),
            peak: [1e-4; 3],
            v: [0.0; 3],
            avg: 0.0,
            t: 0.0,
            last: -1e9,
            voice: (0.0, 0.0),
        }
    }
    /// Takes in one window of sound; the strength of the beat when one lands in it.
    pub fn hear(&mut self, x: &[f32]) -> Option<f64> {
        let mut re: Vec<f32> = x.iter().zip(&self.win).map(|(a, b)| a * b).collect();
        let mut im = vec![0f32; N];
        fft(&mut re, &mut im);
        let hz = self.sr / N as f64;
        let hop = N as f64 / 2.0 / self.sr;
        self.t += hop * 1000.0;
        let mut low = 0.0;
        for (k, (lo, hi, curve, up, down)) in
            [(30.0, 140.0, 1.5, 0.030, 0.30), (140.0, 2500.0, 1.4, 0.035, 0.34), (2500.0, 10000.0, 1.4, 0.025, 0.22)].into_iter().enumerate()
        {
            let (a, b) = (((lo / hz) as usize).max(1), ((hi / hz) as usize).min(N / 2 - 1));
            let e = ((a..=b).map(|i| (re[i] * re[i] + im[i] * im[i]) as f64).sum::<f64>() / (b + 1 - a) as f64).sqrt();
            // each band is measured against its own recent peak, so quiet and loud songs both fill the range
            self.peak[k] = e.max(self.peak[k] * 0.9985);
            let to = if self.peak[k] < 1e-3 { 0.0 } else { (e / self.peak[k]).clamp(0.0, 1.0).powf(curve) };
            self.v[k] += (to - self.v[k]) * (1.0 - (-hop / if to > self.v[k] { up } else { down }).exp());
            if k == 0 {
                low = e;
            }
        }
        // a rise in 200 Hz to 3.5 kHz (voices, snares, guitars), on a log scale so that quiet and loud parts count alike
        let (a, b) = (((200.0 / hz) as usize).max(1), ((3500.0 / hz) as usize).min(N / 2 - 1));
        let v = (1.0 + 40.0 * ((a..=b).map(|i| (re[i] * re[i] + im[i] * im[i]) as f64).sum::<f64>() / (b + 1 - a) as f64).sqrt()).ln();
        self.voice = (v, (v - self.voice.0).max(0.0));
        let nb = if self.peak[0] > 1e-3 { low / self.peak[0] } else { 0.0 };
        let jump = nb - self.avg;
        self.avg += (nb - self.avg) * (1.0 - (-hop / 0.25).exp());
        if jump > 0.16 && nb > 0.35 && self.t - self.last > 170.0 {
            self.last = self.t;
            return Some((0.45 + jump * 1.6).clamp(0.45, 1.0));
        }
        None
    }
}
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n >> 1;
        while j & b != 0 {
            j ^= b;
            b >>= 1;
        }
        j ^= b;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (wi, wr) = (-2.0 * std::f64::consts::PI / len as f64).sin_cos();
        for s in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1f64, 0f64);
            for k in 0..len / 2 {
                let (u, v) = (s + k, s + k + len / 2);
                let (tr, ti) = ((re[v] as f64 * cr - im[v] as f64 * ci) as f32, (re[v] as f64 * ci + im[v] as f64 * cr) as f32);
                re[v] = re[u] - tr;
                im[v] = im[u] - ti;
                re[u] += tr;
                im[u] += ti;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}
pub fn test() -> Vec<(&'static str, bool)> {
    // a 60 Hz thump twice a second over quiet hiss
    let sr = 48000.0;
    let mut a = Analyser::new(sr);
    let mut beats = 0;
    let x: Vec<f32> = (0..480000)
        .map(|i| {
            let t = i as f64 / sr;
            ((t * 377.0).sin() * (-(t % 0.5) * 14.0).exp() * 0.6) as f32 + ((i * 7919 % 1000) as f32 / 1000.0 - 0.5) * 0.01
        })
        .collect();
    let mut top = 0.0f64;
    for s in (0..x.len() - N).step_by(N / 2) {
        if a.hear(&x[s..s + N]).is_some() {
            beats += 1;
        }
        top = top.max(a.v[0]);
    }
    vec![("beats are heard (20 of them)", (18..=21).contains(&beats)), ("the bass fills its range", top > 0.6)]
}
