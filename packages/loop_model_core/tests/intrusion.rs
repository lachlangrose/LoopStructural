//! Tests of the build of an intrusion from the recipe (spec 032): a tabular sill in a flat host.

#![cfg(feature = "recipe")]

pub mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model, UpdateReport};
use loop_model_core::report_json;
use loop_model_core::surfaces::Isovalues;
use serde_json::{Value, json};

/// The name of the intrusion feature.
const FEATURE: &str = "sill_feature";

/// The centre of the sill.
const CENTRE: [f64; 3] = [500.0, 500.0, 500.0];
/// The length of the sill along the direction (1, 0, 0).
const LENGTH: f64 = 600.0;
/// The width of the sill along the third frame axis (+y).
const WIDTH: f64 = 400.0;
/// The thickness of the sill across the host layers.
const THICKNESS: f64 = 50.0;
/// The side of the box.
const SIDE: f64 = 1000.0;
/// The size of a cell of the model grid.
const CELL: f64 = 25.0;

// ---- the model ----

/// Make an engine with the real methods and no job source.
fn engine(text: &str) -> Model {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(text, true, None, Arc::new(StandardFactory), options).expect("engine")
}

/// A simple generator of numbers in [0, 1): a linear congruential generator.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The rows of the unit "strat": flat layers, the value is `z - 500` and the normal points up.
fn host_rows() -> Vec<Value> {
    let mut rows = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(json!([
                    "strat",
                    "value",
                    x,
                    y,
                    z,
                    z - 500.0,
                    null,
                    null,
                    null
                ]));
                rows.push(json!(["strat", "orientation", x, y, z, null, 0, 0, 1]));
            }
        }
    }
    rows
}

/// A row of the unit "sill".
fn sill_row(kind: &str, p: [f64; 3]) -> Value {
    let value = if kind == "contact" {
        json!(0.0)
    } else {
        Value::Null
    };
    json!(["sill", kind, p[0], p[1], p[2], value, null, null, null])
}

/// A point of the plan: the sill coordinates `rho` and the angle give a point at height `z`.
fn plan_point(rho: f64, angle: f64, z: f64) -> [f64; 3] {
    [
        CENTRE[0] + rho * 0.5 * LENGTH * angle.cos(),
        CENTRE[1] + rho * 0.5 * WIDTH * angle.sin(),
        z,
    ]
}

/// The rows of the sill: `contacts` on the margin, `inside` and `outside` points.
fn sill_rows(contacts: usize, inside: usize, outside: usize) -> Vec<Value> {
    let mut rng = Lcg(12345);
    let mut rows = Vec::new();
    let half = THICKNESS / 2.0;
    let tau = std::f64::consts::TAU;
    // The top and bottom faces, inside the ellipse, and the rim.
    let faces = contacts * 7 / 20;
    for i in 0..contacts {
        let angle = tau * rng.next();
        let point = if i < 2 * faces {
            let rho = rng.next().sqrt();
            let z = if i % 2 == 0 {
                CENTRE[2] + half
            } else {
                CENTRE[2] - half
            };
            plan_point(rho, angle, z)
        } else {
            plan_point(1.0, angle, CENTRE[2] + half * (2.0 * rng.next() - 1.0))
        };
        rows.push(sill_row("contact", point));
    }
    for _ in 0..inside {
        let rho = 0.8 * rng.next().sqrt();
        let z = CENTRE[2] + 14.0 * (2.0 * rng.next() - 1.0);
        rows.push(sill_row("inside", plan_point(rho, tau * rng.next(), z)));
    }
    for i in 0..outside {
        let angle = tau * rng.next();
        let point = if i % 2 == 0 {
            // Above or below the sill.
            let dz = 100.0 + 200.0 * rng.next();
            let z = if i % 4 == 0 {
                CENTRE[2] + dz
            } else {
                CENTRE[2] - dz
            };
            plan_point(0.8 * rng.next().sqrt(), angle, z)
        } else {
            // Beside the sill, at the level of the sill.
            plan_point(
                1.33,
                angle.cos().signum() * 0.2,
                CENTRE[2] + 25.0 * (rng.next() - 0.5),
            )
        };
        rows.push(sill_row("outside", point));
    }
    rows
}

