//! CSV / TXT loading with delimiter sniffing and per-column type inference.
//!
//! The first row is always the header (as with pandas' default). A column is
//! numeric when every non-missing cell parses as a number, a datetime when
//! every non-missing cell is an ISO date, and text otherwise.

use super::{dates, Column, ColumnData, DataTable};

const CANDIDATES: &[u8] = b",;\t|";
const SNIFF_LINES: usize = 40;

/// Cell spellings pandas treats as missing by default.
const MISSING: &[&str] = &[
    "", "NA", "N/A", "n/a", "NaN", "nan", "-NaN", "-nan", "NULL", "null", "None", "#N/A", "#NA",
    "<NA>", "-1.#IND", "1.#QNAN", "#N/A N/A",
];

pub fn isMissing(cell: &str) -> bool {
    MISSING.contains(&cell.trim())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delimiter {
    Char(u8),
    Whitespace,
}

pub fn parseDelimited(text: &str) -> Result<DataTable, String> {
    parseWithDelimiter(text, sniffDelimiter(text))
}

pub fn parseWithDelimiter(text: &str, delimiter: Delimiter) -> Result<DataTable, String> {
    let rows = match delimiter {
        Delimiter::Char(d) => splitQuoted(text, d)?,
        Delimiter::Whitespace => splitWhitespace(text),
    };
    let mut iter = rows.into_iter();
    let header = match iter.next() {
        Some(h) => h,
        None => return Ok(DataTable::default()),
    };
    let width = header.len();
    let mut cells: Vec<Vec<String>> = vec![Vec::new(); width];
    for (i, row) in iter.enumerate() {
        if row.len() > width {
            return Err(format!(
                "Expected {width} fields in line {}, saw {}",
                i + 2,
                row.len()
            ));
        }
        for (c, column) in cells.iter_mut().enumerate() {
            column.push(row.get(c).cloned().unwrap_or_default());
        }
    }
    let columns = header
        .into_iter()
        .zip(cells)
        .map(|(name, raw)| Column { name: name.trim().to_owned(), data: inferColumn(raw) })
        .collect();
    Ok(DataTable::new(columns))
}

/// Pick the delimiter whose per-line field count is most consistent, falling
/// back to runs of whitespace (`a b c`) and finally to a single column.
pub fn sniffDelimiter(text: &str) -> Delimiter {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(SNIFF_LINES).collect();
    if lines.is_empty() {
        return Delimiter::Char(b',');
    }
    let mut best: Option<(u8, usize, usize)> = None; // (delim, consistentLines, fields)
    for &d in CANDIDATES {
        let counts: Vec<usize> = lines.iter().map(|l| countOutsideQuotes(l, d)).collect();
        let first = counts[0];
        if first == 0 {
            continue;
        }
        let consistent = counts.iter().filter(|&&c| c == first).count();
        // Every line must at least split; a stray comma inside a
        // whitespace-separated file must not win.
        if counts.iter().any(|&c| c == 0) {
            continue;
        }
        let better = match best {
            None => true,
            Some((_, bc, bf)) => consistent > bc || (consistent == bc && first > bf),
        };
        if better {
            best = Some((d, consistent, first));
        }
    }
    if let Some((d, _, _)) = best {
        return Delimiter::Char(d);
    }
    let fields = lines[0].split_whitespace().count();
    if fields > 1 && lines.iter().all(|l| l.split_whitespace().count() == fields) {
        return Delimiter::Whitespace;
    }
    Delimiter::Char(b',')
}

fn countOutsideQuotes(line: &str, delim: u8) -> usize {
    let mut inQuotes = false;
    let mut n = 0;
    for &b in line.as_bytes() {
        if b == b'"' {
            inQuotes = !inQuotes;
        } else if b == delim && !inQuotes {
            n += 1;
        }
    }
    n
}

fn splitQuoted(text: &str, delim: u8) -> Result<Vec<Vec<String>>, String> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delim)
        .from_reader(text.as_bytes());
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| e.to_string())?;
        if record.iter().all(|f| f.trim().is_empty()) {
            continue; // blank line
        }
        rows.push(record.iter().map(str::to_owned).collect());
    }
    Ok(rows)
}

fn splitWhitespace(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split_whitespace().map(str::to_owned).collect())
        .collect()
}

