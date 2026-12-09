//! `.plot` project files and JSON templates.
//!
//! A project is one self-contained JSON document: every loaded table as CSV
//! text, every document row, every image as base64 PNG, and the axis/label
//! settings. The layout is the one the Python version wrote (`format: 1`), so
//! files move freely between versions.

use std::path::Path;

use base64::Engine;
use serde_json::{json, Map, Value};

use crate::data::{dates, delimited, ColumnData, DataTable};
use crate::model::{Document, UiSettings};
use crate::session::{ImageAsset, Session};

pub const PROJECT_FORMAT: i64 = 1;

impl Session {
    pub fn projectJson(&self) -> Value {
        let mut files = Map::new();
        for (label, table) in self.tables() {
            files.insert(label.clone(), json!({ "csv": table.toCsv(), "datetime": table.datetimeColumnNames() }));
        }
        // Only images still referenced are embedded (undo keeps the rest
        // alive in memory, but a saved file should not carry dead weight).
        let referenced: Vec<i64> = self.doc().shapes.iter().filter_map(|s| s.imageId).collect();
        let mut images = Map::new();
        for (id, asset) in self.images() {
            if referenced.contains(id) {
                images.insert(id.to_string(), Value::String(asset.base64.as_str().to_owned()));
            }
        }
        let doc = serde_json::to_value(self.doc()).unwrap_or(Value::Null);
        let mut out = Map::new();
        out.insert("app".into(), json!("alekhyam"));
        out.insert("format".into(), json!(PROJECT_FORMAT));
        out.insert("version".into(), json!(crate::VERSION));
        out.insert("files".into(), Value::Object(files));
        for key in ["series", "refLines", "fills", "annotations", "shapes", "comparisons", "fits"] {
            out.insert(key.into(), doc.get(key).cloned().unwrap_or(json!([])));
        }
        out.insert("images".into(), Value::Object(images));
        out.insert("legendLoc".into(), doc.get("legendLoc").cloned().unwrap_or(Value::Null));
        let mut ui = serde_json::to_value(&self.doc().ui).unwrap_or(Value::Null);
        if let Value::Object(m) = &mut ui {
            m.insert("version".into(), json!(crate::VERSION));
        }
        out.insert("ui".into(), ui);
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
    /// malformed rows or images had to be skipped.
    pub fn applyProject(&mut self, project: &Value) -> Result<usize, String> {
        let Value::Object(obj) = project else {
            return Err("Not an Alekhyam project (expected a JSON object)".into());
        };
        if obj.get("app").and_then(Value::as_str).is_some_and(|a| a != "alekhyam") {
            return Err("Not an Alekhyam project".into());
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
        let (doc, mut skipped) = Document::fromValue(project);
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

    pub fn templateJson(&self) -> Value {
        let mut ui = serde_json::to_value(&self.doc().ui).unwrap_or(Value::Null);
        if let Value::Object(m) = &mut ui {
            m.insert("version".into(), json!(crate::VERSION));
        }
        ui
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
        self.setUi(UiSettings::fromValue(value));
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
