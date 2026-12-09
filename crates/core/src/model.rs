//! The editable document, format 2: a figure made of panels, each holding
//! an ordered list of layers.
//!
//! ```text
//! Document ─ page (size, font) ─ grid ─ panels[] ─ axes, legend, layers[]
//! ```
//!
//! A layer's place in its panel's list is its drawing order (first drawn
//! first, at the back); there is no separate z-order. Loaded data belongs to
//! the session, not to a panel, so any panel can plot any column. Format 1
//! files (the Python app and the first Rust version) are read by
//! [`crate::legacy`] and upgraded.
//!
//! Every field has a default and numbers are read leniently, so partial or
//! hand-edited files load; a layer that cannot be read is skipped and
//! counted rather than failing the whole file.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::lenient::*;

pub const FORMAT_VERSION: u32 = 2;

/// A column reference: (file label, column name). Serialised as a 2-array.
pub type ColumnSpec = (String, String);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SeriesKind {
    #[default]
    Line,
    Scatter,
    Histogram,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CoordType {
    #[default]
    Axes,
    Data,
}


#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetricSettings {
    #[serde(deserialize_with = "lenientF64")]
    pub fontSize: f64,
    #[serde(deserialize_with = "lenientString")]
    pub fontWeight: String,
    #[serde(deserialize_with = "lenientString")]
    pub color: String,
    #[serde(deserialize_with = "lenientString")]
    pub ha: String,
    #[serde(deserialize_with = "lenientString")]
    pub va: String,
    #[serde(deserialize_with = "lenientF64")]
    pub decimals: f64,
    #[serde(deserialize_with = "lenientString")]
    pub unit: String,
    #[serde(deserialize_with = "lenientF64")]
    pub x: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub y: f64,
}

impl MetricSettings {
    /// Default styling for the `slot`-th metric label, stacked down the
    /// top-left corner so new labels never sit on top of each other.
    pub fn forSlot(slot: usize) -> Self {
        Self { y: 0.95 - 0.07 * slot as f64, ..Self::default() }
    }
}

