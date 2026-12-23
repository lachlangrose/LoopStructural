//! The unit directions of a frame and the build of a distance coordinate (spec 035).

use crate::mesh::field::{FieldEval, SupportField};
use crate::model::ModelSnapshot;
use crate::model::build::{Data, Job, Reference, Table};
use crate::model::restore_data::restore_data;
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
    /// Unit slip of a fault at the start point, world, not restored. `None` for a fold.
    pub slip: Option<[f64; 3]>,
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
        points
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&p| {
                self.direction
                    .direction(self.coordinate, self.f0.gradient(p))
                    .map(|x| x * self.rate)
            })
            .collect()
    }
}

/// Points on a plane inside the box of `grid`, local frame, at the smallest cell size.
pub fn start_points(grid: &StructuredGrid3D, point: [f64; 3], normal: [f64; 3]) -> Vec<f64> {
    let n = unit(normal);
    // Two unit vectors in the plane. Start from the axis that is most across the normal.
    let least = (0..3)
        .min_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs()))
        .unwrap_or(0);
    let u = unit(cross(n, std::array::from_fn(|a| f64::from(a == least))));
    let v = cross(n, u);
    let h = grid.step_vector.into_iter().fold(f64::INFINITY, f64::min);
    let size: [f64; 3] =
        std::array::from_fn(|a| grid.nsteps[a].saturating_sub(1) as f64 * grid.step_vector[a]);
    // The lattice range that covers the corners of the box.
    let [us, vs] = [u, v].map(|e| {
        let (lo, hi) = (0..8).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| {
            let corner: [f64; 3] = std::array::from_fn(|a| {
                grid.origin[a] + ((c >> a) & 1) as f64 * size[a] - point[a]
            });
            let x = dot(corner, e) / h;
            (lo.min(x), hi.max(x))
        });
        lo.floor() as i64..=hi.ceil() as i64
    });
    let tolerance = 1e-9 * h;
    let mut out = Vec::new();
    for j in vs {
        for i in us.clone() {
            let p: [f64; 3] =
                std::array::from_fn(|a| point[a] + h * (i as f64 * u[a] + j as f64 * v[a]));
            if (0..3).all(|a| {
                let x = p[a] - grid.origin[a];
                x >= -tolerance && x <= size[a] + tolerance
            }) {
                out.extend(p);
            }
        }
    }
    out
}

/// The prepared rows of one distance job. The heading of `direction` is in world axes.
/// `start`, `start_point` and `start_normal` are in the local frame of the grid, as
/// `flag_nodes` and `trace_data` need.
pub struct DistanceRows {
    /// The directions of the frame, with the restored heading.
    pub direction: FrameDirection,
    /// The start points, 3n values, local frame.
    pub start: Vec<f64>,
    /// The restored start point, local frame.
    pub start_point: [f64; 3],
    /// The restored unit normal of the start surface, local frame.
    pub start_normal: [f64; 3],
    /// The gradient norm constraint of the distance.
    pub constraint: SupportConstraint,
}

