//! Tests of the instructions that the `Model` makes from a recipe (spec 017).

#![cfg(feature = "recipe")]

pub mod common;

use common::recipe_text_raw;
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue};
use loop_common_core::mesh::{BARY_TOL, Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use loop_interpolation_core::StandardFactory;
use loop_model_core::Extent;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::mesh::search::Search;
use loop_model_core::model::build::{Job, Table};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Return `n` points in the box (a fixed linear congruential generator), 3 values for each.
fn random_points(n: usize, origin: [f64; 3], size: [f64; 3]) -> Vec<f64> {
    let mut state: u64 = 1;
    (0..3 * n)
        .map(|i| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let unit = (state >> 11) as f64 / (1_u64 << 53) as f64;
            origin[i % 3] + unit * size[i % 3]
        })
        .collect()
}

/// Return the smallest barycentric coordinate of `p` in element `e`.
fn smallest_bary(s: &TetraSupport, e: usize, p: [f64; 3]) -> f64 {
    let v0 = s.nodes()[s.element(e)[0] as usize];
    s.bary_gradients(e)
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let at_v0 = if i == 0 { 1.0 } else { 0.0 };
            (0..3).fold(at_v0, |b, k| b + g[k] * (p[k] - v0[k]))
        })
        .fold(f64::INFINITY, f64::min)
}

/// Check of an assumption of plan D4: `Search::Cells` also locates the elements of a P2 mesh.
#[test]
fn probe_p2_cells_search() {
    let nodes = [5, 7, 4];
    let step = [2.5, 1.25, 4.0];
    let grid = StructuredGrid3D::new([-3.0, 10.0, 100.0], nodes, step);
    let p1 = TetraSupport::from_grid(&grid, Order::P1, None).expect("P1 mesh");
    let p2 = TetraSupport::from_grid(&grid, Order::P2, None).expect("P2 mesh");

    // The corners of the P1 elements and of the P2 elements are the same, in the same order.
    assert_eq!(p1.n_elements(), p2.n_elements());
    for e in 0..p1.n_elements() {
        let corners = |s: &TetraSupport| -> Vec<[f64; 3]> {
            s.element(e)[..4]
                .iter()
                .map(|&n| s.nodes()[n as usize])
                .collect()
        };
        assert_eq!(corners(&p1), corners(&p2), "corners of element {e}");
    }

    let search = Search::Cells {
        origin: grid.origin,
        nsteps_cells: nodes.map(|n| n - 1),
        step_vector: grid.step_vector,
    };
    let size = std::array::from_fn(|k| (nodes[k] - 1) as f64 * step[k]);
    let points = random_points(10_000, grid.origin, size);
    let located = p2.locate_batch(&points);
    let mut same = 0;
    for (i, &p) in points.as_chunks::<3>().0.iter().enumerate() {
        let found = search.locate(&p2, p).expect("point in the box").element;
        if found == located.element[i] as usize {
            same += 1;
        } else {
            let b = smallest_bary(&p2, found, p);
            assert!(
                b >= -BARY_TOL,
                "point {p:?}: element {found} (smallest bary {b}), mesh element {}",
                located.element[i]
            );
        }
    }
    println!(
        "{same} of 10000 points have the element of locate_batch, {} elements",
        p2.n_elements()
    );
}

/// The columns of the inline data of the `rules_` tests.
const COLUMNS: [&str; 13] = [
    "X",
    "Y",
    "Z",
    "val",
    "vx",
    "vy",
    "vz",
    "vector_type",
    "interface",
    "l",
    "u",
    "pair_id",
    "w",
];

/// A factory that panics. The instructions must not call it (FR-004).
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("the instructions called the method factory for {method}");
    }
}

/// Make the JSON text of a foliation with inline data. Each row is an object. A column
/// that a row does not have is null.
fn foliation(name: &str, settings: Value, rows: &[Value]) -> String {
    let data: Vec<Vec<Value>> = rows
        .iter()
        .map(|row| COLUMNS.iter().map(|c| row[*c].clone()).collect())
        .collect();
    json!({
        "kind": "foliation",
        "name": name,
        "settings": settings,
        "data_source": {"kind": "inline", "dataframe": {"columns": COLUMNS, "data": data}},
    })
    .to_string()
}

/// Add a fault event to the history of a recipe text for each fault name. A fault feature
/// needs its event in the history.
fn with_fault_events(text: &str, faults: &[&str]) -> String {
    let events: Vec<String> = faults
        .iter()
        .map(|f| format!(r#"{{"kind":"fault","feature":"{f}","acts_on":[]}}"#))
        .collect();
    let key = r#""history":[]"#;
    assert!(text.contains(key));
    text.replacen(key, &format!(r#""history":[{}]"#, events.join(",")), 1)
}

/// Make an engine with the factory that panics.
fn engine(text: &str) -> Model {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let text = common::v3::scalar_frames(text);
    Model::from_recipe_str(&text, true, None, Arc::new(PanicFactory), opts).expect("engine")
}

/// Return the result of the instructions for the one feature "a".
fn instructions(settings: Value, rows: &[Value]) -> Result<Job, ModelError> {
    engine(&recipe_text_raw(&[foliation("a", settings, rows)])).instructions("a")
}

/// Return the job of the one feature "a".
fn job(settings: Value, rows: &[Value]) -> Job {
    instructions(settings.clone(), rows).unwrap_or_else(|e| panic!("job for {settings}: {e}"))
}

/// Check for an `Instructions` error of the feature "a" and return its reason.
fn reason(result: Result<Job, ModelError>) -> String {
    match result {
        Err(ModelError::Instructions { feature, reason }) => {
            assert_eq!(feature, "a", "{reason}");
            assert_ne!(reason, "not implemented");
            reason
        }
        Err(other) => panic!("not an instructions error: {other}"),
        Ok(_) => panic!("the instructions did not fail"),
    }
}

/// A value row at height `z`.
fn value(z: f64) -> Value {
    json!({"X": 100.0, "Y": 200.0, "Z": z, "val": z})
}

/// Return the rows of a table.
fn table(t: &Table, cols: usize) -> Vec<Vec<f64>> {
    if t.values.is_empty() {
        return vec![];
    }
    assert_eq!(t.cols, cols);
    t.values.chunks(cols).map(<[f64]>::to_vec).collect()
}

/// Compare two lists of numbers.
#[track_caller]
fn close(actual: &[f64], expected: &[f64]) {
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| (a - e).abs() <= 1e-12 * e.abs().max(1.0)),
        "{actual:?} is not {expected:?}"
    );
}

/// Return the value of a setting of the job.
fn setting<'a>(job: &'a Job, name: &str) -> Option<&'a SettingValue> {
    job.inputs
        .settings
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v)
}

