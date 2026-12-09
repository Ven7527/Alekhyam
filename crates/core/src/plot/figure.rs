//! The figure renderer: a fully resolved [`FigureSpec`] in, SVG out.
//!
//! One renderer serves the screen and every export, so what you see is what
//! you save. The look follows the old matplotlib + SciencePlots setup: white
//! figure, heavy spines, inward major and minor ticks on all four sides,
//! serif type, tab10 colours. Geometry is computed in points with y pointing
//! down; the layout returned alongside the SVG is in screen pixels so the
//! window can hit-test and drag elements without re-deriving any of it.

use std::collections::HashMap;
use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use serde::Serialize;

use super::legend::{self, LegendEntry, LegendHandle, Obstacles};
use super::svg::{dashArray, esc, num, Marker, PathBuilder};
use super::text::{FontBook, FontWeight, RichText, TextExtent, TextStyle};
use super::ticks;
use crate::color::{colormap, Rgba};
use crate::stats;

pub const INK: Rgba = Rgba::rgb(0x1a, 0x1a, 0x1a);
const GRID: Rgba = Rgba::rgb(0xcc, 0xcc, 0xcc);
pub const SPINE_WIDTH: f64 = 2.5;
pub const LINE_MARKER_SIZE: f64 = 8.0;
const MARKER_EDGE_WIDTH: f64 = 1.4;
const MAJOR_TICK: (f64, f64) = (6.0, 1.25);
const MINOR_TICK: (f64, f64) = (3.0, 1.0);
const TICK_PAD: f64 = 3.5;
const LABEL_PAD: f64 = 4.0;
const TITLE_PAD: f64 = 6.0;
const FIGURE_PAD: f64 = 5.0;
const MARGIN: f64 = 0.05;
/// Screen pixels per point: the Python figure ran at 100 dpi.
pub const SCREEN_PX_PER_PT: f64 = 100.0 / 72.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesKind {
    Line,
    Scatter,
    Histogram,
}

#[derive(Clone, Debug)]
pub struct PlotSeries {
    pub id: Option<i64>,
    pub label: String,
    pub kind: SeriesKind,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub err: Option<Vec<f64>>,
    pub colorValues: Option<Vec<f64>>,
    pub color: Rgba,
    pub marker: Option<Marker>,
    pub linestyle: String,
    pub linewidth: f64,
    /// Scatter marker area in pt², like matplotlib's `s`.
    pub scatterSize: f64,
    pub alpha: f64,
    pub markerEdge: bool,
    pub rightAxis: bool,
    pub smoothWindow: Option<usize>,
    pub bins: usize,
    pub zorder: f64,
}

#[derive(Clone, Debug)]
pub struct RefLineSpec {
    pub id: i64,
    pub horizontal: bool,
    pub position: f64,
    pub color: Rgba,
    pub linestyle: String,
    pub linewidth: f64,
    pub alpha: f64,
    pub zorder: f64,
}

