//! Legend layout and drawing, with matplotlib's spacing (in font-size units)
//! and a `best` placement in the spirit of matplotlib's: try the standard
//! spots in order and take the first that hides nothing. Data points, the
//! segments joining them, and boxes of text and shapes all count against a
//! spot. When every standard spot hides something, a finer grid of
//! positions is searched for a clearer one.

use std::fmt::Write;

use super::figure::{LegendPos, Rect};
use super::svg::{dashArray, num, Marker, PathBuilder};
use super::text::{FontBook, RichText, TextStyle};
use crate::color::Rgba;

const BORDER_PAD: f64 = 0.4;
const LABEL_SPACING: f64 = 0.5;
const HANDLE_LENGTH: f64 = 2.0;
const HANDLE_HEIGHT: f64 = 0.7;
const HANDLE_TEXT_PAD: f64 = 0.8;
const BORDER_AXES_PAD: f64 = 0.5;

pub enum LegendHandle {
    Line { color: Rgba, alpha: f64, width: f64, style: String, marker: Option<Marker>, edge: bool, errorBar: bool },
    Marker { marker: Marker, size: f64, color: Rgba, alpha: f64, edge: bool },
    Patch { color: Rgba, alpha: f64, edge: bool },
}

pub struct LegendEntry {
    pub seriesId: Option<i64>,
    pub label: String,
    pub handle: LegendHandle,
}

/// What the legend should avoid covering, in pixels.
#[derive(Default)]
pub struct Obstacles {
    pub points: Vec<(f64, f64)>,
    pub segments: Vec<((f64, f64), (f64, f64))>,
    pub boxes: Vec<Rect>,
}

/// A box hiding text or a shape is worse than one hiding a few points.
const BOX_WEIGHT: usize = 5;
/// Positions per side of the fallback search grid.
const GRID_STEPS: usize = 9;

impl Obstacles {
    fn badness(&self, r: &Rect) -> usize {
        let inside = |(x, y): (f64, f64)| x >= r.x0 && x <= r.x1 && y >= r.y0 && y <= r.y1;
        let points = self.points.iter().filter(|p| inside(**p)).count();
        let segments = self.segments.iter().filter(|(a, b)| !inside(*a) && !inside(*b) && segmentCrosses(*a, *b, r)).count();
        let boxes = self.boxes.iter().filter(|b| b.x0 < r.x1 && b.x1 > r.x0 && b.y0 < r.y1 && b.y1 > r.y0).count();
        points + segments + BOX_WEIGHT * boxes
    }
}

