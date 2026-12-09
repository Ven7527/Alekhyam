//! Tick placement and labelling, following matplotlib's algorithms so figures
//! look the way the Python version drew them: `MaxNLocator` with the extended
//! step staircase, `AutoMinorLocator`, decade ticks on log axes, an
//! auto-interval date locator, and `ScalarFormatter`'s offset / power logic.

use crate::data::dates;
use crate::plot::text::RichText;

const MINUS: char = '\u{2212}';
const EXTENDED_STEPS: [f64; 10] = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0];

fn scaleRange(vmin: f64, vmax: f64, n: f64) -> (f64, f64) {
    let dv = (vmax - vmin).abs();
    let meanv = (vmax + vmin) / 2.0;
    let offset = if dv == 0.0 || meanv.abs() / dv < 100.0 {
        0.0
    } else {
        meanv.signum() * 10f64.powf(meanv.abs().log10().floor())
    };
    let scale = if dv == 0.0 { 1.0 } else { 10f64.powf((dv / n).log10().floor()) };
    (scale, offset)
}

/// matplotlib `MaxNLocator(nbins)` (min_n_ticks = 2). Returned ticks may
/// extend one step past the view; callers keep the in-range ones.
pub fn maxNLocator(vmin: f64, vmax: f64, nbins: usize) -> Vec<f64> {
    let (vmin, vmax) = (vmin.min(vmax), vmin.max(vmax));
    if !vmin.is_finite() || !vmax.is_finite() {
        return Vec::new();
    }
    let nbins = nbins.max(1) as f64;
    let (scale, offset) = scaleRange(vmin, vmax, nbins);
    let (lo, hi) = (vmin - offset, vmax - offset);
    let rawStep = (hi - lo) / nbins;
    let mut staircase: Vec<f64> = EXTENDED_STEPS[..9].iter().map(|s| 0.1 * s).collect();
    staircase.extend(EXTENDED_STEPS);
    staircase.push(10.0 * EXTENDED_STEPS[1]);
    let steps: Vec<f64> = staircase.iter().map(|s| s * scale).collect();
    let first = steps.iter().position(|&s| s >= rawStep).unwrap_or(steps.len() - 1);
    let mut ticks = Vec::new();
    for &step in &steps[first..] {
        let best = (lo / step).floor() * step;
        let edge = EdgeInteger::new(step, offset);
        let low = edge.le(lo - best);
        let high = edge.ge(hi - best);
        ticks = ((low as i64)..=(high as i64)).map(|k| k as f64 * step + best).collect::<Vec<_>>();
        if ticks.iter().filter(|&&t| t >= lo && t <= hi).count() >= 2 {
            break;
        }
    }
    ticks.iter().map(|t| cleanZero(t + offset)).collect()
}

/// matplotlib's `_Edge_integer`: floor/ceil that forgive float noise.
struct EdgeInteger {
    step: f64,
    tolerance: f64,
}

impl EdgeInteger {
    fn new(step: f64, offset: f64) -> Self {
        let tolerance = if offset != 0.0 {
            let digits = (offset.abs() / step).log10();
            1e-10f64.max(10f64.powf(digits - 12.0)).min(0.4999)
        } else {
            1e-10
        };
        Self { step, tolerance }
    }

    fn divmod(&self, x: f64) -> (f64, f64) {
        let d = (x / self.step).floor();
        (d, x - d * self.step)
    }

    fn le(&self, x: f64) -> f64 {
        let (d, m) = self.divmod(x);
        if (m / self.step - 1.0).abs() < self.tolerance { d + 1.0 } else { d }
    }

    fn ge(&self, x: f64) -> f64 {
        let (d, m) = self.divmod(x);
        if (m / self.step).abs() < self.tolerance { d } else { d + 1.0 }
    }
}

fn cleanZero(v: f64) -> f64 {
    if v.abs() < 1e-300 { 0.0 } else { v }
}

