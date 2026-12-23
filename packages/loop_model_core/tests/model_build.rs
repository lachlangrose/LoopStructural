//! Tests of the native model build on hand-built models and jobs.

use loop_common_core::bbox::BoundingBox;
use loop_common_core::factory::MethodFactory;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::support_constraint::SupportConstraint;
use loop_common_core::transform::RigidTransform;
use loop_interpolation_core::fdi_method::Factory;
use loop_model_core::fault::profile::{Profile, Profile1};
use loop_model_core::fault::{
    BlockSettings, Extension, Fault, FaultChain, GridField, Region, Side,
};
use loop_model_core::mesh::field::SupportField;
use loop_model_core::model::build::{
    BuildReport, Data, Equality, FaultShell, FeatureShell, Inputs, Job, NativeBuildError,
    Orthogonal, Pairs, Reference, Rows, Table, Target,
};
use loop_model_core::model::constraints::{
    GradientCache, orthogonal_rows, orthogonal_rows_cached, splay_constraint,
};
use loop_model_core::model::restore_data::{
    gradient_from_tetrahedron, regular_tetrahedron, restore_data,
};
use loop_model_core::model::{Feature, ModelSnapshot};
use std::sync::Arc;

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

fn fault(x0: f64, gx: Profile1, displacement: f64, steps: usize) -> Fault {
    Fault {
        frame: [
            grid_field(|x, _, _| x - x0).into(),
            grid_field(|_, y, _| y).into(),
            grid_field(|_, _, z| z).into(),
        ],
        cutters: vec![],
        regions: [vec![], vec![], vec![]],
        profile: Profile {
            scale: 1.0,
            gx,
            gy: Profile1::Ones,
            gz: Profile1::Ones,
        },
        displacement,
        steps,
        direction: None,
    }
}

fn chain(faults: Vec<Fault>) -> FaultChain {
    FaultChain {
        faults: faults.into_iter().map(Arc::new).collect(),
        block: BlockSettings {
            side_epsilon: 1e-9,
            extension: Extension::Smooth,
            exact: 0.25,
            limit: 0.5,
            step: 1e-3,
        },
    }
}

fn model(chain: FaultChain, features: Vec<Option<Arc<Feature>>>) -> ModelSnapshot {
    ModelSnapshot {
        chain,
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

fn near(a: &[f64], b: &[f64], tol: f64) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

/// The method factory of the tests.
fn factory() -> Arc<dyn MethodFactory> {
    Arc::new(Factory)
}

fn table(cols: usize, rows: &[&[f64]]) -> Table {
    Table {
        cols,
        values: rows.iter().flat_map(|r| r.iter().copied()).collect(),
    }
}

/// A job-grid with `n` nodes on each axis from 0, step 1.
fn small_grid(n: usize) -> StructuredGrid3D {
    StructuredGrid3D::new([0.0; 3], [n; 3], [1.0; 3])
}

fn empty_rows() -> Rows {
    Rows::default()
}

/// The solver inputs for `n` value rows with weight 1.
fn inputs(n: usize, regularisation: f64) -> Inputs {
    Inputs {
        value: Rows {
            rows: (0..n).collect(),
            weights: vec![1.0; n],
        },
        gradient: empty_rows(),
        normal: empty_rows(),
        tangent: empty_rows(),
        interface: None,
        value_bound: empty_rows(),
        pair_bound: Pairs::default(),
        regularisation: [regularisation; 6],
        border: [1.0; 3],
        directional: vec![],
        ridge_factor: None,
        settings: vec![],
    }
}

/// `n` value points that lie inside the grid of `small_grid(10)`.
fn value_data(n: usize) -> Data {
    let mut values = Vec::new();
    for i in 0..n {
        let t = i as f64;
        let (x, y, z) = (
            0.5 + (t * 3.7) % 8.0,
            0.5 + (t * 5.3) % 8.0,
            0.5 + (t * 7.1) % 8.0,
        );
        values.extend([x, y, z, x + 0.3 * (y * 0.7).sin() + 0.1 * z, 1.0]);
    }
    Data {
        value: Table { cols: 5, values },
        ..Data::default()
    }
}

fn job(target: Target, name: &str, grid: StructuredGrid3D, n: usize) -> Job {
    Job {
        target,
        name: name.to_string(),
        grid,
        frame: None,
        order: vec![],
        vector_order: vec![],
        data: value_data(n),
        inputs: inputs(n, 1.0),
        orthogonal: vec![],
        equality: vec![],
        warm_start: true,
        feature: Some(FeatureShell {
            order: vec![],
            regions: Vec::<Region>::new(),
        }),
        mesh: None,
        data_restored: false,
        distance: None,
    }
}

fn fault_shell(index: usize) -> FaultShell {
    FaultShell {
        index,
        cutters: vec![],
        regions: [vec![], vec![], vec![]],
        profile: Profile {
            scale: 1.0,
            gx: Profile1::Ones,
            gy: Profile1::Ones,
            gz: Profile1::Ones,
        },
        displacement: 1.0,
        steps: 1,
    }
}

fn report<'a>(reports: &'a [BuildReport], target: &Target) -> &'a BuildReport {
    reports.iter().find(|r| &r.target == target).unwrap()
}

