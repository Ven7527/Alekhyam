//! Nonlinear least-squares curve fitting for user-written models.
//!
//! A model is a formula in `x` plus free parameters (`a * exp(-b * x) + c`).
//! It may also reference other columns; those are fixed covariates, not
//! fitted. The solver is Levenberg–Marquardt with a forward-difference
//! Jacobian — the same method `scipy.optimize.curve_fit` uses by default — and
//! the covariance is scaled by the residual variance like curve_fit's
//! `absolute_sigma=False`.

use std::collections::HashMap;

use serde::Serialize;

use crate::expr::{self, Expr, Scope, VarRef};
use crate::format::formatG;

pub const DEFAULT_MAX_EVALUATIONS: usize = 10_000;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FitResult {
    pub paramNames: Vec<String>,
    pub popt: Vec<f64>,
    pub perr: Vec<f64>,
    pub r2: f64,
    pub equation: String,
    pub usesExtra: bool,
    pub warning: Option<String>,
    /// Data x (sorted) and the model evaluated there.
    #[serde(skip)]
    pub fittedX: Vec<f64>,
    #[serde(skip)]
    pub fittedY: Vec<f64>,
    #[serde(skip)]
    model: Option<Expr>,
}

impl FitResult {
    /// Evaluate the fitted model at new x (only meaningful without covariates).
    pub fn predict(&self, xs: &[f64]) -> Result<Vec<f64>, String> {
        let model = self.model.as_ref().ok_or("No model")?;
        let mut scope = Scope::default();
        scope.setVar("x", VarRef::Slice(xs));
        for (name, v) in self.paramNames.iter().zip(&self.popt) {
            scope.setVar(name, VarRef::Scalar(*v));
        }
        expr::evaluate(model, &scope)?.intoVec(xs.len())
    }
}

/// Fit `model` to (x, y). `extra` maps covariate column names to values
/// aligned with x and y. Rows with a missing value anywhere are dropped.
pub fn fitCurve(
    x: &[f64],
    y: &[f64],
    model: &str,
    p0: Option<&[f64]>,
    extra: &HashMap<String, Vec<f64>>,
) -> Result<FitResult, String> {
    let parsed = expr::parse(model)?;
    let extraNames: Vec<String> = extra.keys().cloned().collect();
    let paramNames = expr::extractParameters(model, &extraNames)?;
    if paramNames.is_empty() {
        return Err("Model has no free parameters to fit (use names like a, b, c alongside x).".into());
    }

    let keep: Vec<usize> = (0..x.len().min(y.len()))
        .filter(|&i| !x[i].is_nan() && !y[i].is_nan() && extra.values().all(|v| v.get(i).is_some_and(|c| !c.is_nan())))
        .collect();
    let xs: Vec<f64> = keep.iter().map(|&i| x[i]).collect();
    let ys: Vec<f64> = keep.iter().map(|&i| y[i]).collect();
    let covariates: HashMap<String, Vec<f64>> =
        extra.iter().map(|(k, v)| (k.clone(), keep.iter().map(|&i| v[i]).collect())).collect();

    let n = paramNames.len();
    if xs.len() < n {
        return Err(format!("Need at least {n} points to fit {n} parameters; got {}.", xs.len()));
    }
    let p0: Vec<f64> = match p0 {
        None => vec![1.0; n],
        Some(g) if g.len() == n => g.to_vec(),
        Some(g) => {
            return Err(format!(
                "Expected {n} initial guesses ({}); got {}.",
                paramNames.join(", "),
                g.len()
            ))
        }
    };

    let baseScope = {
        let mut s = Scope::default();
        s.setVar("x", VarRef::Slice(&xs));
        for (name, values) in &covariates {
            s.columns.insert(name.clone(), VarRef::Slice(values));
            if expr::isIdentifier(name) && !expr::isReserved(name) {
                s.setVar(name, VarRef::Slice(values));
            }
        }
        s
    };
    let evalModel = |p: &[f64]| -> Result<Vec<f64>, String> {
        let mut scope = baseScope.clone();
        for (name, v) in paramNames.iter().zip(p) {
            scope.setVar(name, VarRef::Scalar(*v));
        }
        expr::evaluate(&parsed, &scope)?.intoVec(xs.len())
    };

    let (popt, pcov) = levenbergMarquardt(&evalModel, &ys, &p0, DEFAULT_MAX_EVALUATIONS)
        .map_err(|e| format!("Fit did not converge: {e}"))?;

    let perr: Vec<f64> = (0..n).map(|i| pcov.as_ref().map_or(f64::INFINITY, |c| c[i][i].sqrt())).collect();
    let yAtData = evalModel(&popt).map_err(|e| format!("Fit did not converge: {e}"))?;
    let mean = ys.iter().sum::<f64>() / ys.len() as f64;
    let ssRes: f64 = ys.iter().zip(&yAtData).map(|(a, b)| (a - b).powi(2)).sum();
    let ssTot: f64 = ys.iter().map(|v| (v - mean).powi(2)).sum();
    let r2 = if ssTot > 0.0 { 1.0 - ssRes / ssTot } else { f64::NAN };

    let warning = (!perr.iter().all(|v| v.is_finite())).then(|| {
        "Uncertainties could not be estimated — the fit may be degenerate or over-parameterised.".to_owned()
    });

    let equation = expr::substituteIdentifiers(model, |w| {
        paramNames.iter().position(|p| p == w).map(|i| formatG(popt[i], 4))
    });

    let mut order: Vec<usize> = (0..xs.len()).collect();
    order.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    Ok(FitResult {
        paramNames,
        popt,
        perr,
        r2,
        equation,
        usesExtra: !extra.is_empty(),
        warning,
        fittedX: order.iter().map(|&i| xs[i]).collect(),
        fittedY: order.iter().map(|&i| yAtData[i]).collect(),
        model: Some(parsed),
    })
}

