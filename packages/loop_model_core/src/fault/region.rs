//! Regions in which a fault is active.

use super::restore::force_side;
use super::{FaultChain, Side};
use crate::mesh::field::{FieldEval, SupportField};
use std::sync::Arc;

/// A region of space in which a fault is active.
#[derive(Debug, Clone)]
pub enum Region {
    /// The positive or negative side of a fault.
    Sign {
        /// True for the positive side.
        positive: bool,
        /// The index of the parent fault in the chain.
        fault: usize,
        /// The direction vector of the region, if any.
        vector: Option<[f64; 3]>,
        /// The reference point of the region, if any.
        point: Option<[f64; 3]>,
    },
    /// The side of an unconformity surface.
    Unconformity {
        /// The field of the unconformity. It can be on any support.
        field: Arc<SupportField>,
        /// The indices of the faults that restore the point, in restore order.
        faults: Vec<usize>,
        /// The field value of the unconformity surface.
        value: f64,
        /// True if the region has field values at or below `value`, false if at or above.
        /// A NaN field value is outside the region in the two cases.
        sign: bool,
    },
    /// The side of a feature field (a fault network or a domain boundary), read with the
    /// faults in `faults` restored. Where an extent does not contain the point, the plane
    /// through `point` with the direction `vector` gives the side.
    FeatureSign {
        /// True for the positive side.
        positive: bool,
        /// The field of the feature. It can be on any support.
        field: Arc<SupportField>,
        /// The indices of the faults that restore the point, in restore order.
        faults: Vec<usize>,
        /// The regions in which the field is valid. All must contain the point.
        extents: Vec<Region>,
        /// The reference point of the plane.
        point: [f64; 3],
        /// The direction vector of the plane.
        vector: [f64; 3],
    },
    /// The kept side of an abutted fault (spec 023). The region contains a point where
    /// coordinate 0 of `fault` has the sign of the side. Where that value is not a number,
    /// the plane through `centre` with the unit `normal` gives the side, with the sign of
    /// the field: (point - centre) . normal. Python uses the opposite sign there (spec 019
    /// FR-002, item 7).
    Abut {
        /// True for side 1 (the positive side of the abutted fault).
        positive: bool,
        /// The index of the abutted fault in the chain.
        fault: usize,
        /// The unit normal of the abutted fault.
        normal: [f64; 3],
        /// The centre of the abutted fault.
        centre: [f64; 3],
    },
}

impl Region {
    /// Return true if the point `p` is in the region.
    pub fn contains(
        &self,
        chain: &FaultChain,
        p: [f64; 3],
        sides: &[Side],
        restored: &[bool],
    ) -> bool {
        match self {
            Region::Sign {
                positive,
                fault,
                vector,
                point,
            } => {
                // The builder always sets both. Without them the region has no side.
                let (Some(v), Some(c)) = (vector, point) else {
                    return false;
                };
                let m = sign_value(chain, *fault, c, v, p, sides, restored.len());
                if *positive { m > 0.0 } else { m < 0.0 }
            }
            Region::Unconformity {
                field,
                faults,
                value,
                sign,
            } => {
                let q = chain.restore(faults, p, false, sides, restored);
                // As Python, a point outside the exact grid box is outside the region: the
                // grid lookup accepts 1e-9 of a cell more, which moves the edge that the
                // slip stops on (`integrate_cells`).
                if let SupportField::Grid(g) = field.as_ref() {
                    let l = g.frame.map_or(q, |t| t.to_local(q));
                    let (o, h, n) = (g.grid.origin, g.grid.step_vector, g.grid.nsteps);
                    if !(0..3).all(|a| l[a] >= o[a] && l[a] <= o[a] + h[a] * (n[a] - 1) as f64) {
                        return false;
                    }
                }
                let v = field.value(q);
                if *sign { v <= *value } else { v >= *value }
            }
            Region::FeatureSign { positive, .. } => {
                let v = feature_sign_value(self, chain, p, sides, restored);
                if *positive { v > 0.0 } else { v < 0.0 }
            }
            Region::Abut {
                positive,
                fault,
                normal,
                centre,
            } => {
                // An abut region does not take `restored`: the abutted fault is read with no fault restored.
                let heap;
                let none: &[bool] = if restored.len() <= 64 {
                    &[false; 64][..restored.len()]
                } else {
                    heap = vec![false; restored.len()];
                    &heap
                };
                let eps = chain.block.side_epsilon;
                let mut val = force_side(
                    chain.frame_value(*fault, 0, p, sides, none),
                    sides[*fault],
                    eps,
                );
                // Outside the support of the abutted fault, the plane gives the side.
                if val.is_nan() {
                    let d = (0..3).map(|i| (p[i] - centre[i]) * normal[i]).sum::<f64>();
                    val = force_side(d, sides[*fault], eps);
                }
                if *positive { val > 0.0 } else { val < 0.0 }
            }
        }
    }