/// matplotlib `AutoMinorLocator`: 5 subdivisions for steps of 1/2.5/5,
/// otherwise 4.
pub fn autoMinor(majors: &[f64], vmin: f64, vmax: f64) -> Vec<f64> {
    if majors.len() < 2 {
        return Vec::new();
    }
    let step = majors[1] - majors[0];
    if step <= 0.0 {
        return Vec::new();
    }
    let mantissa = 10f64.powf(step.log10().rem_euclid(1.0));
    let ndivs = if [1.0, 2.5, 5.0, 10.0].iter().any(|m| (mantissa - m).abs() < 1e-8 * m) { 5.0 } else { 4.0 };
    let minorStep = step / ndivs;
    let (lo, hi) = (vmin.min(vmax), vmin.max(vmax));
    let start = ((lo - majors[0]) / minorStep).floor() as i64;
    let end = ((hi - majors[0]) / minorStep).ceil() as i64;
    (start..=end)
        .filter(|k| k.rem_euclid(ndivs as i64) != 0)
        .map(|k| majors[0] + k as f64 * minorStep)
        .filter(|&t| t >= lo && t <= hi)
        .collect()
}

/// Decade ticks for a log axis (values, not exponents), thinned with a
/// stride so at most ~9 are shown.
pub fn logMajors(vmin: f64, vmax: f64) -> Vec<f64> {
    let (lo, hi) = (vmin.min(vmax), vmin.max(vmax));
    if lo <= 0.0 || !lo.is_finite() || !hi.is_finite() {
        return Vec::new();
    }
    let (a, b) = (lo.log10().floor() as i32, hi.log10().ceil() as i32);
    let numdec = (b - a).max(1);
    let stride = ((numdec as f64) / 8.0).ceil().max(1.0) as i32;
    let start = a - a.rem_euclid(stride);
    (start..=b).step_by(stride as usize).map(|e| 10f64.powi(e)).filter(|&t| t >= lo * (1.0 - 1e-9) && t <= hi * (1.0 + 1e-9)).collect()
}

pub fn logMinors(vmin: f64, vmax: f64) -> Vec<f64> {
    let (lo, hi) = (vmin.min(vmax), vmin.max(vmax));
    if lo <= 0.0 || !lo.is_finite() || !hi.is_finite() || hi / lo > 1e12 {
        return Vec::new();
    }
    let (a, b) = (lo.log10().floor() as i32, hi.log10().ceil() as i32);
    (a..=b)
        .flat_map(|e| (2..10).map(move |m| f64::from(m) * 10f64.powi(e)))
        .filter(|&t| t >= lo && t <= hi)
        .collect()
}

pub fn logLabel(value: f64) -> RichText {
    let e = value.log10().round() as i32;
    RichText::power("10", &signed(e))
}

fn signed(e: i32) -> String {
    if e < 0 { format!("{MINUS}{}", -e) } else { e.to_string() }
}

/// The result of formatting a set of linear ticks.
#[derive(Clone, Debug, Default)]
pub struct TickLabels {
    pub labels: Vec<RichText>,
    /// `×10ⁿ` and/or `+offset` drawn at the end of the axis, if any.
    pub offsetText: Option<RichText>,
}