/// One row of each of the families value, normal, gradient and tangent.
fn point_rows() -> Vec<Value> {
    vec![
        json!({"X": 100.0, "Y": 200.0, "Z": 300.0, "val": 5.0, "w": 2.0}),
        json!({"X": 110.0, "Y": 210.0, "Z": 310.0, "vx": 0.0, "vy": 0.0, "vz": 1.0, "w": 3.0}),
        json!({"X": 120.0, "Y": 220.0, "Z": 320.0, "vx": 0.0, "vy": 2.0, "vz": 0.0, "vector_type": "gradient",
            "w": 5.0}),
        json!({"X": 130.0, "Y": 230.0, "Z": 330.0, "vx": 1.0, "vy": 0.0, "vz": 0.0, "vector_type": "tangent",
            "w": 7.0}),
    ]
}

#[test]
fn rules_methods_make_the_job_of_their_support() {
    for settings in [json!({}), json!({"interpolatortype": "FDI"})] {
        let fdi = job(settings, &point_rows());
        assert!(fdi.mesh.is_none());
        assert_eq!(fdi.name, "a");
        assert!(!fdi.warm_start && !fdi.data_restored);
    }
    let mesh_of = |method: &str| job(json!({"interpolatortype": method}), &point_rows());
    let (pli, p1, p2) = (mesh_of("PLI"), mesh_of("P1"), mesh_of("P2"));
    let (Some(pli_mesh), Some(p1_mesh), Some(p2_mesh)) = (&pli.mesh, &p1.mesh, &p2.mesh) else {
        panic!("PLI, P1 and P2 are mesh jobs");
    };
    assert_eq!(pli_mesh.support.order(), Order::P1);
    assert_eq!(p2_mesh.support.order(), Order::P2);
    assert_eq!(pli_mesh.check(), Ok(()));
    assert_eq!(p2_mesh.check(), Ok(()));

    // P1 is the same job as PLI.
    assert_eq!(p1_mesh.support.order(), Order::P1);
    assert_eq!(p1_mesh.support.nodes(), pli_mesh.support.nodes());
    let parts = |job: &Job| {
        let weights = job.mesh.as_ref().map(|m| &m.weights);
        format!(
            "{:?}",
            (&job.grid, &job.frame, &job.data, &job.inputs, weights)
        )
    };
    assert_eq!(parts(&p1), parts(&pli));
}

#[test]
fn rules_methods_that_are_not_supported_give_an_error_with_the_name() {
    for method in ["P2Fold", "DFI", "FDI_CN", "P1_CN"] {
        let text = reason(instructions(
            json!({"interpolatortype": method}),
            &point_rows(),
        ));
        assert!(text.contains(method), "{method}: {text}");
    }
}

#[test]
fn rules_settings_that_are_not_supported_give_an_error_with_the_name() {
    let cases = [
        ("FDI", json!({"cgw": 0.1}), "cgw"),
        ("PLI", json!({"ipw": 1.0}), "ipw"),
        ("P2", json!({"ipw": 1.0}), "ipw"),
        (
            "FDI",
            json!({"position_tolerance": 1.0}),
            "position_tolerance",
        ),
        (
            "PLI",
            json!({"position_tolerance": 1.0}),
            "position_tolerance",
        ),
        ("FDI", json!({"solver": "pyamg"}), "solver"),
        ("PLI", json!({"solver": "lsmr"}), "solver"),
    ];
    for (method, mut settings, name) in cases {
        settings["interpolatortype"] = json!(method);
        let text = reason(instructions(settings, &point_rows()));
        assert!(text.contains(name), "{method} {name}: {text}");
    }
    for solver in ["cg", "native"] {
        job(json!({"solver": solver}), &point_rows());
    }
}

#[test]
fn rules_rtol_and_atol_are_job_settings() {
    for method in ["FDI", "PLI", "P2"] {
        let given = job(
            json!({"interpolatortype": method, "solver_kwargs": {"rtol": 1e-5, "atol": 1e-6}}),
            &point_rows(),
        );
        assert_eq!(
            setting(&given, "rtol"),
            Some(&SettingValue::Float(1e-5)),
            "{method}"
        );
        assert_eq!(
            setting(&given, "atol"),
            Some(&SettingValue::Float(1e-6)),
            "{method}"
        );

        let neither = job(json!({"interpolatortype": method}), &point_rows());
        assert!(setting(&neither, "rtol").is_none(), "{method}");
        assert!(setting(&neither, "atol").is_none(), "{method}");
    }
}

#[test]
fn rules_position_tolerance_of_the_model_gives_an_error() {
    let text = recipe_text_raw(&[foliation("a", json!({}), &point_rows())]).replacen(
        r#""model":{"#,
        r#""model":{"position_tolerance":1.0,"#,
        1,
    );
    let text = reason(engine(&text).instructions("a"));
    assert!(text.contains("position_tolerance"), "{text}");
}

#[test]
fn rules_fdi_settings_have_the_defaults_of_python() {
    let fdi = job(json!({}), &point_rows());
    let nodes: usize = fdi.grid.nsteps.iter().product();
    assert_eq!(
        setting(&fdi, "max_iter"),
        Some(&SettingValue::Int(10 * nodes as i64))
    );
    let Some(SettingValue::Float(tol)) = setting(&fdi, "tol") else {
        panic!("no tol");
    };
    // `1e-10 * max(maximum - origin)`. The box is 1000 long.
    assert!((tol - 1e-7).abs() < 1e-18, "{tol}");
    close(
        &fdi.inputs.regularisation,
        &[1.0, 1.0, 1.0, 0.25, 0.25, 0.25],
    );
    close(&fdi.inputs.border, &[1.0; 3]);
    assert_eq!(fdi.inputs.ridge_factor, Some(1e-8));
    assert!(fdi.inputs.directional.is_empty());

    let fdi = job(
        json!({"regularisation": 2.0, "tol": 0.5, "solver_kwargs": {"maxiter": 17}}),
        &point_rows(),
    );
    assert_eq!(setting(&fdi, "max_iter"), Some(&SettingValue::Int(17)));
    assert_eq!(setting(&fdi, "tol"), Some(&SettingValue::Float(0.5)));
    close(&fdi.inputs.regularisation, &[2.0, 2.0, 2.0, 0.5, 0.5, 0.5]);
}