#[test]
fn gradient_from_tetrahedron_is_exact_for_linear_function() {
    let g = [0.7, -1.3, 2.1];
    let p = [1.0, 2.0, 3.0];
    let t = regular_tetrahedron(p, 1.0);
    let v = t.map(|c| 4.0 + g[0] * c[0] + g[1] * c[1] + g[2] * c[2]);
    let r = gradient_from_tetrahedron(&t, v);
    assert!(near(&r, &g, 1e-12), "{r:?}");
}

fn mixed_data() -> Data {
    Data {
        value: table(5, &[&[1.0, 0.5, 0.25, 2.0, 1.0]]),
        gradient: table(7, &[&[1.0, 0.5, 0.25, 0.0, 0.0, 1.0, 1.0]]),
        normal: table(7, &[&[-2.0, 1.5, 0.75, 0.0, 1.0, 0.0, 0.5]]),
        tangent: table(7, &[&[3.0, -1.5, 0.0, 1.0, 0.0, 0.0, 1.0]]),
        interface: table(5, &[&[0.0, 0.0, 0.0, 1.0, 1.0]]),
        ..Data::default()
    }
}

fn tables(d: &Data) -> [&Table; 5] {
    [&d.value, &d.gradient, &d.normal, &d.tangent, &d.interface]
}

#[test]
fn restore_data_with_empty_chain_gives_input() {
    let c = chain(vec![]);
    let d = mixed_data();
    let r = restore_data(&c, &None, &[], &[], &d, 1);
    for (a, b) in tables(&r).iter().zip(tables(&d)) {
        assert_eq!(a.cols, b.cols);
        assert!(near(&a.values, &b.values, 1e-12), "{:?}", a.values);
    }
}

#[test]
fn restore_data_one_fault_follows_restore_and_tetra_rule() {
    let gx = Profile1::Composite {
        positive: Box::new(Profile1::Ones),
        negative: Box::new(Profile1::Zeros),
    };
    let c = chain(vec![fault(0.0, gx, 0.7, 3)]);
    let s = [Side::Free];
    let done = [false];
    let d = Data {
        value: table(
            5,
            &[&[1.0, 0.5, 0.25, 2.0, 1.0], &[-1.0, 0.5, 0.25, 2.0, 1.0]],
        ),
        gradient: table(7, &[&[0.2, 0.5, 0.25, 0.3, 0.4, 0.5, 1.0]]),
        ..Data::default()
    };
    let r = restore_data(&c, &None, &[0], &[0], &d, 1);
    // Points: the same as `chain.restore`.
    for i in 0..2 {
        let p = [
            d.value.values[5 * i],
            d.value.values[5 * i + 1],
            d.value.values[5 * i + 2],
        ];
        let e = c.restore(&[0], p, false, &s, &done);
        assert!(near(&r.value.values[5 * i..5 * i + 3], &e, 1e-12));
        assert_eq!(r.value.values[5 * i + 3], 2.0);
    }
    // Vector: the D3 rule with one fault.
    let g = &d.gradient.values;
    let (q, v) = ([g[0], g[1], g[2]], [g[3], g[4], g[5]]);
    let mut t = regular_tetrahedron(q, 1.0);
    let cs: [f64; 4] =
        std::array::from_fn(|i| (0..3).map(|k| (t[i][k] - q[k]) * v[k]).sum::<f64>());
    for corner in t.iter_mut() {
        *corner = c.apply(0, *corner, false, &s, &done);
    }
    let ev = gradient_from_tetrahedron(&t, cs);
    let eq = c.apply(0, q, false, &s, &done);
    assert!(near(&r.gradient.values[0..3], &eq, 1e-12));
    assert!(near(&r.gradient.values[3..6], &ev, 1e-12));
    assert_eq!(r.gradient.values[6], 1.0);
}

