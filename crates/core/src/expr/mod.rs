//! The formula language shared by computed columns, curve-fit models, and
//! row filters.
//!
//! Formulas look like Python/NumPy (`sqrt(x**2 + y**2)`, `a * exp(-b * x)`)
//! but are parsed and evaluated here, so a formula can only ever compute
//! numbers — there is no `eval`, no builtins, and no query injection.

pub mod parser;

use std::collections::HashMap;

pub use parser::{parse, Expr};
use parser::{BinaryOp, CompareOp, UnaryOp};

use crate::data::DataTable;

pub const CONSTANTS: &[(&str, f64)] = &[("pi", std::f64::consts::PI), ("e", std::f64::consts::E)];

/// Functions available in every formula, with their argument count.
pub const FUNCTIONS: &[(&str, usize)] = &[
    ("sin", 1), ("cos", 1), ("tan", 1),
    ("arcsin", 1), ("arccos", 1), ("arctan", 1), ("arctan2", 2),
    ("sinh", 1), ("cosh", 1), ("tanh", 1),
    ("exp", 1), ("log", 1), ("log10", 1), ("log2", 1),
    ("sqrt", 1), ("abs", 1), ("mean", 1),
    ("floor", 1), ("ceil", 1), ("round", 1),
    ("minimum", 2), ("maximum", 2), ("power", 2),
];

const PYTHON_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in",
    "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

pub fn isReserved(name: &str) -> bool {
    FUNCTIONS.iter().any(|(f, _)| *f == name) || CONSTANTS.iter().any(|(c, _)| *c == name)
}

pub fn isIdentifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(parser::isIdentStart) && chars.all(parser::isIdentChar)
}

/// How to reference a column in a formula: bare when it is a plain identifier
/// that does not shadow a function, keyword, or constant; backtick-quoted
/// otherwise, so it is unambiguously the column.
pub fn columnRef(name: &str) -> String {
    if isIdentifier(name) && !PYTHON_KEYWORDS.contains(&name) && !isReserved(name) {
        name.to_owned()
    } else {
        format!("`{name}`")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Scalar(f64),
    Array(Vec<f64>),
}

impl Value {
    pub fn len(&self) -> Option<usize> {
        match self {
            Value::Scalar(_) => None,
            Value::Array(a) => Some(a.len()),
        }
    }

    /// Broadcast to `n` values (a scalar formula fills the whole column).
    pub fn intoVec(self, n: usize) -> Result<Vec<f64>, String> {
        match self {
            Value::Scalar(v) => Ok(vec![v; n]),
            Value::Array(a) if a.len() == n => Ok(a),
            Value::Array(a) => Err(format!("Result has {} values but {n} were expected", a.len())),
        }
    }
}

/// Variables visible to a formula. Names resolve to functions/constants
/// first, then to bare variables; backtick references look up `columns`.
#[derive(Default, Clone)]
pub struct Scope<'a> {
    pub vars: HashMap<String, VarRef<'a>>,
    pub columns: HashMap<String, VarRef<'a>>,
}

#[derive(Clone)]
pub enum VarRef<'a> {
    Slice(&'a [f64]),
    Owned(Vec<f64>),
    Scalar(f64),
}

impl<'a> Scope<'a> {
    /// Every numeric (or datetime) column of `table`, bare where its name
    /// allows and always via backticks.
    pub fn forTable(table: &'a DataTable) -> Self {
        let mut scope = Scope::default();
        for c in table.columns() {
            if let Some(v) = c.plotValues() {
                scope.columns.insert(c.name.clone(), VarRef::Slice(v));
                if isIdentifier(&c.name) && !isReserved(&c.name) {
                    scope.vars.insert(c.name.clone(), VarRef::Slice(v));
                }
            }
        }
        scope
    }

    pub fn setVar(&mut self, name: &str, value: VarRef<'a>) {
        self.vars.insert(name.to_owned(), value);
    }
}

