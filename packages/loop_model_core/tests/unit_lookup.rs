//! Tests of the unit lookup on hand-made snapshots.

pub mod common;

use loop_common_core::bbox::BoundingBox;
use loop_common_core::grid::StructuredGrid3D;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::fault::{BlockSettings, Extension, FaultChain, GridField, Region};
use loop_model_core::mesh::field::SupportField;
use loop_model_core::model::{Feature, Group, ModelSnapshot};
use std::path::Path;
use std::sync::Arc;

const N: usize = 11;

/// A grid on [-5, 5]^3 with node values `f(x, y, z)`.
fn grid(f: impl Fn(f64, f64, f64) -> f64) -> GridField {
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

/// A feature with the value z and the given regions.
fn feature(regions: Vec<Region>) -> Option<Arc<Feature>> {
    Some(Arc::new(Feature {
        name: "f".into(),
        field: SupportField::Grid(grid(|_, _, z| z)),
        order: vec![],
        regions,
    }))
}

/// A feature with the value NaN everywhere.
fn nan_feature() -> Option<Arc<Feature>> {
    Some(Arc::new(Feature {
        name: "nan".into(),
        field: SupportField::Grid(grid(|_, _, _| f64::NAN)),
        order: vec![],
        regions: vec![],
    }))
}

fn group(name: &str, feature: Option<usize>, ids: Vec<i64>, boundaries: Vec<f64>) -> Group {
    Group {
        name: name.into(),
        feature,
        ids,
        boundaries,
        path: Vec::new(),
    }
}

fn model(
    features: Vec<Option<Arc<Feature>>>,
    groups: Vec<Group>,
    basement: Option<i64>,
) -> ModelSnapshot {
    ModelSnapshot {
        chain: FaultChain {
            faults: vec![],
            block: BlockSettings {
                side_epsilon: 1e-9,
                extension: Extension::Smooth,
                exact: 0.25,
                limit: 0.5,
                step: 1e-3,
            },
        },
        features,
        groups: Arc::new(groups),
        bounds: BoundingBox {
            origin: [-5.0; 3],
            maximum: [5.0; 3],
        },
        basement,
        frame_directions: Default::default(),
    }
}

/// One group on the value z: units 1 and 2, boundaries -4, 0, 4.
fn one_group(basement: Option<i64>) -> ModelSnapshot {
    model(
        vec![feature(vec![])],
        vec![group("g0", Some(0), vec![1, 2], vec![-4.0, 0.0, 4.0])],
        basement,
    )
}

fn at_z(m: &ModelSnapshot, zs: &[f64]) -> Vec<i64> {
    let pts: Vec<[f64; 3]> = zs.iter().map(|&z| [0.0, 0.0, z]).collect();
    m.lookup_units(&pts, 1).unwrap()
}

#[test]
fn lookup_outside_bounds_gives_minus_one() {
    let m = one_group(Some(9));
    let pts = [
        [6.0, 0.0, 1.0],
        [0.0, -5.5, 1.0],
        [0.0, 0.0, 5.5],
        [0.0, 0.0, 1.0],
    ];
    assert_eq!(m.lookup_units(&pts, 1).unwrap(), vec![-1, -1, -1, 2]);
}

#[test]
fn lookup_above_top_boundary_gives_top_unit() {
    let m = one_group(Some(9));
    assert_eq!(at_z(&m, &[4.5, 5.0]), vec![2, 2]);
}

#[test]
fn lookup_below_base_gives_basement() {
    let m = one_group(Some(9));
    assert_eq!(at_z(&m, &[-4.5, -5.0]), vec![9, 9]);
}

#[test]
fn lookup_without_basement_uses_the_lowest_unit_of_a_higher_group() {
    // G1 is above G0. Its value z is below its base 1.0: the lowest unit of
    // G1 is open below.
    let m = model(
        vec![feature(vec![]), feature(vec![])],
        vec![
            group("g0", Some(0), vec![1, 2], vec![-4.0, 0.0, 4.0]),
            group("g1", Some(1), vec![3, 4], vec![1.0, 2.0, 3.0]),
        ],
        None,
    );
    assert_eq!(at_z(&m, &[-2.0, 0.5, 1.5, 2.5]), vec![3, 3, 3, 4]);
}

#[test]
fn lookup_without_basement_and_without_value_gives_minus_one() {
    let m = model(
        vec![feature(vec![])],
        vec![group("g0", None, vec![1, 2], vec![-4.0, 0.0, 4.0])],
        None,
    );
    assert_eq!(at_z(&m, &[-2.0, 2.0]), vec![-1, -1]);
}

#[test]
fn lookup_value_on_a_contact_gives_the_unit_above() {
    let m = one_group(Some(9));
    // z = -4 is the base, z = 0 is the contact, z = 4 is the top boundary.
    assert_eq!(at_z(&m, &[-4.0, 0.0, 4.0]), vec![1, 2, 2]);
}

#[test]
fn lookup_youngest_group_with_a_value_wins() {
    let m = model(
        vec![feature(vec![]), feature(vec![])],
        vec![
            group("g0", Some(0), vec![1, 2], vec![-4.0, 0.0, 4.0]),
            group("g1", Some(1), vec![3], vec![-1.0, 1.0]),
        ],
        Some(9),
    );
    assert_eq!(at_z(&m, &[-2.0, 0.5, 3.0]), vec![3, 3, 3]);
}

#[test]
fn lookup_skips_a_group_with_no_feature_or_a_nan_value() {
    let m = model(
        vec![feature(vec![]), nan_feature()],
        vec![
            group("g0", Some(0), vec![1, 2], vec![-4.0, 0.0, 4.0]),
            group("g1", None, vec![3], vec![-5.0, 5.0]),
            group("g2", Some(1), vec![4], vec![-5.0, 5.0]),
        ],
        Some(9),
    );
    assert_eq!(at_z(&m, &[-2.0, 2.0]), vec![1, 2]);
}

#[test]
fn lookup_top_unit_with_no_top_boundary_is_open_above() {
    let m = model(
        vec![feature(vec![])],
        vec![group("g0", Some(0), vec![1, 2], vec![-4.0, 0.0, f64::NAN])],
        Some(9),
    );
    assert_eq!(at_z(&m, &[-2.0, 0.0, 1.0, 4.5]), vec![1, 2, 2, 2]);
}

#[test]
fn lookup_nan_boundary_between_finite_boundaries_gives_minus_one() {
    let m = model(
        vec![feature(vec![])],
        vec![group(
            "g0",
            Some(0),
            vec![1, 2, 3],
            vec![-4.0, f64::NAN, 2.0, 4.0],
        )],
        Some(9),
    );
    // The value -1 is between -4 and 2 over the NaN boundary.
    assert_eq!(at_z(&m, &[-1.0]), vec![-1]);
    // The value 3 is between the finite boundaries 2 and 4.
    assert_eq!(at_z(&m, &[3.0]), vec![3]);
}

#[test]
fn lookup_no_group_value_gives_basement_or_minus_one() {
    let groups = || vec![group("g0", None, vec![1, 2], vec![-4.0, 0.0, 4.0])];
    let m = model(vec![feature(vec![])], groups(), Some(9));
    assert_eq!(at_z(&m, &[-2.0, 2.0]), vec![9, 9]);
    let m = model(vec![nan_feature()], groups(), Some(9));
    assert_eq!(at_z(&m, &[-2.0, 2.0]), vec![9, 9]);
    let m = model(vec![nan_feature()], groups(), None);
    assert_eq!(at_z(&m, &[-2.0, 2.0]), vec![-1, -1]);
}

/// G1 above G0. G1 erodes: it has a value only where x <= 0.
fn eroded_model() -> ModelSnapshot {
    let region = Region::Unconformity {
        field: Arc::new(SupportField::Grid(grid(|x, _, _| x))),
        faults: vec![],
        value: 0.0,
        sign: true,
    };
    model(
        vec![feature(vec![]), feature(vec![region])],
        vec![
            group("g0", Some(0), vec![1, 2], vec![-4.0, 0.0, 4.0]),
            group("g1", Some(1), vec![3], vec![-1.0, 1.0]),
        ],
        Some(9),
    )
}

#[test]
fn lookup_eroding_group_wins_only_where_it_has_a_value() {
    let m = eroded_model();
    let pts = [
        [-2.0, 0.0, -2.0], // G1 has a value
        [-2.0, 0.0, 2.0],  // G1 has a value
        [2.0, 0.0, -2.0],  // G1 eroded: G0
        [2.0, 0.0, 2.0],   // G1 eroded: G0
    ];
    assert_eq!(m.lookup_units(&pts, 1).unwrap(), vec![3, 3, 1, 2]);
}

#[test]
fn lookup_result_does_not_depend_on_the_thread_count() {
    let m = eroded_model();
    let n = 2000;
    let pts: Vec<[f64; 3]> = (0..n)
        .map(|i| {
            [
                -5.5 + 11.0 * i as f64 / n as f64,
                -4.0 + 8.0 * ((7 * i) % n) as f64 / n as f64,
                -5.5 + 11.0 * ((13 * i) % n) as f64 / n as f64,
            ]
        })
        .collect();
    let a = m.lookup_units(&pts, 1).unwrap();
    let b = m.lookup_units(&pts, 4).unwrap();
    assert_eq!(a, b);
    assert!(a.contains(&3));
    assert!(a.contains(&-1));
}

/// SC-003: no point of a regular grid of cell centres has the unit id -1.
fn assert_no_missing_id(case: &str) {
    const CELLS: usize = 20;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case);
    let recipe = common::v3::v3_recipe(&folder.join("recipe.yaml"));
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut engine =
        Model::from_recipe_file(&recipe, Arc::new(StandardFactory), options).expect("engine");
    engine.update().expect("update");

    let bounds = &engine.recipe().model.bounding_box;
    let (origin, maximum) = (bounds.origin, bounds.maximum);
    let centre = |a: usize, i: usize| {
        origin[a] + (i as f64 + 0.5) * ((maximum[a] - origin[a]) / CELLS as f64)
    };
    let mut points = Vec::with_capacity(3 * CELLS * CELLS * CELLS);
    for i in 0..CELLS {
        for j in 0..CELLS {
            for k in 0..CELLS {
                points.extend([centre(0, i), centre(1, j), centre(2, k)]);
            }
        }
    }
    let ids = engine.evaluate_ids(&points).expect("ids");
    assert_eq!(ids.len(), CELLS * CELLS * CELLS);
    let missing: Vec<[f64; 3]> = points
        .as_chunks::<3>()
        .0
        .iter()
        .zip(&ids)
        .filter(|(_, id)| **id == -1)
        .map(|(p, _)| *p)
        .collect();
    assert!(
        missing.is_empty(),
        "{} points have the id -1, the first is {:?}",
        missing.len(),
        missing.first()
    );
}