impl Default for MetricSettings {
    fn default() -> Self {
        Self {
            fontSize: 11.0,
            fontWeight: "normal".into(),
            color: "#000000".into(),
            ha: "left".into(),
            va: "top".into(),
            decimals: 4.0,
            unit: String::new(),
            x: 0.05,
            y: 0.95,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetricConfig {
    #[serde(deserialize_with = "lenientBool")]
    pub add: bool,
    pub settings: MetricSettings,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Metrics {
    pub RMSD: MetricConfig,
    pub MAE: MetricConfig,
    pub MSE: MetricConfig,
}

pub const METRIC_KEYS: [&str; 3] = ["RMSD", "MAE", "MSE"];

impl Metrics {
    pub fn get(&self, key: &str) -> Option<&MetricConfig> {
        match key {
            "RMSD" => Some(&self.RMSD),
            "MAE" => Some(&self.MAE),
            "MSE" => Some(&self.MSE),
            _ => None,
        }
    }

    pub fn getMut(&mut self, key: &str) -> Option<&mut MetricConfig> {
        match key {
            "RMSD" => Some(&mut self.RMSD),
            "MAE" => Some(&mut self.MAE),
            "MSE" => Some(&mut self.MSE),
            _ => None,
        }
    }
}


// ── Layers ───────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeriesLayer {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientString")]
    pub name: String,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub locked: bool,
    pub xData: Option<ColumnSpec>,
    pub yData: Option<ColumnSpec>,
    /// Line, scatter or histogram.
    pub plot: SeriesKind,
    #[serde(deserialize_with = "lenientOptString")]
    pub marker: Option<String>,
    #[serde(deserialize_with = "lenientString")]
    pub linestyle: String,
    #[serde(deserialize_with = "lenientOptString")]
    pub color: Option<String>,
    #[serde(deserialize_with = "lenientF64")]
    pub linewidth: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub scatterSize: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub alpha: f64,
    #[serde(deserialize_with = "lenientString")]
    pub legendLabel: String,
    #[serde(deserialize_with = "lenientBool")]
    pub markerEdge: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub useRightAxis: bool,
    pub errData: Option<ColumnSpec>,
    #[serde(deserialize_with = "lenientBool")]
    pub smoothing: bool,
    #[serde(deserialize_with = "lenientF64")]
    pub smoothWindow: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub bins: f64,
    #[serde(deserialize_with = "lenientString")]
    pub filterExpr: String,
    pub colorByCol: Option<ColumnSpec>,
}

impl Default for SeriesLayer {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            show: true,
            locked: false,
            xData: None,
            yData: None,
            plot: SeriesKind::Line,
            marker: None,
            linestyle: "-".into(),
            color: None,
            linewidth: 2.5,
            scatterSize: 60.0,
            alpha: 0.9,
            legendLabel: String::new(),
            markerEdge: true,
            useRightAxis: false,
            errData: None,
            smoothing: false,
            smoothWindow: 10.0,
            bins: 20.0,
            filterExpr: String::new(),
            colorByCol: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FitLayer {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientString")]
    pub name: String,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub locked: bool,
    pub xData: Option<ColumnSpec>,
    pub yData: Option<ColumnSpec>,
    #[serde(deserialize_with = "lenientString")]
    pub model: String,
    #[serde(deserialize_with = "lenientString")]
    pub p0: String,
    /// Draw the fitted curve on the figure.
    #[serde(deserialize_with = "lenientBool")]
    pub overlay: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub showEq: bool,
    #[serde(deserialize_with = "lenientOptString")]
    pub color: Option<String>,
}

impl Default for FitLayer {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            show: true,
            locked: false,
            xData: None,
            yData: None,
            model: String::new(),
            p0: String::new(),
            overlay: true,
            showEq: true,
            color: None,
        }
    }
}

/// A comparison of two columns and the metric labels it puts on the figure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetricLayer {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientString")]
    pub name: String,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub locked: bool,
    pub refData: Option<ColumnSpec>,
    pub cmpData: Option<ColumnSpec>,
    pub metrics: Metrics,
}

impl Default for MetricLayer {
    fn default() -> Self {
        Self { id: 0, name: String::new(), show: true, locked: false, refData: None, cmpData: None, metrics: Metrics::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RefLineLayer {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientString")]
    pub name: String,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub locked: bool,
    pub orientation: Orientation,
    #[serde(deserialize_with = "lenientF64")]
    pub position: f64,
    #[serde(deserialize_with = "lenientOptString")]
    pub color: Option<String>,
    #[serde(deserialize_with = "lenientString")]
    pub linestyle: String,
    #[serde(deserialize_with = "lenientF64")]
    pub linewidth: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub alpha: f64,
}

impl Default for RefLineLayer {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            show: true,
            locked: false,
            orientation: Orientation::Horizontal,
            position: 0.0,
            color: None,
            linestyle: "--".into(),
            linewidth: 1.5,
            alpha: 0.8,
        }
    }
}

/// A shaded band between two values on one axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BandLayer {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientString")]
    pub name: String,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub locked: bool,
    pub orientation: Orientation,
    #[serde(deserialize_with = "lenientF64")]
    pub start: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub end: f64,
    #[serde(deserialize_with = "lenientOptString")]
    pub color: Option<String>,
    #[serde(deserialize_with = "lenientF64")]
    pub alpha: f64,
    #[serde(deserialize_with = "lenientString")]
    pub legendLabel: String,
}

impl Default for BandLayer {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            show: true,
            locked: false,
            orientation: Orientation::Horizontal,
            start: 0.0,
            end: 1.0,
            color: None,
            alpha: 0.2,
            legendLabel: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextLayer {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientString")]
    pub name: String,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub locked: bool,
    #[serde(deserialize_with = "lenientString")]
    pub text: String,
    pub coordType: CoordType,
    #[serde(deserialize_with = "lenientF64")]
    pub x: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub y: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub fontSize: f64,
    #[serde(deserialize_with = "lenientString")]
    pub fontWeight: String,
    #[serde(deserialize_with = "lenientString")]
    pub color: String,
    #[serde(deserialize_with = "lenientF64")]
    pub rotation: f64,
    #[serde(deserialize_with = "lenientString")]
    pub ha: String,
    #[serde(deserialize_with = "lenientString")]
    pub va: String,
}

impl Default for TextLayer {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            show: true,
            locked: false,
            text: String::new(),
            coordType: CoordType::Axes,
            x: 0.5,
            y: 0.5,
            fontSize: 12.0,
            fontWeight: "normal".into(),
            color: "#000000".into(),
            rotation: 0.0,
            ha: "center".into(),
            va: "center".into(),
        }
    }
}

