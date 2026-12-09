#![allow(non_snake_case)]
//! Projects saved by the retired Python app open in the engine with nothing
//! dropped. The fixtures in `tests/fixtures/python` were written by that app
//! itself (see the README there), so they carry its exact key layout,
//! defaults and quirks rather than our idea of them.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use alekhyamCore::export::ExportFormat;
use alekhyamCore::plot::FontBook;
use alekhyamCore::session::Session;
use serde_json::Value;

fn fonts() -> FontBook {
    static FONTS: OnceLock<FontBook> = OnceLock::new();
    FONTS.get_or_init(FontBook::bundled).clone()
}

fn fixtureDir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/python")
}

/// What each fixture must produce on the page.
struct Expected {
    name: &'static str,
    plottedSeries: usize,
    refLines: usize,
    fills: usize,
    texts: usize,
    shapes: usize,
    xIsDate: bool,
}

const EXPECTED: &[Expected] = &[
    Expected { name: "annotations", plottedSeries: 1, refLines: 2, fills: 2, texts: 2, shapes: 0, xIsDate: false },
    Expected { name: "basicLine", plottedSeries: 1, refLines: 0, fills: 0, texts: 0, shapes: 0, xIsDate: false },
    Expected { name: "datetimeAxis", plottedSeries: 1, refLines: 0, fills: 0, texts: 0, shapes: 0, xIsDate: true },
    // Two series plus the fit overlay; the two texts are the RMSD and MAE labels.
    Expected { name: "fitAndCompare", plottedSeries: 3, refLines: 0, fills: 0, texts: 2, shapes: 0, xIsDate: false },
    Expected { name: "histogramAndColour", plottedSeries: 2, refLines: 0, fills: 0, texts: 0, shapes: 0, xIsDate: false },
    Expected { name: "shapesAndImage", plottedSeries: 1, refLines: 0, fills: 0, texts: 0, shapes: 7, xIsDate: false },
    // Five rows, one hidden.
    Expected { name: "styledSeries", plottedSeries: 4, refLines: 0, fills: 0, texts: 0, shapes: 0, xIsDate: false },
    Expected { name: "twoFilesWithGaps", plottedSeries: 2, refLines: 0, fills: 0, texts: 0, shapes: 0, xIsDate: false },
];

fn open(name: &str) -> (Session, Value) {
    let path = fixtureDir().join(format!("{name}.plot"));
    let raw: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut s = Session::new(fonts());
    let skipped = s.openProject(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(skipped, 0, "{name}: rows or images were skipped");
    (s, raw)
}

#[test]
fn everyFixtureHasExpectations() {
    // A fixture added without a row in EXPECTED would otherwise go untested.
    let mut onDisk: Vec<String> = std::fs::read_dir(fixtureDir())
        .unwrap()
        .filter_map(|e| {
            let p = e.unwrap().path();
            (p.extension()? == "plot").then(|| p.file_stem().unwrap().to_string_lossy().into_owned())
        })
        .collect();
    onDisk.sort();
    let listed: Vec<&str> = EXPECTED.iter().map(|e| e.name).collect();
    assert_eq!(onDisk, listed);
}

#[test]
fn pythonProjectsOpenWithEveryRow() {
    for ex in EXPECTED {
        let (s, raw) = open(ex.name);
        let doc = s.doc();
        let counts = [
            ("series", doc.series.len()),
            ("refLines", doc.refLines.len()),
            ("fills", doc.fills.len()),
            ("annotations", doc.annotations.len()),
            ("shapes", doc.shapes.len()),
            ("comparisons", doc.comparisons.len()),
            ("fits", doc.fits.len()),
        ];
        for (key, n) in counts {
            assert_eq!(n, raw[key].as_array().unwrap().len(), "{}: {key}", ex.name);
        }
        let files = raw["files"].as_object().unwrap();
        assert_eq!(s.tables().len(), files.len(), "{}: files", ex.name);
    }
}

#[test]
fn pythonProjectsDrawWhatTheyHeld() {
    for ex in EXPECTED {
        let (s, _) = open(ex.name);
        let (spec, warning) = s.figureSpec(460.8, 345.6, false);
        assert_eq!(warning, None, "{}", ex.name);
        assert_eq!(spec.placeholder, None, "{}", ex.name);
        assert_eq!(spec.series.len(), ex.plottedSeries, "{}: series", ex.name);
        assert_eq!(spec.refLines.len(), ex.refLines, "{}: refLines", ex.name);
        assert_eq!(spec.fills.len(), ex.fills, "{}: fills", ex.name);
        assert_eq!(spec.texts.len(), ex.texts, "{}: texts", ex.name);
        assert_eq!(spec.shapes.len(), ex.shapes, "{}: shapes", ex.name);
        assert_eq!(spec.xIsDate, ex.xIsDate, "{}: date axis", ex.name);
        let png = s.exportFigure(640.0, 480.0, false, ExportFormat::Png, 100.0).unwrap();
        assert!(png.starts_with(b"\x89PNG"), "{}", ex.name);
    }
}

#[test]
fn pythonSettingsSurvive() {
    let (s, _) = open("styledSeries");
    let ui = &s.doc().ui;
    assert_eq!(ui.title, "Decay at $300\\,$K");
    assert!(ui.yLog && ui.showGrid && !ui.legendFrame);
    assert_eq!((ui.titleSize, ui.axisLabelSize), (14.0, 12.0));
    assert!(s.doc().series.iter().any(|e| e.useRightAxis));
    assert!(s.doc().series.iter().any(|e| !e.show));

    let (s, _) = open("shapesAndImage");
    let image = s.doc().shapes.iter().find(|e| e.kind == "image").unwrap();
    assert!(s.image(image.imageId.unwrap()).is_some(), "the embedded PNG decodes");
    assert!(s.doc().shapes.iter().any(|e| e.locked));

    let (s, _) = open("annotations");
    assert!(s.doc().legendLoc.is_some(), "a dragged legend keeps its place");
}

#[test]
fn pythonProjectsRoundTripUnchanged() {
    // Saving a Python project and reopening it must not lose or alter rows.
    for ex in EXPECTED {
        let (s, _) = open(ex.name);
        let mut back = Session::new(fonts());
        assert_eq!(back.applyProject(&s.projectJson()).unwrap(), 0, "{}", ex.name);
        // `ui.version` records which app wrote the file, so it is meant to change.
        let mut before = s.doc().clone();
        before.ui.version = back.doc().ui.version.clone();
        assert_eq!(back.doc(), &before, "{}", ex.name);
        let names = |s: &Session| s.tables().keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&back), names(&s), "{}", ex.name);
    }
}