#[test]
fn jobs_run_in_dependency_order_and_a_cycle_is_an_error() {
    let m = model(chain(vec![]), vec![None]);
    let fault_job = |c: usize| {
        let mut j = job(
            Target::FaultMember {
                fault: 0,
                coordinate: c,
            },
            &format!("fault{c}"),
            small_grid(5),
            6,
        );
        j.feature = None;
        j
    };
    let mut b = job(Target::Feature(0), "B", small_grid(5), 6);
    b.order = vec![0];
    // Input order: B first, then the 3 members of fault 0.
    let jobs = vec![b, fault_job(0), fault_job(1), fault_job(2)];
    let (_, reports) = m
        .build_features(jobs, vec![fault_shell(0)], 1, factory())
        .unwrap();
    let got: Vec<Target> = reports.iter().map(|r| r.target.clone()).collect();
    let want = vec![
        Target::FaultMember {
            fault: 0,
            coordinate: 0,
        },
        Target::FaultMember {
            fault: 0,
            coordinate: 1,
        },
        Target::FaultMember {
            fault: 0,
            coordinate: 2,
        },
        Target::Feature(0),
    ];
    assert_eq!(got, want);

    // Two features that read each other.
    let m = model(chain(vec![]), vec![None, None]);
    let orth = |r: usize| Orthogonal {
        reference: Reference::Feature(r),
        points: vec![1.0, 1.0, 1.0],
        weight: 1.0,
        scale: 1.0,
    };
    let mut a = job(Target::Feature(0), "A", small_grid(5), 6);
    a.orthogonal = vec![orth(1)];
    let mut b = job(Target::Feature(1), "B", small_grid(5), 6);
    b.orthogonal = vec![orth(0)];
    match m.build_features(vec![a, b], vec![], 1, factory()) {
        Err(NativeBuildError::Cycle(names)) => {
            assert!(names.contains(&"A".to_string()) && names.contains(&"B".to_string()));
        }
        other => panic!("expected Cycle, got {:?}", other.map(|x| x.1.len())),
    }
}

#[test]
fn orthogonal_fault_reference_waits_for_all_members() {
    let m = model(chain(vec![]), vec![None]);
    let member = |c: usize| {
        let mut j = job(
            Target::FaultMember {
                fault: 0,
                coordinate: c,
            },
            &format!("fault{c}"),
            small_grid(5),
            6,
        );
        j.feature = None;
        j
    };
    let mut b = job(Target::Feature(0), "B", small_grid(5), 6);
    b.orthogonal = vec![Orthogonal {
        reference: Reference::FaultMember {
            fault: 0,
            coordinate: 0,
        },
        points: vec![1.0, 1.0, 1.0, 2.0, 1.5, 1.0],
        weight: 1.0,
        scale: 1.0,
    }];
    let plain = job(Target::Feature(0), "B", small_grid(5), 6);
    let run = |b: Job| {
        let jobs = vec![b, member(0), member(1), member(2)];
        m.build_features(jobs, vec![fault_shell(0)], 1, factory())
            .unwrap()
            .1
    };
    let reports = run(b);
    let fault_member = |c| Target::FaultMember {
        fault: 0,
        coordinate: c,
    };
    let got: Vec<Target> = reports.iter().map(|r| r.target.clone()).collect();
    assert_eq!(
        got,
        vec![
            fault_member(0),
            fault_member(1),
            fault_member(2),
            Target::Feature(0)
        ]
    );
    // The orthogonal rows are used: the field differs from the one without them.
    let with = &report(&reports, &Target::Feature(0)).values;
    let plain_reports = run(plain);
    let without = &report(&plain_reports, &Target::Feature(0)).values;
    assert!(!near(with, without, 1e-9));
}

