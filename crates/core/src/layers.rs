//! Restacking layers. A panel's layer list is its drawing order (first
//! drawn first, at the back), so moving a layer is moving it in the list.

use crate::model::Document;

/// Where a move lands relative to the rest of the panel's stack.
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

impl Document {
    /// Move one layer within its panel. Returns false when the layer is
    /// unknown or already in place.
    pub fn moveLayer(&mut self, id: i64, to: LayerMove) -> bool {
        let Some((pi, from)) = self.locate(id) else { return false };
        let layers = &mut self.panels[pi].layers;
        let last = layers.len() - 1;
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
        let layer = layers.remove(from);
        layers.insert(target, layer);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BandLayer, Layer, SeriesLayer};

    fn doc() -> Document {
        let mut d = Document::default();
        d.panels[0].layers = vec![
            Layer::Band(BandLayer { id: 1, ..Default::default() }),
            Layer::Series(SeriesLayer { id: 2, ..Default::default() }),
            Layer::Series(SeriesLayer { id: 3, ..Default::default() }),
        ];
        d
    }

    fn ids(d: &Document) -> Vec<i64> {
        d.panels[0].layers.iter().map(Layer::id).collect()
    }

    #[test]
    fn movesWithinTheList() {
        let mut d = doc();
        assert!(d.moveLayer(1, LayerMove::Front));
        assert_eq!(ids(&d), [2, 3, 1]);
        assert!(d.moveLayer(1, LayerMove::Backward));
        assert_eq!(ids(&d), [2, 1, 3]);
        assert!(d.moveLayer(3, LayerMove::Back));
        assert_eq!(ids(&d), [3, 2, 1]);
        assert!(d.moveLayer(3, LayerMove::To(9)), "past the end clamps to the front");
        assert_eq!(ids(&d), [2, 1, 3]);
        assert!(!d.moveLayer(3, LayerMove::Forward), "already at the front");
        assert!(!d.moveLayer(99, LayerMove::Back));
    }
}
