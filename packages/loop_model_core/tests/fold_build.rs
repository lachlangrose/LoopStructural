//! Tests of fold geometry (`geometry_*`), the build of mesh jobs (`build_*`) and the build of
//! fold frames and folded features by the engine (`s5_*`, spec 025).

use loop_common_core::bbox::BoundingBox;
use loop_common_core::error::CoreError;
use loop_common_core::factory::MethodFactory;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::SettingValue;
use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_common_core::transform::RigidTransform;
use loop_interpolation_core::StandardFactory;
use loop_model_core::fault::{BlockSettings, Extension, FaultChain, GridField};
use loop_model_core::mesh::search::Search;
use loop_model_core::model::build::{
    Alignment, Data, FeatureShell, FoldJob, FoldWeights, Inputs, Job, MeshJob, MeshWeights,
    NativeBuildError, Pairs, Reference, Rows, SampleRule, Table, Target,
};
use loop_model_core::model::fold::{
    FoldAxis, FoldSpec, RotationProfile, deformed_orientation, fold_norm_target,
};
use loop_model_core::model::mesh_extra::{FaceQuadrature, MeshExtra, RecipeFaces};
use loop_model_core::model::{Feature, ModelSnapshot};
use std::sync::Arc;

#[cfg(feature = "recipe")]
pub mod common;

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

fn model(features: Vec<Option<Arc<Feature>>>) -> ModelSnapshot {
    ModelSnapshot {
        chain: empty_chain(),
        features,
        groups: Arc::new(vec![]),
        bounds: BoundingBox {
            origin: [-5.0; 3],
            maximum: [5.0; 3],
        },
        basement: None,
        frame_directions: Default::default(),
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
        data: values.into(),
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
fn plane_frame_model() -> ModelSnapshot {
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
        deformed_orientation(&plane_frame_model(), &constant_axis_fold(), &POINTS, 1).unwrap();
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
    let (_, _, dgz) = deformed_orientation(&plane_frame_model(), &f, &POINTS, 1).unwrap();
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
    let (t, w) = fold_norm_target(&m, &f, &n, 1.0, Alignment::None, 1).unwrap();
    assert_eq!((t, w.len()), (1.0, 0));
    let (t, w) = fold_norm_target(&m, &f, &n, 1.0, Alignment::Warn, 1).unwrap();
    assert_eq!(t, 1.0);
    assert_eq!(w, vec![WARNING.to_string()]);
    let (t, w) = fold_norm_target(&m, &f, &n, 1.0, Alignment::Correct, 1).unwrap();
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
    )
    .unwrap();
    assert_eq!((t, w.len()), (1.0, 0));
}

// ---- build ----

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
    Arc::new(StandardFactory)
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
        distance: None,
    }
}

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

// ---- local and world frames ----

/// A local frame with an origin that is not zero: a rotation about z and then about x.
fn tilted() -> RigidTransform {
    let (s, c) = 0.6f64.sin_cos();
    let (t, d) = 2.6f64.sin_cos();
    let r = [[c, -s, 0.0], [d * s, d * c, -t], [t * s, t * c, d]];
    RigidTransform::new([10.0, -4.0, 3.0], r).unwrap()
}

/// A feature on the local grid [-5, 5]^3 of the frame `tilted`, with node values `f(local)`.
fn tilted_feature(f: impl Fn(f64, f64, f64) -> f64) -> Option<Arc<Feature>> {
    let mut field = grid_field(f);
    field.frame = Some(tilted());
    Some(Arc::new(Feature {
        name: "frame".to_string(),
        field: loop_model_core::mesh::field::SupportField::Grid(field),
        order: vec![],
        regions: vec![],
    }))
}

/// The 8 local points near the corners of the mesh `[0, 3]^3`.
fn corner_points() -> Vec<[f64; 3]> {
    (0..8usize)
        .map(|c| std::array::from_fn(|a| if c >> a & 1 == 0 { 0.1 } else { 2.9 }))
        .collect()
}

/// A table with the rows `point, tail(point), 1.0`.
fn point_table(points: &[[f64; 3]], tail: impl Fn([f64; 3]) -> Vec<f64>) -> Table {
    let values: Vec<f64> = points
        .iter()
        .flat_map(|&p| [p.to_vec(), tail(p), vec![1.0]].concat())
        .collect();
    Table {
        cols: values.len() / points.len(),
        values,
    }
}

/// The recipe data of a split grid of 3 x 3 x 3 cells of size 1: the Python search and the
/// faces of the mesh, with 3 quadrature points of weight 1/6 on each face.
fn grid_extra(s: &TetraSupport) -> MeshExtra {
    let search = match s.order() {
        Order::P1 => p1_search(3),
        // One bucket that holds all elements.
        Order::P2 => Search::Buckets {
            origin: [0.0; 3],
            nsteps: [2; 3],
            step_vector: [3.0; 3],
            starts: vec![0, s.n_elements() as u32],
            items: (0..s.n_elements() as u32).collect(),
        },
    };
    let f = s.faces();
    let points: Vec<f64> = f
        .nodes
        .iter()
        .flat_map(|t| {
            let x = t.map(|n| s.nodes()[n as usize]);
            [[4.0, 1.0, 1.0], [1.0, 4.0, 1.0], [1.0, 1.0, 4.0]]
                .into_iter()
                .flat_map(move |w| {
                    (0..3).map(move |k| (w[0] * x[0][k] + w[1] * x[1][k] + w[2] * x[2][k]) / 6.0)
                })
        })
        .collect();
    MeshExtra {
        search: Arc::new(search),
        faces: Some(RecipeFaces {
            pairs: f.pairs.clone(),
            nodes: f.nodes.clone(),
            normals: f.normals.clone(),
            quadrature: Some(FaceQuadrature {
                per_face: 3,
                weights: vec![1.0 / 6.0; points.len() / 3],
                points,
            }),
        }),
    }
}

/// Build one mesh job of `order` in the frame `tilted`. Check that the node values are
/// `field(local node)`. Return the warnings.
fn check_tilted_build(
    order: Order,
    features: Vec<Option<Arc<Feature>>>,
    weights: MeshWeights,
    data: Data,
    fold: Option<FoldJob>,
    field: impl Fn([f64; 3]) -> f64,
) -> Vec<String> {
    let target = features.len();
    let support = TetraSupport::from_grid(
        &StructuredGrid3D::new([0.0; 3], [4; 3], [1.0; 3]),
        order,
        Some(tilted()),
    )
    .expect("valid mesh");
    let mut job = mesh_job(target, "tilted", 1, weights, data, fold);
    job.frame = Some(tilted());
    job.data_restored = false;
    job.inputs.settings = vec![("tol".to_string(), SettingValue::Float(1e-12))];
    let mesh = job.mesh.as_mut().unwrap();
    mesh.extra = grid_extra(&support);
    mesh.support = Arc::new(support.clone());
    let mut features = features;
    features.push(None);
    let (_, reports) = model(features)
        .build_features(vec![job], vec![], 1, factory())
        .unwrap();
    assert!(reports[0].converged, "{order:?}: {:?}", reports[0].warnings);
    assert_eq!(reports[0].values.len(), support.nodes().len());
    let error = reports[0]
        .values
        .iter()
        .zip(support.nodes())
        .map(|(v, &p)| (v - field(p)).abs())
        .fold(0.0, f64::max);
    assert!(error < 1e-5, "{order:?}: the largest error is {error}");
    reports[0].warnings.clone()
}