#[test]
fn orthogonal_own_fault_reference_reads_the_built_member() {
    let m = model(chain(vec![]), vec![]);
    let member = |c: usize| {
        let mut j = job(
            Target::FaultMember {
                fault: 0,
                coordinate: c,
            },
            &format!("fault{c}"),
            small_grid(5),
            6,
        );
        j.feature = None;
        j
    };
    let run = |with_rows: bool| {
        let mut m1 = member(1);
        if with_rows {
            m1.orthogonal = vec![Orthogonal {
                reference: Reference::FaultMember {
                    fault: 0,
                    coordinate: 0,
                },
                points: vec![1.0, 1.0, 1.0, 2.0, 1.5, 1.0],
                weight: 1.0,
                scale: 1.0,
            }];
        }
        let jobs = vec![m1, member(2), member(0)];
        m.build_features(jobs, vec![fault_shell(0)], 1, factory())
            .unwrap()
            .1
    };
    let member1 = Target::FaultMember {
        fault: 0,
        coordinate: 1,
    };
    let reports = run(true);
    // Member 0 is built before member 1, which reads it.
    let pos = |c: usize| {
        reports
            .iter()
            .position(
                |r| matches!(r.target, Target::FaultMember { coordinate, .. } if coordinate == c),
            )
            .unwrap()
    };
    assert!(pos(0) < pos(1));
    assert!(reports.iter().all(|r| r.excluded.is_empty()));
    let with = &report(&reports, &member1).values;
    let plain = run(false);
    let without = &report(&plain, &member1).values;
    assert!(!near(with, without, 1e-9));
}

#[test]
fn warm_start_needs_equal_grid_and_saves_iterations() {
    let m0 = model(chain(vec![]), vec![None]);
    let t = Target::Feature(0);
    let first = job(t.clone(), "f", small_grid(10), 20);
    let (m1, r1) = m0
        .build_features(vec![first.clone()], vec![], 1, factory())
        .unwrap();
    assert!(!report(&r1, &t).warm_start);

    let mut again = first.clone();
    again.inputs = inputs(20, 1.1);
    let (_, warm) = m1
        .build_features(vec![again.clone()], vec![], 1, factory())
        .unwrap();
    let (_, fresh) = m0
        .build_features(vec![again.clone()], vec![], 1, factory())
        .unwrap();
    let (w, f) = (report(&warm, &t), report(&fresh, &t));
    assert!(w.warm_start && !f.warm_start);
    assert!(
        w.iterations < f.iterations,
        "{} {}",
        w.iterations,
        f.iterations
    );

    // A changed grid: no warm start even when the job asks for it.
    let mut other = again;
    other.grid = small_grid(11);
    let (_, r) = m1
        .build_features(vec![other], vec![], 1, factory())
        .unwrap();
    assert!(!report(&r, &t).warm_start);
}

#[test]
fn orthogonal_rows_carry_the_unit_reference_gradient() {
    // Plane field with gradient (1, 2, 0).
    let field = grid_field(|x, y, _| x + 2.0 * y);
    let f = Arc::new(Feature {
        name: "plane".into(),
        field: loop_model_core::mesh::field::SupportField::Grid(field),
        order: vec![],
        regions: vec![],
    });
    let m = model(chain(vec![]), vec![Some(f)]);
    let spec = Orthogonal {
        reference: Reference::Feature(0),
        points: vec![0.5, 0.5, 0.5, -2.0, 1.0, 3.0, 1.5, -3.5, 2.0],
        weight: 1.0,
        scale: 1.0,
    };
    // Tangent table: x y z vx vy vz w.
    let out = orthogonal_rows(&m, &None, &spec);
    assert_eq!(out.excluded, 0);
    let rows = out.rows;
    assert_eq!(rows.len(), 3 * 7);
    // Each row vector (vx, vy, vz) is the unit reference gradient, parallel to (1, 2, 0).
    for r in rows.chunks(7) {
        let (vx, vy, vz) = (r[3], r[4], r[5]);
        // Cross product of (vx, vy, vz) with (1, 2, 0) must vanish.
        let cross = [
            vy * 0.0 - vz * 2.0,
            vz * 1.0 - vx * 0.0,
            vx * 2.0 - vy * 1.0,
        ];
        for c in cross {
            assert!(c.abs() < 1e-12, "{r:?}");
        }
        let norm = (vx * vx + vy * vy + vz * vz).sqrt();
        assert!((norm - 1.0).abs() < 1e-12, "{r:?}");
    }
}