pub fn parseNumber(cell: &str) -> Option<f64> {
    let s = cell.trim();
    match s {
        "inf" | "+inf" | "Inf" | "INF" | "infinity" | "Infinity" => Some(f64::INFINITY),
        "-inf" | "-Inf" | "-INF" | "-infinity" | "-Infinity" => Some(f64::NEG_INFINITY),
        _ => {
            // Rust also accepts "infinity"/"nan" spellings we handle explicitly;
            // anything alphabetic beyond an exponent is text.
            if s.bytes().any(|b| b.is_ascii_alphabetic() && b != b'e' && b != b'E') {
                return None;
            }
            s.parse::<f64>().ok()
        }
    }
}

fn inferColumn(raw: Vec<String>) -> ColumnData {
    let present: Vec<&String> = raw.iter().filter(|c| !isMissing(c)).collect();
    if present.iter().all(|c| parseNumber(c).is_some()) {
        return ColumnData::Numeric(
            raw.iter().map(|c| if isMissing(c) { f64::NAN } else { parseNumber(c).unwrap_or(f64::NAN) }).collect(),
        );
    }
    if present.iter().all(|c| dates::parseTimestamp(c).is_some()) {
        return ColumnData::Datetime(
            raw.iter().map(|c| dates::parseTimestamp(c).unwrap_or(f64::NAN)).collect(),
        );
    }
    ColumnData::Text(raw.into_iter().map(|c| if isMissing(&c) { String::new() } else { c }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::ColumnKind;

    fn names(t: &DataTable) -> Vec<&str> {
        t.columns().iter().map(|c| c.name.as_str()).collect()
    }

    #[test]
    fn commaDelimited() {
        let t = parseDelimited("a,b,c\n1,2,3\n4,5,6\n").unwrap();
        assert_eq!(names(&t), ["a", "b", "c"]);
        assert_eq!(t.nRows(), 2);
    }

    #[test]
    fn whitespaceDelimited() {
        let t = parseDelimited("a b c\n1 2 3\n4   5\t6\n").unwrap();
        assert_eq!(names(&t), ["a", "b", "c"]);
        assert_eq!(t.column("c").unwrap().numericValues().unwrap(), &[3.0, 6.0]);
    }

    #[test]
    fn semicolonWithDecimalCommaStaysText() {
        let t = parseDelimited("a;b\n1,5;2\n3,5;4\n").unwrap();
        assert_eq!(names(&t), ["a", "b"]);
        assert_eq!(t.column("a").unwrap().kind(), ColumnKind::Text);
        assert_eq!(t.column("b").unwrap().kind(), ColumnKind::Numeric);
    }

    #[test]
    fn tabAndPipe() {
        assert_eq!(names(&parseDelimited("x\ty\n1\t2\n").unwrap()), ["x", "y"]);
        assert_eq!(names(&parseDelimited("x|y\n1|2\n").unwrap()), ["x", "y"]);
    }

    #[test]
    fn quotedDelimiterDoesNotSplit() {
        let t = parseDelimited("name,v\n\"a,b\",1\n\"c\",2\n").unwrap();
        assert_eq!(t.column("name").unwrap().displayValue(0), "a,b");
    }

    #[test]
    fn missingCellsBecomeNan() {
        let t = parseDelimited("x,y\n1,\n2,NA\n3,4\n").unwrap();
        let y = t.column("y").unwrap().numericValues().unwrap();
        assert!(y[0].is_nan() && y[1].is_nan());
        assert_eq!(y[2], 4.0);
    }

    #[test]
    fn shortRowsArePaddedLongRowsRejected() {
        let t = parseDelimited("x,y,z\n1,2\n").unwrap();
        assert!(t.column("z").unwrap().numericValues().unwrap()[0].is_nan());
        assert!(parseDelimited("x,y\n1,2,3\n").is_err());
    }

    #[test]
    fn datesAreDetected() {
        let t = parseDelimited("when,v\n2024-01-01,1\n2024-01-02,2\n,3\n").unwrap();
        assert_eq!(t.column("when").unwrap().kind(), ColumnKind::Datetime);
        assert!(!t.column("when").unwrap().isNumeric());
    }

    #[test]
    fn infinityAndScientificParse() {
        let t = parseDelimited("v\n1e3\n-inf\ninf\n").unwrap();
        let v = t.column("v").unwrap().numericValues().unwrap();
        assert_eq!(v[0], 1000.0);
        assert!(v[1].is_infinite() && v[1] < 0.0);
    }

    #[test]
    fn wordsAreNotNumbers() {
        assert_eq!(parseNumber("nancy"), None);
        assert_eq!(parseNumber("12abc"), None);
        assert_eq!(parseNumber(" 2.5 "), Some(2.5));
    }

    #[test]
    fn headerOnlyIsEmpty() {
        assert!(parseDelimited("a,b\n").unwrap().isEmpty());
        assert!(parseDelimited("").unwrap().isEmpty());
    }
}
