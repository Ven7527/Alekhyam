//! NumPy `.npy` / `.npz` reading.
//!
//! Supports the plain numeric, boolean, and fixed-width unicode dtypes plus
//! structured arrays built from them — everything `np.save` produces without
//! pickling. Object arrays are refused, matching `allow_pickle=False`.

use std::io::{Cursor, Read};

use super::{Column, ColumnData, DataTable};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scalar {
    Float(usize),
    Int(usize),
    UInt(usize),
    Bool,
    Unicode(usize), // characters
    Bytes(usize),
}

#[derive(Clone, Debug)]
struct Field {
    name: String,
    scalar: Scalar,
    bigEndian: bool,
    offset: usize,
}

#[derive(Clone, Debug)]
pub struct NpyArray {
    shape: Vec<usize>,
    fields: Option<Vec<Field>>, // structured arrays only
    columns: Vec<ColumnData>,   // decoded: one per 2-D column / field
}

pub fn parseNpy(bytes: &[u8]) -> Result<NpyArray, String> {
    if bytes.len() < 10 || &bytes[..6] != b"\x93NUMPY" {
        return Err("Not a NumPy .npy file (bad magic header)".into());
    }
    let major = bytes[6];
    let (headerLen, start) = match major {
        1 => (u16::from_le_bytes([bytes[8], bytes[9]]) as usize, 10),
        2 | 3 => {
            if bytes.len() < 12 {
                return Err("Truncated .npy header".into());
            }
            (u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize, 12)
        }
        v => return Err(format!("Unsupported .npy format version {v}")),
    };
    let header = bytes
        .get(start..start + headerLen)
        .ok_or("Truncated .npy header")?;
    let header = String::from_utf8_lossy(header);
    let dict = PyLiteral::parse(&header)?;
    let descr = dict.get("descr").ok_or("Missing 'descr' in .npy header")?;
    let fortran = matches!(dict.get("fortran_order"), Some(PyLiteral::Bool(true)));
    let shape: Vec<usize> = match dict.get("shape") {
        Some(PyLiteral::Tuple(items)) => items
            .iter()
            .map(|i| match i {
                PyLiteral::Int(n) if *n >= 0 => Ok(*n as usize),
                _ => Err("Bad shape in .npy header".to_owned()),
            })
            .collect::<Result<_, _>>()?,
        _ => return Err("Missing 'shape' in .npy header".into()),
    };
    let payload = &bytes[start + headerLen..];

    match descr {
        PyLiteral::Str(code) => {
            let (scalar, big) = parseDtype(code)?;
            let itemSize = scalarSize(scalar);
            let count: usize = shape.iter().product();
            if payload.len() < count * itemSize {
                return Err("The .npy file is truncated (fewer bytes than its shape)".into());
            }
            let decoded = |i: usize| decodeScalar(&payload[i * itemSize..], scalar, big);
            let columns = match shape.len() {
                0 => return Err("Unsupported array shape () (must be 1D or 2D)".into()),
                1 => vec![collect(scalar, (0..shape[0]).map(decoded))],
                2 => {
                    let (rows, cols) = (shape[0], shape[1]);
                    (0..cols)
                        .map(|c| {
                            collect(
                                scalar,
                                (0..rows).map(|r| decoded(if fortran { c * rows + r } else { r * cols + c })),
                            )
                        })
                        .collect()
                }
                _ => {
                    return Err(format!(
                        "Unsupported array shape ({}) (must be 1D or 2D)",
                        shape.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")
                    ))
                }
            };
            Ok(NpyArray { shape, fields: None, columns })
        }
        PyLiteral::List(items) => {
            let mut fields = Vec::new();
            let mut offset = 0;
            for item in items {
                let PyLiteral::Tuple(parts) = item else {
                    return Err("Unsupported structured dtype".into());
                };
                match parts.as_slice() {
                    [PyLiteral::Str(name), PyLiteral::Str(code)] => {
                        let (scalar, bigEndian) = parseDtype(code)?;
                        fields.push(Field { name: name.clone(), scalar, bigEndian, offset });
                        offset += scalarSize(scalar);
                    }
                    _ => return Err("Nested or sub-array structured dtypes are not supported".into()),
                }
            }
            if shape.len() != 1 {
                return Err("Structured arrays must be 1D".into());
            }
            let rows = shape[0];
            if payload.len() < rows * offset {
                return Err("The .npy file is truncated (fewer bytes than its shape)".into());
            }
            let columns = fields
                .iter()
                .map(|f| {
                    collect(
                        f.scalar,
                        (0..rows).map(|r| decodeScalar(&payload[r * offset + f.offset..], f.scalar, f.bigEndian)),
                    )
                })
                .collect();
            Ok(NpyArray { shape, fields: Some(fields), columns })
        }
        _ => Err("Unsupported dtype description".into()),
    }
}