#[derive(Clone, Debug)]
pub struct FillSpec {
    pub horizontal: bool,
    pub start: f64,
    pub end: f64,
    pub color: Rgba,
    pub alpha: f64,
    pub label: String,
    pub zorder: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TextTag {
    Annotation(i64),
    Metric(i64, String),
    None,
}

#[derive(Clone, Debug)]
pub struct TextSpec {
    pub tag: TextTag,
    pub text: String,
    pub dataCoords: bool,
    pub x: f64,
    pub y: f64,
    pub fontSize: f64,
    pub weight: FontWeight,
    pub color: Rgba,
    pub rotation: f64,
    pub ha: String,
    pub va: String,
    pub zorder: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Rect,
    RoundRect,
    Ellipse,
    Triangle,
    Pentagon,
    Hexagon,
    Star,
    Image,
}

impl ShapeKind {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "rect" => ShapeKind::Rect,
            "roundrect" => ShapeKind::RoundRect,
            "ellipse" => ShapeKind::Ellipse,
            "triangle" => ShapeKind::Triangle,
            "pentagon" => ShapeKind::Pentagon,
            "hexagon" => ShapeKind::Hexagon,
            "star" => ShapeKind::Star,
            "image" => ShapeKind::Image,
            _ => return None,
        })
    }

    fn sides(&self) -> Option<usize> {
        match self {
            ShapeKind::Triangle => Some(3),
            ShapeKind::Pentagon | ShapeKind::Star => Some(5),
            ShapeKind::Hexagon => Some(6),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ShapeSpec {
    pub id: i64,
    pub kind: ShapeKind,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub angle: f64,
    pub stroke: Rgba,
    pub fill: Option<Rgba>,
    pub alpha: f64,
    pub linewidth: f64,
    pub zorder: f64,
    /// Base64 PNG for image shapes.
    pub image: Option<Arc<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LegendPos {
    Named(String),
    /// Lower-left corner in axes fractions (a dragged legend).
    At(f64, f64),
}

/// Where a panel sits on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanelPlace {
    /// Grid cell (row, column) spanning `rowSpan` × `colSpan` cells.
    Cell { row: usize, col: usize, rowSpan: usize, colSpan: usize },
    /// Inside panel `host` (an index into the panel list), at fractions of
    /// its cell with the origin bottom left.
    Inset { host: usize, x: f64, y: f64, w: f64, h: f64 },
}

/// The page's layout grid. Ratios are relative (empty = equal); gaps in pt.
#[derive(Clone, Debug, PartialEq)]
pub struct GridSpec {
    pub rows: usize,
    pub cols: usize,
    pub rowRatios: Vec<f64>,
    pub colRatios: Vec<f64>,
    pub hGap: f64,
    pub wGap: f64,
}

impl Default for GridSpec {
    fn default() -> Self {
        Self { rows: 1, cols: 1, rowRatios: Vec::new(), colRatios: Vec::new(), hGap: 0.0, wGap: 0.0 }
    }
}

/// A whole page: its size, the grid, and the panels on it.
#[derive(Clone, Debug)]
pub struct FigureSpec {
    pub widthPt: f64,
    pub heightPt: f64,
    pub fontFamily: String,
    pub transparent: bool,
    /// When set, draw an empty frame with this message instead of data.
    pub placeholder: Option<String>,
    pub grid: GridSpec,
    pub panels: Vec<PanelSpec>,
}

impl FigureSpec {
    pub fn placeholder(widthPt: f64, heightPt: f64, message: &str) -> Self {
        Self {
            widthPt,
            heightPt,
            fontFamily: super::text::DEFAULT_FAMILY.into(),
            transparent: false,
            placeholder: Some(message.to_owned()),
            grid: GridSpec::default(),
            panels: Vec::new(),
        }
    }
}

/// One set of axes and what is drawn on them, fully resolved. Each item's
/// `zorder` is its place in the drawing order; the grid and axes frame sit
/// below every layer and the legend above.
/// A panel's label, "(a)" and so on, at its top-left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelLabel {
    pub text: String,
    pub size: f64,
    pub bold: bool,
    /// Inside the axes' top-left corner rather than above it.
    pub inside: bool,
}

#[derive(Clone, Debug)]
pub struct PanelSpec {
    pub id: i64,
    /// Identifies everything this spec was built from, so a drawn panel can
    /// be reused while it stays the same; 0 means "do not cache".
    pub cacheKey: u64,
    pub place: PanelPlace,
    pub label: Option<PanelLabel>,
    /// Shown in the middle of a panel with nothing to draw (screen only).
    pub emptyHint: Option<String>,
    pub title: String,
    pub xLabel: String,
    pub yLabel: String,
    pub fontFamily: String,
    pub axisLabelSize: f64,
    pub titleSize: f64,
    pub legendSize: f64,
    pub xTickSize: f64,
    pub yTickSize: f64,
    pub xTickCount: usize,
    pub yTickCount: usize,
    pub xLog: bool,
    pub yLog: bool,
    pub reverseX: bool,
    pub reverseY: bool,
    pub equalAspect: bool,
    /// Axes height / width.
    pub boxAspect: Option<f64>,
    pub xLim: Option<(f64, f64)>,
    pub yLim: Option<(f64, f64)>,
    pub y2Lim: Option<(f64, f64)>,
    pub showGrid: bool,
    pub transparent: bool,
    pub showLegend: bool,
    pub legendPos: LegendPos,
    pub legendFrame: bool,
    pub xIsDate: bool,
    pub series: Vec<PlotSeries>,
    pub refLines: Vec<RefLineSpec>,
    pub fills: Vec<FillSpec>,
    pub texts: Vec<TextSpec>,
    pub shapes: Vec<ShapeSpec>,
}

impl PanelSpec {
    /// An empty panel with every setting at its default.
    pub fn blank(id: i64) -> Self {
        Self {
            id,
            cacheKey: 0,
            place: PanelPlace::Cell { row: 0, col: 0, rowSpan: 1, colSpan: 1 },
            label: None,
            emptyHint: None,
            title: String::new(),
            xLabel: String::new(),
            yLabel: String::new(),
            fontFamily: super::text::DEFAULT_FAMILY.into(),
            axisLabelSize: 10.0,
            titleSize: 12.0,
            legendSize: 10.0,
            xTickSize: 11.0,
            yTickSize: 11.0,
            xTickCount: 8,
            yTickCount: 8,
            xLog: false,
            yLog: false,
            reverseX: false,
            reverseY: false,
            equalAspect: false,
            boxAspect: None,
            xLim: None,
            yLim: None,
            y2Lim: None,
            showGrid: false,
            transparent: false,
            showLegend: true,
            legendPos: LegendPos::Named("best".into()),
            legendFrame: true,
            xIsDate: false,
            series: Vec::new(),
            refLines: Vec::new(),
            fills: Vec::new(),
            texts: Vec::new(),
            shapes: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    /// Output pixels per point — drives decimation of huge series.
    pub pxPerPt: f64,
    /// Tag draggable elements and size the SVG in pixels for the window.
    pub interactive: bool,
}

impl RenderOptions {
    pub fn screen() -> Self {
        Self { pxPerPt: SCREEN_PX_PER_PT, interactive: true }
    }

    pub fn export(dpi: f64) -> Self {
        Self { pxPerPt: dpi / 72.0, interactive: false }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }

    fn scaled(&self, k: f64) -> Rect {
        Rect { x0: self.x0 * k, y0: self.y0 * k, x1: self.x1 * k, y1: self.y1 * k }
    }
}

/// Maps data values to pixels along one axis (`min`/`max` are the view
/// limits in data units and may be reversed).
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct AxisMap {
    pub log: bool,
    pub min: f64,
    pub max: f64,
    pub p0: f64,
    pub p1: f64,
}

impl AxisMap {
    fn t(&self, v: f64) -> f64 {
        if self.log {
            if v > 0.0 { v.log10() } else { f64::NAN }
        } else {
            v
        }
    }

    pub fn toPixel(&self, v: f64) -> f64 {
        let (a, b) = (self.t(self.min), self.t(self.max));
        self.p0 + (self.t(v) - a) / (b - a) * (self.p1 - self.p0)
    }

    pub fn fromPixel(&self, p: f64) -> f64 {
        let (a, b) = (self.t(self.min), self.t(self.max));
        let t = a + (p - self.p0) / (self.p1 - self.p0) * (b - a);
        if self.log { 10f64.powf(t) } else { t }
    }

    fn scaled(&self, k: f64) -> AxisMap {
        AxisMap { p0: self.p0 * k, p1: self.p1 * k, ..*self }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HitRegion {
    /// annotation | metric | refline | legend | legendEntry
    pub kind: &'static str,
    pub id: Option<i64>,
    pub key: Option<String>,
    /// Polygon in pixels (rotated text boxes are not axis-aligned).
    pub poly: Vec<[f64; 2]>,
    pub dataCoords: bool,
    pub horizontal: bool,
}

/// Where one panel landed, in page pixels.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelLayout {
    pub id: i64,
    /// The panel's share of the page (its axes, labels and margins).
    pub cell: Rect,
    pub axes: Rect,
    pub x: AxisMap,
    pub y: AxisMap,
    pub y2: Option<AxisMap>,
    pub xIsDate: bool,
    pub hits: Vec<HitRegion>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FigureLayout {
    pub width: f64,
    pub height: f64,
    pub pxPerPt: f64,
    pub placeholder: bool,
    /// One entry per panel, in the order of the spec.
    pub panels: Vec<PanelLayout>,
}

impl FigureLayout {
    /// The panel under a page-pixel point (insets before their hosts).
    pub fn panelAt(&self, px: f64, py: f64) -> Option<&PanelLayout> {
        let inside = |r: &Rect| px >= r.x0 && px <= r.x1 && py >= r.y0 && py <= r.y1;
        self.panels.iter().rev().find(|p| inside(&p.cell))
    }
}

pub struct Rendered {
    pub svg: String,
    pub layout: FigureLayout,
    /// The SVG in pieces, for a window that patches only what changed:
    /// `head` is the opening tag and background; each part is one panel
    /// (its own defs and elements) with a key that changes whenever its
    /// drawing does. `svg` is head + parts + `</svg>`.
    pub head: String,
    pub parts: Vec<(u64, String)>,
}

/// Everything one axis needs once its view limits are known.
struct AxisTicks {
    majors: Vec<f64>,
    minors: Vec<f64>,
    labels: Vec<RichText>,
    offsetText: Option<RichText>,
}

fn buildTicks(lo: f64, hi: f64, log: bool, isDate: bool, count: usize) -> AxisTicks {
    let (a, b) = (lo.min(hi), lo.max(hi));
    let inView = |t: &f64| *t >= a - (b - a) * 1e-9 && *t <= b + (b - a) * 1e-9;
    if isDate {
        let (majors, pattern) = ticks::dateTicks(a, b);
        let labels = majors.iter().map(|&t| ticks::formatDate(t, pattern)).collect();
        return AxisTicks { majors, minors: Vec::new(), labels, offsetText: None };
    }
    if log {
        let majors = ticks::logMajors(a, b);
        if majors.len() >= 2 {
            let labels = majors.iter().map(|&t| ticks::logLabel(t)).collect();
            return AxisTicks { minors: ticks::logMinors(a, b), labels, majors, offsetText: None };
        }
        let majors: Vec<f64> = ticks::maxNLocator(a, b, count).into_iter().filter(|t| inView(t) && *t > 0.0).collect();
        let f = ticks::formatLinear(&majors, a, b);
        return AxisTicks { minors: ticks::logMinors(a, b), majors, labels: f.labels, offsetText: f.offsetText };
    }
    let all = ticks::maxNLocator(a, b, count);
    let majors: Vec<f64> = all.iter().copied().filter(inView).collect();
    let minors = ticks::autoMinor(&all, a, b);
    let f = ticks::formatLinear(&majors, a, b);
    AxisTicks { majors, minors, labels: f.labels, offsetText: f.offsetText }
}

/// Collects data extents along one axis, with matplotlib-style sticky edges.
#[derive(Default)]
struct Extent {
    lo: f64,
    hi: f64,
    any: bool,
    sticky: Vec<f64>,
}

impl Extent {
    fn new() -> Self {
        Self { lo: f64::INFINITY, hi: f64::NEG_INFINITY, any: false, sticky: Vec::new() }
    }

    fn add(&mut self, v: f64, log: bool) {
        if v.is_finite() && (!log || v > 0.0) {
            self.lo = self.lo.min(v);
            self.hi = self.hi.max(v);
            self.any = true;
        }
    }

    /// View limits with 5 % margins (in log space for log axes).
    fn view(&self, log: bool) -> (f64, f64) {
        if !self.any {
            return if log { (1.0, 10.0) } else { (0.0, 1.0) };
        }
        let t = |v: f64| if log { v.log10() } else { v };
        let inv = |v: f64| if log { 10f64.powf(v) } else { v };
        let (mut a, mut b) = (t(self.lo), t(self.hi));
        if a == b {
            // matplotlib's nonsingular expander
            let d = if a == 0.0 { 0.05 } else { 0.05 * a.abs() };
            a -= d;
            b += d;
            return (inv(a), inv(b));
        }
        let m = MARGIN * (b - a);
        let (mut lo, mut hi) = (inv(a - m), inv(b + m));
        for &s in &self.sticky {
            if self.lo >= s && lo < s {
                lo = s;
            }
            if self.hi <= s && hi > s {
                hi = s;
            }
        }
        (lo, hi)
    }
}

fn validLimits(lim: Option<(f64, f64)>, log: bool) -> Option<(f64, f64)> {
    lim.filter(|(a, b)| a.is_finite() && b.is_finite() && a != b && (!log || (*a > 0.0 && *b > 0.0)))
}

/// Drawn after every layer, whatever the stack holds.
const LEGEND_Z: f64 = 1e12;

/// Space between a panel's cell and its axes, in pt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Margins {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

/// The layout solver: every panel in a grid column gets the widest left
/// and right margins of the panels starting or ending there, and every
/// row the tallest top and bottom ones, so the axes line up across the
/// page as matplotlib's constrained layout does. Insets keep their own.
fn alignedMargins(spec: &FigureSpec, measured: &[Margins]) -> Vec<Option<Margins>> {
    let (rows, cols) = (spec.grid.rows.max(1), spec.grid.cols.max(1));
    let span = |p: &PanelSpec| match p.place {
        PanelPlace::Cell { row, col, rowSpan, colSpan } => {
            let (r0, c0) = (row.min(rows - 1), col.min(cols - 1));
            Some((r0, c0, (r0 + rowSpan.max(1)).min(rows) - 1, (c0 + colSpan.max(1)).min(cols) - 1))
        }
        PanelPlace::Inset { .. } => None,
    };
    let (mut left, mut right) = (vec![0.0f64; cols], vec![0.0f64; cols]);
    let (mut top, mut bottom) = (vec![0.0f64; rows], vec![0.0f64; rows]);
    for (p, m) in spec.panels.iter().zip(measured) {
        if let Some((r0, c0, r1, c1)) = span(p) {
            left[c0] = left[c0].max(m.left);
            right[c1] = right[c1].max(m.right);
            top[r0] = top[r0].max(m.top);
            bottom[r1] = bottom[r1].max(m.bottom);
        }
    }
    spec.panels
        .iter()
        .map(|p| span(p).map(|(r0, c0, r1, c1)| Margins { left: left[c0], right: right[c1], top: top[r0], bottom: bottom[r1] }))
        .collect()
}

/// Cell rectangles (pt) for each panel: grid cells first, then insets
/// inside their hosts.
pub fn panelCells(spec: &FigureSpec) -> Vec<Rect> {
    let g = &spec.grid;
    let (rows, cols) = (g.rows.max(1), g.cols.max(1));
    let edges = |n: usize, ratios: &[f64], total: f64, gap: f64| -> Vec<(f64, f64)> {
        let weights: Vec<f64> = (0..n).map(|i| ratios.get(i).copied().filter(|r| r.is_finite() && *r > 0.0).unwrap_or(1.0)).collect();
        let sum: f64 = weights.iter().sum();
        let usable = (total - gap * (n - 1) as f64).max(n as f64);
        let mut at = 0.0;
        weights
            .iter()
            .map(|w| {
                let size = usable * w / sum;
                let span = (at, at + size);
                at += size + gap;
                span
            })
            .collect()
    };
    let xs = edges(cols, &g.colRatios, spec.widthPt, g.wGap.max(0.0));
    let ys = edges(rows, &g.rowRatios, spec.heightPt, g.hGap.max(0.0));
    let mut cells = vec![Rect { x0: 0.0, y0: 0.0, x1: spec.widthPt, y1: spec.heightPt }; spec.panels.len()];
    for (i, p) in spec.panels.iter().enumerate() {
        if let PanelPlace::Cell { row, col, rowSpan, colSpan } = p.place {
            let (r0, c0) = (row.min(rows - 1), col.min(cols - 1));
            let (r1, c1) = ((r0 + rowSpan.max(1)).min(rows) - 1, (c0 + colSpan.max(1)).min(cols) - 1);
            cells[i] = Rect { x0: xs[c0].0, x1: xs[c1].1, y0: ys[r0].0, y1: ys[r1].1 };
        }
    }
    for (i, p) in spec.panels.iter().enumerate() {
        if let PanelPlace::Inset { host, x, y, w, h } = p.place {
            if let Some(hc) = cells.get(host).copied().filter(|_| host != i) {
                let (cw, ch) = (hc.width(), hc.height());
                cells[i] = Rect { x0: hc.x0 + x * cw, x1: hc.x0 + (x + w) * cw, y0: hc.y1 - (y + h) * ch, y1: hc.y1 - y * ch };
            }
        }
    }
    cells
}

/// Panels kept between renders for the window. An edit usually touches one
/// panel; the others are reused as drawn unless the layout around them
/// moved (their cell or their shared margins), which is part of the key.
#[derive(Default)]
pub struct RenderCache {
    measured: HashMap<u64, Margins>,
    drawn: HashMap<u64, PanelOutput>,
}

impl RenderCache {
    /// Old entries are dropped wholesale; a figure has a few dozen panels
    /// at most, so this only bounds memory across many edits.
    const LIMIT: usize = 512;

    fn trim(&mut self) {
        if self.measured.len() > Self::LIMIT {
            self.measured.clear();
        }
        if self.drawn.len() > Self::LIMIT {
            self.drawn.clear();
        }
    }
}

fn hashOf(parts: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

fn bits(r: &Rect) -> [u64; 4] {
    [r.x0.to_bits(), r.y0.to_bits(), r.x1.to_bits(), r.y1.to_bits()]
}

fn marginBits(m: Option<Margins>) -> Option<[u64; 4]> {
    m.map(|m| [m.left.to_bits(), m.right.to_bits(), m.top.to_bits(), m.bottom.to_bits()])
}

pub fn render(spec: &FigureSpec, fonts: &FontBook, opts: RenderOptions) -> Rendered {
    renderCached(spec, fonts, opts, None)
}

/// Render, reusing (and filling) `cache` for panels with a cache key.
pub fn renderCached(spec: &FigureSpec, fonts: &FontBook, opts: RenderOptions, mut cache: Option<&mut RenderCache>) -> Rendered {
    let (w, h) = (spec.widthPt, spec.heightPt);
    let k = opts.pxPerPt;
    let (sw, sh) = if opts.interactive { (num(w * k), num(h * k)) } else { (format!("{}pt", num(w)), format!("{}pt", num(h))) };
    let mut svg = String::with_capacity(4096);
    let _ = write!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" version="1.1" width="{sw}" height="{sh}" viewBox="0 0 {} {}" font-family="{}">"#,
        num(w), num(h), esc(&spec.fontFamily)
    );
    if !spec.transparent {
        let _ = write!(svg, r##"<rect width="{}" height="{}" fill="#ffffff"/>"##, num(w), num(h));
    }
    let head = svg;
    let mut layout = FigureLayout { width: w * k, height: h * k, pxPerPt: k, placeholder: spec.placeholder.is_some(), panels: Vec::new() };
    let mut parts: Vec<(u64, String)> = Vec::new();
    if let Some(message) = &spec.placeholder {
        let blank = PanelSpec { fontFamily: spec.fontFamily.clone(), ..PanelSpec::blank(0) };
        let mut r = Renderer::new(&blank, fonts, opts, w, h);
        r.runPlaceholder(message.clone());
        let out = r.finish(0, Rect { x0: 0.0, y0: 0.0, x1: w, y1: h });
        let key = hashOf(&out.part);
        parts.push((key, out.part));
        layout.panels.push(out.layout);
    } else {
        let cells = panelCells(spec);
        // Measure every panel first, then draw each with its row's and
        // column's margins. A lone panel keeps its own.
        let forced = if spec.panels.len() > 1 {
            let measured: Vec<Margins> = spec
                .panels
                .iter()
                .zip(&cells)
                .map(|(p, cell)| {
                    let key = hashOf((p.cacheKey, cell.width().to_bits(), cell.height().to_bits(), opts.pxPerPt.to_bits(), opts.interactive));
                    if p.cacheKey != 0 {
                        if let Some(m) = cache.as_ref().and_then(|c| c.measured.get(&key)) {
                            return *m;
                        }
                    }
                    let mut r = Renderer::new(p, fonts, opts, cell.width(), cell.height());
                    r.measureOnly = true;
                    r.run();
                    if let (Some(c), true) = (cache.as_deref_mut(), p.cacheKey != 0) {
                        c.measured.insert(key, r.measured);
                    }
                    r.measured
                })
                .collect();
            alignedMargins(spec, &measured)
        } else {
            vec![None]
        };
        for (i, ((p, cell), force)) in spec.panels.iter().zip(cells).zip(forced).enumerate() {
            let key = hashOf((p.cacheKey, i, bits(&cell), marginBits(force), opts.pxPerPt.to_bits(), opts.interactive));
            let cached = if p.cacheKey != 0 { cache.as_ref().and_then(|c| c.drawn.get(&key)).cloned() } else { None };
            let out = cached.unwrap_or_else(|| {
                let mut r = Renderer::new(p, fonts, opts, cell.width(), cell.height());
                r.forced = force;
                r.run();
                let out = r.finish(i, cell);
                if let (Some(c), true) = (cache.as_deref_mut(), p.cacheKey != 0) {
                    c.drawn.insert(key, out.clone());
                }
                out
            });
            // Uncached panels get a key from their content.
            let partKey = if p.cacheKey != 0 { key } else { hashOf(&out.part) };
            parts.push((partKey, out.part));
            layout.panels.push(out.layout);
        }
        if let Some(c) = cache {
            c.trim();
        }
    }
    let mut svg = String::with_capacity(head.len() + parts.iter().map(|(_, p)| p.len()).sum::<usize>() + 8);
    svg += &head;
    for (_, part) in &parts {
        svg += part;
    }
    svg.push_str("</svg>");
    Rendered { svg, layout, head, parts }
}

/// One panel's share of the page: its elements (already in drawing order
/// and in page coordinates), its defs, and where it landed.
#[derive(Clone)]
struct PanelOutput {
    /// `<g data-part>` holding the panel's defs and drawing, in page
    /// coordinates.
    part: String,
    layout: PanelLayout,
}

struct Element {
    zorder: f64,
    clip: bool,
    svg: String,
}

/// Draws one panel in its own coordinates: (0, 0) to (width, height) is
/// its cell, placed on the page afterwards.
struct Renderer<'a> {
    spec: &'a PanelSpec,
    width: f64,
    height: f64,
    /// Margins to use at least (the layout solver's), and those the panel
    /// asked for on its own; with `measureOnly` the run stops there.
    forced: Option<Margins>,
    measured: Margins,
    measureOnly: bool,
    fonts: &'a FontBook,
    opts: RenderOptions,
    elements: Vec<Element>,
    hits: Vec<HitRegion>,
    axes: Rect,
    x: AxisMap,
    y: AxisMap,
    y2: Option<AxisMap>,
    defs: String,
}

impl<'a> Renderer<'a> {
    fn new(spec: &'a PanelSpec, fonts: &'a FontBook, opts: RenderOptions, width: f64, height: f64) -> Self {
        let blank = AxisMap { log: false, min: 0.0, max: 1.0, p0: 0.0, p1: 1.0 };
        Self {
            spec,
            width,
            height,
            forced: None,
            measured: Margins::default(),
            measureOnly: false,
            fonts,
            opts,
            elements: Vec::new(),
            hits: Vec::new(),
            axes: Rect::default(),
            x: blank,
            y: blank,
            y2: None,
            defs: String::new(),
        }
    }

    fn style(&self, size: f64) -> TextStyle {
        TextStyle::new(&self.spec.fontFamily, size)
    }

    fn push(&mut self, zorder: f64, clip: bool, svg: String) {
        if !svg.is_empty() {
            self.elements.push(Element { zorder, clip, svg });
        }
    }

    fn run(&mut self) {
        let spec = self.spec;
        let twin = spec.series.iter().any(|s| s.rightAxis && s.kind != SeriesKind::Histogram);

        // ── Data extents → view limits ───────────────────────────────
        let (mut xe, mut ye, mut y2e) = (Extent::new(), Extent::new(), Extent::new());
        for s in &spec.series {
            if s.kind == SeriesKind::Histogram {
                let h = stats::histogram(&s.y, s.bins);
                for e in &h.edges {
                    xe.add(*e, spec.xLog);
                }
                for c in &h.counts {
                    ye.add(*c, spec.yLog);
                }
                ye.add(0.0, spec.yLog);
                ye.sticky.push(0.0);
                continue;
            }
            let target = if s.rightAxis && twin { &mut y2e } else { &mut ye };
            for (i, (&x, &y)) in s.x.iter().zip(&s.y).enumerate() {
                xe.add(x, spec.xLog);
                match s.err.as_ref().and_then(|e| e.get(i)).filter(|e| e.is_finite()) {
                    Some(e) => {
                        target.add(y - e.abs(), spec.yLog);
                        target.add(y + e.abs(), spec.yLog);
                    }
                    None => target.add(y, spec.yLog),
                }
            }
        }
        for f in &spec.fills {
            let e = if f.horizontal { &mut ye } else { &mut xe };
            let log = if f.horizontal { spec.yLog } else { spec.xLog };
            e.add(f.start, log);
            e.add(f.end, log);
        }
        for l in &spec.refLines {
            if l.horizontal {
                ye.add(l.position, spec.yLog);
            } else {
                xe.add(l.position, spec.xLog);
            }
        }
        let mut xView = validLimits(spec.xLim, spec.xLog).unwrap_or_else(|| xe.view(spec.xLog));
        let mut yView = validLimits(spec.yLim, spec.yLog).unwrap_or_else(|| ye.view(spec.yLog));
        let mut y2View = validLimits(spec.y2Lim, spec.yLog).unwrap_or_else(|| y2e.view(spec.yLog));
        let orient = |(a, b): (f64, f64), reverse: bool| {
            let (lo, hi) = (a.min(b), a.max(b));
            if reverse { (hi, lo) } else { (lo, hi) }
        };
        // A user-entered (or zoomed) range keeps its own direction; the
        // reverse toggle then flips whatever is in effect.
        let keepDir = |lim: Option<(f64, f64)>, view: (f64, f64), reverse: bool| match lim {
            Some((a, b)) if a > b => if reverse { (b, a) } else { (a, b) },
            _ => orient(view, reverse),
        };
        xView = keepDir(validLimits(spec.xLim, spec.xLog), xView, spec.reverseX);
        yView = keepDir(validLimits(spec.yLim, spec.yLog), yView, spec.reverseY);
        y2View = keepDir(validLimits(spec.y2Lim, spec.yLog), y2View, spec.reverseY);

        // ── Ticks and decorations → margins ──────────────────────────
        let mut xt = buildTicks(xView.0, xView.1, spec.xLog, spec.xIsDate, spec.xTickCount);
        let mut yt = buildTicks(yView.0, yView.1, spec.yLog, false, spec.yTickCount);
        let y2t = twin.then(|| buildTicks(y2View.0, y2View.1, spec.yLog, false, spec.yTickCount));

        let xStyle = self.style(spec.xTickSize);
        let yStyle = self.style(spec.yTickSize);
        let measureAll = |labels: &[RichText], st: &TextStyle| -> Vec<TextExtent> {
            labels.iter().map(|l| self.fonts.measure(l, st)).collect()
        };
        let xExt = measureAll(&xt.labels, &xStyle);
        let yExt = measureAll(&yt.labels, &yStyle);
        let y2Ext = y2t.as_ref().map(|t| measureAll(&t.labels, &yStyle)).unwrap_or_default();
        let rotateX = spec.xIsDate;
        let (sin30, cos30) = (0.5, 3f64.sqrt() / 2.0);
        let xLabelBlock = xExt
            .iter()
            .map(|e| if rotateX { e.width * sin30 + e.height() * cos30 } else { e.height() })
            .fold(0.0, f64::max);
        let yLabelWidth = yExt.iter().map(|e| e.width).fold(0.0, f64::max);
        let y2LabelWidth = y2Ext.iter().map(|e| e.width).fold(0.0, f64::max);

        let titleText = RichText::parse(&spec.title);
        let titleStyle = self.style(spec.titleSize);
        let titleExt = self.fonts.measure(&titleText, &titleStyle);
        let labelStyle = self.style(spec.axisLabelSize);
        let xLabelText = RichText::parse(&spec.xLabel);
        let yLabelText = RichText::parse(&spec.yLabel);
        let xLabelExt = self.fonts.measure(&xLabelText, &labelStyle);
        let yLabelExt = self.fonts.measure(&yLabelText, &labelStyle);
        let yOffsetExt = yt.offsetText.as_ref().map(|t| self.fonts.measure(t, &yStyle));
        let xOffsetExt = xt.offsetText.as_ref().map(|t| self.fonts.measure(t, &xStyle));

        let mut left = FIGURE_PAD + TICK_PAD + yLabelWidth;
        if !yLabelText.isEmpty() {
            left += LABEL_PAD + yLabelExt.height();
        }
        let mut right = FIGURE_PAD;
        if twin {
            right += TICK_PAD + y2LabelWidth;
        }
        let mut top = FIGURE_PAD;
        let mut topBlock = yExt.first().map_or(0.0, |e| e.height() / 2.0);
        if !titleText.isEmpty() {
            topBlock = topBlock.max(TITLE_PAD + titleExt.height());
        }
        if let Some(e) = yOffsetExt {
            topBlock = topBlock.max(e.height() + 3.0);
        }
        let label = spec.label.as_ref().map(|l| {
            let text = RichText::parse(&l.text);
            let style = TextStyle { weight: if l.bold { FontWeight::Bold } else { FontWeight::Normal }, ..self.style(l.size) };
            let ext = self.fonts.measure(&text, &style);
            (l.inside, text, style, ext)
        });
        if let Some((false, _, _, ext)) = &label {
            topBlock = topBlock.max(ext.height() + 2.0);
        }
        top += topBlock;
        let mut bottom = FIGURE_PAD + TICK_PAD + xLabelBlock;
        let mut belowTicks = 0.0f64;
        if !xLabelText.isEmpty() {
            belowTicks = belowTicks.max(LABEL_PAD + xLabelExt.height());
        }
        if let Some(e) = xOffsetExt {
            belowTicks = belowTicks.max(LABEL_PAD + e.height());
        }
        bottom += belowTicks;
        if yExt.first().is_some() {
            bottom = bottom.max(FIGURE_PAD + yExt[0].height() / 2.0);
        }

        // Tick labels at the ends of the x axis can overhang the axes; give
        // them room (first pass sizes the axes, second checks the ends).
        let width = self.width;
        let height = self.height;
        for _ in 0..2 {
            let axW = (width - left - right).max(10.0);
            let xm = AxisMap { log: spec.xLog, min: xView.0, max: xView.1, p0: left, p1: left + axW };
            for (t, e) in xt.majors.iter().zip(&xExt) {
                let p = xm.toPixel(*t);
                if rotateX {
                    let reach = e.width * cos30 + e.height() * sin30 * 0.5;
                    left = left.max(FIGURE_PAD + reach - (p - left));
                } else {
                    left = left.max(FIGURE_PAD + e.width / 2.0 - (p - left));
                    right = right.max(FIGURE_PAD + e.width / 2.0 - (left + axW - p));
                }
            }
        }

        self.measured = Margins { left, right, top, bottom };
        if self.measureOnly {
            return;
        }
        if let Some(f) = self.forced {
            left = left.max(f.left);
            right = right.max(f.right);
            top = top.max(f.top);
            bottom = bottom.max(f.bottom);
        }
        // In a cell too small for its decorations, squeeze the margins so
        // the axes keep some size and stay inside the cell (labels may then
        // overlap, which beats spilling into the neighbouring panel).
        let squeeze = |a: &mut f64, b: &mut f64, room: f64| {
            let keep = (room * 0.3).min(40.0);
            if *a + *b > room - keep && *a + *b > 0.0 {
                let k = ((room - keep) / (*a + *b)).max(0.0);
                *a *= k;
                *b *= k;
            }
        };
        squeeze(&mut left, &mut right, self.width);
        squeeze(&mut top, &mut bottom, self.height);

        let mut axes = Rect {
            x0: left,
            y0: top,
            x1: (width - right).max(left + 1.0),
            y1: (height - bottom).max(top + 1.0),
        };
        if let Some(r) = spec.boxAspect.filter(|r| r.is_finite() && *r > 0.0) {
            let (w, h) = (axes.width(), axes.height());
            if h / w > r {
                let nh = w * r;
                axes.y0 += (h - nh) / 2.0;
                axes.y1 = axes.y0 + nh;
            } else {
                let nw = h / r;
                axes.x0 += (w - nw) / 2.0;
                axes.x1 = axes.x0 + nw;
            }
        }

        // ── Equal aspect: widen the data range of the tighter axis ───
        if spec.equalAspect && !spec.xLog && !spec.yLog {
            let xs = (xView.1 - xView.0).abs() / axes.width();
            let ys = (yView.1 - yView.0).abs() / axes.height();
            let expand = |(a, b): (f64, f64), scale: f64, len: f64| {
                let c = (a + b) / 2.0;
                let half = scale * len / 2.0;
                if a <= b { (c - half, c + half) } else { (c + half, c - half) }
            };
            if xs > ys {
                yView = expand(yView, xs, axes.height());
                yt = buildTicks(yView.0, yView.1, false, false, spec.yTickCount);
            } else if ys > xs {
                xView = expand(xView, ys, axes.width());
                xt = buildTicks(xView.0, xView.1, false, spec.xIsDate, spec.xTickCount);
            }
        }

        self.axes = axes;
        self.x = AxisMap { log: spec.xLog, min: xView.0, max: xView.1, p0: axes.x0, p1: axes.x1 };
        self.y = AxisMap { log: spec.yLog, min: yView.0, max: yView.1, p0: axes.y1, p1: axes.y0 };
        self.y2 = twin.then_some(AxisMap { log: spec.yLog, min: y2View.0, max: y2View.1, p0: axes.y1, p1: axes.y0 });

        // ── Background, grid, ticks, spines, labels ──────────────────
        if !spec.transparent {
            self.push(f64::NEG_INFINITY, false, format!(
                r##"<rect x="{}" y="{}" width="{}" height="{}" fill="#ffffff"/>"##,
                num(axes.x0), num(axes.y0), num(axes.width()), num(axes.height())
            ));
        }
        if spec.showGrid {
            self.drawGrid(&xt.majors, &yt.majors);
        }
        self.drawTicks(&xt, &yt, y2t.as_ref());
        self.drawTickLabels(&xt, &xExt, &yt, y2t.as_ref(), rotateX);
        self.push(2.5, false, format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linejoin="miter"/>"#,
            num(axes.x0), num(axes.y0), num(axes.width()), num(axes.height()), INK.hex(), num(SPINE_WIDTH)
        ));

        let mut labels = String::new();
        if !titleText.isEmpty() {
            labels += &self.textSvg(
                (axes.x0 + axes.x1) / 2.0, axes.y0 - TITLE_PAD, &titleText, &titleStyle, INK, 1.0, "center", "baseline", 0.0, "",
            );
        }
        let xLabelTop = axes.y1 + TICK_PAD + xLabelBlock + LABEL_PAD;
        if !xLabelText.isEmpty() {
            labels += &self.textSvg((axes.x0 + axes.x1) / 2.0, xLabelTop, &xLabelText, &labelStyle, INK, 1.0, "center", "top", 0.0, "");
        }
        if let Some(t) = &xt.offsetText {
            labels += &self.textSvg(axes.x1, xLabelTop, t, &xStyle, INK, 1.0, "right", "top", 0.0, "");
        }
        if !yLabelText.isEmpty() {
            let yLabelWidth = yt.labels.iter().map(|l| self.fonts.measure(l, &yStyle).width).fold(0.0, f64::max);
            let xRight = axes.x0 - TICK_PAD - yLabelWidth - LABEL_PAD;
            labels += &self.textSvg(xRight, (axes.y0 + axes.y1) / 2.0, &yLabelText, &labelStyle, INK, 1.0, "center", "bottom", 90.0, "");
        }
        if let Some(t) = &yt.offsetText {
            labels += &self.textSvg(axes.x0, axes.y0 - 3.0, t, &yStyle, INK, 1.0, "left", "bottom", 0.0, "");
        }
        if let Some(t) = y2t.as_ref().and_then(|t| t.offsetText.as_ref()) {
            labels += &self.textSvg(axes.x1, axes.y0 - 3.0, t, &yStyle, INK, 1.0, "right", "bottom", 0.0, "");
        }
        self.push(3.0, false, labels);
        if let Some((inside, text, style, _)) = &label {
            // Outside sits in the cell's top-left corner, above the tick
            // labels; inside tucks into the axes and draws over the data.
            let pad = 0.4 * style.size;
            let (x, y, z) = if *inside { (axes.x0 + pad, axes.y0 + pad, LEGEND_Z - 1.0) } else { (FIGURE_PAD, FIGURE_PAD, 3.0) };
            let svg = self.textSvg(x, y, text, style, INK, 1.0, "left", "top", 0.0, "");
            self.push(z, false, svg);
        }
        if let (Some(hint), true) = (&spec.emptyHint, self.opts.interactive) {
            let svg = self.textSvg(
                (axes.x0 + axes.x1) / 2.0, (axes.y0 + axes.y1) / 2.0, &RichText::plain(hint), &self.style(11.0), INK, 0.45, "center", "center", 0.0, "",
            );
            self.push(3.0, false, svg);
        }

        // ── Artists ──────────────────────────────────────────────────
        for f in &spec.fills {
            self.drawFill(f);
        }
        for l in &spec.refLines {
            self.drawRefLine(l);
        }
        for s in &spec.series {
            self.drawSeries(s);
        }
        for t in &spec.texts {
            self.drawText(t);
        }
        for s in &spec.shapes {
            self.drawShape(s);
        }
        if spec.showLegend {
            self.drawLegend();
        }
    }

    fn runPlaceholder(&mut self, message: String) {
        let spec = self.spec;
        let pad = FIGURE_PAD + 4.0;
        let axes = Rect { x0: pad, y0: pad, x1: (self.width - pad).max(pad + 10.0), y1: (self.height - pad).max(pad + 10.0) };
        self.axes = axes;
        self.x = AxisMap { log: false, min: 0.0, max: 1.0, p0: axes.x0, p1: axes.x1 };
        self.y = AxisMap { log: false, min: 0.0, max: 1.0, p0: axes.y1, p1: axes.y0 };
        self.push(f64::NEG_INFINITY, false, format!(
            r##"<rect x="{}" y="{}" width="{}" height="{}" fill="#ffffff"/>"##,
            num(axes.x0), num(axes.y0), num(axes.width()), num(axes.height())
        ));
        self.push(2.5, false, format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" fill="none" stroke="{}" stroke-width="{}"/>"#,
            num(axes.x0), num(axes.y0), num(axes.width()), num(axes.height()), INK.hex(), num(SPINE_WIDTH)
        ));
        let style = TextStyle::new(&spec.fontFamily, 12.0);
        let svg = self.textSvg(
            (axes.x0 + axes.x1) / 2.0, (axes.y0 + axes.y1) / 2.0, &RichText::plain(&message), &style, INK, 0.55, "center", "center", 0.0, "",
        );
        self.push(3.0, false, svg);
    }

    /// Sort the elements into drawing order and place the panel on the
    /// page at `cell`. `index` keeps clip-path ids unique across panels.
    fn finish(self, index: usize, cell: Rect) -> PanelOutput {
        let spec = self.spec;
        let mut elements = self.elements;
        elements.sort_by(|a, b| a.zorder.total_cmp(&b.zorder));
        let clipId = if index == 0 { "axesClip".to_owned() } else { format!("axesClip{index}") };
        let a = self.axes;
        let defs = format!(
            r#"<clipPath id="{clipId}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath>{}"#,
            num(a.x0), num(a.y0), num(a.width()), num(a.height()), self.defs
        );
        let (ox, oy) = (cell.x0, cell.y0);
        let shifted = ox != 0.0 || oy != 0.0;
        let mut body = String::with_capacity(elements.iter().map(|e| e.svg.len()).sum::<usize>() + 256);
        if shifted {
            let _ = write!(body, r#"<g transform="translate({} {})">"#, num(ox), num(oy));
        }
        // Consecutive clipped elements share one clip group.
        let mut inClip = false;
        for e in &elements {
            if e.clip != inClip {
                if e.clip {
                    let _ = write!(body, r#"<g clip-path="url(#{clipId})">"#);
                } else {
                    body.push_str("</g>");
                }
                inClip = e.clip;
            }
            body.push_str(&e.svg);
        }
        if inClip {
            body.push_str("</g>");
        }
        if shifted {
            body.push_str("</g>");
        }

        // The layout is in page pixels.
        let k = self.opts.pxPerPt;
        let place = |r: Rect| Rect { x0: r.x0 + ox, x1: r.x1 + ox, y0: r.y0 + oy, y1: r.y1 + oy }.scaled(k);
        let horizontal = |m: AxisMap| AxisMap { p0: m.p0 + ox, p1: m.p1 + ox, ..m }.scaled(k);
        let vertical = |m: AxisMap| AxisMap { p0: m.p0 + oy, p1: m.p1 + oy, ..m }.scaled(k);
        let layout = PanelLayout {
            id: spec.id,
            cell: cell.scaled(k),
            axes: place(a),
            x: horizontal(self.x),
            y: vertical(self.y),
            y2: self.y2.map(vertical),
            xIsDate: spec.xIsDate,
            hits: self
                .hits
                .into_iter()
                .map(|mut h| {
                    for p in &mut h.poly {
                        p[0] = (p[0] + ox) * k;
                        p[1] = (p[1] + oy) * k;
                    }
                    h
                })
                .collect(),
        };
        let part = format!("<g data-part=\"{index}\"><defs>{defs}</defs>{body}</g>");
        PanelOutput { part, layout }
    }

    // ── Axis furniture ───────────────────────────────────────────────

    fn drawGrid(&mut self, xMajors: &[f64], yMajors: &[f64]) {
        let a = self.axes;
        let mut p = PathBuilder::default();
        for &t in xMajors {
            let x = self.x.toPixel(t);
            p.moveTo(x, a.y0);
            p.lineTo(x, a.y1);
        }
        for &t in yMajors {
            let y = self.y.toPixel(t);
            p.moveTo(a.x0, y);
            p.lineTo(a.x1, y);
        }
        let lw = 0.8;
        self.push(1.5, true, format!(
            r#"<path d="{}" fill="none" stroke="{}" stroke-opacity="0.5" stroke-width="{}" stroke-dasharray="{}"/>"#,
            p.d, GRID.hex(), num(lw), dashArray("--", lw).unwrap_or_default()
        ));
    }

    fn drawTicks(&mut self, xt: &AxisTicks, yt: &AxisTicks, y2t: Option<&AxisTicks>) {
        let a = self.axes;
        let mut major = PathBuilder::default();
        let mut minor = PathBuilder::default();
        let xTicks = |p: &mut PathBuilder, ticks: &[f64], len: f64, x: &AxisMap| {
            for &t in ticks {
                let px = x.toPixel(t);
                if !(a.x0 - 0.01..=a.x1 + 0.01).contains(&px) {
                    continue;
                }
                p.moveTo(px, a.y1);
                p.lineTo(px, a.y1 - len);
                p.moveTo(px, a.y0);
                p.lineTo(px, a.y0 + len);
            }
        };
        xTicks(&mut major, &xt.majors, MAJOR_TICK.0, &self.x);
        xTicks(&mut minor, &xt.minors, MINOR_TICK.0, &self.x);
        // With a twin axis the left ticks belong to the primary axis and the
        // right ticks to the secondary — as with matplotlib's twinx.
        let yTicks = |p: &mut PathBuilder, ticks: &[f64], len: f64, y: &AxisMap, leftSide: bool, rightSide: bool| {
            for &t in ticks {
                let py = y.toPixel(t);
                if !(a.y0 - 0.01..=a.y1 + 0.01).contains(&py) {
                    continue;
                }
                if leftSide {
                    p.moveTo(a.x0, py);
                    p.lineTo(a.x0 + len, py);
                }
                if rightSide {
                    p.moveTo(a.x1, py);
                    p.lineTo(a.x1 - len, py);
                }
            }
        };
        let twin = y2t.is_some();
        yTicks(&mut major, &yt.majors, MAJOR_TICK.0, &self.y, true, !twin);
        yTicks(&mut minor, &yt.minors, MINOR_TICK.0, &self.y, true, !twin);
        if let (Some(t2), Some(y2)) = (y2t, self.y2) {
            yTicks(&mut major, &t2.majors, MAJOR_TICK.0, &y2, false, true);
            yTicks(&mut minor, &t2.minors, MINOR_TICK.0, &y2, false, true);
        }
        let mut svg = String::new();
        for (p, (_, w)) in [(major, MAJOR_TICK), (minor, MINOR_TICK)] {
            if !p.isEmpty() {
                let _ = write!(svg, r#"<path d="{}" fill="none" stroke="{}" stroke-width="{}"/>"#, p.d, INK.hex(), num(w));
            }
        }
        self.push(1.5, false, svg);
    }

    fn drawTickLabels(&mut self, xt: &AxisTicks, xExt: &[TextExtent], yt: &AxisTicks, y2t: Option<&AxisTicks>, rotateX: bool) {
        let a = self.axes;
        let xStyle = self.style(self.spec.xTickSize);
        let yStyle = self.style(self.spec.yTickSize);
        let mut svg = String::new();
        for (i, (t, label)) in xt.majors.iter().zip(&xt.labels).enumerate() {
            let px = self.x.toPixel(*t);
            if rotateX {
                let _ = xExt.get(i);
                svg += &self.textSvg(px, a.y1 + TICK_PAD, label, &xStyle, INK, 1.0, "right", "top", 30.0, "");
            } else {
                svg += &self.textSvg(px, a.y1 + TICK_PAD, label, &xStyle, INK, 1.0, "center", "top", 0.0, "");
            }
        }
        for (t, label) in yt.majors.iter().zip(&yt.labels) {
            let py = self.y.toPixel(*t);
            svg += &self.textSvg(a.x0 - TICK_PAD, py, label, &yStyle, INK, 1.0, "right", "center", 0.0, "");
        }
        if let (Some(t2), Some(y2)) = (y2t, self.y2) {
            for (t, label) in t2.majors.iter().zip(&t2.labels) {
                let py = y2.toPixel(*t);
                svg += &self.textSvg(a.x1 + TICK_PAD, py, label, &yStyle, INK, 1.0, "left", "center", 0.0, "");
            }
        }
        self.push(1.5, false, svg);
    }

    /// SVG for a (possibly rotated, possibly rich) text anchored at (x, y).
    #[allow(clippy::too_many_arguments)]
    fn textSvg(
        &self, x: f64, y: f64, text: &RichText, style: &TextStyle, color: Rgba, opacity: f64,
        ha: &str, va: &str, rotation: f64, extraAttrs: &str,
    ) -> String {
        if text.isEmpty() {
            return String::new();
        }
        let ext = self.fonts.measure(text, style);
        let dy = baselineOffset(&ext, va);
        let anchor = match ha {
            "left" => "start",
            "right" => "end",
            _ => "middle",
        };
        let mut out = String::new();
        let transform = if rotation != 0.0 {
            format!(r#" transform="translate({} {}) rotate({})""#, num(x), num(y), num(-rotation))
        } else {
            format!(r#" transform="translate({} {})""#, num(x), num(y))
        };
        let _ = write!(
            out,
            r#"<text{transform} y="{}" font-size="{}" font-weight="{}" fill="{}"{} text-anchor="{anchor}" xml:space="preserve"{extraAttrs}>"#,
            num(dy),
            num(style.size),
            style.weight.svgValue(),
            color.hex(),
            if opacity < 1.0 || color.a < 1.0 { format!(r#" fill-opacity="{}""#, num3(opacity * color.a)) } else { String::new() },
        );
        let mut prevRise = 0.0;
        for run in &text.runs {
            let mut attrs = String::new();
            if run.scale != 1.0 {
                let _ = write!(attrs, r#" font-size="{}""#, num(style.size * run.scale));
            }
            if run.italic {
                attrs.push_str(r#" font-style="italic""#);
            }
            if run.rise != prevRise {
                let _ = write!(attrs, r#" dy="{}""#, num(-(run.rise - prevRise) * style.size));
                prevRise = run.rise;
            }
            if attrs.is_empty() {
                out.push_str(&esc(&run.text));
            } else {
                let _ = write!(out, "<tspan{attrs}>{}</tspan>", esc(&run.text));
            }
        }
        out.push_str("</text>");
        out
    }

    /// Corners of a text's box in pt, for hit-testing.
    fn textBox(&self, x: f64, y: f64, text: &RichText, style: &TextStyle, ha: &str, va: &str, rotation: f64) -> Vec<[f64; 2]> {
        let ext = self.fonts.measure(text, style);
        let left = match ha {
            "left" => 0.0,
            "right" => -ext.width,
            _ => -ext.width / 2.0,
        };
        let base = baselineOffset(&ext, va);
        let (top, bottom) = (base - ext.ascent, base + ext.descent);
        let (s, c) = (-rotation.to_radians()).sin_cos();
        [[left, top], [left + ext.width, top], [left + ext.width, bottom], [left, bottom]]
            .iter()
            .map(|[px, py]| [x + px * c - py * s, y + px * s + py * c])
            .collect()
    }

    // ── Artists ──────────────────────────────────────────────────────

    fn yMapFor(&self, rightAxis: bool) -> AxisMap {
        if rightAxis { self.y2.unwrap_or(self.y) } else { self.y }
    }

    fn drawFill(&mut self, f: &FillSpec) {
        let a = self.axes;
        let (x0, y0, x1, y1) = if f.horizontal {
            let (p, q) = (self.y.toPixel(f.start), self.y.toPixel(f.end));
            (a.x0, p.min(q), a.x1, p.max(q))
        } else {
            let (p, q) = (self.x.toPixel(f.start), self.x.toPixel(f.end));
            (p.min(q), a.y0, p.max(q), a.y1)
        };
        if ![x0, y0, x1, y1].iter().all(|v| v.is_finite()) {
            return;
        }
        self.push(f.zorder, true, format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}" fill-opacity="{}"/>"#,
            num(x0), num(y0), num(x1 - x0), num(y1 - y0), f.color.hex(), num3(f.alpha * f.color.a)
        ));
    }

    fn drawRefLine(&mut self, l: &RefLineSpec) {
        let a = self.axes;
        let mut p = PathBuilder::default();
        let pos = if l.horizontal { self.y.toPixel(l.position) } else { self.x.toPixel(l.position) };
        if !pos.is_finite() {
            return;
        }
        if l.horizontal {
            p.moveTo(a.x0, pos);
            p.lineTo(a.x1, pos);
        } else {
            p.moveTo(pos, a.y0);
            p.lineTo(pos, a.y1);
        }
        let tag = if self.opts.interactive { format!(r#" data-ref="{}""#, l.id) } else { String::new() };
        let svg = format!(
            r#"<g{tag}><path d="{}" fill="none" stroke="{}" stroke-opacity="{}" stroke-width="{}"{}/></g>"#,
            p.d, l.color.hex(), num3(l.alpha * l.color.a), num(l.linewidth), dashAttr(&l.linestyle, l.linewidth)
        );
        self.push(l.zorder, true, svg);
        let k = 6.0 / SCREEN_PX_PER_PT; // matplotlib picker radius: 6 px
        let poly = if l.horizontal {
            vec![[a.x0, pos - k], [a.x1, pos - k], [a.x1, pos + k], [a.x0, pos + k]]
        } else {
            vec![[pos - k, a.y0], [pos + k, a.y0], [pos + k, a.y1], [pos - k, a.y1]]
        };
        self.hits.push(HitRegion { kind: "refline", id: Some(l.id), key: None, poly, dataCoords: true, horizontal: l.horizontal });
    }

    fn drawSeries(&mut self, s: &PlotSeries) {
        let ym = self.yMapFor(s.rightAxis);
        let xm = self.x;
        let alpha = s.alpha.clamp(0.0, 1.0);
        let color = s.color.hex();
        let mut svg = String::new();

        if s.kind == SeriesKind::Histogram {
            let h = stats::histogram(&s.y, s.bins);
            let base = ym.toPixel(if self.spec.yLog { ym.min.min(ym.max) } else { 0.0 });
            let mut p = PathBuilder::default();
            for (i, c) in h.counts.iter().enumerate() {
                let (x0, x1) = (xm.toPixel(h.edges[i]), xm.toPixel(h.edges[i + 1]));
                let top = ym.toPixel(*c);
                if ![x0, x1, top, base].iter().all(|v| v.is_finite()) || *c == 0.0 {
                    continue;
                }
                p.moveTo(x0, base);
                p.lineTo(x0, top);
                p.lineTo(x1, top);
                p.lineTo(x1, base);
                p.close();
            }
            let stroke = if s.markerEdge { r##" stroke="#000000" stroke-width="0.5""## } else { "" };
            let _ = write!(svg, r#"<path d="{}" fill="{color}" fill-opacity="{}"{stroke}/>"#, p.d, num3(alpha));
            self.push(s.zorder, true, svg);
            return;
        }

        let pts: Vec<(f64, f64)> = s.x.iter().zip(&s.y).map(|(&x, &y)| (xm.toPixel(x), ym.toPixel(y))).collect();

        // Error bars first, under the line and markers.
        if let Some(err) = &s.err {
            let mut bars = PathBuilder::default();
            let cap = 3.0;
            for ((&x, &y), &e) in s.x.iter().zip(&s.y).zip(err) {
                if !e.is_finite() {
                    continue;
                }
                let (px, lo, hi) = (xm.toPixel(x), ym.toPixel(y - e.abs()), ym.toPixel(y + e.abs()));
                if ![px, lo, hi].iter().all(|v| v.is_finite()) {
                    continue;
                }
                bars.moveTo(px, lo);
                bars.lineTo(px, hi);
                bars.moveTo(px - cap, lo);
                bars.lineTo(px + cap, lo);
                bars.moveTo(px - cap, hi);
                bars.lineTo(px + cap, hi);
            }
            let (ea, ew) = if s.kind == SeriesKind::Scatter { (alpha * 0.7, 1.0) } else { (alpha, s.linewidth.min(2.5)) };
            let _ = write!(
                svg,
                r#"<path d="{}" fill="none" stroke="{color}" stroke-opacity="{}" stroke-width="{}"/>"#,
                bars.d, num3(ea), num(ew)
            );
        }

        if s.kind == SeriesKind::Line {
            let keep = decimate(&pts, self.axes.width() * self.opts.pxPerPt);
            let mut p = PathBuilder::default();
            match &keep {
                Some(idx) => p.polyline(idx.iter().map(|&i| pts[i])),
                None => p.polyline(pts.iter().copied()),
            }
            let cap = if s.linestyle == "-" || s.linestyle.is_empty() { "square" } else { "butt" };
            let _ = write!(
                svg,
                r#"<path d="{}" fill="none" stroke="{color}" stroke-opacity="{}" stroke-width="{}" stroke-linejoin="round" stroke-linecap="{cap}"{}/>"#,
                p.d, num3(alpha), num(s.linewidth), dashAttr(&s.linestyle, s.linewidth)
            );
            if let Some(m) = s.marker {
                svg += &self.markersSvg(&pts, m, LINE_MARKER_SIZE, s, None);
            }
            if let Some(window) = s.smoothWindow {
                if s.y.len() >= window {
                    let smooth = stats::rollingMeanCentered(&s.y, window);
                    let mut p = PathBuilder::default();
                    p.polyline(s.x.iter().zip(&smooth).map(|(&x, &y)| (xm.toPixel(x), ym.toPixel(y))));
                    let w = (s.linewidth * 0.7).max(1.5);
                    let _ = write!(
                        svg,
                        r#"<path d="{}" fill="none" stroke="{color}" stroke-opacity="{}" stroke-width="{}"{}/>"#,
                        p.d, num3((alpha + 0.15).min(1.0)), num(w), dashAttr("--", w)
                    );
                }
            }
        } else {
            let size = s.scatterSize.max(0.0).sqrt();
            let m = s.marker.unwrap_or(Marker::Circle);
            svg += &self.markersSvg(&pts, m, size, s, s.colorValues.as_deref());
        }
        self.push(s.zorder, true, svg);
    }

    fn markersSvg(&self, pts: &[(f64, f64)], m: Marker, size: f64, s: &PlotSeries, colorValues: Option<&[f64]>) -> String {
        let alpha = num3(s.alpha.clamp(0.0, 1.0));
        let color = s.color.hex();
        let keep = thinMarkers(pts, self.opts.pxPerPt);
        let visible = |i: &usize| {
            let (x, y) = pts[*i];
            x.is_finite() && y.is_finite()
        };
        if let Some(values) = colorValues {
            // One element per point: the fill varies. Missing values are
            // skipped, like matplotlib's transparent "bad" colour.
            let (lo, hi) = values.iter().filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
            let mut out = String::new();
            for i in keep.iter().filter(|i| visible(i)) {
                let Some(v) = values.get(*i).filter(|v| v.is_finite()) else { continue };
                let t = if hi > lo { (v - lo) / (hi - lo) } else { 0.5 };
                let mut d = String::new();
                m.appendPath(&mut d, pts[*i].0, pts[*i].1, size);
                let c = colormap("viridis", t).hex();
                if m.isFilled() {
                    let _ = write!(out, r#"<path d="{d}" fill="{c}" fill-opacity="{alpha}"/>"#);
                } else {
                    let _ = write!(out, r#"<path d="{d}" fill="none" stroke="{c}" stroke-opacity="{alpha}" stroke-width="{}"/>"#, num(MARKER_EDGE_WIDTH));
                }
            }
            return out;
        }
        let mut d = String::new();
        for i in keep.iter().filter(|i| visible(i)) {
            m.appendPath(&mut d, pts[*i].0, pts[*i].1, size);
        }
        if d.is_empty() {
            return String::new();
        }
        if m.isFilled() {
            let edge = if s.markerEdge {
                format!(r##" stroke="#000000" stroke-opacity="{alpha}" stroke-width="{}""##, num(MARKER_EDGE_WIDTH))
            } else {
                String::new()
            };
            format!(r#"<path d="{d}" fill="{color}" fill-opacity="{alpha}"{edge}/>"#)
        } else {
            format!(r#"<path d="{d}" fill="none" stroke="{color}" stroke-opacity="{alpha}" stroke-width="{}"/>"#, num(MARKER_EDGE_WIDTH))
        }
    }

    fn drawText(&mut self, t: &TextSpec) {
        let text = RichText::parse(t.text.trim());
        if text.isEmpty() {
            return;
        }
        let (x, y) = if t.dataCoords {
            (self.x.toPixel(t.x), self.y.toPixel(t.y))
        } else {
            (self.axes.x0 + t.x * self.axes.width(), self.axes.y1 - t.y * self.axes.height())
        };
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        let style = TextStyle { family: self.spec.fontFamily.clone(), size: t.fontSize, weight: t.weight };
        let tag = match (&t.tag, self.opts.interactive) {
            (TextTag::Annotation(id), true) => format!(r#" data-ann="{id}""#),
            (TextTag::Metric(id, key), true) => format!(r#" data-metric="{id}:{}""#, esc(key)),
            _ => String::new(),
        };
        let svg = self.textSvg(x, y, &text, &style, t.color, 1.0, &t.ha, &t.va, t.rotation, "");
        self.push(t.zorder, false, if tag.is_empty() { svg } else { format!("<g{tag}>{svg}</g>") });
        let poly = self.textBox(x, y, &text, &style, &t.ha, &t.va, t.rotation);
        match &t.tag {
            TextTag::Annotation(id) => self.hits.push(HitRegion { kind: "annotation", id: Some(*id), key: None, poly, dataCoords: t.dataCoords, horizontal: false }),
            TextTag::Metric(id, key) => self.hits.push(HitRegion { kind: "metric", id: Some(*id), key: Some(key.clone()), poly, dataCoords: false, horizontal: false }),
            TextTag::None => {}
        }
    }

    fn drawShape(&mut self, s: &ShapeSpec) {
        let a = self.axes;
        let (aw, ah) = (a.width(), a.height());
        let x0 = a.x0 + s.x * aw;
        let y0 = a.y1 - (s.y + s.h) * ah;
        let (w, h) = (s.w * aw, s.h * ah);
        let (cx, cy) = (x0 + w / 2.0, y0 + h / 2.0);
        let paint = format!(
            r#" fill="{}"{} stroke="{}" stroke-width="{}"{}"#,
            s.fill.map_or("none".into(), |c| c.hex()),
            s.fill.map_or(String::new(), |c| format!(r#" fill-opacity="{}""#, num3(c.a))),
            s.stroke.hex(),
            num(s.linewidth),
            if s.stroke.a < 1.0 { format!(r#" stroke-opacity="{}""#, num3(s.stroke.a)) } else { String::new() },
        );
        let body = match &s.kind {
            ShapeKind::Image => match &s.image {
                Some(b64) => format!(
                    r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" xlink:href="data:image/png;base64,{}"/>"#,
                    num(x0), num(y0), num(w), num(h), b64
                ),
                None => return,
            },
            ShapeKind::Rect => format!(r#"<rect x="{}" y="{}" width="{}" height="{}"{paint}/>"#, num(x0), num(y0), num(w), num(h)),
            ShapeKind::RoundRect => {
                let r = 0.25 * s.w.min(s.h);
                format!(
                    r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" ry="{}"{paint}/>"#,
                    num(x0), num(y0), num(w), num(h), num(r * aw), num(r * ah)
                )
            }
            ShapeKind::Ellipse => format!(r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}"{paint}/>"#, num(cx), num(cy), num(w / 2.0), num(h / 2.0)),
            kind => {
                let mut p = PathBuilder::default();
                for (i, (fx, fy)) in shapeVertices(kind, s.x, s.y, s.w, s.h).into_iter().enumerate() {
                    let (px, py) = (a.x0 + fx * aw, a.y1 - fy * ah);
                    if i == 0 { p.moveTo(px, py) } else { p.lineTo(px, py) }
                }
                p.close();
                format!(r#"<path d="{}" stroke-linejoin="miter"{paint}/>"#, p.d)
            }
        };
        let mut attrs = String::new();
        if self.opts.interactive {
            let _ = write!(attrs, r#" data-shape="{}""#, s.id);
        }
        if s.alpha < 1.0 {
            let _ = write!(attrs, r#" opacity="{}""#, num3(s.alpha.max(0.0)));
        }
        // Rotation is applied in display space so a rotated square stays
        // square on a non-square axes box.
        if s.angle != 0.0 && s.kind != ShapeKind::Image {
            let _ = write!(attrs, r#" transform="rotate({} {} {})""#, num(-s.angle), num(cx), num(cy));
        }
        self.push(s.zorder, true, format!("<g{attrs}>{body}</g>"));
    }

    /// Everything already on the axes that a `best` legend should not hide.
    fn legendObstacles(&self) -> Obstacles {
        let spec = self.spec;
        let mut avoid = Obstacles::default();
        for s in spec.series.iter().filter(|s| s.kind != SeriesKind::Histogram) {
            let ym = self.yMapFor(s.rightAxis);
            let step = (s.x.len() / 2000).max(1);
            let pts: Vec<(f64, f64)> = s
                .x
                .iter()
                .zip(&s.y)
                .step_by(step)
                .map(|(&x, &y)| (self.x.toPixel(x), ym.toPixel(y)))
                .collect();
            avoid.points.extend(pts.iter().copied().filter(|(x, y)| x.is_finite() && y.is_finite()));
            if s.kind == SeriesKind::Line {
                let finite = |p: &(f64, f64)| p.0.is_finite() && p.1.is_finite();
                avoid.segments.extend(pts.windows(2).filter(|w| finite(&w[0]) && finite(&w[1])).map(|w| (w[0], w[1])));
            }
        }
        let boundsOf = |poly: &[[f64; 2]]| {
            let xs = poly.iter().map(|p| p[0]);
            let ys = poly.iter().map(|p| p[1]);
            Rect {
                x0: xs.clone().fold(f64::INFINITY, f64::min),
                x1: xs.fold(f64::NEG_INFINITY, f64::max),
                y0: ys.clone().fold(f64::INFINITY, f64::min),
                y1: ys.fold(f64::NEG_INFINITY, f64::max),
            }
        };
        for hit in self.hits.iter().filter(|h| h.kind == "annotation" || h.kind == "metric") {
            avoid.boxes.push(boundsOf(&hit.poly));
        }
        let a = self.axes;
        for s in &spec.shapes {
            // Bounding box of the (possibly rotated) shape, in pixels.
            let (cx, cy) = (a.x0 + (s.x + s.w / 2.0) * a.width(), a.y1 - (s.y + s.h / 2.0) * a.height());
            let (hw, hh) = (s.w * a.width() / 2.0, s.h * a.height() / 2.0);
            let (sin, cos) = s.angle.to_radians().sin_cos();
            let corners: Vec<[f64; 2]> = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
                .iter()
                .map(|&(dx, dy)| [cx + dx * cos + dy * sin, cy - dx * sin + dy * cos])
                .collect();
            avoid.boxes.push(boundsOf(&corners));
        }
        avoid
    }

    fn drawLegend(&mut self) {
        let spec = self.spec;
        let mut entries: Vec<LegendEntry> = Vec::new();
        for f in &spec.fills {
            if !f.label.is_empty() {
                entries.push(LegendEntry { seriesId: None, label: f.label.clone(), handle: LegendHandle::Patch { color: f.color, alpha: f.alpha, edge: false } });
            }
        }
        let primary = spec.series.iter().filter(|s| !s.rightAxis || s.kind == SeriesKind::Histogram);
        let secondary = spec.series.iter().filter(|s| s.rightAxis && s.kind != SeriesKind::Histogram);
        for s in primary.chain(secondary) {
            if s.label.is_empty() || s.label.starts_with('_') {
                continue;
            }
            let handle = match s.kind {
                SeriesKind::Histogram => LegendHandle::Patch { color: s.color, alpha: s.alpha, edge: s.markerEdge },
                SeriesKind::Scatter => LegendHandle::Marker {
                    marker: s.marker.unwrap_or(Marker::Circle),
                    size: s.scatterSize.max(0.0).sqrt(),
                    color: if s.colorValues.is_some() { colormap("viridis", 0.5) } else { s.color },
                    alpha: s.alpha,
                    edge: s.markerEdge && s.colorValues.is_none(),
                },
                SeriesKind::Line => LegendHandle::Line {
                    color: s.color,
                    alpha: s.alpha,
                    width: s.linewidth,
                    style: s.linestyle.clone(),
                    marker: s.marker,
                    edge: s.markerEdge,
                    errorBar: s.err.is_some(),
                },
            };
            entries.push(LegendEntry { seriesId: s.id, label: s.label.clone(), handle });
        }
        if entries.is_empty() {
            return;
        }
        let avoid = self.legendObstacles();
        let placed = legend::layout(
            self.fonts,
            &spec.fontFamily,
            spec.legendSize,
            &entries,
            self.axes,
            &spec.legendPos,
            &avoid,
        );
        let svg = legend::draw(self.fonts, &spec.fontFamily, spec.legendSize, &entries, &placed, spec.legendFrame, INK, |x, y, t, st, ha, va| {
            self.textSvg(x, y, t, st, INK, 1.0, ha, va, 0.0, "")
        });
        let tag = if self.opts.interactive { r#" data-legend="1""# } else { "" };
        self.push(LEGEND_Z, false, format!("<g{tag}>{svg}</g>"));
        let b = placed.frame;
        self.hits.push(HitRegion {
            kind: "legend",
            id: None,
            key: None,
            poly: vec![[b.x0, b.y0], [b.x1, b.y0], [b.x1, b.y1], [b.x0, b.y1]],
            dataCoords: false,
            horizontal: false,
        });
        for (entry, row) in entries.iter().zip(&placed.rows) {
            if let Some(id) = entry.seriesId {
                self.hits.push(HitRegion {
                    kind: "legendEntry",
                    id: Some(id),
                    key: None,
                    poly: vec![[row.x0, row.y0], [row.x1, row.y0], [row.x1, row.y1], [row.x0, row.y1]],
                    dataCoords: false,
                    horizontal: false,
                });
            }
        }
    }
}

fn num3(v: f64) -> String {
    let s = format!("{:.3}", v.clamp(0.0, 1.0));
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn dashAttr(style: &str, width: f64) -> String {
    dashArray(style, width).map_or(String::new(), |d| format!(r#" stroke-dasharray="{d}""#))
}

/// Offset from the anchor to the baseline for a vertical alignment.
fn baselineOffset(ext: &TextExtent, va: &str) -> f64 {
    match va {
        "top" => ext.ascent,
        "bottom" => -ext.descent,
        "baseline" => 0.0,
        _ => (ext.ascent - ext.descent) / 2.0,
    }
}

/// Vertices (axes fractions, y up) of a polygon shape inscribed in its box.
pub fn shapeVertices(kind: &ShapeKind, x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
    let n = kind.sides().unwrap_or(4);
    use std::f64::consts::{FRAC_PI_2, PI};
    if *kind == ShapeKind::Star {
        return (0..2 * n)
            .map(|i| {
                let r = if i % 2 == 0 { 1.0 } else { 0.42 };
                let a = FRAC_PI_2 + i as f64 * PI / n as f64;
                (cx + rx * r * a.cos(), cy + ry * r * a.sin())
            })
            .collect();
    }
    (0..n)
        .map(|i| {
            let a = FRAC_PI_2 + i as f64 * 2.0 * PI / n as f64;
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

/// For long, x-sorted series keep only the first/min/max/last point of each
/// pixel column — visually identical, orders of magnitude less SVG.
fn decimate(pts: &[(f64, f64)], pixelWidth: f64) -> Option<Vec<usize>> {
    if pts.len() < 4 * pixelWidth.max(1.0) as usize || pts.len() < 2000 {
        return None;
    }
    let sorted = pts.windows(2).all(|w| !(w[1].0 < w[0].0));
    if !sorted {
        return None;
    }
    let k = pixelWidth / (pts.last()?.0 - pts.first()?.0).max(1e-9);
    let mut keep = Vec::with_capacity(4 * pixelWidth as usize + 8);
    let mut i = 0;
    while i < pts.len() {
        if !pts[i].0.is_finite() || !pts[i].1.is_finite() {
            keep.push(i);
            i += 1;
            continue;
        }
        let bucket = ((pts[i].0 - pts[0].0) * k).floor();
        let start = i;
        let (mut lo, mut hi) = (i, i);
        while i < pts.len() && pts[i].0.is_finite() && pts[i].1.is_finite() && ((pts[i].0 - pts[0].0) * k).floor() == bucket {
            if pts[i].1 < pts[lo].1 {
                lo = i;
            }
            if pts[i].1 > pts[hi].1 {
                hi = i;
            }
            i += 1;
        }
        let mut group = [start, lo, hi, i - 1];
        group.sort_unstable();
        for (j, g) in group.iter().enumerate() {
            if j == 0 || *g != group[j - 1] {
                keep.push(*g);
            }
        }
    }
    Some(keep)
}

/// Drop markers that land on the same output pixel as an earlier one, for
/// very dense scatter plots.
fn thinMarkers(pts: &[(f64, f64)], pxPerPt: f64) -> Vec<usize> {
    if pts.len() < 20_000 {
        return (0..pts.len()).collect();
    }
    let mut seen = std::collections::HashSet::with_capacity(pts.len() / 2);
    (0..pts.len())
        .filter(|&i| {
            let (x, y) = pts[i];
            !x.is_finite() || seen.insert(((x * pxPerPt * 2.0) as i64, (y * pxPerPt * 2.0) as i64))
        })
        .collect()
}
