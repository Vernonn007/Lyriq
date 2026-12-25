//! The installer's music: slow chords, a few bells and a lot of room, played by a small synthesiser so that no recording is needed.

use std::f32::consts::TAU;
use std::sync::{
    atomic::{AtomicBool, Ordering::Relaxed},
    Arc,
};
use windows::Win32::Media::{Audio::*, *};

const RATE: f32 = 44100.0;
/// How long a chord lasts, in seconds.
const BAR: f32 = 9.0;
/// D major ninth, B minor eleventh, G major ninth, A suspended: as notes, the bass first.
const CHORDS: [[u8; 6]; 4] = [[38, 57, 61, 64, 66, 69], [35, 57, 61, 62, 66, 69], [31, 57, 59, 62, 66, 71], [33, 57, 59, 62, 64, 71]];
/// The bells: when in the round of four chords, in half seconds, and which note.
const BELLS: [(u32, u8); 14] =
    [(3, 78), (6, 81), (11, 76), (14, 73), (21, 78), (25, 74), (30, 81), (38, 83), (41, 78), (47, 74), (56, 76), (59, 81), (64, 78), (68, 71)];

fn pitch(n: u8) -> f32 {
    440.0 * 2f32.powf((n as f32 - 69.0) / 12.0)
}
struct Line {
    b: Vec<f32>,
    i: usize,
    soft: f32,
}
impl Line {
    fn new(n: usize) -> Line {
        Line { b: vec![0.0; n], i: 0, soft: 0.0 }
    }
    /// A comb: what went in comes out again and again, duller every time.
    fn comb(&mut self, x: f32, back: f32) -> f32 {
        let y = self.b[self.i];
        self.soft += (y - self.soft) * 0.55;
        self.b[self.i] = x + self.soft * back;
        self.i = (self.i + 1) % self.b.len();
        y
    }
    fn all(&mut self, x: f32) -> f32 {
        let y = self.b[self.i];
        self.b[self.i] = x + y * 0.5;
        self.i = (self.i + 1) % self.b.len();
        y - x * 0.5
    }
}
struct Side {
    combs: [Line; 6],
    alls: [Line; 2],
    echo: Line,
}
pub struct Synth {
    n: u64,
    /// where each note's three waves are, for the four chords
    at: [[[f32; 3]; 6]; 4],
    sides: [Side; 2],
}
impl Synth {
    pub fn new() -> Synth {
        let side = |k: usize| Side {
            combs: [1557, 1617, 1491, 1422, 1277, 1356].map(|n| Line::new(n * 2 + k * 37)),
            alls: [556, 441].map(|n| Line::new(n + k * 23)),
            echo: Line::new((RATE * if k == 0 { 0.75 } else { 1.0 }) as usize),
        };
        Synth { n: 0, at: [[[0.0; 3]; 6]; 4], sides: [side(0), side(1)] }
    }
    pub fn next(&mut self) -> [f32; 2] {
        let t = self.n as f32 / RATE;
        let round = BAR * 4.0;
        let now = (self.n % (round * RATE) as u64) as f32 / RATE;
        self.n += 1;
        let mut pad = [0.0f32; 2];
        for c in 0..4 {
            // every chord swells in over the one before it
            let s = (now - c as f32 * BAR + 2.0).rem_euclid(round);
            if s > BAR + 4.0 {
                continue;
            }
            let k = (s / 4.0).min(1.0) * ((BAR + 4.0 - s) / 4.0).min(1.0);
            let k = k * k * (3.0 - 2.0 * k);
            for (v, note) in CHORDS[c].iter().enumerate() {
                let f = pitch(*note);
                let p = &mut self.at[c][v];
                let bright = 0.30 + 0.16 * (t * 0.23 + v as f32 * 1.3).sin();
                let gain = k * if v == 0 { 0.20 } else { 0.062 * (1.0 + 0.35 * (t * 0.31 + v as f32 * 2.1).sin()) };
                for (i, d) in [0.0, 0.0032, -0.0029].into_iter().enumerate() {
                    p[i] = (p[i] + f * (1.0 + d) / RATE).fract();
                    let a = p[i] * TAU;
                    let w = a.sin() + (a * 2.0).sin() * bright * 0.5 + (a * 3.0).sin() * bright * bright * 0.5;
                    let left = [0.5, 0.75, 0.25][i];
                    pad[0] += w * gain * left;
                    pad[1] += w * gain * (1.0 - left);
                }
            }
        }
        let mut bell = [0.0f32; 2];
        for (i, (at, note)) in BELLS.iter().enumerate() {
            let s = (now - *at as f32 * 0.5).rem_euclid(round);
            if s < 5.0 && t > *at as f32 * 0.5 {
                let f = pitch(*note);
                let a = TAU * f * s;
                let w = (a.sin() * (-s * 1.1).exp() + (a * 2.756).sin() * 0.22 * (-s * 4.0).exp()) * (s / 0.006).min(1.0) * 0.085;
                let left = 0.5 + 0.3 * (i as f32 * 2.4).sin();
                bell[0] += w * left;
                bell[1] += w * (1.0 - left);
            }
        }
        let mut out = [0.0; 2];
        for (k, s) in self.sides.iter_mut().enumerate() {
            let e = s.echo.comb(bell[k], 0.45);
            let x = pad[k] * 0.5 + bell[k] + e * 0.6;
            let mut r = s.combs.iter_mut().map(|c| c.comb(x, 0.86)).sum::<f32>() / 6.0;
            for a in &mut s.alls {
                r = a.all(r);
            }
            out[k] = ((pad[k] + bell[k] + e * 0.4 + r * 0.75) * (t / 3.0).min(1.0) * 0.8).tanh();
        }
        out
    }
}
/// Plays it until it is dropped.
pub struct Player {
    pub on: Arc<AtomicBool>,
    end: Arc<AtomicBool>,
}
impl Player {
    pub fn start() -> Player {
        let p = Player { on: Arc::new(AtomicBool::new(true)), end: Default::default() };
        let (on, end) = (p.on.clone(), p.end.clone());
        std::thread::spawn(move || unsafe {
            const N: usize = 2048;
            let f = WAVEFORMATEX {
                wFormatTag: 1,
                nChannels: 2,
                nSamplesPerSec: RATE as u32,
                nAvgBytesPerSec: RATE as u32 * 4,
                nBlockAlign: 4,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut h = HWAVEOUT::default();
            if waveOutOpen(Some(&mut h), WAVE_MAPPER, &f, None, None, CALLBACK_NULL) != MMSYSERR_NOERROR {
                return;
            }
            let mut data = vec![vec![0i16; N * 2]; 6];
            let size = size_of::<WAVEHDR>() as u32;
            let mut heads: Vec<WAVEHDR> = data
                .iter_mut()
                .map(|d| WAVEHDR { lpData: windows::core::PSTR(d.as_mut_ptr() as _), dwBufferLength: N as u32 * 4, ..Default::default() })
                .collect();
            for q in &mut heads {
                waveOutPrepareHeader(h, q, size);
                q.dwFlags |= WHDR_DONE;
            }
            let (mut s, mut loud, mut i) = (Synth::new(), 0.0f32, 0);
            loop {
                let q = &mut heads[i];
                if std::ptr::read_volatile(std::ptr::addr_of!((*q).dwFlags)) & WHDR_DONE == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(8));
                    continue;
                }
                let stop = end.load(Relaxed);
                if stop && loud < 0.002 {
                    break;
                }
                let to = if on.load(Relaxed) && !stop { 0.6 } else { 0.0 };
                for k in 0..N {
                    loud += (to - loud) * 0.00009;
                    let v = s.next();
                    data[i][k * 2] = (v[0] * loud * 32000.0) as i16;
                    data[i][k * 2 + 1] = (v[1] * loud * 32000.0) as i16;
                }
                waveOutWrite(h, q, size);
                i = (i + 1) % 6;
            }
            waveOutReset(h);
            for q in &mut heads {
                waveOutUnprepareHeader(h, q, size);
            }
            waveOutClose(h);
        });
        p
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.end.store(true, Relaxed);
    }
}
/// `lyriq --tune <file>`: a minute of it as raw 16-bit stereo, for checking.
pub fn write(file: &str) {
    let mut s = Synth::new();
    let v: Vec<u8> = (0..60 * RATE as usize).flat_map(|_| s.next()).flat_map(|v| ((v * 32000.0) as i16).to_le_bytes()).collect();
    let _ = std::fs::write(file, v);
}
