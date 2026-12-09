//! The editable document: every row in every table of the side panel plus the
//! axis/label settings. It serialises to exactly the keys the Python app
//! wrote into `.plot` files, and every field has an appearance-preserving
//! default so older or hand-edited files keep loading.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// A column reference: (file label, column name). Serialised as a 2-array.
pub type ColumnSpec = (String, String);

/// Accept numbers, numeric strings, and booleans for numeric fields — the
/// project and template files are plain JSON people do edit by hand.
fn lenientF64<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().ok_or_else(|| serde::de::Error::custom("bad number")),
        Value::String(s) => s.trim().parse().map_err(|_| serde::de::Error::custom(format!("'{s}' is not a number"))),
        Value::Bool(b) => Ok(if b { 1.0 } else { 0.0 }),
        other => Err(serde::de::Error::custom(format!("expected a number, got {other}"))),
    }
}

fn lenientI64<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    lenientF64(d).map(|v| v as i64)
}

fn lenientBool<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    match Value::deserialize(d)? {
        Value::Bool(b) => Ok(b),
        Value::Number(n) => Ok(n.as_f64().unwrap_or(0.0) != 0.0),
        Value::String(s) => Ok(matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes")),
        Value::Null => Ok(false),
        other => Err(serde::de::Error::custom(format!("expected true/false, got {other}"))),
    }
}

/// A `null` colour means "automatic"; anything unparseable is kept as-is
/// and resolved (or ignored) at draw time.
fn lenientOptString<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) if !s.is_empty() => Some(s),
        _ => None,
    })
}

fn lenientString<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        Value::Null => String::new(),
        other => other.to_string(),
    })
}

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
pub struct Document {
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

impl Document {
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
        let doc = Document {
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
        let (doc, skipped) = Document::fromValue(&json!({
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
        let mut doc = Document::default();
        doc.shapes.push(ShapeEntry { id: 4, imageId: Some(9), ..ShapeEntry::default() });
        doc.comparisons.push(ComparisonEntry { id: 5, ..Default::default() });
        let v = serde_json::to_value(&doc).unwrap();
        assert!(v["comparisons"][0]["metrics"]["RMSD"]["settings"]["decimals"].is_number());
        let (back, skipped) = Document::fromValue(&v);
        assert_eq!(skipped, 0);
        assert_eq!(back, doc);
        assert_eq!(back.ids().collect::<Vec<_>>(), [4, 9, 5]);
    }
}