/// The text of the recipe of the host with the sill. `rows` are the rows of the unit "sill".
fn recipe(rows: Vec<Value>) -> String {
    let features = [
        json!({"kind": "foliation", "name": "host", "settings": {"nelements": 1000}}).to_string(),
        json!({
            "kind": "intrusion",
            "name": FEATURE,
            "host": "host",
            "direction": [1, 0, 0],
            // cell 25 m, as plan D10
            "settings": {"nelements": 64000},
            "shape": {
                "type": "tabular",
                "centre": CENTRE,
                "length": LENGTH,
                "width": WIDTH,
                "thickness": THICKNESS,
            },
        })
        .to_string(),
    ];
    let mut root: Value = serde_json::from_str(&recipe_text_raw(&features)).expect("recipe");
    root["model"]["bounding_box"]["nsteps"] = json!([40, 40, 40]);
    root["model"]["history"] = json!([
        {"kind": "unit", "name": "strat", "id": 1, "group": {"feature": "host"}},
        {"kind": "intrusion", "name": "sill", "feature": FEATURE, "id": 2},
    ]);
    let mut table = host_rows();
    table.extend(rows);
    root["model"]["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
        "data": table,
    }});
    root.to_string()
}

/// Make the engine of the standard sill and do the first update.
fn built(rows: Vec<Value>) -> (Model, UpdateReport) {
    let mut engine = engine(&recipe(rows));
    let report = engine.update().expect("update");
    (engine, report)
}

/// The rows of the standard sill: 200 contact rows, 20 inside and 20 outside.
fn standard_rows() -> Vec<Value> {
    sill_rows(200, 20, 20)
}

/// The points of the rows of one kind.
fn points_of(rows: &[Value], kind: &str) -> Vec<f64> {
    rows.iter()
        .filter(|r| r[1] == kind)
        .flat_map(|r| (2..5).map(|i| r[i].as_f64().expect("coordinate")))
        .collect()
}

/// The values of the intrusion feature at the points of the rows of one kind.
fn values_at(engine: &Model, rows: &[Value], kind: &str) -> Vec<f64> {
    engine
        .evaluate_feature(FEATURE, &points_of(rows, kind))
        .expect("values of the intrusion")
}