#[test]
fn rules_mesh_settings_and_weights() {
    for method in ["PLI", "P2"] {
        let mesh_job = |mut settings: Value| {
            settings["interpolatortype"] = json!(method);
            job(settings, &point_rows())
        };
        let default = mesh_job(json!({}));
        // Only P2 has a default: 10 iterations for each node.
        let nodes = default.mesh.as_ref().expect("mesh").support.nodes().len();
        let max_iter = (method == "P2").then_some(SettingValue::Int(10 * nodes as i64));
        assert_eq!(setting(&default, "max_iter"), max_iter.as_ref(), "{method}");
        assert!(setting(&default, "tol").is_some(), "{method}");
        assert_eq!(default.inputs.ridge_factor, Some(1e-8));
        // The default of the Python builder for `regularisation` is 1.0, so `cgw` is 1.0.
        let w = &default.mesh.as_ref().expect("mesh").weights;
        close(
            &[w.cgw, w.cpw, w.npw, w.gpw, w.tpw, w.steepness],
            &[1.0, 1.0, 1.0, 1.0, 1.0, 0.01],
        );

        let given = mesh_job(json!({
            "cpw": 2.0, "npw": 3.0, "gpw": 4.0, "tpw": 5.0, "regularisation": 6.0,
            "solver_kwargs": {"maxiter": 17},
        }));
        assert_eq!(setting(&given, "max_iter"), Some(&SettingValue::Int(17)));
        let w = &given.mesh.as_ref().expect("mesh").weights;
        // `cgw` comes from `regularisation`.
        close(
            &[w.cgw, w.cpw, w.npw, w.gpw, w.tpw, w.steepness],
            &[6.0, 2.0, 3.0, 4.0, 5.0, 0.01],
        );
        assert_eq!(w.quadrature_points, None);

        // An explicit `cgw` wins.
        let explicit = mesh_job(json!({"regularisation": 6.0, "cgw": 0.5}));
        close(&[explicit.mesh.as_ref().expect("mesh").weights.cgw], &[0.5]);
    }
}

#[test]
fn rules_fdi_point_families_and_their_weights() {
    let settings = json!({"cpw": 2.0, "npw": 9.0, "gpw": 100.0, "tpw": 4.0});
    let fdi = job(settings, &point_rows());
    assert_eq!(table(&fdi.data.value, 5), [[100.0, 200.0, 300.0, 5.0, 2.0]]);
    // Each gradient row becomes a normal row. The rows keep the order of the data.
    assert_eq!(
        table(&fdi.data.normal, 7),
        [
            [110.0, 210.0, 310.0, 0.0, 0.0, 1.0, 3.0],
            [120.0, 220.0, 320.0, 0.0, 2.0, 0.0, 5.0],
        ]
    );
    assert!(table(&fdi.data.gradient, 7).is_empty());
    assert_eq!(
        table(&fdi.data.tangent, 7),
        [[130.0, 230.0, 330.0, 1.0, 0.0, 0.0, 7.0]]
    );
    let i = &fdi.inputs;
    assert_eq!(i.value.rows, [0]);
    close(&i.value.weights, &[2.0 * 2.0]);
    assert_eq!(i.normal.rows, [0, 1]);
    // `npw / 3`. `gpw` has no effect, because there is no gradient row.
    close(&i.normal.weights, &[9.0 / 3.0 * 3.0, 9.0 / 3.0 * 5.0]);
    assert!(i.gradient.rows.is_empty() && i.gradient.weights.is_empty());
    assert_eq!(i.tangent.rows, [0]);
    close(&i.tangent.weights, &[4.0 * 7.0]);
    assert!(i.interface.is_none());
    assert!(i.value_bound.rows.is_empty() && i.pair_bound.a.is_empty());
}

#[test]
fn rules_a_gradient_row_is_in_the_normal_table() {
    let fdi = job(
        json!({}),
        &[json!({"X": 1.0, "Y": 2.0, "Z": 3.0,
            "vx": 0.0, "vy": 2.0, "vz": 0.0, "vector_type": "gradient"})],
    );
    assert_eq!(
        table(&fdi.data.normal, 7),
        [[1.0, 2.0, 3.0, 0.0, 2.0, 0.0, 1.0]]
    );
    assert!(table(&fdi.data.gradient, 7).is_empty());
}

#[test]
fn rules_mesh_job_holds_the_data_and_no_selection() {
    for method in ["PLI", "P2"] {
        let mesh = job(json!({"interpolatortype": method}), &point_rows());
        assert_eq!(table(&mesh.data.value, 5).len(), 1);
        assert_eq!(table(&mesh.data.normal, 7).len(), 2);
        assert_eq!(table(&mesh.data.tangent, 7).len(), 1);
        assert!(table(&mesh.data.gradient, 7).is_empty());
        let i = &mesh.inputs;
        for rows in [&i.value, &i.gradient, &i.normal, &i.tangent, &i.value_bound] {
            assert!(rows.rows.is_empty(), "{method}");
        }
        assert!(i.interface.is_none() && i.pair_bound.a.is_empty());
        assert_eq!(i.regularisation, [0.0; 6]);
        assert_eq!(i.border, [0.0; 3]);
    }
}

#[test]
fn rules_interface_rows() {
    let row = |z: f64, id: Value| json!({"X": 100.0, "Y": 200.0, "Z": z, "interface": id});
    let rows = [
        row(1.0, json!(1.0)),
        row(2.0, json!(2.0)),
        row(3.0, json!(1.0)),
        // Not finite: the row is excluded. A null id: the row is not in the family.
        row(4.0, json!("inf")),
        row(5.0, Value::Null),
        json!({"Y": 200.0, "Z": 6.0, "interface": 1.0}),
        row(7.0, json!(1.0)),
    ];
    let fdi = job(json!({"ipw": -3.0}), &rows);
    let heights: Vec<f64> = table(&fdi.data.interface, 5).iter().map(|r| r[2]).collect();
    assert_eq!(heights, [1.0, 2.0, 3.0, 7.0]);
    // An id with one point gives no constraint.
    assert_eq!(fdi.inputs.interface, Some((vec![0, 2, 3], 3.0)));
    assert_eq!(job(json!({"ipw": 0.0}), &rows).inputs.interface, None);
}

#[test]
fn rules_inequality_rows() {
    let row = |z: f64, l: Value, u: Value| json!({"X": 100.0, "Y": 200.0, "Z": z, "l": l, "u": u});
    let fdi = job(
        json!({}),
        &[
            row(1.0, json!(0.0), json!(1.0)),
            // A null bound: the row is not in the family.
            row(2.0, Value::Null, json!(1.0)),
            row(3.0, json!(-5.0), json!(5.0)),
        ],
    );
    assert_eq!(
        table(&fdi.data.inequality, 5),
        [
            [100.0, 200.0, 1.0, 0.0, 1.0],
            [100.0, 200.0, 3.0, -5.0, 5.0]
        ]
    );
    assert_eq!(fdi.inputs.value_bound.rows, [0, 1]);
    assert_eq!(fdi.inputs.value_bound.weights, [1.0, 1.0]);
}

