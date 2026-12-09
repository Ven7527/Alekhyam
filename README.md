<div align="center">

<img src="ui/assets/alekhyam.svg" width="96" alt="Alekhyam icon"/>

# Alekhyam

**Turn a data file into a chart in seconds — no coding required.**

[![Version](https://img.shields.io/badge/version-0.1.0-2196F3.svg)](Cargo.toml)
[![Rust](https://img.shields.io/badge/core-Rust-dea584.svg)](https://www.rust-lang.org/)
[![Tauri 2](https://img.shields.io/badge/UI-Tauri%202-24c8db.svg)](https://tauri.app/)
[![License: MIT](https://img.shields.io/badge/license-MIT-2196F3.svg)](LICENSE)

</div>

Alekhyam is a desktop app for plotting data from CSV, TXT, NPY, or NPZ files. Open a file, pick which columns go on which axis, and you get a publication-quality chart — no writing code, no notebook. You can load several files at once, style each line or set of points on its own, fit any model to your data, compare series, and save the final chart as PNG, PDF, or SVG. Works on Linux, Windows, and macOS.

---

## Install

Alekhyam ships as a native installer per platform (`.deb` / `.AppImage` on Linux, `.msi` on Windows, `.dmg` on macOS), built with `cargo tauri build` as below. The installer adds Alekhyam to your applications menu and registers `.plot` project files so they open with a double-click.

### Flatpak (Linux)

```bash
./packaging/flatpak/build.sh     # builds from source, installs for you, writes target/flatpak/alekhyam.flatpak
flatpak run io.github.ven7527.alekhyam
```

The manifest (`packaging/flatpak/`) builds offline on the GNOME 51 runtime; re-run `generateCargoSources.py` (the script does it for you) whenever `Cargo.lock` changes. Share the single-file bundle with `flatpak install alekhyam.flatpak`.

### Build from source

You need [Rust](https://rustup.rs/) (stable) and the Tauri CLI:

```bash
cargo install tauri-cli --version "^2"
```

On Linux, also install the WebKitGTK development packages (Debian/Ubuntu: `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev`; see the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for other systems). Then:

```bash
cargo tauri dev            # run from source
cargo tauri build          # build installers into target/release/bundle/
cargo test --workspace     # run the test suite
src-tauri/tests/window/run.sh   # drive the real window through the interaction tests
```

No Node.js is needed: the window is plain HTML, CSS and JavaScript modules in `ui/`, served as-is.

---

## Quick start

1. **Open data…** (or drop files anywhere on the window). A first series is plotted for you.
2. Everything on the figure is a **layer** in the left column — series, fits, comparisons, lines, bands, text, shapes. Click one, or click it on the figure, and edit it in the **inspector** on the right. Click empty axes to edit the panel (labels, axes, legend); click the page margin to edit the figure (size, layout, font).
3. Add more with **Add** above the layers, the **+** next to any column, or right-click the figure.
4. **Export** (top right) saves PNG, PDF or SVG.

Press **Ctrl+K** to search every command, layer and recent file.

---

## The studio

- **Layers & inspector** — the figure as a tree: Figure › panels › layers, each panel's layers in drawing order (lower rows draw in front). Select to edit, drag to restack or onto another panel to move it there, eye to hide, lock to pin a shape. The inspector works at three levels — figure, panel, layer — with a breadcrumb; Esc goes one level up. Edits apply live and every change is undoable; a slider drag is one undo step.
- **Subplots** — the layout button in the top bar picks a grid (up to 4 × 4 by hovering, 6 × 6 in Figure › Layout) or a preset: side by side, stacked, 2 × 2, three stacked, main + residuals, main + inset. Split, inset, duplicate and delete panels from their right-click menu. Axes line up across rows and columns, panels are lettered (a), (b), … in reading order, and new layers go to the panel you last clicked (outlined). Export the whole figure or one panel on its own.
- **The figure is the canvas** — drag text, reference lines, metric labels, the legend and shapes (with snapping guides); resize and rotate shapes with handles; click a data point to select its series; hover for values; right-click to add things where you clicked.
- **Tool strip** — select, pan and zoom-to-rectangle tools, view history, reset view, copy to clipboard, and a live coordinate readout.
- **Data drawer** — the active file as a table, or per-column statistics, right under the figure.
- **Figure size** — fill the window, or set a fixed size in inches (journal single/double column and slide presets); the page scales to fit on screen and exports at its true size.
- **Command palette** (Ctrl+K), a welcome screen with recent files, toasts instead of a status bar, and dark, light or follow-system themes.

---

## What it can do

### Loading files
- Open **several files at once**, in any mix of formats:
  - **CSV / TXT** — the delimiter (comma, semicolon, tab, pipe, or runs of spaces) is detected for you.
  - **NPY** — a saved NumPy array. 1D arrays become one column; 2D arrays one column per array column; structured arrays use their field names.
  - **NPZ** — a NumPy archive; each array becomes its own column(s), named after the array.
- **Drag and drop** files straight onto the window.
- **Preview** each file's data (up to 1,000 rows) and see per-column **Stats**.
- **Recent files** remembers your last 8 files.
- **Dates** in ISO form (`2024-03-01`, `2024-03-01 14:30`) are recognised and plotted on a date axis with rotated labels.
- **Live reload** — edit a CSV in another program and the chart updates itself.

### New columns — a spreadsheet-style formula builder
**New column…** builds a column from a formula. Click a column to insert it, tap a function or operator, and watch the live preview:

```text
sqrt(x**2 + y**2)          # distance from origin
exp(-time / tau)           # exponential decay
pi * radius ** 2           # constants: pi, e
log(signal) / log(2)       # log, log10, log2, abs, floor, ceil, round, …
```

Formulas are parsed and evaluated by Alekhyam itself — they can only compute numbers, never run code.

### Series
- Mix columns from different files (same number of rows).
- **Line, Scatter, Histogram**, on the left or a second, right-hand Y axis.
- Drag layers to restack anything — a shape behind a series, a band in front of it; series also take that order in the legend; **show only this**, **duplicate**, **a series for every column**, and **palettes** to colour everything at once.
- Per series: colour, line style and width, markers and outlines, opacity, **error bars**, **rolling average**, **colour by column** (viridis), histogram bins, and a **row filter** such as `y > 0 and x < 5`.

### Axes, style and annotations
- Title and labels (blank for automatic, `#none` to hide), with math: `m$^2$`, `$\mu$s`, `$x_{max}$`.
- Limits, tick counts and sizes, any installed font, legend position or **drag the legend** anywhere; double-click a legend entry to hide that series.
- Grid, log scales, reversed axes, equal aspect, or a custom width : height box.
- **Reference lines** and **fill bands** — drag lines on the plot to move them.
- **Text annotations** in axes or data coordinates — drag them into place, with snapping to centres and edges.
- **Shapes & images** — rectangles, rounded rectangles, ellipses, triangles, pentagons, hexagons, stars, or an imported picture. Select to drag, resize with handles (**Ctrl** locks the aspect), rotate with the grip (**Ctrl** snaps to 15°); arrow keys nudge, **Delete** removes, **[ ]** change the stacking order.

### Advanced
- **Curve fit** — fit any model of `x` with free parameters (`a * exp(-b * x) + c`, `a / (1 + exp(-b * (x - c)))`, …). Other columns can appear as fixed data. You get each parameter ± 1σ, R², the fitted equation, and an optional overlay with the equation in the legend. Fitting uses Levenberg–Marquardt with the same uncertainty scaling as SciPy's `curve_fit`.
- **Compare series** — RMSD, MAE and MSE between any two columns, and stamp any of them onto the chart as a draggable label.

### Export
- **PNG** (with the DPI recorded in the file; 300 dpi by default), **PDF** (vector, fonts embedded), **SVG** (editable).
- Transparent background, copy to clipboard, and **export the plotted data** to CSV.
- Exactly what you see — the screen and every export come from the same renderer, at the figure's size.

### Everything else
- **Projects** — save everything (data, series, styles, shapes, images, fits) to one self-contained **`.plot`** file. Projects saved by earlier versions, including the Python one, open and look the same; they are saved in the current format from then on.
- **Templates** — save and reload your axis and style settings as JSON.
- **Undo / redo** — 100 steps covering every change to the chart.
- **Dark theme by default** (light and follow-system available); the chart itself always stays on white, the publishing convention.
- **Unsaved-changes** marker; Ctrl+S saves back to the open project.
- Built-in user guide (**F1**) and shortcuts sheet (**?**).

---

## Keyboard shortcuts

| Action | Shortcut |
|---|---|
| Search commands, layers, files | Ctrl+K |
| Open data / open project | Ctrl+O / Ctrl+Shift+O |
| Save / save as | Ctrl+S / Ctrl+Shift+S |
| Export / copy figure | Ctrl+E / Ctrl+Shift+C |
| Undo / redo | Ctrl+Z / Ctrl+Y |
| Delete / duplicate selection | Delete / Ctrl+D |
| Nudge selected shape or text | Arrow keys (Shift = bigger) |
| Bring forward / send backward | Ctrl+] / Ctrl+[ |
| Bring to front / send to back | ] / [ |
| Select / pan / zoom tool, reset view | V / H / Z, 0 |
| Toggle grid / legend, data table | G / L, Ctrl+J |
| User guide / all shortcuts | F1 / ? |

---

## How it's built

| Part | What it does |
|---|---|
| `crates/core` | The engine, in Rust: file loading, the formula language, curve fitting, statistics, the `.plot` format, the editing session with undo, and the figure renderer (SVG; PNG via resvg, PDF via svg2pdf). It bundles the DejaVu Serif and Sans fonts, so text is measured and drawn from the same files everywhere, the window included. Fully tested without a window. |
| `src-tauri` | The desktop shell: native dialogs, live reload, clipboard, settings, and the commands the window calls. |
| `ui` | The window — a canvas-first studio in plain HTML, CSS and JavaScript modules (no build step). It holds no state of its own: it shows what the engine sends and sends edits back. |

To render a project or data file to an image without opening the window:

```bash
cargo run -p alekhyam-core --example renderProject -- project.plot figure.pdf 300
```

---

## License

[MIT](LICENSE)