    /// Return a signed value that is >= 0 (Unconformity) or > 0 (Sign, Abut, FeatureSign) exactly where
    /// `contains` is true.
    ///
    /// Sign and Abut: the forced frame value (or the plane value), times +1 for the positive
    /// side and -1 else. Unconformity: `value - v` (sign) or `v - value`. The value is NaN where
    /// the field value is NaN.
    pub fn margin(
        &self,
        chain: &FaultChain,
        p: [f64; 3],
        sides: &[Side],
        restored: &[bool],
    ) -> f64 {
        match self {
            Region::Sign {
                positive,
                fault,
                vector,
                point,
            } => {
                let (Some(v), Some(c)) = (vector, point) else {
                    return f64::NAN;
                };
                let m = sign_value(chain, *fault, c, v, p, sides, restored.len());
                if *positive { m } else { -m }
            }
            Region::Abut {
                positive,
                fault,
                normal,
                centre,
            } => {
                let none = vec![false; restored.len()];
                let eps = chain.block.side_epsilon;
                let mut m = force_side(
                    chain.frame_value(*fault, 0, p, sides, &none),
                    sides[*fault],
                    eps,
                );
                if m.is_nan() {
                    let d = (0..3).map(|i| (p[i] - centre[i]) * normal[i]).sum::<f64>();
                    m = force_side(d, sides[*fault], eps);
                }
                if *positive { m } else { -m }
            }
            Region::FeatureSign { positive, .. } => {
                // `contains` uses the same value. The margin is not continuous at an extent edge.
                let m = feature_sign_value(self, chain, p, sides, restored);
                if *positive { m } else { -m }
            }
            Region::Unconformity {
                field,
                faults,
                value,
                sign,
            } => {
                let q = chain.restore(faults, p, false, sides, restored);
                let v = field.value(q);
                if *sign { *value - v } else { v - *value }
            }
        }
    }
}

/// The signed value of a `FeatureSign` region at `p` (spec 026 FR-007 and OP6). Where all
/// `extents` contain the point, the value is the field at the restored point, with the point
/// clamped into the support of the field (`SupportField::value_extended`). Where an extent
/// does not contain the point (a crop removes the source value), the value is the distance
/// (point - p) . vector. `Region::contains` and `Region::margin` both use this value, so the
/// region and the surface clip agree.
/// `region` must be a `Region::FeatureSign`.
fn feature_sign_value(
    region: &Region,
    chain: &FaultChain,
    p: [f64; 3],
    sides: &[Side],
    restored: &[bool],
) -> f64 {
    let Region::FeatureSign {
        field,
        faults,
        extents,
        point,
        vector,
        ..
    } = region
    else {
        unreachable!("feature_sign_value reads only a FeatureSign region")
    };
    if extents
        .iter()
        .all(|r| r.contains(chain, p, sides, restored))
    {
        let q = chain.restore(faults, p, false, sides, restored);
        field.value_extended(q)
    } else {
        (0..3).map(|i| (point[i] - p[i]) * vector[i]).sum::<f64>()
    }
}