#[test]
fn rules_pair_rows() {
    let row = |z: f64, id: Value| json!({"X": 100.0, "Y": 200.0, "Z": z, "pair_id": id});
    let fdi = job(
        json!({}),
        &[
            row(1.0, json!(1.0)),
            row(2.0, json!(2.0)),
            row(3.0, json!(1.0)),
            row(4.0, json!(3.0)),
            row(5.0, Value::Null),
        ],
    );
    // A pair row has x y z, the pair id and the chain flag.
    let ids: Vec<f64> = table(&fdi.data.inequality_pairs, 5)
        .iter()
        .map(|r| r[3])
        .collect();
    assert_eq!(ids, [1.0, 2.0, 1.0, 3.0]);
    // Each pair of ids (1, 2), (1, 3), (2, 3), and each combination of their points.
    let p = &fdi.inputs.pair_bound;
    assert_eq!(p.a, [0, 2, 0, 2, 1]);
    assert_eq!(p.b, [1, 1, 3, 3, 3]);
    assert_eq!(p.lower, [f64::NEG_INFINITY; 5]);
    assert_eq!(p.upper, [f64::EPSILON; 5]);
    assert_eq!(p.weights, [1.0; 5]);
}

#[test]
fn rules_more_than_100000_pair_rows_give_an_error() {
    let rows = |n_a: usize, n_b: usize| -> Vec<Value> {
        (0..n_a + n_b)
            .map(|i| {
                let id = if i < n_a { 1.0 } else { 2.0 };
                json!({"X": 100.0, "Y": 200.0, "Z": i as f64, "pair_id": id})
            })
            .collect()
    };
    let at_limit = job(json!({}), &rows(400, 250));
    assert_eq!(at_limit.inputs.pair_bound.a.len(), 100_000);
    let text = reason(instructions(json!({}), &rows(317, 317)));
    assert!(text.contains("pair"), "{text}");
}

#[test]
fn rules_inequality_and_pair_member_rows_that_are_not_valid_give_an_error() {
    let cases = [
        json!({"l": 0.0, "u": "inf"}),
        json!({"l": "-inf", "u": 0.0}),
        json!({"l": 1.0, "u": 1.0}),
        json!({"l": 2.0, "u": 1.0}),
        json!({"l": 0.0, "u": 1.0, "X": null}),
        json!({"l": 0.0, "u": 1.0, "Z": "inf"}),
        json!({"pair_id": "inf"}),
        json!({"pair_id": 1.0, "Y": null}),
        json!({"pair_id": 1.0, "X": "inf"}),
    ];
    for case in cases {
        let mut bad = json!({"X": 100.0, "Y": 200.0, "Z": 300.0});
        for (key, v) in case.as_object().expect("object") {
            bad[key.as_str()] = v.clone();
        }
        // The value row makes sure that the error is not "no data".
        let text = reason(instructions(json!({}), &[value(1.0), bad]));
        assert!(!text.contains("no data"), "{case}: {text}");
    }
}

#[test]
fn rules_mesh_methods_reject_interface_and_inequality_rows() {
    let cases = [
        (json!({"interface": 1.0}), "interface"),
        (json!({"l": 0.0, "u": 1.0}), "inequality"),
        (json!({"pair_id": 1.0}), "pair"),
    ];
    for method in ["PLI", "P2"] {
        for (columns, kind) in &cases {
            let mut row = columns.clone();
            row["X"] = json!(1.0);
            row["Y"] = json!(2.0);
            row["Z"] = json!(3.0);
            let text = reason(instructions(
                json!({"interpolatortype": method}),
                &[value(1.0), row],
            ));
            assert!(text.contains(kind), "{method} {kind}: {text}");
        }
    }
}

#[test]
fn rules_rows_that_are_not_finite_are_excluded() {
    let vector = |family: &str, z: f64, v: Value| {
        let mut row = json!({"X": 100.0, "Y": 200.0, "Z": z});
        row[format!("{family}x")] = v;
        row[format!("{family}y")] = json!(0.0);
        row[format!("{family}z")] = json!(1.0);
        row
    };
    let mut rows = vec![
        value(1.0),
        json!({"Y": 200.0, "Z": 2.0, "val": 1.0}),
        json!({"X": "inf", "Y": 200.0, "Z": 3.0, "val": 1.0}),
        json!({"X": 100.0, "Y": 200.0, "Z": 4.0, "val": "inf"}),
    ];
    for family in ["g", "n", "t"] {
        rows.push(vector(family, 5.0, json!("inf")));
        let mut no_position = vector(family, 6.0, json!(0.0));
        no_position["X"] = Value::Null;
        rows.push(no_position);
        // A null component: the row is not in the family.
        rows.push(vector(family, 7.0, Value::Null));
    }
    for method in ["FDI", "PLI"] {
        let j = job(json!({"interpolatortype": method}), &rows);
        assert_eq!(
            table(&j.data.value, 5),
            [[100.0, 200.0, 1.0, 1.0, 1.0]],
            "{method}"
        );
        for t in [&j.data.gradient, &j.data.normal, &j.data.tangent] {
            assert!(table(t, 7).is_empty(), "{method}");
        }
    }
}

#[test]
fn rules_short_vectors_are_excluded() {
    // The rule is `norm < 1e-14`.
    let lengths = [0.0, 1e-15, 0.999e-14, 1e-14, 1e-13, 1.0];
    let mut rows = vec![];
    for family in ["gradient", "normal", "tangent"] {
        for length in lengths {
            let mut row = json!({"X": 100.0, "Y": 200.0, "Z": 300.0});
            row["vx"] = json!(0.0);
            row["vy"] = json!(0.0);
            row["vz"] = json!(length);
            row["vector_type"] = json!(family);
            rows.push(row);
        }
    }
    let fdi = job(json!({}), &rows);
    let z = |t: &Table| -> Vec<f64> { table(t, 7).iter().map(|r| r[5]).collect() };
    // The normal table holds the gradient rows, then the normal rows (data order).
    assert_eq!(z(&fdi.data.normal), [1e-14, 1e-13, 1.0, 1e-14, 1e-13, 1.0]);
    assert_eq!(z(&fdi.data.tangent), [1e-14, 1e-13, 1.0]);
    assert_eq!(fdi.inputs.normal.rows, [0, 1, 2, 3, 4, 5]);
    assert_eq!(fdi.inputs.tangent.rows, [0, 1, 2]);
}

#[test]
fn rules_weights_that_are_zero_negative_or_not_finite() {
    let weights = [
        json!(null),
        json!("nan"),
        json!("inf"),
        json!("-inf"),
        json!(0.0),
        json!(-2.0),
    ];
    let rows: Vec<Value> = weights
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let mut row = value(i as f64);
            row["w"] = w.clone();
            row
        })
        .collect();
    let fdi = job(json!({"cpw": 3.0}), &rows);
    let stored: Vec<f64> = table(&fdi.data.value, 5).iter().map(|r| r[4]).collect();
    assert_eq!(stored, [1.0, 1.0, 1.0, 1.0, 0.0, -2.0]);
    // A row with weight 0 stays in the table, but it is not selected.
    assert_eq!(fdi.inputs.value.rows, [0, 1, 2, 3, 5]);
    close(&fdi.inputs.value.weights, &[3.0, 3.0, 3.0, 3.0, 6.0]);
}

