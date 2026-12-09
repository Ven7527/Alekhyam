//! Number formatting matching Python's format specs (`{:.4g}`, `{:.3f}`), so
//! fitted equations, readouts, and labels print exactly as users expect.

/// Python's `format(v, ".{precision}g")`.
pub fn formatG(v: f64, precision: usize) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let p = precision.max(1);
    if v == 0.0 {
        return if v.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    // Round to p significant digits first: the exponent of the *rounded*
    // value decides between fixed and scientific (9.9995 -> "10" at .4g).
    let sci = format!("{:.*e}", p - 1, v);
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if exp < -4 || exp >= p as i32 {
        let m = trimZeros(mantissa);
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{m}e{sign}{:02}", exp.abs())
    } else {
        let decimals = (p as i32 - 1 - exp).max(0) as usize;
        trimZeros(&format!("{v:.decimals$}"))
    }
}

/// Python's `format(v, ".{decimals}f")`.
pub fn formatF(v: f64, decimals: usize) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    format!("{v:.decimals$}")
}

fn trimZeros(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matchesPythonG() {
        let cases = [
            (1.23456789, 4, "1.235"),
            (1234567.0, 4, "1.235e+06"),
            (0.0001234, 4, "0.0001234"),
            (0.00001234, 4, "1.234e-05"),
            (100.0, 4, "100"),
            (9.9995, 4, "9.999"),
            (99999.0, 4, "1e+05"),
            (-2.5, 4, "-2.5"),
            (0.0, 4, "0"),
            (1.0, 6, "1"),
            (123456.0, 6, "123456"),
            (1e100, 3, "1e+100"),
            (0.5, 3, "0.5"),
        ];
        for (v, p, want) in cases {
            assert_eq!(formatG(v, p), want, "{v} .{p}g");
        }
        assert_eq!(formatG(f64::NAN, 4), "nan");
        assert_eq!(formatG(f64::NEG_INFINITY, 4), "-inf");
    }

    #[test]
    fn matchesPythonF() {
        assert_eq!(formatF(1.23456, 4), "1.2346");
        assert_eq!(formatF(2.0, 0), "2");
        assert_eq!(formatF(f64::INFINITY, 2), "inf");
    }
}
