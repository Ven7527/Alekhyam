//! Forgiving field readers for `.plot` files and templates: plain JSON that
//! people edit by hand, so a number may arrive as a string and a missing
//! colour as null.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Accept numbers, numeric strings, and booleans for numeric fields — the
/// project and template files are plain JSON people do edit by hand.
pub fn lenientF64<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().ok_or_else(|| serde::de::Error::custom("bad number")),
        Value::String(s) => s.trim().parse().map_err(|_| serde::de::Error::custom(format!("'{s}' is not a number"))),
        Value::Bool(b) => Ok(if b { 1.0 } else { 0.0 }),
        other => Err(serde::de::Error::custom(format!("expected a number, got {other}"))),
    }
}

pub fn lenientI64<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    lenientF64(d).map(|v| v as i64)
}

pub fn lenientBool<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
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
pub fn lenientOptString<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) if !s.is_empty() => Some(s),
        _ => None,
    })
}

pub fn lenientString<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        Value::Null => String::new(),
        other => other.to_string(),
    })
}