fn all_weights() -> MeshWeights {
    MeshWeights {
        gpw: 1.0,
        tpw: 1.0,
        steepness: 0.01,
        ..weights(0.1, 1.0, 1.0)
    }
}

/// The data of a mesh job are in the local frame: the field is the linear field of the data.
#[test]
fn build_data_in_a_tilted_frame_gives_the_local_field() {
    const G: [f64; 3] = [2.0, -1.0, 0.5];
    let field = |p: [f64; 3]| 1.0 + G[0] * p[0] + G[1] * p[1] + G[2] * p[2];
    let points = corner_points();
    let data = Data {
        value: point_table(&points, |p| vec![field(p)]),
        normal: point_table(&points[..2], |_| G.to_vec()),
        gradient: point_table(&points[2..4], |_| G.to_vec()),
        // The vector is orthogonal to `G`.
        tangent: point_table(&points[4..6], |_| vec![1.0, 2.0, 0.0]),
        ..Data::default()
    };
    for order in [Order::P1, Order::P2] {
        check_tilted_build(order, vec![], all_weights(), data.clone(), None, field);
    }
}

/// The fold vectors are world vectors and the normal data are local. The normal data have
/// almost no weight: the fold constraints give the gradient. The fold has an inverted `dgz`,
/// so the sign of the field is correct only if the alignment sees the world normals.
#[test]
fn build_fold_in_a_tilted_frame_gives_the_local_field() {
    const TARGET: f64 = 2.0;
    let frame_features = || {
        vec![
            tilted_feature(|x, y, _| x + 0.5 * y),
            tilted_feature(|_, _, z| z),
        ]
    };
    let geometry = FoldSpec {
        frame: [Reference::Feature(0), Reference::Feature(1)],
        scale: [1.0, 1.0],
        axis: FoldAxis::Constant(tilted().vector_to_world([0.0, 1.0, 0.0])),
        // A constant limb angle: the fold directions are the same at all points.
        limb: RotationProfile::Fourier {
            c0: 0.3,
            c1: 0.0,
            c2: 0.0,
            w: 4.0,
        },
        invert_norm: true,
    };
    let at = tilted().to_world([1.0; 3]);
    let (dir, _, _) = deformed_orientation(&model(frame_features()), &geometry, &[at], 1).unwrap();
    let dir = tilted().vector_to_local(dir[0]);
    // The gradient is orthogonal to the fold axis (y) and to the fold direction.
    let g = [-TARGET * dir[2] / dir[0], 0.0, TARGET];
    let field = move |p: [f64; 3]| 1.0 + g[0] * p[0] + g[2] * p[2];
    let points = corner_points();
    let data = Data {
        value: point_table(&points[..1], |p| vec![field(p)]),
        normal: point_table(&points, |_| g.to_vec()),
        ..Data::default()
    };
    let fold = FoldJob {
        geometry,
        weights: FoldWeights {
            orientation: Some(1.0),
            axis: Some(1.0),
            normalisation: Some(1.0),
            norm: TARGET,
            regularisation: Some([0.1; 3]),
            alignment: Alignment::Correct,
            sample_rule: SampleRule::Gauss4,
        },
    };
    let weights = MeshWeights {
        npw: 1e-6,
        ..all_weights()
    };
    for order in [Order::P1, Order::P2] {
        let warnings = check_tilted_build(
            order,
            frame_features(),
            weights.clone(),
            data.clone(),
            Some(fold.clone()),
            field,
        );
        assert!(
            warnings.iter().any(|w| w.starts_with("Auto-correcting")),
            "{order:?}: {warnings:?}"
        );
        assert!(
            !warnings.iter().any(|w| w.starts_with("Dropped")),
            "{order:?}: {warnings:?}"
        );
    }
}

// ---- recipe data of the mesh job ----

/// The recipe search finds the elements of the data. This search finds no point, so the job
/// has no rows. The search of the mesh would find all points.
#[test]
fn build_mesh_job_uses_the_recipe_search() {
    let mut job = mesh_job(0, "mesh", 3, weights(0.0, 1.0, 1.0), value_data(20), None);
    job.mesh.as_mut().unwrap().extra.search = Arc::new(Search::Cells {
        origin: [100.0; 3],
        nsteps_cells: [3; 3],
        step_vector: [1.0; 3],
    });
    let error = model(vec![None])
        .build_features(vec![job], vec![], 1, factory())
        .err();
    assert!(
        matches!(
            error,
            Some(NativeBuildError::Solve {
                source: CoreError::NoConstraints,
                ..
            })
        ),
        "{error:?}"
    );
}

/// A mesh of 3 x 3 x 3 cells of `order` and its recipe data.
fn grid_mesh(order: Order) -> (TetraSupport, MeshExtra) {
    let grid = StructuredGrid3D::new([0.0; 3], [4; 3], [1.0; 3]);
    let support = TetraSupport::from_grid(&grid, order, None).expect("valid mesh");
    let extra = grid_extra(&support);
    (support, extra)
}

/// The node values of a job with `cgw > 0` and data of a field that is not linear. A linear
/// field has no edge jump, so the faces would have no effect.
fn solve_curved(support: &TetraSupport, extra: MeshExtra) -> Vec<f64> {
    let mut data = value_data(20);
    for r in data.value.values.as_chunks_mut::<5>().0 {
        r[3] = r[0] * r[1] + r[2] * r[2];
    }
    let mut job = mesh_job(0, "mesh", 3, weights(0.1, 1.0, 1.0), data, None);
    job.inputs.settings = vec![("tol".to_string(), SettingValue::Float(1e-12))];
    let mesh = job.mesh.as_mut().unwrap();
    mesh.support = Arc::new(support.clone());
    mesh.extra = extra;
    let (_, mut reports) = model(vec![None])
        .build_features(vec![job], vec![], 1, factory())
        .unwrap();
    assert!(reports[0].converged, "{:?}", reports[0].warnings);
    reports.remove(0).values
}

/// The edge-jump rows are on the recipe faces: half of the faces of the mesh gives another
/// solution.
#[test]
fn build_mesh_job_uses_the_recipe_faces() {
    let (support, mut extra) = grid_mesh(Order::P1);
    extra.faces.as_mut().unwrap().quadrature = None;
    let all = solve_curved(&support, extra.clone());
    let faces = extra.faces.as_mut().unwrap();
    let half = faces.pairs.len() / 2;
    faces.pairs.truncate(half);
    faces.nodes.truncate(half);
    faces.normals.truncate(half);
    let some = solve_curved(&support, extra);
    assert!(!near(&all, &some, 1e-3));
}

