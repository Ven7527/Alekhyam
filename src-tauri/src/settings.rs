//! Per-user preferences that outlive a session: recent files, export
//! choices, panel layout, tab visibility. Stored as JSON in the platform's
//! config directory and written after every change.

use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MAX_RECENT: usize = 8;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub recentFiles: Vec<String>,
    pub lastDir: Option<String>,
    pub exportDpi: f64,
    pub exportFormat: String,
    pub exportTransparent: bool,
    pub exportFilename: String,
    pub tabVisible: IndexMap<String, bool>,
    pub iconSize: u32,
    pub liveReload: bool,
    pub autoPlot: bool,
    pub panelWidth: f64,
    /// "dark" (default), "light", or "system".
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recentFiles: Vec::new(),
            lastDir: None,
            exportDpi: 300.0,
            exportFormat: "PNG".into(),
            exportTransparent: false,
            exportFilename: "plot".into(),
            tabVisible: ["series", "axes", "style", "advanced", "export"].iter().map(|t| (t.to_string(), true)).collect(),
            iconSize: 24,
            liveReload: true,
            autoPlot: true,
            panelWidth: 500.0,
            theme: "dark".into(),
        }
    }
}

impl Settings {
    /// Load, falling back to defaults field by field: a corrupted value must
    /// never stop the app from starting.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else { return Self::default() };
        let Ok(value) = serde_json::from_str::<Value>(&text) else { return Self::default() };
        Self::default().merged(&value).sanitised()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        alekhyamCore::project::writeAtomically(path, text.as_bytes())
    }

    /// Apply a partial update; keys that do not fit are ignored.
    pub fn merged(&self, patch: &Value) -> Self {
        let mut base = serde_json::to_value(self).unwrap_or(Value::Null);
        if let (Value::Object(b), Value::Object(p)) = (&mut base, patch) {
            for (k, v) in p {
                if !b.contains_key(k) {
                    continue;
                }
                let mut trial = b.clone();
                trial.insert(k.clone(), v.clone());
                if serde_json::from_value::<Settings>(Value::Object(trial)).is_ok() {
                    b.insert(k.clone(), v.clone());
                }
            }
        }
        serde_json::from_value::<Settings>(base).unwrap_or_else(|_| self.clone()).sanitised()
    }

    fn sanitised(mut self) -> Self {
        if !self.exportDpi.is_finite() {
            self.exportDpi = 300.0;
        }
        self.exportDpi = self.exportDpi.clamp(72.0, 600.0);
        if !["PNG", "PDF", "SVG"].contains(&self.exportFormat.as_str()) {
            self.exportFormat = "PNG".into();
        }
        if ![18, 24, 30, 38].contains(&self.iconSize) {
            self.iconSize = 24;
        }
        if !self.panelWidth.is_finite() {
            self.panelWidth = 500.0;
        }
        self.panelWidth = self.panelWidth.clamp(460.0, 560.0);
        for tab in ["series", "axes", "style", "advanced", "export"] {
            self.tabVisible.entry(tab.to_owned()).or_insert(true);
        }
        if !self.tabVisible.values().any(|v| *v) {
            self.tabVisible.insert("series".into(), true);
        }
        self.recentFiles.truncate(MAX_RECENT);
        self
    }

    pub fn addRecent(&mut self, path: &Path) {
        let p = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()).display().to_string();
        self.recentFiles.retain(|r| *r != p);
        self.recentFiles.insert(0, p);
        self.recentFiles.truncate(MAX_RECENT);
        if let Some(dir) = path.parent() {
            self.lastDir = Some(dir.display().to_string());
        }
    }

    pub fn lastDir(&self) -> Option<PathBuf> {
        self.lastDir.as_ref().map(PathBuf::from).filter(|p| p.is_dir())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn corruptedValuesFallBack() {
        let s = Settings::default().merged(&json!({"exportDpi": "lots", "iconSize": 31, "exportFormat": "BMP", "liveReload": false, "unknown": 1}));
        assert_eq!(s.exportDpi, 300.0);
        assert_eq!(s.iconSize, 24);
        assert_eq!(s.exportFormat, "PNG");
        assert!(!s.liveReload);
    }

    #[test]
    fn hidingEveryTabKeepsOne() {
        let s = Settings::default().merged(&json!({"tabVisible": {"series": false, "axes": false, "style": false, "advanced": false, "export": false}}));
        assert!(s.tabVisible["series"]);
    }

    #[test]
    fn recentListIsCappedAndDeduped() {
        let mut s = Settings::default();
        for i in 0..10 {
            s.addRecent(Path::new(&format!("/nonexistent/f{i}.csv")));
        }
        s.addRecent(Path::new("/nonexistent/f3.csv"));
        assert_eq!(s.recentFiles.len(), MAX_RECENT);
        assert_eq!(s.recentFiles[0], "/nonexistent/f3.csv");
        assert_eq!(s.recentFiles.iter().filter(|r| r.ends_with("f3.csv")).count(), 1);
    }

    #[test]
    fn missingFileGivesDefaults() {
        assert_eq!(Settings::load(Path::new("/nonexistent/settings.json")), Settings::default());
    }
}
