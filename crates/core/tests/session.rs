#![allow(non_snake_case)]
//! End-to-end behaviour of the editing session: loading, series data,
//! undo, fits, comparisons, figure building, rendering, projects, exports.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use alekhyamCore::export::ExportFormat;
use alekhyamCore::layers::LayerMove;
use alekhyamCore::model::*;
use alekhyamCore::plot::FontBook;
use alekhyamCore::session::{Session, ViewOverride, EMPTY_MESSAGE, NO_SERIES_MESSAGE};
use serde_json::json;

fn fonts() -> FontBook {
    static FONTS: OnceLock<FontBook> = OnceLock::new();
    FONTS.get_or_init(FontBook::bundled).clone()
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("alekhyam-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }

    fn file(&self, name: &str, contents: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, contents).unwrap();
        p
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const EXP: &str = "t,v,err,c,offset\n0,3.5,0.1,1,0\n1,1.40,0.1,2,0.5\n2,0.77,0.2,3,1\n3,0.58,0.1,4,0\n4,0.52,0.3,5,0.2\n";

fn sessionWith(dir: &Dir, files: &[(&str, &str)]) -> Session {
    let mut s = Session::new(fonts());
    let paths: Vec<PathBuf> = files.iter().map(|(n, c)| dir.file(n, c)).collect();
    let report = s.openFiles(&paths);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    s
}

fn figure(s: &Session) -> alekhyamCore::plot::FigureSpec {
    s.figureSpec(500.0, 350.0, false).0
}

/// The first panel as it will be drawn.
fn spec(s: &Session) -> alekhyamCore::plot::PanelSpec {
    figure(s).panels.into_iter().next().expect("a drawn panel, not the placeholder")
}

fn series(s: &Session) -> Vec<SeriesLayer> {
    s.doc().panels[0].series().cloned().collect()
}

fn fits(s: &Session) -> Vec<FitLayer> {
    s.doc().panels[0].fits().cloned().collect()
}

fn metrics(s: &Session) -> Vec<MetricLayer> {
    s.doc().panels[0].metrics().cloned().collect()
}

fn ser(d: &mut Document, i: usize) -> &mut SeriesLayer {
    d.panels[0].seriesMut().nth(i).unwrap()
}

fn fit(d: &mut Document, i: usize) -> &mut FitLayer {
    d.panels[0].fitsMut().nth(i).unwrap()
}

fn met(d: &mut Document, i: usize) -> &mut MetricLayer {
    d.panels[0].metricsMut().nth(i).unwrap()
}

fn push(d: &mut Document, layer: Layer) {
    d.panels[0].layers.push(layer);
}

fn col(file: &str, c: &str) -> Option<ColumnSpec> {
    Some((file.into(), c.into()))
}

// ── Loading ──────────────────────────────────────────────────────────

#[test]
fn openingCreatesADefaultSeries() {
    let dir = Dir::new("open");
    let s = sessionWith(&dir, &[("exp.csv", EXP)]);
    assert_eq!(series(&s).len(), 1);
    let e = &series(&s)[0];
    assert_eq!(e.xData, col("exp.csv", "t"));
    assert_eq!(e.yData, col("exp.csv", "v"));
}

#[test]
fn secondFileKeepsExistingSeriesAndGetsUniqueLabel() {
    let dir = Dir::new("second");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let other = dir.0.join("sub");
    std::fs::create_dir_all(&other).unwrap();
    let p = other.join("exp.csv");
    std::fs::write(&p, EXP).unwrap();
    let report = s.openFiles(&[p.clone(), p]);
    assert_eq!(report.loaded, ["exp.csv (2)", "exp.csv (3)"]);
    assert_eq!(series(&s).len(), 1);
}

#[test]
fn badFilesReportErrorsAndLoadNothing() {
    let dir = Dir::new("bad");
    let mut s = Session::new(fonts());
    let empty = dir.file("empty.csv", "a,b\n");
    let npy = dir.file("bad.npy", "not a numpy file");
    let json = dir.file("h.json", "{}");
    let report = s.openFiles(&[empty, npy, json, dir.0.join("missing.csv")]);
    assert_eq!(report.errors.len(), 4);
    assert!(report.errors[0].contains("no data"));
    assert!(!s.hasData());
    assert!(series(&s).is_empty());
}

#[test]
fn liveReloadPicksUpChanges() {
    let dir = Dir::new("reload");
    let mut s = sessionWith(&dir, &[("live.csv", "x,y\n1,2\n2,3\n")]);
    let p = dir.0.join("live.csv");
    std::fs::write(&p, "x,y\n1,2\n2,3\n3,9\n").unwrap();
    assert!(s.reloadPath(&p));
    assert_eq!(s.table("live.csv").unwrap().nRows(), 3);
    // A half-written (empty) file keeps the previous data.
    std::fs::write(&p, "").unwrap();
    assert!(!s.reloadPath(&p));
    assert_eq!(s.table("live.csv").unwrap().nRows(), 3);
}

// ── Series data ──────────────────────────────────────────────────────

fn entry(y: &str) -> SeriesLayer {
    SeriesLayer { xData: col("exp.csv", "t"), yData: col("exp.csv", y), ..SeriesLayer::default() }
}

#[test]
fn seriesDataAlignsErrorAndColourColumns() {
    let dir = Dir::new("align");
    let s = sessionWith(&dir, &[("exp.csv", EXP), ("short.csv", "e\n1\n2\n")]);
    let mut e = entry("v");
    e.errData = col("exp.csv", "err");
    e.colorByCol = col("exp.csv", "c");
    let d = s.seriesData(&e).unwrap();
    assert_eq!(d.x.len(), 5);
    assert_eq!(d.err.as_ref().unwrap()[4], 0.3);
    // An error column of the wrong length is ignored, not fatal.
    e.errData = col("short.csv", "e");
    assert!(s.seriesData(&e).unwrap().err.is_none());
}

#[test]
fn filterKeepsAlignment() {
    let dir = Dir::new("filter");
    let s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut e = entry("v");
    e.errData = col("exp.csv", "err");
    e.colorByCol = col("exp.csv", "c");
    e.filterExpr = "x >= 2 and y < 0.7".into();
    let d = s.seriesData(&e).unwrap();
    assert_eq!(d.x, [3.0, 4.0]);
    assert_eq!(d.err.unwrap(), [0.1, 0.3]);
    assert_eq!(d.colors.unwrap(), [4.0, 5.0]);
    e.filterExpr = "y > 100".into();
    assert!(s.seriesData(&e).unwrap().x.is_empty());
    e.filterExpr = "y >>> 1".into();
    assert_eq!(s.seriesData(&e).unwrap().x.len(), 5);
    assert!(Session::validateFilter("y >>> 1").is_err());
    assert!(Session::validateFilter("").is_ok());
}

#[test]
fn seriesDataDropsMissingAndRejectsMismatch() {
    let dir = Dir::new("mismatch");
    let s = sessionWith(&dir, &[("exp.csv", EXP), ("gap.csv", "a,b\n1,\n2,5\n,6\n"), ("other.csv", "z\n1\n2\n")]);
    let gap = SeriesLayer { xData: col("gap.csv", "a"), yData: col("gap.csv", "b"), ..SeriesLayer::default() };
    assert_eq!(s.seriesData(&gap).unwrap().x, [2.0]);
    let cross = SeriesLayer { xData: col("exp.csv", "t"), yData: col("other.csv", "z"), ..SeriesLayer::default() };
    assert!(s.seriesData(&cross).is_none());
    assert!(s.seriesData(&entry("nope")).is_none());
    let missingFile = SeriesLayer { xData: col("gone.csv", "t"), ..entry("v") };
    assert!(s.seriesData(&missingFile).is_none());
}

// ── Undo / redo ──────────────────────────────────────────────────────

#[test]
fn reorderUndoRedoCycle() {
    let dir = Dir::new("undo");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    s.addAllColumns().unwrap();
    let order = |s: &Session| series(&s).iter().map(|e| e.id).collect::<Vec<_>>();
    let before = order(&s);
    let mut doc = s.doc().clone();
    doc.panels[0].layers.swap(0, 1);
    s.commit(doc, true, None);
    let after = order(&s);
    assert_ne!(before, after);
    assert!(s.undo());
    assert_eq!(order(&s), before);
    assert!(s.redo());
    assert_eq!(order(&s), after);
    assert!(!s.redo());
}

#[test]
fn restackingSeriesKeepsColoursAndLegendFollows() {
    let dir = Dir::new("restack");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    s.addAllColumns().unwrap();
    let rect = s.addShape("rect", 1.0, None).unwrap();
    let ids = |s: &Session| series(&s).iter().map(|e| e.id).collect::<Vec<_>>();
    let before = ids(&s);
    let swatches = s.swatches();
    let top = *before.last().unwrap();
    let stack = |s: &Session| s.doc().panels[0].layers.iter().map(Layer::id).collect::<Vec<_>>();

    // The last series goes to the very back: first in the legend, same colour.
    assert!(s.moveLayer(top, LayerMove::Back));
    assert_eq!(stack(&s)[0], top);
    assert_eq!(ids(&s)[0], top, "legend order follows the stack");
    assert_eq!(s.swatches(), swatches, "no series changed colour");
    assert_eq!(spec(&s).series[0].id, Some(top));

    // A shape can go behind everything too; one undo step each.
    assert!(s.moveLayer(rect, LayerMove::Back));
    assert_eq!(stack(&s)[0], rect);
    assert!(s.undo());
    assert!(s.undo());
    assert_eq!(ids(&s), before);
    assert!(series(&s).iter().all(|e| e.color.is_none()), "undo restores automatic colours");
    assert!(!s.moveLayer(9999, LayerMove::Front));
}

#[test]
fn coalescedEditsShareOneUndoStep() {
    let dir = Dir::new("coalesce");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let original = s.doc().panels[0].axes.titleSize;
    for size in [13.0, 14.0, 15.0] {
        let mut doc = s.doc().clone();
        doc.panels[0].axes.titleSize = size;
        s.commit(doc, true, Some("titleSize"));
    }
    assert!(s.undo());
    assert_eq!(s.doc().panels[0].axes.titleSize, original);
}

#[test]
fn newRowsGetFreshUniqueIds() {
    let dir = Dir::new("ids");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut doc = s.doc().clone();
    let dup = ser(&mut doc, 0).clone();
    push(&mut doc, Layer::Series(dup));
    push(&mut doc, Layer::Series(SeriesLayer::default()));
    s.commit(doc, true, None);
    let ids: Vec<i64> = s.doc().ids().collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(ids.len(), unique.len());
    assert!(ids.iter().all(|&i| i > 0));
}

#[test]
fn clearResetsEverythingAndUndoIsANoop() {
    let dir = Dir::new("clear");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    s.addShape("rect", 1.0, None).unwrap();
    s.addComparison();
    s.clearFiles();
    assert!(!s.hasData());
    assert!(s.doc().panels.iter().all(|p| p.layers.is_empty()), "every layer went with the data");
    assert!(!s.undo());
    assert_eq!(figure(&s).placeholder.as_deref(), Some(EMPTY_MESSAGE));
}

// ── Series helpers ───────────────────────────────────────────────────

#[test]
fn addAllAndPalette() {
    let dir = Dir::new("addall");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    assert_eq!(s.addAllColumns().unwrap(), 3);
    assert!(s.addAllColumns().unwrap_err().contains("already"));
    s.applyPalette("Viridis");
    assert!(series(&s).iter().all(|e| e.color.as_deref().is_some_and(|c| c.starts_with('#'))));
}

// ── Comparisons ──────────────────────────────────────────────────────

#[test]
fn comparisonMetricsAndOnPlotLabels() {
    let dir = Dir::new("cmp");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    s.addComparison().unwrap();
    s.addComparison().unwrap();
    let (a, b) = (&metrics(&s)[0], &metrics(&s)[1]);
    assert!(b.metrics.RMSD.settings.y < a.metrics.MSE.settings.y, "new rows stagger their labels");
    let mut doc = s.doc().clone();
    met(&mut doc, 0).refData = col("exp.csv", "v");
    met(&mut doc, 0).cmpData = col("exp.csv", "c");
    met(&mut doc, 0).metrics.RMSD.add = true;
    met(&mut doc, 0).metrics.RMSD.settings.unit = "m".into();
    s.commit(doc, true, None);
    let m = s.computeComparison(&metrics(&s)[0]).unwrap();
    assert_eq!(m.n, 5);
    let sp = spec(&s);
    let label = sp.texts.iter().find(|t| t.text.starts_with("RMSD: ")).expect("metric label");
    assert!(label.text.ends_with(" m"));
    assert!(s.computeComparison(&metrics(&s)[1]).is_none());
}

// ── Fits ─────────────────────────────────────────────────────────────

fn fitSession(dir: &Dir) -> Session {
    let mut csv = String::from("x,y,offset\n");
    for i in 0..40 {
        let x = i as f64 * 0.25;
        let off = (i % 3) as f64 * 0.5;
        csv += &format!("{x},{},{off}\n", 2.0 * x + 1.0 - off);
    }
    sessionWith(dir, &[("lin.csv", &csv)])
}

#[test]
fn fitComputesAndOverlays() {
    let dir = Dir::new("fit");
    let mut s = fitSession(&dir);
    s.addFit().unwrap();
    let mut doc = s.doc().clone();
    fit(&mut doc, 0).xData = col("lin.csv", "x");
    fit(&mut doc, 0).yData = col("lin.csv", "y");
    fit(&mut doc, 0).model = "a * x + b - offset".into();
    s.commit(doc, true, None);
    let r = s.computeFit(&fits(&s)[0]).unwrap();
    assert!((r.popt[0] - 2.0).abs() < 1e-6 && (r.popt[1] - 1.0).abs() < 1e-6);
    assert!(r.usesExtra);
    let sp = spec(&s);
    assert!(sp.series.iter().any(|x| x.label.starts_with("fit: y = ")));

    let mut doc = s.doc().clone();
    fit(&mut doc, 0).overlay = false;
    s.commit(doc, true, None);
    assert!(!spec(&s).series.iter().any(|x| x.label.starts_with("fit")));
    assert_eq!(s.fitExtraColumns(&fits(&s)[0]), ["offset"]);
}

#[test]
fn fitErrorsAreReadable() {
    let dir = Dir::new("fiterr");
    let mut s = fitSession(&dir);
    s.addFit().unwrap();
    let f = fits(&s)[0].clone();
    assert!(s.computeFit(&f).unwrap_err().contains("Select X and Y"));
    let f = FitLayer { xData: col("lin.csv", "x"), yData: col("lin.csv", "y"), ..f };
    assert!(s.computeFit(&f).unwrap_err().contains("model"));
    let bad = FitLayer { model: "a*x".into(), p0: "1, zz".into(), ..f.clone() };
    assert!(s.computeFit(&bad).unwrap_err().contains("not a number"));
    let ok = FitLayer { model: "a*x + b".into(), ..f };
    assert!(s.computeFit(&ok).is_ok());
}

// ── Figure assembly ──────────────────────────────────────────────────

#[test]
fn autoLabelsTitleAndSuppression() {
    let dir = Dir::new("labels");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let sp = spec(&s);
    assert_eq!((sp.title.as_str(), sp.xLabel.as_str(), sp.yLabel.as_str()), ("exp.csv", "t", "v"));
    let mut doc = s.doc().clone();
    doc.panels[0].axes.title = "#none".into();
    doc.panels[0].axes.yLabel = "Signal ($\\mu$V)".into();
    s.commit(doc, true, None);
    let sp = spec(&s);
    assert_eq!(sp.title, "");
    assert_eq!(sp.yLabel, "Signal ($\\mu$V)");
    s.addAllColumns().unwrap();
    assert_eq!(spec(&s).yLabel, "Signal ($\\mu$V)");
    let mut doc = s.doc().clone();
    doc.panels[0].axes.yLabel.clear();
    s.commit(doc, true, None);
    assert_eq!(spec(&s).yLabel, "Y", "several y columns → generic label");
}

#[test]
fn hiddenAndBrokenSeriesHandling() {
    let dir = Dir::new("hidden");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut doc = s.doc().clone();
    ser(&mut doc, 0).show = false;
    s.commit(doc, true, None);
    assert_eq!(figure(&s).placeholder.as_deref(), Some(NO_SERIES_MESSAGE));
    let mut doc = s.doc().clone();
    ser(&mut doc, 0).show = true;
    push(&mut doc, Layer::Series(entry("missing")));
    s.commit(doc, true, None);
    let (sp, warning) = s.figureSpec(500.0, 350.0, false);
    assert_eq!(sp.panels[0].series.len(), 1);
    assert!(warning.unwrap().contains("missing vs t"));
}

#[test]
fn datetimeXAxis() {
    let dir = Dir::new("dates");
    let mut s = sessionWith(&dir, &[("d.csv", "when,v\n2024-01-01,1\n2024-01-15,3\n2024-02-01,2\n")]);
    let sp = spec(&s);
    assert!(sp.xIsDate);
    let r = s.render(700.0, 500.0, false);
    assert!(r.svg.contains("2024-01"), "date tick labels");
    assert!(r.svg.contains("rotate(-30)"));
}

// ── Rendering ────────────────────────────────────────────────────────

#[test]
fn renderProducesTaggedSvgAndLayout() {
    let dir = Dir::new("render");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut doc = s.doc().clone();
    push(&mut doc, Layer::Text(TextLayer { text: "Peak".into(), ..Default::default() }));
    push(&mut doc, Layer::RefLine(RefLineLayer { position: 1.0, ..Default::default() }));
    push(&mut doc, Layer::Band(BandLayer { legendLabel: "band".into(), ..Default::default() }));
    doc.panels[0].axes.title = "A & B <test>".into();
    s.commit(doc, true, None);
    s.addShape("star", 1.3, None).unwrap();
    let r = s.render(800.0, 560.0, false);
    assert!(r.hasPlot);
    assert!(r.svg.starts_with("<svg") && r.svg.ends_with("</svg>"));
    assert!(r.svg.contains("A &amp; B &lt;test&gt;"));
    assert!(r.svg.contains("data-ann=") && r.svg.contains("data-ref=") && r.svg.contains("data-shape=") && r.svg.contains("data-legend"));
    let kinds: Vec<&str> = r.layout.panels[0].hits.iter().map(|h| h.kind).collect();
    for k in ["annotation", "refline", "legend", "legendEntry"] {
        assert!(kinds.contains(&k), "missing {k} in {kinds:?}");
    }
    let a = r.layout.panels[0].axes;
    assert!(a.x0 > 0.0 && a.x1 < 800.0 && a.y0 > 0.0 && a.y1 < 560.0);
    // The SVG must be well-formed enough for the export pipeline.
    assert!(s.exportFigure(800.0, 560.0, false, ExportFormat::Png, 72.0).is_ok());
}

#[test]
fn reversedLogAndTwinAxes() {
    let dir = Dir::new("axes");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut doc = s.doc().clone();
    doc.panels[0].axes.reverseX = true;
    doc.panels[0].axes.reverseY = true;
    doc.panels[0].axes.yLog = true;
    let mut right = entry("c");
    right.useRightAxis = true;
    push(&mut doc, Layer::Series(right));
    s.commit(doc, true, None);
    let r = s.render(700.0, 500.0, false);
    let l = &r.layout.panels[0];
    assert!(l.x.min > l.x.max, "x reversed");
    assert!(l.y.min > l.y.max, "y reversed");
    let y2 = l.y2.expect("twin axis");
    assert!(y2.min > y2.max, "twin follows reverse");
    assert!(l.y.log);
    // Reversing twice is stable: render again and nothing flips back.
    let again = s.render(700.0, 500.0, false).layout.panels.remove(0);
    assert_eq!(again.x.min, l.x.min);
}

#[test]
fn equalAndBoxAspect() {
    let dir = Dir::new("aspect");
    let mut s = sessionWith(&dir, &[("sq.csv", "x,y\n0,0\n1,1\n")]);
    let mut doc = s.doc().clone();
    doc.panels[0].axes.boxAspect = true;
    doc.panels[0].axes.boxAspectW = 1.0;
    doc.panels[0].axes.boxAspectH = 1.0;
    s.commit(doc, true, None);
    let a = s.render(900.0, 500.0, false).layout.panels[0].axes;
    assert!((a.width() - a.height()).abs() < 0.5, "{a:?}");
    let mut doc = s.doc().clone();
    doc.panels[0].axes.boxAspect = false;
    doc.panels[0].axes.equalAspect = true;
    s.commit(doc, true, None);
    let l = s.render(900.0, 500.0, false).layout.panels.remove(0);
    let ux = (l.x.max - l.x.min).abs() / l.axes.width();
    let uy = (l.y.max - l.y.min).abs() / l.axes.height();
    assert!((ux - uy).abs() / ux < 1e-6);
}

#[test]
fn userLimitsAndViewOverride() {
    let dir = Dir::new("limits");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut doc = s.doc().clone();
    doc.panels[0].axes.xMin = "-1".into();
    doc.panels[0].axes.xMax = "10".into();
    doc.panels[0].axes.yMin = "oops".into();
    doc.panels[0].axes.yMax = "2".into();
    s.commit(doc, true, None);
    let l = s.render(600.0, 400.0, false).layout.panels.remove(0);
    assert_eq!((l.x.min, l.x.max), (-1.0, 10.0));
    s.setView(s.doc().panels[0].id, ViewOverride { xLim: Some((1.0, 2.0)), ..Default::default() });
    assert_eq!(s.render(600.0, 400.0, false).layout.panels[0].x.min, 1.0);
    // Editing the limits fields drops the zoom.
    let mut doc = s.doc().clone();
    doc.panels[0].axes.xMax = "11".into();
    s.commit(doc, true, None);
    assert_eq!(s.view(s.doc().panels[0].id), ViewOverride::default());
}

#[test]
fn histogramAndScatterRender() {
    let dir = Dir::new("kinds");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut doc = s.doc().clone();
    ser(&mut doc, 0).plot = SeriesKind::Histogram;
    push(&mut doc, Layer::Series(SeriesLayer { plot: SeriesKind::Scatter, colorByCol: col("exp.csv", "c"), marker: Some("D".into()), ..entry("err") }));
    push(&mut doc, Layer::Series(SeriesLayer { smoothing: true, smoothWindow: 2.0, errData: col("exp.csv", "err"), marker: Some("o".into()), ..entry("c") }));
    s.commit(doc, true, None);
    let r = s.render(640.0, 480.0, false);
    assert!(r.hasPlot);
    assert!(r.layout.panels[0].y.min.min(r.layout.panels[0].y.max) >= 0.0 || r.layout.panels[0].y.min < 0.0);
}

#[test]
fn hoverFindsNearestFinitePoint() {
    let dir = Dir::new("hover");
    let mut s = sessionWith(&dir, &[("h.csv", "x,y\n1,-5\n2,10\n3,100\n")]);
    let mut doc = s.doc().clone();
    doc.panels[0].axes.yLog = true; // y = -5 cannot be drawn and must not win
    s.commit(doc, true, None);
    let l = s.render(600.0, 400.0, false).layout.panels.remove(0);
    let (px, py) = (l.x.toPixel(2.0), l.y.toPixel(10.0));
    let h = s.hover(px + 3.0, py - 2.0).expect("near a point");
    assert_eq!((h.xText.as_str(), h.yText.as_str()), ("2", "10"));
    assert!(s.hover(l.axes.x0 + 1.0, l.axes.y0 + 1.0).is_none());
}

#[test]
fn transparentBackgroundOmitsWhiteFill() {
    let dir = Dir::new("transp");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    assert!(s.render(500.0, 400.0, false).svg.contains("#ffffff"));
    let svg = s.render(500.0, 400.0, true).svg;
    assert!(!svg.contains(r##"fill="#ffffff"/>"##) || svg.contains("fill-opacity=\"0.8\""));
}

// ── Shapes ───────────────────────────────────────────────────────────

#[test]
fn shapesNeedDataAndDuplicate() {
    let mut empty = Session::new(fonts());
    assert!(empty.addShape("rect", 1.0, None).is_err());
    let dir = Dir::new("shapes");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let id = s.addShape("ellipse", 1.5, Some((0.99, 0.99))).unwrap();
    let e = s.doc().panels[0].shapes().next().unwrap().clone();
    assert!(e.x + e.w <= 1.0 + 1e-9 && e.y + e.h <= 1.0 + 1e-9, "clamped inside the axes");
    assert!((e.h - 0.3).abs() < 1e-9, "a visual circle on a 1.5:1 plot area");
    let dup = s.duplicateShape(id).unwrap();
    assert_ne!(dup, id);
    assert_eq!(s.doc().panels[0].shapes().count(), 2);
    assert_eq!(s.doc().panels[0].layers[2].id(), dup, "the copy sits just in front of the original");
    assert!(s.addShape("blob", 1.0, None).is_err());
}

fn tinyPng() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, 2, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&[255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
    }
    out
}

#[test]
fn imagesRenderDuplicateAndSurviveProjects() {
    let dir = Dir::new("image");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let id = s.importImage(&tinyPng(), Some(Path::new("/tmp/a.png")), 1.0).unwrap();
    assert!(s.importImage(b"nope", None, 1.0).is_err());
    let dup = s.duplicateShape(id).unwrap();
    assert!(s.image(dup).is_some());
    assert!(s.render(500.0, 400.0, false).svg.contains("data:image/png;base64,"));
    let path = dir.0.join("p.plot");
    s.saveProject(&path).unwrap();
    let mut back = Session::new(fonts());
    assert_eq!(back.openProject(&path).unwrap(), 0);
    assert_eq!(back.doc().panels[0].images().count(), 2);
    assert!(back.render(500.0, 400.0, false).svg.contains("data:image/png;base64,"));
}

// ── Computed columns ─────────────────────────────────────────────────

#[test]
fn computedColumns() {
    let dir = Dir::new("computed");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    assert_eq!(s.previewFormula("exp.csv", "t * 2").unwrap()[4], 8.0);
    s.addComputedColumn("exp.csv", "double", "t * 2", false).unwrap();
    assert!(s.addComputedColumn("exp.csv", "double", "t", false).unwrap_err().contains("exists"));
    s.addComputedColumn("exp.csv", "double", "t * 3", true).unwrap();
    let t = s.table("exp.csv").unwrap();
    assert_eq!(t.column("double").unwrap().numericValues().unwrap()[1], 3.0);
    assert!(s.addComputedColumn("exp.csv", "", "t", false).is_err());
    assert!(s.addComputedColumn("exp.csv", "bad", "sqrt(", false).is_err());
}

// ── Projects & templates ─────────────────────────────────────────────

#[test]
fn projectRoundTrip() {
    let dir = Dir::new("project");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP), ("d.csv", "when,v\n2024-01-01 06:30:00,1\n2024-01-02,2\n")]);
    let mut doc = s.doc().clone();
    doc.panels[0].axes.title = "Decay".into();
    doc.panels[0].legend.at = Some((0.2, 0.3));
    push(&mut doc, Layer::RefLine(RefLineLayer { position: 0.5, ..Default::default() }));
    s.commit(doc, true, None);
    s.addFit();
    let path = dir.0.join("proj.plot");
    s.saveProject(&path).unwrap();
    let mut back = Session::new(fonts());
    back.openProject(&path).unwrap();
    assert_eq!(back.doc(), s.doc());
    assert_eq!(back.table("exp.csv").unwrap(), s.table("exp.csv").unwrap());
    assert_eq!(back.table("d.csv").unwrap().datetimeColumnNames(), ["when"]);
    assert!(!back.canUndo());
    // New ids never collide with restored ones.
    let maxId = back.doc().ids().max().unwrap();
    assert!(back.addComparison().unwrap() > maxId);
}