/// The P2 edge-jump rows use the recipe quadrature: other weights give another solution. The
/// first solve has the weights that the mesh method uses without a recipe quadrature.
#[test]
fn build_mesh_job_uses_the_recipe_quadrature() {
    let (support, mut extra) = grid_mesh(Order::P2);
    let same = solve_curved(&support, extra.clone());
    let faces = extra.faces.as_mut().unwrap();
    let weights = &mut faces.quadrature.as_mut().unwrap().weights;
    // 10 times the weight on the first half of the points.
    let half = weights.len() / 2;
    for w in &mut weights[..half] {
        *w *= 10.0;
    }
    let other = solve_curved(&support, extra);
    assert!(!near(&same, &other, 1e-3));
}

// ---- the build of fold frames and folded features (spec 025, S5) ----

/// The base model `fold()` is the geometry of `an_fold` (`tests/model_golden/analytic.py`):
/// the box is 0..1000, 0..1000, 0..500. The fold frame `s1` (FDI) has the coordinate 0 `x - 500`
/// and the normal `(0, 1, 0)` for the coordinate 1. The folded foliation `s0` (DFI) has 3
/// layers with the height `z0 + 50 sin(2 pi x / 500)`. The foliation `g` (FDI) is flat.
#[cfg(feature = "recipe")]
mod s5 {
    use super::common::recipe_text_raw;
    use super::{FoldJob, Job, SampleRule, near};
    use loop_common_core::error::CoreError;
    use loop_common_core::factory::{MethodFactory, SupportSpec};
    use loop_common_core::interpolator::Interpolator;
    use loop_interpolation_core::StandardFactory;
    use loop_model_core::api::{LoadOptions, Model, UpdateReport};
    use loop_model_core::data::{CellValue, DataTarget};
    use loop_model_core::edit::{Edit, RowEdit, SettingsBlock};
    use loop_model_core::error::ModelError;
    use loop_model_core::{AxisSource, ProfileSource};
    use serde_json::{Value, json};
    use std::f64::consts::TAU;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    const AMP: f64 = 50.0;
    const WL: f64 = 500.0;
    const LEVELS: [f64; 3] = [150.0, 250.0, 350.0];
    const YS: [f64; 5] = [100.0, 300.0, 500.0, 700.0, 900.0];

    /// The 10 points of the frame checks, inside the data.
    const POINTS: [[f64; 3]; 10] = [
        [100.0, 100.0, 250.0],
        [300.0, 200.0, 100.0],
        [500.0, 500.0, 250.0],
        [700.0, 800.0, 400.0],
        [900.0, 900.0, 250.0],
        [200.0, 700.0, 300.0],
        [400.0, 300.0, 150.0],
        [600.0, 100.0, 350.0],
        [800.0, 600.0, 200.0],
        [500.0, 900.0, 250.0],
    ];

    /// A factory that calls the real methods until it is armed, and panics after that. The
    /// instructions must not call it.
    struct SwitchFactory {
        armed: Arc<AtomicBool>,
    }

    impl MethodFactory for SwitchFactory {
        fn create(
            &self,
            method: &str,
            spec: &SupportSpec,
        ) -> Result<Box<dyn Interpolator>, CoreError> {
            if self.armed.load(Ordering::SeqCst) {
                panic!("the instructions called the method factory for {method}");
            }
            StandardFactory.create(method, spec)
        }
    }

    fn options() -> LoadOptions {
        LoadOptions {
            solved_fields: false,
            threads: 1,
        }
    }

    fn try_engine(root: &Value) -> Result<Model, ModelError> {
        Model::from_recipe_str(
            &root.to_string(),
            true,
            None,
            Arc::new(StandardFactory),
            options(),
        )
    }

    fn engine(root: &Value) -> Model {
        try_engine(root).expect("engine")
    }

    /// An engine that has done its update.
    fn updated(root: &Value) -> (Model, UpdateReport) {
        let mut engine = engine(root);
        let report = engine.update().expect("update");
        (engine, report)
    }

    // ---- data ----

    fn inline(columns: &[&str], rows: Vec<Value>) -> Value {
        json!({"kind": "inline", "dataframe": {"columns": columns, "data": rows}})
    }

    const FRAME_COLUMNS: [&str; 8] = ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"];
    const FOLD_COLUMNS: [&str; 7] = ["X", "Y", "Z", "val", "vx", "vy", "vz"];

    fn xs() -> Vec<f64> {
        (1..10).map(|i| 100.0 * i as f64).collect()
    }

    fn wave(x: f64) -> f64 {
        (TAU / WL * x).sin()
    }

    /// The rows of the fold frame: the value `x - 500` and the normals of the coordinates 0
    /// and 1.
    fn frame_rows() -> Vec<Value> {
        let mut points = Vec::new();
        for x in xs() {
            for y in YS {
                points.push([x, y, 250.0]);
            }
        }
        let mut rows: Vec<Value> = points
            .iter()
            .map(|p| json!([p[0], p[1], p[2], p[0] - 500.0, null, null, null, 0]))
            .collect();
        for p in points.iter().step_by(9) {
            rows.push(json!([p[0], p[1], p[2], null, 1, 0, 0, 0]));
        }
        for p in points.iter().step_by(9) {
            rows.push(json!([p[0], p[1], p[2], null, 0, 1, 0, 1]));
        }
        rows
    }

    /// The rows of a folded layer set: the value is `z0 - offset`. With `coord`, each row has
    /// the coordinate (8 columns).
    fn fold_rows(offset: f64, normals: bool, coord: Option<u8>) -> Vec<Value> {
        let tail = |mut row: Vec<Value>| {
            if let Some(c) = coord {
                row.push(json!(c));
            }
            Value::Array(row)
        };
        let mut rows = Vec::new();
        for z0 in LEVELS {
            for x in xs() {
                for y in YS {
                    let z = z0 + AMP * wave(x);
                    rows.push(tail(vec![
                        json!(x),
                        json!(y),
                        json!(z),
                        json!(z0 - offset),
                        Value::Null,
                        Value::Null,
                        Value::Null,
                    ]));
                }
            }
        }
        if normals {
            let k = TAU / WL;
            for x in xs() {
                for y in YS {
                    let n = [-AMP * k * (k * x).cos(), 0.0, 1.0];
                    let l = (n[0] * n[0] + n[2] * n[2]).sqrt();
                    rows.push(tail(vec![
                        json!(x),
                        json!(y),
                        json!(250.0 + AMP * wave(x)),
                        Value::Null,
                        json!(n[0] / l),
                        json!(0.0),
                        json!(n[2] / l),
                    ]));
                }
            }
        }
        rows
    }

    /// Flat layers with the normal `(0, 0, 1)`: the angles of the limb are all 0.
    fn flat_fold_rows() -> Vec<Value> {
        let mut rows = Vec::new();
        for z0 in LEVELS {
            for x in xs() {
                for y in YS {
                    rows.push(json!([x, y, z0, z0 - 250.0, null, null, null]));
                }
            }
        }
        for x in xs() {
            for y in YS {
                rows.push(json!([x, y, 250.0, null, 0, 0, 1]));
            }
        }
        rows
    }