/// Prepare the rows of the distance job `d` of `job`. `f0` is coordinate 0 of the frame.
/// The values of `start`, `start_point` and `start_normal` of the result are in the local
/// frame of the grid.
pub fn distance_rows(
    work: &ModelSnapshot,
    job: &Job,
    d: &Distance,
    f0: &SupportField,
    threads: usize,
) -> Result<DistanceRows, String> {
    let to_local = |p| job.frame.map_or(p, |f| f.to_local(p));
    let vector_to_local = |v| job.frame.map_or(v, |f| f.vector_to_local(v));
    let vector_to_world = |v| job.frame.map_or(v, |f| f.vector_to_world(v));
    // The axis, the normal and the slip, as `normal` rows at the start point. A vector that
    // is not given has the axis in its row, and its result is not used.
    let p = to_local(d.start_point);
    let vectors = [
        d.heading.axis,
        d.start_normal.unwrap_or(d.heading.axis),
        d.slip.unwrap_or(d.heading.axis),
    ];
    let data = Data {
        normal: Table {
            cols: 7,
            values: vectors
                .into_iter()
                .flat_map(|v| {
                    let v = vector_to_local(v);
                    [p[0], p[1], p[2], v[0], v[1], v[2], 1.0]
                })
                .collect(),
        },
        ..Data::default()
    };
    let rows = restore_data(
        &work.chain,
        &job.frame,
        &job.order,
        &job.vector_order,
        &data,
        threads,
    )
    .normal
    .values;
    let start_point = [rows[0], rows[1], rows[2]];
    let [axis, normal, slip] =
        [0, 1, 2].map(|r| unit(vector_to_world([3, 4, 5].map(|c| rows[7 * r + c]))));
    let world = job.frame.map_or(start_point, |f| f.to_world(start_point));
    let g0 = f0.gradient(world);

    let heading = FrameHeading {
        axis,
        pitch: d.heading.pitch,
    };
    let mut direction = FrameDirection::new(heading, f0);
    // A shear turns the axis and the slip in different ways, so find the pitch again.
    if d.slip.is_some() && direction.direction(1, g0)[0].is_finite() {
        let n0 = direction.direction(0, g0);
        let s = unit(reject(axis, n0));
        let pitch = dot(slip, s).atan2(dot(slip, cross(s, n0)));
        if pitch.is_finite() {
            direction.heading.pitch = pitch;
        }
    }

    let start_normal = if d.start_normal.is_some() {
        normal
    } else {
        let mut t2 = direction.direction(2, g0);
        if t2[0].is_nan() {
            // The mean of `t2` at the cell centres.
            let g = &d.grid;
            let [nx, ny, nz] = g.nsteps.map(|n| n.saturating_sub(1));
            let sum = (0..nx * ny * nz)
                .map(|c| {
                    let ijk = [c % nx, c / nx % ny, c / (nx * ny)];
                    let q = std::array::from_fn(|a| {
                        g.origin[a] + (ijk[a] as f64 + 0.5) * g.step_vector[a]
                    });
                    let p = job.frame.map_or(q, |f| f.to_world(q));
                    direction.direction(2, f0.gradient(p))
                })
                .filter(|t| t[0].is_finite())
                .fold([0.0; 3], |sum: [f64; 3], t| {
                    std::array::from_fn(|a| sum[a] + t[a])
                });
            // NaN if there is no direction at any cell.
            t2 = unit(sum);
        }
        if t2[0].is_nan() { axis } else { t2 }
    };
    let start_normal = vector_to_local(start_normal);
    let start = start_points(&d.grid, start_point, start_normal);
    if start.is_empty() {
        return Err("the start surface does not cross the support".into());
    }
    let vectors = Arc::new(FrameVectors {
        f0: Arc::new(f0.clone()),
        direction,
        coordinate: d.coordinate,
        rate: d.rate,
    });
    Ok(DistanceRows {
        direction,
        start,
        start_point,
        start_normal,
        constraint: SupportConstraint::GradientNorm {
            vectors,
            weight: 1.0,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{
        BlockSettings, Extension, Fault, FaultChain, Profile, Profile1, Region, Side,
    };
    use crate::model::build::{Data, Inputs, Pairs, Rows, Table, Target};
    use crate::model::restore_data::restore_data;
    use loop_common_core::bbox::BoundingBox;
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

    fn grid() -> StructuredGrid3D {
        StructuredGrid3D::new([0.0; 3], [5; 3], [1.0; 3])
    }

    fn field(frame: Option<RigidTransform>, f: impl Fn([f64; 3]) -> f64) -> SupportField {
        let grid = grid();
        let values: Vec<f64> = (0..grid.n_nodes())
            .map(|n| {
                let (i, j, k) = grid.node_ijk(n);
                f([i as f64, j as f64, k as f64])
            })
            .collect();
        SupportField::Grid(GridField::with_frame(grid, frame, values))
    }

    /// The rotation of 90 degrees about x, so the local z axis is not the world z axis.
    fn turned() -> RigidTransform {
        RigidTransform::new(
            [10.0, 0.0, 0.0],
            [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]],
        )
        .unwrap()
    }

    /// A planar fault at x = 2 that moves the points with x > 2 along y, by `8 gz(z)`.
    fn chain(gz: Profile1) -> FaultChain {
        let fault = Fault {
            frame: [
                field(None, |p| p[0] - 2.0),
                field(None, |p| (p[1] - 2.0) / 2.0),
                field(None, |p| (p[2] - 2.0) / 2.0),
            ],
            cutters: Vec::new(),
            regions: [
                Vec::new(),
                vec![Region::Sign {
                    positive: true,
                    fault: 0,
                    vector: Some([1.0, 0.0, 0.0]),
                    point: Some([2.0, 0.0, 0.0]),
                }],
                Vec::new(),
            ],
            profile: Profile {
                scale: 1.0,
                gx: Profile1::Ones,
                gy: Profile1::Ones,
                gz,
            },
            displacement: 0.5,
            steps: 1,
            direction: None,
        };
        FaultChain {
            faults: vec![Arc::new(fault)],
            block: BlockSettings {
                side_epsilon: 1e-6,
                extension: Extension::Mirror,
                exact: 1.0,
                limit: 1.0,
                step: 0.1,
            },
        }
    }

    fn work(chain: FaultChain) -> ModelSnapshot {
        ModelSnapshot {
            chain,
            features: Vec::new(),
            groups: Arc::new(Vec::new()),
            bounds: BoundingBox::new([0.0; 3], [4.0; 3]).unwrap(),
            basement: None,
            frame_directions: Default::default(),
        }
    }

    fn job(frame: Option<RigidTransform>, order: Vec<usize>) -> Job {
        Job {
            target: Target::Feature(0),
            name: "a".into(),
            grid: grid(),
            frame,
            vector_order: order.clone(),
            order,
            data: Data::default(),
            inputs: Inputs {
                value: Rows::default(),
                gradient: Rows::default(),
                normal: Rows::default(),
                tangent: Rows::default(),
                interface: None,
                value_bound: Rows::default(),
                pair_bound: Pairs::default(),
                regularisation: [0.0; 6],
                border: [0.0; 3],
                directional: Vec::new(),
                ridge_factor: None,
                settings: Vec::new(),
            },
            orthogonal: Vec::new(),
            equality: Vec::new(),
            warm_start: false,
            feature: None,
            mesh: None,
            data_restored: false,
            distance: None,
        }
    }

    fn distance(start_point: [f64; 3], start_normal: Option<[f64; 3]>) -> Distance {
        Distance {
            reference: Reference::Feature(0),
            coordinate: 1,
            heading: FrameHeading {
                axis: [1.0, 0.0, 0.0],
                pitch: 0.3,
            },
            rate: 2.0,
            grid: grid(),
            start_point,
            start_normal,
            slip: None,
            start_weight: 1.0,
            fit_offset: false,
        }
    }

    fn near(a: [f64; 3], b: [f64; 3]) {
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-9), "{a:?} {b:?}");
    }

    #[test]
    fn start_points_are_a_lattice_on_the_plane_in_the_box() {
        let grid = StructuredGrid3D::new([0.0; 3], [5, 5, 3], [1.0, 1.0, 2.0]);
        let point = [1.5, 2.0, 2.0];
        let out = start_points(&grid, point, [0.0, 0.0, 3.0]);
        let points = out.as_chunks::<3>().0;
        // x = 0.5, 1.5, 2.5, 3.5 and y = 0 to 4.
        assert_eq!(points.len(), 20);
        assert!(points.contains(&point));
        assert!(
            points
                .iter()
                .all(|p| p[2] == 2.0 && p[0] >= 0.0 && p[0] <= 4.0)
        );

        let normal = unit([1.0, 2.0, 3.0]);
        let out = start_points(&grid, [2.0; 3], normal);
        assert!(!out.is_empty());
        for p in out.as_chunks::<3>().0 {
            assert!(dot(std::array::from_fn(|i| p[i] - 2.0), normal).abs() < 1e-12);
            assert!((0..3).all(|i| p[i] >= -1e-9 && p[i] <= 4.0 + 1e-9), "{p:?}");
        }
    }

    #[test]
    fn start_points_outside_the_box_are_empty_or_miss_the_point() {
        assert!(start_points(&grid(), [0.0, 0.0, 9.0], [0.0, 0.0, 1.0]).is_empty());
        // The point is outside the box, but its plane crosses the box.
        let out = start_points(&grid(), [1e6, 2.0, 2.0], [0.0, 0.0, 1.0]);
        assert_eq!(out.len(), 3 * 25);
    }

    #[test]
    fn distance_rows_gives_world_vectors_and_local_start_values() {
        let t = turned();
        let f0 = field(Some(t), |p| 3.0 * p[2]);
        let point = t.to_world([2.0; 3]);
        let normal = t.vector_to_world([0.0, 1.0, 0.0]);
        let mut d = distance(point, Some(normal));
        d.heading.axis = [1.0, 0.0, 0.0];
        let rows = distance_rows(
            &work(chain(Profile1::Ones)),
            &job(Some(t), vec![]),
            &d,
            &f0,
            1,
        )
        .unwrap();
        near(rows.start_point, [2.0; 3]);
        near(rows.start_normal, [0.0, 1.0, 0.0]);
        assert_eq!(
            rows.start,
            start_points(&grid(), rows.start_point, rows.start_normal)
        );
        near(rows.direction.heading.axis, [1.0, 0.0, 0.0]);
        assert!((rows.direction.min_gradient - 0.3).abs() < 1e-12);
        let SupportConstraint::GradientNorm { vectors, weight } = rows.constraint else {
            panic!("not a gradient norm constraint");
        };
        assert_eq!(weight, 1.0);
        let out = vectors.vectors(&[point, [1e3; 3]].concat());
        let g = t.vector_to_world([0.0, 0.0, 3.0]);
        let want = rows.direction.direction(1, g).map(|x| 2.0 * x);
        near([out[0], out[1], out[2]], want);
        assert!(out[3..].iter().all(|x| x.is_nan()));
    }

    #[test]
    fn distance_rows_without_a_normal_takes_t2_then_the_mean_then_the_axis() {
        let t = turned();
        let run = |point, f0: &SupportField| {
            distance_rows(
                &work(chain(Profile1::Ones)),
                &job(Some(t), vec![]),
                &distance(point, None),
                f0,
                1,
            )
            .unwrap()
        };
        let f0 = field(Some(t), |p| p[2]);
        let heading = distance([0.0; 3], None).heading;
        let t2 = t.vector_to_local(
            FrameDirection::new(heading, &f0).direction(2, t.vector_to_world([0.0, 0.0, 1.0])),
        );
        near(run(t.to_world([2.0; 3]), &f0).start_normal, t2);
        // Outside the support of `f0` there is no gradient at the point: the mean of the cells.
        // `n0` is in the plane, so the plane still crosses the box.
        let out = run(t.to_world([2.0, 2.0, 9.0]), &f0);
        near(out.start_normal, t2);
        assert!(!out.start.is_empty());
        // The axis is along n0 everywhere: no direction at any cell.
        let f0 = field(Some(t), |p| p[0]);
        near(run(t.to_world([2.0; 3]), &f0).start_normal, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn distance_rows_gives_an_error_for_a_start_surface_outside_the_support() {
        let d = distance([2.0, 2.0, 9.0], Some([0.0, 0.0, 1.0]));
        let f0 = field(None, |p| p[2]);
        let error = distance_rows(&work(chain(Profile1::Ones)), &job(None, vec![]), &d, &f0, 1)
            .err()
            .unwrap();
        assert_eq!(error, "the start surface does not cross the support");
    }

    #[test]
    fn distance_rows_restores_the_point_the_normal_the_axis_and_the_pitch() {
        let f0 = field(None, |p| p[2]);
        let point = [3.0, 2.0, 3.0];
        let normal = unit([0.0, 1.0, 0.0]);
        let slip = unit([1.0, 1.0, 0.0]);
        let mut d = distance(point, Some(normal));
        d.heading.axis = unit([1.0, 0.0, 1.0]);
        d.slip = Some(slip);
        let run = |gz: Profile1| {
            distance_rows(&work(chain(gz)), &job(None, vec![0]), &d, &f0, 1).unwrap()
        };

        // A translation along y moves the point only.
        let moved = chain(Profile1::Ones).restore(&[0], point, false, &[Side::Free], &[false]);
        assert!((moved[1] - point[1]).abs() > 0.1, "{moved:?}");
        let out = run(Profile1::Ones);
        near(out.start_point, moved);
        near(out.start_normal, normal);
        near(out.direction.heading.axis, d.heading.axis);
        // The pitch comes from the slip: t1 is the part of the slip normal to n0.
        near(out.direction.direction(1, [0.0, 0.0, 1.0]), slip);

        // A displacement that changes with z turns the normal.
        let out = run(Profile1::SmoothPeak);
        let rows = Data {
            normal: Table {
                cols: 7,
                values: [d.heading.axis, normal, slip]
                    .iter()
                    .flat_map(|v| [point[0], point[1], point[2], v[0], v[1], v[2], 1.0])
                    .collect(),
            },
            ..Data::default()
        };
        let want = restore_data(&chain(Profile1::SmoothPeak), &None, &[0], &[0], &rows, 1);
        let want: Vec<[f64; 3]> = want
            .normal
            .values
            .chunks(7)
            .map(|r| unit([r[3], r[4], r[5]]))
            .collect();
        assert!((want[1][2]).abs() > 0.05, "{want:?}");
        near(out.direction.heading.axis, want[0]);
        near(out.start_normal, want[1]);
        near(
            out.direction.direction(1, [0.0, 0.0, 1.0]),
            unit([want[2][0], want[2][1], 0.0]),
        );
    }
}
