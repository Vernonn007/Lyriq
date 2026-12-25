//! The map in a chat bubble: where a place is, a way to it, and the streets around, from OpenStreetMap and the public route servers. What
//! was found is kept on disk, in the same places as the older version's.

use crate::{gfx::*, net, settings::folder};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BinaryHeap, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{mpsc::channel, Arc, Mutex, OnceLock};
use std::time::Duration;

type P = (f64, f64);
pub struct Way {
    pub pts: Vec<P>,
    pub class: usize,
    pub name: Option<String>,
}
#[derive(Clone)]
pub struct Step {
    pub along: f64,
    pub text: String,
    pub turn: String,
    pub kind: String,
}
/// Everything is in the map's own pixels, from the top left corner of the overview.
#[derive(Default)]
pub struct Map {
    id: u64,
    z: i32,
    origin: P,
    lat: f64,
    pub w: f64,
    pub h: f64,
    pub from: P,
    tiles: Vec<(Pic, f64, f64)>,
    pub route: Vec<P>,
    pub steps: Vec<Step>,
    pub roads: Vec<Way>,
    water: Vec<Vec<P>>,
    parks: Vec<Vec<P>>,
    houses: Vec<Vec<P>>,
    sea: Vec<Vec<P>>,
    pub metres: f64,
    pub secs: f64,
    pub label: String,
    pub dest: String,
    pub made_up: bool,
    pub drawn: bool,
    pub guess: bool,
}
impl Map {
    pub fn metres_per(&self) -> f64 {
        156543.03392 * self.lat.to_radians().cos() / 2f64.powi(self.z)
    }
}
#[derive(Clone)]
struct Route {
    pts: Vec<P>,
    steps: Vec<(f64, f64, String, String, String)>,
    metres: f64,
    secs: f64,
    guess: bool,
}

pub fn table(kind: &str) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
    include_str!("../assets/messages.txt")
        .lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, '\t');
            Some((p.next()?, p.next()?, p.next()?))
        })
        .filter(move |r| r.0 == kind)
        .map(|r| (r.1, r.2))
}
fn whole(text: &str, key: &str) -> Option<usize> {
    let mut at = 0;
    while let Some(i) = text[at..].find(key).map(|i| i + at) {
        let e = i + key.len();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        if edge(text[..i].chars().next_back()) && edge(text[e..].chars().next()) {
            return Some(i);
        }
        at = i + text[i..].chars().next().map_or(1, |c| c.len_utf8());
    }
    None
}
/// A place a lyric names, and where in the text.
pub fn landmark(text: &str) -> Option<(&'static str, usize)> {
    let low = text.to_lowercase();
    table("place").find_map(|(k, l)| whole(&low, k).map(|i| (l, i))).or_else(|| table("cap").find_map(|(k, l)| whole(text, k).map(|i| (l, i))))
}
/// Other sights in the same city, so that a song doesn't go to the same one every time.
pub fn sights(l: &str) -> Vec<String> {
    table("more").find(|m| m.0 == l).map_or(vec![l.to_string()], |m| m.1.split('|').map(String::from).collect())
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}
fn famous(seed: &str) -> String {
    let v: Vec<_> = table("famous").collect();
    v[(hash(seed) >> 9) as usize % v.len()].1.into()
}

enum Has {
    Coming,
    Early(Arc<Map>),
    Done(Arc<Map>),
}
fn kept() -> &'static Mutex<HashMap<String, Has>> {
    static M: OnceLock<Mutex<HashMap<String, Has>>> = OnceLock::new();
    M.get_or_init(Default::default)
}
fn dir() -> PathBuf {
    folder().join("Maps")
}
fn first_artist(a: &str) -> String {
    let low = a.to_lowercase();
    let mut n = a.len();
    for s in [" feat", " ft.", " & ", ",", ";", " x ", " with ", "/"] {
        if let Some(i) = low.find(s).filter(|i| *i > 0 && a.is_char_boundary(*i)) {
            n = n.min(i);
        }
    }
    a[..n].trim().into()
}