/// A drawn shape, placed in axes fractions (0–1 across the plot area).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShapeLayer {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientString")]
    pub name: String,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub locked: bool,
    /// rect, roundrect, ellipse, triangle, pentagon, hexagon or star.
    #[serde(deserialize_with = "lenientString")]
    pub shape: String,
    #[serde(deserialize_with = "lenientF64")]
    pub x: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub y: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub w: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub h: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub angle: f64,
    #[serde(deserialize_with = "lenientOptString")]
    pub color: Option<String>,
    #[serde(deserialize_with = "lenientOptString")]
    pub fill: Option<String>,
    #[serde(deserialize_with = "lenientF64")]
    pub alpha: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub linewidth: f64,
}

impl Default for ShapeLayer {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            show: true,
            locked: false,
            shape: "rect".into(),
            x: 0.32,
            y: 0.45,
            w: 0.2,
            h: 0.2,
            angle: 0.0,
            color: Some("#e4572e".into()),
            fill: None,
            alpha: 1.0,
            linewidth: 2.0,
        }
    }
}

/// A picture embedded in the project (its PNG lives in the session's image
/// store under `imageId`), placed like a shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageLayer {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientString")]
    pub name: String,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub locked: bool,
    #[serde(deserialize_with = "lenientF64")]
    pub x: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub y: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub w: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub h: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub angle: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub alpha: f64,
    pub imageId: Option<i64>,
    /// Where the picture was imported from (informational only).
    #[serde(deserialize_with = "lenientOptString")]
    pub path: Option<String>,
}

impl Default for ImageLayer {
    fn default() -> Self {
        Self { id: 0, name: String::new(), show: true, locked: false, x: 0.32, y: 0.45, w: 0.2, h: 0.2, angle: 0.0, alpha: 1.0, imageId: None, path: None }
    }
}

/// Anything drawn in a panel. Serialised with its kind as a `kind` field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Layer {
    Series(SeriesLayer),
    Fit(FitLayer),
    Metric(MetricLayer),
    RefLine(RefLineLayer),
    Band(BandLayer),
    Text(TextLayer),
    Shape(ShapeLayer),
    Image(ImageLayer),
}

/// The fields every layer has, whatever its kind.
macro_rules! common {
    ($self:expr, $l:ident => $e:expr) => {
        match $self {
            Layer::Series($l) => $e,
            Layer::Fit($l) => $e,
            Layer::Metric($l) => $e,
            Layer::RefLine($l) => $e,
            Layer::Band($l) => $e,
            Layer::Text($l) => $e,
            Layer::Shape($l) => $e,
            Layer::Image($l) => $e,
        }
    };
}

impl Layer {
    pub fn id(&self) -> i64 {
        common!(self, l => l.id)
    }

    pub fn idMut(&mut self) -> &mut i64 {
        common!(self, l => &mut l.id)
    }

    pub fn show(&self) -> bool {
        common!(self, l => l.show)
    }

    pub fn locked(&self) -> bool {
        common!(self, l => l.locked)
    }

    pub fn name(&self) -> &str {
        common!(self, l => &l.name)
    }

