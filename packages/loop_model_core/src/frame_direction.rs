//! The unit directions of a frame and the build of a distance coordinate (spec 035).

use crate::mesh::field::SupportField;
use crate::model::ModelSnapshot;
use crate::model::build::{Job, Reference};
use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::support_constraint::SupportConstraint;
use loop_common_core::transform::RigidTransform;
use std::sync::Arc;

/// An axis (world vector, unit) and a pitch in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameHeading {
    /// The axis, a unit world vector.
    pub axis: [f64; 3],
    /// The pitch in radians.
    pub pitch: f64,
}

/// Gives the unit directions of a frame from the gradient of coordinate 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameDirection {
    /// The axis and the pitch.
    pub heading: FrameHeading,
    /// Below this gradient length there is no direction (0.1 of the median).
    pub min_gradient: f64,
}

/// The part of the median gradient length that gives `min_gradient`.
pub const MIN_GRADIENT: f64 = 0.1;
/// Below this sine of the angle between the axis and `n0` there is no direction.
pub const MIN_SINE: f64 = 0.05;

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `a / |a|`. NaN for a zero vector.
fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = dot(a, a).sqrt();
    a.map(|x| x / n)
}

/// `a` without its part along the unit vector `n`.
fn reject(a: [f64; 3], n: [f64; 3]) -> [f64; 3] {
    let d = dot(a, n);
    std::array::from_fn(|i| a[i] - d * n[i])
}

impl FrameDirection {
    /// Take the median gradient length of `f0` at the cell centres or the element centroids.
    pub fn new(heading: FrameHeading, f0: &SupportField) -> Self {
        // The length does not change with a rotation of the axes.
        let mut lengths: Vec<f64> = match f0 {
            SupportField::Grid(f) => {
                let g = &f.grid;
                let [nx, ny, nz] = g.nsteps.map(|n| n.saturating_sub(1));
                (0..nx * ny * nz)
                    .map(|c| {
                        let ijk = [c % nx, c / nx % ny, c / (nx * ny)];
                        let q = std::array::from_fn(|a| {
                            g.origin[a] + (ijk[a] as f64 + 0.5) * g.step_vector[a]
                        });
                        let p = f.frame.map_or(q, |t| t.to_world(q));
                        let v = f.gradient(p);
                        dot(v, v).sqrt()
                    })
                    .collect()
            }
            SupportField::Tetra(f) => (0..f.support.n_elements())
                .map(|e| {
                    let d = f.support.shape_gradients(e, [0.25; 4]);
                    let nodes = f.support.element(e);
                    let v: [f64; 3] = std::array::from_fn(|a| {
                        nodes
                            .iter()
                            .zip(&d)
                            .map(|(&n, d)| d[a] * f.values[n as usize])
                            .sum()
                    });
                    dot(v, v).sqrt()
                })
                .collect(),
        };
        lengths.retain(|x| x.is_finite());
        lengths.sort_by(f64::total_cmp);
        let n = lengths.len();
        // No finite gradient: there is no direction at all.
        let median = if n == 0 {
            f64::INFINITY
        } else {
            0.5 * (lengths[(n - 1) / 2] + lengths[n / 2])
        };
        Self {
            heading,
            min_gradient: MIN_GRADIENT * median,
        }
    }

    /// `n0`, `t1` or `t2` (coordinate 0, 1, 2) for the gradient `g0`. NaN if not defined.
    pub fn direction(&self, coordinate: usize, g0: [f64; 3]) -> [f64; 3] {
        let length = dot(g0, g0).sqrt();
        if length.is_nan() || length < self.min_gradient {
            return [f64::NAN; 3];
        }
        let n0 = unit(g0);
        if coordinate == 0 {
            return n0;
        }
        let s = reject(self.heading.axis, n0);
        if dot(s, s).sqrt() < MIN_SINE {
            return [f64::NAN; 3];
        }
        let s = unit(s);
        let (sin, cos) = self.heading.pitch.sin_cos();
        let c = cross(s, n0);
        let t1 = std::array::from_fn(|i| cos * c[i] + sin * s[i]);
        // Remove the rounding error along `n0` again (SC-003).
        let t1 = unit(reject(t1, n0));
        if coordinate == 1 { t1 } else { cross(n0, t1) }
    }

    /// The same direction for gradients in the local frame of `frame`.
    pub fn in_frame(&self, frame: Option<&RigidTransform>) -> Self {
        let mut out = *self;
        if let Some(f) = frame {
            out.heading.axis = f.vector_to_local(out.heading.axis);
        }
        out
    }
}

/// How to solve coordinate 1 or 2 of a frame as a distance.
#[derive(Debug, Clone)]
pub struct Distance {
    /// Coordinate 0 of the same frame.
    pub reference: Reference,
    /// The coordinate to solve: 1 or 2.
    pub coordinate: usize,
    /// The axis and the pitch of the frame.
    pub heading: FrameHeading,
    /// `t · ∇(stored value)`: `1 / L` for a fault, 1 for a fold (OP1).
    pub rate: f64,
    /// The box and the cells for the start points and the frame check, local frame.
    pub grid: StructuredGrid3D,
    /// World coordinates, not restored.
    pub start_point: [f64; 3],
    /// The normal of the start surface. `None`: `t2` at the start point.
    pub start_normal: Option<[f64; 3]>,
    /// The weight of the value-0 rows at the start points.
    pub start_weight: f64,
    /// True: remove the median offset of the value rows (OP3).
    pub fit_offset: bool,
}