/// Columns named the way the Python app named them: `value` for a bare 1-D
/// array, `col0…` for 2-D, `<prefix>_<i>` inside an archive, field names for
/// structured arrays.
pub fn arrayToTable(arr: &NpyArray, prefix: Option<&str>) -> Result<DataTable, String> {
    if let Some(fields) = &arr.fields {
        let columns = fields
            .iter()
            .zip(&arr.columns)
            .map(|(f, d)| Column { name: f.name.clone(), data: d.clone() })
            .collect();
        return Ok(DataTable::new(columns));
    }
    let columns = if arr.shape.len() == 1 {
        vec![Column { name: prefix.unwrap_or("value").to_owned(), data: arr.columns[0].clone() }]
    } else {
        arr.columns
            .iter()
            .enumerate()
            .map(|(i, d)| Column {
                name: match prefix {
                    Some(p) => format!("{p}_{i}"),
                    None => format!("col{i}"),
                },
                data: d.clone(),
            })
            .collect()
    };
    Ok(DataTable::new(columns))
}

/// Every array in the archive becomes columns named after its key; shorter
/// arrays are padded with missing values.
pub fn readNpz(bytes: &[u8]) -> Result<DataTable, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Not a valid .npz archive: {e}"))?;
    let mut columns = Vec::new();
    let mut any = false;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = file.name().to_owned();
        let Some(key) = name.strip_suffix(".npy") else { continue };
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        let arr = parseNpy(&buf).map_err(|e| format!("{key}: {e}"))?;
        columns.extend(arrayToTable(&arr, Some(key))?.columns().iter().cloned());
        any = true;
    }
    if !any {
        return Err("NPZ archive contains no arrays".into());
    }
    Ok(DataTable::new(columns))
}

fn parseDtype(code: &str) -> Result<(Scalar, bool), String> {
    let (order, rest) = match code.chars().next() {
        Some(c @ ('<' | '>' | '|' | '=')) => (c, &code[1..]),
        _ => ('=', code),
    };
    let big = order == '>';
    let kind = rest.chars().next().ok_or("Empty dtype")?;
    let size: usize = rest[1..].parse().unwrap_or(0);
    let scalar = match (kind, size) {
        ('f', 2 | 4 | 8) => Scalar::Float(size),
        ('i', 1 | 2 | 4 | 8) => Scalar::Int(size),
        ('u', 1 | 2 | 4 | 8) => Scalar::UInt(size),
        ('b', 1) => Scalar::Bool,
        ('U', n) if n > 0 => Scalar::Unicode(n),
        ('S', n) if n > 0 => Scalar::Bytes(n),
        ('O', _) => return Err("Object arrays need pickling, which is disabled for safety".into()),
        _ => return Err(format!("Unsupported dtype '{code}'")),
    };
    Ok((scalar, big))
}

fn scalarSize(s: Scalar) -> usize {
    match s {
        Scalar::Float(n) | Scalar::Int(n) | Scalar::UInt(n) | Scalar::Bytes(n) => n,
        Scalar::Bool => 1,
        Scalar::Unicode(n) => 4 * n,
    }
}

enum Cell {
    Num(f64),
    Text(String),
}

