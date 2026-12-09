#![allow(non_snake_case)]
//! Figures with several panels: the layout solver lines axes up, panels
//! are labelled, and the layout operations keep the document consistent.

use std::path::PathBuf;
use std::sync::OnceLock;

use alekhyamCore::export::ExportFormat;
use alekhyamCore::model::*;
use alekhyamCore::plot::{FontBook, PanelLayout};
use alekhyamCore::session::Session;

fn fonts() -> FontBook {
    static FONTS: OnceLock<FontBook> = OnceLock::new();
    FONTS.get_or_init(FontBook::bundled).clone()
}

const DATA: &str = "t,v,big,small\n0,3.5,1200,0.001\n1,1.4,3400,0.004\n2,0.77,5600,0.002\n3,0.58,9100,0.003\n4,0.52,15000,0.006\n";

fn session(name: &str) -> Session {
    let dir = std::env::temp_dir().join(format!("alekhyam-panels-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path: PathBuf = dir.join("d.csv");
    std::fs::write(&path, DATA).unwrap();
    let mut s = Session::new(fonts());
    assert!(s.openFiles(&[path]).errors.is_empty());
    s
}

fn series(y: &str) -> Layer {
    Layer::Series(SeriesLayer { xData: Some(("d.csv".into(), "t".into())), yData: Some(("d.csv".into(), y.into())), ..SeriesLayer::default() })
}

fn layout(s: &mut Session, w: f64, h: f64) -> Vec<PanelLayout> {
    s.render(w, h, false).layout.panels
}

/// Panels starting in the same column share x0, ending in the same column
/// share x1; likewise for rows. Axes stay inside their cells and the page.
fn assertAligned(d: &Document, l: &[PanelLayout], width: f64, height: f64, what: &str) {
    let place = |i: usize| match d.panels[i].place {
        Placement::Cell(c) => Some((c.row, c.col, c.row + c.rowSpan - 1, c.col + c.colSpan - 1)),
        Placement::Inset(_) => None,
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    for i in 0..l.len() {
        let a = l[i].axes;
        let c = l[i].cell;
        assert!(a.x0 >= c.x0 - 1e-6 && a.x1 <= c.x1 + 1e-6 && a.y0 >= c.y0 - 1e-6 && a.y1 <= c.y1 + 1e-6, "{what}: axes {i} leave their cell");
        assert!(a.x0 >= 0.0 && a.x1 <= width + 1e-6 && a.y0 >= 0.0 && a.y1 <= height + 1e-6, "{what}: axes {i} leave the page");
        assert!(a.width() > 5.0 && a.height() > 5.0, "{what}: axes {i} collapsed");
        for j in 0..l.len() {
            let (Some(p), Some(q)) = (place(i), place(j)) else { continue };
            let b = l[j].axes;
            if p.1 == q.1 {
                assert!(near(a.x0, b.x0), "{what}: column {} left edges {} vs {}", p.1, a.x0, b.x0);
            }
            if p.3 == q.3 {
                assert!(near(a.x1, b.x1), "{what}: column {} right edges", p.3);
            }
            if p.0 == q.0 {
                assert!(near(a.y0, b.y0), "{what}: row {} tops {} vs {}", p.0, a.y0, b.y0);
            }
            if p.2 == q.2 {
                assert!(near(a.y1, b.y1), "{what}: row {} bottoms", p.2);
            }
            if i < j {
                let overlap = a.x0 < b.x1 - 1e-6 && b.x0 < a.x1 - 1e-6 && a.y0 < b.y1 - 1e-6 && b.y0 < a.y1 - 1e-6;
                assert!(!overlap, "{what}: axes {i} and {j} overlap");
            }
        }
    }
}

#[test]
fn twoByTwoFigureExportsWithAxesLinedUp() {
    let mut s = session("2x2");
    s.setLayout(2, 2, vec![], vec![]);
    assert_eq!(s.doc().panels.len(), 4);
    // Different decorations per panel: long tick labels, a title, an axis
    // label, a right-hand axis. The solver has to even them out.
    let mut d = s.doc().clone();
    let ys = ["v", "big", "small", "v"];
    for (p, y) in d.panels.iter_mut().zip(ys) {
        p.layers.retain(|l| !matches!(l, Layer::Series(_)));
        p.layers.push(series(y));
    }
    d.panels[1].axes.title = "A long title".into();
    d.panels[2].axes.yLabel = "Concentration (mol/L)".into();
    if let Layer::Series(s) = &mut d.panels[3].layers[0] {
        s.useRightAxis = true;
    }
    d.panels[3].layers.push(Layer::Series(SeriesLayer { xData: Some(("d.csv".into(), "t".into())), yData: Some(("d.csv".into(), "big".into())), ..SeriesLayer::default() }));
    s.commit(d, true, None);

    let l = layout(&mut s, 900.0, 700.0);
    assert_eq!(l.len(), 4);
    assertAligned(s.doc(), &l, 900.0, 700.0, "2×2");

    let svg = String::from_utf8(s.exportFigure(900.0, 700.0, false, ExportFormat::Svg, 100.0).unwrap()).unwrap();
    for label in ["(a)", "(b)", "(c)", "(d)"] {
        assert!(svg.contains(label), "{label} is drawn");
    }
    assert!(s.exportFigure(900.0, 700.0, false, ExportFormat::Png, 150.0).unwrap().starts_with(b"\x89PNG"));
    assert!(s.exportFigure(900.0, 700.0, false, ExportFormat::Pdf, 150.0).unwrap().starts_with(b"%PDF"));

    // One panel on its own fills the page and drops its label.
    let one = String::from_utf8(s.exportPanel(s.doc().panels[1].id, 900.0, 700.0, false, ExportFormat::Svg, 100.0).unwrap()).unwrap();
    assert!(one.contains("A long title") && !one.contains("(b)") && !one.contains("Concentration"));
}

/// A small deterministic generator, so failures reproduce.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as usize
    }
}

#[test]
fn randomGridsAlwaysLineUp() {
    let mut s = session("random");
    let mut rng = Lcg(7);
    let titles = ["", "T", "A much longer title for this panel"];
    let labels = ["", "y", "Signal intensity (arbitrary units)", "$\\mu$s"];
    let columns = ["v", "big", "small"];
    for trial in 0..60 {
        let (rows, cols) = (1 + rng.next(4), 1 + rng.next(4));
        s.setLayout(rows, cols, vec![], vec![]);
        let mut d = s.doc().clone();
        for p in &mut d.panels {
            p.layers = vec![series(columns[rng.next(3)])];
            p.axes.title = titles[rng.next(3)].into();
            p.axes.yLabel = labels[rng.next(4)].into();
            p.axes.yTickSize = (8 + rng.next(10)) as f64;
            p.axes.yLog = rng.next(4) == 0;
            if rng.next(3) == 0 {
                p.layers.push(Layer::Series(SeriesLayer { useRightAxis: true, ..match series("big") { Layer::Series(x) => x, _ => unreachable!() } }));
            }
        }
        if rng.next(3) == 0 {
            d.grid.colRatios = (0..cols).map(|_| 1.0 + rng.next(3) as f64).collect();
        }
        s.commit(d, true, None);
        let (w, h) = (500.0 + rng.next(800) as f64, 400.0 + rng.next(600) as f64);
        let l = layout(&mut s, w, h);
        assertAligned(s.doc(), &l, w, h, &format!("trial {trial}: {rows}×{cols} at {w}×{h}"));
    }
}

#[test]
fn spansAlignWithTheCellsTheyCover() {
    let mut s = session("spans");
    s.setLayout(2, 2, vec![], vec![]);
    // Make the top row one wide panel: drop (0,1) and stretch (0,0).
    let mut d = s.doc().clone();
    d.panels.retain(|p| !matches!(p.place, Placement::Cell(c) if c.row == 0 && c.col == 1));
    if let Placement::Cell(c) = &mut d.panels[0].place {
        c.colSpan = 2;
    }
    for p in &mut d.panels {
        p.layers = vec![series("big")];
    }
    d.panels[2].axes.yLabel = "A label that widens column two".into();
    s.commit(d, true, None);
    let l = layout(&mut s, 800.0, 600.0);
    assertAligned(s.doc(), &l, 800.0, 600.0, "spans");
    assert!((l[0].axes.x1 - l[2].axes.x1).abs() < 1e-6, "the wide panel ends where column two does");
}

#[test]
fn layoutOperationsKeepTheDocumentWhole() {
    let mut s = session("ops");
    let first = s.doc().panels[0].id;
    let firstLayers = s.doc().panels[0].layers.len();

    // New panels look like the first but take nothing about its data.
    let mut d = s.doc().clone();
    d.panels[0].axes.yLog = true;
    d.panels[0].axes.titleSize = 20.0;
    d.panels[0].axes.title = "Main".into();
    s.commit(d, true, None);

    // Growing keeps the first panel in (0, 0) with its layers.
    s.setLayout(2, 3, vec![2.0, 1.0], vec![]);
    let fresh = &s.doc().panels[1].axes;
    assert!(!fresh.yLog && fresh.title.is_empty() && fresh.titleSize == 20.0, "style yes, scales and labels no");
    let d = s.doc();
    assert_eq!(d.panels.len(), 6);
    assert_eq!(d.panels[0].id, first);
    assert_eq!(d.panels[0].layers.len(), firstLayers);
    assert!(d.panels[1..].iter().all(|p| p.layers.is_empty() && p.id > 0));
    assert_eq!(d.grid.rowRatios, [2.0, 1.0]);
    let ids: Vec<i64> = d.panels.iter().map(|p| p.id).collect();

    // New layers go to the active panel.
    s.setActivePanel(ids[4]);
    let added = s.addSeries().unwrap();
    assert_eq!(s.doc().locate(added).unwrap().0, 4);
    assert_eq!(s.snapshot().activePanel, ids[4]);

    // A layer can move to another panel.
    assert!(s.moveLayerToPanel(added, ids[1], Some(0)));
    assert_eq!(s.doc().panels[1].layers[0].id(), added);

    // Insets sit in their host and go with it.
    let inset = s.addInset(ids[1]).unwrap();
    assert!(matches!(s.doc().panel(inset).unwrap().place, Placement::Inset(i) if i.host == ids[1]));
    let l = layout(&mut s, 900.0, 600.0);
    let (host, small) = (l.iter().find(|p| p.id == ids[1]).unwrap().cell, l.iter().find(|p| p.id == inset).unwrap().cell);
    assert!(small.x0 > host.x0 && small.x1 <= host.x1 && small.y1 < host.y1);

    // Deleting the middle column's panels closes the column up.
    assert!(s.deletePanel(ids[1]));
    assert!(s.doc().panel(inset).is_none(), "its inset went too");
    assert!(s.deletePanel(ids[4]));
    assert_eq!((s.doc().grid.rows, s.doc().grid.cols), (2, 2));
    assert!(s.doc().panels.iter().all(|p| matches!(p.place, Placement::Cell(c) if c.col < 2)));

    // Duplicating fills a free cell or grows the grid.
    let copy = s.duplicatePanel(first, true).unwrap();
    let dup = s.doc().panel(copy).unwrap();
    assert_eq!(dup.layers.len(), firstLayers);
    assert!(dup.layers.iter().all(|l| s.doc().panels[0].layers.iter().all(|o| o.id() != l.id())), "copied layers get new ids");

    // Shrinking drops panels outside the grid, layers and all.
    s.setLayout(1, 1, vec![], vec![]);
    assert_eq!(s.doc().panels.len(), 1);
    assert!(!s.deletePanel(s.doc().panels[0].id), "the last panel stays");

    // Every step was one undo.
    for _ in 0..9 {
        assert!(s.undo());
    }
    assert_eq!(s.doc().panels.len(), 1);
    assert_eq!(s.doc().panels[0].layers.len(), firstLayers);
}

#[test]
fn emptyPanelsHintOnScreenOnly() {
    let mut s = session("hint");
    s.setLayout(1, 2, vec![], vec![]);
    let screen = s.render(800.0, 400.0, false).svg;
    assert!(screen.contains("Add a series to this panel"));
    let file = String::from_utf8(s.exportFigure(800.0, 400.0, false, ExportFormat::Svg, 100.0).unwrap()).unwrap();
    assert!(!file.contains("Add a series"));
}

#[test]
fn splittingInsertsNextToThePanel() {
    let mut s = session("split");
    s.setLayout(1, 2, vec![], vec![]);
    let (a, b) = (s.doc().panels[0].id, s.doc().panels[1].id);
    // Split (a) to the right: the new column sits between (a) and (b).
    let n = s.splitPanel(a, false).unwrap();
    let col = |s: &Session, id| match s.doc().panel(id).unwrap().place {
        Placement::Cell(c) => (c.row, c.col, c.rowSpan, c.colSpan),
        _ => panic!(),
    };
    assert_eq!(s.doc().grid.cols, 3);
    assert_eq!(col(&s, a), (0, 0, 1, 1));
    assert_eq!(col(&s, n), (0, 1, 1, 1));
    assert_eq!(col(&s, b), (0, 2, 1, 1));
    // Split (b) below: (a) and the new panel stretch over the new row.
    let m = s.splitPanel(b, true).unwrap();
    assert_eq!(s.doc().grid.rows, 2);
    assert_eq!(col(&s, m), (1, 2, 1, 1));
    assert_eq!(col(&s, a), (0, 0, 2, 1), "spans the new row");
    assert_eq!(s.doc().panels.len(), 4, "no stray panels");
    let l = layout(&mut s, 900.0, 600.0);
    assertAligned(s.doc(), &l, 900.0, 600.0, "after splits");
    assert!(s.undo() && s.undo());
    assert_eq!((s.doc().grid.rows, s.doc().grid.cols, s.doc().panels.len()), (1, 2, 2));
}

#[test]
fn cachedPanelsStillShowEveryChange() {
    let mut s = session("cache");
    s.setLayout(1, 2, vec![], vec![]);
    let mut d = s.doc().clone();
    d.panels[1].layers = vec![series("big")];
    s.commit(d, true, None);
    let svg = |s: &mut Session| s.render(900.0, 400.0, false).svg;
    let first = svg(&mut s);
    assert_eq!(svg(&mut s), first, "an unchanged figure renders the same");

    // A setting of one panel.
    let mut d = s.doc().clone();
    d.panels[1].axes.title = "Second panel".into();
    s.commit(d, true, None);
    assert!(svg(&mut s).contains("Second panel"));

    // The data under a panel.
    let label = s.tables().keys().next().unwrap().clone();
    s.addComputedColumn(&label, "big", "big * 1000", true).unwrap();
    let l = s.render(900.0, 400.0, false).layout.panels;
    assert!(l[1].y.max.max(l[1].y.min) > 1e6, "the redrawn panel uses the new values");

    // Pan/zoom of a panel.
    s.setView(s.doc().panels[1].id, alekhyamCore::session::ViewOverride { xLim: Some((1.0, 2.0)), ..Default::default() });
    assert_eq!(s.render(900.0, 400.0, false).layout.panels[1].x.min, 1.0);

    // Labels that depend on the other panels; undo brings the drawing back.
    let before = svg(&mut s);
    let mut d = s.doc().clone();
    d.panelLabels.style = "A".into();
    s.commit(d, true, None);
    let relabelled = svg(&mut s);
    assert!(relabelled.contains(">A<") && !before.contains(">A<"), "relabelled");
    assert!(s.undo());
    assert_eq!(svg(&mut s), before, "undo redraws exactly what was there");
}
