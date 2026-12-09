//! SVG writing helpers: number formatting, escaping, paths, dashes, markers.

use std::fmt::Write;

/// Coordinates are in points; two decimals is sub-pixel even at 600 dpi.
pub fn num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_owned() }
}

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' => {}
            c => out.push(c),
        }
    }
    out
}

#[derive(Default)]
pub struct PathBuilder {
    pub d: String,
}

impl PathBuilder {
    pub fn moveTo(&mut self, x: f64, y: f64) {
        let _ = write!(self.d, "M{} {}", num(x), num(y));
    }

    pub fn lineTo(&mut self, x: f64, y: f64) {
        let _ = write!(self.d, "L{} {}", num(x), num(y));
    }

    pub fn close(&mut self) {
        self.d.push('Z');
    }

    pub fn isEmpty(&self) -> bool {
        self.d.is_empty()
    }

    /// A polyline that breaks wherever a point is not finite (NaN rows, or
    /// non-positive values on a log axis), like matplotlib does.
    pub fn polyline(&mut self, pts: impl Iterator<Item = (f64, f64)>) {
        let mut penDown = false;
        for (x, y) in pts {
            if !x.is_finite() || !y.is_finite() {
                penDown = false;
                continue;
            }
            if penDown {
                self.lineTo(x, y);
            } else {
                self.moveTo(x, y);
                penDown = true;
            }
        }
    }
}

/// matplotlib's dash patterns, scaled by line width (`lines.scale_dashes`).
pub fn dashArray(style: &str, lineWidth: f64) -> Option<String> {
    let pattern: &[f64] = match style {
        "--" | "dashed" => &[3.7, 1.6],
        ":" | "dotted" => &[1.0, 1.65],
        "-." | "dashdot" => &[6.4, 1.6, 1.0, 1.6],
        _ => return None,
    };
    let w = lineWidth.max(0.1);
    Some(pattern.iter().map(|p| num(p * w)).collect::<Vec<_>>().join(" "))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Circle,
    Square,
    TriangleUp,
    Diamond,
    Plus,
    Cross,
    Star,
    Point,
}

impl Marker {
    /// matplotlib marker codes as stored in project files.
    pub fn parse(code: &str) -> Option<Marker> {
        Some(match code {
            "o" => Marker::Circle,
            "s" => Marker::Square,
            "^" => Marker::TriangleUp,
            "D" | "d" => Marker::Diamond,
            "+" => Marker::Plus,
            "x" => Marker::Cross,
            "*" => Marker::Star,
            "." => Marker::Point,
            _ => return None,
        })
    }

    pub fn isFilled(self) -> bool {
        !matches!(self, Marker::Plus | Marker::Cross)
    }

    /// Append this marker, `size` pt across, centred at (cx, cy).
    pub fn appendPath(self, d: &mut String, cx: f64, cy: f64, size: f64) {
        let r = size / 2.0;
        let mut p = |pts: &[(f64, f64)], close: bool| {
            for (i, (x, y)) in pts.iter().enumerate() {
                let _ = write!(d, "{}{} {}", if i == 0 { 'M' } else { 'L' }, num(cx + x), num(cy + y));
            }
            if close {
                d.push('Z');
            }
        };
        match self {
            Marker::Circle | Marker::Point => {
                let r = if self == Marker::Point { r / 2.0 } else { r };
                let _ = write!(
                    d,
                    "M{} {}a{} {} 0 1 0 {} 0a{} {} 0 1 0 {} 0Z",
                    num(cx - r), num(cy), num(r), num(r), num(2.0 * r), num(r), num(r), num(-2.0 * r)
                );
            }
            Marker::Square => p(&[(-r, -r), (r, -r), (r, r), (-r, r)], true),
            Marker::TriangleUp => p(&[(0.0, -r), (-r, r), (r, r)], true),
            Marker::Diamond => {
                let k = r * std::f64::consts::SQRT_2;
                p(&[(0.0, -k), (k, 0.0), (0.0, k), (-k, 0.0)], true);
            }
            Marker::Plus => {
                p(&[(-r, 0.0), (r, 0.0)], false);
                p(&[(0.0, -r), (0.0, r)], false);
            }
            Marker::Cross => {
                let k = r;
                p(&[(-k, -k), (k, k)], false);
                p(&[(-k, k), (k, -k)], false);
            }
            Marker::Star => {
                let pts: Vec<(f64, f64)> = (0..10)
                    .map(|i| {
                        let rad = if i % 2 == 0 { r } else { r * 0.381966 };
                        let a = -std::f64::consts::FRAC_PI_2 + f64::from(i) * std::f64::consts::PI / 5.0;
                        (rad * a.cos(), rad * a.sin())
                    })
                    .collect();
                p(&pts, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbersAreCompact() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(1.256), "1.26");
        assert_eq!(num(-0.001), "0");
        assert_eq!(num(f64::NAN), "0");
    }

    #[test]
    fn polylineBreaksOnGaps() {
        let mut p = PathBuilder::default();
        p.polyline([(0.0, 0.0), (1.0, 1.0), (f64::NAN, 0.0), (2.0, 2.0), (3.0, 3.0)].into_iter());
        assert_eq!(p.d, "M0 0L1 1M2 2L3 3");
    }

    #[test]
    fn dashesScaleWithWidth() {
        assert_eq!(dashArray("--", 2.0).unwrap(), "7.4 3.2");
        assert!(dashArray("-", 2.0).is_none());
    }

    #[test]
    fn markersParseAndDraw() {
        for code in ["o", "s", "^", "D", "+", "x", "*", "."] {
            let m = Marker::parse(code).unwrap();
            let mut d = String::new();
            m.appendPath(&mut d, 5.0, 5.0, 4.0);
            assert!(d.starts_with('M'), "{code}");
        }
        assert!(Marker::parse("?").is_none());
        assert_eq!(esc("a<b & \"c\""), "a&lt;b &amp; &quot;c&quot;");
    }
}