/// Whether a segment with both ends outside `r` passes through it
/// (Liang–Barsky clipping).
fn segmentCrosses((x0, y0): (f64, f64), (x1, y1): (f64, f64), r: &Rect) -> bool {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [(-dx, x0 - r.x0), (dx, r.x1 - x0), (-dy, y0 - r.y0), (dy, r.y1 - y0)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

pub struct PlacedLegend {
    pub frame: Rect,
    /// One rectangle per entry (handle + label), for click-to-toggle.
    pub rows: Vec<Rect>,
}

pub fn layout(
    fonts: &FontBook,
    family: &str,
    size: f64,
    entries: &[LegendEntry],
    axes: Rect,
    pos: &LegendPos,
    avoid: &Obstacles,
) -> PlacedLegend {
    let style = TextStyle::new(family, size);
    let exts: Vec<_> = entries.iter().map(|e| fonts.measure(&RichText::parse(&e.label), &style)).collect();
    let textW = exts.iter().map(|e| e.width).fold(0.0, f64::max);
    let rowHeights: Vec<f64> = exts.iter().map(|e| e.height().max(HANDLE_HEIGHT * size)).collect();
    let w = 2.0 * BORDER_PAD * size + HANDLE_LENGTH * size + HANDLE_TEXT_PAD * size + textW;
    let h = 2.0 * BORDER_PAD * size + rowHeights.iter().sum::<f64>() + LABEL_SPACING * size * (entries.len().saturating_sub(1)) as f64;
    let pad = BORDER_AXES_PAD * size;

    let at = |code: &str| -> (f64, f64) {
        let (l, r) = (axes.x0 + pad, axes.x1 - pad - w);
        let (t, b) = (axes.y0 + pad, axes.y1 - pad - h);
        let (cx, cy) = ((axes.x0 + axes.x1 - w) / 2.0, (axes.y0 + axes.y1 - h) / 2.0);
        match code {
            "upper left" => (l, t),
            "lower left" => (l, b),
            "lower right" => (r, b),
            "right" | "center right" => (r, cy),
            "center left" => (l, cy),
            "lower center" => (cx, b),
            "upper center" => (cx, t),
            "center" => (cx, cy),
            _ => (r, t),
        }
    };
    let (x0, y0) = match pos {
        LegendPos::At(fx, fy) => (axes.x0 + fx * axes.width(), axes.y1 - fy * axes.height() - h),
        LegendPos::Named(name) if name == "best" => {
            const ORDER: [&str; 9] =
                ["upper right", "upper left", "lower left", "lower right", "center right", "center left", "lower center", "upper center", "center"];
            let bad = |(x, y): (f64, f64)| avoid.badness(&Rect { x0: x, y0: y, x1: x + w, y1: y + h });
            let mut best = (usize::MAX, at(ORDER[0]));
            for code in ORDER {
                let spot = at(code);
                let b = bad(spot);
                if b < best.0 {
                    best = (b, spot);
                    if b == 0 {
                        break;
                    }
                }
            }
            if best.0 > 0 {
                // Nothing standard is clear; look between the standard spots.
                let (l, r) = (axes.x0 + pad, (axes.x1 - pad - w).max(axes.x0 + pad));
                let (t, b) = (axes.y0 + pad, (axes.y1 - pad - h).max(axes.y0 + pad));
                let step = |a: f64, z: f64, i: usize| a + (z - a) * i as f64 / (GRID_STEPS - 1) as f64;
                for j in 0..GRID_STEPS {
                    for i in 0..GRID_STEPS {
                        let spot = (step(l, r, i), step(t, b, j));
                        let score = bad(spot);
                        if score < best.0 {
                            best = (score, spot);
                        }
                    }
                }
            }
            best.1
        }
        LegendPos::Named(name) => at(name),
    };
    let frame = Rect { x0, y0, x1: x0 + w, y1: y0 + h };
    let mut rows = Vec::new();
    let mut y = y0 + BORDER_PAD * size;
    for rh in &rowHeights {
        rows.push(Rect { x0: x0 + BORDER_PAD * size * 0.5, y0: y - LABEL_SPACING * size * 0.5, x1: x0 + w - BORDER_PAD * size * 0.5, y1: y + rh + LABEL_SPACING * size * 0.5 });
        y += rh + LABEL_SPACING * size;
    }
    PlacedLegend { frame, rows }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    _fonts: &FontBook,
    family: &str,
    size: f64,
    entries: &[LegendEntry],
    placed: &PlacedLegend,
    frame: bool,
    ink: Rgba,
    text: impl Fn(f64, f64, &RichText, &TextStyle, &str, &str) -> String,
) -> String {
    let style = TextStyle::new(family, size);
    let f = placed.frame;
    let mut svg = String::new();
    if frame {
        let r = 0.2 * size;
        let _ = write!(
            svg,
            r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="#ffffff" fill-opacity="0.8" stroke="{}" stroke-width="1"/>"##,
            num(f.x0), num(f.y0), num(f.width()), num(f.height()), num(r), ink.hex()
        );
    }
    let hx0 = f.x0 + BORDER_PAD * size;
    let hx1 = hx0 + HANDLE_LENGTH * size;
    let tx = hx1 + HANDLE_TEXT_PAD * size;
    for (entry, row) in entries.iter().zip(&placed.rows) {
        let cy = (row.y0 + row.y1) / 2.0;
        let cx = (hx0 + hx1) / 2.0;
        match &entry.handle {
            LegendHandle::Line { color, alpha, width, style: ls, marker, edge, errorBar } => {
                if *errorBar {
                    let half = HANDLE_HEIGHT * size;
                    let _ = write!(
                        svg,
                        r#"<path d="M{cx} {a}L{cx} {b}M{l} {a}L{r} {a}M{l} {b}L{r} {b}" stroke="{}" stroke-opacity="{}" stroke-width="1"/>"#,
                        color.hex(), num(*alpha),
                        cx = num(cx), a = num(cy - half), b = num(cy + half), l = num(cx - 3.0), r = num(cx + 3.0)
                    );
                }
                let dash = dashArray(ls, *width).map_or(String::new(), |d| format!(r#" stroke-dasharray="{d}""#));
                let _ = write!(
                    svg,
                    r#"<path d="M{} {y}L{} {y}" stroke="{}" stroke-opacity="{}" stroke-width="{}"{dash}/>"#,
                    num(hx0), num(hx1), color.hex(), num(*alpha), num(*width), y = num(cy)
                );
                if let Some(m) = marker {
                    svg += &markerSvg(*m, cx, cy, super::figure::LINE_MARKER_SIZE, *color, *alpha, *edge);
                }
            }
            LegendHandle::Marker { marker, size: ms, color, alpha, edge } => {
                svg += &markerSvg(*marker, cx, cy, *ms, *color, *alpha, *edge);
            }
            LegendHandle::Patch { color, alpha, edge } => {
                let h = HANDLE_HEIGHT * size;
                let stroke = if *edge { r##" stroke="#000000" stroke-width="0.5""## } else { "" };
                let _ = write!(
                    svg,
                    r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}" fill-opacity="{}"{stroke}/>"#,
                    num(hx0), num(cy - h / 2.0), num(hx1 - hx0), num(h), color.hex(), num(*alpha)
                );
            }
        }
        svg += &text(tx, cy, &RichText::parse(&entry.label), &style, "left", "center");
    }
    svg
}

fn markerSvg(m: Marker, cx: f64, cy: f64, size: f64, color: Rgba, alpha: f64, edge: bool) -> String {
    let mut p = PathBuilder::default();
    m.appendPath(&mut p.d, cx, cy, size);
    if m.isFilled() {
        let e = if edge { r##" stroke="#000000" stroke-width="1.4""## } else { "" };
        format!(r#"<path d="{}" fill="{}" fill-opacity="{}"{e}/>"#, p.d, color.hex(), num(alpha))
    } else {
        format!(r#"<path d="{}" fill="none" stroke="{}" stroke-opacity="{}" stroke-width="1.4"/>"#, p.d, color.hex(), num(alpha))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AXES: Rect = Rect { x0: 0.0, y0: 0.0, x1: 400.0, y1: 300.0 };

    fn entries() -> Vec<LegendEntry> {
        let line = LegendHandle::Line { color: Rgba::BLACK, alpha: 1.0, width: 1.0, style: "-".into(), marker: None, edge: false, errorBar: false };
        vec![LegendEntry { seriesId: Some(1), label: "signal".into(), handle: line }]
    }

    fn place(avoid: &Obstacles) -> Rect {
        let fonts = FontBook::bundled();
        layout(&fonts, "DejaVu Sans", 10.0, &entries(), AXES, &LegendPos::Named("best".into()), avoid).frame
    }

    #[test]
    fn segmentsThatPassThroughCount() {
        let r = Rect { x0: 10.0, y0: 10.0, x1: 20.0, y1: 20.0 };
        assert!(segmentCrosses((0.0, 15.0), (30.0, 15.0), &r));
        assert!(segmentCrosses((0.0, 0.0), (30.0, 30.0), &r));
        assert!(!segmentCrosses((0.0, 0.0), (30.0, 0.0), &r));
        assert!(!segmentCrosses((0.0, 25.0), (5.0, 30.0), &r));
    }

    #[test]
    fn aSparseLineThroughTheCornerMovesTheLegend() {
        // Two points outside the corner, joined by a line straight through it.
        let (a, b) = ((300.0, 0.0), (400.0, 40.0));
        let avoid = Obstacles { points: vec![a, b], segments: vec![(a, b)], boxes: vec![] };
        let upperRight = Rect { x0: 330.0, y0: 5.0, x1: 395.0, y1: 25.0 };
        assert!(avoid.badness(&upperRight) > 0, "points alone would not notice");
        let f = place(&avoid);
        assert_eq!(avoid.badness(&f), 0);
        assert!(f.x0 < 100.0, "upper left is clear: {f:?}");
    }

    #[test]
    fn textAndShapesAreAvoided() {
        let avoid = Obstacles { boxes: vec![Rect { x0: 200.0, y0: 0.0, x1: 400.0, y1: 80.0 }], ..Default::default() };
        let f = place(&avoid);
        assert_eq!(avoid.badness(&f), 0);
    }

    #[test]
    fn aGapBetweenStandardSpotsIsFound() {
        // Every standard spot is covered by a box; a band down the middle
        // of the left half is the only clear area.
        let boxes = vec![
            Rect { x0: 0.0, y0: 0.0, x1: 60.0, y1: 300.0 },
            Rect { x0: 180.0, y0: 0.0, x1: 400.0, y1: 300.0 },
        ];
        let avoid = Obstacles { boxes, ..Default::default() };
        let f = place(&avoid);
        assert_eq!(avoid.badness(&f), 0, "{f:?}");
        assert!(f.x0 >= 60.0 && f.x1 <= 180.0);
    }
}
