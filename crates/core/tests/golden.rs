#![allow(non_snake_case)]
//! Old projects must look the same after every change to the document
//! model or the renderer. Each fixture (saved by the Python app, or by the
//! first Rust version) is rendered and compared with a PNG made before the
//! change; a few pixels may differ (antialiasing, stacking against the
//! axes frame), a visible change may not.
//!
//! On a mismatch the render and a difference image are written to
//! `target/golden-diff/` for inspection.

use std::path::{Path, PathBuf};

use alekhyamCore::export::ExportFormat;
use alekhyamCore::plot::FontBook;
use alekhyamCore::session::Session;

/// A pixel counts as different when any channel moved by more than this.
const CHANNEL_TOLERANCE: u8 = 40;
/// Share of pixels allowed to differ.
const MAX_DIFFERING: f64 = 0.005;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(bytes).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba, "renders are RGBA");
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

fn render(project: &Path) -> Vec<u8> {
    let mut s = Session::new(FontBook::bundled());
    s.openProject(project).unwrap_or_else(|e| panic!("{}: {e}", project.display()));
    s.exportFigure(640.0, 480.0, false, ExportFormat::Png, 100.0).unwrap()
}

fn writeDiff(name: &str, actual: &[u8], width: u32, height: u32, diff: &[u8]) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/golden-diff");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(format!("{name}.actual.png")), actual);
    let file = std::fs::File::create(dir.join(format!("{name}.diff.png"))).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(diff).unwrap();
}

#[test]
fn oldProjectsStillLookTheSame() {
    let mut failures = Vec::new();
    let mut count = 0;
    for dir in ["python", "rust"] {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(fixtures().join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "plot"))
            .collect();
        paths.sort();
        for path in paths {
            count += 1;
            let name = format!("{dir}-{}", path.file_stem().unwrap().to_string_lossy());
            let golden = std::fs::read(fixtures().join("golden").join(format!("{name}.png"))).unwrap_or_else(|_| panic!("no golden for {name}"));
            let actualPng = render(&path);
            let (gw, gh, g) = decode(&golden);
            let (aw, ah, a) = decode(&actualPng);
            if (gw, gh) != (aw, ah) {
                failures.push(format!("{name}: size {aw}×{ah}, golden {gw}×{gh}"));
                continue;
            }
            // Differing pixels are drawn red on a faded copy of the golden.
            let mut diff = Vec::with_capacity(g.len());
            let mut differing = 0usize;
            for (pg, pa) in g.chunks(4).zip(a.chunks(4)) {
                let off = pg.iter().zip(pa).any(|(x, y)| x.abs_diff(*y) > CHANNEL_TOLERANCE);
                if off {
                    differing += 1;
                    diff.extend_from_slice(&[255, 0, 0, 255]);
                } else {
                    let fade = |c: u8| 255 - (255 - c) / 4;
                    diff.extend_from_slice(&[fade(pg[0]), fade(pg[1]), fade(pg[2]), 255]);
                }
            }
            let share = differing as f64 / (gw * gh) as f64;
            eprintln!("{name}: {:.3}% of pixels differ", share * 100.0);
            if share > MAX_DIFFERING {
                writeDiff(&name, &actualPng, gw, gh, &diff);
                failures.push(format!("{name}: {:.2}% of pixels differ", share * 100.0));
            }
        }
    }
    assert!(count >= 11, "expected every fixture, found {count}");
    assert!(failures.is_empty(), "renders changed (see target/golden-diff):\n{}", failures.join("\n"));
}