#[test]
fn orthogonal_rows_without_cutters_use_the_analytic_gradient() {
    // A rough field: the tetrahedron estimate differs from the grid gradient.
    let field = grid_field(|x, y, z| (x * x * x).sin() + y * y * z);
    let p = [0.3, 0.2, 0.4];
    let expect = field.gradient(p);
    let feat = Arc::new(Feature {
        name: "rough".into(),
        field: loop_model_core::mesh::field::SupportField::Grid(field),
        order: vec![],
        regions: vec![],
    });
    let m = model(chain(vec![]), vec![Some(feat)]);
    let spec = Orthogonal {
        reference: Reference::Feature(0),
        points: p.to_vec(),
        weight: 1.0,
        scale: 1.0,
    };
    let out = orthogonal_rows(&m, &None, &spec);
    assert_eq!(out.excluded, 0);
    let norm = expect.iter().map(|x| x * x).sum::<f64>().sqrt();
    let unit: Vec<f64> = expect.iter().map(|x| x / norm).collect();
    assert!(
        near(&out.rows[3..6], &unit, 1e-12),
        "{:?} {unit:?}",
        out.rows
    );
}

#[test]
fn splay_constraint_selects_the_nodes_on_the_low_side() {
    // Host fault 0 has frame[0] = x and frame[2] = z; fault 1 is a second fault.
    let c = chain(vec![
        fault(0.0, Profile1::Ones, 0.5, 1),
        fault(3.0, Profile1::Ones, 0.5, 1),
    ]);
    let m = model(c, vec![]);
    // Surface points: the first has the smallest |x|, so iv = 1. The median of z is 3 > iv.
    let spec = Equality {
        host: 0,
        host_name: "host".into(),
        scale: 2.0,
        weight: 0.5,
        surface_points: vec![[0.0, 0.0, 1.0], [0.1, 0.0, 3.0], [0.2, 0.0, 5.0]],
    };
    // The nodes of the grid [-5, 5]^3: the nodes with z < 1 (z = -5 .. 0) are in the region.
    let nodes: Vec<f64> = (0..N * N * N)
        .flat_map(|f| {
            [
                (f % N) as f64 - 5.0,
                ((f / N) % N) as f64 - 5.0,
                (f / (N * N)) as f64 - 5.0,
            ]
        })
        .collect();
    let Some(SupportConstraint::FixedValues {
        reference,
        scale,
        region,
        weight,
    }) = splay_constraint(&m, &spec)
    else {
        panic!("expected a fixed values constraint");
    };
    assert_eq!((scale, weight), (2.0, 0.5));
    let inside = region.contains(&nodes);
    assert_eq!(inside.iter().filter(|&&b| b).count(), 6 * 121);
    let values = reference.values(&nodes);
    for ((p, &i), v) in nodes.chunks(3).zip(&inside).zip(values) {
        assert_eq!(i, p[2] < 1.0);
        // The reference is the first frame coordinate of the host fault, here x.
        assert!((v - p[0]).abs() < 1e-12);
    }
    // Median equal to iv: no splay region.
    let same = Equality {
        surface_points: vec![[0.0, 0.0, 1.0], [0.1, 0.0, 1.0], [0.2, 0.0, 1.0]],
        ..spec
    };
    assert!(splay_constraint(&m, &same).is_none());
}

#[test]
fn failed_solve_leaves_the_model_unchanged() {
    let f = Arc::new(Feature {
        name: "old".into(),
        field: loop_model_core::mesh::field::SupportField::Grid(grid_field(|x, _, _| x)),
        order: vec![],
        regions: vec![],
    });
    let m = model(chain(vec![]), vec![Some(f.clone()), None]);
    let ok = job(Target::Feature(1), "ok", small_grid(5), 6);
    // No constraint rows: the solver gives an error.
    let mut bad = job(Target::Feature(0), "bad", small_grid(5), 0);
    bad.data = Data::default();
    match m.build_features(vec![ok, bad], vec![], 1, factory()) {
        Err(NativeBuildError::Solve { job, .. }) => assert_eq!(job, "bad"),
        other => panic!("expected Solve, got {:?}", other.map(|x| x.1.len())),
    }
    assert!(Arc::ptr_eq(m.features[0].as_ref().unwrap(), &f));
    assert!(m.features[1].is_none());
}