/// matplotlib `ScalarFormatter`: choose an offset and order of magnitude,
/// then the fewest decimals that still distinguish the ticks.
pub fn formatLinear(ticks: &[f64], vmin: f64, vmax: f64) -> TickLabels {
    if ticks.is_empty() {
        return TickLabels::default();
    }
    let offset = computeOffset(ticks);
    let order = {
        let val = ticks.iter().map(|t| (t - offset).abs()).fold(0.0f64, f64::max);
        if val == 0.0 {
            0
        } else {
            let oom = val.log10().floor() as i32;
            if oom <= -5 || oom >= 6 { oom } else { 0 }
        }
    };
    let scale = 10f64.powi(order);
    // The view ends only take part when there are too few ticks to give a
    // range of their own (matplotlib's `_set_format`).
    let mut locs: Vec<f64> = ticks.iter().map(|t| (t - offset) / scale).collect();
    let rangeOf = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max) - v.iter().copied().fold(f64::INFINITY, f64::min);
    let mut range = if ticks.len() < 2 {
        let mut with = locs.clone();
        with.extend([(vmin - offset) / scale, (vmax - offset) / scale]);
        let r = rangeOf(&with);
        if r == 0.0 { with.iter().map(|v| v.abs()).fold(0.0, f64::max) } else { r }
    } else {
        rangeOf(&locs)
    };
    if range == 0.0 {
        range = locs.iter().map(|v| v.abs()).fold(0.0, f64::max);
    }
    if range == 0.0 {
        range = 1.0;
    }
    locs.retain(|v| v.is_finite());
    let rangeOom = range.log10().floor() as i32;
    let mut sigfigs = (3 - rangeOom).max(0);
    let thresh = 1e-3 * 10f64.powi(rangeOom);
    while sigfigs >= 0 {
        let p = 10f64.powi(sigfigs);
        let err = locs.iter().map(|v| (v - (v * p).round() / p).abs()).fold(0.0, f64::max);
        if err < thresh {
            sigfigs -= 1;
        } else {
            break;
        }
    }
    let decimals = (sigfigs + 1).max(0) as usize;
    let labels = ticks
        .iter()
        .map(|t| RichText::plain(&withMinus(&format!("{:.*}", decimals, cleanZero((t - offset) / scale)))))
        .collect();
    let offsetText = match (order != 0, offset != 0.0) {
        (false, false) => None,
        (true, false) => Some(RichText::power("\u{d7}10", &signed(order))),
        (false, true) => Some(RichText::plain(&withMinus(&format!("{:+}", cleanOffset(offset))))),
        (true, true) => Some({
            let mut r = RichText::power("\u{d7}10", &signed(order));
            r.runs.push(crate::plot::text::Run {
                text: withMinus(&format!("{:+}", cleanOffset(offset))),
                italic: false,
                scale: 1.0,
                rise: 0.0,
            });
            r
        }),
    };
    TickLabels { labels, offsetText }
}

fn cleanOffset(v: f64) -> f64 {
    let p = 10f64.powi(12 - v.abs().log10().floor() as i32);
    (v * p).round() / p
}

fn withMinus(s: &str) -> String {
    let s = if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') { &s[1..] } else { s };
    s.replace('-', &MINUS.to_string())
}