    // ---- entries ----

    fn frame_entry(name: &str) -> Value {
        json!({
            "kind": "fold_frame",
            "name": name,
            "settings": {"nelements": 4000, "interpolatortype": "FDI"},
            "data_source": inline(&FRAME_COLUMNS, frame_rows()),
        })
    }

    fn folded_settings() -> Value {
        json!({
            "fold_axis": [0, -1, 0],
            "limb_wl": WL,
            "limb_calculate_wavelength": false,
            "nelements": 8000,
            "interpolatortype": "DFI",
        })
    }

    fn folded_entry(name: &str, frame: &str) -> Value {
        json!({
            "kind": "folded_foliation",
            "name": name,
            "fold_frame": frame,
            "settings": folded_settings(),
            "data_source": inline(&FOLD_COLUMNS, fold_rows(250.0, true, None)),
        })
    }

    /// A folded fold frame: the data of the coordinate 0 are the folded layers, the
    /// coordinate 1 has the normal `(0, 1, 0)`.
    fn folded_frame_entry(name: &str, frame: &str) -> Value {
        let mut rows = fold_rows(250.0, true, Some(0));
        for y in YS {
            rows.push(json!([500.0, y, 250.0, null, 0, 1, 0, 1]));
        }
        json!({
            "kind": "folded_fold_frame",
            "name": name,
            "fold_frame": frame,
            "settings": folded_settings(),
            "data_source": inline(&FRAME_COLUMNS, rows),
        })
    }

    fn flat_entry(name: &str) -> Value {
        let mut rows = Vec::new();
        for x in [100.0, 500.0, 900.0] {
            for y in [100.0, 500.0, 900.0] {
                for z in [100.0, 250.0, 400.0] {
                    rows.push(json!([x, y, z, z, null, null, null]));
                    rows.push(json!([x, y, z, null, 0, 0, 1]));
                }
            }
        }
        json!({
            "kind": "foliation",
            "name": name,
            "settings": {"nelements": 1000, "interpolatortype": "FDI"},
            "data_source": inline(&FOLD_COLUMNS, rows),
        })
    }

    fn recipe_of(entries: &[Value]) -> Value {
        let texts: Vec<String> = entries.iter().map(Value::to_string).collect();
        let mut root: Value = serde_json::from_str(&recipe_text_raw(&texts)).expect("recipe");
        root["model"]["bounding_box"]["maximum"] = json!([1000, 1000, 500]);
        root["model"]["frame_model"] = json!("scalar");
        root
    }

    fn fold_root() -> Value {
        recipe_of(&[folded_entry("s0", "s1"), frame_entry("s1"), flat_entry("g")])
    }

    /// The base model: `s0` is declared before its fold frame `s1`.
    fn fold() -> String {
        fold_root().to_string()
    }

    // ---- changes of a recipe ----

