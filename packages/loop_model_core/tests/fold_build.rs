//! Tests of fold geometry (`geometry_*`), mesh rows (`rows_*`) and the build of mesh jobs.

use loop_common_core::bbox::BoundingBox;
use loop_common_core::factory::MethodFactory;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_interpolation_core::fdi_method::Factory;
use loop_model_core::fault::{BlockSettings, Extension, FaultChain, GridField};
use loop_model_core::mesh::search::Search;
use loop_model_core::model::build::{
    Alignment, Data, FeatureShell, FoldJob, FoldWeights, Inputs, Job, MeshJob, MeshWeights, Pairs,
    Reference, Rows, SampleRule, Table, Target,
};
use loop_model_core::model::fold::{
    FoldAxis, FoldSpec, RotationProfile, deformed_orientation, fold_norm_target,
};
use loop_model_core::model::mesh_extra::MeshExtra;
use loop_model_core::model::mesh_rows::mesh_rows;
use loop_model_core::model::{Feature, Model};
use std::sync::Arc;

const MASK_EVEN: [[usize; 4]; 5] = [
    [7, 1, 2, 4],
    [6, 2, 4, 7],
    [5, 1, 4, 7],
    [0, 1, 2, 4],
    [3, 1, 2, 7],
];
const MASK_ODD: [[usize; 4]; 5] = [
    [0, 6, 5, 3],
    [7, 3, 5, 6],
    [4, 0, 5, 6],
    [2, 0, 3, 6],
    [1, 0, 3, 5],
];

fn near(a: &[f64], b: &[f64], tol: f64) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

/// A P1 mesh of `c` x `c` x `c` cells of size 1. Node index is `ix + (c+1) iy + (c+1)^2 iz`.
fn p1_support(c: usize) -> TetraSupport {
    let n = c + 1;
    let mut nodes = Vec::new();
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                nodes.push([i as f64, j as f64, k as f64]);
            }
        }
    }
    let mut elements = Vec::new();
    for iz in 0..c {
        for iy in 0..c {
            for ix in 0..c {
                let corner =
                    |q: usize| (ix + (q & 1)) + n * (iy + ((q >> 1) & 1)) + n * n * (iz + (q >> 2));
                let mask = if (ix + iy + iz) % 2 == 0 {
                    &MASK_EVEN
                } else {
                    &MASK_ODD
                };
                for t in mask {
                    elements.extend(t.iter().map(|&q| corner(q) as u32));
                }
            }
        }
    }
    TetraSupport::new(Order::P1, nodes, elements, None, Orientation::Any, None)
        .expect("valid P1 mesh")
}

/// The Python search of `p1_support(c)`: `c` x `c` x `c` cells of size 1.
fn p1_search(c: usize) -> Search {
    Search::Cells {
        origin: [0.0; 3],
        nsteps_cells: [c; 3],
        step_vector: [1.0; 3],
    }
}

fn empty_chain() -> FaultChain {
    FaultChain {
        faults: vec![],
        block: BlockSettings {
            side_epsilon: 1e-9,
            extension: Extension::Smooth,
            exact: 0.25,
            limit: 0.5,
            step: 1e-3,
        },
    }
}

fn model(features: Vec<Option<Arc<Feature>>>) -> Model {
    Model {
        chain: empty_chain(),
        features,
        groups: Arc::new(vec![]),
        bounds: BoundingBox {
            origin: [-5.0; 3],
            maximum: [5.0; 3],
        },
    }
}

fn table(cols: usize, rows: &[&[f64]]) -> Table {
    Table {
        cols,
        values: rows.iter().flat_map(|r| r.iter().copied()).collect(),
    }
}

// ---- fold geometry ----

const S: [f64; 5] = [-1.3, 0.0, 0.7, 2.2, 5.1];

/// Python: `FourierSeriesFoldRotationAngleProfile(c0=0.3, c1=0.5, c2=-0.2, w=4.0)(S)`.
#[test]
fn geometry_fourier_angle_matches_python() {
    let p = RotationProfile::Fourier {
        c0: 0.3,
        c1: 0.5,
        c2: -0.2,
        w: 4.0,
    };
    let want = [
        14.101262033449911,
        38.659808254090095,
        19.228462407498338,
        -6.488079428821013,
        1.3888697725124357,
    ];
    let got: Vec<f64> = S.iter().map(|&s| p.angle(s)).collect();
    assert!(near(&got, &want, 1e-12), "{got:?}");
    assert!(p.angle(f64::NAN).is_nan());
}