#[test]
fn opensPythonFormatProjects() {
    let python = json!({
        "app": "alekhyam", "format": 1, "version": "0.0.1",
        "files": {"a.csv": {"csv": "x,y\n1,2\n2,4\n", "datetime": []}},
        "series": [{"id": 1, "show": true, "xData": ["a.csv", "x"], "yData": ["a.csv", "y"], "kind": "line",
                    "marker": null, "linestyle": "-", "color": "tab:orange", "linewidth": 2.5, "scatterSize": 60,
                    "alpha": 0.9, "legendLabel": "", "markerEdge": true, "useRightAxis": false, "errData": null,
                    "smoothing": false, "smoothWindow": 10, "bins": 20, "filterExpr": "", "colorByCol": null}],
        "refLines": [], "fills": [], "annotations": [], "shapes": [], "comparisons": [], "fits": [],
        "images": {"9": "not base64!"}, "legendLoc": null,
        "ui": {"title": "", "xTickSize": 11, "fontFamily": "DejaVu Serif", "legendPos": "upper left"}
    });
    let mut s = Session::new(fonts());
    let skipped = s.applyProject(&python).unwrap();
    assert_eq!(skipped, 1, "the broken image is skipped, not fatal");
    assert_eq!(series(&s)[0].color.as_deref(), Some("tab:orange"));
    let sp = spec(&s);
    assert_eq!(sp.series[0].color.hex(), "#ff7f0e");
    assert!(s.applyProject(&json!({"app": "other"})).is_err());
    assert!(s.applyProject(&json!([1, 2])).is_err());
}

