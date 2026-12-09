//! Every drawable row as one stack, back to front.
//!
//! The renderer draws each kind in a fixed sequence (bands, lines, series,
//! fit curves, text, metric labels, shapes) and then sorts the lot by
//! `zorder`, keeping that sequence for ties. `layerOrder` reproduces the
//! same ordering, so the Layers list in the window always matches what is
//! on the page. Moving a layer only rewrites `zorder` values; the rows stay
//! where they are in the document (series order still drives the legend
//! and automatic colours).

use serde::Serialize;

use crate::model::Document;

/// The row kinds that take part in stacking, in the renderer's sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LayerKind {
    Fill,
    RefLine,
    Series,
    Fit,
    Annotation,
    Comparison,
    Shape,
}

impl LayerKind {
    /// The window's name for the kind (its selection kind).
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "fill" => Self::Fill,
            "refLine" => Self::RefLine,
            "series" => Self::Series,
            "fit" => Self::Fit,
            "annotation" => Self::Annotation,
            "comparison" => Self::Comparison,
            "shape" => Self::Shape,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct LayerRef {
    pub kind: LayerKind,
    pub id: i64,
}

/// Where a move lands relative to the rest of the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerMove {
    Front,
    Back,
    Forward,
    Backward,
    /// Final position, counted from the back (0 = drawn first).
    To(usize),
}

impl LayerMove {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "front" => Self::Front,
            "back" => Self::Back,
            "forward" => Self::Forward,
            "backward" => Self::Backward,
            _ => return None,
        })
    }
}

/// Gap used to separate layers that share a `zorder` when one has to move
/// between them. Small enough not to cross the fixed decorations (grid at
/// 1.5, axes frame at 2.5, legend at 5) in any realistic stack.
const NUDGE: f64 = 0.01;

impl Document {
    /// Every stackable row, back to front, exactly as the renderer draws them.
    pub fn layerOrder(&self) -> Vec<LayerRef> {
        let mut rows: Vec<(f64, LayerRef)> = Vec::new();
        let mut add = |kind, id, z: f64| rows.push((z, LayerRef { kind, id }));
        self.fills.iter().for_each(|e| add(LayerKind::Fill, e.id, e.zorder));
        self.refLines.iter().for_each(|e| add(LayerKind::RefLine, e.id, e.zorder));
        self.series.iter().for_each(|e| add(LayerKind::Series, e.id, e.zorder));
        self.fits.iter().for_each(|e| add(LayerKind::Fit, e.id, e.zorder));
        self.annotations.iter().for_each(|e| add(LayerKind::Annotation, e.id, e.zorder));
        self.comparisons.iter().for_each(|e| add(LayerKind::Comparison, e.id, e.zorder));
        self.shapes.iter().for_each(|e| add(LayerKind::Shape, e.id, e.zorder));
        // Stable, like the renderer's sort, so ties keep the sequence above.
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.into_iter().map(|(_, r)| r).collect()
    }

    pub fn zorderOf(&self, layer: LayerRef) -> Option<f64> {
        let id = layer.id;
        match layer.kind {
            LayerKind::Fill => self.fills.iter().find(|e| e.id == id).map(|e| e.zorder),
            LayerKind::RefLine => self.refLines.iter().find(|e| e.id == id).map(|e| e.zorder),
            LayerKind::Series => self.series.iter().find(|e| e.id == id).map(|e| e.zorder),
            LayerKind::Fit => self.fits.iter().find(|e| e.id == id).map(|e| e.zorder),
            LayerKind::Annotation => self.annotations.iter().find(|e| e.id == id).map(|e| e.zorder),
            LayerKind::Comparison => self.comparisons.iter().find(|e| e.id == id).map(|e| e.zorder),
            LayerKind::Shape => self.shapes.iter().find(|e| e.id == id).map(|e| e.zorder),
        }
    }

    fn zorderMut(&mut self, layer: LayerRef) -> Option<&mut f64> {
        let id = layer.id;
        match layer.kind {
            LayerKind::Fill => self.fills.iter_mut().find(|e| e.id == id).map(|e| &mut e.zorder),
            LayerKind::RefLine => self.refLines.iter_mut().find(|e| e.id == id).map(|e| &mut e.zorder),
            LayerKind::Series => self.series.iter_mut().find(|e| e.id == id).map(|e| &mut e.zorder),
            LayerKind::Fit => self.fits.iter_mut().find(|e| e.id == id).map(|e| &mut e.zorder),
            LayerKind::Annotation => self.annotations.iter_mut().find(|e| e.id == id).map(|e| &mut e.zorder),
            LayerKind::Comparison => self.comparisons.iter_mut().find(|e| e.id == id).map(|e| &mut e.zorder),
            LayerKind::Shape => self.shapes.iter_mut().find(|e| e.id == id).map(|e| &mut e.zorder),
        }
    }

