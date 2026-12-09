//! The window's interface to the engine. Every command is a thin wrapper over
//! [`Session`]: the window sends edits and receives a fresh [`SessionView`],
//! so all state and logic stay on this side.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use alekhyamCore::export::ExportFormat;
use alekhyamCore::fit::FitResult;
use alekhyamCore::layers::LayerMove;
use alekhyamCore::model::{Document, FitLayer};
use alekhyamCore::plot::hover::HoverInfo;
use alekhyamCore::plot::text::BUNDLED_FONTS;
use alekhyamCore::session::{RenderResult, Session, SessionView, TablePreview, ViewOverride};
use alekhyamCore::stats::ColumnStats;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::settings::Settings;
use crate::watcher::FileWatcher;

pub const DATA_EXTENSIONS: &[&str] = &["csv", "txt", "npy", "npz"];

pub struct AppState {
    pub session: Mutex<Session>,
    pub settings: Mutex<Settings>,
    pub settingsPath: PathBuf,
    pub watcher: Mutex<Option<FileWatcher>>,
    #[cfg(not(target_os = "linux"))]
    pub clipboard: Mutex<Option<arboard::Clipboard>>,
    pub startupPaths: Mutex<Vec<PathBuf>>,
}

/// Lock, recovering from a poisoned mutex: one panicked command must not
/// brick the whole window.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    fn snapshot(&self) -> SessionView {
        lock(&self.session).snapshot()
    }

    fn updateSettings(&self, change: impl FnOnce(&mut Settings)) -> Settings {
        let mut s = lock(&self.settings);
        change(&mut s);
        let _ = s.save(&self.settingsPath);
        s.clone()
    }

    pub fn syncWatches(&self) {
        let paths = lock(&self.session).watchedPaths();
        if let Some(w) = lock(&self.watcher).as_mut() {
            w.sync(&paths);
        }
    }

    fn lastDir(&self) -> Option<PathBuf> {
        lock(&self.settings).lastDir()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    version: &'static str,
    settings: Settings,
    fonts: Vec<String>,
    palettes: Vec<&'static str>,
    view: SessionView,
    opened: Option<OpenResult>,
}

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpenResult {
    loaded: Vec<String>,
    errors: Vec<String>,
    project: Option<String>,
    /// Malformed rows/images skipped while opening a project.
    skipped: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WithView<T: Serialize> {
    view: SessionView,
    result: T,
}

fn fileName(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn isData(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| DATA_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

fn isProject(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("plot"))
}

/// Open data files and/or one project — the shared path for the Open
/// dialog, recent files, drag-and-drop, and the command line.
pub fn openPathsInner(state: &AppState, paths: &[PathBuf]) -> OpenResult {
    let mut result = OpenResult::default();
    if let Some(project) = paths.iter().find(|p| isProject(p)) {
        openProjectInto(state, project, &mut result);
    }
    let data: Vec<PathBuf> = paths.iter().filter(|p| isData(p)).cloned().collect();
    for p in paths.iter().filter(|p| !isData(p) && !isProject(p)) {
        result.errors.push(format!("{}\nUnsupported file type", p.display()));
    }
    if !data.is_empty() {
        let report = lock(&state.session).openFiles(&data);
        state.updateSettings(|s| {
            for p in data.iter().rev() {
                if p.exists() {
                    s.addRecent(p);
                }
            }
        });
        result.loaded = report.loaded;
        result.errors.extend(report.errors);
    }
    state.syncWatches();
    result
}

fn openProjectInto(state: &AppState, project: &Path, result: &mut OpenResult) {
    match lock(&state.session).openProject(project) {
        Ok(skipped) => {
            result.project = Some(fileName(project));
            result.skipped = skipped;
            state.updateSettings(|s| s.lastDir = project.parent().map(|d| d.display().to_string()));
        }
        Err(e) => result.errors.push(format!("{}\n{e}", project.display())),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BundledFontInfo {
    family: &'static str,
    bold: bool,
    italic: bool,
}

/// The fonts built into the engine, so the window draws the figure with
/// exactly the files its text was measured with.
#[tauri::command]
pub fn bundledFonts() -> Vec<BundledFontInfo> {
    BUNDLED_FONTS.iter().map(|f| BundledFontInfo { family: f.family, bold: f.bold, italic: f.italic }).collect()
}

/// One bundled font file, base64-encoded. WebKitGTK's IPC can hand raw
/// bodies to JS as a JSON number array, which is several times slower to
/// pass and decode than a string.
#[tauri::command]
pub fn fontData(index: usize) -> Result<String, String> {
    use base64::Engine;
    let font = BUNDLED_FONTS.get(index).ok_or("No such font")?;
    Ok(base64::engine::general_purpose::STANDARD.encode(font.data))
}

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> Bootstrap {
    let startup: Vec<PathBuf> = std::mem::take(&mut *lock(&state.startupPaths));
    let opened = (!startup.is_empty()).then(|| openPathsInner(&state, &startup));
    let fonts = lock(&state.session).fonts().families();
    Bootstrap {
        version: alekhyamCore::VERSION,
        settings: lock(&state.settings).clone(),
        fonts,
        palettes: alekhyamCore::color::PALETTE_NAMES.to_vec(),
        view: state.snapshot(),
        opened,
    }
}

#[tauri::command]
pub fn getState(state: State<'_, AppState>) -> SessionView {
    state.snapshot()
}

#[tauri::command]
pub fn commitDoc(state: State<'_, AppState>, doc: Document, undoable: bool, coalesceKey: Option<String>) -> SessionView {
    lock(&state.session).commit(doc, undoable, coalesceKey.as_deref());
    state.snapshot()
}

#[tauri::command]
pub fn undo(state: State<'_, AppState>) -> SessionView {
    lock(&state.session).undo();
    state.snapshot()
}

#[tauri::command]
pub fn redo(state: State<'_, AppState>) -> SessionView {
    lock(&state.session).redo();
    state.snapshot()
}

#[tauri::command]
pub async fn openDataFiles(app: AppHandle, state: State<'_, AppState>) -> Result<Option<WithView<OpenResult>>, String> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Open data file")
        .add_filter("Data files", &["csv", "txt", "npy", "npz", "CSV", "TXT"])
        .add_filter("Alekhyam project", &["plot"])
        .add_filter("All files", &["*"]);
    if let Some(d) = state.lastDir() {
        dialog = dialog.set_directory(d);
    }
    let Some(files) = dialog.blocking_pick_files() else { return Ok(None) };
    let paths: Vec<PathBuf> = files.into_iter().filter_map(|f| f.into_path().ok()).collect();
    let result = openPathsInner(&state, &paths);
    Ok(Some(WithView { view: state.snapshot(), result }))
}

#[tauri::command]
pub fn openPaths(state: State<'_, AppState>, paths: Vec<String>) -> WithView<OpenResult> {
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    let missing: Vec<&PathBuf> = paths.iter().filter(|p| !p.exists()).collect();
    if !missing.is_empty() {
        state.updateSettings(|s| s.recentFiles.retain(|r| !missing.iter().any(|m| Path::new(r) == m.as_path())));
    }
    let result = openPathsInner(&state, &paths);
    WithView { view: state.snapshot(), result }
}

#[tauri::command]
pub fn reloadAll(state: State<'_, AppState>) -> WithView<usize> {
    let n = lock(&state.session).reloadAll();
    WithView { view: state.snapshot(), result: n }
}

#[tauri::command]
pub fn clearFiles(state: State<'_, AppState>) -> SessionView {
    lock(&state.session).clearFiles();
    state.syncWatches();
    state.snapshot()
}

#[tauri::command]
pub fn addSeries(state: State<'_, AppState>) -> SessionView {
    lock(&state.session).addSeries();
    state.snapshot()
}

#[tauri::command]
pub fn addAllColumns(state: State<'_, AppState>) -> Result<WithView<usize>, String> {
    let n = lock(&state.session).addAllColumns()?;
    Ok(WithView { view: state.snapshot(), result: n })
}

#[tauri::command]
pub fn applyPalette(state: State<'_, AppState>, name: String) -> SessionView {
    lock(&state.session).applyPalette(&name);
    state.snapshot()
}

#[tauri::command]
pub fn addShape(state: State<'_, AppState>, kind: String, aspect: f64, at: Option<(f64, f64)>) -> Result<WithView<i64>, String> {
    let id = lock(&state.session).addShape(&kind, aspect, at)?;
    Ok(WithView { view: state.snapshot(), result: id })
}

/// The panel new layers go to.
#[tauri::command]
pub fn setActivePanel(state: State<'_, AppState>, id: i64) {
    lock(&state.session).setActivePanel(id);
}

/// Rows × columns with optional relative sizes; see `Session::setLayout`.
#[tauri::command]
pub fn setLayout(state: State<'_, AppState>, rows: usize, cols: usize, rowRatios: Vec<f64>, colRatios: Vec<f64>) -> SessionView {
    lock(&state.session).setLayout(rows, cols, rowRatios, colRatios);
    state.snapshot()
}

#[tauri::command]
pub fn splitPanel(state: State<'_, AppState>, id: i64, below: bool) -> WithView<Option<i64>> {
    let newId = lock(&state.session).splitPanel(id, below);
    WithView { view: state.snapshot(), result: newId }
}

#[tauri::command]
pub fn addInset(state: State<'_, AppState>, host: i64) -> WithView<Option<i64>> {
    let id = lock(&state.session).addInset(host);
    WithView { view: state.snapshot(), result: id }
}

#[tauri::command]
pub fn deletePanel(state: State<'_, AppState>, id: i64) -> SessionView {
    lock(&state.session).deletePanel(id);
    state.snapshot()
}

#[tauri::command]
pub fn duplicatePanel(state: State<'_, AppState>, id: i64, withLayers: bool) -> WithView<Option<i64>> {
    let newId = lock(&state.session).duplicatePanel(id, withLayers);
    WithView { view: state.snapshot(), result: newId }
}

/// Move a layer into another panel, at `index` in its stack (front if none).
#[tauri::command]
pub fn moveLayerToPanel(state: State<'_, AppState>, id: i64, panel: i64, index: Option<usize>) -> SessionView {
    lock(&state.session).moveLayerToPanel(id, panel, index);
    state.snapshot()
}

/// Restack a layer: `to` is "front", "back", "forward", "backward" or a
/// position counted from the back.
#[tauri::command]
pub fn moveLayer(state: State<'_, AppState>, id: i64, to: Value) -> Result<SessionView, String> {
    let to = match &to {
        Value::String(s) => LayerMove::parse(s),
        Value::Number(n) => n.as_u64().map(|i| LayerMove::To(i as usize)),
        _ => None,
    }
    .ok_or("Unknown layer move")?;
    lock(&state.session).moveLayer(id, to);
    Ok(state.snapshot())
}

#[tauri::command]
pub fn duplicateShape(state: State<'_, AppState>, id: i64) -> WithView<Option<i64>> {
    let newId = lock(&state.session).duplicateShape(id);
    WithView { view: state.snapshot(), result: newId }
}

#[tauri::command]
pub async fn importImage(app: AppHandle, state: State<'_, AppState>, aspect: f64) -> Result<Option<WithView<i64>>, String> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Import image")
        .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "gif"])
        .add_filter("All files", &["*"]);
    if let Some(d) = state.lastDir() {
        dialog = dialog.set_directory(d);
    }
    let Some(path) = dialog.blocking_pick_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let id = lock(&state.session).importImage(&bytes, Some(&path), aspect)?;
    state.updateSettings(|s| s.lastDir = path.parent().map(|d| d.display().to_string()));
    Ok(Some(WithView { view: state.snapshot(), result: id }))
}

#[tauri::command]
pub fn addComparison(state: State<'_, AppState>) -> SessionView {
    lock(&state.session).addComparison();
    state.snapshot()
}

#[tauri::command]
pub fn addFit(state: State<'_, AppState>) -> SessionView {
    lock(&state.session).addFit();
    state.snapshot()
}

#[tauri::command]
pub fn runFit(state: State<'_, AppState>, entry: FitLayer) -> Result<FitResult, String> {
    lock(&state.session).computeFit(&entry)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCheck {
    params: Vec<String>,
    columnsUsed: Vec<String>,
}

/// Live feedback for the fit editor: which names are parameters and which
/// are columns.
#[tauri::command]
pub fn checkModel(model: String, columns: Vec<String>) -> Result<ModelCheck, String> {
    let params = alekhyamCore::expr::extractParameters(&model, &columns)?;
    let parsed = alekhyamCore::expr::parse(&model)?;
    let (names, backticked) = alekhyamCore::expr::referencedNames(&parsed);
    let columnsUsed = columns.into_iter().filter(|c| names.contains(c) || backticked.contains(c)).collect();
    Ok(ModelCheck { params, columnsUsed })
}

#[tauri::command]
pub fn checkFilter(filter: String) -> Result<(), String> {
    Session::validateFilter(&filter)
}

#[tauri::command]
pub fn previewFormula(state: State<'_, AppState>, label: String, formula: String) -> Result<Vec<f64>, String> {
    lock(&state.session).previewFormula(&label, &formula).map(|v| v.into_iter().take(6).collect())
}

#[tauri::command]
pub fn addComputedColumn(state: State<'_, AppState>, label: String, name: String, formula: String, overwrite: bool) -> Result<SessionView, String> {
    lock(&state.session).addComputedColumn(&label, &name, &formula, overwrite)?;
    Ok(state.snapshot())
}

#[tauri::command]
pub fn columnStats(state: State<'_, AppState>, label: String) -> Vec<ColumnStats> {
    lock(&state.session).columnStats(&label)
}

#[tauri::command]
pub fn preview(state: State<'_, AppState>, label: String) -> Option<TablePreview> {
    lock(&state.session).preview(&label)
}

#[tauri::command]
/// Draw the figure. `have` lists the panel parts the window already shows;
/// those come back without their SVG.
pub fn render(state: State<'_, AppState>, widthPx: f64, heightPx: f64, transparent: bool, have: Option<Vec<String>>) -> RenderResult {
    lock(&state.session).renderFor(widthPx, heightPx, transparent, have.as_deref())
}

#[tauri::command]
pub fn hover(state: State<'_, AppState>, x: f64, y: f64) -> Option<HoverInfo> {
    lock(&state.session).hover(x, y)
}

/// Pan/zoom one panel (the window's active panel).
#[tauri::command]
pub fn setView(state: State<'_, AppState>, panel: i64, view: ViewOverride) {
    lock(&state.session).setView(panel, view);
}

#[tauri::command]
pub fn resetView(state: State<'_, AppState>) {
    lock(&state.session).resetView();
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    path: String,
    format: String,
    dpi: f64,
    transparent: bool,
    widthPx: f64,
    heightPx: f64,
    /// Export only this panel, alone on the page.
    #[serde(default)]
    panel: Option<i64>,
}

/// Save the figure. Relative names land in the last-used folder (or home),
/// and the extension always matches the format.
#[tauri::command]
pub fn exportPlot(app: AppHandle, state: State<'_, AppState>, request: ExportRequest) -> Result<String, String> {
    let format = ExportFormat::parse(&request.format).ok_or("Unknown export format")?;
    let raw = if request.path.trim().is_empty() { "plot".to_owned() } else { request.path.trim().to_owned() };
    let mut path = PathBuf::from(&raw);
    if path.is_relative() {
        let base = state.lastDir().or_else(|| app.path().document_dir().ok()).or_else(|| app.path().home_dir().ok()).unwrap_or_default();
        path = base.join(path);
    }
    if path.extension().and_then(|e| e.to_str()).is_none_or(|e| !e.eq_ignore_ascii_case(format.extension())) {
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "plot".into());
        path.set_file_name(format!("{stem}.{}", format.extension()));
    }
    let session = lock(&state.session);
    let bytes = match request.panel {
        Some(panel) => session.exportPanel(panel, request.widthPx, request.heightPx, request.transparent, format, request.dpi)?,
        None => session.exportFigure(request.widthPx, request.heightPx, request.transparent, format, request.dpi)?,
    };
    drop(session);
    alekhyamCore::project::writeAtomically(&path, &bytes)?;
    state.updateSettings(|s| {
        s.exportDpi = request.dpi;
        s.exportFormat = request.format.to_ascii_uppercase();
        s.exportTransparent = request.transparent;
        s.lastDir = path.parent().map(|d| d.display().to_string());
    });
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn pickExportPath(app: AppHandle, state: State<'_, AppState>, format: String, current: String) -> Result<Option<String>, String> {
    let format = ExportFormat::parse(&format).ok_or("Unknown export format")?;
    let ext = format.extension();
    let name = Path::new(&current).file_stem().map(|s| s.to_string_lossy().into_owned()).filter(|s| !s.is_empty()).unwrap_or_else(|| "plot".into());
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Choose save location")
        .add_filter(format!("{} file", ext.to_uppercase()), &[ext])
        .set_file_name(format!("{name}.{ext}"));
    if let Some(d) = state.lastDir() {
        dialog = dialog.set_directory(d);
    }
    Ok(dialog.blocking_save_file().and_then(|f| f.into_path().ok()).map(|p| p.display().to_string()))
}

#[tauri::command]
pub async fn exportData(app: AppHandle, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let csv = lock(&state.session).plottedDataCsv()?;
    let mut dialog = app.dialog().file().set_title("Export plotted data").add_filter("CSV files", &["csv"]).set_file_name("plot_data.csv");
    if let Some(d) = state.lastDir() {
        dialog = dialog.set_directory(d);
    }
    let Some(path) = dialog.blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    alekhyamCore::project::writeAtomically(&path, csv.as_bytes())?;
    Ok(Some(fileName(&path)))
}

/// Copy the figure as a 300 dpi image.
#[tauri::command]
pub fn copyPlot(app: AppHandle, state: State<'_, AppState>, widthPx: f64, heightPx: f64) -> Result<(), String> {
    let raster = lock(&state.session).rasterFigure(widthPx, heightPx, 300.0)?;
    copyImage(&app, &state, raster)
}

/// On Linux the image is offered by the window's own GTK connection: a
/// native client of the compositor, so it needs neither X11 nor a clipboard
/// protocol extension — and therefore works inside a sandbox.
#[cfg(target_os = "linux")]
fn copyImage(app: &AppHandle, _state: &AppState, raster: alekhyamCore::export::Raster) -> Result<(), String> {
    use gtk::{gdk, gdk_pixbuf, glib};
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let (w, h) = (raster.width as i32, raster.height as i32);
        let bytes = glib::Bytes::from_owned(raster.rgba);
        let pixbuf = gdk_pixbuf::Pixbuf::from_bytes(&bytes, gdk_pixbuf::Colorspace::Rgb, true, 8, w, h, w * 4);
        let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        clipboard.set_image(&pixbuf);
        // Hand a copy to a clipboard manager, if any, so it survives quitting.
        clipboard.store();
        let _ = tx.send(());
    })
    .map_err(|e| format!("Copy to clipboard failed: {e}"))?;
    rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|_| "Copy to clipboard timed out".to_owned())
}