#[test]
fn rules_no_data_gives_an_error() {
    let cases: [(&str, Vec<Value>); 3] = [
        ("empty table", vec![]),
        (
            "only excluded rows",
            vec![
                json!({"X": 1.0, "Y": 2.0, "Z": 3.0, "vx": 0.0, "vy": 0.0, "vz": 0.0}),
                json!({"Y": 2.0, "Z": 3.0, "val": 1.0}),
            ],
        ),
        (
            "no row inside the grid",
            vec![json!({"X": 1e6, "Y": 1e6, "Z": 1e6, "val": 1.0})],
        ),
    ];
    for (case, rows) in cases {
        let text = reason(instructions(json!({}), &rows));
        assert!(text.contains("no data"), "{case}: {text}");
    }
    // A feature with no data source.
    let bare = r#"{"kind":"foliation","name":"a"}"#.to_string();
    let text = reason(engine(&recipe_text_raw(&[bare])).instructions("a"));
    assert!(text.contains("no data"), "{text}");
}

#[test]
fn rules_the_instructions_do_not_call_the_method_factory() {
    for method in ["FDI", "PLI", "P2"] {
        // `PanicFactory` stops the test if the engine calls it.
        job(json!({"interpolatortype": method}), &point_rows());
    }
}

/// Make the JSON text of a foliation with data and one more key.
fn with_key(name: &str, key: &str, v: Value) -> String {
    let mut entry: Value =
        serde_json::from_str(&foliation(name, json!({}), &point_rows())).expect("entry");
    entry[key] = v;
    entry.to_string()
}

#[test]
fn rules_a_blocked_foliation_gives_blocked() {
    let plain = |name: &str| foliation(name, json!({}), &point_rows());
    let cut = json!([{"feature": "base", "keep": "below", "value": 0.0}]);
    // Spec 026: a region entry does not block a foliation by itself. The source "fold_frame"
    // is a fold frame, and a fold frame cannot be a region source, so "region" is blocked.
    let region = json!([{"kind": "positive", "feature": "fold_frame"}]);
    let text = recipe_text_raw(&[
        r#"{"kind":"fault","name":"f","displacement":1.0}"#.to_string(),
        // The fault "lf" has a region of the fold frame "fold_frame". A fold frame cannot be
        // a region source, so "lf" is blocked.
        r#"{"kind":"fault","name":"lf","displacement":1.0,"regions":[{"kind":"positive","feature":"fold_frame"}]}"#.to_string(),
        plain("base"),
        with_key("cut", "cut_by", cut),
        // A foliation with a fault that is not blocked is not blocked.
        with_key("faulted", "faults", json!(["f"])),
        with_key("linked", "faults", json!(["lf"])),
        with_key("region", "regions", region.clone()),
        with_key("framed", "frame", json!({})),
        r#"{"kind":"fold_frame","name":"fold_frame"}"#.to_string(),
        with_key("folded", "fold", json!({"fold_frame": "fold_frame"})),
        // A fold frame with regions is blocked. So is the feature that it folds.
        json!({"kind": "fold_frame", "name": "region_frame", "regions": region}).to_string(),
        with_key(
            "on_region_frame",
            "fold",
            json!({"fold_frame": "region_frame"}),
        ),
        plain("free"),
        with_key(
            "cut_by_fault",
            "cut_by",
            json!([{"feature": "f", "keep": "below", "value": 0.0}]),
        ),
        with_key(
            "cut_by_blocked",
            "cut_by",
            json!([{"feature": "linked", "keep": "below", "value": 0.0}]),
        ),
    ]);
    let engine = engine(&with_fault_events(&text, &["f", "lf"]));
    for name in [
        "linked",
        "region",
        "framed",
        "on_region_frame",
        "cut_by_fault",
        "cut_by_blocked",
    ] {
        match engine.instructions(name) {
            Err(ModelError::Blocked { features }) => {
                assert!(features.iter().any(|f| f == name), "{name}: {features:?}");
            }
            other => panic!("{name} is not blocked: {:?}", other.map(|j| j.name)),
        }
    }
    // The faults of "faulted" are not blocked. Its instructions may give another error,
    // because its fault is not built, but they do not give `Blocked`.
    if let Err(ModelError::Blocked { features }) = engine.instructions("faulted") {
        panic!("faulted is blocked: {features:?}");
    }
    // A fold frame with regions blocks itself.
    match engine.instructions("region_frame") {
        Err(ModelError::Blocked { features }) => {
            assert!(features.iter().any(|f| f == "region_frame"), "{features:?}");
        }
        other => panic!("region_frame is not blocked: {:?}", other.map(|j| j.name)),
    }
    // A fold kind is not blocked. Its instructions may give another error, but not `Blocked`.
    if let Err(ModelError::Blocked { features }) = engine.instructions("folded") {
        panic!("folded is blocked: {features:?}");
    }
    // "base" is the base of an unconformity (a cut uses it). A cut does not block.
    for name in ["base", "cut", "free"] {
        let job = engine
            .instructions(name)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(job.name, name);
    }
}

#[test]
fn rules_extents_errors() {
    // `PanicFactory` stops the test if the engine calls it.
    // The fault "f" has a region of the fold frame "g", so "f" is blocked.
    let text = recipe_text_raw(&[
        r#"{"kind":"fault","name":"f","displacement":1.0,"regions":[{"kind":"positive","feature":"g"}]}"#.to_string(),
        r#"{"kind":"fold_frame","name":"g"}"#.to_string(),
        with_key("faulted", "faults", json!(["f"])),
        foliation("free", json!({}), &point_rows()),
    ]);
    let engine = engine(&with_fault_events(&text, &["f"]));
    match engine.extents("nothing") {
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "nothing"),
        other => panic!("not UnknownFeature: {other:?}"),
    }
    match engine.extents("f") {
        Err(ModelError::Blocked { features }) => {
            assert!(features.iter().any(|f| f == "f"), "{features:?}");
        }
        other => panic!("not Blocked: {other:?}"),
    }
    match engine.extents("faulted") {
        Err(ModelError::Blocked { features }) => {
            assert!(features.iter().any(|f| f == "faulted"), "{features:?}");
        }
        other => panic!("not Blocked: {other:?}"),
    }
    assert_eq!(engine.extents("free").expect("free"), []);
}

#[test]
fn rules_a_fault_and_an_unknown_name_give_their_errors() {
    // A fault with a link is blocked. A fault with no link and no data gives "no data".
    let text = recipe_text_raw(&[
        r#"{"kind":"fault","name":"north_fault","displacement":1.0,"regions":[{"kind":"positive","feature":"south_fault"}]}"#
            .to_string(),
        r#"{"kind":"fold_frame","name":"south_fault"}"#.to_string(),
        foliation("a", json!({}), &point_rows()),
    ]);
    let engine = engine(&with_fault_events(&text, &["north_fault"]));
    match engine.instructions("north_fault") {
        Err(ModelError::UnsupportedEvents { events }) => {
            assert!(
                events.iter().any(|e| e.contains("north_fault")),
                "{events:?}"
            );
        }
        other => panic!("not UnsupportedEvents: {:?}", other.map(|j| j.name)),
    }
    match engine.instructions("nothing") {
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "nothing"),
        other => panic!("not UnknownFeature: {:?}", other.map(|j| j.name)),
    }
}

