//! Colour parsing (hex, matplotlib names like `tab:blue` / `C3`, CSS names)
//! and the colormaps used for palettes and colour-by-column scatter.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f64,
}

impl Rgba {
    pub const BLACK: Rgba = Rgba { r: 0, g: 0, b: 0, a: 1.0 };
    pub const WHITE: Rgba = Rgba { r: 255, g: 255, b: 255, a: 1.0 };

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub fn hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn lerp(&self, other: &Rgba, t: f64) -> Rgba {
        let mix = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
        Rgba { r: mix(self.r, other.r), g: mix(self.g, other.g), b: mix(self.b, other.b), a: self.a + (other.a - self.a) * t }
    }
}

/// matplotlib's default "tab10" cycle — the colour of series i when no
/// colour is set.
pub const TAB_COLORS: [(&str, &str); 10] = [
    ("tab:blue", "#1f77b4"),
    ("tab:orange", "#ff7f0e"),
    ("tab:green", "#2ca02c"),
    ("tab:red", "#d62728"),
    ("tab:purple", "#9467bd"),
    ("tab:brown", "#8c564b"),
    ("tab:pink", "#e377c2"),
    ("tab:gray", "#7f7f7f"),
    ("tab:olive", "#bcbd22"),
    ("tab:cyan", "#17becf"),
];

pub fn cycleColor(i: usize) -> Rgba {
    parseColor(TAB_COLORS[i % TAB_COLORS.len()].1).unwrap_or(Rgba::BLACK)
}

const NAMED: &[(&str, &str)] = &[
    ("black", "#000000"), ("white", "#ffffff"), ("red", "#ff0000"), ("green", "#008000"),
    ("blue", "#0000ff"), ("yellow", "#ffff00"), ("cyan", "#00ffff"), ("magenta", "#ff00ff"),
    ("orange", "#ffa500"), ("purple", "#800080"), ("brown", "#a52a2a"), ("pink", "#ffc0cb"),
    ("gray", "#808080"), ("grey", "#808080"), ("olive", "#808000"), ("navy", "#000080"),
    ("teal", "#008080"), ("maroon", "#800000"), ("lime", "#00ff00"), ("silver", "#c0c0c0"),
    ("gold", "#ffd700"), ("indigo", "#4b0082"), ("violet", "#ee82ee"), ("darkgray", "#a9a9a9"),
    ("lightgray", "#d3d3d3"), ("darkblue", "#00008b"), ("darkred", "#8b0000"), ("darkgreen", "#006400"),
    ("skyblue", "#87ceeb"), ("coral", "#ff7f50"), ("salmon", "#fa8072"), ("tomato", "#ff6347"),
    ("crimson", "#dc143c"), ("steelblue", "#4682b4"), ("royalblue", "#4169e1"), ("tan", "#d2b48c"),
    ("b", "#0000ff"), ("g", "#008000"), ("r", "#ff0000"), ("c", "#00bfbf"), ("m", "#bf00bf"),
    ("y", "#bfbf00"), ("k", "#000000"), ("w", "#ffffff"),
];

/// Parse any colour spec the app has ever stored. `none` and unknown specs
/// yield None so the caller can fall back to its default.
pub fn parseColor(spec: &str) -> Option<Rgba> {
    let s = spec.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("none") {
        return None;
    }
    if let Some(hex) = s.strip_prefix('#') {
        let digit = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        let nibble = |i: usize| u8::from_str_radix(hex.get(i..i + 1)?, 16).ok().map(|v| v * 17);
        return match hex.len() {
            3 => Some(Rgba::rgb(nibble(0)?, nibble(1)?, nibble(2)?)),
            6 => Some(Rgba::rgb(digit(0)?, digit(2)?, digit(4)?)),
            8 => Some(Rgba { a: f64::from(digit(6)?) / 255.0, ..Rgba::rgb(digit(0)?, digit(2)?, digit(4)?) }),
            _ => None,
        };
    }
    let lower = s.to_ascii_lowercase();
    if let Some((_, hex)) = TAB_COLORS.iter().find(|(n, _)| *n == lower) {
        return parseColor(hex);
    }
    if let Some(i) = lower.strip_prefix('c').and_then(|d| d.parse::<usize>().ok()) {
        return Some(cycleColor(i));
    }
    if let Some((_, hex)) = NAMED.iter().find(|(n, _)| *n == lower) {
        return parseColor(hex);
    }
    // matplotlib grayscale strings: "0.8"
    if let Ok(v) = s.parse::<f64>() {
        if (0.0..=1.0).contains(&v) {
            let g = (v * 255.0).round() as u8;
            return Some(Rgba::rgb(g, g, g));
        }
    }
    None
}

