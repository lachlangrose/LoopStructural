//! The frame of a mesh fault. This module reads no fault type.

use super::fault::column;
use crate::data::PreparedData;
use crate::error::ModelError;
use crate::instructions::support::mesh_job;
use crate::model::build::{MeshWeights, Orthogonal, Reference};
use crate::model::mesh_extra::MeshExtra;
use crate::recipe::SampleRule;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use std::sync::Arc;

/// The weight of the own corner in a Gauss point.
const GAUSS_OWN: f64 = 0.5854101966249685;
/// The weight of each other corner in a Gauss point.
const GAUSS_OTHER: f64 = 0.1381966011250105;

/// The orthogonality settings of the three frame coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FrameOrthogonality {
    /// The weight of coordinate 1 against coordinate 0.
    pub w1: f64,
    /// The weight of coordinate 2 against coordinate 0.
    pub w2: f64,
    /// The weight of coordinate 1 against coordinate 2.
    pub w3: f64,
    /// Use one element of each `step` elements.
    pub step: usize,
    /// The rule that samples the elements. `None` gives the element centre.
    pub sample_rule: Option<SampleRule>,
    /// The scale of the gradient.
    pub scale: f64,
}

/// The mesh job data of a fault frame.
#[derive(Debug, Clone)]
pub(crate) struct MeshFrame {
    /// The tetrahedral support of the frame.
    pub support: Arc<TetraSupport>,
    /// The parts of the mesh recipe that the support does not hold.
    pub extra: MeshExtra,
    /// The orthogonal rows of each of the three coordinates.
    pub orthogonal: [Vec<Orthogonal>; 3],
}

/// Return the pairs (reference coordinate, weight) of each frame coordinate.
/// Only the coordinates with data and a non-zero weight give a pair.
pub(crate) fn frame_pairs(has_data: [bool; 3], w: &FrameOrthogonality) -> [Vec<(usize, f64)>; 3] {
    let mut pairs: [Vec<(usize, f64)>; 3] = [vec![], vec![], vec![]];
    if has_data[2] && w.w2 != 0.0 {
        pairs[2].push((0, w.w2));
    }
    if has_data[1] && w.w1 != 0.0 {
        pairs[1].push((0, w.w1));
    }
    if has_data[1] && has_data[2] && w.w3 != 0.0 {
        pairs[1].push((2, w.w3));
    }
    pairs
}

/// Return the sample points of the elements (3 values each) and the factor of the
/// weight. The points are in the local frame of the support.
pub(crate) fn element_samples(
    support: &TetraSupport,
    step: usize,
    rule: Option<SampleRule>,
) -> (Vec<f64>, f64) {
    let nodes = support.nodes();
    let mut points = Vec::new();
    for e in (0..support.n_elements()).step_by(step) {
        // The first 4 nodes of an element are its corners.
        let corners: [[f64; 3]; 4] = std::array::from_fn(|k| nodes[support.element(e)[k] as usize]);
        match rule {
            None | Some(SampleRule::Centroid) => {
                points.extend((0..3).map(|d| corners.iter().map(|c| c[d]).sum::<f64>() / 4.0));
            }
            Some(SampleRule::Gauss4) => {
                for (i, corner) in corners.iter().enumerate() {
                    for d in 0..3 {
                        let own = GAUSS_OWN * corner[d];
                        let others: f64 = (0..4).filter(|&j| j != i).map(|j| corners[j][d]).sum();
                        points.push(own + GAUSS_OTHER * others);
                    }
                }
            }
        }
    }
    let factor = match rule {
        Some(SampleRule::Gauss4) => 0.5,
        _ => 1.0,
    };
    (points, factor)
}

/// Make the support and the orthogonal rows of a fault frame.
/// `reference` gives the field of each coordinate.
pub(crate) fn mesh_frame(
    grid: &StructuredGrid3D,
    order: Order,
    frame: Option<RigidTransform>,
    has_data: [bool; 3],
    settings: &FrameOrthogonality,
    reference: impl Fn(usize) -> Reference,
) -> Result<MeshFrame, ModelError> {
    let weights = MeshWeights {
        cgw: 0.0,
        cpw: 0.0,
        npw: 0.0,
        gpw: 0.0,
        tpw: 0.0,
        steepness: 0.0,
        quadrature_points: None,
    };
    let job = mesh_job(grid, order, frame, weights)?;
    let (points, factor) = element_samples(&job.support, settings.step, settings.sample_rule);
    let pairs = frame_pairs(has_data, settings);
    let orthogonal = pairs.map(|list| {
        list.into_iter()
            .map(|(r, w)| Orthogonal {
                reference: reference(r),
                points: points.clone(),
                weight: w * factor,
                scale: settings.scale,
            })
            .collect()
    });
    Ok(MeshFrame {
        support: job.support,
        extra: job.extra,
        orthogonal,
    })
}

/// Return the rows of the data that have the coordinate `c`.
pub(crate) fn coordinate_rows(data: &PreparedData, c: usize) -> PreparedData {
    let coord = column(data, "coord");
    let keep: Vec<usize> = (0..data.rows).filter(|&r| coord[r] == c as f64).collect();
    PreparedData {
        rows: keep.len(),
        columns: data
            .columns
            .iter()
            .map(|(name, v)| (*name, keep.iter().map(|&r| v[r]).collect()))
            .collect(),
    }
}