    /// The `kind` tag, as it appears in files and in the window.
    pub fn kind(&self) -> &'static str {
        match self {
            Layer::Series(_) => "series",
            Layer::Fit(_) => "fit",
            Layer::Metric(_) => "metric",
            Layer::RefLine(_) => "refLine",
            Layer::Band(_) => "band",
            Layer::Text(_) => "text",
            Layer::Shape(_) => "shape",
            Layer::Image(_) => "image",
        }
    }
}

// ── Panels and the figure ────────────────────────────────────────────

/// Title, labels, limits, scales and ticks of one panel's axes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AxesSettings {
    #[serde(deserialize_with = "lenientString")]
    pub title: String,
    #[serde(deserialize_with = "lenientString")]
    pub xLabel: String,
    #[serde(deserialize_with = "lenientString")]
    pub yLabel: String,
    /// Limits as typed: blank means automatic.
    #[serde(deserialize_with = "lenientString")]
    pub xMin: String,
    #[serde(deserialize_with = "lenientString")]
    pub xMax: String,
    #[serde(deserialize_with = "lenientString")]
    pub yMin: String,
    #[serde(deserialize_with = "lenientString")]
    pub yMax: String,
    #[serde(deserialize_with = "lenientBool")]
    pub xLog: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub yLog: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub reverseX: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub reverseY: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub equalAspect: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub boxAspect: bool,
    #[serde(deserialize_with = "lenientF64")]
    pub boxAspectW: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub boxAspectH: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub xTickSize: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub xTickCount: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub yTickSize: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub yTickCount: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub axisLabelSize: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub titleSize: f64,
    #[serde(deserialize_with = "lenientBool")]
    pub showGrid: bool,
}

impl Default for AxesSettings {
    fn default() -> Self {
        Self {
            title: String::new(),
            xLabel: String::new(),
            yLabel: String::new(),
            xMin: String::new(),
            xMax: String::new(),
            yMin: String::new(),
            yMax: String::new(),
            xLog: false,
            yLog: false,
            reverseX: false,
            reverseY: false,
            equalAspect: false,
            boxAspect: false,
            boxAspectW: 4.0,
            boxAspectH: 3.0,
            xTickSize: 11.0,
            xTickCount: 8.0,
            yTickSize: 11.0,
            yTickCount: 8.0,
            axisLabelSize: 10.0,
            titleSize: 12.0,
            showGrid: false,
        }
    }
}