/// The map for a place ("#home:n" is the artist's home town); None while it is being found.
pub fn get(place: &str, artist: &str, title: &str) -> Option<Arc<Map>> {
    let key =
        if let Some(n) = place.strip_prefix("#home") { format!("v3a:{}{n}", first_artist(artist).to_lowercase()) } else { format!("v3p:{place}") };
    let mut m = kept().lock().unwrap();
    match m.get(&key) {
        Some(Has::Early(d) | Has::Done(d)) => return Some(d.clone()),
        Some(Has::Coming) => return None,
        None => {}
    }
    m.insert(key.clone(), Has::Coming);
    drop(m);
    let (p, a, t) = (place.to_string(), artist.to_string(), title.to_string());
    std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let r = build(&key, &p, &a, &t);
        kept().lock().unwrap().insert(key, Has::Done(Arc::new(r)));
    });
    None
}
fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0)
}
fn ask(url: &str) -> Option<Value> {
    serde_json::from_str(&net::text(url, "")?).ok()
}
fn home(artist: &str) -> Option<String> {
    if artist.is_empty() {
        return None;
    }
    let v = ask(&format!("https://musicbrainz.org/ws/2/artist/?fmt=json&limit=1&query=artist:{}", net::esc(&format!("\"{artist}\""))))?;
    let a = &v["artists"][0];
    if num(&a["score"]) < 90.0 {
        return None;
    }
    a["begin-area"]["name"].as_str().or(a["area"]["name"].as_str()).map(String::from)
}
fn find(q: &str) -> Option<(f64, f64, String)> {
    let v = ask(&format!("https://nominatim.openstreetmap.org/search?format=json&limit=1&q={}", net::esc(q)))?;
    let r = v.get(0)?;
    let p: Vec<&str> = r["display_name"].as_str().unwrap_or(q).split(',').map(|s| s.trim()).collect();
    Some((num(&r["lat"]), num(&r["lon"]), if p.len() > 1 { format!("{}, {}", p[0], p[p.len() - 1]) } else { q.into() }))
}

