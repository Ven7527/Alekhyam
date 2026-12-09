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
use crate::layers::LayerMove;
use crate::model::*;
use crate::plot::figure::{
    self, FigureLayout, FigureSpec, FillSpec, GridSpec, LegendPos, PanelLabel, PanelPlace, PanelSpec, PlotSeries, RefLineSpec, ShapeKind,
    ShapeSpec, TextSpec, TextTag,
};
use crate::plot::hover::{self, HoverInfo};
use crate::plot::svg::Marker;
use crate::plot::text::FontWeight;
use crate::plot::{FontBook, RenderOptions};
use crate::stats::{self, ColumnStats, ComparisonMetrics};

pub const MAX_UNDO: usize = 100;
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
    /// The panel new layers go to.
    pub activePanel: i64,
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
    /// The SVG in pieces: see `renderFor`.
    pub head: String,
    pub parts: Vec<RenderPart>,
    pub layout: FigureLayout,
    pub warning: Option<String>,
    /// False while the placeholder is shown (nothing to save or copy).
    pub hasPlot: bool,
}

/// One panel's drawing; `svg` is None when the window already has it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderPart {
    pub key: String,
    pub svg: Option<String>,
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
    /// The panel new layers go to.
    active: i64,
    /// Pan/zoom per panel id.
    view: HashMap<i64, ViewOverride>,
    fonts: FontBook,
    lastFigure: Option<(FigureSpec, FigureLayout)>,
    dataVersion: u64,
    /// Bumped on every change worth saving; compared with `savedRevision`
    /// to show unsaved changes.
    revision: u64,
    savedRevision: u64,
    projectPath: Option<PathBuf>,
    fitCache: RefCell<HashMap<String, Result<FitResult, String>>>,
    /// Each panel's last built spec, by panel id, with the key it was
    /// built for; and the window's drawn panels. See `figureSpec`.
    specCache: RefCell<HashMap<i64, (u64, PanelSpec, Vec<String>)>>,
    /// Whether a series' columns give it anything to draw, by the fields
    /// that decide it; cleared when data changes.
    plottableCache: RefCell<HashMap<String, bool>>,
    renderCache: RefCell<figure::RenderCache>,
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
            active: 0,
            view: HashMap::new(),
            fonts,
            lastFigure: None,
            dataVersion: 0,
            revision: 0,
            savedRevision: 0,
            projectPath: None,
            fitCache: RefCell::default(),
            specCache: RefCell::default(),
            plottableCache: RefCell::default(),
            renderCache: RefCell::default(),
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
        self.plottableCache.borrow_mut().clear();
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

    /// Change the active panel as one undoable step.
    pub fn editActive(&mut self, change: impl FnOnce(&mut Panel)) {
        let active = self.active;
        self.edit(|d| change(d.panelOrFirstMut(active)));
    }

    /// The panel new layers go to (the window's choice; the first panel
    /// until it says otherwise).
    pub fn activePanel(&self) -> i64 {
        self.doc.panelOrFirst(self.active).id
    }

    pub fn setActivePanel(&mut self, id: i64) {
        self.active = id;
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
        // Typing new limits ends any pan/zoom of that panel.
        let limits = |a: &AxesSettings| (a.xMin.clone(), a.xMax.clone(), a.yMin.clone(), a.yMax.clone());
        let retyped: Vec<i64> = doc
            .panels
            .iter()
            .filter(|p| self.doc.panel(p.id).is_some_and(|old| limits(&old.axes) != limits(&p.axes)))
            .map(|p| p.id)
            .collect();
        if undoable {
            self.pushUndo(coalesceKey);
        }
        self.revision += 1;
        self.doc = doc;
        for id in retyped {
            self.view.remove(&id);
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

    /// Keep at least one panel and give every panel and layer a unique
    /// positive id (new ones arrive with id 0).
    fn normalize(&mut self) {
        if self.doc.panels.is_empty() {
            self.doc.panels.push(Panel::default());
        }
        self.doc.formatVersion = FORMAT_VERSION;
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
        for p in &mut self.doc.panels {
            fix(&mut p.id);
            p.layers.iter_mut().for_each(|l| fix(l.idMut()));
        }
        self.doc.overlay.iter_mut().for_each(|l| fix(l.idMut()));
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
            self.view.clear();
            if self.doc.seriesCount() == 0 {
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
        // Layout and settings stay; everything drawn from the data goes.
        for p in &mut self.doc.panels {
            p.layers.clear();
            p.legend.order.clear();
        }
        self.doc.overlay.clear();
        self.undoStack.clear();
        self.redoStack.clear();
        self.lastCoalesce = None;
        self.view.clear();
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
        let used: Vec<&str> = self.doc.panelOrFirst(self.active).series().filter_map(|e| e.yData.as_ref().map(|(_, c)| c.as_str())).collect();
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
        self.editActive(|p| p.layers.push(Layer::Series(SeriesLayer { id, xData: Some(x), yData: Some(y), ..SeriesLayer::default() })));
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
        let existing: Vec<String> = self.doc.panelOrFirst(self.active).series().filter_map(|e| e.yData.as_ref().map(|(_, c)| c.clone())).collect();
        let toAdd: Vec<String> = numeric.into_iter().filter(|c| *c != x && !existing.contains(c)).collect();
        if toAdd.is_empty() {
            return Err("All numeric columns are already plotted".into());
        }
        let label = label.clone();
        let ids: Vec<i64> = toAdd.iter().map(|_| self.allocateId()).collect();
        let n = toAdd.len();
        self.editActive(|p| {
            for (col, id) in toAdd.into_iter().zip(ids) {
                p.layers.push(Layer::Series(SeriesLayer {
                    id,
                    xData: Some((label.clone(), x.clone())),
                    yData: Some((label.clone(), col)),
                    ..SeriesLayer::default()
                }));
            }
        });
        Ok(n)
    }

    /// Colour every series from a palette, panel by panel.
    pub fn applyPalette(&mut self, name: &str) {
        if self.doc.seriesCount() == 0 {
            return;
        }
        self.edit(|d| {
            for p in &mut d.panels {
                let colors = color::paletteColors(name, p.series().count());
                for (e, c) in p.seriesMut().zip(colors) {
                    e.color = Some(c);
                }
            }
        });
    }

    fn column(&self, spec: &ColumnSpec) -> Option<(&DataTable, &Column)> {
        let t = self.tables.get(&spec.0)?;
        Some((t, t.column(&spec.1)?))
    }

    /// Aligned x/y (and error/colour) values for a series, or None when its
    /// columns are missing, non-numeric, or from files of different length.
    pub fn seriesData(&self, entry: &SeriesLayer) -> Option<SeriesData> {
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

    /// Where a new shape or image goes: a little offset from the last one
    /// so they do not stack invisibly. (x, y, w, h) in axes fractions.
    fn newShapeBox(&self, image: bool, axesAspect: f64) -> (f64, f64, f64, f64) {
        let p = self.doc.panelOrFirst(self.active);
        let n = (p.shapes().count() + p.images().count()) as f64;
        let off = (0.03 * n).min(0.2);
        let w = 0.2;
        // A visual square: equal pixels, so scale the height by the plot
        // area's aspect ratio.
        let aspect = if axesAspect.is_finite() && axesAspect > 0.0 { axesAspect } else { 1.0 };
        let h = if image { 0.2 } else { round4(w * aspect).min(0.85) };
        let (cx, cy) = (0.42 + off * 0.5, 0.55 - off * 0.5);
        (round4(cx - w / 2.0), round4(cy - h / 2.0), w, h)
    }

    pub fn addShape(&mut self, kind: &str, axesAspect: f64, at: Option<(f64, f64)>) -> Result<i64, String> {
        if !self.hasData() {
            return Err("Plot some data before adding shapes".into());
        }
        if ShapeKind::parse(kind).is_none() || kind == "image" {
            return Err(format!("Unknown shape '{kind}'"));
        }
        let (mut x, mut y, w, h) = self.newShapeBox(false, axesAspect);
        if let Some((fx, fy)) = at {
            x = round4((fx - w / 2.0).clamp(0.0, (1.0 - w).max(0.0)));
            y = round4((fy - h / 2.0).clamp(0.0, (1.0 - h).max(0.0)));
        }
        let id = self.allocateId();
        let shape = ShapeLayer { id, shape: kind.to_owned(), x, y, w, h, ..ShapeLayer::default() };
        self.editActive(|p| p.layers.push(Layer::Shape(shape)));
        Ok(id)
    }

    pub fn importImage(&mut self, bytes: &[u8], path: Option<&Path>, axesAspect: f64) -> Result<i64, String> {
        if !self.hasData() {
            return Err("Plot some data before adding an image".into());
        }
        let asset = ImageAsset::fromBytes(bytes)?;
        let (x, y, mut w, mut h) = self.newShapeBox(true, axesAspect);
        if asset.width > 0 && asset.height > 0 {
            let aspect = if axesAspect.is_finite() && axesAspect > 0.0 { axesAspect } else { 1.0 };
            w = 0.3;
            h = round4((0.3 * f64::from(asset.height) / f64::from(asset.width) * aspect).min(0.85));
        }
        let id = self.allocateId();
        self.images.insert(id, asset);
        let image = ImageLayer { id, x, y, w, h, imageId: Some(id), path: path.map(|p| p.display().to_string()), ..ImageLayer::default() };
        self.editActive(|p| p.layers.push(Layer::Image(image)));
        Ok(id)
    }

    /// Copy a shape or image just in front of the original, nudged so it
    /// shows. An image copy gets its own copy of the picture.
    pub fn duplicateShape(&mut self, id: i64) -> Option<i64> {
        let (pi, li) = self.doc.locate(id)?;
        let mut copy = self.doc.panels[pi].layers[li].clone();
        let newId = self.allocateId();
        let nudge = |x: &mut f64, y: &mut f64, w: f64| {
            *x = round4((*x + 0.03).min((1.0 - w).max(0.0)));
            *y = round4((*y - 0.03).max(0.0));
        };
        match &mut copy {
            Layer::Shape(s) => {
                s.id = newId;
                s.locked = false;
                nudge(&mut s.x, &mut s.y, s.w);
            }
            Layer::Image(i) => {
                i.id = newId;
                i.locked = false;
                nudge(&mut i.x, &mut i.y, i.w);
                if let Some(asset) = i.imageId.and_then(|k| self.images.get(&k)).cloned() {
                    self.images.insert(newId, asset);
                }
                i.imageId = Some(newId);
            }
            _ => return None,
        }
        self.edit(|d| d.panels[pi].layers.insert(li + 1, copy));
        Some(newId)
    }

    /// Restack a layer as one undoable step. When a series moves, the
    /// legend follows the new stack (any order kept from an old file is
    /// dropped), and series on automatic colours whose cycle slot changes
    /// are pinned to the colour they had, so restacking never recolours.
    pub fn moveLayer(&mut self, id: i64, to: LayerMove) -> bool {
        let mut doc = self.doc.clone();
        if !doc.moveLayer(id, to) {
            return false;
        }
        if matches!(doc.layer(id), Some(Layer::Series(_) | Layer::Fit(_))) {
            let before = self.swatches();
            let (pi, _) = doc.locate(id).unwrap_or((0, 0));
            doc.panels[pi].legend.order.clear();
            let after = Self::autoColours(&doc.panels[pi], |e| self.plottable(e));
            for e in doc.panels[pi].seriesMut() {
                let was = before.get(&e.id.to_string());
                if e.color.is_none() && was.is_some() && after.get(&e.id) != was {
                    e.color = was.cloned();
                }
            }
        }
        self.commit(doc, true, None);
        true
    }

    // ── Panels ───────────────────────────────────────────────────────

    /// The grid: rows × columns (1–6 each) with relative sizes (empty =
    /// equal). Panels keep their cells where those still exist; every empty
    /// cell gets a new, empty panel; panels whose cell is gone are removed
    /// with their layers and insets. One undo step.
    pub fn setLayout(&mut self, rows: usize, cols: usize, rowRatios: Vec<f64>, colRatios: Vec<f64>) {
        let (rows, cols) = (rows.clamp(1, 6), cols.clamp(1, 6));
        let keepRatios = |r: Vec<f64>, n: usize| if r.len() == n && r.iter().all(|v| v.is_finite() && *v > 0.0) { r } else { Vec::new() };
        let (rowRatios, colRatios) = (keepRatios(rowRatios, rows), keepRatios(colRatios, cols));
        self.edit(|d| {
            d.grid.rows = rows;
            d.grid.cols = cols;
            d.grid.rowRatios = rowRatios;
            d.grid.colRatios = colRatios;
            let fits = |p: &Panel| matches!(p.place, Placement::Cell(c) if c.row < rows && c.col < cols);
            let gone: Vec<i64> = d.panels.iter().filter(|p| matches!(p.place, Placement::Cell(_)) && !fits(p)).map(|p| p.id).collect();
            d.panels.retain(|p| match p.place {
                Placement::Cell(_) => fits(p),
                Placement::Inset(i) => !gone.contains(&i.host),
            });
            for p in &mut d.panels {
                if let Placement::Cell(c) = &mut p.place {
                    c.rowSpan = c.rowSpan.clamp(1, rows - c.row);
                    c.colSpan = c.colSpan.clamp(1, cols - c.col);
                }
            }
            for (r, c) in Self::emptyCells(d) {
                d.panels.push(Panel { place: Placement::Cell(CellPlace { row: r, col: c, ..CellPlace::default() }), ..Self::panelLike(d) });
            }
            Self::sortPanels(d);
        });
    }

    /// Grid cells no panel covers, in reading order.
    fn emptyCells(d: &Document) -> Vec<(usize, usize)> {
        let mut covered = vec![vec![false; d.grid.cols.max(1)]; d.grid.rows.max(1)];
        for p in &d.panels {
            if let Placement::Cell(c) = p.place {
                for row in covered.iter_mut().skip(c.row).take(c.rowSpan.max(1)) {
                    for cell in row.iter_mut().skip(c.col).take(c.colSpan.max(1)) {
                        *cell = true;
                    }
                }
            }
        }
        let mut out = Vec::new();
        for (r, row) in covered.iter().enumerate() {
            for (c, taken) in row.iter().enumerate() {
                if !taken {
                    out.push((r, c));
                }
            }
        }
        out
    }

    /// A new, empty panel that looks like the first one (type sizes, tick
    /// counts, grid, legend style) but takes nothing about its data: no
    /// labels, limits, log scales, reversed axes, aspect or layers.
    fn panelLike(d: &Document) -> Panel {
        let first = &d.panels[0].axes;
        let axes = AxesSettings {
            xTickSize: first.xTickSize,
            yTickSize: first.yTickSize,
            xTickCount: first.xTickCount,
            yTickCount: first.yTickCount,
            axisLabelSize: first.axisLabelSize,
            titleSize: first.titleSize,
            showGrid: first.showGrid,
            ..AxesSettings::default()
        };
        let first = &d.panels[0];
        let legend = Legend { at: None, order: Vec::new(), ..first.legend.clone() };
        Panel { axes, legend, ..Panel::default() }
    }

    /// Reading order: grid panels row by row, then insets after their host.
    fn sortPanels(d: &mut Document) {
        let key = |p: &Panel, all: &[Panel]| match p.place {
            Placement::Cell(c) => (c.row, c.col, 0, 0),
            Placement::Inset(i) => match all.iter().find(|h| h.id == i.host).map(|h| h.place) {
                Some(Placement::Cell(c)) => (c.row, c.col, 1, 0),
                _ => (usize::MAX, usize::MAX, 1, 0),
            },
        };
        let all = d.panels.clone();
        d.panels.sort_by_key(|p| key(p, &all));
    }

    /// A new, empty panel beside `id` (`below` = in a new row under it,
    /// otherwise a new column to its right), as wide or tall as the panel.
    /// Panels further along shift over; ones spanning the split widen.
    /// Splitting an inset splits its host. Returns the new panel's id.
    pub fn splitPanel(&mut self, id: i64, below: bool) -> Option<i64> {
        let mut target = self.doc.panel(id)?;
        if let Placement::Inset(i) = target.place {
            target = self.doc.panel(i.host)?;
        }
        let Placement::Cell(cell) = target.place else { return None };
        let target = target.clone();
        let full = if below { self.doc.grid.rows } else { self.doc.grid.cols };
        if full >= 6 {
            return None;
        }
        let newId = self.allocateId();
        self.edit(|d| {
            // The new row/column goes right after the panel's span.
            let at = if below { cell.row + cell.rowSpan.max(1) } else { cell.col + cell.colSpan.max(1) };
            let ratios = if below { &mut d.grid.rowRatios } else { &mut d.grid.colRatios };
            if !ratios.is_empty() {
                let r = ratios.get(at - 1).copied().unwrap_or(1.0);
                ratios.insert(at.min(ratios.len()), r);
            }
            if below {
                d.grid.rows += 1;
            } else {
                d.grid.cols += 1;
            }
            // Later panels shift over; every other panel reaching the split
            // line stretches across the new row/column, so only the split
            // panel gives up room.
            let splitId = target.id;
            for p in &mut d.panels {
                let isTarget = p.id == splitId;
                if let Placement::Cell(c) = &mut p.place {
                    let (start, span) = if below { (&mut c.row, &mut c.rowSpan) } else { (&mut c.col, &mut c.colSpan) };
                    if *start >= at {
                        *start += 1;
                    } else if !isTarget && *start + (*span).max(1) >= at {
                        *span = (*span).max(1) + 1;
                    }
                }
            }
            let place = if below {
                CellPlace { row: at, col: cell.col, rowSpan: 1, colSpan: cell.colSpan }
            } else {
                CellPlace { row: cell.row, col: at, rowSpan: cell.rowSpan, colSpan: 1 }
            };
            let panel = Panel { id: newId, place: Placement::Cell(place), ..Self::panelLike(d) };
            d.panels.push(panel);
            // Nothing should be left uncovered, but never leave a hole.
            for (r, c) in Self::emptyCells(d) {
                d.panels.push(Panel { place: Placement::Cell(CellPlace { row: r, col: c, ..CellPlace::default() }), ..Self::panelLike(d) });
            }
            Self::sortPanels(d);
        });
        Some(newId)
    }

    /// A small panel inside `host`, in its upper right. Returns its id.
    pub fn addInset(&mut self, host: i64) -> Option<i64> {
        self.doc.panel(host)?;
        let id = self.allocateId();
        self.edit(|d| {
            let panel = Panel { id, place: Placement::Inset(InsetPlace { host, ..InsetPlace::default() }), ..Self::panelLike(d) };
            d.panels.push(panel);
            Self::sortPanels(d);
        });
        Some(id)
    }

    /// Remove a panel with its layers and insets. Rows and columns left
    /// empty close up. The last panel cannot go.
    pub fn deletePanel(&mut self, id: i64) -> bool {
        if self.doc.panels.len() < 2 || self.doc.panel(id).is_none() {
            return false;
        }
        self.edit(|d| {
            d.panels.retain(|p| p.id != id && !matches!(p.place, Placement::Inset(i) if i.host == id));
            if d.panels.is_empty() {
                d.panels.push(Panel::default());
            }
            // Close up rows, then columns, that no panel uses any more.
            for r in (0..d.grid.rows).rev() {
                let used = d.panels.iter().any(|p| matches!(p.place, Placement::Cell(c) if c.row <= r && r < c.row + c.rowSpan.max(1)));
                if !used && d.grid.rows > 1 {
                    d.grid.rows -= 1;
                    if r < d.grid.rowRatios.len() {
                        d.grid.rowRatios.remove(r);
                    }
                    for p in &mut d.panels {
                        if let Placement::Cell(c) = &mut p.place {
                            if c.row > r {
                                c.row -= 1;
                            }
                        }
                    }
                }
            }
            for col in (0..d.grid.cols).rev() {
                let used = d.panels.iter().any(|p| matches!(p.place, Placement::Cell(c) if c.col <= col && col < c.col + c.colSpan.max(1)));
                if !used && d.grid.cols > 1 {
                    d.grid.cols -= 1;
                    if col < d.grid.colRatios.len() {
                        d.grid.colRatios.remove(col);
                    }
                    for p in &mut d.panels {
                        if let Placement::Cell(c) = &mut p.place {
                            if c.col > col {
                                c.col -= 1;
                            }
                        }
                    }
                }
            }
            Self::sortPanels(d);
        });
        self.view.remove(&id);
        true
    }

    /// Copy a panel's settings (and, with `withLayers`, its layers) into
    /// the first empty cell, or a new column or row when the grid is full.
    pub fn duplicatePanel(&mut self, id: i64, withLayers: bool) -> Option<i64> {
        let source = self.doc.panel(id)?.clone();
        let newId = self.allocateId();
        let layerIds: Vec<i64> = if withLayers { source.layers.iter().map(|_| self.allocateId()).collect() } else { Vec::new() };
        self.edit(|d| {
            let cell = match Self::emptyCells(d).first() {
                Some(&(row, col)) => (row, col),
                None if d.grid.cols <= d.grid.rows && d.grid.cols < 6 => {
                    d.grid.cols += 1;
                    d.grid.colRatios.clear();
                    (0, d.grid.cols - 1)
                }
                None => {
                    d.grid.rows = (d.grid.rows + 1).min(6);
                    d.grid.rowRatios.clear();
                    (d.grid.rows - 1, 0)
                }
            };
            let mut copy = Panel { id: newId, label: None, place: Placement::Cell(CellPlace { row: cell.0, col: cell.1, ..CellPlace::default() }), ..source };
            copy.legend.at = None;
            if withLayers {
                for (l, lid) in copy.layers.iter_mut().zip(layerIds) {
                    *l.idMut() = lid;
                }
                copy.legend.order.clear();
            } else {
                copy.layers.clear();
            }
            d.panels.push(copy);
            Self::sortPanels(d);
        });
        Some(newId)
    }

    /// Move a layer into another panel, at `index` in its stack (the front
    /// when None). One undo step.
    pub fn moveLayerToPanel(&mut self, id: i64, panel: i64, index: Option<usize>) -> bool {
        let Some((from, li)) = self.doc.locate(id) else { return false };
        let Some(to) = self.doc.panels.iter().position(|p| p.id == panel) else { return false };
        if from == to {
            return index.is_some_and(|i| self.moveLayer(id, LayerMove::To(i)));
        }
        self.edit(|d| {
            let layer = d.panels[from].layers.remove(li);
            let target = &mut d.panels[to].layers;
            let at = index.unwrap_or(target.len()).min(target.len());
            target.insert(at, layer);
        });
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
        let slot = self.doc.panelOrFirst(self.active).metrics().count() * METRIC_KEYS.len();
        let id = self.allocateId();
        let cfg = |i: usize| MetricConfig { add: false, settings: MetricSettings::forSlot(slot + i) };
        let entry = MetricLayer { id, metrics: Metrics { RMSD: cfg(0), MAE: cfg(1), MSE: cfg(2) }, ..MetricLayer::default() };
        self.editActive(|p| p.layers.push(Layer::Metric(entry)));
        Some(id)
    }

    pub fn computeComparison(&self, entry: &MetricLayer) -> Option<ComparisonMetrics> {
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
        self.editActive(|p| p.layers.push(Layer::Fit(FitLayer { id, ..FitLayer::default() })));
        Some(id)
    }

    /// Numeric columns of the Y file usable as covariates — everything but
    /// the Y column and (when from the same file) the X column, which is
    /// already available as `x`.
    pub fn fitExtraColumns(&self, entry: &FitLayer) -> Vec<String> {
        let Some((yFile, yCol)) = &entry.yData else { return Vec::new() };
        let Some(table) = self.tables.get(yFile) else { return Vec::new() };
        table
            .numericColumnNames()
            .into_iter()
            .filter(|c| c != yCol && !matches!(&entry.xData, Some((f, x)) if f == yFile && x == c))
            .collect()
    }

    pub fn computeFit(&self, entry: &FitLayer) -> Result<FitResult, String> {
        let key = serde_json::to_string(&(&entry.xData, &entry.yData, &entry.model, &entry.p0)).unwrap_or_default();
        if let Some(r) = self.fitCache.borrow().get(&key) {
            return r.clone();
        }
        let result = self.computeFitUncached(entry);
        self.fitCache.borrow_mut().insert(key, result.clone());
        result
    }

    fn computeFitUncached(&self, entry: &FitLayer) -> Result<FitResult, String> {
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

    /// The pan/zoom of a panel (none when it shows its own limits).
    pub fn view(&self, panel: i64) -> ViewOverride {
        self.view.get(&panel).copied().unwrap_or_default()
    }

    pub fn setView(&mut self, panel: i64, view: ViewOverride) {
        if view == ViewOverride::default() {
            self.view.remove(&panel);
        } else {
            self.view.insert(panel, view);
        }
    }

    pub fn resetView(&mut self) {
        self.view.clear();
    }

    fn parseLimits(min: &str, max: &str) -> Option<(f64, f64)> {
        let (a, b) = (min.trim(), max.trim());
        if a.is_empty() || b.is_empty() {
            return None;
        }
        Some((a.parse().ok()?, b.parse().ok()?))
    }

    /// A panel's series and fits in legend order: as listed in
    /// `legend.order`, then the rest in stacking order. This order also
    /// assigns automatic colours.
    fn legendRanked(panel: &Panel) -> (Vec<&SeriesLayer>, Vec<&FitLayer>) {
        let rank = |id: i64| panel.legend.order.iter().position(|&o| o == id).unwrap_or(usize::MAX);
        let mut series: Vec<&SeriesLayer> = panel.series().collect();
        let mut fits: Vec<&FitLayer> = panel.fits().collect();
        // Stable sorts: unlisted layers keep their stacking order.
        series.sort_by_key(|e| rank(e.id));
        fits.sort_by_key(|e| rank(e.id));
        (series, fits)
    }

    /// The colour each series of a panel takes when it has none of its own:
    /// the next cycle colour among the plotted ones, or for a hidden series
    /// the colour of its row.
    fn autoColours(panel: &Panel, plotted: impl Fn(&SeriesLayer) -> bool) -> HashMap<i64, String> {
        let (series, _) = Self::legendRanked(panel);
        let mut slot = 0;
        series
            .iter()
            .enumerate()
            .map(|(row, e)| {
                let index = if e.show && plotted(e) {
                    slot += 1;
                    slot - 1
                } else {
                    row
                };
                (e.id, cycleColor(index).hex())
            })
            .collect()
    }

    /// A layer's place in the drawing order, as the renderer's z value.
    /// Layers start above the grid (1.5) and axes frame (2.5).
    fn stackZ(panel: &Panel, id: i64) -> f64 {
        10.0 + panel.layers.iter().position(|l| l.id() == id).unwrap_or(0) as f64
    }

    /// A panel's series exactly as they will be drawn, in legend order:
    /// visible series with data, then fit curves. Also returns the labels
    /// of series that had to be skipped, and each drawn series' column
    /// names for the automatic axis labels.
    fn plottedSeries(&self, panel: &Panel) -> (Vec<PlotSeries>, Vec<String>, Vec<(String, String)>) {
        let mut out = Vec::new();
        let mut skipped = Vec::new();
        let mut axisNames = Vec::new();
        let marker = |m: &Option<String>| m.as_deref().and_then(Marker::parse);
        let (series, fits) = Self::legendRanked(panel);
        for e in series.into_iter().filter(|e| e.show) {
            let (Some((_, xCol)), Some((_, yCol))) = (&e.xData, &e.yData) else { continue };
            let auto = format!("{yCol} vs {xCol}");
            let Some(data) = self.seriesData(e) else {
                skipped.push(auto);
                continue;
            };
            let kind = match e.plot {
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
                zorder: Self::stackZ(panel, e.id),
            });
        }
        for f in fits.into_iter().filter(|f| f.show && f.overlay) {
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
                zorder: Self::stackZ(panel, f.id),
            });
        }
        (out, skipped, axisNames)
    }

    /// Whether a series has data to draw. The swatches ask this of every
    /// series on every change, so the answer is kept until data changes.
    fn plottable(&self, e: &SeriesLayer) -> bool {
        let key = serde_json::to_string(&(&e.xData, &e.yData, &e.errData, &e.colorByCol, &e.filterExpr)).unwrap_or_default();
        if let Some(&known) = self.plottableCache.borrow().get(&key) {
            return known;
        }
        let known = self.seriesData(e).is_some();
        self.plottableCache.borrow_mut().insert(key, known);
        known
    }

    /// The effective colour of every series, for the swatches.
    pub fn swatches(&self) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for p in &self.doc.panels {
            let auto = Self::autoColours(p, |e| self.plottable(e));
            for e in p.series() {
                let c = e.color.as_deref().and_then(parseColor).map(|c| c.hex()).or_else(|| auto.get(&e.id).cloned()).unwrap_or_default();
                out.insert(e.id.to_string(), c);
            }
        }
        out
    }

    /// Build the figure from the document. Sizes are in points.
    pub fn figureSpec(&self, widthPt: f64, heightPt: f64, transparent: bool) -> (FigureSpec, Option<String>) {
        if !self.hasData() {
            return (FigureSpec::placeholder(widthPt, heightPt, EMPTY_MESSAGE), None);
        }
        let mut panels = Vec::new();
        let mut skipped = Vec::new();
        let mut anything = false;
        // Everything a panel's spec depends on besides the panel itself:
        // the page, how panels are placed and labelled, the data and fits.
        let shared = serde_json::to_string(&(
            &self.doc.page,
            &self.doc.panelLabels,
            self.doc.panels.iter().map(|q| (q.id, q.place, &q.label)).collect::<Vec<_>>(),
            self.tables.keys().collect::<Vec<_>>(),
        ))
        .unwrap_or_default();
        for p in &self.doc.panels {
            let view = self.view(p.id);
            let key = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (serde_json::to_string(p).unwrap_or_default(), &shared, self.dataVersion, transparent).hash(&mut h);
                serde_json::to_string(&view).unwrap_or_default().hash(&mut h);
                h.finish().max(1)
            };
            let cached = self.specCache.borrow().get(&p.id).filter(|(k, _, _)| *k == key).map(|(_, s, m)| (s.clone(), m.clone()));
            let (spec, missing) = cached.unwrap_or_else(|| {
                let (mut spec, missing) = self.panelSpec(p, transparent);
                spec.cacheKey = key;
                self.specCache.borrow_mut().insert(p.id, (key, spec.clone(), missing.clone()));
                (spec, missing)
            });
            anything |= !spec.series.is_empty();
            skipped.extend(missing);
            panels.push(spec);
        }
        let warning = (!skipped.is_empty())
            .then(|| format!("Skipped (missing columns, text data, or files of different length): {}", skipped.join(", ")));
        if !anything {
            return (FigureSpec::placeholder(widthPt, heightPt, NO_SERIES_MESSAGE), warning);
        }
        let g = &self.doc.grid;
        let spec = FigureSpec {
            widthPt,
            heightPt,
            fontFamily: self.doc.page.font.clone(),
            transparent,
            placeholder: None,
            grid: GridSpec { rows: g.rows, cols: g.cols, rowRatios: g.rowRatios.clone(), colRatios: g.colRatios.clone(), hGap: g.hGap, wGap: g.wGap },
            panels,
        };
        (spec, warning)
    }

    /// One panel, resolved for drawing. Also returns the series skipped.
    fn panelSpec(&self, p: &Panel, transparent: bool) -> (PanelSpec, Vec<String>) {
        let ax = &p.axes;
        let (series, skipped, axisNames) = self.plottedSeries(p);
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
            let mut names: Vec<&String> = source.iter().map(|&i| if yAxis { &axisNames[i].1 } else { &axisNames[i].0 }).collect();
            names.sort();
            names.dedup();
            if names.len() == 1 { names[0].clone() } else { fallback.to_owned() }
        };
        let xLabel = label(&ax.xLabel, &|| unique(false, "X"));
        let yLabel = label(&ax.yLabel, &|| unique(true, "Y"));
        let title = label(&ax.title, &|| if self.tables.len() == 1 { self.tables.keys().next().cloned().unwrap_or_default() } else { String::new() });
        let xIsDate = p.series().filter(|e| e.show && e.plot != SeriesKind::Histogram).any(|e| {
            e.xData.as_ref().and_then(|s| self.column(s)).is_some_and(|(_, c)| c.kind() == ColumnKind::Datetime)
        });
        let z = |id: i64| Self::stackZ(p, id);

        let mut texts: Vec<TextSpec> = Vec::new();
        for layer in &p.layers {
            match layer {
                Layer::Text(a) if a.show && !a.text.trim().is_empty() => texts.push(TextSpec {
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
                    zorder: z(a.id),
                }),
                Layer::Metric(c) if c.show => {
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
                            zorder: z(c.id),
                        });
                    }
                }
                _ => {}
            }
        }

        let shapes = p
            .layers
            .iter()
            .filter_map(|l| match l {
                Layer::Shape(s) if s.show => Some(ShapeSpec {
                    id: s.id,
                    kind: ShapeKind::parse(&s.shape).filter(|k| *k != ShapeKind::Image)?,
                    x: s.x,
                    y: s.y,
                    w: s.w,
                    h: s.h,
                    angle: s.angle,
                    stroke: s.color.as_deref().and_then(parseColor).unwrap_or(Rgba::rgb(0xe4, 0x57, 0x2e)),
                    fill: s.fill.as_deref().and_then(parseColor),
                    alpha: s.alpha,
                    linewidth: s.linewidth.max(0.0),
                    zorder: z(s.id),
                    image: None,
                }),
                Layer::Image(i) if i.show => Some(ShapeSpec {
                    id: i.id,
                    kind: ShapeKind::Image,
                    x: i.x,
                    y: i.y,
                    w: i.w,
                    h: i.h,
                    angle: i.angle,
                    stroke: Rgba::BLACK,
                    fill: None,
                    alpha: i.alpha,
                    linewidth: 0.0,
                    zorder: z(i.id),
                    image: Some(self.images.get(&i.imageId?)?.base64.clone()),
                }),
                _ => None,
            })
            .collect();

        let view = self.view(p.id);
        let place = match p.place {
            Placement::Cell(c) => PanelPlace::Cell { row: c.row, col: c.col, rowSpan: c.rowSpan, colSpan: c.colSpan },
            Placement::Inset(i) => match self.doc.panels.iter().position(|h| h.id == i.host) {
                Some(host) => PanelPlace::Inset { host, x: i.x, y: i.y, w: i.w, h: i.h },
                None => PanelPlace::Cell { row: 0, col: 0, rowSpan: 1, colSpan: 1 },
            },
        };
        // Hints only make sense with several panels; a lone empty panel
        // shows the whole-figure placeholder instead.
        let emptyHint = (self.doc.panels.len() > 1 && series.is_empty()).then(|| "Add a series to this panel".to_owned());
        let style = &self.doc.panelLabels;
        let label = self.doc.panelLabel(p.id).map(|text| PanelLabel { text, size: style.size.clamp(4.0, 72.0), bold: style.bold, inside: style.inside });
        let spec = PanelSpec {
            id: p.id,
            cacheKey: 0,
            place,
            label,
            emptyHint,
            title,
            xLabel,
            yLabel,
            fontFamily: self.doc.page.font.clone(),
            axisLabelSize: ax.axisLabelSize,
            titleSize: ax.titleSize,
            legendSize: p.legend.size,
            xTickSize: ax.xTickSize,
            yTickSize: ax.yTickSize,
            xTickCount: ax.xTickCount.round().clamp(1.0, 50.0) as usize,
            yTickCount: ax.yTickCount.round().clamp(1.0, 50.0) as usize,
            xLog: ax.xLog,
            yLog: ax.yLog,
            reverseX: ax.reverseX,
            reverseY: ax.reverseY,
            equalAspect: ax.equalAspect,
            boxAspect: (ax.boxAspect && ax.boxAspectW > 0.0).then(|| ax.boxAspectH / ax.boxAspectW),
            xLim: view.xLim.or_else(|| Self::parseLimits(&ax.xMin, &ax.xMax)),
            yLim: view.yLim.or_else(|| Self::parseLimits(&ax.yMin, &ax.yMax)),
            y2Lim: view.y2Lim,
            showGrid: ax.showGrid,
            transparent,
            showLegend: p.legend.show,
            legendPos: match p.legend.at {
                Some((x, y)) => LegendPos::At(x, y),
                None => LegendPos::Named(p.legend.position.clone()),
            },
            legendFrame: p.legend.frame,
            xIsDate,
            series,
            refLines: p
                .refLines()
                .filter(|l| l.show)
                .map(|l| RefLineSpec {
                    id: l.id,
                    horizontal: l.orientation == Orientation::Horizontal,
                    position: l.position,
                    color: l.color.as_deref().and_then(parseColor).unwrap_or(Rgba::rgb(0x88, 0x88, 0x88)),
                    linestyle: l.linestyle.clone(),
                    linewidth: l.linewidth.max(0.0),
                    alpha: l.alpha.clamp(0.0, 1.0),
                    zorder: z(l.id),
                })
                .collect(),
            fills: p
                .bands()
                .filter(|f| f.show)
                .map(|f| FillSpec {
                    horizontal: f.orientation == Orientation::Horizontal,
                    start: f.start,
                    end: f.end,
                    color: f.color.as_deref().and_then(parseColor).unwrap_or(Rgba::rgb(0x1f, 0x77, 0xb4)),
                    alpha: f.alpha.clamp(0.0, 1.0),
                    label: f.legendLabel.clone(),
                    zorder: z(f.id),
                })
                .collect(),
            texts,
            shapes,
        };
        (spec, skipped)
    }

    /// Render for the window at a pixel size, remembering the result for
    /// hover queries.
    pub fn render(&mut self, widthPx: f64, heightPx: f64, transparent: bool) -> RenderResult {
        self.renderFor(widthPx, heightPx, transparent, None)
    }

    /// Render for a window that already holds some panels' drawings (by
    /// part key): those parts come back without their SVG, and `svg` is
    /// left empty. With `have` None, everything is sent whole.
    pub fn renderFor(&mut self, widthPx: f64, heightPx: f64, transparent: bool, have: Option<&[String]>) -> RenderResult {
        let k = figure::SCREEN_PX_PER_PT;
        let (spec, warning) = self.figureSpec(widthPx.max(50.0) / k, heightPx.max(50.0) / k, transparent);
        let rendered = figure::renderCached(&spec, &self.fonts, RenderOptions::screen(), Some(&mut self.renderCache.borrow_mut()));
        let hasPlot = spec.placeholder.is_none();
        self.lastFigure = Some((spec, rendered.layout.clone()));
        let parts = rendered
            .parts
            .into_iter()
            .map(|(key, svg)| {
                let key = format!("{key:x}");
                let known = have.is_some_and(|h| h.contains(&key));
                RenderPart { svg: (!known).then_some(svg), key }
            })
            .collect();
        let svg = if have.is_some() { String::new() } else { rendered.svg };
        RenderResult { svg, head: rendered.head, parts, layout: rendered.layout, warning, hasPlot }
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

    /// One panel alone, filling the page, without its label.
    pub fn exportPanel(&self, panel: i64, widthPx: f64, heightPx: f64, transparent: bool, format: ExportFormat, dpi: f64) -> Result<Vec<u8>, String> {
        let k = figure::SCREEN_PX_PER_PT;
        let (mut spec, _) = self.figureSpec(widthPx.max(50.0) / k, heightPx.max(50.0) / k, transparent);
        if spec.placeholder.is_some() {
            return Err("Nothing to export yet — plot some data first.".into());
        }
        let mut one = spec.panels.into_iter().find(|p| p.id == panel).ok_or("That panel no longer exists")?;
        one.place = PanelPlace::Cell { row: 0, col: 0, rowSpan: 1, colSpan: 1 };
        one.label = None;
        one.emptyHint = None;
        spec.panels = vec![one];
        spec.grid = GridSpec::default();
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

    /// The plotted (filtered) x/y of each visible series as CSV. With
    /// several panels, each column is prefixed with its panel's number.
    pub fn plottedDataCsv(&self) -> Result<String, String> {
        let mut columns = Vec::new();
        let many = self.doc.panels.len() > 1;
        for (n, p) in self.doc.panels.iter().enumerate() {
            for e in Self::legendRanked(p).0.into_iter().filter(|e| e.show) {
                let (Some((xf, xCol)), Some((_, yCol))) = (&e.xData, &e.yData) else { continue };
                let Some(data) = self.seriesData(e) else { continue };
                let mut label = if e.legendLabel.is_empty() { format!("{yCol} vs {xCol}") } else { e.legendLabel.clone() };
                if many {
                    label = format!("{} · {label}", n + 1);
                }
                let xIsDate = self.column(&(xf.clone(), xCol.clone())).is_some_and(|(_, c)| c.kind() == ColumnKind::Datetime);
                columns.push(Column {
                    name: format!("{label} · x"),
                    data: if xIsDate { ColumnData::Datetime(data.x) } else { ColumnData::Numeric(data.x) },
                });
                columns.push(Column::numeric(format!("{label} · y"), data.y));
            }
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
            activePanel: self.activePanel(),
            fits: self
                .doc
                .layers()
                .filter_map(|(_, l)| if let Layer::Fit(f) = l { Some(f) } else { None })
                .map(|f| {
                    let r = self.computeFit(f);
                    (
                        f.id.to_string(),
                        FitView { error: r.as_ref().err().cloned(), result: r.ok(), columns: self.fitExtraColumns(f) },
                    )
                })
                .collect(),
            comparisons: self
                .doc
                .layers()
                .filter_map(|(_, l)| if let Layer::Metric(c) = l { Some(c) } else { None })
                .map(|c| (c.id.to_string(), self.computeComparison(c)))
                .collect(),
            hasView: !self.view.is_empty(),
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
        self.view.clear();
        self.normalize();
    }

    /// Apply template settings to the page and the active panel.
    pub(crate) fn applySettings(&mut self, page: Page, axes: AxesSettings, legend: Legend) {
        let active = self.active;
        self.edit(|d| {
            d.page = page;
            let p = d.panelOrFirstMut(active);
            p.axes = axes;
            // A template carries the legend's look, not where it was dragged
            // or which series it lists first.
            p.legend = Legend { at: p.legend.at, order: std::mem::take(&mut p.legend.order), ..legend };
        });
    }
}
