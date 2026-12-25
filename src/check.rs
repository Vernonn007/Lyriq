//! `lyriq --sheet <file> [first style] [w] [h]`: draws every style at a few moments of the sample verse into one raw picture, for checking.
use crate::{gfx::*, song::*, styles::*};

pub fn sheet(args: &[String]) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let g = Gfx::new()?;
    let fx = Fx::new(&g)?;
    if args.get(1).is_some_and(|a| a == "film") {
        return film(&g, &fx, args);
    }
    // with "strip <style> <from> <step>": forty moments of one style
    let strip = args.get(1).is_some_and(|a| a == "strip");
    let num = |i: usize| args.get(i).and_then(|a| a.parse::<f64>().ok()).unwrap_or(0.0);
    let (tw, th) = if strip { (384.0, 216.0) } else { (320.0, 180.0) };
    let times: Vec<f64> =
        if strip { (0..40).map(|i| num(3) + num(4) * i as f64).collect() } else { vec![900.0, 2350.0, 3080.0, 3700.0, 5480.0, 6900.0] };
    let list: Vec<Style> = if strip { ALL.into_iter().filter(|s| format!("{s:?}") == args[2]).collect() } else { ALL.to_vec() };
    let cols = if strip { 5 } else { 6 };
    let page = g.texture((tw * cols as f64) as u32, (th * if strip { 8.0 } else { ALL.len() as f64 }) as u32)?;
    let tile = g.texture(960, 540)?;
    let mut cost = vec![];
    let mut extra = Extra {
        quality: 1.0,
        glow: [Col::hex(0xFFB46B), Col::hex(0x9A9BFF), Col::hex(0x7CE0C0), Col::hex(0x181020)],
        playing: true,
        secs: 200.0,
        ..Default::default()
    };
    for a in args {
        if let Some((k, v)) = a.split_once('=') {
            extra.set.set(k, serde_json::from_str::<serde_json::Value>(v).unwrap_or_else(|_| v.into()));
        }
    }
    let pal = [Col::hex(0xFFB46B), Col::hex(0x9A9BFF), Col::hex(0x7CE0C0)];
    for (row, st) in list.iter().enumerate() {
        let song = if let Some(t) = args.iter().find_map(|a| a.strip_prefix("text=")) {
            crate::messages::sung(&t.split('|').collect::<Vec<_>>())
        } else if args.get(5).is_some_and(|a| a == "trial") {
            crate::messages::trial()
        } else if args.get(5).is_some_and(|a| a == "long") {
            // slow, longer lines, for the looks that need them
            Song::new(
                (0..14)
                    .map(|i| {
                        let a = 500.0 + i as f64 * 3600.0;
                        let t = ["Hold on to the light", "It was not that long ago", "You and me", "We could have had it all tonight"][i % 4];
                        let n = t.split(' ').count() as f64;
                        Line {
                            a,
                            b: a + 3300.0,
                            words: t
                                .split(' ')
                                .enumerate()
                                .map(|(k, w)| Word { t: w.into(), a: a + 3300.0 * k as f64 / n, b: a + 3300.0 * (k as f64 + 0.9) / n })
                                .collect(),
                        }
                    })
                    .collect(),
                60000.0,
            )
        } else {
            Song::sample(*st == Style::Needle)
        };
        let mut s = Stage::new(*st);
        let (mut p, mut k) = (0.0, 0);
        let mut worst = 0.0f64;
        let mut all: Vec<(f64, f64)> = vec![];
        let mut sum = 0.0;
        let mut n = 0.0;
        while k < times.len() {
            let clock = ("7:58".to_string(), "Thu 24 Dec".to_string());
            let beat = f64::exp(-(p % 520.0) / 104.0) * 0.8;
            extra.level = crate::audio::Level { bass: beat, mid: beat * 0.6, treb: beat * 0.5, beat };
            extra.time = p / 1000.0;
            let x = Cx {
                song: &song,
                p,
                dt: 1.0 / 60.0,
                now: p / 1000.0,
                w: 960.0,
                h: 540.0,
                c: [pal[0], pal[1], Col::hex(0xF2F2F4)],
                pal: &pal,
                chip: false,
                bass: 0.3,
                title: args.iter().find_map(|a| a.strip_prefix("title=")).unwrap_or("Sample"),
                artist: "Lyriq",
                cover: None,
                clock: &clock,
                ribbon: false,
                dots: true,
                ex: &extra,
            };
            let t0 = std::time::Instant::now();
            if p == 0.0 {
                // the shaders are compiled in the background: give them time
                for _ in 0..if strip { 60 } else { 12 } {
                    s.prepare(&g, &fx, &x, 1.0);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            s.prepare(&g, &fx, &x, 1.0);
            g.begin(Some(&tile), Some(Col::hex(0x0A0A0E)));
            s.draw(&mut Cv::new(&g, Mat::ID), &x);
            g.end()?;
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if p > 200.0 {
                all.push((ms, p));
                worst = worst.max(ms);
                sum += ms;
                n += 1.0;
            }
            if p >= times[k] {
                g.begin(Some(&page), None);
                Cv::new(&g, Mat::ID).image(&tile.bmp, tw * (k % cols) as f64, th * (row + k / cols) as f64, tw - 2.0, th - 2.0, 1.0);
                g.end()?;
                k += 1;
            }
            p += 1000.0 / 60.0;
        }
        if strip {
            all.sort_by(|a, b| b.0.total_cmp(&a.0));
            let l: Vec<String> = all.iter().take(8).map(|a| format!("{:.0} ms at {:.0}", a.0, a.1)).collect();
            println!("slowest: {}; the middle one {:.2} ms", l.join(", "), all[all.len() / 2].0);
        }
        cost.push(format!("{st:?}: mean {:.2} ms, worst {:.1} ms", sum / n, worst));
    }
    let pic = g.read(&page)?;
    std::fs::write(&args[0], &pic.px)?;
    println!("{}x{}\n{}", pic.w, pic.h, cost.join("\n"));
    Ok(())
}

/// `lyriq --sheet <file> film <style> <background> <cover 0-3> <from ms> <to ms> [Setting=value]`: a style over a background as raw
/// pictures, 960x540 and 20 a second. The pictures in the README are made with it.
fn film(g: &Gfx, fx: &Fx, args: &[String]) -> std::result::Result<(), Box<dyn std::error::Error>> {
    use crate::{art, scene::*, settings::Settings};
    use std::io::Write;
    const W: u32 = 960;
    const H: u32 = 540;
    let num = |i: usize| args.get(i).and_then(|a| a.parse::<f64>().ok()).unwrap_or(0.0);
    let st = ALL.into_iter().find(|s| format!("{s:?}") == args[2]).ok_or("no such style")?;
    let back = crate::prefs::BACKS.iter().map(|b| b.1).find(|b| format!("{b:?}") == args[3]).ok_or("no such background")?;
    let cover = made_up(num(4) as usize);
    let look = Look::new(g, &cover, &art::backdrop(&cover, 0.65, W as f64 / H as f64, false))?;
    let pal: Vec<Col> = art::palette(&cover);
    let c0 = pal[0].readable();
    let c1 = pal.get(1).map_or(c0.mix(Col::WHITE, 0.55), |c| c.readable());
    let mut set = Settings::default();
    for a in args {
        if let Some((k, v)) = a.split_once('=') {
            set.set(k, serde_json::from_str::<serde_json::Value>(v).unwrap_or_else(|_| v.into()));
        }
    }
    let song = Song::sample(false);
    let mut sc = Scenes::new(g)?;
    let mut s = Stage::new(st);
    let (scene, words, page) = (g.texture(W, H)?, g.texture(W, H)?, g.texture(W, H)?);
    let mut ex = Extra { set: set.clone(), glow: look.glow, quality: 1.0, playing: true, secs: 200.0, ..Default::default() };
    let clock = ("7:58".to_string(), "Fri 25 Dec".to_string());
    let own = Stage::covers(st, &set);
    let shader = back.is_scene() && !own;
    let mirror = shader && matches!(back, Back::Aurora | Back::Rain);
    let mut out = std::io::BufWriter::new(std::fs::File::create(&args[0])?);
    // the shaders are made in the background, and the rain needs a while to cover the glass
    let start = std::time::Instant::now();
    let warm = if back == Back::Rain { 9.0 } else { 3.0 };
    let (mut p, mut n) = (0.0, 0u64);
    let mut now = std::time::Instant::now();
    loop {
        let ready = start.elapsed().as_secs_f64() > warm;
        let beat = f64::exp(-(p % 520.0) / 104.0) * 0.8;
        let lv = crate::audio::Level { bass: beat, mid: beat * 0.6, treb: beat * 0.5, beat };
        let time = 40.0 + p / 1000.0;
        (ex.level, ex.time) = (lv, time);
        ex.sky = (shader && back == Back::MilkyWay).then_some(sc.sky);
        ex.link = sc.link.clone();
        let dt = 1.0 / 60.0;
        let x = Cx {
            song: &song,
            p,
            dt,
            now: p / 1000.0,
            w: W as f64,
            h: H as f64,
            c: [c0, c1, Col::hex(0xF2F2F4)],
            pal: &pal,
            chip: back != Back::Default && back != Back::Black && !own,
            bass: beat,
            title: "Sample song",
            artist: "Lyriq",
            cover: Some(&look.cover),
            clock: &clock,
            ribbon: false,
            dots: true,
            ex: &ex,
        };
        s.prepare(g, fx, &x, 1.0);
        sc.feel(&lv, dt);
        let shot = n % 3 == 0;
        if shot || !ready {
            if shader {
                sc.shine = Stage::shine(st);
                if mirror {
                    g.begin(Some(&words), Some(Col::BLACK.a(0.0)));
                    s.draw(&mut Cv::new(g, Mat::ID), &x);
                    g.end()?;
                }
                sc.shade(g, back, &scene, Some(&look), Some(&words), time, dt * 3.0, &lv, &set, 1.0);
            }
            g.begin(Some(&page), Some(Col::BLACK));
            let mut cv = Cv::new(g, Mat::ID);
            let (w, h) = (W as f64, H as f64);
            if !own {
                match back {
                    Back::Album | Back::Animated => album(&mut cv, &look, w, h, 1.0, 50.0, true, 1.0),
                    Back::Default => soft_glow(&mut cv, w, h, &pal, p / 1000.0),
                    _ if shader => {
                        cv.image(&scene.bmp, 0.0, 0.0, w, h, 1.0);
                        sc.over(&mut cv, back, Some(&look), w, h, &set);
                    }
                    _ => {}
                }
            }
            if mirror {
                cv.image(&words.bmp, 0.0, 0.0, w, h, 1.0);
            } else {
                s.draw(&mut cv, &x);
            }
            g.end()?;
        }
        if !ready {
            std::thread::sleep(std::time::Duration::from_millis(16));
            continue;
        }
        if shot && p >= num(5) {
            out.write_all(&g.read(&page)?.px)?;
        }
        n += 1;
        p += 1000.0 / 60.0;
        if p >= num(6) {
            break;
        }
        // the rain falls by the clock on the wall
        if shot && back == Back::Rain {
            std::thread::sleep(std::time::Duration::from_millis(50).saturating_sub(now.elapsed()));
            now = std::time::Instant::now();
        }
    }
    out.flush()?;
    Ok(())
}

/// A made-up album cover: a low sun over hills, in one of four sets of colours.
pub fn made_up(n: usize) -> Pic {
    let [top, low, sun, hill] = [
        [0x2A1B5A, 0xE0507A, 0xFFD08A, 0x3A1030],
        [0x06283D, 0x1FA2A8, 0xF7F3C6, 0x04161F],
        [0x3B0F2B, 0xF2682A, 0xFFE27A, 0x240A18],
        [0x1A1F5C, 0x7A5CFF, 0xFF9AD5, 0x0B0D2A],
    ][n % 4]
        .map(Col::hex);
    let mut px = vec![];
    for y in 0..700 {
        for x in 0..700 {
            let (u, v) = (x as f64 / 700.0, y as f64 / 700.0);
            let mut c = top.mix(low, (v * 1.25).min(1.0));
            let d = (u - 0.6).hypot(v - 0.42);
            c = c.mix(sun, (1.0 - d * 2.6).clamp(0.0, 1.0) * 0.7);
            c = c.mix(sun, ((0.15 - d) * 350.0 + 0.5).clamp(0.0, 1.0));
            for (i, (a, b)) in [(0.62, 5.0), (0.74, 7.5), (0.86, 4.0)].into_iter().enumerate() {
                let edge = a + 0.05 * (u * b + i as f64 * 2.1).sin() + 0.02 * (u * b * 2.7 + i as f64).cos();
                c = c.mix(low.mix(hill, 0.45 + 0.27 * i as f64), ((v - edge) * 350.0 + 0.5).clamp(0.0, 1.0));
            }
            px.extend([(c.b * 255.0) as u8, (c.g * 255.0) as u8, (c.r * 255.0) as u8, 255]);
        }
    }
    Pic { w: 700, h: 700, px }
}
