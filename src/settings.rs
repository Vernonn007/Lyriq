//! The settings, in the same settings.json as the older Lyriq, which keeps everything in it that this version doesn't know.

use serde_json::{Map, Value};
use std::path::PathBuf;

pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Lyriq")
}

#[derive(Clone, Default)]
pub struct Settings {
    m: Map<String, Value>,
}

impl Settings {
    fn file() -> PathBuf {
        folder().join("settings.json")
    }
    fn read() -> Option<Map<String, Value>> {
        let t = std::fs::read_to_string(Self::file()).ok()?;
        match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(Value::Object(m)) => Some(m),
            _ => None,
        }
    }
    pub fn load() -> Settings {
        Settings { m: Self::read().unwrap_or_default() }
    }
    pub fn int(&self, k: &str, d: i64) -> i64 {
        self.m.get(k).and_then(|v| v.as_i64()).unwrap_or(d)
    }
    pub fn num(&self, k: &str, d: f64) -> f64 {
        self.m.get(k).and_then(|v| v.as_f64()).unwrap_or(d)
    }
    pub fn on(&self, k: &str, d: bool) -> bool {
        self.m.get(k).and_then(|v| v.as_bool()).unwrap_or(d)
    }
    pub fn text(&self, k: &str, d: &str) -> String {
        self.m.get(k).and_then(|v| v.as_str()).unwrap_or(d).to_string()
    }
    pub fn map(&self, k: &str) -> Option<&Map<String, Value>> {
        self.m.get(k).and_then(|v| v.as_object())
    }
    pub fn all(&self) -> &Map<String, Value> {
        &self.m
    }
    pub fn all_set(&mut self, m: Map<String, Value>) {
        self.m = m;
    }
    /// Writes everything. Whatever is in the file that isn't known here stays in it.
    pub fn save_all(&mut self) {
        let mut m = Self::read().unwrap_or_default();
        for (k, v) in &self.m {
            m.insert(k.clone(), v.clone());
        }
        self.m = m;
        self.put();
    }
    /// The timing nudge is kept for each sound device by the older version; here one nudge serves them all.
    pub fn set(&mut self, k: &str, v: impl Into<Value>) {
        self.m.insert(k.into(), v.into());
    }
    /// Writes one change into the file as it is now, so that nothing another copy of Lyriq has saved is lost. What is only being tried
    /// out in the settings window stays in use, and stays out of the file.
    pub fn save(&mut self, k: &str) {
        let mut f = match Self::read() {
            Some(m) => m,
            None if std::fs::metadata(Self::file()).is_ok_and(|q| q.len() > 0) => return, // unreadable: leave it alone
            None => self.m.clone(),
        };
        if let Some(v) = self.m.get(k) {
            f.insert(k.into(), v.clone());
        }
        Settings { m: f }.put();
    }
    fn put(&self) {
        let _ = std::fs::create_dir_all(folder());
        let tmp = folder().join("settings.json.new");
        if let Ok(t) = serde_json::to_string_pretty(&self.m) {
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(&tmp, Self::file());
            }
        }
    }
}
