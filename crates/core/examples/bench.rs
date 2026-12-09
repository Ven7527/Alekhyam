//! Edit-to-figure time: commit a small edit to one panel and redraw the
//! whole figure for the window, as dragging a slider does.
//!
//!     cargo run --release -p alekhyam-core --example bench
//!
//! Prints a Markdown table (milliseconds per edit, median of 15) for 1, 4
//! and 9 panels with one line series of 1k, 100k and 500k points each.
//! The results are kept in `crates/core/BENCH.md`.
#![allow(non_snake_case)]

use std::time::Instant;

use alekhyamCore::model::{Layer, SeriesLayer};
use alekhyamCore::plot::FontBook;
use alekhyamCore::session::Session;

fn dataFile(points: usize) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("alekhyam-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("bench-{points}.csv"));
    let mut csv = String::from("t");
    for k in 0..9 {
        csv += &format!(",y{k}");
    }
    csv.push('\n');
    for i in 0..points {
        let t = i as f64 / points as f64 * 100.0;
        csv += &format!("{t}");
        for k in 0..9 {
            csv += &format!(",{}", (t * (1.0 + k as f64 * 0.3)).sin() + 0.01 * ((i * 7919 + k) % 100) as f64);
        }
        csv.push('\n');
    }
    std::fs::write(&path, csv).unwrap();
    path
}

fn session(points: usize, panels: usize) -> Session {
    let mut s = Session::new(FontBook::bundled());
    s.openFiles(&[dataFile(points)]);
    let side = (panels as f64).sqrt().ceil() as usize;
    s.setLayout(side, side, vec![], vec![]);
    let label = s.tables().keys().next().unwrap().clone();
    let mut d = s.doc().clone();
    d.panels.truncate(panels);
    for (k, p) in d.panels.iter_mut().enumerate() {
        p.layers = vec![Layer::Series(SeriesLayer {
            xData: Some((label.clone(), "t".into())),
            yData: Some((label.clone(), format!("y{k}"))),
            ..SeriesLayer::default()
        })];
    }
    s.commit(d, true, None);
    s
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let (w, h) = (1200.0, 900.0);
    println!("| Panels | Points per panel | First draw (ms) | Edit + redraw (ms) |");
    println!("|---:|---:|---:|---:|");
    for points in [1_000, 100_000, 500_000] {
        for panels in [1, 4, 9] {
            let mut s = session(points, panels);
            let t0 = Instant::now();
            s.render(w, h, false);
            let first = t0.elapsed().as_secs_f64() * 1e3;
            let mut times = Vec::new();
            for i in 0..15 {
                let mut d = s.doc().clone();
                // What a slider drag does: one setting of one panel.
                d.panels[0].axes.titleSize = 12.0 + (i % 4) as f64;
                let t = Instant::now();
                s.commit(d, true, Some("bench"));
                s.render(w, h, false);
                times.push(t.elapsed().as_secs_f64() * 1e3);
            }
            println!("| {panels} | {points} | {first:.1} | {:.1} |", median(times));
        }
    }
}