fn decodeScalar(b: &[u8], s: Scalar, big: bool) -> Cell {
    macro_rules! read {
        ($t:ty, $n:expr) => {{
            let mut a = [0u8; $n];
            a.copy_from_slice(&b[..$n]);
            if big { <$t>::from_be_bytes(a) } else { <$t>::from_le_bytes(a) }
        }};
    }
    match s {
        Scalar::Float(2) => Cell::Num(halfToF64(read!(u16, 2))),
        Scalar::Float(4) => Cell::Num(f64::from(read!(f32, 4))),
        Scalar::Float(_) => Cell::Num(read!(f64, 8)),
        Scalar::Int(1) => Cell::Num(f64::from(b[0] as i8)),
        Scalar::Int(2) => Cell::Num(f64::from(read!(i16, 2))),
        Scalar::Int(4) => Cell::Num(f64::from(read!(i32, 4))),
        Scalar::Int(_) => Cell::Num(read!(i64, 8) as f64),
        Scalar::UInt(1) => Cell::Num(f64::from(b[0])),
        Scalar::UInt(2) => Cell::Num(f64::from(read!(u16, 2))),
        Scalar::UInt(4) => Cell::Num(f64::from(read!(u32, 4))),
        Scalar::UInt(_) => Cell::Num(read!(u64, 8) as f64),
        Scalar::Bool => Cell::Num(if b[0] != 0 { 1.0 } else { 0.0 }),
        Scalar::Unicode(n) => Cell::Text(
            (0..n)
                .map(|i| {
                    let mut a = [0u8; 4];
                    a.copy_from_slice(&b[i * 4..i * 4 + 4]);
                    if big { u32::from_be_bytes(a) } else { u32::from_le_bytes(a) }
                })
                .take_while(|&c| c != 0)
                .filter_map(char::from_u32)
                .collect(),
        ),
        Scalar::Bytes(n) => Cell::Text(String::from_utf8_lossy(&b[..n]).trim_end_matches('\0').to_owned()),
    }
}

fn collect(s: Scalar, cells: impl Iterator<Item = Cell>) -> ColumnData {
    match s {
        Scalar::Unicode(_) | Scalar::Bytes(_) => ColumnData::Text(
            cells.map(|c| match c {
                Cell::Text(t) => t,
                Cell::Num(n) => n.to_string(),
            })
            .collect(),
        ),
        _ => ColumnData::Numeric(
            cells.map(|c| match c {
                Cell::Num(n) => n,
                Cell::Text(_) => f64::NAN,
            })
            .collect(),
        ),
    }
}

fn halfToF64(h: u16) -> f64 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((h >> 10) & 0x1f);
    let frac = f64::from(h & 0x3ff);
    sign * match exp {
        0 => frac * 2f64.powi(-24),
        31 => if frac == 0.0 { f64::INFINITY } else { f64::NAN },
        e => (1.0 + frac / 1024.0) * 2f64.powi(e - 15),
    }
}

/// Just enough of Python's literal syntax to read an `.npy` header dict.
#[derive(Clone, Debug, PartialEq)]
enum PyLiteral {
    Str(String),
    Int(i64),
    Bool(bool),
    Tuple(Vec<PyLiteral>),
    List(Vec<PyLiteral>),
    Dict(Vec<(String, PyLiteral)>),
}

impl PyLiteral {
    fn parse(src: &str) -> Result<PyLiteral, String> {
        let chars: Vec<char> = src.chars().collect();
        let mut pos = 0;
        let v = Self::value(&chars, &mut pos)?;
        if !matches!(v, PyLiteral::Dict(_)) {
            return Err("The .npy header is not a dictionary".into());
        }
        Ok(v)
    }