fn computeOffset(ticks: &[f64]) -> f64 {
    let lmin = ticks.iter().copied().fold(f64::INFINITY, f64::min);
    let lmax = ticks.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if lmin == lmax || (lmin <= 0.0 && 0.0 <= lmax) {
        return 0.0;
    }
    let (absMin, absMax) = if lmin.abs() < lmax.abs() { (lmin.abs(), lmax.abs()) } else { (lmax.abs(), lmin.abs()) };
    let sign = lmin.signum();
    let oomMax = absMax.log10().ceil() as i32;
    let firstDiff = (-400..=oomMax).rev().find(|&o| (absMin / 10f64.powi(o)).floor() != (absMax / 10f64.powi(o)).floor());
    let Some(mut oom) = firstDiff.map(|o| o + 1) else { return 0.0 };
    if (absMax - absMin) / 10f64.powi(oom) <= 1e-2 {
        oom = match (-400..=oomMax).rev().find(|&o| absMax - absMin >= 10f64.powi(o)) {
            Some(o) => o + 1,
            None => return 0.0,
        };
    }
    let lead = (absMax / 10f64.powi(oom)).floor();
    if lead >= 1000.0 { sign * lead * 10f64.powi(oom) } else { 0.0 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum DateUnit {
    Year,
    Month,
    Day,
    Hour,
    Minute,
    Second,
}

/// Date ticks (epoch seconds) plus their strftime pattern, chosen the way
/// `AutoDateLocator` + `AutoDateFormatter` do.
pub fn dateTicks(vmin: f64, vmax: f64) -> (Vec<f64>, &'static str) {
    let (lo, hi) = (vmin.min(vmax), vmin.max(vmax));
    let span = hi - lo;
    if !span.is_finite() || span <= 0.0 {
        return (vec![lo], "%Y-%m-%d");
    }
    let days = span / 86_400.0;
    let units: [(DateUnit, f64, &[i64]); 6] = [
        (DateUnit::Year, days / 365.25, &[1, 2, 4, 5, 10, 20, 40, 50, 100, 200, 400, 500, 1000]),
        (DateUnit::Month, days / 30.4375, &[1, 2, 3, 4, 6]),
        (DateUnit::Day, days, &[1, 2, 3, 7, 14]),
        (DateUnit::Hour, days * 24.0, &[1, 2, 3, 4, 6, 12]),
        (DateUnit::Minute, days * 1440.0, &[1, 5, 10, 15, 30]),
        (DateUnit::Second, span, &[1, 5, 10, 15, 30]),
    ];
    let maxTicks = 8.0;
    let (unit, count, intervals) = units.iter().find(|(_, n, _)| *n >= 3.0).copied().unwrap_or(units[5]);
    let interval = intervals.iter().copied().find(|&k| count / k as f64 <= maxTicks).unwrap_or(*intervals.last().unwrap_or(&1));
    let pattern = match unit {
        DateUnit::Year => "%Y",
        DateUnit::Month => "%Y-%m",
        DateUnit::Day => "%Y-%m-%d",
        DateUnit::Hour => "%m-%d %H:00",
        DateUnit::Minute => "%d %H:%M",
        DateUnit::Second => "%H:%M:%S",
    };
    let Some(start) = dates::toDateTime(lo) else { return (Vec::new(), pattern) };
    use chrono::{Datelike, NaiveDate, Timelike};
    let mut ticks = Vec::new();
    let toSecs = |dt: chrono::NaiveDateTime| dt.and_utc().timestamp() as f64;
    match unit {
        DateUnit::Year => {
            let mut y = i64::from(start.year()) - i64::from(start.year()).rem_euclid(interval);
            while ticks.len() < 200 {
                let Some(d) = NaiveDate::from_ymd_opt(y as i32, 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0)) else { break };
                let t = toSecs(d);
                if t > hi {
                    break;
                }
                if t >= lo {
                    ticks.push(t);
                }
                y += interval;
            }
        }
        DateUnit::Month => {
            let mut m = i64::from(start.year()) * 12 + i64::from(start.month0());
            m -= m.rem_euclid(interval);
            while ticks.len() < 200 {
                let Some(d) = NaiveDate::from_ymd_opt(m.div_euclid(12) as i32, m.rem_euclid(12) as u32 + 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0)) else { break };
                let t = toSecs(d);
                if t > hi {
                    break;
                }
                if t >= lo {
                    ticks.push(t);
                }
                m += interval;
            }
        }
        _ => {
            let step = match unit {
                DateUnit::Day => 86_400,
                DateUnit::Hour => 3_600,
                DateUnit::Minute => 60,
                _ => 1,
            } * interval;
            // Days align to month days (1, 8, 15… for weekly), finer units
            // align to multiples of the interval within the day.
            let mut t = match unit {
                DateUnit::Day => {
                    let first = start.date().with_day(1).and_then(|d| d.and_hms_opt(0, 0, 0)).unwrap_or(start);
                    toSecs(first)
                }
                _ => {
                    let dayStart = toSecs(start.date().and_hms_opt(0, 0, 0).unwrap_or(start));
                    dayStart + (((lo - dayStart) / step as f64).floor() * step as f64)
                }
            };
            let _ = start.hour();
            while t <= hi && ticks.len() < 400 {
                if t >= lo {
                    ticks.push(t);
                }
                t += step as f64;
            }
        }
    }
    (ticks, pattern)
}