#[test]
#[ignore = "1 000 000 rows: run it with --ignored"]
fn rules_million_rows() {
    const N: usize = 1_000_000;
    let rows: Vec<Value> = (0..N)
        .map(|i| json!({"X": (i % 1000) as f64, "Y": (i / 1000) as f64, "Z": 500.0, "val": 1.0}))
        .collect();
    let fdi = job(json!({}), &rows);
    assert_eq!(fdi.data.value.values.len(), 5 * N);
    assert_eq!(fdi.inputs.value.rows.len(), N);
    assert_eq!(fdi.inputs.value.weights.len(), N);
}

/// Read a reference file of `tests/data/instructions` (made by
/// `tests/native/make_instruction_fixtures.py`).
fn reference(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/instructions")
        .join(format!("{name}.json"));
    let text = std::fs::read_to_string(path).expect("reference file");
    serde_json::from_str(&text).expect("reference JSON")
}

/// Return a number of a reference file. A null is NaN.
fn number(v: &Value) -> f64 {
    if v.is_null() {
        f64::NAN
    } else {
        v.as_f64().expect("number")
    }
}

/// Return the items of a list of a reference file.
fn list(v: &Value) -> &[Value] {
    v.as_array().expect("list")
}

/// Compare numbers within `1e-12 * max(1, |x|)`. NaN equals NaN. The message gives only
/// the first difference, because the tables are large.
#[track_caller]
fn same_numbers(label: &str, actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{label}: length");
    for (i, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        let equal = a == e || (a.is_nan() && e.is_nan());
        assert!(
            equal || (a - e).abs() <= 1e-12 * e.abs().max(1.0),
            "{label}[{i}]: {a} is not {e}"
        );
    }
}

/// Compare numbers with a list of a reference file.
#[track_caller]
fn same_list(label: &str, actual: &[f64], expected: &Value) {
    let expected: Vec<f64> = list(expected).iter().map(number).collect();
    same_numbers(label, actual, &expected);
}

/// Compare row indices with a list of a reference file.
#[track_caller]
fn same_rows(label: &str, actual: &[usize], expected: &Value) {
    let expected: Vec<usize> = list(expected)
        .iter()
        .map(|v| v.as_u64().expect("row index") as usize)
        .collect();
    assert_eq!(actual.len(), expected.len(), "{label}: number of rows");
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(a, e, "{label}[{i}]");
    }
}

/// Compare the local frame of a job. No frame is the identity frame.
fn same_frame(frame: Option<&RigidTransform>, local_origin: &Value, rotation: &Value) {
    let frame = frame.copied().unwrap_or(RigidTransform::IDENTITY);
    same_list("local_origin", &frame.to_world([0.0; 3]), local_origin);
    for (i, row) in list(rotation).iter().enumerate() {
        let unit = std::array::from_fn(|k| if k == i { 1.0 } else { 0.0 });
        // `Rᵀ e_i` is the row `i` of the rotation.
        same_list("rotation", &frame.vector_to_world(unit), row);
    }
}

/// Check that a mesh job has the placeholder grid of Python, the tetrahedra of the grid
/// `(origin, step, cells)`, the cell search and the faces of the mesh.
fn check_mesh(job: &Job, order: Order, origin: [f64; 3], step: [f64; 3], cells: [usize; 3]) {
    assert_eq!(job.grid.origin, [0.0; 3]);
    assert_eq!(job.grid.nsteps, [2; 3]);
    assert_eq!(job.grid.step_vector, [1.0; 3]);
    let mesh = job.mesh.as_ref().expect("mesh job");
    assert!(mesh.fold.is_none());
    assert_eq!(mesh.support.order(), order);
    assert_eq!(mesh.support.frame(), job.frame.as_ref());

    let Search::Cells {
        origin: search_origin,
        nsteps_cells,
        step_vector,
    } = &*mesh.extra.search
    else {
        panic!("the search is not `Search::Cells`");
    };
    same_numbers("search origin", search_origin, &origin);
    same_numbers("search step", step_vector, &step);
    assert_eq!(*nsteps_cells, cells);

    let grid = StructuredGrid3D::new(origin, cells.map(|c| c + 1), step);
    let expected = TetraSupport::from_grid(&grid, order, job.frame).expect("expected mesh");
    assert_eq!(mesh.support.n_nodes(), expected.n_nodes());
    assert_eq!(mesh.support.n_elements(), expected.n_elements());
    for e in 0..expected.n_elements() {
        assert_eq!(mesh.support.element(e), expected.element(e), "element {e}");
    }
    same_numbers(
        "mesh nodes",
        mesh.support.nodes().as_flattened(),
        expected.nodes().as_flattened(),
    );

    let faces = mesh.extra.faces.as_ref().expect("faces");
    let own = mesh.support.faces();
    assert_eq!(faces.pairs, own.pairs);
    assert_eq!(faces.nodes, own.nodes);
    assert_eq!(faces.normals, own.normals);
    assert_eq!(mesh.check(), Ok(()));
}

/// Compare the support of a job with a reference file.
fn same_support(job: &Job, expected: &Value) {
    let three = |key: &str| -> [f64; 3] { std::array::from_fn(|k| number(&expected[key][k])) };
    let (origin, step) = (three("origin"), three("step"));
    let cells: [usize; 3] =
        std::array::from_fn(|k| expected["cells"][k].as_u64().expect("cells") as usize);
    match expected["support"].as_str().expect("support") {
        "grid" => {
            assert!(job.mesh.is_none(), "not a grid job");
            same_numbers("origin", &job.grid.origin, &origin);
            same_numbers("step", &job.grid.step_vector, &step);
            assert_eq!(job.grid.nsteps, cells.map(|c| c + 1));
        }
        "tetra_p1" => {
            check_mesh(job, Order::P1, origin, step, cells);
            let faces = job.mesh.as_ref().and_then(|m| m.extra.faces.as_ref());
            assert!(faces.is_some_and(|f| f.quadrature.is_none()));
        }
        other => panic!("unknown support {other}"),
    }
    same_frame(
        job.frame.as_ref(),
        &expected["local_origin"],
        &expected["rotation"],
    );
}

/// Compare each data table of a job with a reference file.
fn same_data(job: &Job, expected: &Value) {
    let d = &job.data;
    let tables = [
        ("value", &d.value),
        ("gradient", &d.gradient),
        ("normal", &d.normal),
        ("tangent", &d.tangent),
        ("interface", &d.interface),
        ("inequality", &d.inequality),
        ("inequality_pairs", &d.inequality_pairs),
    ];
    let expected = expected.as_object().expect("data");
    assert_eq!(expected.len(), tables.len());
    for (name, t) in tables {
        let e = &expected[name];
        // An empty table can have any number of columns.
        if !list(&e["values"]).is_empty() {
            assert_eq!(t.cols as u64, e["cols"].as_u64().expect("cols"), "{name}");
        }
        same_list(name, &t.values, &e["values"]);
    }
}

