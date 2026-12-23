//! Fields on grids and on tetrahedral meshes.

use crate::fault::GridField;
use crate::mesh::search::Search;
use loop_common_core::mesh::TetraSupport;
use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

/// Evaluation of a scalar field at local points.
pub trait FieldEval {
    /// Return the value at `p`. NaN outside the support.
    fn value(&self, p: [f64; 3]) -> f64;
    /// Return the gradient at `p`. NaN outside the support.
    fn gradient(&self, p: [f64; 3]) -> [f64; 3];
}

impl FieldEval for GridField {
    fn value(&self, p: [f64; 3]) -> f64 {
        GridField::value(self, p)
    }
    fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        GridField::gradient(self, p)
    }
}

/// A field with one value at each node of a tetrahedral mesh.
#[derive(Debug, Clone)]
pub struct TetraField {
    pub support: Arc<TetraSupport>,
    /// The Python element search of the mesh.
    pub search: Arc<Search>,
    pub values: Vec<f64>,
    /// The result of `node_gradients`, made on its first use.
    node_gradients: OnceLock<Vec<[f64; 3]>>,
}

impl TetraField {
    /// Make a field from the node values.
    pub fn new(support: Arc<TetraSupport>, search: Arc<Search>, values: Vec<f64>) -> Self {
        Self {
            support,
            search,
            values,
            node_gradients: OnceLock::new(),
        }
    }

    /// Return the gradient of a P1 field at each node, local frame: the mean of the gradients
    /// of the elements of the node, weighted by volume. Interpolated in the elements, it is
    /// continuous. The gradient of the field itself jumps at the element faces.
    pub fn node_gradients(&self) -> &[[f64; 3]] {
        self.node_gradients.get_or_init(|| {
            let mesh = &*self.support;
            let mut sums = vec![([0.0; 3], 0.0); mesh.n_nodes()];
            for e in 0..mesh.n_elements() {
                let (nodes, bg, volume) = (mesh.element(e), mesh.bary_gradients(e), mesh.volume(e));
                let g: [f64; 3] = std::array::from_fn(|a| {
                    (0..4)
                        .map(|k| bg[k][a] * self.values[nodes[k] as usize])
                        .sum()
                });
                for &n in &nodes[..4] {
                    let (sum, total) = &mut sums[n as usize];
                    for a in 0..3 {
                        sum[a] += volume * g[a];
                    }
                    *total += volume;
                }
            }
            sums.iter().map(|(g, v)| g.map(|x| x / v)).collect()
        })
    }

    /// Return the element of a world point and its barycentric coordinates.
    fn locate(&self, p: [f64; 3]) -> Option<(usize, [f64; 4])> {
        // World to local frame: R (p - origin), the rule of `GridField`.
        let q = match self.support.frame() {
            Some(f) => f.to_local(p),
            None => p,
        };
        self.search
            .locate(&self.support, q)
            .map(|l| (l.element, l.bary))
    }
}

impl FieldEval for TetraField {
    fn value(&self, p: [f64; 3]) -> f64 {
        let Some((e, b)) = self.locate(p) else {
            return f64::NAN;
        };
        let w = self.support.shape(b);
        let nodes = self.support.element(e);
        nodes
            .iter()
            .zip(w)
            .map(|(&n, w)| w * self.values[n as usize])
            .sum()
    }
    fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        let Some((e, b)) = self.locate(p) else {
            return [f64::NAN; 3];
        };
        let d = self.support.shape_gradients(e, b);
        let nodes = self.support.element(e);
        let g: [f64; 3] = std::array::from_fn(|c| {
            nodes
                .iter()
                .zip(&d)
                .map(|(&n, d)| d[c] * self.values[n as usize])
                .sum()
        });
        // Rotate the gradient from the local frame to the world frame (transpose of R).
        match self.support.frame() {
            Some(f) => f.vector_to_world(g),
            None => g,
        }
    }
}

/// A field on a structured grid or on a tetrahedral mesh.
#[derive(Debug, Clone)]
pub enum SupportField {
    Grid(GridField),
    Tetra(TetraField),
}

impl From<GridField> for SupportField {
    fn from(f: GridField) -> Self {
        Self::Grid(f)
    }
}