    fn entry<'a>(root: &'a mut Value, name: &str) -> &'a mut Value {
        root["model"]["features"]
            .as_array_mut()
            .expect("features")
            .iter_mut()
            .find(|f| f["name"] == name)
            .unwrap_or_else(|| panic!("the feature {name}"))
    }

    fn merge(target: &mut Value, keys: Value) {
        let map = target.as_object_mut().expect("object");
        for (key, item) in keys.as_object().expect("keys") {
            map.insert(key.clone(), item.clone());
        }
    }

    /// The recipe with more settings of the feature `name`.
    fn with_settings(mut root: Value, name: &str, keys: Value) -> Value {
        let e = entry(&mut root, name);
        if e.get("settings").is_none() {
            e["settings"] = json!({});
        }
        merge(&mut e["settings"], keys);
        root
    }

    /// The recipe without the setting `key` of the feature `name`.
    fn without_setting(mut root: Value, name: &str, key: &str) -> Value {
        entry(&mut root, name)["settings"]
            .as_object_mut()
            .expect("settings")
            .remove(key);
        root
    }

    /// The recipe with more keys in the entry `name`.
    fn with_keys(mut root: Value, name: &str, keys: Value) -> Value {
        merge(entry(&mut root, name), keys);
        root
    }

    // ---- checks ----

    fn flat(points: &[[f64; 3]]) -> Vec<f64> {
        points.iter().flatten().copied().collect()
    }

    fn mesh_fold(job: &Job) -> &FoldJob {
        job.mesh
            .as_ref()
            .expect("a mesh job")
            .fold
            .as_ref()
            .expect("a fold job")
    }

    fn expect_instructions<T: std::fmt::Debug>(
        result: Result<T, ModelError>,
        feature: &str,
        text: &str,
    ) {
        match result {
            Err(ModelError::Instructions { feature: f, reason }) => {
                assert_eq!(f, feature, "{reason}");
                assert!(reason.contains(text), "{reason}");
            }
            other => panic!("Instructions for {feature} is expected, found {other:?}"),
        }
    }

    // ---- story 1 ----

    /// Scenario 1, FR-001: the frame is the analytic frame and `s1` is built before `s0`.
    #[test]
    fn s5_the_frame_is_the_analytic_frame_and_is_built_first() {
        let (engine, report) = updated(&fold_root());
        let at = |name: &str| report.built.iter().position(|n| n == name);
        assert!(
            at("s1").is_some() && at("s0").is_some(),
            "{:?}",
            report.built
        );
        assert!(at("s1") < at("s0"), "{:?}", report.built);

        let points = flat(&POINTS);
        let c0 = engine.evaluate_fold_frame("s1", 0, &points).expect("c0");
        let c1 = engine.evaluate_fold_frame("s1", 1, &points).expect("c1");
        // The coordinate 1 has normal rows only: its constant is free. Compare the
        // differences to the first point.
        for (i, p) in POINTS.iter().enumerate() {
            assert!(
                (c0[i] - (p[0] - 500.0)).abs() <= 1e-2 * 1000.0,
                "c0 at {p:?}: {}",
                c0[i]
            );
            let got = c1[i] - c1[0];
            let want = p[1] - POINTS[0][1];
            assert!((got - want).abs() <= 1e-2 * 1000.0, "c1 at {p:?}: {got}");
        }
    }

    /// Scenario 2: the instructions have the weights of the recipe. The default is 10.
    #[test]
    fn s5_fold_instructions_have_the_weights_of_the_recipe() {
        let (engine, _) = updated(&fold_root());
        let fold = engine.fold_instructions("s0").expect("instructions");
        assert_eq!(fold.jobs.len(), 1);
        assert_eq!(mesh_fold(&fold.jobs[0]).weights.orientation, Some(10.0));

        let root = with_settings(
            fold_root(),
            "s0",
            json!({"fold_weights": {"fold_orientation": 5}}),
        );
        let (engine, _) = updated(&root);
        let fold = engine.fold_instructions("s0").expect("instructions");
        assert_eq!(mesh_fold(&fold.jobs[0]).weights.orientation, Some(5.0));
        let report = fold.fold.expect("the fold of s0");
        assert_eq!(
            (report.feature.as_str(), report.frame.as_str()),
            ("s0", "s1")
        );
    }

    /// Scenario 7: the instructions of a fold frame and of a folded foliation solve nothing.
    #[test]
    fn s5_instructions_run_no_solve() {
        let armed = Arc::new(AtomicBool::new(false));
        let factory = Arc::new(SwitchFactory {
            armed: armed.clone(),
        });
        let mut engine =
            Model::from_recipe_str(&fold(), true, None, factory, options()).expect("engine");
        engine.update().expect("update");
        armed.store(true, Ordering::SeqCst);

        let frame = engine.fold_instructions("s1").expect("frame instructions");
        assert_eq!(frame.jobs.len(), 3);
        assert!(frame.fold.is_none());
        let folded = engine.fold_instructions("s0").expect("fold instructions");
        assert_eq!(folded.jobs.len(), 1);
        assert!(folded.fold.is_some());
    }

    /// The jobs of a fold frame: 3 jobs with no fold. The jobs of a folded foliation: 1 mesh
    /// job with a fold.
    #[test]
    fn s5_the_jobs_of_a_frame_and_of_a_fold() {
        let (engine, _) = updated(&fold_root());
        let frame = engine.fold_instructions("s1").expect("frame");
        let names: Vec<&str> = frame.jobs.iter().map(|j| j.name.as_str()).collect();
        assert_eq!(names, vec!["s1__0", "s1__1", "s1__2"]);
        assert!(frame.jobs.iter().all(|j| j.mesh.is_none()));
        let folded = engine.fold_instructions("s0").expect("fold");
        assert_eq!(folded.jobs[0].name, "s0");
        assert!(folded.jobs[0].mesh.is_some());
    }

    /// The error cases of the 3 public methods.
    #[test]
    fn s5_the_methods_name_their_errors() {
        let mut engine = engine(&fold_root());
        // Before the update, the frame is not built.
        expect_instructions(engine.fold_instructions("s0"), "s0", "s1");
        expect_instructions(engine.fold_report("s0"), "s0", "update");
        engine.update().expect("update");
        assert!(matches!(
            engine.fold_instructions("g"),
            Err(ModelError::UnsupportedEvents { .. })
        ));
        assert!(matches!(
            engine.fold_report("g"),
            Err(ModelError::UnsupportedEvents { .. })
        ));
        assert!(matches!(
            engine.fold_instructions("nothing"),
            Err(ModelError::UnknownFeature { .. })
        ));
        assert!(engine.evaluate_fold_frame("s1", 3, &[1.0; 3]).is_err());
        assert!(engine.evaluate_fold_frame("g", 0, &[1.0; 3]).is_err());
    }

    /// A fold frame is the only name that `evaluate_fold_frame` accepts, with a folded fold
    /// frame. A folded foliation gives `UnsupportedEvents`, as `fold_report` does for a frame.
    #[test]
    fn s5_evaluate_fold_frame_refuses_a_folded_foliation() {
        let (engine, _) = updated(&fold_root());
        assert!(matches!(
            engine.evaluate_fold_frame("s0", 0, &[1.0; 3]),
            Err(ModelError::UnsupportedEvents { .. })
        ));
        assert!(
            engine
                .evaluate_fold_frame("s1", 0, &[500.0, 500.0, 250.0])
                .is_ok()
        );
    }

    /// A folded function builds on a mesh whatever its type. A group in interfaces mode
    /// blocks it with no type as it does with `DFI`.
    #[test]
    fn s5_a_folded_function_with_no_type_is_a_mesh_function_in_interfaces_mode() {
        let blocked = |type_key: Option<&str>| {
            let mut folded = folded_entry("s0", "s1");
            folded.as_object_mut().expect("entry").remove("data_source");
            match type_key {
                Some(t) => folded["settings"]["interpolatortype"] = json!(t),
                None => {
                    folded["settings"]
                        .as_object_mut()
                        .expect("settings")
                        .remove("interpolatortype");
                }
            }
            let mut root = recipe_of(&[folded, frame_entry("s1")]);
            let mut rows = Vec::new();
            for (kind, z) in [("base", 300.0), ("top", 500.0)] {
                for x in [100.0, 500.0, 900.0] {
                    rows.push(json!(["p", kind, x, 500.0, z, null, null, null]));
                }
            }
            for x in [100.0, 500.0, 900.0] {
                rows.push(json!(["p", "orientation", x, 500.0, 400.0, 0, 0, 1]));
            }
            let columns = ["unit", "kind", "X", "Y", "Z", "vx", "vy", "vz"];
            let model = &mut root["model"];
            model["history"] = json!([
                {"kind": "unit", "name": "p",
                 "group": {"name": "m", "feature": "s0", "mode": "interfaces"}},
                {"kind": "unit", "name": "q"},
            ]);
            model["data_source"] = inline(&columns, rows);
            let (_, report) = updated(&root);
            report.blocked
        };
        let dfi = blocked(Some("DFI"));
        assert!(dfi.contains(&"s0".to_string()), "{dfi:?}");
        assert_eq!(blocked(None), dfi);
    }

    /// Scenario 3: `av_fold_axis` gives the mean of the lineations of the data.
    #[test]
    fn s5_the_mean_lineation_is_the_axis() {
        let root = without_setting(fold_root(), "s0", "fold_axis");
        let root = with_settings(root, "s0", json!({"av_fold_axis": true}));
        let (engine, _) = updated(&root);
        // The lineation is `unit(g x n)` for the gradient `g = (1, 0, 0)` of the coordinate 0
        // and the unit normal `n` of each normal row.
        let mut sum = [0.0; 3];
        let mut count = 0.0;
        for row in fold_rows(250.0, true, None) {
            let n: Vec<f64> = (4..7).filter_map(|i| row[i].as_f64()).collect();
            if n.len() == 3 {
                let line = [0.0, -n[2], n[1]];
                let l = (line[1] * line[1] + line[2] * line[2]).sqrt();
                for a in 0..3 {
                    sum[a] += line[a] / l;
                }
                count += 1.0;
            }
        }
        let want = sum.map(|s| s / count);
        match engine.fold_report("s0").expect("report").axis {
            AxisSource::MeanLineation(axis) => {
                assert!(near(&axis, &want, 2e-2), "{axis:?} against {want:?}")
            }
            other => panic!("MeanLineation is expected, found {other:?}"),
        }
    }

    /// Scenario 4: with no axis, the axis is a fitted rotation profile.
    #[test]
    fn s5_no_axis_gives_a_fitted_rotation_profile() {
        let root = without_setting(fold_root(), "s0", "fold_axis");
        let root = with_settings(
            root,
            "s0",
            json!({"axis_wl": WL, "axis_calculate_wavelength": false}),
        );
        let (engine, _) = updated(&root);
        let report = engine.fold_report("s0").expect("report");
        match report.axis {
            AxisSource::Rotation(profile) => {
                assert!(matches!(profile.source, ProfileSource::Fitted { .. }));
                assert!(!profile.angles.is_empty());
                assert_eq!(profile.angles.len(), profile.coordinate.len());
            }
            other => panic!("Rotation is expected, found {other:?}"),
        }
        assert!(matches!(report.limb.source, ProfileSource::Fitted { .. }));
    }

    /// A given axis is in the report and the limb is fitted.
    #[test]
    fn s5_a_given_axis_is_in_the_report() {
        let (engine, _) = updated(&fold_root());
        let report = engine.fold_report("s0").expect("report");
        assert_eq!(report.axis, AxisSource::Given([0.0, -1.0, 0.0]));
        assert!(!report.invert_norm);
        assert!(matches!(report.limb.source, ProfileSource::Fitted { .. }));
        assert_eq!(report.limb.angles.len(), report.limb.coordinate.len());
    }

    // ---- scenario 5: the method ----

    /// P2Fold builds with the 2 sample rules and the instructions have the rule.
    #[test]
    fn s5_p2fold_builds_with_both_sample_rules() {
        for (key, rule) in [
            ("centroid", SampleRule::Centroid),
            ("gauss4", SampleRule::Gauss4),
        ] {
            let root = with_settings(
                fold_root(),
                "s0",
                json!({
                    "interpolatortype": "P2Fold",
                    "nelements": 1500,
                    "fold_weights": {"sample_rule": key},
                }),
            );
            let (engine, report) = updated(&root);
            assert!(report.built.contains(&"s0".to_string()), "{key}");
            let fold = engine.fold_instructions("s0").expect("instructions");
            assert_eq!(mesh_fold(&fold.jobs[0]).weights.sample_rule, rule);
        }
    }

    /// FR-004: `DFI` builds. `FDI` gives the warning of the method change and builds as `DFI`.
    #[test]
    fn s5_fdi_gives_the_method_change_warning() {
        let (engine, _) = updated(&fold_root());
        let fold = engine.fold_instructions("s0").expect("instructions");
        assert!(fold.warnings.is_empty(), "{:?}", fold.warnings);

        let root = with_settings(fold_root(), "s0", json!({"interpolatortype": "FDI"}));
        let (engine, report) = updated(&root);
        assert!(report.built.contains(&"s0".to_string()));
        let fold = engine.fold_instructions("s0").expect("instructions");
        assert!(fold.jobs[0].mesh.is_some(), "the job is a mesh job");
        assert!(
            fold.warnings.iter().any(|w| w.contains("FDI")),
            "{:?}",
            fold.warnings
        );
        assert!(
            report.warnings.iter().any(|w| w.contains("FDI")),
            "{:?}",
            report.warnings
        );
    }

    /// FR-004: `P1_CN` gives `Instructions` that names `s0` and `P1_CN`.
    #[test]
    fn s5_p1_cn_is_an_instructions_error() {
        let (mut engine, _) = updated(&fold_root());
        engine
            .edit(Edit::Setting {
                feature: "s0".into(),
                block: SettingsBlock::Main,
                key: "interpolatortype".into(),
                value: Some(json!("P1_CN")),
            })
            .expect("edit");
        expect_instructions(engine.fold_instructions("s0"), "s0", "P1_CN");
    }

    /// Edge case: the data of `s0` are far outside the support of the frame `s1`. The frame
    /// has no valid value at the data points: `Instructions` names the frame and the
    /// coordinate.
    #[test]
    fn s5_a_frame_with_no_value_at_the_data_is_an_instructions_error() {
        let root = fold_root();
        let rows: Vec<f64> = root["model"]["features"]
            .as_array()
            .expect("features")
            .iter()
            .find(|f| f["name"] == "s0")
            .expect("s0")["data_source"]["dataframe"]["data"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|row| row[0].as_f64().expect("x"))
            .collect();
        let (mut engine, _) = updated(&root);
        for (row, x) in rows.into_iter().enumerate() {
            engine
                .edit(Edit::Data {
                    target: DataTarget::Feature("s0".into()),
                    rows: RowEdit::Set {
                        row,
                        column: "X".into(),
                        value: CellValue::Float(x + 50_000.0),
                    },
                })
                .expect("edit");
        }
        expect_instructions(
            engine.fold_instructions("s0"),
            "s0",
            "the fold frame s1 coordinate 0 has no valid value at the data points",
        );
    }

    // ---- scenario 6: ids ----

    /// A model where `s0` is the function of a group of 2 units. The boundary of the units is
    /// the height 250 of the unfolded layers.
    fn group_root() -> Value {
        let mut s0 = folded_entry("s0", "s1");
        s0.as_object_mut().expect("entry").remove("data_source");
        let mut root = recipe_of(&[s0, frame_entry("s1"), flat_entry("g")]);
        root["model"]["history"] = json!([
            {"kind": "unit", "name": "lower", "id": 1, "group": {"feature": "s0"}},
            {"kind": "unit", "name": "upper", "id": 2},
        ]);
        let mut rows = Vec::new();
        for row in fold_rows(0.0, true, None) {
            let r = row.as_array().expect("row");
            let kind = if r[3].is_null() {
                "orientation"
            } else {
                "value"
            };
            rows.push(json!([
                "lower", kind, r[0], r[1], r[2], r[3], r[4], r[5], r[6], null
            ]));
        }
        rows.push(json!([
            "lower",
            "thickness",
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            250.0
        ]));
        root["model"]["data_source"] = inline(
            &[
                "unit",
                "kind",
                "X",
                "Y",
                "Z",
                "val",
                "vx",
                "vy",
                "vz",
                "thickness",
            ],
            rows,
        );
        root
    }

    /// The boundary of the 2 units is `250 + 50 sin(2 pi x / 500)`. Each point is 60 m or more
    /// from it, so the ids do not depend on the error of the solve.
    #[test]
    fn s5_the_folded_group_gives_the_stated_ids() {
        let (engine, report) = updated(&group_root());
        assert!(
            report.built.contains(&"s0".to_string()),
            "{:?}",
            report.built
        );
        let points = [
            [100.0, 500.0, 235.0],
            [100.0, 500.0, 360.0],
            [300.0, 500.0, 160.0],
            [300.0, 500.0, 280.0],
            [500.0, 500.0, 190.0],
            [500.0, 500.0, 310.0],
            [700.0, 500.0, 215.0],
            [700.0, 500.0, 340.0],
            [900.0, 500.0, 140.0],
            [900.0, 500.0, 265.0],
        ];
        let ids = engine.evaluate_ids(&flat(&points)).expect("ids");
        assert_eq!(ids, vec![1, 2, 1, 2, 1, 2, 1, 2, 1, 2]);
    }

    // ---- scenario 8: positional blocks ----

    /// FR-019: a foliation with a `fold` block gives the same instructions as the folded
    /// foliation.
    #[test]
    fn s5_a_foliation_with_a_fold_block_has_the_same_instructions() {
        let (engine, _) = updated(&fold_root());
        let want = engine.fold_instructions("s0").expect("folded foliation");

        let mut as_foliation = folded_entry("s0", "s1");
        let mut fold_settings = as_foliation["settings"].take();
        // The `fold` block has the keys of `FoldSettings`; the scalar settings stay in the
        // settings of the foliation.
        let fold_object = fold_settings.as_object_mut().expect("settings");
        fold_object.remove("nelements");
        fold_object.remove("interpolatortype");
        let object = as_foliation.as_object_mut().expect("entry");
        object.remove("fold_frame");
        object.insert("kind".into(), json!("foliation"));
        object.insert(
            "fold".into(),
            json!({"fold_frame": "s1", "settings": fold_settings}),
        );
        object.insert(
            "settings".into(),
            json!({"nelements": 8000, "interpolatortype": "DFI"}),
        );
        let mut root = fold_root();
        *entry(&mut root, "s0") = as_foliation;
        let (engine, report) = updated(&root);
        assert!(
            report.built.contains(&"s0".to_string()),
            "{:?}",
            report.built
        );
        let got = engine
            .fold_instructions("s0")
            .expect("foliation with a fold");
        assert_eq!(format!("{:?}", got.jobs), format!("{:?}", want.jobs));
        assert_eq!(got.fold, want.fold);
        assert_eq!(got.warnings, want.warnings);
    }

    /// FR-019: a foliation with a `frame` block is blocked.
    #[test]
    fn s5_a_foliation_with_a_frame_block_is_blocked() {
        let mut as_foliation = folded_entry("s0", "s1");
        let mut fold_settings = as_foliation["settings"].take();
        // The `fold` block has the keys of `FoldSettings`; the scalar settings stay in the
        // settings of the foliation.
        let fold_object = fold_settings.as_object_mut().expect("settings");
        fold_object.remove("nelements");
        fold_object.remove("interpolatortype");
        let object = as_foliation.as_object_mut().expect("entry");
        object.remove("fold_frame");
        object.insert("kind".into(), json!("foliation"));
        object.insert(
            "fold".into(),
            json!({"fold_frame": "s1", "settings": fold_settings}),
        );
        object.insert("frame".into(), json!({}));
        object.insert(
            "settings".into(),
            json!({"nelements": 8000, "interpolatortype": "DFI"}),
        );
        let mut root = fold_root();
        *entry(&mut root, "s0") = as_foliation;
        let (engine, report) = updated(&root);
        assert!(
            report.blocked.contains(&"s0".to_string()),
            "{:?}",
            report.blocked
        );
        assert!(matches!(
            engine.fold_instructions("s0"),
            Err(ModelError::Blocked { .. })
        ));
    }

    // ---- story 4: chains ----

    fn chain_root() -> Value {
        recipe_of(&[
            folded_entry("s0", "s1"),
            folded_frame_entry("s1", "s2"),
            frame_entry("s2"),
        ])
    }

    /// Story 4: a folded fold frame `s1` folded by `s2`, and `s0` folded by `s1`.
    #[test]
    fn s5_a_folded_fold_frame_is_built_between_its_frame_and_its_fold() {
        let (engine, report) = updated(&chain_root());
        assert_eq!(report.built, vec!["s2", "s1", "s0"]);
        let jobs = engine.fold_instructions("s1").expect("instructions").jobs;
        let names: Vec<&str> = jobs.iter().map(|j| j.name.as_str()).collect();
        assert_eq!(names, vec!["s1__0", "s1__1", "s1__2"]);
        assert!(jobs[0].mesh.as_ref().is_some_and(|m| m.fold.is_some()));
        assert!(jobs[1].mesh.is_none() && jobs[2].mesh.is_none());
        assert!(engine.fold_report("s1").is_ok());
        assert!(engine.fold_report("s0").is_ok());
    }

    /// OP4: a fold frame can have `solver: lu`. A foliation with `lu` is an error.
    #[test]
    fn s5_the_lu_solver_is_for_fold_frames_only() {
        let root = with_settings(fold_root(), "s1", json!({"solver": "lu"}));
        let (_, report) = updated(&root);
        assert!(
            report.built.contains(&"s1".to_string()),
            "{:?}",
            report.built
        );

        let root = with_settings(fold_root(), "g", json!({"solver": "lu"}));
        let engine = engine(&root);
        expect_instructions(engine.instructions("g"), "g", "lu");
    }

    // ---- story 5: other methods and coordinate 2 ----

    fn check_frame(engine: &Model) {
        let points = flat(&POINTS);
        let c0 = engine.evaluate_fold_frame("s1", 0, &points).expect("c0");
        for (i, p) in POINTS.iter().enumerate() {
            assert!(
                (c0[i] - (p[0] - 500.0)).abs() <= 1e-2 * 1000.0,
                "c0 at {p:?}: {}",
                c0[i]
            );
        }
    }

    #[test]
    fn s5_a_pli_frame_is_the_analytic_frame() {
        let root = with_settings(
            fold_root(),
            "s1",
            json!({"interpolatortype": "PLI", "nelements": 3000}),
        );
        let (engine, report) = updated(&root);
        assert!(report.built.contains(&"s1".to_string()));
        check_frame(&engine);
    }

    #[test]
    fn s5_a_p2_frame_is_the_analytic_frame() {
        let root = with_settings(
            fold_root(),
            "s1",
            json!({"interpolatortype": "P2", "nelements": 1500}),
        );
        let (engine, report) = updated(&root);
        assert!(report.built.contains(&"s1".to_string()));
        check_frame(&engine);
    }

    /// A frame with no data for the coordinate 2 builds. The coordinate 2 is the zero field of
    /// spec 019 difference 6.
    #[test]
    fn s5_a_frame_with_no_coordinate_2_data_builds() {
        let (engine, _) = updated(&fold_root());
        let points = [
            [100.0, 100.0, 100.0],
            [900.0, 900.0, 100.0],
            [500.0, 300.0, 100.0],
            [500.0, 500.0, 400.0],
        ];
        let c2 = engine
            .evaluate_fold_frame("s1", 2, &flat(&points))
            .expect("c2");
        assert!(c2.iter().all(|v| v.is_finite()), "{c2:?}");
        assert!(c2.iter().all(|v| *v == 0.0), "{c2:?}");
    }

    // ---- support ----

    /// OP14: the support of `s0` is the model box grown by 0.1 and then by 0.2: the origin is
    /// -340 (not -100).
    #[test]
    fn s5_the_support_has_the_double_buffer() {
        let (engine, _) = updated(&fold_root());
        let fold = engine.fold_instructions("s0").expect("instructions");
        let mesh = fold.jobs[0].mesh.as_ref().expect("mesh job");
        let low = mesh
            .support
            .nodes()
            .iter()
            .map(|n| n[0])
            .fold(f64::INFINITY, f64::min);
        assert!((low + 340.0).abs() < 1e-6, "{low}");
    }

    // ---- edge cases ----

    /// `fold_normalisation: 0`: the normal rows are in the gradient table.
    #[test]
    fn s5_a_zero_normalisation_moves_the_normal_rows() {
        let (engine, _) = updated(&fold_root());
        let base = engine.fold_instructions("s0").expect("instructions");
        assert!(!base.jobs[0].data.normal.values.is_empty());

        let root = with_settings(
            fold_root(),
            "s0",
            json!({"fold_weights": {"fold_normalisation": 0}}),
        );
        let (engine, _) = updated(&root);
        let job = &engine.fold_instructions("s0").expect("instructions").jobs[0];
        assert!(job.data.normal.values.is_empty());
        assert!(!job.data.gradient.values.is_empty());
    }

    /// `dgz_alignment: correct` with inverted normals: the build has the warnings and inverts
    /// the target. The alignment is resolved at the build, not in the instructions. The fold
    /// report has only the setting `invert_fold_norm`, not the resolved target, so the test
    /// checks the solved field: the field of `correct` has the opposite sign of the field of
    /// `none`.
    #[test]
    fn s5_the_correct_alignment_inverts_the_target() {
        let grid: Vec<f64> = (0..5)
            .flat_map(|i| {
                (0..5)
                    .flat_map(move |j| [150.0 + 175.0 * i as f64, 150.0 + 175.0 * j as f64, 250.0])
            })
            .collect();
        let solved = |alignment: &str| -> (Vec<String>, Vec<f64>) {
            let root = with_settings(
                fold_root(),
                "s0",
                json!({"fold_axis": [0, -1, 0], "fold_weights": {"dgz_alignment": alignment}}),
            );
            let (engine, report) = updated(&root);
            let warnings = report
                .reports
                .iter()
                .flat_map(|r| r.warnings.clone())
                .collect();
            let values = engine.evaluate_feature("s0", &grid).expect("values");
            (warnings, values)
        };
        let has = |w: &[String], text: &str| w.iter().any(|x| x.contains(text));
        let (none, none_values) = solved("none");
        let (warn, _) = solved("warn");
        let (correct, correct_values) = solved("correct");
        assert!(!has(&none, "Detected dgz"), "{none:?}");
        assert!(
            has(&warn, "Detected dgz") && !has(&warn, "Auto-correcting"),
            "{warn:?}"
        );
        assert!(
            has(&correct, "Detected dgz") && has(&correct, "Auto-correcting"),
            "{correct:?}"
        );
        // The field of `correct` is the field of `none` with the opposite sign.
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for (a, b) in none_values.iter().zip(&correct_values) {
            assert!(a.is_finite() && b.is_finite());
            (ab, aa, bb) = (ab + a * b, aa + a * a, bb + b * b);
        }
        let correlation = ab / (aa * bb).sqrt();
        assert!(correlation < -0.9, "correlation {correlation}");
    }

    /// A weight key at the top level of the settings has no effect: a warning (OP5).
    #[test]
    fn s5_a_top_level_fold_weight_gives_a_warning() {
        let root = with_settings(fold_root(), "s0", json!({"fold_orientation": 5}));
        let (engine, _) = updated(&root);
        let fold = engine.fold_instructions("s0").expect("instructions");
        assert!(
            fold.warnings.iter().any(|w| w.contains("fold_orientation")),
            "{:?}",
            fold.warnings
        );
        assert_eq!(mesh_fold(&fold.jobs[0]).weights.orientation, Some(10.0));
    }

    /// FR-017: a `regions` entry on `s1` blocks `s1` and `s0`.
    #[test]
    fn s5_regions_on_the_frame_block_the_frame_and_its_fold() {
        let root = with_keys(
            fold_root(),
            "s1",
            json!({"regions": [{"feature": "g", "kind": "positive", "point": [500, 500, 250], "vector": [1, 0, 0]}]}),
        );
        let (engine, report) = updated(&root);
        assert_eq!(report.built, vec!["g"]);
        for name in ["s1", "s0"] {
            assert!(report.blocked.contains(&name.to_string()), "{name}");
        }
        assert!(matches!(
            engine.fold_instructions("s1"),
            Err(ModelError::Blocked { .. })
        ));
    }

    /// A fold frame is not a valid cut source: the feature that it cuts is blocked.
    #[test]
    fn s5_a_cut_by_a_fold_frame_is_blocked() {
        let root = with_keys(
            fold_root(),
            "g",
            json!({"cut_by": [{"feature": "s1", "keep": "above", "value": 0.0}]}),
        );
        let (_, report) = updated(&root);
        assert!(
            report.blocked.contains(&"g".to_string()),
            "{:?}",
            report.blocked
        );
    }

    /// A cycle of fold frames is an error of the load.
    #[test]
    fn s5_a_fold_cycle_is_a_load_error() {
        let root = recipe_of(&[
            folded_frame_entry("s1", "s2"),
            folded_frame_entry("s2", "s1"),
        ]);
        assert!(try_engine(&root).is_err());
    }

    /// A point outside the mesh of `s0` has no value.
    #[test]
    fn s5_a_point_outside_the_mesh_is_nan() {
        let (engine, _) = updated(&fold_root());
        let values = engine
            .evaluate_feature("s0", &[5000.0, 5000.0, 5000.0, 500.0, 500.0, 250.0])
            .expect("values");
        assert!(values[0].is_nan());
        assert!(values[1].is_finite());
    }

    /// Flat layers have no S-variogram peak. The wavelength guess is that of Python: 2 x the
    /// range of the limb coordinate (Python: `SVariogram(x, 0).find_wavelengths()` gives
    /// 1600 for the range 800), so the fit runs and there is no error.
    #[test]
    fn s5_flat_layers_use_the_python_wavelength_guess() {
        let mut root = without_setting(fold_root(), "s0", "limb_wl");
        root = without_setting(root, "s0", "limb_calculate_wavelength");
        entry(&mut root, "s0")["data_source"] = inline(&FOLD_COLUMNS, flat_fold_rows());
        let (engine, _) = updated(&root);
        assert!(engine.fold_instructions("s0").is_ok());
        let report = engine.fold_report("s0").expect("report");
        let coordinate = &report.limb.coordinate;
        let low = coordinate.iter().copied().fold(f64::INFINITY, f64::min);
        let high = coordinate.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let guess = report
            .limb
            .svariogram
            .as_ref()
            .expect("the S-variogram")
            .wavelengths[0];
        assert!(guess > 0.0);
        assert!(
            (guess - 2.0 * (high - low)).abs() < 1e-6,
            "{guess} for the range {}",
            high - low
        );
    }

    /// No orientation data for the fit with a wavelength: a warning, and the first guess is
    /// kept.
    #[test]
    fn s5_no_data_for_the_fit_keeps_the_guess_with_a_warning() {
        let mut root = fold_root();
        let rows: Vec<Value> = fold_rows(250.0, false, None);
        entry(&mut root, "s0")["data_source"] = inline(&FOLD_COLUMNS, rows);
        let (engine, _) = updated(&root);
        let fold = engine.fold_instructions("s0").expect("instructions");
        assert!(
            fold.warnings
                .iter()
                .any(|w| w.contains("first guess is kept")),
            "{:?}",
            fold.warnings
        );
    }
}