impl AxesSettings {
    /// Keep numbers inside the ranges the controls offer.
    pub fn clamped(mut self) -> Self {
        let c = |v: f64, lo: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.xTickSize = c(self.xTickSize, 6.0, 24.0, 11.0).round();
        self.yTickSize = c(self.yTickSize, 6.0, 24.0, 11.0).round();
        self.xTickCount = c(self.xTickCount, 2.0, 30.0, 8.0).round();
        self.yTickCount = c(self.yTickCount, 2.0, 30.0, 8.0).round();
        self.axisLabelSize = c(self.axisLabelSize, 6.0, 40.0, 10.0).round();
        self.titleSize = c(self.titleSize, 6.0, 48.0, 12.0).round();
        self.boxAspectW = c(self.boxAspectW, 0.1, 20.0, 4.0);
        self.boxAspectH = c(self.boxAspectH, 0.1, 20.0, 3.0);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Legend {
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    /// A named spot ("best", "upper right", …); ignored while `at` is set.
    #[serde(deserialize_with = "lenientString")]
    pub position: String,
    /// Lower-left corner in axes fractions, once the legend is dragged.
    pub at: Option<(f64, f64)>,
    #[serde(deserialize_with = "lenientBool")]
    pub frame: bool,
    #[serde(deserialize_with = "lenientF64")]
    pub size: f64,
    /// Series and fit ids in legend order. Empty means the order of the
    /// layers, which is the usual case; files from format 1 keep their old
    /// legend order here when it differs from their stacking.
    pub order: Vec<i64>,
}

impl Default for Legend {
    fn default() -> Self {
        Self { show: true, position: "best".into(), at: None, frame: true, size: 10.0, order: Vec::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CellPlace {
    pub row: usize,
    pub col: usize,
    pub rowSpan: usize,
    pub colSpan: usize,
}

impl Default for CellPlace {
    fn default() -> Self {
        Self { row: 0, col: 0, rowSpan: 1, colSpan: 1 }
    }
}

/// A panel drawn inside another, at a rectangle in the host's cell
/// (fractions of the cell, origin bottom left).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InsetPlace {
    pub host: i64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Default for InsetPlace {
    fn default() -> Self {
        Self { host: 0, x: 0.55, y: 0.55, w: 0.4, h: 0.4 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Placement {
    Cell(CellPlace),
    Inset(InsetPlace),
}

impl Default for Placement {
    fn default() -> Self {
        Placement::Cell(CellPlace::default())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanelKind {
    #[default]
    Cartesian,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panel {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    pub place: Placement,
    pub kind: PanelKind,
    pub axes: AxesSettings,
    pub legend: Legend,
    /// The panel's label ("(a)"); None means automatic.
    pub label: Option<String>,
    /// Drawing order: the first layer is drawn first, at the back.
    pub layers: Vec<Layer>,
}

macro_rules! ofKind {
    ($name:ident, $nameMut:ident, $variant:ident, $ty:ty) => {
        pub fn $name(&self) -> impl Iterator<Item = &$ty> {
            self.layers.iter().filter_map(|l| if let Layer::$variant(x) = l { Some(x) } else { None })
        }

        pub fn $nameMut(&mut self) -> impl Iterator<Item = &mut $ty> {
            self.layers.iter_mut().filter_map(|l| if let Layer::$variant(x) = l { Some(x) } else { None })
        }
    };
}

impl Panel {
    ofKind!(series, seriesMut, Series, SeriesLayer);
    ofKind!(fits, fitsMut, Fit, FitLayer);
    ofKind!(metrics, metricsMut, Metric, MetricLayer);
    ofKind!(refLines, refLinesMut, RefLine, RefLineLayer);
    ofKind!(bands, bandsMut, Band, BandLayer);
    ofKind!(texts, textsMut, Text, TextLayer);
    ofKind!(shapes, shapesMut, Shape, ShapeLayer);
    ofKind!(images, imagesMut, Image, ImageLayer);

    pub fn layer(&self, id: i64) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id() == id)
    }

    /// Read one panel, skipping (and counting) layers that cannot be read.
    pub fn fromValue(value: &Value, skipped: &mut usize) -> Option<Self> {
        let Value::Object(map) = value else { return None };
        let mut bare = map.clone();
        let layers = bare.remove("layers");
        let mut panel: Panel = serde_json::from_value(Value::Object(bare)).ok()?;
        panel.axes = panel.axes.clamped();
        panel.layers = layersFrom(layers.as_ref(), skipped);
        Some(panel)
    }
}

fn layersFrom(value: Option<&Value>, skipped: &mut usize) -> Vec<Layer> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| match serde_json::from_value::<Layer>(v.clone()) {
                Ok(l) => Some(l),
                Err(_) => {
                    *skipped += 1;
                    None
                }
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The page: its size (0 × 0 follows the window), unit and base font.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    #[serde(deserialize_with = "lenientF64")]
    pub width: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub height: f64,
    #[serde(deserialize_with = "lenientString")]
    pub unit: String,
    #[serde(deserialize_with = "lenientString")]
    pub font: String,
}

impl Default for Page {
    fn default() -> Self {
        Self { width: 0.0, height: 0.0, unit: "in".into(), font: crate::plot::text::DEFAULT_FAMILY.into() }
    }
}

impl Page {
    /// A fixed size is 1–40 in on each side; anything else means "fit".
    pub fn clamped(mut self) -> Self {
        let size = |v: f64| if v.is_finite() && v >= 1.0 { v.min(40.0) } else { 0.0 };
        self.width = size(self.width);
        self.height = size(self.height);
        if self.width == 0.0 || self.height == 0.0 {
            self.width = 0.0;
            self.height = 0.0;
        }
        if self.font.trim().is_empty() {
            self.font = crate::plot::text::DEFAULT_FAMILY.into();
        }
        self
    }
}

/// The page's layout grid. Ratios are relative sizes (empty = equal); gaps
/// are in points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grid {
    pub rows: usize,
    pub cols: usize,
    pub rowRatios: Vec<f64>,
    pub colRatios: Vec<f64>,
    #[serde(deserialize_with = "lenientF64")]
    pub hGap: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub wGap: f64,
}

impl Default for Grid {
    fn default() -> Self {
        Self { rows: 1, cols: 1, rowRatios: Vec::new(), colRatios: Vec::new(), hGap: 0.0, wGap: 0.0 }
    }
}

/// Automatic panel labels: `style` is a pattern such as "(a)", "a)", "A"
/// where the letter stands for the panel's place in reading order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelLabelStyle {
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    #[serde(deserialize_with = "lenientString")]
    pub style: String,
    #[serde(deserialize_with = "lenientBool")]
    pub bold: bool,
    #[serde(deserialize_with = "lenientF64")]
    pub size: f64,
    /// Inside the axes' top-left corner rather than above it.
    #[serde(deserialize_with = "lenientBool")]
    pub inside: bool,
}

impl Default for PanelLabelStyle {
    fn default() -> Self {
        Self { show: true, style: "(a)".into(), bold: true, size: 12.0, inside: false }
    }
}

impl PanelLabelStyle {
    /// The label of the `index`-th panel: a, b, … z, aa, ab, …
    pub fn format(&self, index: usize) -> String {
        let upper = self.style.contains('A');
        let mut n = index;
        let mut letters = String::new();
        loop {
            let c = (b'a' + (n % 26) as u8) as char;
            letters.insert(0, if upper { c.to_ascii_uppercase() } else { c });
            if n < 26 {
                break;
            }
            n = n / 26 - 1;
        }
        let pattern = if self.style.contains('a') || upper { self.style.clone() } else { "(a)".into() };
        pattern.replacen(if upper { 'A' } else { 'a' }, &letters, 1)
    }
}

/// Axes that move together: `axis` is "x" or "y".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AxisLink {
    pub axis: String,
    pub panels: Vec<i64>,
}

/// The whole editable state. Undo/redo snapshot this as a unit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Document {
    pub formatVersion: u32,
    pub page: Page,
    pub grid: Grid,
    /// How panels are lettered when there are several.
    pub panelLabels: PanelLabelStyle,
    /// In reading order, which drives automatic panel labels.
    pub panels: Vec<Panel>,
    pub links: Vec<AxisLink>,
    /// Figure-level layers in page coordinates (reserved; not drawn yet).
    pub overlay: Vec<Layer>,
    pub figureLegend: Option<Legend>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            formatVersion: FORMAT_VERSION,
            page: Page::default(),
            grid: Grid::default(),
            panelLabels: PanelLabelStyle::default(),
            panels: vec![Panel::default()],
            links: Vec::new(),
            overlay: Vec::new(),
            figureLegend: None,
        }
    }
}

impl Document {
    /// Every id in use: panels, layers and embedded images.
    pub fn ids(&self) -> impl Iterator<Item = i64> + '_ {
        let layers = self.panels.iter().flat_map(|p| p.layers.iter()).chain(&self.overlay);
        self.panels
            .iter()
            .map(|p| p.id)
            .chain(layers.clone().map(Layer::id))
            .chain(layers.filter_map(|l| if let Layer::Image(i) = l { i.imageId } else { None }))
    }

    /// Every layer of every panel, with its panel.
    pub fn layers(&self) -> impl Iterator<Item = (&Panel, &Layer)> {
        self.panels.iter().flat_map(|p| p.layers.iter().map(move |l| (p, l)))
    }

    pub fn layer(&self, id: i64) -> Option<&Layer> {
        self.layers().map(|(_, l)| l).find(|l| l.id() == id)
    }

    pub fn layerMut(&mut self, id: i64) -> Option<&mut Layer> {
        self.panels.iter_mut().flat_map(|p| p.layers.iter_mut()).find(|l| l.id() == id)
    }

    /// (panel index, layer index) of a layer.
    pub fn locate(&self, id: i64) -> Option<(usize, usize)> {
        self.panels.iter().enumerate().find_map(|(pi, p)| p.layers.iter().position(|l| l.id() == id).map(|li| (pi, li)))
    }

    pub fn panel(&self, id: i64) -> Option<&Panel> {
        self.panels.iter().find(|p| p.id == id)
    }

    /// A panel by id, or the first one if there is no such panel.
    pub fn panelOrFirst(&self, id: i64) -> &Panel {
        self.panels.iter().find(|p| p.id == id).unwrap_or(&self.panels[0])
    }

    pub fn panelOrFirstMut(&mut self, id: i64) -> &mut Panel {
        let i = self.panels.iter().position(|p| p.id == id).unwrap_or(0);
        &mut self.panels[i]
    }

    /// Grid panels (not insets) in reading order: row by row, left to right.
    pub fn cellPanels(&self) -> Vec<&Panel> {
        let mut cells: Vec<(usize, usize, &Panel)> = self
            .panels
            .iter()
            .filter_map(|p| if let Placement::Cell(c) = p.place { Some((c.row, c.col, p)) } else { None })
            .collect();
        cells.sort_by_key(|(r, c, _)| (*r, *c));
        cells.into_iter().map(|(_, _, p)| p).collect()
    }

    /// The label a panel shows, if any: its own, or the next letter in
    /// reading order when the figure has more than one grid panel.
    pub fn panelLabel(&self, id: i64) -> Option<String> {
        let panel = self.panel(id)?;
        if let Some(own) = &panel.label {
            return (!own.trim().is_empty()).then(|| own.clone());
        }
        let cells = self.cellPanels();
        if !self.panelLabels.show || cells.len() < 2 {
            return None;
        }
        let index = cells.iter().position(|p| p.id == id)?;
        Some(self.panelLabels.format(index))
    }

    pub fn seriesCount(&self) -> usize {
        self.panels.iter().map(|p| p.series().count()).sum()
    }

    /// Read a format-2 document, tolerating malformed layers and panels.
    /// Returns the document and how many items had to be skipped.
    pub fn fromValue(value: &Value) -> (Self, usize) {
        let mut skipped = 0;
        let field = |key: &str| value.get(key).cloned().unwrap_or(Value::Null);
        let page = serde_json::from_value::<Page>(field("page")).unwrap_or_default().clamped();
        let grid = serde_json::from_value::<Grid>(field("grid")).unwrap_or_default();
        let mut panels: Vec<Panel> = match value.get("panels") {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|v| {
                    let p = Panel::fromValue(v, &mut skipped);
                    if p.is_none() {
                        skipped += 1;
                    }
                    p
                })
                .collect(),
            _ => Vec::new(),
        };
        if panels.is_empty() {
            panels.push(Panel::default());
        }
        let doc = Document {
            formatVersion: FORMAT_VERSION,
            page,
            grid,
            panelLabels: serde_json::from_value(field("panelLabels")).unwrap_or_default(),
            panels,
            links: serde_json::from_value(field("links")).unwrap_or_default(),
            overlay: layersFrom(value.get("overlay"), &mut skipped),
            figureLegend: serde_json::from_value(field("figureLegend")).unwrap_or_default(),
        };
        (doc, skipped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn layersCarryTheirKindAndDefaults() {
        let l: Layer = serde_json::from_value(json!({"kind": "series", "id": "4", "yData": ["a.csv", "y"], "plot": "scatter"})).unwrap();
        let Layer::Series(s) = &l else { panic!("{l:?}") };
        assert_eq!((s.id, s.plot, s.linewidth, s.show), (4, SeriesKind::Scatter, 2.5, true));
        let v = serde_json::to_value(&l).unwrap();
        assert_eq!(v["kind"], "series");
        assert_eq!(l.kind(), "series");
        let shape: Layer = serde_json::from_value(json!({"kind": "shape", "shape": "star", "x": "0.25"})).unwrap();
        assert!(matches!(&shape, Layer::Shape(s) if s.shape == "star" && s.x == 0.25));
    }

    #[test]
    fn readsLenientlyAndSkipsBadLayers() {
        let (doc, skipped) = Document::fromValue(&json!({
            "formatVersion": 2,
            "page": {"width": "7.2", "height": 4.5, "font": ""},
            "panels": [
                {"id": 3, "axes": {"title": "T", "xTickCount": 99}, "legend": {"at": [0.1, 0.2]},
                 "layers": [{"kind": "band", "id": 5, "start": "1"}, {"kind": "nonsense"}, "garbage", {"kind": "text", "id": 6}]},
                "not a panel"
            ]
        }));
        assert_eq!(skipped, 3);
        assert_eq!(doc.page.width, 7.2);
        assert_eq!(doc.page.font, crate::plot::text::DEFAULT_FAMILY);
        let p = &doc.panels[0];
        assert_eq!((p.id, p.axes.title.as_str(), p.axes.xTickCount), (3, "T", 30.0));
        assert_eq!(p.legend.at, Some((0.1, 0.2)));
        assert_eq!(p.layers.iter().map(Layer::id).collect::<Vec<_>>(), [5, 6]);
        assert_eq!(p.bands().next().unwrap().start, 1.0);
    }

    #[test]
    fn alwaysHasAPanelAndRoundTrips() {
        let (empty, _) = Document::fromValue(&json!({}));
        assert_eq!(empty.panels.len(), 1);
        let mut doc = Document::default();
        doc.panels[0].id = 1;
        doc.panels[0].layers.push(Layer::Image(ImageLayer { id: 4, imageId: Some(9), ..Default::default() }));
        doc.panels[0].layers.push(Layer::Metric(MetricLayer { id: 5, ..Default::default() }));
        let v = serde_json::to_value(&doc).unwrap();
        assert!(v["panels"][0]["layers"][1]["metrics"]["RMSD"]["settings"]["decimals"].is_number());
        assert_eq!(v["panels"][0]["place"]["type"], "cell");
        let (back, skipped) = Document::fromValue(&v);
        assert_eq!(skipped, 0);
        assert_eq!(back, doc);
        assert_eq!(back.ids().collect::<Vec<_>>(), [1, 4, 5, 9]);
    }

    #[test]
    fn panelLabelsFollowReadingOrder() {
        let mut d = Document::default();
        assert_eq!(d.panelLabel(d.panels[0].id), None, "a lone panel has no label");
        d.panels = (0..4)
            .map(|i| Panel { id: 10 + i as i64, place: Placement::Cell(CellPlace { row: 1 - i / 2, col: i % 2, ..Default::default() }), ..Default::default() })
            .collect();
        // Panels 12 and 13 are in row 0, so they read first.
        assert_eq!(d.panelLabel(12).as_deref(), Some("(a)"));
        assert_eq!(d.panelLabel(13).as_deref(), Some("(b)"));
        assert_eq!(d.panelLabel(10).as_deref(), Some("(c)"));
        d.panels[0].label = Some("main".into());
        d.panels[1].label = Some(" ".into());
        assert_eq!(d.panelLabel(10).as_deref(), Some("main"));
        assert_eq!(d.panelLabel(11), None, "a blank label hides it");
        d.panelLabels.style = "A".into();
        assert_eq!(d.panelLabel(13).as_deref(), Some("B"));
        assert_eq!(PanelLabelStyle::default().format(27), "(ab)");
        d.panelLabels.show = false;
        assert_eq!(d.panelLabel(12), None);
    }
}
