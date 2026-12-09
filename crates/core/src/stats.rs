//! Small numeric helpers: column summaries, comparison metrics, the rolling
//! mean overlay, and histogram binning.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnStats {
    pub column: String,
    pub count: usize,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    /// Sample standard deviation (ddof = 1), as pandas reports it.
    pub std: f64,
}

pub fn columnStats(name: &str, values: &[f64]) -> ColumnStats {
    let present: Vec<f64> = values.iter().copied().filter(|v| !v.is_nan()).collect();
    let count = present.len();
    let (min, max, mean, std) = if count == 0 {
        (f64::NAN, f64::NAN, f64::NAN, f64::NAN)
    } else {
        let mean = present.iter().sum::<f64>() / count as f64;
        let var = if count > 1 {
            present.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (count - 1) as f64
        } else {
            f64::NAN
        };
        (
            present.iter().copied().fold(f64::INFINITY, f64::min),
            present.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            mean,
            var.sqrt(),
        )
    };
    ColumnStats { column: name.to_owned(), count, min, max, mean, std }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ComparisonMetrics {
    #[serde(rename = "RMSD")]
    pub rmsd: f64,
    #[serde(rename = "MAE")]
    pub mae: f64,
    #[serde(rename = "MSE")]
    pub mse: f64,
    pub n: usize,
}

impl ComparisonMetrics {
    pub fn get(&self, key: &str) -> Option<f64> {
        match key {
            "RMSD" => Some(self.rmsd),
            "MAE" => Some(self.mae),
            "MSE" => Some(self.mse),
            _ => None,
        }
    }
}

/// Metrics of `compare − reference` over the rows where both are present.
pub fn compare(reference: &[f64], compare: &[f64]) -> Option<ComparisonMetrics> {
    if reference.len() != compare.len() {
        return None;
    }
    let diffs: Vec<f64> = reference
        .iter()
        .zip(compare)
        .filter(|(r, c)| !r.is_nan() && !c.is_nan())
        .map(|(r, c)| c - r)
        .collect();
    if diffs.is_empty() {
        return None;
    }
    let n = diffs.len() as f64;
    let mse = diffs.iter().map(|d| d * d).sum::<f64>() / n;
    Some(ComparisonMetrics {
        rmsd: mse.sqrt(),
        mae: diffs.iter().map(|d| d.abs()).sum::<f64>() / n,
        mse,
        n: diffs.len(),
    })
}

/// pandas `rolling(window, center=True, min_periods=1).mean()`. For an even
/// window the extra row sits on the leading side, exactly as pandas places it.
pub fn rollingMeanCentered(values: &[f64], window: usize) -> Vec<f64> {
    let n = values.len();
    let window = window.max(1);
    let offset = (window - 1) / 2;
    (0..n)
        .map(|i| {
            let end = (i + 1 + offset).min(n);
            let start = (i + 1 + offset).saturating_sub(window);
            let (sum, count) = values[start..end]
                .iter()
                .filter(|v| !v.is_nan())
                .fold((0.0, 0usize), |(s, c), v| (s + v, c + 1));
            if count == 0 { f64::NAN } else { sum / count as f64 }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Histogram {
    pub edges: Vec<f64>,
    pub counts: Vec<f64>,
}

/// `bins` equal-width bins spanning the finite data; the last bin includes
/// its right edge (numpy's convention). A constant column gets a unit-wide
/// range centred on its value, again like numpy.
pub fn histogram(values: &[f64], bins: usize) -> Histogram {
    let bins = bins.max(1);
    let finite: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let (mut lo, mut hi) = finite.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
    if finite.is_empty() {
        lo = 0.0;
        hi = 1.0;
    } else if lo == hi {
        lo -= 0.5;
        hi += 0.5;
    }
    let width = (hi - lo) / bins as f64;
    let edges: Vec<f64> = (0..=bins).map(|i| lo + width * i as f64).collect();
    let mut counts = vec![0.0; bins];
    for v in finite {
        let k = (((v - lo) / width) as usize).min(bins - 1);
        counts[k] += 1.0;
    }
    Histogram { edges, counts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statsIgnoreMissing() {
        let s = columnStats("v", &[1.0, f64::NAN, 3.0]);
        assert_eq!((s.count, s.min, s.max, s.mean), (2, 1.0, 3.0, 2.0));
        assert!((s.std - std::f64::consts::SQRT_2).abs() < 1e-12);
        assert!(columnStats("e", &[]).mean.is_nan());
    }

    #[test]
    fn comparisonMetrics() {
        let m = compare(&[1.0, 2.0, 3.0, f64::NAN], &[2.0, 2.0, 1.0, 9.0]).unwrap();
        assert_eq!(m.n, 3);
        assert!((m.mse - 5.0 / 3.0).abs() < 1e-12);
        assert!((m.mae - 1.0).abs() < 1e-12);
        assert!((m.rmsd - (5.0f64 / 3.0).sqrt()).abs() < 1e-12);
        assert!(compare(&[1.0], &[1.0, 2.0]).is_none());
        assert!(compare(&[f64::NAN], &[1.0]).is_none());
    }

    #[test]
    fn rollingMatchesPandas() {
        // pandas: Series([1,2,3,4,5]).rolling(3, center=True, min_periods=1).mean()
        assert_eq!(rollingMeanCentered(&[1.0, 2.0, 3.0, 4.0, 5.0], 3), [1.5, 2.0, 3.0, 4.0, 4.5]);
        // window 4 → rows i-2..i+1
        assert_eq!(rollingMeanCentered(&[1.0, 2.0, 3.0, 4.0, 5.0], 4), [1.5, 2.0, 2.5, 3.5, 4.0]);
    }

    #[test]
    fn histogramEdges() {
        let h = histogram(&[0.0, 1.0, 2.0, 3.0, 4.0, f64::NAN], 4);
        assert_eq!(h.edges, [0.0, 1.0, 2.0, 3.0, 4.0]);
        assert_eq!(h.counts, [1.0, 1.0, 1.0, 2.0]);
        let h = histogram(&[5.0, 5.0], 2);
        assert_eq!(h.edges, [4.5, 5.0, 5.5]);
        assert_eq!(h.counts, [0.0, 2.0]);
    }
}