/// Find the zero of the intrusion feature between two heights on the line x = 500, y = 500.
fn zero_between(engine: &Model, mut low: f64, mut high: f64) -> f64 {
    let at = |z: f64| {
        engine
            .evaluate_feature(FEATURE, &[500.0, 500.0, z])
            .expect("value")[0]
    };
    let sign = at(low).signum();
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if at(middle).signum() == sign {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

// ---- the checks ----

#[test]
fn us1_the_sill_is_built_and_is_not_an_event_that_is_not_built() {
    let (_engine, report) = built(standard_rows());
    assert!(
        report.built.iter().any(|n| n == FEATURE),
        "built: {:?}",
        report.built
    );
    assert!(
        !report
            .not_built_events
            .iter()
            .any(|n| n == "sill" || n == FEATURE),
        "not built events: {:?}",
        report.not_built_events
    );
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
}

#[test]
fn us1_the_contacts_have_a_mean_misfit_of_at_most_2_5_metres() {
    // SC-001.
    let rows = standard_rows();
    let (engine, _) = built(rows.clone());
    let values = values_at(&engine, &rows, "contact");
    assert_eq!(values.len(), 200);
    let mean = values.iter().map(|v| v.abs()).sum::<f64>() / values.len() as f64;
    assert!(mean <= 2.5, "mean |f| at contacts: {mean}");
}

#[test]
fn us1_inside_points_are_negative_and_outside_points_are_positive() {
    let rows = standard_rows();
    let (engine, _) = built(rows.clone());
    for v in values_at(&engine, &rows, "inside") {
        assert!(v < 0.0, "inside: {v}");
    }
    for v in values_at(&engine, &rows, "outside") {
        assert!(v > 0.0, "outside: {v}");
    }
}

#[test]
fn us1_the_report_misfit_is_the_largest_value_at_the_contacts() {
    let rows = standard_rows();
    let (engine, report) = built(rows.clone());
    let largest = values_at(&engine, &rows, "contact")
        .iter()
        .fold(0.0_f64, |m, v| m.max(v.abs()));
    let json = report_json::update_report(&report);
    let misfit = json["reports"]
        .as_array()
        .expect("reports")
        .iter()
        .find_map(|r| r.get("largest_contact_misfit").and_then(Value::as_f64))
        .expect("the report has the key largest_contact_misfit");
    assert!(
        (misfit - largest).abs() <= 1e-6 * (1.0 + largest),
        "report {misfit}, found {largest}"
    );
}

#[test]
fn us1_the_zero_surface_is_closed_away_from_the_box_faces() {
    // SC-002: a boundary edge is an edge of one triangle.
    let (engine, _) = built(standard_rows());
    let result = engine
        .isosurfaces(FEATURE, &Isovalues::Values(vec![0.0]), None)
        .expect("surface of the sill");
    assert_eq!(result.surfaces.len(), 1, "skipped: {:?}", result.skipped);
    let surface = &result.surfaces[0];
    assert!(!surface.triangles.is_empty(), "no triangles");
    let mut uses: HashMap<(u32, u32), usize> = HashMap::new();
    for t in &surface.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *uses.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let far = |i: u32| {
        surface.vertices[i as usize]
            .iter()
            .all(|&c| c.min(SIDE - c) > CELL)
    };
    let open = uses
        .iter()
        .filter(|&(&(a, b), &n)| n == 1 && far(a) && far(b))
        .count();
    assert_eq!(open, 0, "boundary edges away from the box faces");
}

#[test]
fn us1_the_gradient_is_finite_at_10000_random_points() {
    // SC-004.
    let (engine, _) = built(standard_rows());
    let mut rng = Lcg(777);
    let points: Vec<[f64; 3]> = (0..10_000)
        .map(|_| [0, 1, 2].map(|_| 10.0 + 980.0 * rng.next()))
        .collect();
    let gradients = engine
        .evaluate_gradients(FEATURE, &points)
        .expect("gradients");
    assert_eq!(gradients.len(), points.len());
    let bad = gradients
        .iter()
        .filter(|g| g.iter().any(|c| !c.is_finite()))
        .count();
    assert_eq!(bad, 0, "points with a gradient that is not finite");
}

#[test]
fn us1_the_thickness_at_the_centre_is_50_metres() {
    // Scenario 12: the two zeros of the value on the vertical line through the centre.
    let (engine, _) = built(standard_rows());
    let bottom = zero_between(&engine, 400.0, 500.0);
    let top = zero_between(&engine, 500.0, 600.0);
    let thickness = top - bottom;
    assert!(
        (thickness - THICKNESS).abs() <= 2.5,
        "thickness {thickness} (bottom {bottom}, top {top})"
    );
}

#[test]
#[ignore = "loads a sill with 1,000,000 contact rows: run it by hand"]
fn us1_a_million_contact_rows_reach_the_job() {
    // The contact rows are the value rows of the job of the intrusion feature.
    let engine = engine(&recipe(sill_rows(1_000_000, 20, 20)));
    let job = engine.instructions(FEATURE).expect("job of the sill");
    let table = &job.data.value;
    assert_eq!(table.values.len() / table.cols, 1_000_000);
}