    /// Restack one layer by rewriting `zorder`s. Only the moved layer changes,
    /// unless it lands between layers that share a value; then the ones in
    /// front of it are nudged up just enough to keep the order exact.
    /// Returns false when the layer is unknown or already in place.
    pub fn moveLayer(&mut self, layer: LayerRef, to: LayerMove) -> bool {
        let mut order = self.layerOrder();
        let Some(from) = order.iter().position(|r| *r == layer) else { return false };
        let last = order.len() - 1;
        let target = match to {
            LayerMove::Front => last,
            LayerMove::Back => 0,
            LayerMove::Forward => (from + 1).min(last),
            LayerMove::Backward => from.saturating_sub(1),
            LayerMove::To(i) => i.min(last),
        };
        if target == from {
            return false;
        }
        order.remove(from);
        order.insert(target, layer);
        let z = |d: &Document, i: usize| d.zorderOf(order[i]).unwrap_or(0.0);
        let below = (target > 0).then(|| z(self, target - 1));
        let above = (target < last).then(|| z(self, target + 1));
        let new = match (below, above) {
            (Some(b), Some(a)) => {
                if b < a {
                    (b + a) / 2.0
                } else {
                    b + NUDGE
                }
            }
            (Some(b), None) => b.floor() + 1.0,
            (None, Some(a)) => a.ceil() - 1.0,
            (None, None) => return false,
        };
        if let Some(zm) = self.zorderMut(layer) {
            *zm = new;
        }
        // Keep everything in front strictly above, in its current order.
        let mut prev = new;
        for i in target + 1..order.len() {
            let current = z(self, i);
            if current > prev {
                break;
            }
            prev += NUDGE;
            if let Some(zm) = self.zorderMut(order[i]) {
                *zm = prev;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{FillEntry, FitEntry, SeriesEntry, ShapeEntry};

    fn doc() -> Document {
        Document {
            fills: vec![FillEntry { id: 1, ..Default::default() }],
            series: vec![SeriesEntry { id: 2, ..Default::default() }, SeriesEntry { id: 3, ..Default::default() }],
            fits: vec![FitEntry { id: 4, ..Default::default() }],
            shapes: vec![ShapeEntry { id: 5, ..Default::default() }],
            ..Default::default()
        }
    }

    fn ids(d: &Document) -> Vec<i64> {
        d.layerOrder().iter().map(|r| r.id).collect()
    }

    fn series(id: i64) -> LayerRef {
        LayerRef { kind: LayerKind::Series, id }
    }

    #[test]
    fn defaultsStackLikeTheRenderer() {
        // Bands at 1, series and fits at 3 in sequence, shapes at 5.
        assert_eq!(ids(&doc()), [1, 2, 3, 4, 5]);
    }

    #[test]
    fn movesBetweenEqualNeighboursNudgeOnlyWhatIsInFront() {
        let mut d = doc();
        // Series 3 behind series 2, both at zorder 3.
        assert!(d.moveLayer(series(3), LayerMove::Backward));
        assert_eq!(ids(&d), [1, 3, 2, 4, 5]);
        assert_eq!(d.fills[0].zorder, 1.0, "layers behind are untouched");
        assert_eq!(d.shapes[0].zorder, 5.0, "layers well in front are untouched");
        assert_eq!(d.series[0].id, 2, "document order (legend, colours) is kept");
    }

    #[test]
    fn frontBackAndDirectPositions() {
        let mut d = doc();
        assert!(d.moveLayer(LayerRef { kind: LayerKind::Fill, id: 1 }, LayerMove::Front));
        assert_eq!(ids(&d), [2, 3, 4, 5, 1]);
        assert!(d.moveLayer(LayerRef { kind: LayerKind::Shape, id: 5 }, LayerMove::Back));
        assert_eq!(ids(&d), [5, 2, 3, 4, 1]);
        assert!(d.moveLayer(series(2), LayerMove::To(3)));
        assert_eq!(ids(&d), [5, 3, 4, 2, 1]);
        assert!(!d.moveLayer(series(2), LayerMove::To(3)), "already there");
        assert!(!d.moveLayer(series(99), LayerMove::Front), "unknown layer");
        assert!(d.moveLayer(series(3), LayerMove::To(100)), "past the end clamps to the front");
        assert_eq!(ids(&d), [5, 4, 2, 1, 3]);
    }

    #[test]
    fn everyPositionIsReachable() {
        for target in 0..5 {
            for who in [1, 2, 3, 4, 5] {
                let mut d = doc();
                let layer = d.layerOrder().into_iter().find(|r| r.id == who).unwrap();
                d.moveLayer(layer, LayerMove::To(target));
                assert_eq!(ids(&d).iter().position(|&i| i == who), Some(target), "move {who} to {target}");
            }
        }
    }

    #[test]
    fn aSingleLayerCannotMove() {
        let mut d = Document { series: vec![SeriesEntry { id: 1, ..Default::default() }], ..Default::default() };
        assert!(!d.moveLayer(series(1), LayerMove::Front));
    }
}