/// Return the cell centres of a grid, in the order x, y, z, with x fastest. Take each
/// `step`-th centre. The values are x y z for each point.
pub(crate) fn cell_centres(grid: &StructuredGrid3D, step: usize) -> Vec<f64> {
    let cells = grid.nsteps.map(|n| n.saturating_sub(1));
    let total: usize = cells.iter().product();
    let mut out = Vec::with_capacity(3 * total.div_ceil(step));
    for index in (0..total).step_by(step) {
        let ijk = [
            index % cells[0],
            index / cells[0] % cells[1],
            index / (cells[0] * cells[1]),
        ];
        out.extend((0..3).map(|k| grid.origin[k] + (ijk[k] as f64 + 0.5) * grid.step_vector[k]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tolerance of the value checks.
    const TOL: f64 = 1e-12;
    /// The weight of the own corner in a Gauss point.
    const GAUSS_OWN: f64 = 0.5854101966249685;
    /// The weight of each other corner in a Gauss point.
    const GAUSS_OTHER: f64 = 0.1381966011250105;
    /// The step-10 elements of a 40 element support.
    const STEP10: [usize; 4] = [0, 10, 20, 30];

    /// Return the frame settings with the weight `w1`, and `w2` 2, `w3` 3.
    fn settings(w1: f64) -> FrameOrthogonality {
        FrameOrthogonality {
            w1,
            w2: 2.0,
            w3: 3.0,
            step: 1,
            sample_rule: None,
            scale: 1.0,
        }
    }

    /// Return the support of a grid of 8 cells. It has 40 elements.
    fn support(order: Order) -> TetraSupport {
        let grid = StructuredGrid3D::new([0.0; 3], [3; 3], [1.0; 3]);
        TetraSupport::from_grid(&grid, order, None).unwrap()
    }

    /// Return the 4 corner coordinates of element `e`.
    fn corners(support: &TetraSupport, e: usize) -> [[f64; 3]; 4] {
        let nodes = support.nodes();
        let el = support.element(e);
        std::array::from_fn(|k| nodes[el[k] as usize])
    }

    /// Return the mean of the 4 corners.
    fn centre(c: [[f64; 3]; 4]) -> [f64; 3] {
        std::array::from_fn(|d| (c[0][d] + c[1][d] + c[2][d] + c[3][d]) / 4.0)
    }

    /// Return the 4 Gauss points of the corners, in corner order.
    fn gauss(c: [[f64; 3]; 4]) -> [[f64; 3]; 4] {
        std::array::from_fn(|i| {
            std::array::from_fn(|d| {
                (0..4)
                    .map(|j| {
                        let weight = if j == i { GAUSS_OWN } else { GAUSS_OTHER };
                        weight * c[j][d]
                    })
                    .sum()
            })
        })
    }

    /// Check that `actual` holds the 3 values of each point in `expected`.
    fn assert_points(actual: &[f64], expected: &[[f64; 3]]) {
        assert_eq!(actual.len(), 3 * expected.len());
        for (k, p) in expected.iter().enumerate() {
            for d in 0..3 {
                let value = actual[3 * k + d];
                assert!(
                    (value - p[d]).abs() < TOL,
                    "point {k}, axis {d}: {value} != {}",
                    p[d]
                );
            }
        }
    }

    #[test]
    fn frame_pairs_with_all_data_gives_three_pairs() {
        let pairs = frame_pairs([true, true, true], &settings(1.0));
        assert_eq!(pairs, [vec![], vec![(0, 1.0), (2, 3.0)], vec![(0, 2.0)]]);
    }

    #[test]
    fn frame_pairs_without_data_on_coordinate_2_drops_its_pair() {
        let pairs = frame_pairs([true, true, false], &settings(1.0));
        assert_eq!(pairs, [vec![], vec![(0, 1.0)], vec![]]);
    }

    #[test]
    fn frame_pairs_without_data_on_coordinate_1_drops_its_pairs() {
        let pairs = frame_pairs([true, false, true], &settings(1.0));
        assert_eq!(pairs, [vec![], vec![], vec![(0, 2.0)]]);
    }

    #[test]
    fn frame_pairs_with_zero_w1_drops_the_pair_with_coordinate_0() {
        let pairs = frame_pairs([true, true, true], &settings(0.0));
        assert_eq!(pairs, [vec![], vec![(2, 3.0)], vec![(0, 2.0)]]);
    }

    #[test]
    fn element_samples_centroid_gives_every_element() {
        for order in [Order::P1, Order::P2] {
            let s = support(order);
            assert_eq!(s.n_elements(), 40);
            let expected: Vec<[f64; 3]> = (0..40).map(|e| centre(corners(&s, e))).collect();
            for rule in [None, Some(SampleRule::Centroid)] {
                let (points, factor) = element_samples(&s, 1, rule);
                assert_points(&points, &expected);
                assert_eq!(factor, 1.0);
            }
        }
    }

    #[test]
    fn element_samples_centroid_steps_over_elements() {
        for order in [Order::P1, Order::P2] {
            let s = support(order);
            let expected: Vec<[f64; 3]> = STEP10.iter().map(|&e| centre(corners(&s, e))).collect();
            for rule in [None, Some(SampleRule::Centroid)] {
                let (points, factor) = element_samples(&s, 10, rule);
                assert_points(&points, &expected);
                assert_eq!(factor, 1.0);
            }
        }
    }

    #[test]
    fn element_samples_gauss4_gives_four_points_per_element() {
        for order in [Order::P1, Order::P2] {
            let s = support(order);
            let expected: Vec<[f64; 3]> =
                STEP10.iter().flat_map(|&e| gauss(corners(&s, e))).collect();
            assert_eq!(expected.len(), 16);
            let (points, factor) = element_samples(&s, 10, Some(SampleRule::Gauss4));
            assert_points(&points, &expected);
            assert_eq!(factor, 0.5);
        }
    }
}
