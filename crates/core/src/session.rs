//! The editing session: loaded tables, the document, undo/redo, images, and
//! every operation the window performs that needs data — default series,
//! fits, comparisons, computed columns, building the figure.
//!
//! The window owns no state of its own beyond what is on screen: it edits a
//! copy of [`Document`] and commits it back here, or calls one of the
//! data-aware operations below.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine;
use indexmap::IndexMap;
use serde::Serialize;

use crate::color::{self, cycleColor, parseColor, Rgba};
use crate::data::{Column, ColumnData, ColumnKind, DataTable};
use crate::expr;
use crate::export::{self, ExportFormat};
use crate::fit::{self, FitResult};
use crate::format::formatF;
use crate::layers::{LayerKind, LayerMove, LayerRef};
use crate::model::*;
use crate::plot::figure::{
    self, FigureLayout, FigureSpec, FillSpec, LegendPos, PlotSeries, RefLineSpec, ShapeKind, ShapeSpec,
    TextSpec, TextTag,
};
use crate::plot::hover::{self, HoverInfo};
use crate::plot::svg::Marker;
use crate::plot::text::FontWeight;
use crate::plot::{FontBook, RenderOptions};
use crate::stats::{self, ColumnStats, ComparisonMetrics};

pub const MAX_UNDO: usize = 20;
pub const PREVIEW_ROWS: usize = 1000;
const COALESCE_WINDOW: Duration = Duration::from_millis(1000);
pub const EMPTY_MESSAGE: &str = "Open a CSV file to begin";
pub const NO_SERIES_MESSAGE: &str = "Enable at least one series to plot";

#[derive(Clone)]
pub struct ImageAsset {
    pub png: Arc<Vec<u8>>,
    pub base64: Arc<String>,
    pub width: u32,
    pub height: u32,
}

impl ImageAsset {
    pub fn fromBytes(bytes: &[u8]) -> Result<Self, String> {
        let (png, width, height) = export::imageToPng(bytes)?;
        let base64 = base64::engine::general_purpose::STANDARD.encode(&png);
        Ok(Self { png: Arc::new(png), base64: Arc::new(base64), width, height })
    }
}

/// Pan/zoom limits layered over the document's own limits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, serde::Deserialize)]
pub struct ViewOverride {
    pub xLim: Option<(f64, f64)>,
    pub yLim: Option<(f64, f64)>,
    pub y2Lim: Option<(f64, f64)>,
}

