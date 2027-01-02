//! Element search and shared face data that the caller gives to a mesh method
//! (`SupportSpec::TetraWith`).

use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{
    ElementSearch, FaceQuadrature, Faces, Location, MeshOverrides, Order, Orientation, TetraSupport,
};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::{DroppedCount, SolveReport};
use loop_common_core::support_constraint::SupportConstraint;
use loop_interpolation_core::StandardFactory;
use loop_interpolation_core::mesh_method::MeshMethod;

/// Reference coordinates `(r, s)` of the default quadrature points on a face.
const FACE_POINTS: [(f64, f64); 3] = [
    (1.0 / 6.0, 1.0 / 6.0),
    (2.0 / 3.0, 1.0 / 6.0),
    (1.0 / 6.0, 2.0 / 3.0),
];

/// Two tetrahedra with the shared face of the nodes 1, 2 and 3.
fn two_tets() -> Arc<TetraSupport> {
    let nodes = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
    ];
    let elements = vec![0, 1, 2, 3, 4, 3, 2, 1];
    let mesh = TetraSupport::new(Order::P1, nodes, elements, None, Orientation::Any, None);
    Arc::new(mesh.expect("a mesh"))
}

/// A mesh of 3x3x3 cells on the unit cube.
fn cube(order: Order) -> Arc<TetraSupport> {
    let grid = StructuredGrid3D::new([0.0; 3], [4; 3], [1.0 / 3.0; 3]);
    Arc::new(TetraSupport::from_grid(&grid, order, None).expect("a mesh"))
}

/// A search that gives the same element for each point. The coordinates that it gives are
/// wrong: the method must compute them from the point.
#[derive(Debug)]
struct Always(usize);

impl ElementSearch for Always {
    fn locate(&self, _: &TetraSupport, _: [f64; 3]) -> Option<Location> {
        Some(Location {
            element: self.0,
            bary: [f64::NAN; 4],
        })
    }
}

/// A search that finds no point.
#[derive(Debug)]
struct Never;

impl ElementSearch for Never {
    fn locate(&self, _: &TetraSupport, _: [f64; 3]) -> Option<Location> {
        None
    }
}

/// The search of the common mesh (for a mesh with no frame).
#[derive(Debug)]
struct Common;

impl ElementSearch for Common {
    fn locate(&self, mesh: &TetraSupport, p: [f64; 3]) -> Option<Location> {
        mesh.locate(p)
    }
}

/// A vector that changes with the position.
struct Turning;

impl VectorEvaluator for Turning {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [1.0, p[0], p[1] + 0.5])
            .collect()
    }
}

fn method(mesh: &Arc<TetraSupport>, overrides: MeshOverrides) -> MeshMethod {
    let m = match mesh.order() {
        Order::P1 => MeshMethod::new_pli(mesh.clone()),
        Order::P2 => MeshMethod::new_p2(mesh.clone()),
    };
    let mut m = m
        .expect("a method")
        .with_overrides(overrides)
        .expect("good overrides");
    m.set_setting(setting::TOL, SettingValue::Float(1e-12))
        .expect("a setting");
    m.set_setting(setting::MAX_ITER, SettingValue::Int(20_000))
        .expect("a setting");
    m
}

fn searching(search: impl ElementSearch + 'static) -> MeshOverrides {
    MeshOverrides {
        search: Some(Arc::new(search)),
        ..MeshOverrides::default()
    }
}

/// The default face quadrature of the common mesh, with the same weight at each point.
fn quadrature(mesh: &TetraSupport, weight: impl Fn(usize) -> f64) -> FaceQuadrature {
    let mut points = vec![];
    for nodes in &mesh.faces().nodes {
        let x = nodes.map(|n| mesh.nodes()[n as usize]);
        for (r, s) in FACE_POINTS {
            let w = [1.0 - r - s, r, s];
            points.extend((0..3).map(|k| w[0] * x[0][k] + w[1] * x[1][k] + w[2] * x[2][k]));
        }
    }
    let weights = (0..points.len() / 3).map(weight).collect();
    FaceQuadrature {
        per_face: 3,
        points,
        weights,
    }
}

/// All the shared face data of the common mesh.
fn common_faces(mesh: &TetraSupport) -> MeshOverrides {
    MeshOverrides {
        search: None,
        faces: Some(mesh.faces().clone()),
        quadrature: Some(quadrature(mesh, |_| 1.0 / 6.0)),
    }
}

fn no_faces() -> MeshOverrides {
    MeshOverrides {
        faces: Some(Faces {
            pairs: vec![],
            nodes: vec![],
            normals: vec![],
        }),
        ..MeshOverrides::default()
    }
}