/// `rate · t` at world points of the frame space.
pub struct FrameVectors {
    /// The field of coordinate 0.
    pub f0: Arc<SupportField>,
    /// The directions of the frame.
    pub direction: FrameDirection,
    /// The coordinate of the direction.
    pub coordinate: usize,
    /// The length of each vector.
    pub rate: f64,
}

impl VectorEvaluator for FrameVectors {
    /// `direction(∇f0(p)) · rate`; NaN if not defined.
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        let _ = points;
        unimplemented!("spec 035")
    }
}

/// Points on a plane inside the box of `grid`, local frame, at the smallest cell size.
pub fn start_points(grid: &StructuredGrid3D, point: [f64; 3], normal: [f64; 3]) -> Vec<f64> {
    let _ = (grid, point, normal);
    unimplemented!("spec 035")
}

/// The prepared rows of one distance job.
pub struct DistanceRows {
    /// The directions of the frame, with the restored heading.
    pub direction: FrameDirection,
    /// The start points, 3n values.
    pub start: Vec<f64>,
    /// The restored start point.
    pub start_point: [f64; 3],
    /// The restored normal of the start surface.
    pub start_normal: [f64; 3],
    /// The gradient norm constraint of the distance.
    pub constraint: SupportConstraint,
}

/// Prepare the rows of the distance job `d` of `job`.
pub fn distance_rows(
    work: &ModelSnapshot,
    job: &Job,
    d: &Distance,
    f0: &SupportField,
    threads: usize,
) -> Result<DistanceRows, String> {
    let _ = (work, job, d, f0, threads);
    unimplemented!("spec 035")
}

#[cfg(test)]
mod tests {
    use super::*;
    use loop_common_core::grid_field::GridField;

    fn frame_direction(axis: [f64; 3], pitch: f64) -> FrameDirection {
        FrameDirection {
            heading: FrameHeading {
                axis: unit(axis),
                pitch,
            },
            min_gradient: 0.1,
        }
    }

    fn close(a: [f64; 3], b: [f64; 3]) {
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-14), "{a:?} {b:?}");
    }

    #[test]
    fn pitch_90_is_the_projected_axis_and_pitch_0_is_the_cross_product() {
        let axis = unit([1.0, 2.0, 3.0]);
        let g = [0.0, 0.0, 2.0];
        let s = unit([axis[0], axis[1], 0.0]);
        let d = frame_direction(axis, std::f64::consts::FRAC_PI_2);
        close(d.direction(0, g), [0.0, 0.0, 1.0]);
        close(d.direction(1, g), s);
        // s × n0 for n0 = z.
        close(
            frame_direction(axis, 0.0).direction(1, g),
            [s[1], -s[0], 0.0],
        );
    }

    #[test]
    fn directions_are_orthogonal() {
        let mut state = 20261223_u64;
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        let d = frame_direction([1.0, 2.0, 3.0], 0.7);
        let mut n = 0;
        while n < 1000 {
            let g = [next(), next(), next()];
            let t1 = d.direction(1, g);
            if t1[0].is_nan() {
                continue;
            }
            n += 1;
            let (n0, t2) = (d.direction(0, g), d.direction(2, g));
            for (a, b) in [(t1, n0), (t2, n0), (t1, t2)] {
                assert!(dot(a, b).abs() < 1e-14, "{g:?}");
            }
        }
    }

    #[test]
    fn the_gates_give_nan() {
        let d = frame_direction([1.0, 0.0, 0.0], 0.3);
        for c in 0..3 {
            // A short gradient.
            assert!(d.direction(c, [0.0, 0.0, 0.05]).iter().all(|x| x.is_nan()));
            assert!(d.direction(c, [f64::NAN; 3]).iter().all(|x| x.is_nan()));
        }
        // The axis is near n0: only coordinate 0 has a direction.
        let g = [1.0, 0.0, 0.04];
        assert!(d.direction(1, g).iter().all(|x| x.is_nan()));
        assert!(d.direction(2, g).iter().all(|x| x.is_nan()));
        close(d.direction(0, g), unit(g));
    }

    #[test]
    fn in_frame_agrees_with_the_turned_result() {
        let (s, c) = 0.4_f64.sin_cos();
        let f = RigidTransform::new(
            [5.0, 0.0, 0.0],
            [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]],
        )
        .unwrap();
        let d = frame_direction([1.0, 2.0, 3.0], 0.7);
        let local = d.in_frame(Some(&f));
        let g = [0.3, -0.2, 1.0];
        for i in 0..3 {
            close(
                local.direction(i, f.vector_to_local(g)),
                f.vector_to_local(d.direction(i, g)),
            );
        }
        assert_eq!(d.in_frame(None), d);
    }

    #[test]
    fn new_takes_the_median_gradient_length() {
        // x² gives the lengths 1, 3 and 5 in the 3 cells along x.
        let grid = StructuredGrid3D::new([0.0; 3], [4, 2, 2], [1.0; 3]);
        let values: Vec<f64> = (0..grid.n_nodes())
            .map(|m| (grid.node_ijk(m).0 as f64).powi(2))
            .collect();
        let f0 = SupportField::Grid(GridField::new(grid, values));
        let heading = frame_direction([1.0, 0.0, 0.0], 0.0).heading;
        let d = FrameDirection::new(heading, &f0);
        assert!((d.min_gradient - 0.3).abs() < 1e-14, "{}", d.min_gradient);
    }
}