#[cfg(not(target_os = "linux"))]
fn copyImage(_app: &AppHandle, state: &AppState, raster: alekhyamCore::export::Raster) -> Result<(), String> {
    let mut slot = lock(&state.clipboard);
    if slot.is_none() {
        *slot = Some(arboard::Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?);
    }
    let clipboard = slot.as_mut().ok_or("Clipboard unavailable")?;
    clipboard
        .set_image(arboard::ImageData {
            width: raster.width as usize,
            height: raster.height as usize,
            bytes: std::borrow::Cow::Owned(raster.rgba),
        })
        .map_err(|e| format!("Copy to clipboard failed: {e}"))
}

#[tauri::command]
pub async fn saveProject(app: AppHandle, state: State<'_, AppState>, saveAs: bool) -> Result<Option<WithView<String>>, String> {
    if !lock(&state.session).hasData() {
        return Err("Load data before saving a project".into());
    }
    // Save goes straight back to the open project; Save As always asks.
    let current = lock(&state.session).projectPath().map(Path::to_path_buf);
    if let (false, Some(path)) = (saveAs, current) {
        lock(&state.session).saveProject(&path)?;
        return Ok(Some(WithView { view: state.snapshot(), result: fileName(&path) }));
    }
    let mut dialog = app.dialog().file().set_title("Save project").add_filter("Alekhyam project", &["plot"]).set_file_name("project.plot");
    if let Some(d) = state.lastDir() {
        dialog = dialog.set_directory(d);
    }
    let Some(mut path) = dialog.blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    if path.extension().and_then(|e| e.to_str()).is_none_or(|e| !e.eq_ignore_ascii_case("plot")) {
        let name = format!("{}.plot", fileName(&path));
        path.set_file_name(name);
    }
    lock(&state.session).saveProject(&path)?;
    state.updateSettings(|s| s.lastDir = path.parent().map(|d| d.display().to_string()));
    Ok(Some(WithView { view: state.snapshot(), result: fileName(&path) }))
}