fn value(points: &[[f64; 3]], values: &[f64]) -> Observation {
    Observation::Value {
        points: points.concat(),
        values: values.to_vec(),
        weights: vec![1.0; values.len()],
    }
}

/// Solve data that a linear field cannot fit, with a directional regularisation. The problem
/// has no bound: CG gets close to the exact solution, ADMM stops much earlier.
fn solve_curved(mut m: MeshMethod) -> (Vec<f64>, SolveReport) {
    let points = [
        [0.1, 0.2, 0.3],
        [0.8, 0.2, 0.1],
        [0.5, 0.9, 0.4],
        [0.3, 0.6, 0.8],
        [0.9, 0.8, 0.9],
        [0.2, 0.9, 0.9],
    ];
    m.add_observation(value(&points, &[0.0, 1.0, -1.0, 2.0, 0.5, -0.5]))
        .expect("values");
    m.add_support_constraint(SupportConstraint::DirectionalRegularisation {
        directions: Arc::new(Turning),
        weight: 0.3,
    })
    .expect("a support constraint");
    let report = m.solve().expect("a solution");
    (m.values().to_vec(), report)
}

fn difference(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

#[test]
fn the_search_selects_the_element_of_a_point_on_a_shared_face() {
    let mesh = two_tets();
    let on_face = [1.0 / 3.0; 3];
    for (element, own, other) in [(0, 0, 4), (1, 4, 0)] {
        let mut m = method(&mesh, searching(Always(element)));
        m.set_setting(setting::REGULARISATION, SettingValue::Float(0.0))
            .expect("a setting");
        m.add_observation(Observation::Normal {
            points: on_face.to_vec(),
            vectors: vec![1.0, 2.0, 3.0],
            weights: vec![1.0],
        })
        .expect("a normal");
        m.solve().expect("a solution");
        let u = m.values();
        // Only the nodes of the selected element are in the rows.
        assert_eq!(u[other], 0.0, "element {element}: {u:?}");
        assert!(u[own].abs() > 0.1, "element {element}: {u:?}");
        let g = m.evaluate_gradient(&on_face).expect("a gradient");
        assert!(difference(&g, &[1.0, 2.0, 3.0]) < 1e-4, "{g:?}");
    }
}

#[test]
fn the_shape_functions_come_from_the_point() {
    let mesh = two_tets();
    // The point is in element 0. The search selects element 1, which does not hold it.
    let p = [0.1, 0.1, 0.1];
    let mut m = method(&mesh, searching(Always(1)));
    m.set_setting(setting::REGULARISATION, SettingValue::Float(0.0))
        .expect("a setting");
    m.add_observation(value(&[p], &[2.0])).expect("a value");
    m.solve().expect("a solution");
    assert_eq!(m.values()[0], 0.0);
    assert!(m.values()[4].abs() > 0.1);
    assert!((m.evaluate(&p).expect("a value")[0] - 2.0).abs() < 1e-4);
}

#[test]
fn bounds_and_evaluation_use_the_search() {
    let mesh = two_tets();
    for overrides in [searching(Never), searching(Always(2))] {
        let mut m = method(&mesh, overrides);
        m.add_observation(value(&[[0.1, 0.1, 0.1]], &[1.0]))
            .expect("a value");
        m.add_observation(Observation::ValueBound {
            points: vec![0.1, 0.1, 0.1],
            lower: vec![0.0],
            upper: vec![1.0],
            weights: vec![1.0],
        })
        .expect("a bound");
        let report = m.solve().expect("a solution");
        let dropped = |kind: ObservationKind| DroppedCount {
            constraint: kind.into(),
            count: 1,
        };
        assert_eq!(
            report.dropped,
            [
                dropped(ObservationKind::Value),
                dropped(ObservationKind::ValueBound)
            ],
            "{report:?}"
        );
        assert!(m.evaluate(&[0.1, 0.1, 0.1]).expect("a value")[0].is_nan());
        let g = m.evaluate_gradient(&[0.1, 0.1, 0.1]).expect("a gradient");
        assert!(g.iter().all(|x| x.is_nan()));
    }
}

#[test]
fn overrides_equal_to_the_common_mesh_do_not_change_the_solution() {
    for order in [Order::P1, Order::P2] {
        let mesh = cube(order);
        let (plain, plain_report) = solve_curved(method(&mesh, MeshOverrides::default()));
        let overrides = MeshOverrides {
            search: Some(Arc::new(Common)),
            ..common_faces(&mesh)
        };
        let (with, report) = solve_curved(method(&mesh, overrides));
        assert!(difference(&plain, &with) < 1e-6, "{order:?}");
        assert_eq!(plain_report.warnings, report.warnings);
        assert_eq!(plain_report.dropped, report.dropped);
    }
}

#[test]
fn the_faces_change_the_regularisation_and_the_part_warnings() {
    for order in [Order::P1, Order::P2] {
        let mesh = cube(order);
        let (plain, plain_report) = solve_curved(method(&mesh, MeshOverrides::default()));
        let (with, report) = solve_curved(method(&mesh, no_faces()));
        assert!(difference(&plain, &with) > 1e-3, "{order:?}");
        assert!(
            !plain_report
                .warnings
                .iter()
                .any(|w| w.contains("mesh part"))
        );
        // With no shared face, each element is a part. Some elements have no data.
        assert!(
            report.warnings.iter().any(|w| w.contains("mesh part")),
            "{:?}",
            report.warnings
        );
    }
}

#[test]
fn the_face_normals_change_the_solution() {
    let mesh = cube(Order::P1);
    let (plain, _) = solve_curved(method(&mesh, MeshOverrides::default()));
    let mut faces = mesh.faces().clone();
    for n in &mut faces.normals {
        *n = [n[0], 0.0, 0.0];
    }
    let overrides = MeshOverrides {
        faces: Some(faces),
        ..MeshOverrides::default()
    };
    let (with, _) = solve_curved(method(&mesh, overrides));
    assert!(difference(&plain, &with) > 1e-3);
}

#[test]
fn faces_without_a_quadrature_use_the_default_face_points() {
    let mesh = cube(Order::P2);
    let (plain, _) = solve_curved(method(&mesh, MeshOverrides::default()));
    let overrides = MeshOverrides {
        faces: Some(mesh.faces().clone()),
        ..MeshOverrides::default()
    };
    let (with, _) = solve_curved(method(&mesh, overrides));
    assert!(difference(&plain, &with) < 1e-6);
}

#[test]
fn each_quadrature_point_has_its_own_weight() {
    let mesh = cube(Order::P2);
    let (plain, _) = solve_curved(method(&mesh, MeshOverrides::default()));
    let overrides = MeshOverrides {
        quadrature: Some(quadrature(&mesh, |i| (1 + i % 3) as f64)),
        ..common_faces(&mesh)
    };
    let (with, _) = solve_curved(method(&mesh, overrides));
    assert!(difference(&plain, &with) > 1e-3);
}

#[test]
fn the_factory_gives_the_overrides_to_the_method() {
    let mesh = two_tets();
    let support = SupportSpec::TetraWith {
        mesh: mesh.clone(),
        overrides: searching(Never),
    };
    let mut m = StandardFactory.create("pli", &support).expect("a method");
    m.add_observation(value(&[[0.1, 0.1, 0.1]], &[1.0]))
        .expect("a value");
    let report = m.solve().expect("a solution");
    assert_eq!(report.dropped.len(), 1);
    assert!(matches!(
        StandardFactory.create("p2", &support),
        Err(CoreError::UnsupportedSetting { .. })
    ));
}

#[test]
fn bad_override_data_is_an_error() {
    let mesh = two_tets();
    let good = common_faces(&mesh);
    let faces = good.faces.clone().expect("faces");
    let q = good.quadrature.clone().expect("a quadrature");
    let with_faces = |f: &dyn Fn(&mut Faces)| {
        let mut faces = faces.clone();
        f(&mut faces);
        MeshOverrides {
            faces: Some(faces),
            ..MeshOverrides::default()
        }
    };
    let with_quadrature = |f: &dyn Fn(&mut FaceQuadrature)| {
        let mut o = good.clone();
        f(o.quadrature.as_mut().expect("a quadrature"));
        o
    };
    let bad = [
        with_faces(&|f| f.pairs.push([0, 1])),
        with_faces(&|f| f.nodes.clear()),
        with_faces(&|f| f.normals.clear()),
        with_faces(&|f| f.pairs[0][0] = 2),
        with_faces(&|f| f.pairs[0][1] = u32::MAX),
        with_faces(&|f| f.nodes[0][2] = 5),
        with_quadrature(&|q| {
            q.points.pop();
        }),
        with_quadrature(&|q| {
            q.weights.pop();
        }),
        with_quadrature(&|q| q.per_face = 2),
        with_quadrature(&|q| q.per_face = usize::MAX),
        MeshOverrides {
            quadrature: Some(q),
            ..MeshOverrides::default()
        },
    ];
    for (i, overrides) in bad.into_iter().enumerate() {
        let support = SupportSpec::TetraWith {
            mesh: mesh.clone(),
            overrides,
        };
        match StandardFactory.create("pli", &support).err() {
            Some(CoreError::InvalidInput { constraint, .. }) => {
                assert_eq!(constraint, "support", "case {i}")
            }
            other => panic!("case {i}: {other:?}"),
        }
    }
}
