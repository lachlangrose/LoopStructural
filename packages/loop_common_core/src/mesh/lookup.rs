//! Element lookup table.

use super::Obb;

/// The lookup table of a mesh. The stub is empty until the lookup task.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(super) struct Lookup {
    pub(super) obb: Obb,
    pub(super) nc: [usize; 3],
    pub(super) inv_h: [f64; 3],
    pub(super) pad: f64,
    pub(super) starts: Vec<u32>,
    pub(super) items: Vec<u32>,
}

impl Lookup {
    /// Make an empty table. The real table replaces this stub.
    #[allow(dead_code)]
    pub(super) fn build(
        _nodes: &[[f64; 3]],
        _elements: &[u32],
        _width: usize,
        _neighbours: &[u32],
        _n_elements: usize,
    ) -> Lookup {
        Lookup {
            obb: Obb {
                origin: [0.0; 3],
                axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                extent: [0.0; 3],
            },
            nc: [1; 3],
            inv_h: [0.0; 3],
            pad: 0.0,
            starts: vec![0, 0],
            items: Vec::new(),
        }
    }
}
