//! Tests of fold geometry (`geometry_*`) and the build of mesh jobs (`build_*`).

use loop_common_core::bbox::BoundingBox;
use loop_common_core::factory::MethodFactory;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::SettingValue;
use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_common_core::transform::RigidTransform;
use loop_interpolation_core::StandardFactory;
use loop_model_core::fault::{BlockSettings, Extension, FaultChain, GridField};
use loop_model_core::mesh::search::Search;
use loop_model_core::model::build::{
    Alignment, Data, FeatureShell, FoldJob, FoldWeights, Inputs, Job, MeshJob, MeshWeights, Pairs,
    Reference, Rows, SampleRule, Table, Target,
};
use loop_model_core::model::fold::{
    FoldAxis, FoldSpec, RotationProfile, deformed_orientation, fold_norm_target,
};
use loop_model_core::model::mesh_extra::{FaceQuadrature, MeshExtra, RecipeFaces};
use loop_model_core::model::{Feature, ModelSnapshot};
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
    let (dir, _, _) = deformed_orientation(&model(frame_features()), &geometry, &[at], 1);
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
        .err()
        .map(|e| format!("{e:?}"));
    assert!(
        error.as_ref().is_some_and(|e| e.contains("no constraints")),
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
