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
        // Format 1 lists become layers of one panel; shapes split into
        // shapes and images.
        assert_eq!(s.doc().panels.len(), 1, "{}", ex.name);
        let p = &s.doc().panels[0];
        let counts = [
            ("series", p.series().count()),
            ("refLines", p.refLines().count()),
            ("fills", p.bands().count()),
            ("annotations", p.texts().count()),
            ("shapes", p.shapes().count() + p.images().count()),
            ("comparisons", p.metrics().count()),
            ("fits", p.fits().count()),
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
        let (figure, warning) = s.figureSpec(460.8, 345.6, false);
        assert_eq!(warning, None, "{}", ex.name);
        assert_eq!(figure.placeholder, None, "{}", ex.name);
        let spec = &figure.panels[0];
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
    let p = &s.doc().panels[0];
    let ax = &p.axes;
    assert_eq!(ax.title, "Decay at $300\\,$K");
    assert!(ax.yLog && ax.showGrid && !p.legend.frame);
    assert_eq!((ax.titleSize, ax.axisLabelSize), (14.0, 12.0));
    assert!(p.series().any(|e| e.useRightAxis));
    assert!(p.series().any(|e| !e.show));
    // "Measured" (id 2) was stacked on top but listed second in the legend.
    assert_eq!(p.layers.last().unwrap().id(), 2);
    assert_eq!(p.legend.order[..2], [1, 2]);

    let (s, _) = open("shapesAndImage");
    let image = s.doc().panels[0].images().next().unwrap();
    assert!(s.image(image.imageId.unwrap()).is_some(), "the embedded PNG decodes");
    assert!(s.doc().panels[0].shapes().any(|e| e.locked));

    let (s, _) = open("annotations");
    assert!(s.doc().panels[0].legend.at.is_some(), "a dragged legend keeps its place");
}

#[test]
fn pythonProjectsRoundTripUnchanged() {
    // An upgraded project saves as format 2 and reopens exactly as it was.
    for ex in EXPECTED {
        let (s, _) = open(ex.name);
        let saved = s.projectJson();
        assert_eq!(saved["formatVersion"], 2, "{}", ex.name);
        assert!(saved.get("series").is_none() && saved.get("ui").is_none(), "{}: no format 1 keys", ex.name);
        let mut back = Session::new(fonts());
        assert_eq!(back.applyProject(&saved).unwrap(), 0, "{}", ex.name);
        assert_eq!(back.doc(), s.doc(), "{}", ex.name);
        let names = |s: &Session| s.tables().keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&back), names(&s), "{}", ex.name);
    }
}

#[test]
fn rustFormatOneProjectsOpenWhole() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rust");
    for name in ["restacked", "analysis", "twinDates"] {
        let mut s = Session::new(fonts());
        assert_eq!(s.openProject(&dir.join(format!("{name}.plot"))).unwrap(), 0, "{name}");
    }
    let mut s = Session::new(fonts());
    s.openProject(&dir.join("restacked.plot")).unwrap();
    let p = &s.doc().panels[0];
    let kinds: Vec<&str> = p.layers.iter().map(|l| l.kind()).collect();
    assert_eq!(kinds[0], "shape", "the rounded rectangle was sent to the back");
    assert_eq!(*kinds.last().unwrap(), "band", "and a band brought to the front");
    assert_eq!((s.doc().page.width, s.doc().page.height), (6.0, 4.0));
}

#[test]
fn newerFormatsAreRefused() {
    let mut s = Session::new(fonts());
    let err = s.applyProject(&serde_json::json!({"app": "alekhyam", "formatVersion": 3})).unwrap_err();
    assert!(err.contains("newer version"), "{err}");
}