#[test]
fn new_feature_indices_extend_the_state() {
    let m = model(chain(vec![]), vec![None]);
    let (built, _) = m
        .build_features(
            vec![job(Target::Feature(1), "new", small_grid(5), 6)],
            vec![],
            1,
            factory(),
        )
        .unwrap();
    assert_eq!(built.features.len(), 2);
    assert!(built.features[1].is_some());
    assert_eq!(m.features.len(), 1);
    let gap = job(Target::Feature(2), "gap", small_grid(5), 6);
    assert!(matches!(
        m.build_features(vec![gap], vec![], 1, factory()),
        Err(NativeBuildError::Invalid { .. })
    ));
}

#[test]
fn own_unconformity_region_reads_the_new_field_and_others_stay() {
    let m = model(chain(vec![]), vec![None]);
    let known = grid_field(|x, _, _| x);
    let own = |values: Vec<f64>| Region::Unconformity {
        field: Arc::new(loop_model_core::mesh::field::SupportField::Grid(
            GridField {
                data: values.into(),
                ..known.clone()
            },
        )),
        faults: vec![],
        value: 0.0,
        sign: true,
    };
    let mut j = job(Target::Feature(0), "own", small_grid(5), 6);
    j.feature = Some(FeatureShell {
        order: vec![],
        regions: vec![own(vec![]), own(known.data.to_f64())],
    });
    let (built, _) = m.build_features(vec![j], vec![], 1, factory()).unwrap();
    let f = built.features[0].as_ref().unwrap();
    let field = |r: &Region| match r {
        Region::Unconformity { field, .. } => match field.as_ref() {
            loop_model_core::mesh::field::SupportField::Grid(g) => g.clone(),
            _ => unreachable!(),
        },
        _ => unreachable!(),
    };
    let (a, b) = (field(&f.regions[0]), field(&f.regions[1]));
    let loop_model_core::mesh::field::SupportField::Grid(fg) = &f.field else {
        unreachable!()
    };
    assert_eq!(a.data.to_f64(), fg.data.to_f64());
    assert_eq!(a.grid.nsteps, fg.grid.nsteps);
    assert_eq!(b.data.to_f64(), known.data.to_f64());
}

#[test]
fn orthogonal_rows_cache_gives_the_rows_without_cache() {
    // A faulted feature: the restore is cached for the 2nd and 3rd field with equal points.
    let c = chain(vec![fault(1.0, Profile1::Ones, 0.7, 2)]);
    let feat = |f: fn(f64, f64, f64) -> f64| {
        Some(Arc::new(Feature {
            name: "f".into(),
            field: loop_model_core::mesh::field::SupportField::Grid(grid_field(f)),
            order: vec![0],
            regions: vec![],
        }))
    };
    let m = model(
        c,
        vec![
            feat(|x, y, _| x + 2.0 * y),
            feat(|x, y, z| x * y + z),
            feat(|x, y, z| (x + z).sin() + y),
        ],
    );
    let spec = |i| Orthogonal {
        reference: Reference::Feature(i),
        points: vec![0.5, 0.5, 0.5, 2.0, 1.0, 3.0, 1.2, 3.5, 2.0],
        weight: 1.0,
        scale: 1.0,
    };
    let mut cache = GradientCache::default();
    for i in 0..3 {
        let cached = orthogonal_rows_cached(&m, &None, &spec(i), None, &mut cache);
        assert_eq!(cached, orthogonal_rows(&m, &None, &spec(i)));
        assert!(!cached.rows.is_empty());
    }
}