/// Aligned arrays for one series after dropping missing rows and filtering.
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesData {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub err: Option<Vec<f64>>,
    pub colors: Option<Vec<f64>>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnInfo {
    pub name: String,
    pub kind: ColumnKind,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub label: String,
    pub nRows: usize,
    pub nCols: usize,
    pub path: Option<String>,
    pub columns: Vec<ColumnInfo>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FitView {
    pub result: Option<FitResult>,
    pub error: Option<String>,
    /// Columns the model may use as covariates (for the editor's chips).
    pub columns: Vec<String>,
}

/// Everything the side panel shows, in one message.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub doc: Document,
    pub files: Vec<FileInfo>,
    pub canUndo: bool,
    pub canRedo: bool,
    /// The colour each series row is drawn in (auto colours resolved).
    pub swatches: HashMap<String, String>,
    /// Every stackable row, back to front, as drawn.
    pub layers: Vec<LayerRef>,
    pub fits: HashMap<String, FitView>,
    pub comparisons: HashMap<String, Option<ComparisonMetrics>>,
    pub hasView: bool,
    /// Changes since the project was last saved or opened.
    pub dirty: bool,
    /// File name of the open project, if it came from (or went to) one.
    pub projectName: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderResult {
    pub svg: String,
    pub layout: FigureLayout,
    pub warning: Option<String>,
    /// False while the placeholder is shown (nothing to save or copy).
    pub hasPlot: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadReport {
    pub loaded: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TablePreview {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub totalRows: usize,
}

pub struct Session {
    tables: IndexMap<String, DataTable>,
    paths: IndexMap<String, PathBuf>,
    doc: Document,
    images: HashMap<i64, ImageAsset>,
    undoStack: Vec<Document>,
    redoStack: Vec<Document>,
    lastCoalesce: Option<(String, Instant)>,
    nextId: i64,
    view: ViewOverride,
    fonts: FontBook,
    lastFigure: Option<(FigureSpec, FigureLayout)>,
    dataVersion: u64,
    /// Bumped on every change worth saving; compared with `savedRevision`
    /// to show unsaved changes.
    revision: u64,
    savedRevision: u64,
    projectPath: Option<PathBuf>,
    fitCache: RefCell<HashMap<String, Result<FitResult, String>>>,
}

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

impl Session {
    pub fn new(fonts: FontBook) -> Self {
        Self {
            tables: IndexMap::new(),
            paths: IndexMap::new(),
            doc: Document::default(),
            images: HashMap::new(),
            undoStack: Vec::new(),
            redoStack: Vec::new(),
            lastCoalesce: None,
            nextId: 1,
            view: ViewOverride::default(),
            fonts,
            lastFigure: None,
            dataVersion: 0,
            revision: 0,
            savedRevision: 0,
            projectPath: None,
            fitCache: RefCell::default(),
        }
    }

    pub fn fonts(&self) -> &FontBook {
        &self.fonts
    }

    pub fn doc(&self) -> &Document {
        &self.doc
    }

    pub fn tables(&self) -> &IndexMap<String, DataTable> {
        &self.tables
    }

    pub fn hasData(&self) -> bool {
        !self.tables.is_empty()
    }

    pub fn table(&self, label: &str) -> Option<&DataTable> {
        self.tables.get(label)
    }

    fn allocateId(&mut self) -> i64 {
        let id = self.nextId;
        self.nextId += 1;
        id
    }

    fn bumpIds(&mut self) {
        let maxDoc = self.doc.ids().max().unwrap_or(0);
        let maxImg = self.images.keys().copied().max().unwrap_or(0);
        self.nextId = self.nextId.max(maxDoc.max(maxImg) + 1);
    }

    fn dataChanged(&mut self) {
        self.dataVersion += 1;
        self.revision += 1;
        self.fitCache.borrow_mut().clear();
    }

    // ── Undo / redo ──────────────────────────────────────────────────

    /// Snapshot the current document before a change. Edits sharing a
    /// coalesce key within a second (slider drags, nudges, typing) share one
    /// undo step.
    fn pushUndo(&mut self, coalesceKey: Option<&str>) {
        let now = Instant::now();
        if let (Some(key), Some((last, at))) = (coalesceKey, &self.lastCoalesce) {
            if key == last && now.duration_since(*at) < COALESCE_WINDOW {
                self.lastCoalesce = Some((key.to_owned(), now));
                self.redoStack.clear();
                return;
            }
        }
        self.lastCoalesce = coalesceKey.map(|k| (k.to_owned(), now));
        self.undoStack.push(self.doc.clone());
        if self.undoStack.len() > MAX_UNDO {
            self.undoStack.remove(0);
        }
        self.redoStack.clear();
    }

    /// Apply a change to the document as one undoable step.
    pub fn edit(&mut self, change: impl FnOnce(&mut Document)) {
        self.pushUndo(None);
        self.revision += 1;
        change(&mut self.doc);
        self.normalize();
    }

    /// Replace the document with an edited copy from the window.
    pub fn commit(&mut self, doc: Document, undoable: bool, coalesceKey: Option<&str>) {
        if doc == self.doc {
            return;
        }
        let limitsChanged = (&doc.ui.xMin, &doc.ui.xMax, &doc.ui.yMin, &doc.ui.yMax)
            != (&self.doc.ui.xMin, &self.doc.ui.xMax, &self.doc.ui.yMin, &self.doc.ui.yMax);
        if undoable {
            self.pushUndo(coalesceKey);
        }
        self.revision += 1;
        self.doc = doc;
        if limitsChanged {
            self.view = ViewOverride::default();
        }
        self.normalize();
    }

    pub fn canUndo(&self) -> bool {
        !self.undoStack.is_empty()
    }

    pub fn canRedo(&self) -> bool {
        !self.redoStack.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undoStack.pop() else { return false };
        self.redoStack.push(std::mem::replace(&mut self.doc, prev));
        self.revision += 1;
        self.lastCoalesce = None;
        self.normalize();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redoStack.pop() else { return false };
        self.undoStack.push(std::mem::replace(&mut self.doc, next));
        self.revision += 1;
        self.lastCoalesce = None;
        self.normalize();
        true
    }

    /// Give every row a unique positive id (new rows arrive with id 0).
    fn normalize(&mut self) {
        self.bumpIds();
        let mut seen = std::collections::HashSet::new();
        let mut next = self.nextId;
        let mut fix = |id: &mut i64| {
            if *id <= 0 || !seen.insert(*id) {
                *id = next;
                seen.insert(next);
                next += 1;
            }
        };
        let d = &mut self.doc;
        d.series.iter_mut().for_each(|e| fix(&mut e.id));
        d.refLines.iter_mut().for_each(|e| fix(&mut e.id));
        d.fills.iter_mut().for_each(|e| fix(&mut e.id));
        d.annotations.iter_mut().for_each(|e| fix(&mut e.id));
        d.shapes.iter_mut().for_each(|e| fix(&mut e.id));
        d.comparisons.iter_mut().for_each(|e| fix(&mut e.id));
        d.fits.iter_mut().for_each(|e| fix(&mut e.id));
        self.nextId = next;
    }

    // ── Files ────────────────────────────────────────────────────────

    /// A unique label for a file: its name, then `name (2)`, `name (3)`, …
    pub fn makeFileLabel(&self, base: &str) -> String {
        if !self.tables.contains_key(base) {
            return base.to_owned();
        }
        let mut n = 2;
        while self.tables.contains_key(&format!("{base} ({n})")) {
            n += 1;
        }
        format!("{base} ({n})")
    }

    pub fn loadFile(&mut self, path: &Path) -> Result<String, String> {
        let table = DataTable::load(path).map_err(|e| format!("{}\n{e}", path.display()))?;
        if table.isEmpty() {
            return Err(format!("{} has no data, skipping.", path.display()));
        }
        let base = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "data".into());
        let label = self.makeFileLabel(&base);
        self.tables.insert(label.clone(), table);
        self.paths.insert(label.clone(), std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()));
        self.dataChanged();
        Ok(label)
    }

    /// Load several files; on any success, make sure something is plotted.
    pub fn openFiles(&mut self, paths: &[PathBuf]) -> LoadReport {
        let mut report = LoadReport::default();
        for p in paths {
            match self.loadFile(p) {
                Ok(label) => report.loaded.push(label),
                Err(e) => report.errors.push(e),
            }
        }
        if !report.loaded.is_empty() {
            self.view = ViewOverride::default();
            if self.doc.series.is_empty() {
                self.addSeries();
            }
        }
        report
    }

    pub fn watchedPaths(&self) -> Vec<PathBuf> {
        self.paths.values().cloned().collect()
    }

    /// Re-read a watched file. Returns false (keeping the old data) when the
    /// file is mid-write or now empty — the next change event retries.
    pub fn reloadPath(&mut self, path: &Path) -> bool {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let labels: Vec<String> = self.paths.iter().filter(|(_, p)| **p == canonical || *p == path).map(|(l, _)| l.clone()).collect();
        let mut changed = false;
        for label in labels {
            if let Ok(table) = DataTable::load(path) {
                if !table.isEmpty() {
                    self.tables.insert(label, table);
                    changed = true;
                }
            }
        }
        if changed {
            self.dataChanged();
        }
        changed
    }

    pub fn reloadAll(&mut self) -> usize {
        let paths: Vec<PathBuf> = self.paths.values().cloned().collect();
        let mut seen = std::collections::HashSet::new();
        paths.iter().filter(|p| seen.insert((*p).clone()) && p.exists() && self.reloadPath(p)).count()
    }

    /// Drop all data and everything that refers to it. Undo history goes
    /// too: restoring an old state would resurrect rows pointing at files
    /// that are no longer loaded.
    pub fn clearFiles(&mut self) {
        self.tables.clear();
        self.paths.clear();
        self.images.clear();
        let ui = self.doc.ui.clone();
        self.doc = Document { ui, legendLoc: self.doc.legendLoc, ..Document::default() };
        self.undoStack.clear();
        self.redoStack.clear();
        self.lastCoalesce = None;
        self.view = ViewOverride::default();
        self.lastFigure = None;
        self.dataChanged();
        // Nothing left to save.
        self.projectPath = None;
        self.savedRevision = self.revision;
    }

    pub fn fileInfos(&self) -> Vec<FileInfo> {
        self.tables
            .iter()
            .map(|(label, t)| FileInfo {
                label: label.clone(),
                nRows: t.nRows(),
                nCols: t.nCols(),
                path: self.paths.get(label).map(|p| p.display().to_string()),
                columns: t.columns().iter().map(|c| ColumnInfo { name: c.name.clone(), kind: c.kind() }).collect(),
            })
            .collect()
    }

    pub fn preview(&self, label: &str) -> Option<TablePreview> {
        let t = self.tables.get(label)?;
        Some(TablePreview {
            columns: t.columns().iter().map(|c| c.name.clone()).collect(),
            rows: t.preview(PREVIEW_ROWS),
            totalRows: t.nRows(),
        })
    }

    pub fn columnStats(&self, label: &str) -> Vec<ColumnStats> {
        self.tables
            .get(label)
            .map(|t| {
                t.columns()
                    .iter()
                    .filter_map(|c| c.numericValues().map(|v| stats::columnStats(&c.name, v)))
                    .collect()
            })
            .unwrap_or_default()
    }

    // ── Series ───────────────────────────────────────────────────────

    /// Default X/Y for a new series: the first column of the first file
    /// against the first numeric column not already on the Y axis.
    fn defaultSeriesColumns(&self) -> Option<(ColumnSpec, ColumnSpec)> {
        let (label, table) = self.tables.first()?;
        let cols: Vec<&str> = table.columns().iter().map(|c| c.name.as_str()).collect();
        let numeric = table.numericColumnNames();
        let x = cols.first()?.to_string();
        let used: Vec<&str> = self.doc.series.iter().filter_map(|e| e.yData.as_ref().map(|(_, c)| c.as_str())).collect();
        let y = numeric
            .iter()
            .find(|c| **c != x && !used.contains(&c.as_str()))
            .or_else(|| numeric.iter().find(|c| **c != x))
            .cloned()
            .unwrap_or_else(|| if cols.len() > 1 { cols[cols.len() - 1].to_owned() } else { x.clone() });
        Some(((label.clone(), x), (label.clone(), y)))
    }

    pub fn addSeries(&mut self) -> Option<i64> {
        let (x, y) = self.defaultSeriesColumns()?;
        let id = self.allocateId();
        self.edit(|d| d.series.push(SeriesEntry { id, xData: Some(x), yData: Some(y), ..SeriesEntry::default() }));
        Some(id)
    }

    /// One series per numeric column of the first file not yet plotted.
    pub fn addAllColumns(&mut self) -> Result<usize, String> {
        let (label, table) = self.tables.first().ok_or("No data loaded")?;
        let numeric = table.numericColumnNames();
        if numeric.is_empty() {
            return Err("No numeric columns found".into());
        }
        let x = table.columns()[0].name.clone();
        let existing: Vec<String> = self.doc.series.iter().filter_map(|e| e.yData.as_ref().map(|(_, c)| c.clone())).collect();
        let toAdd: Vec<String> = numeric.into_iter().filter(|c| *c != x && !existing.contains(c)).collect();
        if toAdd.is_empty() {
            return Err("All numeric columns are already plotted".into());
        }
        let label = label.clone();
        let ids: Vec<i64> = toAdd.iter().map(|_| self.allocateId()).collect();
        let n = toAdd.len();
        self.edit(|d| {
            for (col, id) in toAdd.into_iter().zip(ids) {
                d.series.push(SeriesEntry {
                    id,
                    xData: Some((label.clone(), x.clone())),
                    yData: Some((label.clone(), col)),
                    ..SeriesEntry::default()
                });
            }
        });
        Ok(n)
    }

    pub fn applyPalette(&mut self, name: &str) {
        if self.doc.series.is_empty() {
            return;
        }
        let colors = color::paletteColors(name, self.doc.series.len());
        self.edit(|d| {
            for (e, c) in d.series.iter_mut().zip(colors) {
                e.color = Some(c);
            }
        });
    }

    fn column(&self, spec: &ColumnSpec) -> Option<(&DataTable, &Column)> {
        let t = self.tables.get(&spec.0)?;
        Some((t, t.column(&spec.1)?))
    }

    /// Aligned x/y (and error/colour) values for a series, or None when its
    /// columns are missing, non-numeric, or from files of different length.
    pub fn seriesData(&self, entry: &SeriesEntry) -> Option<SeriesData> {
        let (xt, xc) = self.column(entry.xData.as_ref()?)?;
        let (yt, yc) = self.column(entry.yData.as_ref()?)?;
        if xt.nRows() != yt.nRows() {
            return None;
        }
        let (xv, yv) = (xc.plotValues()?, yc.plotValues()?);
        let aligned = |spec: &Option<ColumnSpec>| -> Option<&[f64]> {
            let (t, c) = self.column(spec.as_ref()?)?;
            (t.nRows() == xt.nRows()).then(|| c.plotValues()).flatten()
        };
        let ev = aligned(&entry.errData);
        let cv = aligned(&entry.colorByCol);
        let keep: Vec<usize> = (0..xv.len()).filter(|&i| !xv[i].is_nan() && !yv[i].is_nan()).collect();
        if keep.is_empty() {
            return None;
        }
        let mut data = SeriesData {
            x: keep.iter().map(|&i| xv[i]).collect(),
            y: keep.iter().map(|&i| yv[i]).collect(),
            err: ev.map(|v| keep.iter().map(|&i| v[i]).collect()),
            colors: cv.map(|v| keep.iter().map(|&i| v[i]).collect()),
        };
        let filter = entry.filterExpr.trim();
        if !filter.is_empty() {
            // An invalid filter is ignored (the dialog flags it) rather than
            // blanking the series.
            if let Ok(mask) = expr::evaluateFilter(filter, &data.x, &data.y) {
                let pick = |v: &[f64]| v.iter().zip(&mask).filter(|(_, k)| **k).map(|(x, _)| *x).collect::<Vec<_>>();
                data = SeriesData {
                    x: pick(&data.x),
                    y: pick(&data.y),
                    err: data.err.as_deref().map(pick),
                    colors: data.colors.as_deref().map(pick),
                };
            }
        }
        Some(data)
    }

    pub fn validateFilter(filter: &str) -> Result<(), String> {
        if filter.trim().is_empty() {
            return Ok(());
        }
        expr::evaluateFilter(filter, &[1.0], &[1.0]).map(|_| ())
    }

    // ── Shapes & images ──────────────────────────────────────────────

    fn newShape(&mut self, kind: &str, axesAspect: f64) -> ShapeEntry {
        let n = self.doc.shapes.len() as f64;
        let off = (0.03 * n).min(0.2);
        let w = 0.2;
        // A visual square: equal pixels, so scale the height by the plot
        // area's aspect ratio.
        let aspect = if axesAspect.is_finite() && axesAspect > 0.0 { axesAspect } else { 1.0 };
        let h = if kind == "image" { 0.2 } else { round4(w * aspect).min(0.85) };
        let (cx, cy) = (0.42 + off * 0.5, 0.55 - off * 0.5);
        ShapeEntry {
            id: self.allocateId(),
            kind: kind.to_owned(),
            x: round4(cx - w / 2.0),
            y: round4(cy - h / 2.0),
            w,
            h,
            ..ShapeEntry::default()
        }
    }

    pub fn addShape(&mut self, kind: &str, axesAspect: f64, at: Option<(f64, f64)>) -> Result<i64, String> {
        if !self.hasData() {
            return Err("Plot some data before adding shapes".into());
        }
        if ShapeKind::parse(kind).is_none() || kind == "image" {
            return Err(format!("Unknown shape '{kind}'"));
        }
        let mut entry = self.newShape(kind, axesAspect);
        if let Some((fx, fy)) = at {
            entry.x = round4((fx - entry.w / 2.0).clamp(0.0, (1.0 - entry.w).max(0.0)));
            entry.y = round4((fy - entry.h / 2.0).clamp(0.0, (1.0 - entry.h).max(0.0)));
        }
        let id = entry.id;
        self.edit(|d| d.shapes.push(entry));
        Ok(id)
    }

    pub fn importImage(&mut self, bytes: &[u8], path: Option<&Path>, axesAspect: f64) -> Result<i64, String> {
        if !self.hasData() {
            return Err("Plot some data before adding an image".into());
        }
        let asset = ImageAsset::fromBytes(bytes)?;
        let mut entry = self.newShape("image", axesAspect);
        if asset.width > 0 && asset.height > 0 {
            let aspect = if axesAspect.is_finite() && axesAspect > 0.0 { axesAspect } else { 1.0 };
            entry.w = 0.3;
            entry.h = round4((0.3 * f64::from(asset.height) / f64::from(asset.width) * aspect).min(0.85));
        }
        entry.imageId = Some(entry.id);
        entry.path = path.map(|p| p.display().to_string());
        entry.color = None;
        self.images.insert(entry.id, asset);
        let id = entry.id;
        self.edit(|d| d.shapes.push(entry));
        Ok(id)
    }

    pub fn duplicateShape(&mut self, id: i64) -> Option<i64> {
        let pos = self.doc.shapes.iter().position(|s| s.id == id)?;
        let mut copy = self.doc.shapes[pos].clone();
        copy.id = self.allocateId();
        copy.x = round4((copy.x + 0.03).min((1.0 - copy.w).max(0.0)));
        copy.y = round4((copy.y - 0.03).max(0.0));
        copy.locked = false;
        if copy.kind == "image" {
            if let Some(asset) = copy.imageId.and_then(|i| self.images.get(&i)).cloned() {
                self.images.insert(copy.id, asset);
            }
            copy.imageId = Some(copy.id);
        }
        let newId = copy.id;
        self.edit(|d| d.shapes.insert(pos + 1, copy));
        Some(newId)
    }

    /// Restack a layer as one undoable step. When a series moves, the series
    /// list is re-sorted to match the stack so the legend reads in drawing
    /// order; series on automatic colours whose cycle slot would change are
    /// pinned to the colour they had, so restacking never recolours.
    pub fn moveLayer(&mut self, layer: LayerRef, to: LayerMove) -> bool {
        let mut doc = self.doc.clone();
        if !doc.moveLayer(layer, to) {
            return false;
        }
        if layer.kind == LayerKind::Series {
            let before = self.swatches();
            let plotted: Vec<i64> = self.plottedSeries().0.iter().filter_map(|s| s.id).collect();
            let stack = doc.layerOrder();
            let rank = |id: i64| stack.iter().position(|r| r.kind == LayerKind::Series && r.id == id);
            doc.series.sort_by_key(|e| rank(e.id));
            let mut slot = 0;
            for (row, e) in doc.series.iter_mut().enumerate() {
                let index = if plotted.contains(&e.id) {
                    slot += 1;
                    slot - 1
                } else {
                    row
                };
                let was = before.get(&e.id.to_string());
                if e.color.is_none() && was.is_some_and(|c| *c != cycleColor(index).hex()) {
                    e.color = was.cloned();
                }
            }
        }
        self.commit(doc, true, None);
        true
    }

    pub fn image(&self, id: i64) -> Option<&ImageAsset> {
        self.images.get(&id)
    }

    // ── Comparisons & fits ───────────────────────────────────────────

    pub fn addComparison(&mut self) -> Option<i64> {
        if !self.hasData() {
            return None;
        }
        let slot = self.doc.comparisons.len() * METRIC_KEYS.len();
        let id = self.allocateId();
        let cfg = |i: usize| MetricConfig { add: false, settings: MetricSettings::forSlot(slot + i) };
        let entry = ComparisonEntry { id, metrics: Metrics { RMSD: cfg(0), MAE: cfg(1), MSE: cfg(2) }, ..ComparisonEntry::default() };
        self.edit(|d| d.comparisons.push(entry));
        Some(id)
    }

    pub fn computeComparison(&self, entry: &ComparisonEntry) -> Option<ComparisonMetrics> {
        let (rt, rc) = self.column(entry.refData.as_ref()?)?;
        let (ct, cc) = self.column(entry.cmpData.as_ref()?)?;
        if rt.nRows() != ct.nRows() {
            return None;
        }
        stats::compare(rc.numericValues()?, cc.numericValues()?)
    }

    pub fn addFit(&mut self) -> Option<i64> {
        if !self.hasData() {
            return None;
        }
        let id = self.allocateId();
        self.edit(|d| d.fits.push(FitEntry { id, ..FitEntry::default() }));
        Some(id)
    }

    /// Numeric columns of the Y file usable as covariates — everything but
    /// the Y column and (when from the same file) the X column, which is
    /// already available as `x`.
    pub fn fitExtraColumns(&self, entry: &FitEntry) -> Vec<String> {
        let Some((yFile, yCol)) = &entry.yData else { return Vec::new() };
        let Some(table) = self.tables.get(yFile) else { return Vec::new() };
        table
            .numericColumnNames()
            .into_iter()
            .filter(|c| c != yCol && !matches!(&entry.xData, Some((f, x)) if f == yFile && x == c))
            .collect()
    }

    pub fn computeFit(&self, entry: &FitEntry) -> Result<FitResult, String> {
        let key = serde_json::to_string(&(&entry.xData, &entry.yData, &entry.model, &entry.p0)).unwrap_or_default();
        if let Some(r) = self.fitCache.borrow().get(&key) {
            return r.clone();
        }
        let result = self.computeFitUncached(entry);
        self.fitCache.borrow_mut().insert(key, result.clone());
        result
    }

    fn computeFitUncached(&self, entry: &FitEntry) -> Result<FitResult, String> {
        let (Some(xs), Some(ys)) = (&entry.xData, &entry.yData) else {
            return Err("Select X and Y columns.".into());
        };
        let model = entry.model.trim();
        if model.is_empty() {
            return Err("Enter a model formula in x.".into());
        }
        let bad = || "X and Y must be numeric columns of equal length.".to_owned();
        let (xt, xc) = self.column(xs).ok_or_else(bad)?;
        let (yt, yc) = self.column(ys).ok_or_else(bad)?;
        if xt.nRows() != yt.nRows() {
            return Err(bad());
        }
        let (xv, yv) = (xc.plotValues().ok_or_else(bad)?, yc.numericValues().ok_or_else(bad)?);
        let p0: Option<Vec<f64>> = if entry.p0.trim().is_empty() {
            None
        } else {
            Some(
                entry
                    .p0
                    .split(',')
                    .filter(|t| !t.trim().is_empty())
                    .map(|t| t.trim().parse::<f64>().map_err(|_| format!("Initial guess '{}' is not a number.", t.trim())))
                    .collect::<Result<_, _>>()?,
            )
        };
        // Only the covariate columns the model actually mentions take part,
        // so an unrelated column with gaps cannot drop rows.
        let referenced = expr::parse(model).map(|e| {
            let (names, cols) = expr::referencedNames(&e);
            names.into_iter().chain(cols).collect::<Vec<_>>()
        });
        let referenced = referenced.unwrap_or_default();
        let extra: HashMap<String, Vec<f64>> = self
            .fitExtraColumns(entry)
            .into_iter()
            .filter(|c| referenced.contains(c))
            .filter_map(|c| yt.column(&c).and_then(|col| col.numericValues()).map(|v| (c, v.to_vec())))
            .collect();
        fit::fitCurve(xv, yv, model, p0.as_deref(), &extra)
    }

    // ── Computed columns ─────────────────────────────────────────────

    pub fn previewFormula(&self, label: &str, formula: &str) -> Result<Vec<f64>, String> {
        let table = self.tables.get(label).ok_or("Pick a file")?;
        expr::evaluateFormula(table, formula)
    }

    /// Add (or, with `overwrite`, replace) a column computed from a formula.
    /// Not undoable: it changes data, not the document.
    pub fn addComputedColumn(&mut self, label: &str, name: &str, formula: &str, overwrite: bool) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || formula.trim().is_empty() {
            return Err("Column name and expression are both required.".into());
        }
        let table = self.tables.get(label).ok_or("Pick a file")?;
        if table.hasColumn(name) && !overwrite {
            return Err(format!("Column '{name}' already exists in {label}."));
        }
        let values = expr::evaluateFormula(table, formula)?;
        self.tables.get_mut(label).ok_or("Pick a file")?.setColumn(name, values)?;
        self.dataChanged();
        Ok(())
    }

    // ── Figure ───────────────────────────────────────────────────────

    pub fn view(&self) -> ViewOverride {
        self.view
    }

    pub fn setView(&mut self, view: ViewOverride) {
        self.view = view;
    }

    pub fn resetView(&mut self) {
        self.view = ViewOverride::default();
    }

    fn parseLimits(min: &str, max: &str) -> Option<(f64, f64)> {
        let (a, b) = (min.trim(), max.trim());
        if a.is_empty() || b.is_empty() {
            return None;
        }
        Some((a.parse().ok()?, b.parse().ok()?))
    }

    /// The series list exactly as it will be drawn: visible rows with data,
    /// then fit overlays. Also returns the labels of rows that had to be
    /// skipped.
    fn plottedSeries(&self) -> (Vec<PlotSeries>, Vec<String>, Vec<(String, String)>) {
        let mut out = Vec::new();
        let mut skipped = Vec::new();
        let mut axisNames = Vec::new(); // (x column, y column) per series, for auto labels
        let marker = |m: &Option<String>| m.as_deref().and_then(Marker::parse);
        for e in self.doc.series.iter().filter(|e| e.show) {
            let (Some((_, xCol)), Some((_, yCol))) = (&e.xData, &e.yData) else { continue };
            let auto = format!("{yCol} vs {xCol}");
            let Some(data) = self.seriesData(e) else {
                skipped.push(auto);
                continue;
            };
            let kind = match e.kind {
                SeriesKind::Line => figure::SeriesKind::Line,
                SeriesKind::Scatter => figure::SeriesKind::Scatter,
                SeriesKind::Histogram => figure::SeriesKind::Histogram,
            };
            let i = out.len();
            axisNames.push((xCol.clone(), yCol.clone()));
            out.push(PlotSeries {
                id: Some(e.id),
                label: if e.legendLabel.is_empty() { auto } else { e.legendLabel.clone() },
                kind,
                x: data.x,
                y: data.y,
                err: data.err,
                colorValues: if kind == figure::SeriesKind::Scatter { data.colors } else { None },
                color: e.color.as_deref().and_then(parseColor).unwrap_or_else(|| cycleColor(i)),
                marker: marker(&e.marker),
                linestyle: if e.linestyle.is_empty() { "-".into() } else { e.linestyle.clone() },
                linewidth: e.linewidth.max(0.0),
                scatterSize: e.scatterSize.max(0.0),
                alpha: e.alpha.clamp(0.0, 1.0),
                markerEdge: e.markerEdge,
                rightAxis: e.useRightAxis && kind != figure::SeriesKind::Histogram,
                smoothWindow: (e.smoothing && kind == figure::SeriesKind::Line).then_some((e.smoothWindow.round() as usize).max(2)),
                bins: (e.bins.round() as usize).clamp(1, 10_000),
                zorder: e.zorder,
            });
        }
        for f in self.doc.fits.iter().filter(|f| f.overlay) {
            let Ok(result) = self.computeFit(f) else { continue };
            if result.fittedX.len() < 2 {
                continue;
            }
            let (x, y) = if result.usesExtra {
                // Covariates exist only at the data points, so the curve is
                // drawn through the predictions there.
                (result.fittedX.clone(), result.fittedY.clone())
            } else {
                let (lo, hi) = (result.fittedX[0], result.fittedX[result.fittedX.len() - 1]);
                let xs: Vec<f64> = (0..300).map(|i| lo + (hi - lo) * i as f64 / 299.0).collect();
                match result.predict(&xs) {
                    Ok(ys) => (xs, ys),
                    Err(_) => continue,
                }
            };
            let (xCol, yCol) = match (&f.xData, &f.yData) {
                (Some((_, xc)), Some((_, yc))) => (xc.clone(), yc.clone()),
                _ => continue,
            };
            let i = out.len();
            axisNames.push((xCol, yCol.clone()));
            out.push(PlotSeries {
                id: None,
                label: if f.showEq { format!("fit: y = {}", result.equation) } else { format!("{yCol} fit") },
                kind: figure::SeriesKind::Line,
                x,
                y,
                err: None,
                colorValues: None,
                color: f.color.as_deref().and_then(parseColor).unwrap_or_else(|| cycleColor(i)),
                marker: None,
                linestyle: "--".into(),
                linewidth: 2.0,
                scatterSize: 60.0,
                alpha: 0.95,
                markerEdge: false,
                rightAxis: false,
                smoothWindow: None,
                bins: 20,
                zorder: f.zorder,
            });
        }
        (out, skipped, axisNames)
    }

    /// The effective colour of each series row, for the swatches.
    pub fn swatches(&self) -> HashMap<String, String> {
        let (plotted, _, _) = self.plottedSeries();
        self.doc
            .series
            .iter()
            .enumerate()
            .map(|(row, e)| {
                let c = plotted
                    .iter()
                    .find(|s| s.id == Some(e.id))
                    .map(|s| s.color)
                    .or_else(|| e.color.as_deref().and_then(parseColor))
                    .unwrap_or_else(|| cycleColor(row));
                (e.id.to_string(), c.hex())
            })
            .collect()
    }

    /// Build the figure from the document. Sizes are in points.
    pub fn figureSpec(&self, widthPt: f64, heightPt: f64, transparent: bool) -> (FigureSpec, Option<String>) {
        if !self.hasData() {
            return (FigureSpec::placeholder(widthPt, heightPt, EMPTY_MESSAGE), None);
        }
        let ui = &self.doc.ui;
        let (series, skipped, axisNames) = self.plottedSeries();
        let warning = (!skipped.is_empty())
            .then(|| format!("Skipped (missing columns, text data, or files of different length): {}", skipped.join(", ")));
        if series.is_empty() {
            return (FigureSpec::placeholder(widthPt, heightPt, NO_SERIES_MESSAGE), warning);
        }

        let label = |raw: &str, auto: &dyn Fn() -> String| -> String {
            let t = raw.trim();
            if t.eq_ignore_ascii_case("#none") {
                String::new()
            } else if t.is_empty() {
                auto()
            } else {
                t.to_owned()
            }
        };
        let primary: Vec<usize> = (0..series.len()).filter(|&i| !series[i].rightAxis).collect();
        let source: Vec<usize> = if primary.is_empty() { (0..series.len()).collect() } else { primary };
        let unique = |yAxis: bool, fallback: &str| {
            let mut names: Vec<&String> =
                source.iter().map(|&i| if yAxis { &axisNames[i].1 } else { &axisNames[i].0 }).collect();
            names.sort();
            names.dedup();
            if names.len() == 1 { names[0].clone() } else { fallback.to_owned() }
        };
        let xLabel = label(&ui.xLabel, &|| unique(false, "X"));
        let yLabel = label(&ui.yLabel, &|| unique(true, "Y"));
        let title = label(&ui.title, &|| if self.tables.len() == 1 { self.tables.keys().next().cloned().unwrap_or_default() } else { String::new() });

        let xIsDate = self.doc.series.iter().filter(|e| e.show && e.kind != SeriesKind::Histogram).any(|e| {
            e.xData.as_ref().and_then(|s| self.column(s)).is_some_and(|(_, c)| c.kind() == ColumnKind::Datetime)
        });

        let mut texts: Vec<TextSpec> = self
            .doc
            .annotations
            .iter()
            .filter(|a| a.show && !a.text.trim().is_empty())
            .map(|a| TextSpec {
                tag: TextTag::Annotation(a.id),
                text: a.text.clone(),
                dataCoords: a.coordType == CoordType::Data,
                x: a.x,
                y: a.y,
                fontSize: a.fontSize.clamp(1.0, 400.0),
                weight: FontWeight::parse(&a.fontWeight),
                color: parseColor(&a.color).unwrap_or(Rgba::BLACK),
                rotation: a.rotation,
                ha: a.ha.clone(),
                va: a.va.clone(),
                zorder: a.zorder,
            })
            .collect();
        for c in &self.doc.comparisons {
            if !METRIC_KEYS.iter().any(|k| c.metrics.get(k).is_some_and(|m| m.add)) {
                continue;
            }
            let Some(results) = self.computeComparison(c) else { continue };
            for key in METRIC_KEYS {
                let Some(cfg) = c.metrics.get(key).filter(|m| m.add) else { continue };
                let s = &cfg.settings;
                let mut text = format!("{key}: {}", formatF(results.get(key).unwrap_or(f64::NAN), s.decimals.clamp(0.0, 12.0) as usize));
                if !s.unit.is_empty() {
                    text = format!("{text} {}", s.unit);
                }
                texts.push(TextSpec {
                    tag: TextTag::Metric(c.id, key.to_owned()),
                    text,
                    dataCoords: false,
                    x: s.x,
                    y: s.y,
                    fontSize: s.fontSize.clamp(1.0, 400.0),
                    weight: FontWeight::parse(&s.fontWeight),
                    color: parseColor(&s.color).unwrap_or(Rgba::BLACK),
                    rotation: 0.0,
                    ha: s.ha.clone(),
                    va: s.va.clone(),
                    zorder: c.zorder,
                });
            }
        }

        let shapes = self
            .doc
            .shapes
            .iter()
            .filter(|s| s.show)
            .filter_map(|s| {
                let kind = ShapeKind::parse(&s.kind)?;
                let image = if kind == ShapeKind::Image { Some(self.images.get(&s.imageId?)?.base64.clone()) } else { None };
                Some(ShapeSpec {
                    id: s.id,
                    kind,
                    x: s.x,
                    y: s.y,
                    w: s.w,
                    h: s.h,
                    angle: s.angle,
                    stroke: s.color.as_deref().and_then(parseColor).unwrap_or(Rgba::rgb(0xe4, 0x57, 0x2e)),
                    fill: s.fill.as_deref().and_then(parseColor),
                    alpha: s.alpha,
                    linewidth: s.linewidth.max(0.0),
                    zorder: s.zorder,
                    image,
                })
            })
            .collect();

        let spec = FigureSpec {
            widthPt,
            heightPt,
            placeholder: None,
            title,
            xLabel,
            yLabel,
            fontFamily: if ui.fontFamily.trim().is_empty() { crate::plot::text::DEFAULT_FAMILY.into() } else { ui.fontFamily.clone() },
            axisLabelSize: ui.axisLabelSize,
            titleSize: ui.titleSize,
            legendSize: ui.legendSize,
            xTickSize: ui.xTickSize,
            yTickSize: ui.yTickSize,
            xTickCount: ui.xTickCount.round().clamp(1.0, 50.0) as usize,
            yTickCount: ui.yTickCount.round().clamp(1.0, 50.0) as usize,
            xLog: ui.xLog,
            yLog: ui.yLog,
            reverseX: ui.reverseX,
            reverseY: ui.reverseY,
            equalAspect: ui.equalAspect,
            boxAspect: (ui.boxAspect && ui.boxAspectW > 0.0).then(|| ui.boxAspectH / ui.boxAspectW),
            xLim: self.view.xLim.or_else(|| Self::parseLimits(&ui.xMin, &ui.xMax)),
            yLim: self.view.yLim.or_else(|| Self::parseLimits(&ui.yMin, &ui.yMax)),
            y2Lim: self.view.y2Lim,
            showGrid: ui.showGrid,
            transparent,
            showLegend: ui.showLegend,
            legendPos: match self.doc.legendLoc {
                Some((x, y)) => LegendPos::At(x, y),
                None => LegendPos::Named(ui.legendPos.clone()),
            },
            legendFrame: ui.legendFrame,
            xIsDate,
            series,
            refLines: self
                .doc
                .refLines
                .iter()
                .filter(|l| l.show)
                .map(|l| RefLineSpec {
                    id: l.id,
                    horizontal: l.orientation == Orientation::Horizontal,
                    position: l.position,
                    color: l.color.as_deref().and_then(parseColor).unwrap_or(Rgba::rgb(0x88, 0x88, 0x88)),
                    linestyle: l.linestyle.clone(),
                    linewidth: l.linewidth.max(0.0),
                    alpha: l.alpha.clamp(0.0, 1.0),
                    zorder: l.zorder,
                })
                .collect(),
            fills: self
                .doc
                .fills
                .iter()
                .filter(|f| f.show)
                .map(|f| FillSpec {
                    horizontal: f.orientation == Orientation::Horizontal,
                    start: f.start,
                    end: f.end,
                    color: f.color.as_deref().and_then(parseColor).unwrap_or(Rgba::rgb(0x1f, 0x77, 0xb4)),
                    alpha: f.alpha.clamp(0.0, 1.0),
                    label: f.legendLabel.clone(),
                    zorder: f.zorder,
                })
                .collect(),
            texts,
            shapes,
        };
        (spec, warning)
    }

    /// Render for the window at a pixel size, remembering the result for
    /// hover queries.
    pub fn render(&mut self, widthPx: f64, heightPx: f64, transparent: bool) -> RenderResult {
        let k = figure::SCREEN_PX_PER_PT;
        let (spec, warning) = self.figureSpec(widthPx.max(50.0) / k, heightPx.max(50.0) / k, transparent);
        let rendered = figure::render(&spec, &self.fonts, RenderOptions::screen());
        let hasPlot = spec.placeholder.is_none();
        self.lastFigure = Some((spec, rendered.layout.clone()));
        RenderResult { svg: rendered.svg, layout: rendered.layout, warning, hasPlot }
    }

    pub fn hover(&self, px: f64, py: f64) -> Option<HoverInfo> {
        let (spec, layout) = self.lastFigure.as_ref()?;
        hover::nearest(spec, layout, px, py)
    }

    /// The figure as a file. The size matches the window's plot area, as
    /// with the old app, so exports look like the screen at higher DPI.
    pub fn exportFigure(&self, widthPx: f64, heightPx: f64, transparent: bool, format: ExportFormat, dpi: f64) -> Result<Vec<u8>, String> {
        let k = figure::SCREEN_PX_PER_PT;
        let (spec, _) = self.figureSpec(widthPx.max(50.0) / k, heightPx.max(50.0) / k, transparent);
        if spec.placeholder.is_some() {
            return Err("Nothing to export yet — plot some data first.".into());
        }
        export::exportFigure(&spec, &self.fonts, format, dpi.clamp(10.0, 2400.0))
    }

    pub fn rasterFigure(&self, widthPx: f64, heightPx: f64, dpi: f64) -> Result<export::Raster, String> {
        let k = figure::SCREEN_PX_PER_PT;
        let (spec, _) = self.figureSpec(widthPx.max(50.0) / k, heightPx.max(50.0) / k, false);
        if spec.placeholder.is_some() {
            return Err("Nothing to copy yet — plot some data first.".into());
        }
        export::rasterize(&spec, &self.fonts, dpi)
    }

    /// The plotted (filtered) x/y of each visible series as CSV.
    pub fn plottedDataCsv(&self) -> Result<String, String> {
        let mut columns = Vec::new();
        for e in self.doc.series.iter().filter(|e| e.show) {
            let (Some((xf, xCol)), Some((_, yCol))) = (&e.xData, &e.yData) else { continue };
            let Some(data) = self.seriesData(e) else { continue };
            let label = if e.legendLabel.is_empty() { format!("{yCol} vs {xCol}") } else { e.legendLabel.clone() };
            let xIsDate = self.column(&(xf.clone(), xCol.clone())).is_some_and(|(_, c)| c.kind() == ColumnKind::Datetime);
            columns.push(Column {
                name: format!("{label} · x"),
                data: if xIsDate { ColumnData::Datetime(data.x) } else { ColumnData::Numeric(data.x) },
            });
            columns.push(Column::numeric(format!("{label} · y"), data.y));
        }
        if columns.is_empty() {
            return Err("No plotted series to export".into());
        }
        Ok(DataTable::new(columns).toCsv())
    }

    /// The window-facing summary of everything.
    pub fn snapshot(&self) -> SessionView {
        SessionView {
            doc: self.doc.clone(),
            files: self.fileInfos(),
            canUndo: self.canUndo(),
            canRedo: self.canRedo(),
            swatches: self.swatches(),
            layers: self.doc.layerOrder(),
            fits: self
                .doc
                .fits
                .iter()
                .map(|f| {
                    let r = self.computeFit(f);
                    (
                        f.id.to_string(),
                        FitView { error: r.as_ref().err().cloned(), result: r.ok(), columns: self.fitExtraColumns(f) },
                    )
                })
                .collect(),
            comparisons: self.doc.comparisons.iter().map(|c| (c.id.to_string(), self.computeComparison(c))).collect(),
            hasView: self.view != ViewOverride::default(),
            dirty: self.revision != self.savedRevision && self.hasData(),
            projectName: self.projectPath.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()),
        }
    }

    // ── Project-file plumbing (see project.rs) ───────────────────────

    pub fn projectPath(&self) -> Option<&Path> {
        self.projectPath.as_deref()
    }

    /// Record that the session now matches the project file at `path`.
    pub(crate) fn markSaved(&mut self, path: &Path) {
        self.projectPath = Some(path.to_path_buf());
        self.savedRevision = self.revision;
    }

    pub(crate) fn imagesMut(&mut self) -> &mut HashMap<i64, ImageAsset> {
        &mut self.images
    }

    pub(crate) fn images(&self) -> &HashMap<i64, ImageAsset> {
        &self.images
    }

    pub(crate) fn insertTable(&mut self, label: String, table: DataTable) {
        self.tables.insert(label, table);
        self.dataChanged();
    }

    pub(crate) fn replaceDocument(&mut self, doc: Document) {
        self.doc = doc;
        self.undoStack.clear();
        self.redoStack.clear();
        self.lastCoalesce = None;
        self.view = ViewOverride::default();
        self.normalize();
    }

    pub(crate) fn setUi(&mut self, ui: UiSettings) {
        self.edit(|d| d.ui = ui);
    }
}