/// Python: `TrigoFoldRotationAngleProfile(origin=0.4, wavelength=3.0,
/// inflectionpointangle_min=-0.4, inflectionpointangle_max=1.1)(S)`.
#[test]
fn geometry_trigonometric_angle_matches_python() {
    let p = RotationProfile::Trigonometric {
        origin: 0.4,
        wavelength: 3.0,
        min: -0.4,
        max: 1.1,
    };
    let want = [
        36.64714194132211,
        -18.122370866184628,
        42.383801099548435,
        -10.345438736879265,
        -0.7955535946483262,
    ];
    let got: Vec<f64> = S.iter().map(|&s| p.angle(s)).collect();
    assert!(near(&got, &want, 1e-12), "{got:?}");
}

const N: usize = 11;

/// A grid on [-5, 5]^3 with node values `f(x, y, z)`.
fn grid_field(f: impl Fn(f64, f64, f64) -> f64) -> GridField {
    let mut values = Vec::new();
    for k in 0..N {
        for j in 0..N {
            for i in 0..N {
                values.push(f(i as f64 - 5.0, j as f64 - 5.0, k as f64 - 5.0));
            }
        }
    }
    GridField {
        grid: StructuredGrid3D::new([-5.0; 3], [N; 3], [1.0; 3]),
        frame: None,
        values,
    }
}

fn feature(name: &str, f: impl Fn(f64, f64, f64) -> f64) -> Option<Arc<Feature>> {
    Some(Arc::new(Feature {
        name: name.to_string(),
        field: loop_model_core::mesh::field::SupportField::Grid(grid_field(f)),
        order: vec![],
        regions: vec![],
    }))
}

/// A plane fold frame: coordinate 0 is `x + 0.5 y`, coordinate 1 is `z`.
fn plane_frame_model() -> Model {
    model(vec![
        feature("gx", |x, y, _| x + 0.5 * y),
        feature("gy", |_, _, z| z),
    ])
}

fn constant_axis_fold() -> FoldSpec {
    FoldSpec {
        frame: [Reference::Feature(0), Reference::Feature(1)],
        scale: [1.0, 1.0],
        axis: FoldAxis::Constant([0.0, 1.0, 0.0]),
        limb: RotationProfile::Fourier {
            c0: 0.3,
            c1: 0.5,
            c2: -0.2,
            w: 4.0,
        },
        invert_norm: false,
    }
}

const POINTS: [[f64; 3]; 3] = [[0.5, 1.0, -1.0], [2.0, -1.0, 0.5], [-1.5, 2.0, 3.0]];

/// Python: `FoldEvent(frame, fold_limb_rotation=<the limb above>, fold_axis=[0, 1, 0])
/// .get_deformed_orientation(POINTS)` with a frame whose features are linear.
#[test]
fn geometry_constant_axis_on_plane_frame_matches_python() {
    let (dir, axis, dgz) =
        deformed_orientation(&plane_frame_model(), &constant_axis_fold(), &POINTS, 1);
    let want_dir = [
        [0.8899883189799697, 0.447213595499958, 0.08899883189799701],
        [0.877896155219394, 0.447213595499958, -0.17116758060744378],
        [0.700143292175441, 0.447213595499958, 0.5565962364423023],
    ];
    for i in 0..3 {
        assert!(near(&dir[i], &want_dir[i], 1e-12), "dir {i} {:?}", dir[i]);
        assert!(near(&axis[i], &[0.0, 1.0, 0.0], 1e-12), "axis {i}");
        assert!(near(&dgz[i], &[0.0, 0.0, 1.0], 1e-12), "dgz {i}");
    }
}

/// Python: the same fold with `invert_norm=True` gives `-dgz`.
#[test]
fn geometry_invert_norm_flips_dgz() {
    let mut f = constant_axis_fold();
    f.invert_norm = true;
    let (_, _, dgz) = deformed_orientation(&plane_frame_model(), &f, &POINTS, 1);
    for row in &dgz {
        assert!(near(row, &[0.0, 0.0, -1.0], 1e-12), "{row:?}");
    }
}

/// Normals with `dgz . n = -0.5` at all rows (`dgz = [0, 0, 1]` on the plane frame).
fn opposite_normals() -> Vec<[f64; 6]> {
    POINTS
        .iter()
        .map(|p| [p[0], p[1], p[2], 0.75f64.sqrt(), 0.0, -0.5])
        .collect()
}

const WARNING: &str = "Detected dgz opposite to normal constraints (median dot -0.500). fold_norm may need sign inversion.";