fn build(key: &str, place: &str, artist: &str, title: &str) -> Map {
    let _ = std::fs::create_dir_all(dir());
    let index = dir().join("places.json");
    let read = || std::fs::read_to_string(&index).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(json!({}));
    let old = read()[key].clone();
    let mut label = old["Label"].as_str().unwrap_or(place).to_string();
    let v = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mut route = (v(&old["Pts"]).len() > 1).then(|| Route {
        pts: v(&old["Pts"]).iter().map(|p| (num(&p[0]), num(&p[1]))).collect(),
        steps: v(&old["Steps"]).iter().map(|q| (num(&q["Lat"]), num(&q["Lon"]), s(&q["Text"]), s(&q["Mod"]), s(&q["Type"]))).collect(),
        metres: num(&old["Dist"]),
        secs: num(&old["Dur"]),
        guess: false,
    });
    if route.is_none() {
        if label.starts_with("#home") {
            let n: usize = label.strip_prefix("#home:").and_then(|n| n.parse().ok()).unwrap_or(0);
            let first =
                home(&first_artist(artist)).map_or_else(|| famous(&format!("{artist}{title}")), |t| landmark(&t).map_or(t.clone(), |l| l.0.into()));
            let v = sights(&first);
            label = v[n % v.len()].clone();
        }
        let mut at = find(&label);
        if at.is_none() && !label.contains(',') {
            label = famous(&format!("{artist}{title}"));
            at = find(&label);
        }
        if let Some((lat, lon, name)) = at {
            let h = hash(&format!("{artist}|{title}")) >> 20;
            let b = ((h % 360) as f64).to_radians();
            let d = 520.0 + (h % 260) as f64;
            let from = (lat + d * b.cos() / 111320.0, lon + d * b.sin() / (111320.0 * lat.to_radians().cos()));
            if !label.contains(',') {
                label = name;
            }
            route = drive(from, (lat, lon), &label);
            if let Some(r) = &route {
                let mut all = read();
                all[key] = json!({ "Label": label, "Dist": r.metres, "Dur": r.secs, "Pts": r.pts.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>(), "Steps": r.steps.iter().map(|s| json!({ "Lat": s.0, "Lon": s.1, "Text": s.2, "Mod": s.3, "Type": s.4 })).collect::<Vec<_>>() });
                let _ = std::fs::write(&index, all.to_string());
            } else {
                crate::log(&format!("map: no route to {label}"));
                route = Some(Route { pts: vec![from, (from.0, lon), (lat, lon)], steps: vec![], metres: 0.0, secs: 0.0, guess: true });
            }
        } else {
            crate::log(&format!("map: {label} not found"));
        }
    }
    match route {
        Some(r) => compose(key, r, &label),
        None => stand_in(if label.starts_with('#') { famous(title) } else { label }, hash(key)),
    }
}
/// With no connection: a made-up way through made-up streets.
fn stand_in(label: String, seed: u64) -> Map {
    let mut r = crate::poster::Dice(seed);
    let (mut x, mut y) = (60.0 + r.f() * 60.0, 150.0 + r.f() * 30.0);
    let mut route = vec![(x, y)];
    for i in 0..4 {
        if i % 2 == 0 {
            x += 80.0 + r.f() * 70.0;
        } else {
            y = (y + if r.f() < 0.5 { -1.0 } else { 1.0 } * (30.0 + r.f() * 50.0)).clamp(30.0, 185.0);
        }
        route.push((x, y));
    }
    route.push(((x + 60.0).min(500.0), y));
    Map { id: seed, w: 560.0, h: 215.0, route, label, made_up: true, ..Default::default() }
}
fn drive(a: P, b: P, dest: &str) -> Option<Route> {
    let (tx, rx) = channel();
    for s in ["https://routing.openstreetmap.de/routed-car/route/v1/driving/", "https://router.project-osrm.org/route/v1/driving/"] {
        let tx = tx.clone();
        let u = format!("{s}{},{};{},{}?overview=full&geometries=geojson&steps=true", a.1, a.0, b.1, b.0);
        std::thread::spawn(move || {
            let _ = tx.send(net::get(&u, "").filter(|r| r.0 == 200).and_then(|r| serde_json::from_slice::<Value>(&r.1).ok()));
        });
    }
    drop(tx);
    let name = dest.split(',').next().unwrap_or("").trim();
    while let Ok(r) = rx.recv_timeout(Duration::from_secs(9)) {
        let Some(v) = r else { continue };
        let r = &v["routes"][0];
        let pts: Vec<P> = r["geometry"]["coordinates"].as_array().into_iter().flatten().map(|c| (num(&c[1]), num(&c[0]))).collect();
        if pts.len() < 2 {
            continue;
        }
        let mut steps = vec![];
        for l in r["legs"].as_array().into_iter().flatten() {
            for q in l["steps"].as_array().into_iter().flatten() {
                let m = &q["maneuver"];
                let s = |v: &Value| v.as_str().unwrap_or("").to_string();
                let (k, t, n) = (s(&m["type"]), s(&m["modifier"]), s(&q["name"]));
                steps.push((num(&m["location"][1]), num(&m["location"][0]), told(&k, &t, &n, name), t, k));
            }
        }
        return Some(Route { pts, steps, metres: num(&r["distance"]), secs: num(&r["duration"]), guess: false });
    }
    None
}
fn told(kind: &str, m: &str, name: &str, dest: &str) -> String {
    let on = if name.is_empty() { String::new() } else { format!(" onto {name}") };
    match kind {
        "depart" => {
            if name.is_empty() {
                "Start".into()
            } else {
                format!("Start on {name}")
            }
        }
        "arrive" => format!("Arrive at {dest}"),
        "turn" | "end of road" => format!("Turn {m}").trim_end().to_string() + &on,
        "new name" => format!("Continue{on}"),
        "continue" => {
            if m.is_empty() || m == "straight" {
                format!("Continue{on}")
            } else {
                format!("Keep {m}{on}")
            }
        }
        "merge" => format!("Merge{on}"),
        "on ramp" => format!("Take the ramp{on}"),
        "off ramp" => format!("Take the exit{on}"),
        "fork" => format!("Keep {} at the fork{on}", if m.is_empty() { "going".into() } else { m.replace("slight ", "") }),
        "roundabout" | "rotary" | "roundabout turn" => format!("At the roundabout, take the exit{on}"),
        _ => {
            if m.is_empty() {
                format!("Continue{on}")
            } else {
                format!("Go {m}{on}")
            }
        }
    }
}
fn world(lat: f64, lon: f64, z: i32) -> P {
    let n = 256.0 * 2f64.powi(z);
    let r = lat.to_radians();
    ((lon + 180.0) / 360.0 * n, (1.0 - (r.tan() + 1.0 / r.cos()).ln() / std::f64::consts::PI) / 2.0 * n)
}
fn unworld(x: f64, y: f64, z: i32) -> P {
    let n = 256.0 * 2f64.powi(z);
    ((std::f64::consts::PI * (1.0 - 2.0 * y / n)).sinh().atan().to_degrees(), x / n * 360.0 - 180.0)
}
fn span(p: &[P]) -> (f64, f64, f64, f64) {
    p.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, q| (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1)))
}
fn far(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
/// How far along a way each of its points is.
pub fn along(p: &[P]) -> Vec<f64> {
    let mut v = vec![0.0; p.len()];
    for i in 1..p.len() {
        v[i] = v[i - 1] + far(p[i], p[i - 1]);
    }
    v
}

fn compose(key: &str, r: Route, label: &str) -> Map {
    let (w, h) = (560.0, 215.0);
    let mut z = 17;
    let mut pts;
    loop {
        pts = r.pts.iter().map(|p| world(p.0, p.1, z)).collect::<Vec<_>>();
        let b = span(&pts);
        if (b.2 - b.0) * 1.3 <= w && (b.3 - b.1) * 1.5 <= h || z <= 3 {
            break;
        }
        z -= 1;
    }
    let b = span(&pts);
    let o = ((b.0 + b.2) / 2.0 - w / 2.0, (b.1 + b.3) / 2.0 - h / 2.0);
    let rel = |p: P| (p.0 - o.0, p.1 - o.1);
    let route: Vec<P> = pts.into_iter().map(rel).collect();
    let al = along(&route);
    let steps = r
        .steps
        .iter()
        .map(|s| {
            let p = rel(world(s.0, s.1, z));
            let k = (0..route.len()).min_by(|a, b| far(route[*a], p).total_cmp(&far(route[*b], p))).unwrap_or(0);
            Step { along: al[k], text: s.2.clone(), turn: s.3.clone(), kind: s.4.clone() }
        })
        .collect::<Vec<_>>();
    let new = |id: u64| Map {
        id,
        z,
        origin: o,
        lat: r.pts[r.pts.len() - 1].0,
        w,
        h,
        route: route.clone(),
        steps: steps.clone(),
        metres: r.metres,
        secs: r.secs,
        label: label.into(),
        dest: label.split(',').next().unwrap_or("").trim().into(),
        guess: r.guess,
        ..Default::default()
    };
    let id = hash(key);
    let mut d = new(id);
    // ready-made pictures of the streets first, so that something is there soon; then the streets themselves
    let (tx, rx) = channel();
    let mut n = 0;
    for tx0 in (o.0 / 256.0).floor() as i64 - 1..=((o.0 + w) / 256.0).floor() as i64 + 1 {
        for ty in (o.1 / 256.0).floor() as i64 - 1..=((o.1 + h) / 256.0).floor() as i64 + 1 {
            let tx = tx.clone();
            n += 1;
            std::thread::spawn(move || {
                unsafe {
                    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
                }
                let _ = tx.send(tile(z, tx0, ty).map(|p| (p, tx0 as f64 * 256.0, ty as f64 * 256.0)));
            });
        }
    }
    for _ in 0..n {
        if let Ok(Some(t)) = rx.recv_timeout(Duration::from_secs(20)) {
            d.tiles.push((t.0, t.1 - o.0, t.2 - o.1));
        }
    }
    d.made_up = d.tiles.is_empty();
    let d = Arc::new(d);
    if !r.guess {
        kept().lock().unwrap().insert(key.into(), Has::Early(d.clone()));
    }
    let mut v = new(id ^ 1);
    let (n1, w1) = unworld(o.0 - w * 0.3, o.1 - h * 0.66, z);
    let (s1, e1) = unworld(o.0 + w * 1.3, o.1 + h * 1.66, z);
    if streets(&mut v, s1, w1, n1, e1) {
        v.drawn = true;
        if v.guess && walk(&mut v) {
            v.guess = false;
        }
        return v;
    }
    drop(v);
    let mut r = new(id);
    r.made_up = d.made_up;
    r.tiles = d.tiles.clone();
    r
}
fn tile(z: i32, x: i64, y: i64) -> Option<Pic> {
    let n = 1i64 << z;
    if y < 0 || y >= n {
        return None;
    }
    let x = x.rem_euclid(n);
    let f = dir().join(format!("osm_{z}_{x}_{y}.png"));
    let b = std::fs::read(&f).ok().or_else(|| {
        let b = net::get(&format!("https://tile.openstreetmap.org/{z}/{x}/{y}.png"), "").filter(|r| r.0 == 200)?.1;
        let _ = std::fs::write(&f, &b);
        Some(b)
    })?;
    let mut p = decode(&b).ok()?;
    // the daylight map in night colours: navy water, dark green parks, light grey streets and labels
    for q in p.px.chunks_exact_mut(4) {
        let (b, g, r) = (q[0] as f64 / 255.0, q[1] as f64 / 255.0, q[2] as f64 / 255.0);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let (l, d) = ((mx + mn) / 2.0, mx - mn);
        let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0f64).abs() + 1e-9) };
        let hue = if d > 0.0 {
            (60.0
                * if mx == r {
                    (g - b) / d % 6.0
                } else if mx == g {
                    (b - r) / d + 2.0
                } else {
                    (r - g) / d + 4.0
                })
            .rem_euclid(360.0)
        } else {
            0.0
        };
        let c = if s > 0.18 && (175.0..=235.0).contains(&hue) && l > 0.5 {
            [24, 36, 56]
        } else if s > 0.14 && (70.0..=165.0).contains(&hue) && l > 0.45 {
            [30, 44, 36]
        } else if l > 0.965 && s < 0.25 {
            [62, 67, 79]
        } else if s > 0.4 && l > 0.55 {
            [84, 89, 102]
        } else if l < 0.5 {
            let v = (118.0 + (0.5 - l) * 160.0) as i32;
            [v, v + 2, v + 8]
        } else {
            let v = (24.0 + (l - 0.5) / 0.47 * 14.0) as i32;
            [v, v + 2, v + 7]
        };
        for i in 0..3 {
            q[2 - i] = c[i].clamp(0, 255) as u8;
        }
    }
    Some(p)
}
fn streets(d: &mut Map, s: f64, w: f64, n: f64, e: f64) -> bool {
    let bb = format!("{s:.5},{w:.5},{n:.5},{e:.5}");
    let file = dir().join(format!("ov_{:016x}.json", hash(&bb)));
    let km2 = (n - s) * 111.32 * (e - w) * 111.32 * ((n + s) / 2.0).to_radians().cos();
    let race = |q: String| -> Option<String> {
        let (tx, rx) = channel();
        for u in [
            "https://overpass-api.de/api/interpreter",
            "https://overpass.private.coffee/api/interpreter",
            "https://maps.mail.ru/osm/tools/overpass/api/interpreter",
            "https://overpass.kumi.systems/api/interpreter",
        ] {
            let (tx, q) = (tx.clone(), q.clone());
            std::thread::spawn(move || {
                let r = net::post_slow(u, &[("data", &q)], 60000).filter(|r| r.0 == 200).and_then(|r| String::from_utf8(r.1).ok()).filter(|t| {
                    t.trim_start().starts_with('{') && t.contains("\"elements\"") && !(t.contains("\"remark\"") && t.contains("runtime error"))
                });
                let _ = tx.send(r);
            });
        }
        drop(tx);
        while let Ok(r) = rx.recv_timeout(Duration::from_secs(62)) {
            if r.is_some() {
                return r;
            }
        }
        None
    };
    let text = std::fs::read_to_string(&file).ok().or_else(|| {
        let roads = if km2 > 12.0 { "motorway|trunk|primary|secondary|tertiary|residential|unclassified|motorway_link|trunk_link|primary_link|secondary_link" } else { "motorway|trunk|primary|secondary|tertiary|residential|unclassified|living_street|service|pedestrian|motorway_link|trunk_link|primary_link|secondary_link|tertiary_link" }; let houses = if km2 <= 2.0 { format!("way[\"building\"]({bb});") } else { String::new() };
        let t = race(format!("[out:json][timeout:45][maxsize:134217728];(way[\"highway\"~\"^({roads})$\"]({bb});way[\"natural\"=\"water\"]({bb});relation[\"natural\"=\"water\"]({bb});way[\"waterway\"=\"riverbank\"]({bb});way[\"natural\"=\"coastline\"]({bb});way[\"leisure\"~\"^(park|garden|pitch|golf_course)$\"]({bb});relation[\"leisure\"=\"park\"]({bb});way[\"landuse\"~\"^(grass|recreation_ground|forest|meadow)$\"]({bb});{houses});out geom;")).or_else(|| race(format!("[out:json][timeout:30];(way[\"highway\"~\"^(motorway|trunk|primary|secondary|tertiary|residential|unclassified|motorway_link|trunk_link|primary_link|secondary_link)$\"]({bb});way[\"natural\"=\"water\"]({bb});way[\"natural\"=\"coastline\"]({bb});way[\"leisure\"=\"park\"]({bb}););out geom;")))?; let _ = std::fs::write(&file, &t); Some(t)
    });
    let Some(v) = text.and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return false };
    let (o, z) = (d.origin, d.z);
    let geo = |g: &Value| -> Vec<P> {
        g.as_array()
            .into_iter()
            .flatten()
            .map(|p| {
                let q = world(num(&p["lat"]), num(&p["lon"]), z);
                (q.0 - o.0, q.1 - o.1)
            })
            .collect()
    };
    let mut coast = vec![];
    for e in v["elements"].as_array().into_iter().flatten() {
        let tag = |k: &str| e["tags"][k].as_str();
        if e["type"] == "way" {
            let p = geo(&e["geometry"]);
            if p.len() < 2 {
                continue;
            }
            if let Some(h) = tag("highway") {
                let class = match h {
                    "motorway" | "trunk" => 5,
                    "primary" | "motorway_link" | "trunk_link" => 4,
                    "secondary" | "primary_link" => 3,
                    "tertiary" | "secondary_link" | "tertiary_link" => 2,
                    "residential" | "unclassified" | "living_street" => 1,
                    _ => 0,
                };
                d.roads.push(Way { pts: p, class, name: tag("name").map(String::from) });
            } else if tag("natural") == Some("coastline") {
                coast.push(p);
            } else if tag("natural") == Some("water") || tag("waterway") == Some("riverbank") {
                d.water.push(p);
            } else if tag("building").is_some() {
                if d.houses.len() < 4000 {
                    d.houses.push(p);
                }
            } else {
                d.parks.push(p);
            }
        } else {
            let wet = tag("natural") == Some("water");
            for m in e["members"].as_array().into_iter().flatten() {
                if m["role"].as_str().is_some_and(|r| r != "outer") {
                    continue;
                }
                let p = geo(&m["geometry"]);
                if p.len() > 2 {
                    if wet {
                        d.water.push(p)
                    } else {
                        d.parks.push(p)
                    }
                }
            }
        }
    }
    // the sea is whatever lies to the right of a coastline
    for c in coast {
        for q in c.windows(2) {
            let l = far(q[0], q[1]);
            if l < 1e-6 {
                continue;
            }
            let v = ((q[1].0 - q[0].0) / l, (q[1].1 - q[0].1) / l);
            let n = (-v.1 * 900.0, v.0 * 900.0);
            let (a, b) = ((q[0].0 - v.0 * 2.0, q[0].1 - v.1 * 2.0), (q[1].0 + v.0 * 2.0, q[1].1 + v.1 * 2.0));
            d.sea.push(vec![a, b, (b.0 + n.0, b.1 + n.1), (a.0 + n.0, a.1 + n.1)]);
        }
    }
    !d.roads.is_empty()
}
/// No route server answered: finds a way along the streets that were fetched.
fn walk(d: &mut Map) -> bool {
    let key = |p: P| ((p.0 * 8.0).round() as i64, (p.1 * 8.0).round() as i64);
    let mut ids: HashMap<(i64, i64), usize> = HashMap::new();
    let mut pos: Vec<P> = vec![];
    let mut adj: Vec<Vec<(usize, f64, usize)>> = vec![];
    for (wi, r) in d.roads.iter().enumerate() {
        if r.class == 0 && r.name.is_none() {
            continue;
        }
        let v: Vec<usize> = r
            .pts
            .iter()
            .map(|p| {
                *ids.entry(key(*p)).or_insert_with(|| {
                    pos.push(*p);
                    adj.push(vec![]);
                    pos.len() - 1
                })
            })
            .collect();
        for q in v.windows(2) {
            if q[0] == q[1] {
                continue;
            }
            let l = far(pos[q[0]], pos[q[1]])
                * if r.class >= 3 {
                    0.85
                } else if r.class == 0 {
                    1.4
                } else {
                    1.0
                };
            adj[q[0]].push((q[1], l, wi));
            adj[q[1]].push((q[0], l, wi));
        }
    }
    if pos.len() < 2 {
        return false;
    }
    let near = |p: P| (0..pos.len()).min_by(|a, b| far(pos[*a], p).total_cmp(&far(pos[*b], p))).unwrap();
    let (src, dst) = (near(d.route[0]), near(*d.route.last().unwrap()));
    if src == dst {
        return false;
    }
    let mut best = vec![f64::MAX; pos.len()];
    let mut prev = vec![(usize::MAX, 0); pos.len()];
    best[src] = 0.0;
    let mut q = BinaryHeap::new();
    q.push((std::cmp::Reverse(0u64), src));
    while let Some((std::cmp::Reverse(c), u)) = q.pop() {
        if u == dst {
            break;
        }
        if c as f64 / 1000.0 > best[u] + 0.01 {
            continue;
        }
        for (v, l, w) in &adj[u] {
            let n = best[u] + l;
            if n < best[*v] {
                best[*v] = n;
                prev[*v] = (u, *w);
                q.push((std::cmp::Reverse((n * 1000.0) as u64), *v));
            }
        }
    }
    if prev[dst].0 == usize::MAX {
        return false;
    }
    let (mut nodes, mut ways, mut c) = (vec![dst], vec![], dst);
    while c != src {
        ways.push(prev[c].1);
        c = prev[c].0;
        nodes.push(c);
    }
    nodes.reverse();
    ways.reverse();
    let p: Vec<P> = nodes.iter().map(|n| pos[*n]).collect();
    let al = along(&p);
    let name = |i: usize| d.roads[ways[i]].name.clone();
    let mut steps =
        vec![Step { along: 0.0, text: name(0).map_or("Start".into(), |n| format!("Start on {n}")), turn: String::new(), kind: "depart".into() }];
    for i in 1..ways.len() {
        if name(i) == name(i - 1) {
            continue;
        }
        let (a, b) = ((p[i].0 - p[i - 1].0, p[i].1 - p[i - 1].1), (p[i + 1].0 - p[i].0, p[i + 1].1 - p[i].1));
        let g = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1).to_degrees();
        let side = if g > 0.0 { "right" } else { "left" };
        let m = match g.abs() {
            x if x < 20.0 => "straight".into(),
            x if x < 60.0 => format!("slight {side}"),
            x if x < 135.0 => side.to_string(),
            _ => format!("sharp {side}"),
        };
        let on = name(i).map_or(String::new(), |n| format!(" onto {n}"));
        let st = m == "straight";
        steps.push(Step {
            along: al[i],
            text: if st { format!("Continue{on}") } else { format!("Turn {m}{on}") },
            kind: if st { "new name" } else { "turn" }.into(),
            turn: m,
        });
    }
    steps.push(Step { along: al[p.len() - 1], text: format!("Arrive at {}", d.dest), turn: String::new(), kind: "arrive".into() });
    d.metres = al[p.len() - 1] * d.metres_per();
    d.secs = d.metres / 8.3 + 20.0 * steps.iter().filter(|s| s.kind == "turn").count() as f64;
    let b = span(&p);
    d.from = ((b.0 + b.2) / 2.0 - d.w / 2.0, (b.1 + b.3) / 2.0 - d.h / 2.0);
    d.route = p;
    d.steps = steps;
    true
}