pub fn evaluate(expr: &Expr, scope: &Scope) -> Result<Value, String> {
    match expr {
        Expr::Num(v) => Ok(Value::Scalar(*v)),
        Expr::Name(name) => {
            if let Some((_, v)) = CONSTANTS.iter().find(|(c, _)| c == name) {
                return Ok(Value::Scalar(*v));
            }
            if FUNCTIONS.iter().any(|(f, _)| f == name) {
                return Err(format!("'{name}' is a function — call it like {name}(…)"));
            }
            scope.vars.get(name).map(load).ok_or_else(|| format!("name '{name}' is not defined"))
        }
        Expr::Column(name) => {
            scope.columns.get(name).map(load).ok_or_else(|| format!("Unknown column: `{name}`"))
        }
        Expr::Unary(op, e) => {
            let v = evaluate(e, scope)?;
            Ok(map1(v, |a| match op {
                UnaryOp::Neg => -a,
                UnaryOp::Pos => a,
                UnaryOp::Not => truth(!isTrue(a)),
            }))
        }
        Expr::Binary(op, a, b) => {
            let (a, b) = (evaluate(a, scope)?, evaluate(b, scope)?);
            let f: fn(f64, f64) -> f64 = match op {
                BinaryOp::Add => |a, b| a + b,
                BinaryOp::Sub => |a, b| a - b,
                BinaryOp::Mul => |a, b| a * b,
                BinaryOp::Div => |a, b| a / b,
                BinaryOp::FloorDiv => |a, b| (a / b).floor(),
                BinaryOp::Mod => |a, b| a - b * (a / b).floor(),
                BinaryOp::Pow => f64::powf,
                BinaryOp::And => |a, b| truth(isTrue(a) && isTrue(b)),
                BinaryOp::Or => |a, b| truth(isTrue(a) || isTrue(b)),
            };
            map2(a, b, f)
        }
        Expr::Compare(first, rest) => {
            let mut lhs = evaluate(first, scope)?;
            let mut acc: Option<Value> = None;
            for (op, e) in rest {
                let rhs = evaluate(e, scope)?;
                let f: fn(f64, f64) -> f64 = match op {
                    CompareOp::Lt => |a, b| truth(a < b),
                    CompareOp::Le => |a, b| truth(a <= b),
                    CompareOp::Gt => |a, b| truth(a > b),
                    CompareOp::Ge => |a, b| truth(a >= b),
                    CompareOp::Eq => |a, b| truth(a == b),
                    CompareOp::Ne => |a, b| truth(a != b),
                };
                let step = map2(lhs, rhs.clone(), f)?;
                acc = Some(match acc {
                    None => step,
                    Some(prev) => map2(prev, step, |a, b| truth(isTrue(a) && isTrue(b)))?,
                });
                lhs = rhs;
            }
            Ok(acc.unwrap_or(Value::Scalar(1.0)))
        }
        Expr::Call(name, args) => call(name, args, scope),
    }
}

fn load(v: &VarRef) -> Value {
    match v {
        VarRef::Slice(s) => Value::Array(s.to_vec()),
        VarRef::Owned(o) => Value::Array(o.clone()),
        VarRef::Scalar(s) => Value::Scalar(*s),
    }
}

fn truth(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

fn isTrue(v: f64) -> bool {
    v != 0.0 && !v.is_nan()
}

fn map1(v: Value, f: impl Fn(f64) -> f64) -> Value {
    match v {
        Value::Scalar(a) => Value::Scalar(f(a)),
        Value::Array(mut a) => {
            for x in &mut a {
                *x = f(*x);
            }
            Value::Array(a)
        }
    }
}

fn map2(a: Value, b: Value, f: fn(f64, f64) -> f64) -> Result<Value, String> {
    Ok(match (a, b) {
        (Value::Scalar(a), Value::Scalar(b)) => Value::Scalar(f(a, b)),
        (Value::Array(mut a), Value::Scalar(b)) => {
            for x in &mut a {
                *x = f(*x, b);
            }
            Value::Array(a)
        }
        (Value::Scalar(a), Value::Array(mut b)) => {
            for x in &mut b {
                *x = f(a, *x);
            }
            Value::Array(b)
        }
        (Value::Array(mut a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Err(format!(
                    "operands could not be broadcast together with shapes ({},) ({},)",
                    a.len(),
                    b.len()
                ));
            }
            for (x, y) in a.iter_mut().zip(b) {
                *x = f(*x, y);
            }
            Value::Array(a)
        }
    })
}

/// NumPy rounds half to even (np.round(0.5) == 0, np.round(1.5) == 2).
fn roundHalfEven(v: f64) -> f64 {
    let r = v.round();
    if (v - v.trunc()).abs() == 0.5 {
        2.0 * (v / 2.0).round()
    } else {
        r
    }
}

fn call(name: &str, args: &[Expr], scope: &Scope) -> Result<Value, String> {
    let arity = FUNCTIONS
        .iter()
        .find(|(f, _)| *f == name)
        .map(|(_, n)| *n)
        .ok_or_else(|| {
            if scope.vars.contains_key(name) {
                format!("'{name}' is a column, not a function")
            } else {
                format!("name '{name}' is not defined")
            }
        })?;
    if args.len() != arity {
        return Err(format!(
            "{name}() takes {arity} argument{} ({} given)",
            if arity == 1 { "" } else { "s" },
            args.len()
        ));
    }
    let values: Vec<Value> = args.iter().map(|a| evaluate(a, scope)).collect::<Result<_, _>>()?;
    let mut it = values.into_iter();
    let a = it.next().unwrap_or(Value::Scalar(f64::NAN));
    if arity == 2 {
        let b = it.next().unwrap_or(Value::Scalar(f64::NAN));
        let f: fn(f64, f64) -> f64 = match name {
            "arctan2" => f64::atan2,
            "minimum" => |a, b| if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) },
            "maximum" => |a, b| if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) },
            _ => f64::powf,
        };
        return map2(a, b, f);
    }
    if name == "mean" {
        return Ok(Value::Scalar(match &a {
            Value::Scalar(v) => *v,
            Value::Array(v) if v.is_empty() => f64::NAN,
            Value::Array(v) => v.iter().sum::<f64>() / v.len() as f64,
        }));
    }
    let f: fn(f64) -> f64 = match name {
        "sin" => f64::sin,
        "cos" => f64::cos,
        "tan" => f64::tan,
        "arcsin" => f64::asin,
        "arccos" => f64::acos,
        "arctan" => f64::atan,
        "sinh" => f64::sinh,
        "cosh" => f64::cosh,
        "tanh" => f64::tanh,
        "exp" => f64::exp,
        "log" => f64::ln,
        "log10" => f64::log10,
        "log2" => f64::log2,
        "sqrt" => f64::sqrt,
        "abs" => f64::abs,
        "floor" => f64::floor,
        "ceil" => f64::ceil,
        _ => roundHalfEven,
    };
    Ok(map1(a, f))
}