impl SupportField {
    /// Return the value at `p`. Outside the support, return the value at the nearest
    /// point of the box of the support nodes, shrunk by 1e-9 of its largest side.
    /// Return NaN for NaN input.
    pub fn value_extended(&self, p: [f64; 3]) -> f64 {
        let v = FieldEval::value(self, p);
        if !v.is_nan() {
            return v;
        }
        let (lo, hi, frame) = match self {
            Self::Grid(f) => {
                let g = &f.grid;
                let a: [f64; 3] = std::array::from_fn(|i| g.origin[i]);
                let b: [f64; 3] = std::array::from_fn(|i| {
                    g.origin[i] + (g.nsteps[i] as f64 - 1.0) * g.step_vector[i]
                });
                (
                    std::array::from_fn(|i| a[i].min(b[i])),
                    std::array::from_fn(|i| a[i].max(b[i])),
                    f.frame,
                )
            }
            Self::Tetra(f) => {
                let mut lo = [f64::INFINITY; 3];
                let mut hi = [f64::NEG_INFINITY; 3];
                for n in f.support.nodes() {
                    for i in 0..3 {
                        lo[i] = lo[i].min(n[i]);
                        hi[i] = hi[i].max(n[i]);
                    }
                }
                (lo, hi, f.support.frame().copied())
            }
        };
        let side = (0..3).map(|i| hi[i] - lo[i]).fold(0.0, f64::max);
        let shrink = 1e-9 * side;
        let q = frame.map_or(p, |f| f.to_local(p));
        let c: [f64; 3] = std::array::from_fn(|i| q[i].clamp(lo[i] + shrink, hi[i] - shrink));
        let w = frame.map_or(c, |f| f.to_world(c));
        FieldEval::value(self, w)
    }

    /// Return the values at all nodes of the support. A P2 mesh has its edge nodes too.
    pub fn node_values(&self) -> Cow<'_, [f64]> {
        match self {
            Self::Grid(f) => f.data.as_f64(),
            Self::Tetra(f) => Cow::Borrowed(&f.values),
        }
    }
}

impl FieldEval for SupportField {
    fn value(&self, p: [f64; 3]) -> f64 {
        match self {
            Self::Grid(f) => FieldEval::value(f, p),
            Self::Tetra(f) => f.value(p),
        }
    }
    fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Grid(f) => FieldEval::gradient(f, p),
            Self::Tetra(f) => f.gradient(p),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loop_common_core::grid::StructuredGrid3D;
    use loop_common_core::transform::RigidTransform;

    /// A grid field with the value x + 10 y at each node. The grid has the spacing 1.
    fn grid_field(frame: Option<RigidTransform>) -> SupportField {
        let grid = StructuredGrid3D::new([0.0; 3], [3, 3, 3], [1.0; 3]);
        let mut values = vec![0.0; grid.n_nodes()];
        for (m, v) in values.iter_mut().enumerate() {
            let (i, j, _) = grid.node_ijk(m);
            *v = i as f64 + 10.0 * j as f64;
        }
        SupportField::Grid(GridField {
            grid,
            frame,
            data: values.into(),
        })
    }

    #[test]
    fn value_extended_is_the_value_inside_the_support() {
        let f = grid_field(None);
        assert_eq!(f.value_extended([0.5, 1.0, 1.0]), 10.5);
    }

    #[test]
    fn value_extended_clamps_outside_the_support() {
        let f = grid_field(None);
        // x is clamped to 2 and y to 0. The shrink is 2e-9.
        let v = f.value_extended([5.0, -3.0, 1.0]);
        assert!((v - 2.0).abs() < 1e-7, "{v}");
        assert!(f.value_extended([f64::NAN, 0.0, 0.0]).is_nan());
    }

    #[test]
    fn value_extended_clamps_in_the_local_frame() {
        let t = RigidTransform::new(
            [10.0, 0.0, 0.0],
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        )
        .unwrap();
        let f = grid_field(Some(t));
        // The world point (20, 1, 1) is the local point (10, 1, 1) or (-10, 1, 1).
        // Both are outside the grid. The clamped value is a finite number.
        assert!(f.value_extended([20.0, 1.0, 1.0]).is_finite());
        assert!(f.value_extended([-20.0, 1.0, 1.0]).is_finite());
    }

    #[test]
    fn node_values_returns_all_node_values() {
        let f = grid_field(None);
        assert_eq!(f.node_values().len(), 27);
        assert_eq!(f.node_values()[1], 1.0);
    }
}