type Matrix = Vec<Vec<f64>>;

/// Minimise ‖f(p) − y‖² from `p0`. Returns the optimum and, when it can be
/// estimated, the parameter covariance.
pub fn levenbergMarquardt(
    f: &dyn Fn(&[f64]) -> Result<Vec<f64>, String>,
    y: &[f64],
    p0: &[f64],
    maxEvaluations: usize,
) -> Result<(Vec<f64>, Option<Matrix>), String> {
    let n = p0.len();
    let m = y.len();
    let mut evaluations = 0usize;
    let mut residuals = |p: &[f64], evals: &mut usize| -> Result<Vec<f64>, String> {
        *evals += 1;
        Ok(f(p)?.iter().zip(y).map(|(a, b)| a - b).collect())
    };
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();

    let mut p = p0.to_vec();
    let mut r = residuals(&p, &mut evaluations)?;
    let mut c = cost(&r);
    if !c.is_finite() {
        return Err("the model is not finite at the initial guess — try other initial guesses".into());
    }
    let tolerance = 1.49012e-8;
    let mut mu = 0.0;
    let mut nu = 2.0;
    let mut jac = jacobian(&mut residuals, &p, &r, &mut evaluations)?;

    loop {
        if evaluations > maxEvaluations {
            return Err(format!(
                "Optimal parameters not found: Number of calls to function has reached maxfev = {maxEvaluations}."
            ));
        }
        let (a, g) = normalEquations(&jac, &r, n, m);
        let gradNorm = g.iter().fold(0.0f64, |acc, v| acc.max(v.abs()));
        if gradNorm == 0.0 || c == 0.0 {
            break;
        }
        if mu == 0.0 {
            let maxDiag = (0..n).fold(0.0f64, |acc, i| acc.max(a[i][i]));
            mu = 1e-3 * maxDiag.max(f64::MIN_POSITIVE);
        }
        // Marquardt scaling (diagonal of JᵀJ, floored so a flat direction
        // still gets damped) keeps the step invariant to parameter units.
        let scale: Vec<f64> = (0..n).map(|i| a[i][i].max(1e-12 * (1.0 + a[i][i]))).collect();
        let mut damped = a.clone();
        for i in 0..n {
            damped[i][i] += mu * scale[i];
        }
        let neg: Vec<f64> = g.iter().map(|v| -v).collect();
        let Some(step) = solve(damped, neg) else {
            mu *= nu;
            nu *= 2.0;
            if !mu.is_finite() {
                break;
            }
            continue;
        };
        let stepNorm = step.iter().map(|v| v * v).sum::<f64>().sqrt();
        let pNorm = p.iter().map(|v| v * v).sum::<f64>().sqrt();
        let trial: Vec<f64> = p.iter().zip(&step).map(|(a, b)| a + b).collect();
        let rTrial = residuals(&trial, &mut evaluations)?;
        let cTrial = cost(&rTrial);
        let predicted: f64 = (0..n).map(|i| step[i] * (mu * scale[i] * step[i] - g[i])).sum::<f64>();
        let rho = if predicted > 0.0 { (c - cTrial) / predicted } else { -1.0 };
        if cTrial.is_finite() && rho > 0.0 {
            let relReduction = (c - cTrial) / c;
            p = trial;
            r = rTrial;
            c = cTrial;
            mu *= (1.0f64 / 3.0).max(1.0 - (2.0 * rho - 1.0).powi(3));
            nu = 2.0;
            if relReduction <= tolerance || stepNorm <= tolerance * (pNorm + tolerance) {
                break;
            }
            jac = jacobian(&mut residuals, &p, &r, &mut evaluations)?;
        } else {
            mu *= nu;
            nu *= 2.0;
            if !mu.is_finite() || stepNorm <= tolerance * (pNorm + tolerance) * 1e-3 {
                break;
            }
        }
    }

    // Covariance at the optimum: (JᵀJ)⁻¹ · s², s² = cost / (m − n).
    let jac = jacobian(&mut residuals, &p, &r, &mut evaluations)?;
    let (a, _) = normalEquations(&jac, &r, n, m);
    let covariance = if m > n {
        invert(a).map(|inv| {
            let s2 = c / (m - n) as f64;
            inv.into_iter().map(|row| row.into_iter().map(|v| v * s2).collect()).collect()
        })
    } else {
        None
    };
    Ok((p, covariance))
}