/// Evaluate a spreadsheet-style formula against a table's columns. Scalars
/// broadcast to the table length.
pub fn evaluateFormula(table: &DataTable, formula: &str) -> Result<Vec<f64>, String> {
    let expr = parse(formula)?;
    let scope = Scope::forTable(table);
    evaluate(&expr, &scope)?.intoVec(table.nRows())
}

/// Free parameters of a curve-fit model: every bare name that is not `x`, a
/// function, a constant, or one of `columns`. Sorted, like the old app.
pub fn extractParameters(model: &str, columns: &[String]) -> Result<Vec<String>, String> {
    let expr = parse(model)?;
    let (mut names, _) = referencedNames(&expr);
    names.retain(|n| n != "x" && !isReserved(n) && !columns.contains(n));
    names.sort();
    names.dedup();
    Ok(names)
}

/// (bare names, backtick columns) mentioned by an expression.
pub fn referencedNames(expr: &Expr) -> (Vec<String>, Vec<String>) {
    let mut names = Vec::new();
    let mut columns = Vec::new();
    parser::collectNames(expr, &mut names, &mut columns);
    (names, columns)
}

/// Replace whole-word occurrences of identifiers outside backticks — used to
/// write fitted values into the model text without touching column names.
pub fn substituteIdentifiers(src: &str, replace: impl Fn(&str) -> Option<String>) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            let end = chars[i + 1..].iter().position(|&c| c == '`').map(|p| i + 1 + p);
            match end {
                Some(end) => {
                    let name: String = chars[i + 1..end].iter().collect();
                    out.push_str(&columnRef(&name));
                    i = end + 1;
                }
                None => {
                    out.extend(&chars[i..]);
                    break;
                }
            }
            continue;
        }
        if parser::isIdentChar(c) {
            let start = i;
            while i < chars.len() && parser::isIdentChar(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let startsWord = parser::isIdentStart(chars[start]);
            match replace(&word) {
                Some(r) if startsWord => out.push_str(&r),
                _ => out.push_str(&word),
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Evaluate a row filter (`y > 0 and x < 5`) over aligned x/y values.
/// Returns the keep-mask.
pub fn evaluateFilter(filter: &str, x: &[f64], y: &[f64]) -> Result<Vec<bool>, String> {
    let expr = parse(filter)?;
    let mut scope = Scope::default();
    scope.setVar("x", VarRef::Slice(x));
    scope.setVar("y", VarRef::Slice(y));
    scope.columns.insert("x".into(), VarRef::Slice(x));
    scope.columns.insert("y".into(), VarRef::Slice(y));
    let mask = evaluate(&expr, &scope)?.intoVec(x.len())?;
    Ok(mask.into_iter().map(isTrue).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Column, DataTable};

    fn table() -> DataTable {
        DataTable::new(vec![
            Column::numeric("x", vec![3.0, 0.0, 1.0]),
            Column::numeric("y", vec![4.0, 2.0, 1.0]),
            Column::numeric("flow rate", vec![10.0, 20.0, 30.0]),
            Column::numeric("lambda", vec![1.0, 2.0, 3.0]),
            Column::numeric("sin", vec![5.0, 5.0, 5.0]),
        ])
    }

    fn eval(f: &str) -> Result<Vec<f64>, String> {
        evaluateFormula(&table(), f)
    }

    #[test]
    fn arithmeticAndPower() {
        assert_eq!(eval("x + y * 2").unwrap(), [11.0, 4.0, 3.0]);
        assert_eq!(eval("x**2").unwrap(), [9.0, 0.0, 1.0]);
        assert_eq!(eval("sqrt(x**2 + y**2)").unwrap()[0], 5.0);
        assert_eq!(eval("-x**2").unwrap()[0], -9.0);
        assert_eq!(eval("7 // 2 + 7 % 3").unwrap()[0], 4.0);
        assert_eq!(eval("-7 % 3").unwrap()[0], 2.0);
    }

    #[test]
    fn functionsAndConstants() {
        assert!((eval("sin(pi / 2)").unwrap()[0] - 1.0).abs() < 1e-12);
        assert!((eval("log(e)").unwrap()[0] - 1.0).abs() < 1e-12);
        assert_eq!(eval("exp(0)").unwrap(), [1.0, 1.0, 1.0]);
        assert_eq!(eval("mean(y)").unwrap(), [7.0 / 3.0; 3]);
        assert_eq!(eval("maximum(x, y)").unwrap(), [4.0, 2.0, 1.0]);
        assert_eq!(eval("round(2.5) + round(1.5)").unwrap()[0], 4.0);
        assert_eq!(eval("arctan2(1, 1)").unwrap()[0], std::f64::consts::FRAC_PI_4);
    }

    #[test]
    fn scalarBroadcasts() {
        assert_eq!(eval("2 * pi").unwrap().len(), 3);
    }

    #[test]
    fn backtickColumns() {
        assert_eq!(eval("`flow rate` / 10").unwrap(), [1.0, 2.0, 3.0]);
        assert_eq!(eval("`lambda` + 1").unwrap(), [2.0, 3.0, 4.0]);
        // a column named like a function is only reachable with backticks
        assert_eq!(eval("`sin` + sin(0)").unwrap(), [5.0; 3]);
        assert!(eval("`missing`").unwrap_err().contains("Unknown column"));
    }

    #[test]
    fn noBuiltinsOrUnknownNames() {
        assert!(eval("__import__('os')").is_err());
        assert!(eval("open").is_err());
        assert!(eval("x.real").is_err());
        assert!(eval("nosuch + 1").unwrap_err().contains("not defined"));
        assert!(eval("sin(1, 2)").unwrap_err().contains("argument"));
    }

    #[test]
    fn columnRefQuotesWhenNeeded() {
        assert_eq!(columnRef("x"), "x");
        assert_eq!(columnRef("flow rate"), "`flow rate`");
        assert_eq!(columnRef("lambda"), "`lambda`");
        assert_eq!(columnRef("sin"), "`sin`");
        assert_eq!(columnRef("2x"), "`2x`");
    }

    #[test]
    fn parametersExcludeColumnsFunctionsAndX() {
        assert_eq!(extractParameters("a * exp(-b * x) + c", &[]).unwrap(), ["a", "b", "c"]);
        assert_eq!(extractParameters("b*x + a + b", &[]).unwrap(), ["a", "b"]);
        assert_eq!(extractParameters("a * x + offset", &["offset".into()]).unwrap(), ["a"]);
        assert_eq!(extractParameters("k * `flow rate`", &[]).unwrap(), ["k"]);
        assert!(extractParameters("a *", &[]).is_err());
    }

    #[test]
    fn substituteSkipsBackticksAndPartialWords() {
        let out = substituteIdentifiers("a*x + ab + `a b` + 1e5", |w| (w == "a").then(|| "2".into()));
        assert_eq!(out, "2*x + ab + `a b` + 1e5");
    }

    #[test]
    fn filters() {
        let x = [1.0, 2.0, 3.0, f64::NAN];
        let y = [-1.0, 5.0, 0.5, 1.0];
        assert_eq!(evaluateFilter("y > 0", &x, &y).unwrap(), [false, true, true, true]);
        assert_eq!(evaluateFilter("x >= 2 and y < 1", &x, &y).unwrap(), [false, false, true, false]);
        assert_eq!(evaluateFilter("(y > 0) & (x < 3) | x == 1", &x, &y).unwrap(), [true, true, false, false]);
        assert_eq!(evaluateFilter("1 < x < 3", &x, &y).unwrap(), [false, true, false, false]);
        assert_eq!(evaluateFilter("not y > 0", &x, &y).unwrap(), [true, false, false, false]);
        assert!(evaluateFilter("z > 0", &x, &y).is_err());
    }
}
