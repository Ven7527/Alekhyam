//! Render a `.plot` project (or data files) to an image without the window.
//!
//!     cargo run --example renderProject -- input.plot|data.csv… out.png [dpi]
#![allow(non_snake_case)]

use std::path::PathBuf;

use alekhyamCore::export::ExportFormat;
use alekhyamCore::plot::FontBook;
use alekhyamCore::session::Session;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: renderProject <input.plot | data files…> <out.png|pdf|svg> [dpi]".into());
    }
    let (inputs, rest) = match args.iter().position(|a| ExportFormat::parse(a.rsplit('.').next().unwrap_or("")).is_some()) {
        Some(i) => args.split_at(i),
        None => return Err("give an output file ending in .png, .pdf or .svg".into()),
    };
    let out = PathBuf::from(&rest[0]);
    let dpi: f64 = rest.get(1).and_then(|d| d.parse().ok()).unwrap_or(150.0);
    let mut session = Session::new(FontBook::system());
    if inputs.len() == 1 && inputs[0].ends_with(".plot") {
        session.openProject(&PathBuf::from(&inputs[0]))?;
    } else {
        let report = session.openFiles(&inputs.iter().map(PathBuf::from).collect::<Vec<_>>());
        if !report.errors.is_empty() {
            return Err(report.errors.join("\n"));
        }
    }
    let format = ExportFormat::parse(out.extension().and_then(|e| e.to_str()).unwrap_or("png")).unwrap_or(ExportFormat::Png);
    let bytes = session.exportFigure(840.0, 620.0, false, format, dpi)?;
    std::fs::write(&out, bytes).map_err(|e| e.to_string())
}