fn jacobian(
    residuals: &mut dyn FnMut(&[f64], &mut usize) -> Result<Vec<f64>, String>,
    p: &[f64],
    r: &[f64],
    evaluations: &mut usize,
) -> Result<Matrix, String> {
    let eps = f64::EPSILON.sqrt();
    let mut columns = Vec::with_capacity(p.len());
    for j in 0..p.len() {
        let h = if p[j] == 0.0 { eps } else { eps * p[j].abs() };
        let mut q = p.to_vec();
        q[j] += h;
        let rq = residuals(&q, evaluations)?;
        columns.push(rq.iter().zip(r).map(|(a, b)| (a - b) / h).collect::<Vec<f64>>());
    }
    Ok(columns)
}

/// JᵀJ and Jᵀr for a Jacobian stored column-major (one Vec per parameter).
fn normalEquations(jac: &Matrix, r: &[f64], n: usize, m: usize) -> (Matrix, Vec<f64>) {
    let mut a = vec![vec![0.0; n]; n];
    let mut g = vec![0.0; n];
    for i in 0..n {
        for j in i..n {
            let v: f64 = (0..m).map(|k| jac[i][k] * jac[j][k]).sum();
            a[i][j] = v;
            a[j][i] = v;
        }
        g[i] = (0..m).map(|k| jac[i][k] * r[k]).sum();
    }
    (a, g)
}

