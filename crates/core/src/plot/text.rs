//! Fonts and text: measuring strings for layout, and a small mathtext subset
//! so labels written for matplotlib (`$x^2$`, `$\mu$m`) keep rendering.
//!
//! Layout needs real glyph advances — the axes are sized around the tick
//! labels — so the same font database is used to measure here and to rasterise
//! PNG/PDF exports, keeping both consistent.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use resvg::usvg::fontdb::{Database, Family, Query, Stretch, Style, Weight, ID};

pub const DEFAULT_FAMILY: &str = "DejaVu Serif";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontWeight {
    Light,
    Normal,
    Bold,
}

impl FontWeight {
    pub fn parse(s: &str) -> Self {
        match s {
            "bold" | "heavy" | "semibold" => FontWeight::Bold,
            "light" | "ultralight" => FontWeight::Light,
            _ => FontWeight::Normal,
        }
    }

    pub fn svgValue(self) -> &'static str {
        match self {
            FontWeight::Light => "300",
            FontWeight::Normal => "normal",
            FontWeight::Bold => "bold",
        }
    }

    fn fontdb(self) -> Weight {
        match self {
            FontWeight::Light => Weight::LIGHT,
            FontWeight::Normal => Weight::NORMAL,
            FontWeight::Bold => Weight::BOLD,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct FaceMetrics {
    unitsPerEm: f64,
    ascender: f64,
    descender: f64,
}

type FaceKey = (String, FontWeight, bool);

/// A font compiled into the app. The figure's default families ship with
/// it so text is measured, drawn and exported from the same files on every
/// machine; the window loads these bytes too, so the screen matches.
pub struct BundledFont {
    pub family: &'static str,
    pub bold: bool,
    pub italic: bool,
    pub data: &'static [u8],
}

macro_rules! bundled {
    ($family:literal, $bold:literal, $italic:literal, $file:literal) => {
        BundledFont { family: $family, bold: $bold, italic: $italic, data: include_bytes!(concat!("../../fonts/", $file)) }
    };
}

pub const BUNDLED_FONTS: &[BundledFont] = &[
    bundled!("DejaVu Serif", false, false, "DejaVuSerif.ttf"),
    bundled!("DejaVu Serif", true, false, "DejaVuSerif-Bold.ttf"),
    bundled!("DejaVu Serif", false, true, "DejaVuSerif-Italic.ttf"),
    bundled!("DejaVu Serif", true, true, "DejaVuSerif-BoldItalic.ttf"),
    bundled!("DejaVu Sans", false, false, "DejaVuSans.ttf"),
    bundled!("DejaVu Sans", true, false, "DejaVuSans-Bold.ttf"),
    bundled!("DejaVu Sans", false, true, "DejaVuSans-Oblique.ttf"),
    bundled!("DejaVu Sans", true, true, "DejaVuSans-BoldOblique.ttf"),
];

fn bundledDatabase() -> Database {
    let mut db = Database::new();
    for f in BUNDLED_FONTS {
        db.load_font_data(f.data.to_vec());
    }
    db
}

/// The font database plus cached metrics. Cheap to clone.
#[derive(Clone)]
pub struct FontBook {
    db: Arc<Database>,
    faces: Arc<Mutex<HashMap<FaceKey, Option<ID>>>>,
    metrics: Arc<Mutex<HashMap<ID, FaceMetrics>>>,
    advances: Arc<Mutex<HashMap<(ID, char), f64>>>,
}

impl FontBook {
    /// Only the bundled fonts: identical everywhere, for tests and for
    /// renders that must not depend on the machine.
    pub fn bundled() -> Self {
        Self::fromDatabase(bundledDatabase())
    }

    /// The bundled fonts, then every system font. The bundled files are
    /// loaded first so their families always resolve to them, even where
    /// the system has a different version installed.
    pub fn system() -> Self {
        let mut db = bundledDatabase();
        db.load_system_fonts();
        // Inside a Flatpak the host's fonts are mounted here; without them a
        // project could only use the runtime's handful of families.
        for dir in ["/run/host/fonts", "/run/host/user-fonts", "/run/host/local-fonts"] {
            if std::path::Path::new(dir).is_dir() {
                db.load_fonts_dir(dir);
            }
        }
        Self::fromDatabase(db)
    }

    pub fn fromDatabase(mut db: Database) -> Self {
        // Generic families must resolve to something sensible on every OS.
        for serif in ["DejaVu Serif", "Times New Roman", "Liberation Serif", "Noto Serif"] {
            if db.faces().any(|f| f.families.iter().any(|(n, _)| n == serif)) {
                db.set_serif_family(serif);
                break;
            }
        }
        for sans in ["DejaVu Sans", "Arial", "Liberation Sans", "Noto Sans", "Helvetica"] {
            if db.faces().any(|f| f.families.iter().any(|(n, _)| n == sans)) {
                db.set_sans_serif_family(sans);
                break;
            }
        }
        Self {
            db: Arc::new(db),
            faces: Arc::default(),
            metrics: Arc::default(),
            advances: Arc::default(),
        }
    }

    pub fn database(&self) -> Arc<Database> {
        self.db.clone()
    }

    /// Sorted, de-duplicated family names for the font picker.
    pub fn families(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .db
            .faces()
            .filter_map(|f| f.families.first().map(|(n, _)| n.clone()))
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        names
    }

    fn face(&self, family: &str, weight: FontWeight, italic: bool) -> Option<ID> {
        let key = (family.to_owned(), weight, italic);
        if let Some(id) = self.faces.lock().ok()?.get(&key) {
            return *id;
        }
        let families = [Family::Name(family), Family::Serif, Family::SansSerif];
        let id = self.db.query(&Query {
            families: &families,
            weight: weight.fontdb(),
            stretch: Stretch::Normal,
            style: if italic { Style::Italic } else { Style::Normal },
        });
        if let Ok(mut faces) = self.faces.lock() {
            faces.insert(key, id);
        }
        id
    }

    fn faceMetrics(&self, id: ID) -> Option<FaceMetrics> {
        if let Some(m) = self.metrics.lock().ok()?.get(&id) {
            return Some(*m);
        }
        let m = self.db.with_face_data(id, |data, index| {
            let face = ttf_parser::Face::parse(data, index).ok()?;
            Some(FaceMetrics {
                unitsPerEm: f64::from(face.units_per_em()),
                ascender: f64::from(face.ascender()),
                descender: f64::from(face.descender()),
            })
        })??;
        self.metrics.lock().ok()?.insert(id, m);
        Some(m)
    }

    /// Advance width of `text` at 1pt, in pt.
    fn advance(&self, id: Option<ID>, text: &str) -> f64 {
        let Some(id) = id else {
            return text.chars().count() as f64 * 0.6;
        };
        let Some(metrics) = self.faceMetrics(id) else {
            return text.chars().count() as f64 * 0.6;
        };
        let mut total = 0.0;
        let mut missing = Vec::new();
        if let Ok(cache) = self.advances.lock() {
            for ch in text.chars() {
                match cache.get(&(id, ch)) {
                    Some(a) => total += a,
                    None => missing.push(ch),
                }
            }
        }
        if !missing.is_empty() {
            let measured: Vec<(char, f64)> = self
                .db
                .with_face_data(id, |data, index| {
                    let face = ttf_parser::Face::parse(data, index).ok();
                    missing
                        .iter()
                        .map(|&ch| {
                            let adv = face
                                .as_ref()
                                .and_then(|f| f.glyph_index(ch).and_then(|g| f.glyph_hor_advance(g)))
                                .map(|a| f64::from(a) / metrics.unitsPerEm)
                                .unwrap_or(0.6);
                            (ch, adv)
                        })
                        .collect()
                })
                .unwrap_or_default();
            if let Ok(mut cache) = self.advances.lock() {
                for (ch, adv) in measured {
                    total += adv;
                    cache.insert((id, ch), adv);
                }
            }
        }
        total
    }

    /// (ascent, descent) at 1pt; descent is positive (below the baseline).
    pub fn verticalMetrics(&self, family: &str, weight: FontWeight) -> (f64, f64) {
        self.face(family, weight, false)
            .and_then(|id| self.faceMetrics(id))
            .map(|m| (m.ascender / m.unitsPerEm, -m.descender / m.unitsPerEm))
            .unwrap_or((0.93, 0.24))
    }

    pub fn measure(&self, text: &RichText, style: &TextStyle) -> TextExtent {
        let (ascent, descent) = self.verticalMetrics(&style.family, style.weight);
        let mut width = 0.0;
        let mut top = ascent * style.size;
        let mut bottom = descent * style.size;
        for run in &text.runs {
            let size = style.size * run.scale;
            let id = self.face(&style.family, style.weight, run.italic);
            width += self.advance(id, &run.text) * size;
            top = top.max(ascent * size + run.rise * style.size);
            bottom = bottom.max(descent * size - run.rise * style.size);
        }
        TextExtent { width, ascent: top, descent: bottom }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub family: String,
    pub size: f64,
    pub weight: FontWeight,
}

impl TextStyle {
    pub fn new(family: &str, size: f64) -> Self {
        Self { family: family.to_owned(), size, weight: FontWeight::Normal }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextExtent {
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
}

impl TextExtent {
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }
}

/// One styled piece of a label. `rise` is in em of the base size (positive
/// is up), `scale` multiplies the base font size.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub italic: bool,
    pub scale: f64,
    pub rise: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RichText {
    pub runs: Vec<Run>,
}

impl RichText {
    pub fn plain(text: &str) -> Self {
        Self { runs: vec![Run { text: text.to_owned(), italic: false, scale: 1.0, rise: 0.0 }] }
    }

    pub fn isEmpty(&self) -> bool {
        self.runs.iter().all(|r| r.text.is_empty())
    }

    /// `base` with a raised `exponent`, e.g. 10⁻³ or ×10⁶.
    pub fn power(base: &str, exponent: &str) -> Self {
        Self {
            runs: vec![
                Run { text: base.to_owned(), italic: false, scale: 1.0, rise: 0.0 },
                Run { text: exponent.to_owned(), italic: false, scale: SCRIPT_SCALE, rise: SUPER_RISE },
            ],
        }
    }

    /// Parse a label that may contain `$…$` math. Outside math everything is
    /// literal; inside, `^`/`_` make super/subscripts, `\name` maps to a
    /// symbol, and letters are italic like matplotlib's mathtext.
    pub fn parse(src: &str) -> Self {
        let mut runs: Vec<Run> = Vec::new();
        let mut push = |text: String, italic: bool, scale: f64, rise: f64| {
            if text.is_empty() {
                return;
            }
            if let Some(last) = runs.last_mut() {
                if last.italic == italic && last.scale == scale && last.rise == rise {
                    last.text.push_str(&text);
                    return;
                }
            }
            runs.push(Run { text, italic, scale, rise });
        };
        let chars: Vec<char> = src.chars().collect();
        let dollars = chars.iter().enumerate().filter(|(i, &c)| c == '$' && (*i == 0 || chars[i - 1] != '\\')).count();
        let mut i = 0;
        let mut inMath = false;
        let mut literal = String::new();
        while i < chars.len() {
            let c = chars[i];
            if !inMath {
                if c == '\\' && chars.get(i + 1) == Some(&'$') {
                    literal.push('$');
                    i += 2;
                    continue;
                }
                // An unpaired `$` (a price, "$5") stays literal.
                if c == '$' && dollars >= 2 {
                    push(std::mem::take(&mut literal), false, 1.0, 0.0);
                    inMath = true;
                    i += 1;
                    continue;
                }
                literal.push(c);
                i += 1;
                continue;
            }
            if c == '$' {
                inMath = false;
                i += 1;
                continue;
            }
            if c == '^' || c == '_' {
                let (group, next) = mathGroup(&chars, i + 1);
                let rise = if c == '^' { SUPER_RISE } else { -SUB_DROP };
                for (text, italic) in mathAtoms(&group) {
                    push(text, italic, SCRIPT_SCALE, rise);
                }
                i = next;
                continue;
            }
            let (group, next) = if c == '{' { mathGroup(&chars, i) } else { (chars[i..=i].iter().collect(), i + 1) };
            if c == '\\' {
                let end = chars[i + 1..].iter().position(|c| !c.is_ascii_alphabetic()).map_or(chars.len(), |p| i + 1 + p);
                let name: String = chars[i + 1..end].iter().collect();
                if name.is_empty() {
                    // \, \; \! spacing and escaped punctuation
                    let next = chars.get(i + 1).copied().unwrap_or(' ');
                    push(if matches!(next, ',' | ';' | ':' | ' ') { "\u{2009}".into() } else { next.to_string() }, false, 1.0, 0.0);
                    i += 2;
                    continue;
                }
                if matches!(name.as_str(), "mathrm" | "rm" | "text" | "mathdefault" | "mathbf" | "mathit") {
                    let (arg, after) = mathGroup(&chars, end);
                    push(arg, name == "mathit", 1.0, 0.0);
                    i = after;
                    continue;
                }
                push(symbol(&name).map_or(name.clone(), str::to_owned), false, 1.0, 0.0);
                i = end;
                continue;
            }
            for (text, italic) in mathAtoms(&group) {
                push(text, italic, 1.0, 0.0);
            }
            i = next;
        }
        push(literal, false, 1.0, 0.0);
        RichText { runs }
    }
}

pub const SCRIPT_SCALE: f64 = 0.7;
const SUPER_RISE: f64 = 0.42;
const SUB_DROP: f64 = 0.18;

/// Read a `{…}` group or a single atom (char or `\command`) starting at `i`.
fn mathGroup(chars: &[char], i: usize) -> (String, usize) {
    match chars.get(i) {
        Some('{') => {
            let mut depth = 0;
            for (j, &c) in chars.iter().enumerate().skip(i) {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            return (chars[i + 1..j].iter().collect(), j + 1);
                        }
                    }
                    _ => {}
                }
            }
            (chars[i + 1..].iter().collect(), chars.len())
        }
        Some('\\') => {
            let end = chars[i + 1..].iter().position(|c| !c.is_ascii_alphabetic()).map_or(chars.len(), |p| i + 1 + p);
            (chars[i..end.max(i + 2).min(chars.len())].iter().collect(), end.max(i + 2).min(chars.len()))
        }
        Some(&c) => (c.to_string(), i + 1),
        None => (String::new(), i),
    }
}

/// Split math text into (text, italic) atoms: latin letters are italic,
/// `\commands` become symbols, braces vanish.
fn mathAtoms(src: &str) -> Vec<(String, bool)> {
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let end = chars[i + 1..].iter().position(|c| !c.is_ascii_alphabetic()).map_or(chars.len(), |p| i + 1 + p);
            let name: String = chars[i + 1..end].iter().collect();
            if matches!(name.as_str(), "mathrm" | "rm" | "text" | "mathdefault") {
                let (arg, after) = mathGroup(&chars, end);
                out.push((arg, false));
                i = after;
                continue;
            }
            out.push((symbol(&name).map_or(name.clone(), str::to_owned), false));
            i = end.max(i + 1);
            continue;
        }
        if c == '{' || c == '}' {
            i += 1;
            continue;
        }
        let shown = if c == '-' { '\u{2212}' } else { c };
        out.push((shown.to_string(), c.is_ascii_alphabetic()));
        i += 1;
    }
    out
}

fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α", "beta" => "β", "gamma" => "γ", "delta" => "δ", "epsilon" => "ε",
        "varepsilon" => "ε", "zeta" => "ζ", "eta" => "η", "theta" => "θ", "iota" => "ι",
        "kappa" => "κ", "lambda" => "λ", "mu" => "μ", "nu" => "ν", "xi" => "ξ", "pi" => "π",
        "rho" => "ρ", "sigma" => "σ", "tau" => "τ", "upsilon" => "υ", "phi" => "φ",
        "varphi" => "φ", "chi" => "χ", "psi" => "ψ", "omega" => "ω",
        "Gamma" => "Γ", "Delta" => "Δ", "Theta" => "Θ", "Lambda" => "Λ", "Xi" => "Ξ",
        "Pi" => "Π", "Sigma" => "Σ", "Phi" => "Φ", "Psi" => "Ψ", "Omega" => "Ω",
        "times" => "×", "cdot" => "·", "pm" => "±", "mp" => "∓", "circ" => "∘", "degree" => "°",
        "infty" => "∞", "partial" => "∂", "nabla" => "∇", "approx" => "≈", "sim" => "∼",
        "leq" | "le" => "≤", "geq" | "ge" => "≥", "neq" | "ne" => "≠", "propto" => "∝",
        "rightarrow" | "to" => "→", "leftarrow" => "←", "sqrt" => "√", "sum" => "∑",
        "int" => "∫", "AA" => "Å", "hbar" => "ħ", "ell" => "ℓ", "langle" => "⟨", "rangle" => "⟩",
        "prime" => "′", "%" => "%",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyBundledFaceResolvesToItself() {
        let fonts = FontBook::bundled();
        assert_eq!(fonts.families(), ["DejaVu Sans", "DejaVu Serif"]);
        for f in BUNDLED_FONTS {
            let weight = if f.bold { FontWeight::Bold } else { FontWeight::Normal };
            let id = fonts.face(f.family, weight, f.italic).expect(f.family);
            let face = fonts.db.face(id).unwrap();
            assert_eq!(face.families[0].0, f.family);
            assert_eq!(face.weight == Weight::BOLD, f.bold, "{} bold={}", f.family, f.bold);
            assert_eq!(face.style != Style::Normal, f.italic, "{} italic={}", f.family, f.italic);
        }
        let plain = fonts.measure(&RichText::plain("Signal"), &TextStyle::new("DejaVu Serif", 10.0));
        assert!(plain.width > 20.0 && plain.width < 50.0, "{}", plain.width);
    }

    fn texts(r: &RichText) -> Vec<(&str, bool, bool)> {
        r.runs.iter().map(|x| (x.text.as_str(), x.italic, x.rise > 0.0)).collect()
    }

    #[test]
    fn plainTextIsLiteral() {
        assert_eq!(texts(&RichText::parse("Price $5")), [("Price $5", false, false)]);
        assert_eq!(texts(&RichText::parse("a_b^c")), [("a_b^c", false, false)]);
    }

    #[test]
    fn mathSuperscriptsAndSymbols() {
        let r = RichText::parse("Area (m$^2$)");
        assert_eq!(texts(&r), [("Area (m", false, false), ("2", false, true), (")", false, false)]);
        let r = RichText::parse("$\\mu$m");
        assert_eq!(r.runs[0].text, "μm");
        let r = RichText::parse("$x_{max}$");
        assert_eq!(r.runs[0].text, "x");
        assert!(r.runs[0].italic);
        assert!(r.runs[1].rise < 0.0 && r.runs[1].text == "max");
        assert_eq!(RichText::parse("$10^{-3}$").runs[1].text, "\u{2212}3");
    }

    #[test]
    fn measuresWithFallbackWhenNoFonts() {
        let book = FontBook::fromDatabase(Database::new());
        let e = book.measure(&RichText::plain("abcd"), &TextStyle::new("Nope", 10.0));
        assert!((e.width - 24.0).abs() < 1e-9);
        assert!(e.height() > 10.0);
    }
}