/// Python: `resolve_fold_norm_target(fold_norm=1.0, ...)` with the normals above, modes none, warn,
/// correct, with a logger that prints the warnings.
#[test]
fn geometry_fold_norm_target_follows_alignment() {
    let m = plane_frame_model();
    let f = constant_axis_fold();
    let n = opposite_normals();
    let (t, w) = fold_norm_target(&m, &f, &n, 1.0, Alignment::None, 1);
    assert_eq!((t, w.len()), (1.0, 0));
    let (t, w) = fold_norm_target(&m, &f, &n, 1.0, Alignment::Warn, 1);
    assert_eq!(t, 1.0);
    assert_eq!(w, vec![WARNING.to_string()]);
    let (t, w) = fold_norm_target(&m, &f, &n, 1.0, Alignment::Correct, 1);
    assert_eq!(t, -1.0);
    assert_eq!(
        w,
        vec![
            WARNING.to_string(),
            "Auto-correcting fold_norm sign to -1.000 using dgz_alignment='correct'.".to_string()
        ]
    );
}

#[test]
fn geometry_fold_norm_target_keeps_agreeing_normals() {
    let n: Vec<[f64; 6]> = POINTS
        .iter()
        .map(|p| [p[0], p[1], p[2], 0.0, 0.0, 1.0])
        .collect();
    let (t, w) = fold_norm_target(
        &plane_frame_model(),
        &constant_axis_fold(),
        &n,
        1.0,
        Alignment::Correct,
        1,
    );
    assert_eq!((t, w.len()), (1.0, 0));
}

// ---- rows ----

fn weights(cgw: f64, cpw: f64, npw: f64) -> MeshWeights {
    MeshWeights {
        cgw,
        cpw,
        npw,
        gpw: 0.0,
        tpw: 0.0,
        steepness: 0.0,
        quadrature_points: None,
    }
}

fn grid() -> StructuredGrid3D {
    StructuredGrid3D::new([0.0; 3], [3; 3], [1.0; 3])
}

/// The method factory of the tests.
fn factory() -> Arc<dyn MethodFactory> {
    Arc::new(Factory)
}

fn inputs() -> Inputs {
    Inputs {
        value: Rows::default(),
        gradient: Rows::default(),
        normal: Rows::default(),
        tangent: Rows::default(),
        interface: None,
        value_bound: Rows::default(),
        pair_bound: Pairs::default(),
        regularisation: [1.0; 6],
        border: [1.0; 3],
        directional: vec![],
        ridge_factor: None,
        settings: vec![],
    }
}

fn mesh_job(
    target: usize,
    name: &str,
    cells: usize,
    w: MeshWeights,
    data: Data,
    fold: Option<FoldJob>,
) -> Job {
    let data_restored = fold.is_some();
    Job {
        target: Target::Feature(target),
        name: name.to_string(),
        grid: grid(),
        frame: None,
        order: vec![],
        vector_order: vec![],
        data,
        inputs: inputs(),
        orthogonal: vec![],
        equality: vec![],
        warm_start: true,
        feature: Some(FeatureShell {
            order: vec![],
            regions: vec![],
        }),
        mesh: Some(MeshJob {
            support: Arc::new(p1_support(cells)),
            extra: MeshExtra {
                search: Arc::new(p1_search(cells)),
                faces: None,
            },
            weights: w,
            fold,
        }),
        data_restored,
    }
}

fn rows_data() -> Data {
    Data {
        // The last point is outside the mesh of 2 x 2 x 2 cells.
        value: table(
            5,
            &[
                &[0.3, 0.2, 0.1, 2.5, 2.0],
                &[1.7, 0.4, 1.2, -1.0, 1.0],
                &[2.5, 0.5, 0.5, 9.0, 1.0],
            ],
        ),
        normal: table(7, &[&[0.3, 0.2, 0.1, 0.0, 0.6, 0.8, 2.0]]),
        ..Data::default()
    }
}

fn rows_of(data: Data) -> Vec<loop_model_core::model::mesh_rows::RowBlock> {
    let job = mesh_job(0, "rows", 2, weights(0.0, 0.5, 0.5), data.clone(), None);
    let m = job.mesh.as_ref().unwrap();
    mesh_rows(&model(vec![None]), &job, m, &data, 1).0
}

/// Python: `TetMesh(origin=0, nsteps_cells=[2, 2, 2], step_vector=1).evaluate_shape` and
/// `P1Interpolator.add_value_constraints(w=0.5)`: element 3 `[0, 1, 3, 9]` with `[0.4, 0.3, 0.2, 0.1]`,
/// element 25 `[23, 11, 13, 19]` with `[0.15, 0.55, 0.25, 0.05]`; the outside point is dropped.
#[test]
fn rows_value_block_matches_python_and_drops_outside_points() {
    let blocks = rows_of(rows_data());
    let b = blocks
        .iter()
        .find(|b| b.name == "value")
        .expect("value block");
    assert_eq!(b.width, 4);
    assert_eq!(b.cols, vec![0, 1, 3, 9, 23, 11, 13, 19]);
    let want = [0.4, 0.3, 0.2, 0.1, 0.15, 0.55, 0.25, 0.05];
    assert!(near(&b.coefs, &want, 1e-12), "{:?}", b.coefs);
    assert!(near(&b.rhs, &[2.5, -1.0], 1e-12));
    assert!(near(&b.weights, &[1.0, 0.5], 1e-12));
}

