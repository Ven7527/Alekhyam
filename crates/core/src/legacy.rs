//! Format 1 projects, as written by the Python app and the first Rust
//! version: flat lists of rows per kind, a `zorder` on each, and one block
//! of axis/label settings. Read leniently (every field has an
//! appearance-preserving default) and upgraded to the current model.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::lenient::*;
use crate::model::{
    AxesSettings, BandLayer, CoordType, Document, FitLayer, ImageLayer, Layer, Legend, MetricLayer, Metrics, Orientation, Page, Panel,
    RefLineLayer, SeriesKind, SeriesLayer, ShapeLayer, TextLayer,
};

/// A column reference: (file label, column name). Serialised as a 2-array.
pub type ColumnSpec = (String, String);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeriesEntry {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
    pub xData: Option<ColumnSpec>,
    pub yData: Option<ColumnSpec>,
    pub kind: SeriesKind,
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
    #[serde(deserialize_with = "lenientF64")]
    pub zorder: f64,
}

impl Default for SeriesEntry {
    fn default() -> Self {
        Self {
            id: 0,
            show: true,
            xData: None,
            yData: None,
            kind: SeriesKind::Line,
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
            zorder: 3.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RefLineEntry {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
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
    #[serde(deserialize_with = "lenientF64")]
    pub zorder: f64,
}

impl Default for RefLineEntry {
    fn default() -> Self {
        Self {
            id: 0,
            show: true,
            orientation: Orientation::Horizontal,
            position: 0.0,
            color: None,
            linestyle: "--".into(),
            linewidth: 1.5,
            alpha: 0.8,
            zorder: 2.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FillEntry {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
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
    #[serde(deserialize_with = "lenientF64")]
    pub zorder: f64,
}

impl Default for FillEntry {
    fn default() -> Self {
        Self {
            id: 0,
            show: true,
            orientation: Orientation::Horizontal,
            start: 0.0,
            end: 1.0,
            color: None,
            alpha: 0.2,
            legendLabel: String::new(),
            zorder: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnnotationEntry {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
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
    #[serde(deserialize_with = "lenientF64")]
    pub zorder: f64,
}

impl Default for AnnotationEntry {
    fn default() -> Self {
        Self {
            id: 0,
            show: true,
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
            zorder: 4.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShapeEntry {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    #[serde(deserialize_with = "lenientString")]
    pub kind: String,
    #[serde(deserialize_with = "lenientBool")]
    pub show: bool,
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
    #[serde(deserialize_with = "lenientBool")]
    pub locked: bool,
    #[serde(deserialize_with = "lenientOptString")]
    pub color: Option<String>,
    #[serde(deserialize_with = "lenientOptString")]
    pub fill: Option<String>,
    #[serde(deserialize_with = "lenientF64")]
    pub alpha: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub linewidth: f64,
    pub imageId: Option<i64>,
    #[serde(deserialize_with = "lenientOptString")]
    pub path: Option<String>,
    #[serde(deserialize_with = "lenientF64")]
    pub zorder: f64,
}

impl Default for ShapeEntry {
    fn default() -> Self {
        Self {
            id: 0,
            kind: "rect".into(),
            show: true,
            x: 0.32,
            y: 0.45,
            w: 0.2,
            h: 0.2,
            angle: 0.0,
            locked: false,
            color: Some("#e4572e".into()),
            fill: None,
            alpha: 1.0,
            linewidth: 2.0,
            imageId: None,
            path: None,
            zorder: 5.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ComparisonEntry {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    pub refData: Option<ColumnSpec>,
    pub cmpData: Option<ColumnSpec>,
    pub metrics: Metrics,
    /// Stacking of the metric labels; text sits at 4 by default.
    #[serde(deserialize_with = "lenientF64")]
    pub zorder: f64,
}

impl Default for ComparisonEntry {
    fn default() -> Self {
        Self { id: 0, refData: None, cmpData: None, metrics: Metrics::default(), zorder: 4.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FitEntry {
    #[serde(deserialize_with = "lenientI64")]
    pub id: i64,
    pub xData: Option<ColumnSpec>,
    pub yData: Option<ColumnSpec>,
    #[serde(deserialize_with = "lenientString")]
    pub model: String,
    #[serde(deserialize_with = "lenientString")]
    pub p0: String,
    #[serde(deserialize_with = "lenientBool")]
    pub overlay: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub showEq: bool,
    #[serde(deserialize_with = "lenientOptString")]
    pub color: Option<String>,
    /// Stacking of the fitted curve; series sit at 3 by default.
    #[serde(deserialize_with = "lenientF64")]
    pub zorder: f64,
}

impl Default for FitEntry {
    fn default() -> Self {
        Self { id: 0, xData: None, yData: None, model: String::new(), p0: String::new(), overlay: true, showEq: true, color: None, zorder: 3.0 }
    }
}

/// Axis, label, font, legend and grid settings — the "template".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    #[serde(deserialize_with = "lenientString")]
    pub version: String,
    #[serde(deserialize_with = "lenientString")]
    pub title: String,
    #[serde(deserialize_with = "lenientString")]
    pub xLabel: String,
    #[serde(deserialize_with = "lenientString")]
    pub yLabel: String,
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
    #[serde(deserialize_with = "lenientString")]
    pub fontFamily: String,
    #[serde(deserialize_with = "lenientF64")]
    pub axisLabelSize: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub titleSize: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub legendSize: f64,
    #[serde(deserialize_with = "lenientBool")]
    pub showLegend: bool,
    #[serde(deserialize_with = "lenientString")]
    pub legendPos: String,
    #[serde(deserialize_with = "lenientBool")]
    pub legendFrame: bool,
    #[serde(deserialize_with = "lenientBool")]
    pub showGrid: bool,
    /// Figure size in inches for screen and export; 0 means "fill the
    /// window" (the size follows the plot area, as it always did).
    #[serde(deserialize_with = "lenientF64")]
    pub figureWidth: f64,
    #[serde(deserialize_with = "lenientF64")]
    pub figureHeight: f64,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            version: crate::VERSION.into(),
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
            fontFamily: crate::plot::text::DEFAULT_FAMILY.into(),
            axisLabelSize: 10.0,
            titleSize: 12.0,
            legendSize: 10.0,
            showLegend: true,
            legendPos: "best".into(),
            legendFrame: true,
            showGrid: false,
            figureWidth: 0.0,
            figureHeight: 0.0,
        }
    }
}

impl UiSettings {
    /// Parse leniently: any field that cannot be read falls back to its
    /// default instead of rejecting the whole template.
    pub fn fromValue(value: &Value) -> Self {
        if let Ok(s) = serde_json::from_value::<UiSettings>(value.clone()) {
            return s.clamped();
        }
        let mut merged = serde_json::to_value(UiSettings::default()).unwrap_or(Value::Null);
        if let (Value::Object(base), Value::Object(given)) = (&mut merged, value) {
            for (k, v) in given {
                if base.contains_key(k) {
                    let mut trial = base.clone();
                    trial.insert(k.clone(), v.clone());
                    if serde_json::from_value::<UiSettings>(Value::Object(trial)).is_ok() {
                        base.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        serde_json::from_value::<UiSettings>(merged).unwrap_or_default().clamped()
    }

    /// Keep numbers inside the ranges the controls offer.
    pub fn clamped(mut self) -> Self {
        let c = |v: f64, lo: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.xTickSize = c(self.xTickSize, 6.0, 24.0, 11.0).round();
        self.yTickSize = c(self.yTickSize, 6.0, 24.0, 11.0).round();
        self.xTickCount = c(self.xTickCount, 2.0, 30.0, 8.0).round();
        self.yTickCount = c(self.yTickCount, 2.0, 30.0, 8.0).round();
        self.axisLabelSize = c(self.axisLabelSize, 6.0, 40.0, 10.0).round();
        self.titleSize = c(self.titleSize, 6.0, 48.0, 12.0).round();
        self.legendSize = c(self.legendSize, 6.0, 32.0, 10.0).round();
        self.boxAspectW = c(self.boxAspectW, 0.1, 20.0, 4.0);
        self.boxAspectH = c(self.boxAspectH, 0.1, 20.0, 3.0);
        // A fixed size is 1–40 in on each side; anything else means "fit".
        let size = |v: f64| if v.is_finite() && v >= 1.0 { v.min(40.0) } else { 0.0 };
        self.figureWidth = size(self.figureWidth);
        self.figureHeight = size(self.figureHeight);
        if self.figureWidth == 0.0 || self.figureHeight == 0.0 {
            self.figureWidth = 0.0;
            self.figureHeight = 0.0;
        }
        self
    }
}

/// The whole editable state. Undo/redo snapshot this as a unit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LegacyDocument {
    pub series: Vec<SeriesEntry>,
    pub refLines: Vec<RefLineEntry>,
    pub fills: Vec<FillEntry>,
    pub annotations: Vec<AnnotationEntry>,
    pub shapes: Vec<ShapeEntry>,
    pub comparisons: Vec<ComparisonEntry>,
    pub fits: Vec<FitEntry>,
    /// Lower-left corner (axes fractions) of a dragged legend; None means
    /// the named position from the settings applies.
    pub legendLoc: Option<(f64, f64)>,
    pub ui: UiSettings,
}

impl LegacyDocument {
    /// Every id in use, across all row kinds.
    pub fn ids(&self) -> impl Iterator<Item = i64> + '_ {
        self.series
            .iter()
            .map(|e| e.id)
            .chain(self.refLines.iter().map(|e| e.id))
            .chain(self.fills.iter().map(|e| e.id))
            .chain(self.annotations.iter().map(|e| e.id))
            .chain(self.shapes.iter().map(|e| e.id))
            .chain(self.shapes.iter().filter_map(|e| e.imageId))
            .chain(self.comparisons.iter().map(|e| e.id))
            .chain(self.fits.iter().map(|e| e.id))
    }

    /// Read a list of rows, skipping (and counting) rows that are not
    /// objects of the expected shape rather than failing the whole file.
    pub fn rowsFrom<T: for<'de> Deserialize<'de>>(value: Option<&Value>, skipped: &mut usize) -> Vec<T> {
        match value {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|v| match serde_json::from_value(v.clone()) {
                    Ok(row) => Some(row),
                    Err(_) => {
                        *skipped += 1;
                        None
                    }
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Build from a project/JSON object, tolerating malformed rows.
    pub fn fromValue(value: &Value) -> (Self, usize) {
        let mut skipped = 0;
        let legendLoc = match value.get("legendLoc") {
            Some(Value::Array(a)) if a.len() == 2 => match (a[0].as_f64(), a[1].as_f64()) {
                (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Some((x, y)),
                _ => None,
            },
            _ => None,
        };
        let doc = LegacyDocument {
            series: Self::rowsFrom(value.get("series"), &mut skipped),
            refLines: Self::rowsFrom(value.get("refLines"), &mut skipped),
            fills: Self::rowsFrom(value.get("fills"), &mut skipped),
            annotations: Self::rowsFrom(value.get("annotations"), &mut skipped),
            shapes: Self::rowsFrom(value.get("shapes"), &mut skipped),
            comparisons: Self::rowsFrom(value.get("comparisons"), &mut skipped),
            fits: Self::rowsFrom(value.get("fits"), &mut skipped),
            legendLoc,
            ui: value.get("ui").map(UiSettings::fromValue).unwrap_or_default(),
        };
        (doc, skipped)
    }
}

impl UiSettings {
    /// The page, axes and legend settings these flat keys describe.
    pub fn split(&self, legendAt: Option<(f64, f64)>) -> (Page, AxesSettings, Legend) {
        let u = self.clone().clamped();
        let page = Page { width: u.figureWidth, height: u.figureHeight, unit: "in".into(), font: u.fontFamily.clone() }.clamped();
        let axes = AxesSettings {
            title: u.title,
            xLabel: u.xLabel,
            yLabel: u.yLabel,
            xMin: u.xMin,
            xMax: u.xMax,
            yMin: u.yMin,
            yMax: u.yMax,
            xLog: u.xLog,
            yLog: u.yLog,
            reverseX: u.reverseX,
            reverseY: u.reverseY,
            equalAspect: u.equalAspect,
            boxAspect: u.boxAspect,
            boxAspectW: u.boxAspectW,
            boxAspectH: u.boxAspectH,
            xTickSize: u.xTickSize,
            xTickCount: u.xTickCount,
            yTickSize: u.yTickSize,
            yTickCount: u.yTickCount,
            axisLabelSize: u.axisLabelSize,
            titleSize: u.titleSize,
            showGrid: u.showGrid,
        };
        let legend = Legend { show: u.showLegend, position: u.legendPos, at: legendAt, frame: u.legendFrame, size: u.legendSize, order: Vec::new() };
        (page, axes, legend)
    }

    /// Flat keys for a template, from a page and one panel's settings.
    pub fn join(page: &Page, axes: &AxesSettings, legend: &Legend) -> Self {
        let a = axes.clone();
        UiSettings {
            version: crate::VERSION.into(),
            title: a.title,
            xLabel: a.xLabel,
            yLabel: a.yLabel,
            xMin: a.xMin,
            xMax: a.xMax,
            yMin: a.yMin,
            yMax: a.yMax,
            xLog: a.xLog,
            yLog: a.yLog,
            reverseX: a.reverseX,
            reverseY: a.reverseY,
            equalAspect: a.equalAspect,
            boxAspect: a.boxAspect,
            boxAspectW: a.boxAspectW,
            boxAspectH: a.boxAspectH,
            xTickSize: a.xTickSize,
            xTickCount: a.xTickCount,
            yTickSize: a.yTickSize,
            yTickCount: a.yTickCount,
            fontFamily: page.font.clone(),
            axisLabelSize: a.axisLabelSize,
            titleSize: a.titleSize,
            legendSize: legend.size,
            showLegend: legend.show,
            legendPos: legend.position.clone(),
            legendFrame: legend.frame,
            showGrid: a.showGrid,
            figureWidth: page.width,
            figureHeight: page.height,
        }
    }
}

impl LegacyDocument {
    /// Format 2: one panel holding every row as a layer, in the order
    /// format 1 drew them (by `zorder`, ties in its fixed sequence of
    /// kinds), with the settings split between page, axes and legend.
    pub fn upgrade(self) -> Document {
        let mut rows: Vec<(f64, Layer)> = Vec::new();
        for e in self.fills {
            rows.push((e.zorder, Layer::Band(BandLayer {
                id: e.id, name: String::new(), show: e.show, locked: false,
                orientation: e.orientation, start: e.start, end: e.end, color: e.color, alpha: e.alpha, legendLabel: e.legendLabel,
            })));
        }
        for e in self.refLines {
            rows.push((e.zorder, Layer::RefLine(RefLineLayer {
                id: e.id, name: String::new(), show: e.show, locked: false,
                orientation: e.orientation, position: e.position, color: e.color, linestyle: e.linestyle, linewidth: e.linewidth, alpha: e.alpha,
            })));
        }
        let seriesOrder: Vec<i64> = self.series.iter().map(|e| e.id).chain(self.fits.iter().map(|e| e.id)).collect();
        for e in self.series {
            rows.push((e.zorder, Layer::Series(SeriesLayer {
                id: e.id, name: String::new(), show: e.show, locked: false,
                xData: e.xData, yData: e.yData, plot: e.kind, marker: e.marker, linestyle: e.linestyle, color: e.color,
                linewidth: e.linewidth, scatterSize: e.scatterSize, alpha: e.alpha, legendLabel: e.legendLabel, markerEdge: e.markerEdge,
                useRightAxis: e.useRightAxis, errData: e.errData, smoothing: e.smoothing, smoothWindow: e.smoothWindow, bins: e.bins,
                filterExpr: e.filterExpr, colorByCol: e.colorByCol,
            })));
        }
        for e in self.fits {
            rows.push((e.zorder, Layer::Fit(FitLayer {
                id: e.id, name: String::new(), show: true, locked: false,
                xData: e.xData, yData: e.yData, model: e.model, p0: e.p0, overlay: e.overlay, showEq: e.showEq, color: e.color,
            })));
        }
        for e in self.annotations {
            rows.push((e.zorder, Layer::Text(TextLayer {
                id: e.id, name: String::new(), show: e.show, locked: false,
                text: e.text, coordType: e.coordType, x: e.x, y: e.y, fontSize: e.fontSize, fontWeight: e.fontWeight,
                color: e.color, rotation: e.rotation, ha: e.ha, va: e.va,
            })));
        }
        for e in self.comparisons {
            rows.push((e.zorder, Layer::Metric(MetricLayer {
                id: e.id, name: String::new(), show: true, locked: false, refData: e.refData, cmpData: e.cmpData, metrics: e.metrics,
            })));
        }
        for e in self.shapes {
            let layer = if e.kind == "image" {
                Layer::Image(ImageLayer {
                    id: e.id, name: String::new(), show: e.show, locked: e.locked,
                    x: e.x, y: e.y, w: e.w, h: e.h, angle: e.angle, alpha: e.alpha, imageId: e.imageId, path: e.path,
                })
            } else {
                Layer::Shape(ShapeLayer {
                    id: e.id, name: String::new(), show: e.show, locked: e.locked, shape: e.kind,
                    x: e.x, y: e.y, w: e.w, h: e.h, angle: e.angle, color: e.color, fill: e.fill, alpha: e.alpha, linewidth: e.linewidth,
                })
            };
            rows.push((e.zorder, layer));
        }
        // Stable, so ties keep format 1's sequence of kinds and row order.
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let layers: Vec<Layer> = rows.into_iter().map(|(_, l)| l).collect();

        let (page, axes, mut legend) = self.ui.split(self.legendLoc);
        // Format 1 listed series (then fits) in row order whatever their
        // stacking; keep that order where the stack now says otherwise.
        let stacked: Vec<i64> = layers
            .iter()
            .filter(|l| matches!(l, Layer::Series(_)))
            .chain(layers.iter().filter(|l| matches!(l, Layer::Fit(_))))
            .map(Layer::id)
            .collect();
        if stacked != seriesOrder {
            legend.order = seriesOrder;
        }
        let maxId = layers.iter().map(Layer::id).chain(layers.iter().filter_map(|l| if let Layer::Image(i) = l { i.imageId } else { None })).max().unwrap_or(0);
        let panel = Panel { id: maxId + 1, axes, legend, layers, ..Panel::default() };
        Document { page, panels: vec![panel], ..Document::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pythonRowsDeserialise() {
        let row = json!({
            "id": 3, "show": true, "xData": ["a.csv", "t"], "yData": ["a.csv", "v"],
            "kind": "scatter", "marker": "o", "linestyle": "-", "color": "tab:blue",
            "linewidth": 2.5, "scatterSize": 60, "alpha": 0.9, "legendLabel": "",
            "markerEdge": true, "useRightAxis": false, "errData": null, "smoothing": false,
            "smoothWindow": 10, "bins": 20, "filterExpr": "", "colorByCol": null
        });
        let s: SeriesEntry = serde_json::from_value(row).unwrap();
        assert_eq!(s.kind, SeriesKind::Scatter);
        assert_eq!(s.xData, Some(("a.csv".into(), "t".into())));
        assert_eq!(s.zorder, 3.0); // missing in old files → default
    }

    #[test]
    fn lenientNumbersAndMalformedRowsSkipped() {
        let (doc, skipped) = LegacyDocument::fromValue(&json!({
            "series": [{"id": "7", "zorder": 2.5, "bins": "30"}, "garbage", {"id": 8, "xData": [1]}],
            "refLines": [{"id": 1, "orientation": "vertical", "position": "2.5"}],
            "legendLoc": [0.1, 0.2],
            "ui": {"xTickSize": "14", "titleSize": "huge", "showGrid": 1, "xTickCount": 99}
        }));
        assert_eq!(skipped, 2);
        assert_eq!(doc.series.len(), 1);
        assert_eq!(doc.series[0].id, 7);
        assert_eq!(doc.series[0].bins, 30.0);
        assert_eq!(doc.refLines[0].position, 2.5);
        assert_eq!(doc.legendLoc, Some((0.1, 0.2)));
        assert_eq!(doc.ui.xTickSize, 14.0);
        assert_eq!(doc.ui.titleSize, 12.0);
        assert!(doc.ui.showGrid);
        assert_eq!(doc.ui.xTickCount, 30.0);
    }

    #[test]
    fn roundTripsThroughJson() {
        let mut doc = LegacyDocument::default();
        doc.shapes.push(ShapeEntry { id: 4, imageId: Some(9), ..ShapeEntry::default() });
        doc.comparisons.push(ComparisonEntry { id: 5, ..Default::default() });
        let v = serde_json::to_value(&doc).unwrap();
        assert!(v["comparisons"][0]["metrics"]["RMSD"]["settings"]["decimals"].is_number());
        let (back, skipped) = LegacyDocument::fromValue(&v);
        assert_eq!(skipped, 0);
        assert_eq!(back, doc);
        assert_eq!(back.ids().collect::<Vec<_>>(), [4, 9, 5]);
    }

    #[test]
    fn upgradeStacksByZorderAndSplitsSettings() {
        let (doc, _) = LegacyDocument::fromValue(&json!({
            "series": [{"id": 1, "zorder": 7}, {"id": 2, "kind": "scatter"}],
            "fills": [{"id": 3}],
            "shapes": [{"id": 4, "kind": "image", "imageId": 4, "zorder": 0.5}, {"id": 5, "kind": "star", "locked": true}],
            "fits": [{"id": 6}],
            "comparisons": [{"id": 7}],
            "annotations": [{"id": 8, "text": "hi"}],
            "legendLoc": [0.3, 0.4],
            "ui": {"title": "T", "fontFamily": "DejaVu Sans", "figureWidth": 3.5, "figureHeight": 2.6, "legendSize": 12, "showLegend": false}
        }));
        let v2 = doc.upgrade();
        let p = &v2.panels[0];
        // image 0.5, band 1, series 2 (3), fit 6 (3), text 4, metric 4, star 5, series 1 (7)
        assert_eq!(p.layers.iter().map(Layer::id).collect::<Vec<_>>(), [4, 3, 2, 6, 8, 7, 5, 1]);
        assert_eq!(p.layers.iter().map(Layer::kind).collect::<Vec<_>>(), ["image", "band", "series", "fit", "text", "metric", "shape", "series"]);
        assert!(matches!(&p.layers[6], Layer::Shape(s) if s.shape == "star" && s.locked));
        assert!(matches!(&p.layers[2], Layer::Series(s) if s.plot == SeriesKind::Scatter));
        assert_eq!(p.legend.order, [1, 2, 6], "series 1 is stacked last but stays first in the legend");
        assert_eq!((p.legend.at, p.legend.size, p.legend.show), (Some((0.3, 0.4)), 12.0, false));
        assert_eq!(p.axes.title, "T");
        assert_eq!((v2.page.width, v2.page.height, v2.page.font.as_str()), (3.5, 2.6, "DejaVu Sans"));
        assert!(p.id > 8, "the panel gets an unused id");
    }

    #[test]
    fn upgradeLeavesLegendOrderEmptyWhenStackAgrees() {
        let (doc, _) = LegacyDocument::fromValue(&json!({"series": [{"id": 1}, {"id": 2}], "fits": [{"id": 3}]}));
        assert!(doc.upgrade().panels[0].legend.order.is_empty());
    }

    #[test]
    fn templatesSplitAndJoinLosslessly() {
        let ui = UiSettings { title: "x".into(), legendPos: "lower left".into(), figureWidth: 6.0, figureHeight: 4.0, ..UiSettings::default() };
        let (page, axes, legend) = ui.split(None);
        assert_eq!(UiSettings::join(&page, &axes, &legend), ui);
    }
}