/// The signed value of a sign region at `p`, before the choice of the side: coordinate 0 of
/// `fault`, forced to its side. Where that value is NaN, the forced distance to the plane
/// through `c` with the direction `v`. The region contains `p` where the value is > 0
/// (positive side) or < 0 (negative side).
///
/// A sign region does not take `restored`: the parent is read with no fault restored.
/// Coordinate 0 of the fault is read with its own cutters restored, and extended outside the
/// support. The regions of the fault give NaN.
fn sign_value(
    chain: &FaultChain,
    fault: usize,
    c: &[f64; 3],
    v: &[f64; 3],
    p: [f64; 3],
    sides: &[Side],
    n: usize,
) -> f64 {
    let heap;
    let none: &[bool] = if n <= 64 {
        &[false; 64][..n]
    } else {
        heap = vec![false; n];
        &heap
    };
    let f = &chain.faults[fault];
    let raw = if f.regions[0]
        .iter()
        .all(|r| r.contains(chain, p, sides, none))
    {
        let q = if f.cutters.iter().all(|&c| none[c]) {
            p
        } else {
            chain.restore(&f.cutters, p, false, sides, none)
        };
        f.frame[0].value_extended(q)
    } else {
        f64::NAN
    };
    let eps = chain.block.side_epsilon;
    let val = force_side(raw, sides[fault], eps);
    if val.is_nan() {
        let distance = (0..3).map(|i| (c[i] - p[i]) * v[i]).sum::<f64>();
        force_side(distance, sides[fault], eps)
    } else {
        val
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{BlockSettings, Extension, Fault, GridField, Profile, Profile1};
    use loop_common_core::grid::StructuredGrid3D;

    /// A field on a grid with the value `f` at each node. The grid has the spacing 1.
    fn field(origin: [f64; 3], n: [usize; 3], f: impl Fn([f64; 3]) -> f64) -> SupportField {
        let grid = StructuredGrid3D::new(origin, n, [1.0; 3]);
        let mut values = vec![0.0; grid.n_nodes()];
        for (m, v) in values.iter_mut().enumerate() {
            let (i, j, k) = grid.node_ijk(m);
            *v = f([
                origin[0] + i as f64,
                origin[1] + j as f64,
                origin[2] + k as f64,
            ]);
        }
        SupportField::Grid(GridField {
            grid,
            frame: None,
            data: values.into(),
        })
    }

    fn profile() -> Profile {
        Profile {
            scale: 1.0,
            gx: Profile1::Ones,
            gy: Profile1::Ones,
            gz: Profile1::Ones,
        }
    }

    /// Fault 0 (B) has the support x in 3 to 7. Fault 1 (A) has the support 0 to 10.
    /// The region of coordinate 0 of A is the side `positive` of B.
    fn chain(positive: bool) -> FaultChain {
        let b = Fault {
            frame: [
                field([3.0, 0.0, 0.0], [5, 11, 11], |p| p[0] - 5.0),
                field([3.0, 0.0, 0.0], [5, 11, 11], |p| p[1]),
                field([3.0, 0.0, 0.0], [5, 11, 11], |p| p[2]),
            ],
            cutters: Vec::new(),
            regions: [Vec::new(), Vec::new(), Vec::new()],
            profile: profile(),
            displacement: 1.0,
            steps: 1,
            direction: None,
        };
        let a = Fault {
            frame: [
                field([0.0; 3], [11; 3], |p| p[1] - 8.0),
                field([0.0; 3], [11; 3], |p| p[1]),
                field([0.0; 3], [11; 3], |p| p[2]),
            ],
            cutters: Vec::new(),
            regions: [
                vec![Region::Abut {
                    positive,
                    fault: 0,
                    normal: [1.0, 0.0, 0.0],
                    centre: [5.0, 0.0, 0.0],
                }],
                Vec::new(),
                Vec::new(),
            ],
            profile: profile(),
            displacement: 1.0,
            steps: 1,
            direction: None,
        };
        FaultChain {
            faults: vec![Arc::new(b), Arc::new(a)],
            block: BlockSettings {
                side_epsilon: 1e-6,
                extension: Extension::Mirror,
                exact: 1.0,
                limit: 1.0,
                step: 0.1,
            },
        }
    }

    /// Return true if the abut region of the side `positive` contains `p`.
    fn contains(positive: bool, p: [f64; 3], sides: &[Side]) -> bool {
        let chain = chain(positive);
        let region = &chain.faults[1].regions[0][0];
        region.contains(&chain, p, sides, &[false; 2])
    }

    #[test]
    fn abut_region_takes_the_side_inside_the_support() {
        let free = [Side::Free; 2];
        // Inside the support of B, the sign of its coordinate 0 decides.
        assert!(contains(true, [6.0, 4.0, 5.0], &free));
        assert!(!contains(false, [6.0, 4.0, 5.0], &free));
        assert!(contains(false, [4.0, 4.0, 5.0], &free));
        // On the surface of B there is no side.
        assert!(!contains(true, [5.0, 4.0, 5.0], &free));
        assert!(!contains(false, [5.0, 4.0, 5.0], &free));
    }

    #[test]
    fn abut_region_takes_the_side_outside_the_support() {
        let free = [Side::Free; 2];
        // Outside the support of B, the normal and the centre decide.
        assert!(contains(true, [8.0, 8.0, 5.0], &free));
        assert!(!contains(false, [8.0, 8.0, 5.0], &free));
        assert!(!contains(true, [2.0, 8.0, 5.0], &free));
        assert!(contains(false, [2.0, 8.0, 5.0], &free));
    }

    #[test]
    fn abut_region_has_no_side_at_a_nan_point() {
        let free = [Side::Free; 2];
        let p = [f64::NAN, 8.0, 5.0];
        assert!(!contains(true, p, &free));
        assert!(!contains(false, p, &free));
    }

    #[test]
    fn abut_region_forces_the_side() {
        let sides = [Side::Hanging, Side::Free];
        assert!(contains(true, [4.0, 8.0, 5.0], &sides));
        assert!(!contains(false, [4.0, 8.0, 5.0], &sides));
    }

    #[test]
    fn sign_region_reads_the_extended_field_outside_the_support() {
        let chain = chain(true);
        let free = [Side::Free; 2];
        let sign = |positive| Region::Sign {
            positive,
            fault: 0,
            vector: Some([-1.0, 0.0, 0.0]),
            point: Some([5.0, 0.0, 0.0]),
        };
        // Outside the support of fault 0 (x in 3 to 7), the field is extended.
        // The extended value is positive at x = 8 and negative at x = 1.
        // The distance has the opposite sign here, so only the field decides.
        let p = [8.0, 8.0, 5.0];
        assert!(sign(true).contains(&chain, p, &free, &[false; 2]));
        assert!(!sign(false).contains(&chain, p, &free, &[false; 2]));
        let p = [1.0, 8.0, 5.0];
        assert!(sign(false).contains(&chain, p, &free, &[false; 2]));
    }

    #[test]
    fn sign_region_uses_the_distance_where_the_regions_of_the_fault_mask() {
        let mut chain = chain(true);
        // The region of coordinate 0 of fault 0 has no point: no field value is below -100.
        Arc::get_mut(&mut chain.faults[0]).unwrap().regions[0] = vec![Region::Unconformity {
            field: Arc::new(field([0.0; 3], [11; 3], |p| p[0])),
            faults: Vec::new(),
            value: -100.0,
            sign: true,
        }];
        let sign = Region::Sign {
            positive: true,
            fault: 0,
            vector: Some([1.0, 0.0, 0.0]),
            point: Some([5.0, 0.0, 0.0]),
        };
        // The region has no point here, so the field is NaN. The distance is positive at x = 4.
        let p = [4.0, 8.0, 5.0];
        assert!(!chain.faults[0].regions[0][0].contains(&chain, p, &[Side::Free; 2], &[false; 2]));
        assert!(sign.contains(&chain, p, &[Side::Free; 2], &[false; 2]));
    }

    fn feature_sign(positive: bool, extents: Vec<Region>) -> Region {
        Region::FeatureSign {
            positive,
            field: Arc::new(field([0.0; 3], [11; 3], |p| p[0] - 5.0)),
            faults: Vec::new(),
            extents,
            point: [5.0, 0.0, 0.0],
            vector: [1.0, 0.0, 0.0],
        }
    }

    #[test]
    fn feature_sign_reads_the_field_when_the_extents_contain_the_point() {
        let chain = chain(true);
        let free = [Side::Free; 2];
        let none = [false; 2];
        // The extent is the positive side of fault 0 (x > 5).
        let extent = Region::Sign {
            positive: true,
            fault: 0,
            vector: Some([1.0, 0.0, 0.0]),
            point: Some([5.0, 0.0, 0.0]),
        };
        let p = [6.0, 4.0, 5.0];
        assert!(feature_sign(true, vec![extent.clone()]).contains(&chain, p, &free, &none));
        assert!(!feature_sign(false, vec![extent]).contains(&chain, p, &free, &none));
        // Outside the support of the field, the value is extended.
        assert!(feature_sign(true, Vec::new()).contains(&chain, [20.0, 4.0, 5.0], &free, &none));
    }

    #[test]
    fn feature_sign_uses_the_plane_when_an_extent_does_not_contain_the_point() {
        let chain = chain(true);
        let free = [Side::Free; 2];
        let none = [false; 2];
        let extent = Region::Sign {
            positive: true,
            fault: 0,
            vector: Some([1.0, 0.0, 0.0]),
            point: Some([5.0, 0.0, 0.0]),
        };
        // At x = 4 the extent has no point. The field is negative, the distance is positive.
        let p = [4.0, 4.0, 5.0];
        assert!(feature_sign(true, vec![extent.clone()]).contains(&chain, p, &free, &none));
        assert!(!feature_sign(false, vec![extent]).contains(&chain, p, &free, &none));
    }

    /// 026 FR-007 difference 2: outside the support, the side is the sign of the clamped field
    /// value, also where the plane gives the other side. `margin` (the surface clip) and
    /// `contains` (the region) must agree there.
    #[test]
    fn feature_sign_outside_the_support_uses_the_clamped_value_in_contains_and_margin() {
        let chain = chain(true);
        let free = [Side::Free; 2];
        let none = [false; 2];
        let region = |positive: bool| Region::FeatureSign {
            positive,
            field: Arc::new(field([0.0; 3], [11; 3], |p| p[2] - 5.0)),
            faults: Vec::new(),
            extents: Vec::new(),
            point: [5.0, 0.0, 0.0],
            vector: [1.0, 0.0, 0.0],
        };
        // z = 20 is outside the support [0, 10]. The clamped value is 10 - 5 = 5 > 0. The
        // plane value is (5 - 8) * 1 = -3 < 0.
        let p = [8.0, 4.0, 20.0];
        assert!(region(true).contains(&chain, p, &free, &none));
        assert!(!region(false).contains(&chain, p, &free, &none));
        // The clamp keeps the point a small distance inside the support.
        let m = region(true).margin(&chain, p, &free, &none);
        assert!((m - 5.0).abs() < 1e-6, "margin {m}");
        assert_eq!(region(false).margin(&chain, p, &free, &none), -m);
    }

    #[test]
    fn abut_region_masks_the_frame_of_the_fault() {
        let chain = chain(true);
        let free = [Side::Free; 2];
        let none = [false; 2];
        let p = [2.0, 8.0, 5.0];
        assert!(chain.frame_value(1, 0, p, &free, &none).is_nan());
        assert!(chain.frame_value(1, 1, p, &free, &none).is_finite());
        assert!(chain.frame_value(1, 2, p, &free, &none).is_finite());
        assert_eq!(chain.displacement(1, &[p]), vec![0.0]);
    }

    #[test]
    fn margin_agrees_with_contains() {
        let free = [Side::Free; 2];
        let none = [false; 2];
        // A 10 x 10 x 10 lattice of points in [0, 10]^3, at the centres of the cells.
        let mut lattice = Vec::new();
        for i in 0..10 {
            for j in 0..10 {
                for k in 0..10 {
                    lattice.push([i as f64 + 0.5, j as f64 + 0.5, k as f64 + 0.5]);
                }
            }
        }
        assert_eq!(lattice.len(), 1000);
        // A `strict` region has the margin > 0 where it contains a point. Else the margin >= 0.
        let check = |region: &Region, chain: &FaultChain, points: &[[f64; 3]], strict: bool| {
            for &p in points {
                let inside = region.contains(chain, p, &free, &none);
                let m = region.margin(chain, p, &free, &none);
                let agrees = if strict {
                    inside == (m > 0.0)
                } else {
                    inside == (m >= 0.0)
                };
                assert!(agrees, "point {p:?}: contains {inside}, margin {m}");
                if m.is_nan() {
                    assert!(!inside, "point {p:?}: NaN margin but contains");
                }
            }
        };
        let nan_points = [
            [f64::NAN, 8.0, 5.0],
            [5.0, f64::NAN, 5.0],
            [5.0, 5.0, f64::NAN],
        ];

        // The abut region of A.
        let abut = chain(true);
        let abut_region = &abut.faults[1].regions[0][0];
        check(abut_region, &abut, &lattice, true);
        check(abut_region, &abut, &nan_points, true);

        // The sign region of B.
        let sign = Region::Sign {
            positive: true,
            fault: 0,
            vector: Some([1.0, 0.0, 0.0]),
            point: Some([5.0, 0.0, 0.0]),
        };
        check(&sign, &abut, &lattice, true);
        check(&sign, &abut, &nan_points, true);

        // The unconformity at the value 5.0 of the field z.
        let unconformity = Region::Unconformity {
            field: Arc::new(field([0.0; 3], [11; 3], |p| p[2])),
            faults: vec![],
            value: 5.0,
            sign: true,
        };
        check(&unconformity, &abut, &lattice, false);
        check(&unconformity, &abut, &nan_points, false);
    }
}
