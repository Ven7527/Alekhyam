//! The hover readout: nearest plotted point to the cursor.

use serde::Serialize;

use super::figure::{FigureLayout, FigureSpec, SeriesKind};
use crate::data::dates;
use crate::format::formatG;

/// Search radius around the cursor, in pixels.
pub const HOVER_RADIUS_PX: f64 = 18.0;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HoverInfo {
    pub px: f64,
    pub py: f64,
    pub color: String,
    pub label: String,
    pub xText: String,
    pub yText: String,
    /// The series row the point belongs to (None for fit overlays).
    pub seriesId: Option<i64>,
}

/// Nearest (x, y) point of any line/scatter series within the radius, or
/// None. Points that do not map to the screen (NaN, ≤ 0 on a log axis) are
/// skipped individually rather than disqualifying their whole series.
pub fn nearest(spec: &FigureSpec, layout: &FigureLayout, px: f64, py: f64) -> Option<HoverInfo> {
    let a = layout.axes;
    if layout.placeholder || px < a.x0 || px > a.x1 || py < a.y0 || py > a.y1 {
        return None;
    }
    let mut best: Option<(f64, HoverInfo)> = None;
    for s in spec.series.iter().filter(|s| s.kind != SeriesKind::Histogram) {
        let ym = if s.rightAxis { layout.y2.unwrap_or(layout.y) } else { layout.y };
        for (&x, &y) in s.x.iter().zip(&s.y) {
            let (sx, sy) = (layout.x.toPixel(x), ym.toPixel(y));
            if !sx.is_finite() || !sy.is_finite() {
                continue;
            }
            let d2 = (sx - px).powi(2) + (sy - py).powi(2);
            if d2 <= HOVER_RADIUS_PX * HOVER_RADIUS_PX && best.as_ref().is_none_or(|(b, _)| d2 < *b) {
                let xText = if spec.xIsDate { dates::formatTimestamp(x, dates::allMidnight(&[x])) } else { formatG(x, 4) };
                best = Some((
                    d2,
                    HoverInfo { px: sx, py: sy, color: s.color.hex(), label: s.label.clone(), xText, yText: formatG(y, 4), seriesId: s.id },
                ));
            }
        }
    }
    best.map(|(_, h)| h)
}
