//! Legend layout and drawing, with matplotlib's spacing (in font-size units)
//! and its `best` placement: try the standard spots in order and take the
//! first that covers no data, else the one covering the least.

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
    data: &[(f64, f64)],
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
            let mut best = (usize::MAX, at(ORDER[0]));
            for code in ORDER {
                let (x, y) = at(code);
                let bad = data.iter().filter(|(px, py)| *px >= x && *px <= x + w && *py >= y && *py <= y + h).count();
                if bad < best.0 {
                    best = (bad, (x, y));
                    if bad == 0 {
                        break;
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