#[test]
fn templatesRoundTripAndTolerateJunk() {
    let dir = Dir::new("template");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut doc = s.doc().clone();
    doc.panels[0].axes.titleSize = 20.0;
    doc.panels[0].axes.showGrid = true;
    s.commit(doc, true, None);
    let path = dir.0.join("t.json");
    s.saveTemplate(&path).unwrap();
    let mut other = sessionWith(&dir, &[("exp.csv", EXP)]);
    other.loadTemplate(&path).unwrap();
    assert_eq!(other.doc().panels[0].axes.titleSize, 20.0);
    assert!(other.doc().panels[0].axes.showGrid);
    other.applyTemplate(&json!({"titleSize": "big", "legendSize": "14"})).unwrap();
    assert_eq!(other.doc().panels[0].axes.titleSize, 12.0);
    assert_eq!(other.doc().panels[0].legend.size, 14.0);
    let bad = dir.file("bad.json", "{ nope");
    assert!(other.loadTemplate(&bad).is_err());
    assert!(other.applyTemplate(&json!(3)).is_err());
}

// ── Exports ──────────────────────────────────────────────────────────

#[test]
fn exportsInEveryFormat() {
    let dir = Dir::new("export");
    let s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let png = s.exportFigure(600.0, 400.0, false, ExportFormat::Png, 150.0).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    let pdf = s.exportFigure(600.0, 400.0, false, ExportFormat::Pdf, 300.0).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/MediaBox [0 0 432 288]"), "page is the figure's size in points");
    let svg = s.exportFigure(600.0, 400.0, true, ExportFormat::Svg, 300.0).unwrap();
    let svg = String::from_utf8(svg).unwrap();
    assert!(svg.contains(r#"width="432pt""#) && !svg.contains("data-"));
    let raster = s.rasterFigure(600.0, 400.0, 144.0).unwrap();
    assert_eq!((raster.width, raster.height), (864, 576));
    assert!(Session::new(fonts()).exportFigure(600.0, 400.0, false, ExportFormat::Png, 100.0).is_err());
}

#[test]
fn plottedDataCsv() {
    let dir = Dir::new("plotted");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut doc = s.doc().clone();
    ser(&mut doc, 0).filterExpr = "x > 2".into();
    s.commit(doc, true, None);
    let csv = s.plottedDataCsv().unwrap();
    assert_eq!(csv.lines().next().unwrap(), "v vs t · x,v vs t · y");
    assert_eq!(csv.lines().count(), 3);
    s.clearFiles();
    assert!(s.plottedDataCsv().is_err());
}

#[test]
fn snapshotSummarisesForTheWindow() {
    let dir = Dir::new("snapshot");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    s.addFit();
    s.addComparison();
    let v = s.snapshot();
    assert_eq!(v.files[0].nRows, 5);
    assert_eq!(v.swatches.len(), 1);
    assert_eq!(v.swatches.values().next().unwrap(), "#1f77b4");
    assert_eq!(v.fits.len(), 1);
    assert!(v.fits.values().next().unwrap().error.is_some());
    assert!(v.canUndo);
    let json = serde_json::to_value(&v).unwrap();
    assert!(json["doc"]["page"]["font"].is_string());
    let kinds: Vec<&str> = json["doc"]["panels"][0]["layers"].as_array().unwrap().iter().map(|l| l["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["series", "fit", "metric"], "layers in the order they were added");
}

// ── Saving state, figure size, hover ids ──────────────────────────────

#[test]
fn dirtyTracksSavesAndEdits() {
    let dir = Dir::new("dirty");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    assert!(s.snapshot().dirty, "fresh data is unsaved");
    let path = dir.0.join("d.plot");
    s.saveProject(&path).unwrap();
    let v = s.snapshot();
    assert!(!v.dirty);
    assert_eq!(v.projectName.as_deref(), Some("d.plot"));
    let mut doc = s.doc().clone();
    doc.panels[0].axes.title = "x".into();
    s.commit(doc, true, None);
    assert!(s.snapshot().dirty);
    let mut back = Session::new(fonts());
    back.openProject(&path).unwrap();
    assert!(!back.snapshot().dirty);
    back.clearFiles();
    assert!(!back.snapshot().dirty && back.snapshot().projectName.is_none());
}

#[test]
fn figureSizeIsSanitised() {
    let mut s = Session::new(fonts());
    s.applyTemplate(&json!({"figureWidth": 3.5, "figureHeight": 2.6})).unwrap();
    assert_eq!((s.doc().page.width, s.doc().page.height), (3.5, 2.6));
    s.applyTemplate(&json!({"figureWidth": 3.5, "figureHeight": 0})).unwrap();
    assert_eq!((s.doc().page.width, s.doc().page.height), (0.0, 0.0), "half a size means fit");
    s.applyTemplate(&json!({"figureWidth": 99, "figureHeight": 0.2})).unwrap();
    assert_eq!(s.doc().page.width, 0.0);
}

#[test]
fn hoverNamesTheSeries() {
    let dir = Dir::new("hoverid");
    let mut s = sessionWith(&dir, &[("h.csv", "x,y\n1,1\n2,2\n3,3\n")]);
    let id = series(&s)[0].id;
    let l = s.render(600.0, 400.0, false).layout.panels.remove(0);
    let h = s.hover(l.x.toPixel(2.0), l.y.toPixel(2.0)).unwrap();
    assert_eq!(h.seriesId, Some(id));
}

// ── Several panels ───────────────────────────────────────────────────

#[test]
fn panelsShareThePageAndKeepTheirOwnViews() {
    let dir = Dir::new("panels");
    let mut s = sessionWith(&dir, &[("exp.csv", EXP)]);
    let mut doc = s.doc().clone();
    doc.grid = Grid { rows: 1, cols: 2, wGap: 10.0, ..Grid::default() };
    let host = doc.panels[0].id;
    let right = Panel {
        place: Placement::Cell(CellPlace { col: 1, ..CellPlace::default() }),
        layers: vec![Layer::Series(SeriesLayer { plot: SeriesKind::Scatter, ..entry("c") })],
        ..Panel::default()
    };
    let inset = Panel {
        place: Placement::Inset(InsetPlace { host, x: 0.5, y: 0.5, w: 0.4, h: 0.4 }),
        layers: vec![Layer::Series(entry("err"))],
        ..Panel::default()
    };
    doc.panels.push(right);
    doc.panels.push(inset);
    s.commit(doc, true, None);
    let ids: Vec<i64> = s.doc().panels.iter().map(|p| p.id).collect();
    assert!(ids.iter().all(|&i| i > 0) && ids[1] != ids[2], "new panels get ids");

    let r = s.render(1000.0, 400.0, false);
    let l = &r.layout.panels;
    assert_eq!(l.len(), 3);
    assert!(l[0].cell.x1 <= l[1].cell.x0, "side by side");
    assert!(l[1].cell.x0 - l[0].cell.x1 > 10.0, "with the gap between them");
    let (c0, c2) = (l[0].cell, l[2].cell);
    assert!(c2.x0 > c0.x0 && c2.x1 <= c0.x1 && c2.y0 >= c0.y0 && c2.y1 < c0.y1, "the inset sits in its host");
    assert!(r.svg.contains(r#"id="axesClip""#) && r.svg.contains(r#"id="axesClip1""#) && r.svg.contains(r#"id="axesClip2""#));
    assert!(r.svg.contains("translate("), "panels after the first are placed with a transform");

    // Zooming one panel leaves the others alone.
    s.setView(ids[1], ViewOverride { xLim: Some((1.0, 2.0)), ..Default::default() });
    let l = s.render(1000.0, 400.0, false).layout.panels;
    assert_eq!((l[1].x.min, l[1].x.max), (1.0, 2.0));
    assert_ne!((l[0].x.min, l[0].x.max), (1.0, 2.0));

    // Hover finds the point in the panel under the cursor.
    let p = &l[1];
    let (px, py) = (p.x.toPixel(1.0), p.y.toPixel(2.0));
    let h = s.hover(px, py).expect("a point in the right-hand panel");
    assert_eq!(h.seriesId, Some(s.doc().panels[1].layers[0].id()));

    assert!(s.exportFigure(1000.0, 400.0, false, ExportFormat::Pdf, 150.0).unwrap().starts_with(b"%PDF"));
    let csv = s.plottedDataCsv().unwrap();
    assert!(csv.starts_with("1 · ") && csv.contains(",2 · c vs t · x"), "columns say which panel they came from");
}