pub fn formatDate(t: f64, pattern: &str) -> RichText {
    RichText::plain(&dates::formatWith(t, pattern))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inRange(t: &[f64], lo: f64, hi: f64) -> Vec<f64> {
        t.iter().copied().filter(|&v| v >= lo - 1e-9 && v <= hi + 1e-9).collect()
    }

    fn approx(a: &[f64], b: &[f64]) {
        assert_eq!(a.len(), b.len(), "{a:?} vs {b:?}");
        assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9), "{a:?} vs {b:?}");
    }

    fn labels(t: &TickLabels) -> Vec<String> {
        t.labels.iter().map(|l| l.runs.iter().map(|r| r.text.as_str()).collect()).collect()
    }

    #[test]
    fn maxNMatchesMatplotlib() {
        // matplotlib: MaxNLocator(nbins=8).tick_values(0, 10) → 0, 1.5, … ; with
        // the extended staircase the step for range 10 / 8 bins is 1.5.
        assert_eq!(inRange(&maxNLocator(0.0, 10.0, 8), 0.0, 10.0), [0.0, 1.5, 3.0, 4.5, 6.0, 7.5, 9.0]);
        approx(&inRange(&maxNLocator(0.0, 1.0, 5), 0.0, 1.0), &[0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
        approx(&inRange(&maxNLocator(-0.25, 4.25, 8), -0.25, 4.25), &[0.0, 0.6, 1.2, 1.8, 2.4, 3.0, 3.6, 4.2]);
        approx(&inRange(&maxNLocator(-3.7, 12.2, 8), -3.7, 12.2), &[-2.0, 0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0]);
        let t = inRange(&maxNLocator(1000.1, 1000.5, 4), 1000.1, 1000.5);
        assert!(t.len() >= 3, "{t:?}");
    }

    #[test]
    fn minorSubdivisions() {
        let m = autoMinor(&[0.0, 1.0, 2.0], 0.0, 2.0);
        assert_eq!(m.len(), 8);
        let m = autoMinor(&[0.0, 1.5, 3.0], 0.0, 3.0);
        assert_eq!(m.len(), 6); // 4 divisions per step
    }

    #[test]
    fn logTicks() {
        assert_eq!(logMajors(0.5, 2000.0), [1.0, 10.0, 100.0, 1000.0]);
        assert!(logMajors(-1.0, 10.0).is_empty());
        assert_eq!(logMinors(1.0, 10.0).len(), 8);
        let l = logLabel(0.001);
        assert_eq!(l.runs[1].text, "\u{2212}3");
    }

    #[test]
    fn scalarFormatterDecimals() {
        let t = [0.0, 0.5, 1.0, 1.5];
        assert_eq!(labels(&formatLinear(&t, 0.0, 1.5)), ["0.0", "0.5", "1.0", "1.5"]);
        let t = [0.0, 2.0, 4.0];
        assert_eq!(labels(&formatLinear(&t, -0.3, 4.2)), ["0", "2", "4"]);
        let t = [0.5, 1.0, 1.5, 2.0];
        assert_eq!(labels(&formatLinear(&t, 0.21, 2.07)), ["0.5", "1.0", "1.5", "2.0"]);
        assert_eq!(labels(&formatLinear(&[3.0], 2.9, 3.1)), ["3"]);
        let t = [-1.0, 0.0, 1.0];
        assert_eq!(labels(&formatLinear(&t, -1.0, 1.0)), ["\u{2212}1", "0", "1"]);
    }

    #[test]
    fn scalarFormatterPowerAndOffset() {
        let t = [0.0, 2e6, 4e6];
        let f = formatLinear(&t, 0.0, 4e6);
        assert_eq!(labels(&f), ["0", "2", "4"]);
        assert_eq!(f.offsetText.unwrap().runs[1].text, "6");
        let t = [100000.1, 100000.2, 100000.3];
        let f = formatLinear(&t, 100000.1, 100000.3);
        assert!(f.offsetText.is_some());
        assert_eq!(labels(&f), ["0.1", "0.2", "0.3"]);
    }

    #[test]
    fn dateTicksPickSensibleUnits() {
        let day = 86_400.0;
        let (t, p) = dateTicks(0.0, 30.0 * day);
        assert_eq!(p, "%Y-%m-%d");
        assert!(t.len() >= 3 && t.len() <= 9, "{}", t.len());
        let (t, p) = dateTicks(0.0, 3.0 * 365.0 * day);
        assert!(p == "%Y-%m" || p == "%Y");
        assert!(!t.is_empty());
        let (t, p) = dateTicks(0.0, 6.0 * 3600.0);
        assert_eq!(p, "%m-%d %H:00");
        assert!(t.len() >= 3);
        assert_eq!(formatDate(day, "%Y-%m-%d").runs[0].text, "1970-01-02");
    }
}