    fn get(&self, key: &str) -> Option<&PyLiteral> {
        match self {
            PyLiteral::Dict(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn skip(c: &[char], p: &mut usize) {
        while *p < c.len() && c[*p].is_whitespace() {
            *p += 1;
        }
    }

    fn value(c: &[char], p: &mut usize) -> Result<PyLiteral, String> {
        Self::skip(c, p);
        let bad = || "Malformed .npy header".to_owned();
        match c.get(*p).copied().ok_or_else(bad)? {
            q @ ('\'' | '"') => {
                *p += 1;
                let start = *p;
                while *p < c.len() && c[*p] != q {
                    *p += 1;
                }
                let s: String = c[start..*p].iter().collect();
                *p += 1;
                Ok(PyLiteral::Str(s))
            }
            '(' | '[' => {
                let close = if c[*p] == '(' { ')' } else { ']' };
                let isTuple = c[*p] == '(';
                *p += 1;
                let mut items = Vec::new();
                loop {
                    Self::skip(c, p);
                    if c.get(*p) == Some(&close) {
                        *p += 1;
                        break;
                    }
                    items.push(Self::value(c, p)?);
                    Self::skip(c, p);
                    match c.get(*p) {
                        Some(',') => *p += 1,
                        Some(ch) if *ch == close => {}
                        _ => return Err(bad()),
                    }
                }
                Ok(if isTuple { PyLiteral::Tuple(items) } else { PyLiteral::List(items) })
            }
            '{' => {
                *p += 1;
                let mut items = Vec::new();
                loop {
                    Self::skip(c, p);
                    if c.get(*p) == Some(&'}') {
                        *p += 1;
                        break;
                    }
                    let PyLiteral::Str(k) = Self::value(c, p)? else { return Err(bad()) };
                    Self::skip(c, p);
                    if c.get(*p) != Some(&':') {
                        return Err(bad());
                    }
                    *p += 1;
                    let v = Self::value(c, p)?;
                    items.push((k, v));
                    Self::skip(c, p);
                    if c.get(*p) == Some(&',') {
                        *p += 1;
                    }
                }
                Ok(PyLiteral::Dict(items))
            }
            _ => {
                let start = *p;
                while *p < c.len() && (c[*p].is_alphanumeric() || c[*p] == '-' || c[*p] == '_') {
                    *p += 1;
                }
                let word: String = c[start..*p].iter().collect();
                match word.as_str() {
                    "True" => Ok(PyLiteral::Bool(true)),
                    "False" => Ok(PyLiteral::Bool(false)),
                    w => w.trim_end_matches('L').parse().map(PyLiteral::Int).map_err(|_| bad()),
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    /// Encode an array the way `np.save` does (format 1.0).
    pub fn npyBytes(descr: &str, shape: &str, payload: &[u8]) -> Vec<u8> {
        let mut header = format!("{{'descr': {descr}, 'fortran_order': False, 'shape': {shape}, }}");
        while (10 + header.len() + 1) % 64 != 0 {
            header.push(' ');
        }
        header.push('\n');
        let mut out = b"\x93NUMPY\x01\x00".to_vec();
        out.extend((header.len() as u16).to_le_bytes());
        out.extend(header.as_bytes());
        out.extend(payload);
        out
    }

    fn f64s(v: &[f64]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn i64s(v: &[i64]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn names(t: &DataTable) -> Vec<String> {
        t.columns().iter().map(|c| c.name.clone()).collect()
    }

    #[test]
    fn oneDimensionalIsValue() {
        let arr = parseNpy(&npyBytes("'<f8'", "(3,)", &f64s(&[1.0, 2.0, 3.0]))).unwrap();
        let t = arrayToTable(&arr, None).unwrap();
        assert_eq!(names(&t), ["value"]);
        assert_eq!(t.nRows(), 3);
        assert_eq!(names(&arrayToTable(&arr, Some("sig")).unwrap()), ["sig"]);
    }

    #[test]
    fn twoDimensionalColumns() {
        let arr = parseNpy(&npyBytes("'<i8'", "(2, 3)", &i64s(&[1, 2, 3, 4, 5, 6]))).unwrap();
        let t = arrayToTable(&arr, None).unwrap();
        assert_eq!(names(&t), ["col0", "col1", "col2"]);
        assert_eq!(t.column("col1").unwrap().numericValues().unwrap(), &[2.0, 5.0]);
        assert_eq!(names(&arrayToTable(&arr, Some("g")).unwrap()), ["g_0", "g_1", "g_2"]);
    }

    #[test]
    fn fortranOrder() {
        let mut bytes = npyBytes("'<f8'", "(2, 2)", &f64s(&[1.0, 3.0, 2.0, 4.0]));
        let pos = bytes.windows(5).position(|w| w == b"False").unwrap();
        bytes.splice(pos..pos + 5, b"True ".iter().copied());
        let t = arrayToTable(&parseNpy(&bytes).unwrap(), None).unwrap();
        assert_eq!(t.column("col0").unwrap().numericValues().unwrap(), &[1.0, 3.0]);
    }

    #[test]
    fn structuredUsesFieldNames() {
        let mut payload = Vec::new();
        for (id, val) in [(1i32, 2.5f64), (3, 4.5)] {
            payload.extend(id.to_le_bytes());
            payload.extend(val.to_le_bytes());
        }
        let arr = parseNpy(&npyBytes("[('id', '<i4'), ('val', '<f8')]", "(2,)", &payload)).unwrap();
        let t = arrayToTable(&arr, Some("ignored")).unwrap();
        assert_eq!(names(&t), ["id", "val"]);
        assert_eq!(t.column("id").unwrap().numericValues().unwrap(), &[1.0, 3.0]);
    }

    #[test]
    fn rejectsThreeDimensionsObjectsAndGarbage() {
        assert!(parseNpy(&npyBytes("'<f8'", "(1, 1, 1)", &f64s(&[0.0]))).is_err());
        assert!(parseNpy(&npyBytes("'|O'", "(1,)", &[0; 8])).is_err());
        assert!(parseNpy(b"not a numpy file").is_err());
        assert!(parseNpy(&npyBytes("'<f8'", "(4,)", &f64s(&[1.0]))).is_err());
    }

    #[test]
    fn otherDtypes() {
        let t = arrayToTable(&parseNpy(&npyBytes("'|b1'", "(2,)", &[1, 0])).unwrap(), None).unwrap();
        assert_eq!(t.column("value").unwrap().numericValues().unwrap(), &[1.0, 0.0]);
        let f32s: Vec<u8> = [1.5f32].iter().flat_map(|x| x.to_be_bytes()).collect();
        let t = arrayToTable(&parseNpy(&npyBytes("'>f4'", "(1,)", &f32s)).unwrap(), None).unwrap();
        assert_eq!(t.column("value").unwrap().numericValues().unwrap(), &[1.5]);
        let mut u = Vec::new();
        for ch in "hi\0".chars() {
            u.extend((ch as u32).to_le_bytes());
        }
        let t = arrayToTable(&parseNpy(&npyBytes("'<U3'", "(1,)", &u)).unwrap(), None).unwrap();
        assert_eq!(t.column("value").unwrap().displayValue(0), "hi");
        assert_eq!(halfToF64(0x3c00), 1.0);
    }

    fn npz(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn npzPadsMismatchedLengths() {
        let bytes = npz(&[
            ("x.npy", npyBytes("'<i8'", "(4,)", &i64s(&[1, 2, 3, 4]))),
            ("y.npy", npyBytes("'<i8'", "(2,)", &i64s(&[10, 20]))),
        ]);
        let t = readNpz(&bytes).unwrap();
        assert_eq!(t.nRows(), 4);
        assert_eq!(t.column("y").unwrap().numericValues().unwrap().iter().filter(|v| v.is_nan()).count(), 2);
    }

    #[test]
    fn npzTwoDimensionalIsPrefixed() {
        let t = readNpz(&npz(&[("grid.npy", npyBytes("'<i8'", "(2, 2)", &i64s(&[1, 2, 3, 4])))])).unwrap();
        assert_eq!(names(&t), ["grid_0", "grid_1"]);
    }

    #[test]
    fn emptyNpzIsAnError() {
        assert!(readNpz(&npz(&[])).is_err());
        assert!(readNpz(b"junk").is_err());
    }
}