/// Gaussian elimination with partial pivoting; None when singular.
fn solve(mut a: Matrix, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-300 || !a[pivot][col].is_finite() {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..n {
            let factor = a[row][col] / a[col][col];
            for k in col..n {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let s: f64 = (row + 1..n).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - s) / a[row][row];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Inverse of a symmetric positive semi-definite matrix, or None when it is
/// (numerically) singular — the degenerate-fit signal.
fn invert(a: Matrix) -> Option<Matrix> {
    let n = a.len();
    let maxDiag = (0..n).fold(0.0f64, |acc, i| acc.max(a[i][i].abs()));
    let mut aug: Matrix = a
        .into_iter()
        .enumerate()
        .map(|(i, mut row)| {
            row.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 }));
            row
        })
        .collect();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| aug[i][col].abs().total_cmp(&aug[j][col].abs()))?;
        if aug[pivot][col].abs() <= 1e-12 * maxDiag || aug[pivot][col] == 0.0 {
            return None;
        }
        aug.swap(col, pivot);
        let p = aug[col][col];
        for v in &mut aug[col] {
            *v /= p;
        }
        for row in 0..n {
            if row != col {
                let factor = aug[row][col];
                if factor != 0.0 {
                    for k in 0..2 * n {
                        aug[row][k] -= factor * aug[col][k];
                    }
                }
            }
        }
    }
    Some(aug.into_iter().map(|row| row[n..].to_vec()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linspace(a: f64, b: f64, n: usize) -> Vec<f64> {
        (0..n).map(|i| a + (b - a) * i as f64 / (n - 1) as f64).collect()
    }

    fn none() -> HashMap<String, Vec<f64>> {
        HashMap::new()
    }

    #[test]
    fn linearRecoversParameters() {
        let x = linspace(0.0, 5.0, 20);
        let y: Vec<f64> = x.iter().map(|v| 4.0 * v - 2.0).collect();
        let r = fitCurve(&x, &y, "a * x + b", None, &none()).unwrap();
        assert!((r.popt[0] - 4.0).abs() < 1e-6 && (r.popt[1] + 2.0).abs() < 1e-6);
        assert!((r.r2 - 1.0).abs() < 1e-12);
        assert!(r.warning.is_none());
        let p = r.predict(&[0.0, 1.0]).unwrap();
        assert!((p[0] + 2.0).abs() < 1e-6 && (p[1] - 2.0).abs() < 1e-6);
        assert!(r.equation.contains('x') && !r.equation.contains('a'));
    }

    #[test]
    fn exponentialDecay() {
        let x = linspace(0.0, 4.0, 100);
        let y: Vec<f64> = x.iter().map(|v| 3.0 * (-1.2 * v).exp() + 0.5).collect();
        let r = fitCurve(&x, &y, "a * exp(-b * x) + c", Some(&[1.0, 1.0, 1.0]), &none()).unwrap();
        assert!((r.popt[0] - 3.0).abs() < 3e-3, "{:?}", r.popt);
        assert!((r.popt[1] - 1.2).abs() < 1.2e-3);
        assert!((r.popt[2] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn sinusoidWithGuessesAndLogistic() {
        let x = linspace(0.0, 10.0, 200);
        let y: Vec<f64> = x.iter().map(|v| 2.0 * (1.5 * v + 0.3).sin()).collect();
        let r = fitCurve(&x, &y, "a * sin(b * x + c)", Some(&[1.5, 1.4, 0.0]), &none()).unwrap();
        assert!((r.popt[1] - 1.5).abs() < 1e-4, "{:?}", r.popt);

        let y: Vec<f64> = x.iter().map(|v| 5.0 / (1.0 + (-1.3 * (v - 4.0)).exp())).collect();
        let r = fitCurve(&x, &y, "a / (1 + exp(-b * (x - c)))", Some(&[4.0, 1.0, 5.0]), &none()).unwrap();
        assert!((r.popt[0] - 5.0).abs() < 1e-4 && (r.popt[2] - 4.0).abs() < 1e-4, "{:?}", r.popt);
    }

    #[test]
    fn noisyFitReportsUncertainty() {
        let x = linspace(0.0, 10.0, 50);
        let y: Vec<f64> = x.iter().enumerate().map(|(i, v)| 2.5 * v + 1.0 + if i % 2 == 0 { 0.1 } else { -0.1 }).collect();
        let r = fitCurve(&x, &y, "a * x + b", None, &none()).unwrap();
        assert!(r.perr.iter().all(|e| e.is_finite() && *e > 0.0));
        assert!(r.r2 < 1.0 && r.r2 > 0.99);
    }

    #[test]
    fn dropsNanRows() {
        let x = [0.0, 1.0, 2.0, f64::NAN, 4.0];
        let y = [1.0, 3.0, 5.0, 7.0, 9.0];
        let r = fitCurve(&x, &y, "a * x + b", None, &none()).unwrap();
        assert!((r.popt[0] - 2.0).abs() < 1e-6);
    }

    #[test]
    fn readableErrors() {
        let x = linspace(0.0, 1.0, 10);
        assert!(fitCurve(&x, &x, "2 * x", None, &none()).unwrap_err().contains("no free parameters"));
        assert!(fitCurve(&x[..2], &x[..2], "a*x**2 + b*x + c", None, &none()).unwrap_err().contains("at least 3"));
        assert!(fitCurve(&x, &x, "a*x + b", Some(&[1.0]), &none()).unwrap_err().contains("initial guesses"));
        assert!(fitCurve(&x, &x, "a *", None, &none()).is_err());
    }

    #[test]
    fn degenerateFitWarns() {
        let r = fitCurve(&[1.0; 4], &[2.0; 4], "a * x + b", None, &none()).unwrap();
        assert!(r.warning.is_some());
    }

    #[test]
    fn covariateColumns() {
        let x = linspace(0.0, 10.0, 80);
        let offset: Vec<f64> = (0..80).map(|i| ((i * 37) % 30) as f64 / 10.0).collect();
        let y: Vec<f64> = x.iter().zip(&offset).map(|(v, o)| 2.5 * v + 1.3 - o).collect();
        let extra = HashMap::from([("offset".to_owned(), offset.clone())]);
        let r = fitCurve(&x, &y, "a * x + b - offset", None, &extra).unwrap();
        assert_eq!(r.paramNames, ["a", "b"]);
        assert!((r.popt[0] - 2.5).abs() < 1e-6 && (r.popt[1] - 1.3).abs() < 1e-6);
        assert!(r.usesExtra && r.equation.contains("offset"));

        let extra = HashMap::from([("base offset".to_owned(), offset)]);
        let r = fitCurve(&x, &y, "a * x + b - `base offset`", None, &extra).unwrap();
        assert_eq!(r.paramNames, ["a", "b"]);
        assert!(r.equation.contains("`base offset`"));
    }

    #[test]
    fn covariateNanDropsRow() {
        let x = [0.0, 1.0, 2.0, 3.0];
        let off = [0.0, f64::NAN, 0.0, 0.0];
        let y = [1.0, 100.0, 5.0, 7.0];
        let extra = HashMap::from([("off".to_owned(), off.to_vec())]);
        let r = fitCurve(&x, &y, "a * x + b + off", None, &extra).unwrap();
        assert!((r.popt[0] - 2.0).abs() < 1e-6);
        assert_eq!(r.fittedX, [0.0, 2.0, 3.0]);
    }

    #[test]
    fn nonFiniteStartIsReported() {
        let x = linspace(1.0, 2.0, 10);
        let err = fitCurve(&x, &x, "log(a - 5) * x", None, &none()).unwrap_err();
        assert!(err.contains("not finite"), "{err}");
    }
}