#[tauri::command]
pub async fn openProject(app: AppHandle, state: State<'_, AppState>) -> Result<Option<WithView<OpenResult>>, String> {
    let mut dialog = app.dialog().file().set_title("Open project").add_filter("Alekhyam project", &["plot"]).add_filter("All files", &["*"]);
    if let Some(d) = state.lastDir() {
        dialog = dialog.set_directory(d);
    }
    let Some(path) = dialog.blocking_pick_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    // Whatever its name, a file picked here is opened as a project.
    let mut result = OpenResult::default();
    openProjectInto(&state, &path, &mut result);
    state.syncWatches();
    Ok(Some(WithView { view: state.snapshot(), result }))
}

#[tauri::command]
pub async fn saveTemplate(app: AppHandle, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let mut dialog = app.dialog().file().set_title("Save template").add_filter("JSON", &["json"]).set_file_name("template.json");
    if let Some(d) = state.lastDir() {
        dialog = dialog.set_directory(d);
    }
    let Some(path) = dialog.blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    lock(&state.session).saveTemplate(&path)?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub async fn loadTemplate(app: AppHandle, state: State<'_, AppState>) -> Result<Option<WithView<String>>, String> {
    let mut dialog = app.dialog().file().set_title("Load template").add_filter("JSON", &["json"]).add_filter("All files", &["*"]);
    if let Some(d) = state.lastDir() {
        dialog = dialog.set_directory(d);
    }
    let Some(path) = dialog.blocking_pick_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    lock(&state.session).loadTemplate(&path)?;
    Ok(Some(WithView { view: state.snapshot(), result: fileName(&path) }))
}

#[tauri::command]
pub fn updateSettings(state: State<'_, AppState>, patch: Value) -> Settings {
    let merged = lock(&state.settings).merged(&patch);
    state.updateSettings(|s| *s = merged)
}

#[tauri::command]
pub fn clearRecent(state: State<'_, AppState>) -> Settings {
    state.updateSettings(|s| s.recentFiles.clear())
}

#[tauri::command]
pub fn quitApp(app: AppHandle) {
    app.exit(0);
}

/// Called by the watcher thread with a debounced batch of changed files.
pub fn onFilesChanged(app: &AppHandle, paths: Vec<PathBuf>) {
    let state = app.state::<AppState>();
    if !lock(&state.settings).liveReload {
        return;
    }
    let changed = {
        let mut session = lock(&state.session);
        paths.iter().filter(|p| p.exists() && session.reloadPath(p)).count()
    };
    if changed > 0 {
        let _ = app.emit("data-reloaded", changed);
    }
}

/// Files dropped on the window.
pub fn onFilesDropped(app: &AppHandle, paths: Vec<PathBuf>) {
    let state = app.state::<AppState>();
    let wanted: Vec<PathBuf> = paths.into_iter().filter(|p| isData(p) || isProject(p)).collect();
    if wanted.is_empty() {
        return;
    }
    let result = openPathsInner(&state, &wanted);
    let _ = app.emit("files-opened", result);
}