/// Normalise a stored colour to `#rrggbb` (for UI swatches), if parseable.
pub fn toHex(spec: &str) -> Option<String> {
    parseColor(spec).map(|c| c.hex())
}

pub const COLORMAP_NAMES: &[&str] = &["viridis", "plasma", "cividis", "coolwarm", "turbo", "gray"];

fn colormapStops(name: &str) -> &'static [&'static str] {
    match name {
        "plasma" => &["#0d0887", "#46039f", "#7201a8", "#9c179e", "#bd3786", "#d8576b", "#ed7953", "#fb9f3a", "#fdca26", "#f0f921"],
        "cividis" => &["#00224e", "#123570", "#3b496c", "#575d6d", "#707173", "#8a8678", "#a59c74", "#c3b369", "#e1cc55", "#fee838"],
        "coolwarm" => &["#3b4cc0", "#5d7ce6", "#82a6fb", "#aac7fd", "#cdd9ec", "#ead4c8", "#f7b89c", "#f18d6f", "#d95847", "#b40426"],
        "turbo" => &["#30123b", "#4662d7", "#36aaf9", "#1ae4b6", "#72fe5e", "#c8ef34", "#faba39", "#f66b19", "#ca2a04", "#7a0403"],
        "gray" => &["#000000", "#ffffff"],
        _ => &["#440154", "#482878", "#3e4989", "#31688e", "#26828e", "#1f9e89", "#35b779", "#6ece58", "#b5de2b", "#fde725"],
    }
}

/// Sample a colormap at t ∈ [0, 1].
pub fn colormap(name: &str, t: f64) -> Rgba {
    let stops = colormapStops(name);
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    let pos = t * (stops.len() - 1) as f64;
    let i = (pos.floor() as usize).min(stops.len() - 2);
    let a = parseColor(stops[i]).unwrap_or(Rgba::BLACK);
    let b = parseColor(stops[i + 1]).unwrap_or(Rgba::BLACK);
    a.lerp(&b, pos - i as f64)
}

/// `n` evenly spread colours from a named palette ("Default" = tab10).
pub fn paletteColors(name: &str, n: usize) -> Vec<String> {
    let cmap = match name {
        "Viridis" => "viridis",
        "Plasma" => "plasma",
        "Cividis" => "cividis",
        "Cool → warm" => "coolwarm",
        "Turbo" => "turbo",
        "Grayscale" => "gray",
        _ => return (0..n).map(|i| cycleColor(i).hex()).collect(),
    };
    if n <= 1 {
        return vec![colormap(cmap, 0.5).hex(); n];
    }
    (0..n).map(|i| colormap(cmap, 0.05 + 0.9 * i as f64 / (n - 1) as f64).hex()).collect()
}

pub const PALETTE_NAMES: &[&str] = &["Default", "Viridis", "Plasma", "Cividis", "Cool → warm", "Turbo", "Grayscale"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsesEverySpelling() {
        assert_eq!(parseColor("#1f77b4"), Some(Rgba::rgb(0x1f, 0x77, 0xb4)));
        assert_eq!(parseColor("#fff"), Some(Rgba::WHITE));
        assert_eq!(parseColor("tab:orange").unwrap().hex(), "#ff7f0e");
        assert_eq!(parseColor("C1").unwrap().hex(), "#ff7f0e");
        assert_eq!(parseColor("C11").unwrap().hex(), "#ff7f0e");
        assert_eq!(parseColor("Black"), Some(Rgba::BLACK));
        assert_eq!(parseColor("0.5").unwrap().hex(), "#808080");
        assert!((parseColor("#00000080").unwrap().a - 128.0 / 255.0).abs() < 1e-9);
        assert_eq!(parseColor("none"), None);
        assert_eq!(parseColor("#12"), None);
        assert_eq!(parseColor("nonsense"), None);
    }

    #[test]
    fn colormapEndpoints() {
        assert_eq!(colormap("viridis", 0.0).hex(), "#440154");
        assert_eq!(colormap("viridis", 1.0).hex(), "#fde725");
        assert_eq!(colormap("gray", 0.5).hex(), "#808080");
        assert_eq!(colormap("viridis", f64::NAN).hex(), "#440154");
    }

    #[test]
    fn palettes() {
        assert_eq!(paletteColors("Default", 11)[10], "#1f77b4");
        assert_eq!(paletteColors("Viridis", 3).len(), 3);
        assert_eq!(paletteColors("Grayscale", 1), ["#808080"]);
        assert!(paletteColors("Plasma", 0).is_empty());
    }
}