/// A map's streets as shapes, made the first time it is drawn.
pub struct Drawn {
    pub sea: Option<Shape>,
    pub parks: Option<Shape>,
    pub water: Option<Shape>,
    pub houses: Option<Shape>,
    pub roads: [Option<Shape>; 6],
    pub tiles: Vec<(windows::Win32::Graphics::Direct2D::ID2D1Bitmap1, f64, f64)>,
}
pub fn drawn(g: &Gfx, m: &Map) -> Rc<Drawn> {
    thread_local! { static D: RefCell<HashMap<u64, Rc<Drawn>>> = RefCell::default(); }
    D.with_borrow_mut(|d| {
        if d.len() > 14 {
            d.clear();
        }
        d.entry(m.id)
            .or_insert_with(|| {
                let s = |v: &[Vec<P>]| if v.is_empty() { None } else { g.outline_of(v, true) };
                Rc::new(Drawn {
                    sea: s(&m.sea),
                    parks: s(&m.parks),
                    water: s(&m.water),
                    houses: s(&m.houses),
                    roads: std::array::from_fn(|c| {
                        let v: Vec<Vec<P>> = m.roads.iter().filter(|r| r.class == c).map(|r| r.pts.clone()).collect();
                        if v.is_empty() {
                            None
                        } else {
                            g.outline_of(&v, false)
                        }
                    }),
                    tiles: m.tiles.iter().filter_map(|t| Some((g.bitmap(&t.0).ok()?, t.1, t.2))).collect(),
                })
            })
            .clone()
    })
}
pub fn test() -> Vec<(&'static str, bool)> {
    let way = |p: &[P], n: &str| Way { pts: p.to_vec(), class: 1, name: Some(n.into()) };
    let mut m = Map {
        w: 560.0,
        h: 215.0,
        z: 17,
        route: vec![(0.0, 0.0), (100.0, 100.0)],
        roads: vec![way(&[(0.0, 0.0), (100.0, 0.0)], "First Street"), way(&[(100.0, 0.0), (100.0, 100.0)], "Second Street")],
        ..Default::default()
    };
    let ok = walk(&mut m);
    let p = world(51.5, -0.12, 17);
    let q = unworld(p.0, p.1, 17);
    vec![
        (
            "maps: a place in a lyric",
            landmark("Back in New York tonight").map(|l| l.0) == Some("Times Square, New York")
                && landmark("a parisian").is_none()
                && landmark("I love LA").is_some(),
        ),
        ("maps: a way along the streets", ok && m.route.len() == 3 && m.steps.len() == 3 && m.steps[1].text == "Turn right onto Second Street"),
        ("maps: there and back", (q.0 - 51.5).abs() < 1e-9 && (q.1 + 0.12).abs() < 1e-9),
    ]
}