/// Compare the selections, the regulariser, the settings and the mesh weights of a job.
fn same_inputs(job: &Job, expected: &Value) {
    let i = &job.inputs;
    let selections = &expected["selections"];
    for (name, rows) in [
        ("value", &i.value),
        ("gradient", &i.gradient),
        ("normal", &i.normal),
        ("tangent", &i.tangent),
        ("value_bound", &i.value_bound),
    ] {
        same_rows(name, &rows.rows, &selections[name]["rows"]);
        same_list(name, &rows.weights, &selections[name]["weights"]);
    }
    match &i.interface {
        None => assert!(selections["interface"].is_null(), "no interface rows"),
        Some((rows, weight)) => {
            same_rows("interface", rows, &selections["interface"][0]);
            same_numbers(
                "interface weight",
                &[*weight],
                &[number(&selections["interface"][1])],
            );
        }
    }
    let (p, e) = (&i.pair_bound, &selections["pair_bound"]);
    same_rows("pair a", &p.a, &e["a"]);
    same_rows("pair b", &p.b, &e["b"]);
    same_list("pair lower", &p.lower, &e["lower"]);
    same_list("pair upper", &p.upper, &e["upper"]);
    same_list("pair weights", &p.weights, &e["weights"]);

    let regularisation =
        ["dxx", "dyy", "dzz", "dxy", "dxz", "dyz"].map(|k| number(&expected["regularisation"][k]));
    same_numbers("regularisation", &i.regularisation, &regularisation);
    let border = ["dx", "dy", "dz"].map(|k| number(&expected["border"][k]));
    same_numbers("border", &i.border, &border);
    assert!(list(&expected["directional"]).is_empty());
    assert!(i.directional.is_empty());
    same_numbers(
        "ridge_factor",
        &[i.ridge_factor.expect("ridge_factor")],
        &[number(&expected["ridge_factor"])],
    );

    let settings = expected["settings"].as_object().expect("settings");
    assert_eq!(i.settings.len(), settings.len(), "{:?}", i.settings);
    for (name, e) in settings {
        match setting(job, name) {
            Some(SettingValue::Int(a)) => assert_eq!(Some(*a), e.as_i64(), "{name}"),
            Some(SettingValue::Float(a)) => same_numbers(name, &[*a], &[number(e)]),
            other => panic!("setting {name}: {other:?}"),
        }
    }

    let weights = &expected["mesh_weights"];
    match &job.mesh {
        None => assert!(weights.is_null()),
        Some(mesh) => {
            let w = &mesh.weights;
            same_numbers(
                "mesh_weights",
                &[w.cgw, w.cpw, w.npw, w.gpw, w.tpw, w.steepness],
                &["cgw", "cpw", "npw", "gpw", "tpw", "steepness"].map(|k| number(&weights[k])),
            );
            assert_eq!(
                w.quadrature_points.map(|n| n as u64),
                weights["quadrature_points"].as_u64()
            );
        }
    }
}

/// Convert a version 2 recipe file. The tests run in parallel and convert one at a time.
fn convert_once(v2_path: &Path) -> PathBuf {
    static CONVERT: Mutex<()> = Mutex::new(());
    let _guard = CONVERT.lock().unwrap_or_else(|e| e.into_inner());
    common::v3::v3_recipe(v2_path)
}

/// Compare the instructions of the golden case `case` with the Python job (SC-001).
/// The recipe folder is the part of `case` before `__`.
fn golden(case: &str) {
    let expected = reference(case);
    let folder = case.split_once("__").map_or(case, |(folder, _)| folder);
    let recipe: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(folder)
        .join("recipe.yaml");
    // The case recipe has version 2 text. The test uses the version 3 recipe of the converter.
    let recipe = convert_once(&recipe);
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let engine = Model::from_recipe_file(&recipe, Arc::new(PanicFactory), opts).expect("engine");
    let feature = expected["feature"].as_str().expect("feature");
    let job = engine
        .instructions(feature)
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    assert_eq!(job.name, feature);
    let method = if job.mesh.is_none() { "fdi" } else { "pli" };
    assert_eq!(Some(method), expected["method"].as_str());
    same_support(&job, &expected);
    same_data(&job, &expected["data"]);
    same_inputs(&job, &expected);
    if let Some(cuts) = expected.get("cuts") {
        let cuts: Vec<Extent> = list(cuts)
            .iter()
            .map(|cut| Extent {
                source: cut["source"].as_str().expect("source").to_string(),
                value: number(&cut["value"]),
                keep: serde_json::from_value(cut["keep"].clone()).expect("keep"),
            })
            .collect();
        let extents = engine
            .extents(feature)
            .unwrap_or_else(|e| panic!("{case}: {e}"));
        assert_eq!(extents, cuts, "{case}");
    }
}

#[test]
fn golden_an_dipping_plane() {
    golden("an_dipping_plane");
}

#[test]
fn golden_an_flat_layers() {
    golden("an_flat_layers");
}

#[test]
fn golden_ex_advanced_1_map_foliation() {
    golden("ex_advanced_1_map_foliation");
}

#[test]
fn golden_ex_advanced_3_local_weights_a() {
    golden("ex_advanced_3_local_weights_a");
}

#[test]
fn golden_ex_basic_2_surface_modelling() {
    golden("ex_basic_2_surface_modelling");
}

#[test]
fn golden_ex_fold_1_foliation() {
    golden("ex_fold_1_foliation");
}

#[test]
fn golden_cuts_an_erosional_unconformity_lower() {
    golden("an_erosional_unconformity__lower");
}

#[test]
fn golden_cuts_an_erosional_unconformity_upper() {
    golden("an_erosional_unconformity__upper");
}

#[test]
fn golden_cuts_ex_advanced_1_map_processor_supergroup_0() {
    golden("ex_advanced_1_map_processor__supergroup_0");
}

#[test]
fn golden_cuts_ex_basic_4_multiple_groups_strati() {
    golden("ex_basic_4_multiple_groups__strati");
}

#[test]
fn golden_cuts_ex_basic_4_multiple_groups_strati2() {
    golden("ex_basic_4_multiple_groups__strati2");
}

#[test]
fn golden_cuts_ex_basic_5_using_stratigraphic_column_strati() {
    golden("ex_basic_5_using_stratigraphic_column__strati");
}

#[test]
fn golden_cuts_ex_basic_5_using_stratigraphic_column_strati2() {
    golden("ex_basic_5_using_stratigraphic_column__strati2");
}

