//! Writing figures to PNG, PDF, and SVG.
//!
//! All three start from the same SVG the window shows. PNG is rasterised
//! with resvg and tagged with its DPI; PDF is converted with svg2pdf, which
//! embeds (subsetted) fonts so the file looks the same everywhere.

use std::sync::Arc;

use resvg::{tiny_skia, usvg};

use crate::plot::{render, FigureSpec, FontBook, RenderOptions};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Png,
    Pdf,
    Svg,
}

impl ExportFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "pdf" => Some(Self::Pdf),
            "svg" => Some(Self::Svg),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Pdf => "pdf",
            Self::Svg => "svg",
        }
    }
}

fn tree(svg: &str, fonts: &FontBook) -> Result<usvg::Tree, String> {
    let options = usvg::Options { fontdb: fonts.database(), ..usvg::Options::default() };
    usvg::Tree::from_str(svg, &options).map_err(|e| format!("Could not build the figure: {e}"))
}

/// Straight (non-premultiplied) RGBA pixels of the figure at `dpi`.
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub fn rasterize(spec: &FigureSpec, fonts: &FontBook, dpi: f64) -> Result<Raster, String> {
    let rendered = render(spec, fonts, RenderOptions::export(dpi));
    let tree = tree(&rendered.svg, fonts)?;
    // The SVG is sized in points; usvg resolves points at 96 px per inch.
    let scale = (dpi / 96.0) as f32;
    let size = tree.size();
    let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 40_000 * 40_000 {
        return Err(format!("Refusing to render a {w}×{h} pixel image — lower the DPI."));
    }
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or("Could not allocate the image")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Ok(Raster { width: w, height: h, rgba })
}

pub fn encodePng(raster: &Raster, dpi: f64) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, raster.width, raster.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let ppm = (dpi / 0.0254).round() as u32;
        encoder.set_pixel_dims(Some(png::PixelDimensions { xppu: ppm, yppu: ppm, unit: png::Unit::Meter }));
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&raster.rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

pub fn exportFigure(spec: &FigureSpec, fonts: &FontBook, format: ExportFormat, dpi: f64) -> Result<Vec<u8>, String> {
    match format {
        ExportFormat::Svg => Ok(render(spec, fonts, RenderOptions::export(dpi)).svg.into_bytes()),
        ExportFormat::Png => encodePng(&rasterize(spec, fonts, dpi)?, dpi),
        ExportFormat::Pdf => {
            let rendered = render(spec, fonts, RenderOptions::export(dpi));
            let tree = tree(&rendered.svg, fonts)?;
            svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), svg2pdf::PageOptions { dpi: 96.0 })
                .map_err(|e| format!("PDF export failed: {e}"))
        }
    }
}

/// Decode any supported image file to PNG bytes plus its pixel size, for
/// embedding in figures and project files.
pub fn imageToPng(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("Could not load image: {e}"))?;
    let (w, h) = (img.width(), img.height());
    if bytes.starts_with(b"\x89PNG") {
        return Ok((bytes.to_vec(), w, h));
    }
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok((out.into_inner(), w, h))
}

#[allow(dead_code)]
fn _assertSend(_: Arc<FontBook>) {}