#[test]
fn orthogonal_rows_cache_misses_recompute() {
    // The cache has no counter: this checks that the rows are right after each kind of miss
    // (other points, other order, other scale) and after the entry was replaced.
    let c = chain(vec![
        fault(1.0, Profile1::Ones, 0.7, 2),
        fault(0.5, Profile1::Ones, 0.4, 2),
    ]);
    let feat = |order: Vec<usize>| {
        Some(Arc::new(Feature {
            name: "f".into(),
            field: loop_model_core::mesh::field::SupportField::Grid(grid_field(|x, y, z| {
                x * y + z
            })),
            order,
            regions: vec![],
        }))
    };
    let m = model(c, vec![feat(vec![0]), feat(vec![0, 1])]);
    let spec = |i, points: Vec<f64>, scale| Orthogonal {
        reference: Reference::Feature(i),
        points,
        weight: 1.0,
        scale,
    };
    let p1 = vec![0.5, 0.5, 0.5, 2.0, 1.0, 3.0, 1.2, 3.5, 2.0];
    let p2 = vec![0.6, 0.4, 0.7, 1.5, 1.1, 2.0, 1.0, 3.0, 2.5];
    let first = spec(0, p1.clone(), 1.0);
    let others = [
        spec(0, p2, 1.0),         // other points
        spec(1, p1.clone(), 1.0), // other order
        spec(0, p1, 0.5),         // other scale
    ];
    let mut cache = GradientCache::default();
    let run = |s: &Orthogonal, cache: &mut GradientCache| {
        let got = orthogonal_rows_cached(&m, &None, s, None, cache);
        assert_eq!(got, orthogonal_rows(&m, &None, s));
        assert!(!got.rows.is_empty());
    };
    for other in &others {
        run(&first, &mut cache);
        run(other, &mut cache); // a miss
        run(&first, &mut cache); // the entry was replaced: a miss again
    }
}

/// A rotation of 90 degrees about z.
fn quarter_turn() -> RigidTransform {
    RigidTransform::new(
        [0.0; 3],
        [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    )
    .unwrap()
}

/// A job on the grid of 9 nodes on each axis. `data` and the node directions are in the local frame.
fn frame_job(frame: Option<RigidTransform>) -> Job {
    let n = 20;
    let mut j = job(
        Target::Feature(0),
        "f",
        StructuredGrid3D::new([-4.0; 3], [9; 3], [1.0; 3]),
        n,
    );
    j.frame = frame;
    j.warm_start = false;
    let nodes = 9 * 9 * 9;
    let dirs: Vec<f64> = (0..nodes)
        .flat_map(|i| {
            let t = i as f64 * 0.01;
            [t.cos(), t.sin(), 0.0]
        })
        .collect();
    j.inputs.directional = vec![(dirs, 0.5)];
    j
}

#[test]
fn rotated_frame_job_equals_local_job_and_splay_counts_nan_nodes() {
    let rot = quarter_turn();
    let m0 = model(chain(vec![]), vec![None]);
    let t = Target::Feature(0);

    // The local job: data and directions in the local frame, no frame.
    let local = frame_job(None);
    // The framed job: `Job.data` is in the local frame, so the data is the same.
    // The directions go to world vectors and back to the local frame in the method.
    let framed = frame_job(Some(rot));
    let (_, a) = m0
        .build_features(vec![local], vec![], 1, factory())
        .unwrap();
    let (_, b) = m0
        .build_features(vec![framed], vec![], 1, factory())
        .unwrap();
    let (a, b) = (report(&a, &t), report(&b, &t));
    let worst = a
        .values
        .iter()
        .zip(&b.values)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f64::max);
    assert!(worst <= 1e-9, "{worst} {} {}", a.iterations, b.iterations);

    // A splay host with NaN at two nodes of the splay region.
    let mut host = fault(0.0, Profile1::Ones, 0.5, 1);
    let nan_nodes = [[1, 1, -3], [-2, 0, -2]];
    let SupportField::Grid(host_grid) = &mut host.frame[0] else {
        panic!("a grid field")
    };
    let mut values = host_grid.data.to_f64();
    for p in nan_nodes {
        let [i, j, k] = p.map(|c: i32| (c + 5) as usize);
        values[i + N * (j + N * k)] = f64::NAN;
    }
    host_grid.data = values.into();
    let m1 = model(chain(vec![host]), vec![None]);
    let mut splay = frame_job(Some(rot));
    splay.equality = vec![Equality {
        host: 0,
        host_name: "host".into(),
        scale: 1.0,
        weight: 0.5,
        surface_points: vec![[0.0, 0.0, 1.0], [0.1, 0.0, 3.0], [0.2, 0.0, 5.0]],
    }];
    let (_, r) = m1
        .build_features(vec![splay], vec![], 1, factory())
        .unwrap();
    let dropped = report(&r, &t)
        .excluded
        .iter()
        .find(|(name, _)| name == "equality")
        .map(|(_, c)| *c);
    // The host field is NaN at 8 job nodes around each NaN host node (the interpolation reads
    // the NaN node with weight 0 at the neighbours), so the count is 8 for each NaN node.
    assert_eq!(dropped, Some(8 * nan_nodes.len()));
}