#[test]
fn golden_rotated_box() {
    let expected = reference("rotated_box");
    // The reference holds a version 2 recipe. Convert it to a version 3 recipe.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("v2/rotated_box");
    std::fs::create_dir_all(&folder).expect("folder");
    let v2_path = folder.join("recipe.json");
    std::fs::write(&v2_path, expected["recipe"].to_string()).expect("version 2 recipe");
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let engine = Model::from_recipe_file(&convert_once(&v2_path), Arc::new(PanicFactory), opts)
        .expect("engine");
    let feature = expected["feature"].as_str().expect("feature");
    let job = engine
        .instructions(feature)
        .unwrap_or_else(|e| panic!("rotated box: {e}"));
    same_support(&job, &expected);
    same_data(&job, &expected["data"]);
    assert!(job.inputs.directional.is_empty());
    assert_eq!(job.inputs.ridge_factor, Some(1e-8));
}

/// The settings of the small P2 case.
fn p2_settings() -> Value {
    // The buffer is 0.3, so the domain growth changes nothing.
    json!({
        "interpolatortype": "P2", "nelements": 20, "buffer": 0.3,
        "regularisation": 6.0, "cpw": 2.0, "npw": 3.0, "gpw": 4.0, "tpw": 5.0,
    })
}

/// Python makes no job for plain P2, so this test states the expected job.
#[test]
fn golden_p2_job() {
    let job = job(p2_settings(), &point_rows());
    // The box of side 1000 grows by 0.3 * 1000 on each side. Its side is 1600.
    // `step = (1600^3 / 20)^(1/3)`, so there are `ceil(20^(1/3)) = 3` cells on each axis.
    check_mesh(&job, Order::P2, [-300.0; 3], [1600.0 / 3.0; 3], [3; 3]);
    let frame = job.frame.unwrap_or(RigidTransform::IDENTITY);
    assert_eq!(frame, RigidTransform::IDENTITY);

    let mesh = job.mesh.as_ref().expect("mesh");
    let faces = mesh.extra.faces.as_ref().expect("faces");
    let q = faces.quadrature.as_ref().expect("quadrature");
    assert_eq!(q.per_face, 3);
    assert!(!faces.nodes.is_empty());
    let mut points = vec![];
    for face in &faces.nodes {
        let v = face.map(|n| mesh.support.nodes()[n as usize]);
        for (s, t) in [
            (1.0 / 6.0, 1.0 / 6.0),
            (2.0 / 3.0, 1.0 / 6.0),
            (1.0 / 6.0, 2.0 / 3.0),
        ] {
            points.extend((0..3).map(|k| (1.0 - s - t) * v[0][k] + s * v[1][k] + t * v[2][k]));
        }
    }
    same_numbers("quadrature points", &q.points, &points);
    same_numbers(
        "quadrature weights",
        &q.weights,
        &vec![1.0 / 6.0; 3 * faces.nodes.len()],
    );

    let w = &mesh.weights;
    // `cgw` comes from `regularisation`.
    close(
        &[w.cgw, w.cpw, w.npw, w.gpw, w.tpw, w.steepness],
        &[6.0, 2.0, 3.0, 4.0, 5.0, 0.01],
    );
    assert_eq!(w.quadrature_points, None);

    assert_eq!(table(&job.data.value, 5), [[100.0, 200.0, 300.0, 5.0, 2.0]]);
    assert_eq!(table(&job.data.normal, 7).len(), 2);
    assert_eq!(table(&job.data.tangent, 7).len(), 1);
    assert!(table(&job.data.gradient, 7).is_empty());
    let i = &job.inputs;
    for rows in [&i.value, &i.gradient, &i.normal, &i.tangent, &i.value_bound] {
        assert!(rows.rows.is_empty() && rows.weights.is_empty());
    }
    assert!(i.interface.is_none() && i.pair_bound.a.is_empty());
    assert_eq!(i.regularisation, [0.0; 6]);
    assert_eq!(i.border, [0.0; 3]);
    assert!(i.directional.is_empty());
    assert_eq!(i.ridge_factor, Some(1e-8));
    assert_eq!(i.settings.len(), 2, "{:?}", i.settings);
    let nodes = mesh.support.nodes().len();
    assert_eq!(
        setting(&job, "max_iter"),
        Some(&SettingValue::Int(10 * nodes as i64))
    );
    let Some(SettingValue::Float(tol)) = setting(&job, "tol") else {
        panic!("no tol");
    };
    // `1e-10 * max(maximum - origin)`.
    close(&[*tol], &[1e-7]);
}

/// The P2 job builds with the real method. The data are the flat field `v = z`.
#[test]
fn golden_p2_builds() {
    let mut rows = vec![];
    for x in [250.0, 500.0, 750.0] {
        for y in [250.0, 500.0, 750.0] {
            for z in [250.0, 750.0] {
                rows.push(json!({"X": x, "Y": y, "Z": z, "val": z}));
            }
            rows.push(json!({"X": x, "Y": y, "Z": 500.0, "vx": 0.0, "vy": 0.0, "vz": 1.0}));
        }
    }
    let settings = json!({"interpolatortype": "P2", "nelements": 20, "buffer": 0.3});
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let text = recipe_text_raw(&[foliation("a", settings, &rows)]);
    let mut engine =
        Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), opts).expect("engine");
    let report = engine.update().expect("build");
    assert_eq!(report.built, ["a"]);
    assert!(report.reports.iter().all(|r| r.converged));

    let points = [
        300.0, 400.0, 300.0, 600.0, 450.0, 500.0, 520.0, 700.0, 700.0,
    ];
    let values = engine.evaluate_feature("a", &points).expect("values");
    assert_eq!(values.len(), 3);
    for (value, point) in values.iter().zip(points.as_chunks::<3>().0) {
        // 5 % of the side of the box.
        assert!((value - point[2]).abs() < 50.0, "{point:?}: {value}");
    }
}

/// A P2 foliation with the default `nelements` (10000) builds. The solver needs more than
/// its default of 5000 iterations. The fast test of the `max_iter` setting is `golden_p2_job`.
#[test]
#[ignore = "slow: about 18 minutes in release"]
fn golden_p2_builds_with_the_default_size() {
    let case =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/model_golden/cases/an_flat_layers");
    let text = std::fs::read_to_string(case.join("recipe.yaml")).expect("recipe");
    assert!(text.contains("interpolatortype: FDI"));
    let text = text.replacen("interpolatortype: FDI", "interpolatortype: P2", 1);
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut engine =
        Model::from_recipe_str(&text, false, Some(&case), Arc::new(StandardFactory), opts)
            .expect("engine");
    let job = engine.instructions("strati").expect("job");
    let nodes = job.mesh.as_ref().expect("mesh").support.nodes().len();
    let start = std::time::Instant::now();
    let report = engine.update().expect("build");
    println!("{nodes} nodes, {:?}, {:?}", start.elapsed(), report.reports);
    assert_eq!(report.built, ["strati"]);
    assert!(report.reports.iter().all(|r| r.converged));
}