#[test]
fn sc003_an_flat_layers_has_no_point_with_the_id_minus_one() {
    assert_no_missing_id("an_flat_layers");
}

#[test]
fn sc003_an_erosional_unconformity_has_no_point_with_the_id_minus_one() {
    assert_no_missing_id("an_erosional_unconformity");
}

/// SC-006: the lookup of unit ids costs at most 10 % more than the evaluation of the group
/// functions alone. The ratio is printed. It is a limit only when the variable
/// `LOOP_TIMING_ASSERT` is set.
#[test]
#[ignore = "timed test: run with --release and --include-ignored"]
fn sc006_lookup_overhead() {
    const POINTS: usize = 1_000_000;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join("an_erosional_unconformity");
    let recipe = common::v3::v3_recipe(&folder.join("recipe.yaml"));
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut engine =
        Model::from_recipe_file(&recipe, Arc::new(StandardFactory), options).expect("engine");
    engine.update().expect("update");

    let bounds = &engine.recipe().model.bounding_box;
    let (origin, maximum) = (bounds.origin, bounds.maximum);
    let mut points = Vec::with_capacity(3 * POINTS);
    for i in 0..POINTS {
        for a in 0..3 {
            let t = ((i * (7 + 2 * a) + 13 * a) % POINTS) as f64 / POINTS as f64;
            points.push(origin[a] + t * (maximum[a] - origin[a]));
        }
    }

    let snapshot = engine.snapshot();
    assert!(snapshot.groups.len() >= 2, "the model has 2 groups");
    let names: Vec<String> = snapshot
        .groups
        .iter()
        .filter_map(|g| g.feature)
        .filter_map(|i| snapshot.features[i].as_ref())
        .map(|f| f.name.clone())
        .collect();
    assert!(names.len() >= 2, "the groups have features");

    let start = std::time::Instant::now();
    let mut sum = 0.0;
    for name in &names {
        let values = engine.evaluate_feature(name, &points).expect("values");
        sum += values.iter().filter(|v| v.is_finite()).sum::<f64>();
    }
    let functions = start.elapsed();

    let start = std::time::Instant::now();
    let ids = engine.evaluate_ids(&points).expect("ids");
    let lookup = start.elapsed();

    assert_eq!(ids.len(), POINTS);
    let ratio = lookup.as_secs_f64() / functions.as_secs_f64();
    println!(
        "sc006 group functions {functions:?} (sum {sum}), evaluate_ids {lookup:?}, ratio {ratio:.3}"
    );
    if std::env::var_os("LOOP_TIMING_ASSERT").is_some() {
        assert!(ratio < 1.10, "the ratio is {ratio:.3}");
    }
}