/// Python: `P1Interpolator.add_norm_constraints(w=0.5)` at `(0.3, 0.2, 0.1)` in element 3: one row for
/// each axis, the coefficients are the element gradient `[[-1, 1, 0, 0], [-1, 0, 1, 0], [-1, 0, 0, 1]]`.
#[test]
fn rows_norm_block_has_one_row_for_each_axis() {
    let blocks = rows_of(rows_data());
    let b = blocks
        .iter()
        .find(|b| b.name == "norm")
        .expect("norm block");
    assert_eq!(b.width, 4);
    assert_eq!(b.cols, vec![0, 1, 3, 9, 0, 1, 3, 9, 0, 1, 3, 9]);
    let want = [
        -1.0, 1.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 1.0,
    ];
    assert!(near(&b.coefs, &want, 1e-12), "{:?}", b.coefs);
    assert!(near(&b.rhs, &[0.0, 0.6, 0.8], 1e-12));
    assert!(near(&b.weights, &[1.0; 3], 1e-12));
}

/// The blocks come in the order of the Python setup: norm before value. A zero `cgw` gives no edge jumps.
#[test]
fn rows_blocks_are_in_python_order() {
    let names: Vec<String> = rows_of(rows_data()).into_iter().map(|b| b.name).collect();
    assert_eq!(names, vec!["norm".to_string(), "value".to_string()]);
}

// ---- build ----

/// 20 value points inside a mesh of 3 x 3 x 3 cells.
fn value_data(n: usize) -> Data {
    let mut values = Vec::new();
    for i in 0..n {
        let t = i as f64;
        let (x, y, z) = (
            0.2 + (t * 0.37) % 2.6,
            0.2 + (t * 0.53) % 2.6,
            0.2 + (t * 0.71) % 2.6,
        );
        values.extend([x, y, z, x + 2.0 * y - z, 1.0]);
    }
    Data {
        value: Table { cols: 5, values },
        ..Data::default()
    }
}

fn fold_job() -> FoldJob {
    FoldJob {
        geometry: FoldSpec {
            frame: [Reference::Feature(0), Reference::Feature(0)],
            scale: [1.0, 1.0],
            axis: FoldAxis::Constant([0.0, 1.0, 0.0]),
            limb: RotationProfile::Fourier {
                c0: 0.3,
                c1: 0.5,
                c2: -0.2,
                w: 4.0,
            },
            invert_norm: false,
        },
        weights: FoldWeights {
            orientation: Some(1.0),
            axis: Some(1.0),
            normalisation: Some(1.0),
            norm: 1.0,
            regularisation: None,
            alignment: Alignment::None,
            sample_rule: SampleRule::Centroid,
        },
    }
}

#[test]
fn build_p1_mesh_job_of_20_value_points_solves() {
    let job = mesh_job(0, "mesh", 3, weights(0.0, 1.0, 1.0), value_data(20), None);
    let (_, reports) = model(vec![None])
        .build_features(vec![job], vec![], 1, factory())
        .unwrap();
    assert!(reports[0].converged);
    assert_eq!(reports[0].values.len(), 64);
    assert!(reports[0].values.iter().all(|v| v.is_finite()));
}

#[test]
fn build_fold_job_comes_after_its_frame_job() {
    let mut fold_data = value_data(5);
    fold_data.normal = table(7, &[&[1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0]]);
    let fold = mesh_job(
        1,
        "fold",
        3,
        weights(0.0, 1.0, 1.0),
        fold_data,
        Some(fold_job()),
    );
    let frame = mesh_job(0, "frame", 3, weights(0.0, 1.0, 1.0), value_data(20), None);
    // Input order: the fold job first.
    let (_, reports) = model(vec![None, None])
        .build_features(vec![fold, frame], vec![], 1, factory())
        .unwrap();
    let got: Vec<Target> = reports.iter().map(|r| r.target.clone()).collect();
    assert_eq!(got, vec![Target::Feature(0), Target::Feature(1)]);
}

#[test]
fn build_warm_start_on_equal_digest() {
    let job = || mesh_job(0, "mesh", 3, weights(0.0, 1.0, 1.0), value_data(20), None);
    let (m, first) = model(vec![None])
        .build_features(vec![job()], vec![], 1, factory())
        .unwrap();
    assert!(!first[0].warm_start);
    let (_, second) = m.build_features(vec![job()], vec![], 1, factory()).unwrap();
    assert!(second[0].warm_start);
}
