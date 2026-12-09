//! In-memory tables: the columnar data every series, fit, and comparison reads.
//!
//! A table is an ordered list of equal-length columns. Numbers are stored as
//! `f64` with NaN marking a missing cell, which keeps every downstream
//! computation (plotting, fitting, formulas) on one simple representation.

pub mod dates;
pub mod delimited;
pub mod npy;

use std::path::Path;

use serde::Serialize;

#[derive(Clone, Debug, PartialEq)]
pub enum ColumnData {
    Numeric(Vec<f64>),
    /// Seconds since the Unix epoch (naive UTC); NaN marks a missing cell.
    Datetime(Vec<f64>),
    Text(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ColumnKind {
    Numeric,
    Datetime,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub name: String,
    pub data: ColumnData,
}

impl Column {
    pub fn numeric(name: impl Into<String>, values: Vec<f64>) -> Self {
        Self { name: name.into(), data: ColumnData::Numeric(values) }
    }

    pub fn len(&self) -> usize {
        match &self.data {
            ColumnData::Numeric(v) | ColumnData::Datetime(v) => v.len(),
            ColumnData::Text(v) => v.len(),
        }
    }

    pub fn isEmpty(&self) -> bool {
        self.len() == 0
    }

    pub fn kind(&self) -> ColumnKind {
        match self.data {
            ColumnData::Numeric(_) => ColumnKind::Numeric,
            ColumnData::Datetime(_) => ColumnKind::Datetime,
            ColumnData::Text(_) => ColumnKind::Text,
        }
    }

    /// Numeric in the pandas `select_dtypes("number")` sense — datetimes and
    /// text are excluded from metric/fit/formula pickers.
    pub fn isNumeric(&self) -> bool {
        matches!(self.data, ColumnData::Numeric(_))
    }

    /// Values usable on a plot axis: numbers, or datetimes as epoch seconds.
    pub fn plotValues(&self) -> Option<&[f64]> {
        match &self.data {
            ColumnData::Numeric(v) | ColumnData::Datetime(v) => Some(v),
            ColumnData::Text(_) => None,
        }
    }

    pub fn numericValues(&self) -> Option<&[f64]> {
        match &self.data {
            ColumnData::Numeric(v) => Some(v),
            _ => None,
        }
    }

    pub fn displayValue(&self, row: usize) -> String {
        match &self.data {
            ColumnData::Numeric(v) => formatNumber(v[row]),
            ColumnData::Datetime(v) => {
                let dateOnly = dates::allMidnight(v);
                dates::formatTimestamp(v[row], dateOnly)
            }
            ColumnData::Text(v) => v[row].clone(),
        }
    }

    fn padTo(&mut self, n: usize) {
        match &mut self.data {
            ColumnData::Numeric(v) | ColumnData::Datetime(v) => v.resize(n, f64::NAN),
            ColumnData::Text(v) => v.resize(n, String::new()),
        }
    }
}

/// Shortest round-trip formatting, blank for missing — what pandas writes.
pub fn formatNumber(v: f64) -> String {
    if v.is_nan() {
        String::new()
    } else if v.is_infinite() {
        if v > 0.0 { "inf".into() } else { "-inf".into() }
    } else {
        format!("{v}")
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DataTable {
    columns: Vec<Column>,
}

impl DataTable {
    /// Build a table, padding shorter columns with missing values so every
    /// column has the same length (how pandas aligns a horizontal concat).
    pub fn new(mut columns: Vec<Column>) -> Self {
        let n = columns.iter().map(Column::len).max().unwrap_or(0);
        for c in &mut columns {
            c.padTo(n);
        }
        dedupeNames(&mut columns);
        Self { columns }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "csv" | "txt" => {
                let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                delimited::parseDelimited(&decodeText(&bytes))
            }
            "npy" => {
                let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                npy::arrayToTable(&npy::parseNpy(&bytes)?, None)
            }
            "npz" => {
                let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                npy::readNpz(&bytes)
            }
            _ => Err(format!("Unsupported file type: .{ext}")),
        }
    }

    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub fn nRows(&self) -> usize {
        self.columns.first().map(Column::len).unwrap_or(0)
    }

    pub fn nCols(&self) -> usize {
        self.columns.len()
    }

    /// pandas' `df.empty`: no rows or no columns.
    pub fn isEmpty(&self) -> bool {
        self.nRows() == 0 || self.columns.is_empty()
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }

    pub fn hasColumn(&self, name: &str) -> bool {
        self.column(name).is_some()
    }

    pub fn numericColumnNames(&self) -> Vec<String> {
        self.columns.iter().filter(|c| c.isNumeric()).map(|c| c.name.clone()).collect()
    }

    /// Replace a column in place, or append it. The values must match the
    /// table length (a computed column is always evaluated against it).
    pub fn setColumn(&mut self, name: &str, values: Vec<f64>) -> Result<(), String> {
        if !self.columns.is_empty() && values.len() != self.nRows() {
            return Err(format!(
                "Column '{name}' has {} values but the table has {} rows",
                values.len(),
                self.nRows()
            ));
        }
        match self.columns.iter_mut().find(|c| c.name == name) {
            Some(c) => c.data = ColumnData::Numeric(values),
            None => self.columns.push(Column::numeric(name, values)),
        }
        Ok(())
    }

    pub fn datetimeColumnNames(&self) -> Vec<String> {
        self.columns
            .iter()
            .filter(|c| c.kind() == ColumnKind::Datetime)
            .map(|c| c.name.clone())
            .collect()
    }

    /// Serialise as CSV the way pandas' `to_csv(index=False)` would, so
    /// project files stay readable by any spreadsheet.
    pub fn toCsv(&self) -> String {
        let mut writer = csv::WriterBuilder::new().terminator(csv::Terminator::Any(b'\n')).from_writer(Vec::new());
        let header: Vec<&str> = self.columns.iter().map(|c| c.name.as_str()).collect();
        let _ = writer.write_record(&header);
        let dateOnly: Vec<bool> = self
            .columns
            .iter()
            .map(|c| match &c.data {
                ColumnData::Datetime(v) => dates::allMidnight(v),
                _ => false,
            })
            .collect();
        for row in 0..self.nRows() {
            let record: Vec<String> = self
                .columns
                .iter()
                .zip(&dateOnly)
                .map(|(c, &d)| match &c.data {
                    ColumnData::Numeric(v) => formatNumber(v[row]),
                    ColumnData::Datetime(v) => dates::formatTimestamp(v[row], d),
                    ColumnData::Text(v) => v[row].clone(),
                })
                .collect();
            let _ = writer.write_record(&record);
        }
        String::from_utf8(writer.into_inner().unwrap_or_default()).unwrap_or_default()
    }

    /// The first `limit` rows rendered as display strings (the preview grid).
    pub fn preview(&self, limit: usize) -> Vec<Vec<String>> {
        let n = self.nRows().min(limit);
        (0..n).map(|r| self.columns.iter().map(|c| c.displayValue(r)).collect()).collect()
    }
}

/// Decode file bytes as UTF-8 (dropping a BOM), falling back to Latin-1 so
/// that a file saved by an old spreadsheet still opens instead of failing.
pub fn decodeText(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// Give duplicate or blank headers unique names, matching pandas
/// (`Unnamed: 3`, `x.1`, `x.2`) so every column stays addressable.
fn dedupeNames(columns: &mut [Column]) {
    let mut seen: Vec<String> = Vec::with_capacity(columns.len());
    for (i, c) in columns.iter_mut().enumerate() {
        if c.name.trim().is_empty() {
            c.name = format!("Unnamed: {i}");
        }
        if seen.contains(&c.name) {
            let base = c.name.clone();
            let mut k = 1;
            while seen.contains(&format!("{base}.{k}")) {
                k += 1;
            }
            c.name = format!("{base}.{k}");
        }
        seen.push(c.name.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padsShortColumnsWithMissing() {
        let t = DataTable::new(vec![Column::numeric("a", vec![1.0, 2.0]), Column::numeric("b", vec![3.0])]);
        assert_eq!(t.nRows(), 2);
        assert!(t.column("b").unwrap().numericValues().unwrap()[1].is_nan());
    }

    #[test]
    fn duplicateAndBlankHeadersAreRenamed() {
        let t = DataTable::new(vec![
            Column::numeric("x", vec![1.0]),
            Column::numeric("x", vec![2.0]),
            Column::numeric("", vec![3.0]),
            Column::numeric("x", vec![4.0]),
        ]);
        let names: Vec<_> = t.columns().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["x", "x.1", "Unnamed: 2", "x.2"]);
    }

    #[test]
    fn csvRoundTripKeepsMissingBlank() {
        let t = DataTable::new(vec![
            Column::numeric("a", vec![1.0, f64::NAN, 0.1]),
            Column { name: "s".into(), data: ColumnData::Text(vec!["p,q".into(), "".into(), "r".into()]) },
        ]);
        assert_eq!(t.toCsv(), "a,s\n1,\"p,q\"\n,\n0.1,r\n");
    }

    #[test]
    fn setColumnRejectsWrongLength() {
        let mut t = DataTable::new(vec![Column::numeric("a", vec![1.0, 2.0])]);
        assert!(t.setColumn("b", vec![1.0]).is_err());
        t.setColumn("a", vec![5.0, 6.0]).unwrap();
        assert_eq!(t.column("a").unwrap().numericValues().unwrap(), &[5.0, 6.0]);
    }

    #[test]
    fn latin1FallbackDecodes() {
        assert_eq!(decodeText(b"caf\xe9"), "café");
        assert_eq!(decodeText(b"\xEF\xBB\xBFa,b"), "a,b");
    }
}
