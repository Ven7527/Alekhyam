//! `.plot` project files and JSON templates.
//!
//! A project is one self-contained JSON document: every loaded table as CSV
//! text, every image as base64 PNG, and the document itself (format 2:
//! page, grid, panels with their layers). Format 1 files (the Python app
//! and the first Rust version) are read and upgraded on open; projects are
//! always written as format 2.
//!
//! Templates keep the flat keys of format 1 (title, xLabel, fontFamily, …),
//! so templates saved by any version load into any other.

use std::path::Path;

use base64::Engine;
use serde_json::{json, Map, Value};

use crate::data::{dates, delimited, ColumnData, DataTable};
use crate::legacy::{LegacyDocument, UiSettings};
use crate::model::{Document, Layer, FORMAT_VERSION};
use crate::session::{ImageAsset, Session};

impl Session {
    pub fn projectJson(&self) -> Value {
        let mut files = Map::new();
        for (label, table) in self.tables() {
            files.insert(label.clone(), json!({ "csv": table.toCsv(), "datetime": table.datetimeColumnNames() }));
        }
        // Only images still referenced are embedded (undo keeps the rest
        // alive in memory, but a saved file should not carry dead weight).
        let referenced: Vec<i64> = self
            .doc()
            .layers()
            .map(|(_, l)| l)
            .chain(&self.doc().overlay)
            .filter_map(|l| if let Layer::Image(i) = l { i.imageId } else { None })
            .collect();
        let mut images = Map::new();
        for (id, asset) in self.images() {
            if referenced.contains(id) {
                images.insert(id.to_string(), Value::String(asset.base64.as_str().to_owned()));
            }
        }
        let mut out = Map::new();
        out.insert("app".into(), json!("alekhyam"));
        out.insert("formatVersion".into(), json!(FORMAT_VERSION));
        out.insert("version".into(), json!(crate::VERSION));
        out.insert("files".into(), Value::Object(files));
        out.insert("images".into(), Value::Object(images));
        if let Ok(Value::Object(doc)) = serde_json::to_value(self.doc()) {
            for (k, v) in doc {
                out.entry(k).or_insert(v);
            }
        }
        Value::Object(out)
    }

    pub fn saveProject(&mut self, path: &Path) -> Result<(), String> {
        if !self.hasData() {
            return Err("Load data before saving a project".into());
        }
        let text = serde_json::to_string(&self.projectJson()).map_err(|e| e.to_string())?;
        writeAtomically(path, text.as_bytes())?;
        self.markSaved(path);
        Ok(())
    }

    /// Replace the session with a project's contents. Returns how many
    /// malformed layers or images had to be skipped.
    pub fn applyProject(&mut self, project: &Value) -> Result<usize, String> {
        let Value::Object(obj) = project else {
            return Err("Not an Alekhyam project (expected a JSON object)".into());
        };
        if obj.get("app").and_then(Value::as_str).is_some_and(|a| a != "alekhyam") {
            return Err("Not an Alekhyam project".into());
        }
        let version = obj.get("formatVersion").and_then(Value::as_u64).unwrap_or(1);
        if version > u64::from(FORMAT_VERSION) {
            return Err(format!("This project was saved by a newer version of Alekhyam (format {version}); update to open it."));
        }
        let mut tables = Vec::new();
        if let Some(Value::Object(files)) = obj.get("files") {
            for (label, fd) in files {
                let csv = fd.get("csv").and_then(Value::as_str).ok_or_else(|| format!("File '{label}' has no data"))?;
                let mut table = parseEmbeddedCsv(csv).map_err(|e| format!("File '{label}': {e}"))?;
                if let Some(Value::Array(names)) = fd.get("datetime") {
                    let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
                    table = forceDatetime(table, &names);
                }
                tables.push((label.clone(), table));
            }
        }
        let (doc, mut skipped) = if version >= 2 {
            Document::fromValue(project)
        } else {
            let (old, skipped) = LegacyDocument::fromValue(project);
            (old.upgrade(), skipped)
        };
        let mut images = Vec::new();
        if let Some(Value::Object(map)) = obj.get("images") {
            for (id, b64) in map {
                let decoded = id
                    .parse::<i64>()
                    .ok()
                    .zip(b64.as_str().and_then(|s| base64::engine::general_purpose::STANDARD.decode(s.trim()).ok()))
                    .and_then(|(id, bytes)| ImageAsset::fromBytes(&bytes).ok().map(|a| (id, a)));
                match decoded {
                    Some(pair) => images.push(pair),
                    None => skipped += 1,
                }
            }
        }
        self.clearFiles();
        for (label, table) in tables {
            self.insertTable(label, table);
        }
        self.imagesMut().extend(images);
        self.replaceDocument(doc);
        Ok(skipped)
    }

    pub fn openProject(&mut self, path: &Path) -> Result<usize, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let value: Value = serde_json::from_str(&text).map_err(|e| format!("Not a valid project file: {e}"))?;
        let skipped = self.applyProject(&value)?;
        self.markSaved(path);
        Ok(skipped)
    }

    /// The page and active panel's settings, as flat template keys.
    pub fn templateJson(&self) -> Value {
        let d = self.doc();
        let p = d.panelOrFirst(self.activePanel());
        serde_json::to_value(UiSettings::join(&d.page, &p.axes, &p.legend)).unwrap_or(Value::Null)
    }

    pub fn saveTemplate(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.templateJson()).map_err(|e| e.to_string())?;
        writeAtomically(path, text.as_bytes())
    }

    /// Apply a template; unreadable fields keep their defaults.
    pub fn applyTemplate(&mut self, value: &Value) -> Result<(), String> {
        if !value.is_object() {
            return Err("A template must be a JSON object".into());
        }
        let (page, axes, legend) = UiSettings::fromValue(value).split(None);
        self.applySettings(page, axes, legend);
        Ok(())
    }

    pub fn loadTemplate(&mut self, path: &Path) -> Result<(), String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let value: Value = serde_json::from_str(&text).map_err(|e| format!("Not valid JSON: {e}"))?;
        self.applyTemplate(&value)
    }
}

/// Embedded tables are always comma-separated (that is how they are written),
/// so no sniffing — a text column full of semicolons must not fool it.
fn parseEmbeddedCsv(csv: &str) -> Result<DataTable, String> {
    delimited::parseWithDelimiter(csv, delimited::Delimiter::Char(b','))
}

fn forceDatetime(table: DataTable, names: &[&str]) -> DataTable {
    let columns = table
        .columns()
        .iter()
        .cloned()
        .map(|mut c| {
            if names.contains(&c.name.as_str()) {
                if let ColumnData::Text(values) = &c.data {
                    let parsed: Vec<f64> = values.iter().map(|v| dates::parseTimestamp(v).unwrap_or(f64::NAN)).collect();
                    if parsed.iter().zip(values).all(|(p, v)| !p.is_nan() || v.trim().is_empty()) {
                        c.data = ColumnData::Datetime(parsed);
                    }
                }
            }
            c
        })
        .collect();
    DataTable::new(columns)
}

/// Write via a temporary file and rename, so a crash mid-save never leaves a
/// truncated project behind.
pub fn writeAtomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("part")
    ));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}
