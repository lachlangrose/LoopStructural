//! Tests of the cut, the unit, the faults, the domain fault list, the impact report and the
//! block model of a native intrusion (spec 032, scenarios 2, 7, 8 and 11; FR-010, FR-011,
//! FR-012, FR-021).
//!
//! The box is `[0, 1000]^3` with `nsteps` [40, 40, 40]. The foliation "strat" is flat (the
//! value is `z`). The group "strat" has the units "lower" (id 1, from z = 0 to 500) and "upper"
//! (id 2). The sill is a tabular intrusion with the centre (500, 500, 500), the length 600
//! along x, the width 400 along y and the thickness 50 (id 9). Its shape in frame coordinates
//! is `max(|c0| - 25, (rho - 1) * 200)` with `c0 = z - 500` and
//! `rho = sqrt(((x - 500) / 300)^2 + ((y - 500) / 200)^2)`.
//!
//! The intrusion feature has a value at each point. The value is below 0 inside the sill and
//! above 0 outside. The unit lookup gives the id of the sill only where `f <= 0`. The tests use
//! the sign of the value, so each one is true for a value at the contact of either sign.

#![cfg(feature = "recipe")]

pub mod common;

use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_io_core::{UNIT_ID, Values};
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::recipe::{CutEntry, Feature, Keep};
use loop_model_core::surfaces::BlockModelRequest;
use loop_model_core::{CellValue, DataTarget, Edit, Effect, RowEdit};
use serde_json::{Value, json};

/// The id of the sill.
const SILL_ID: i64 = 9;

/// The throw of each fault of this file.
const THROW: f64 = 100.0;

/// The sill: centre, half length, half width and half thickness.
const CENTRE: [f64; 3] = [500.0, 500.0, 500.0];
const HALF_LENGTH: f64 = 300.0;
const HALF_WIDTH: f64 = 200.0;
const HALF_THICKNESS: f64 = 25.0;

// ---- the shape ----

/// The shape function of the sill at a world point: below 0 inside, above 0 outside.
fn shape(p: [f64; 3]) -> f64 {
    let c0 = p[2] - CENTRE[2];
    let rho = (((p[0] - CENTRE[0]) / HALF_LENGTH).powi(2)
        + ((p[1] - CENTRE[1]) / HALF_WIDTH).powi(2))
    .sqrt();
    (c0.abs() - HALF_THICKNESS).max((rho - 1.0) * 200.0)
}

/// A simple linear congruential generator: the same points on each run.
struct Lcg(u64);

impl Lcg {
    /// A number in [0, 1).
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A number in [a, b).
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

/// A point on the plan ellipse of the relative radius `rho`, at the height `z`.
fn on_plan(rng: &mut Lcg, rho: f64, z: f64) -> [f64; 3] {
    let angle = rng.range(0.0, std::f64::consts::TAU);
    [
        CENTRE[0] + rho * HALF_LENGTH * angle.cos(),
        CENTRE[1] + rho * HALF_WIDTH * angle.sin(),
        z,
    ]
}

/// Points on the margin of the sill (`f = 0`): the 2 faces and the rim.
fn contact_points(seed: u64, count: usize) -> Vec<[f64; 3]> {
    let mut rng = Lcg(seed);
    let mut out = Vec::new();
    for k in 0..count {
        let p = match k % 5 {
            0 | 1 => {
                let rho = 0.95 * rng.next().sqrt();
                on_plan(&mut rng, rho, CENTRE[2] + HALF_THICKNESS)
            }
            2 | 3 => {
                let rho = 0.95 * rng.next().sqrt();
                on_plan(&mut rng, rho, CENTRE[2] - HALF_THICKNESS)
            }
            _ => {
                let z = rng.range(CENTRE[2] - 20.0, CENTRE[2] + 20.0);
                on_plan(&mut rng, 1.0, z)
            }
        };
        out.push(p);
    }
    out
}

/// Points inside the sill, at least 10 from the margin.
fn inside_points(seed: u64, count: usize) -> Vec<[f64; 3]> {
    let mut rng = Lcg(seed);
    (0..count)
        .map(|_| {
            let rho = 0.8 * rng.next().sqrt();
            let z = rng.range(CENTRE[2] - 12.0, CENTRE[2] + 12.0);
            on_plan(&mut rng, rho, z)
        })
        .collect()
}

/// Points outside the sill, at least 20 from the margin.
fn outside_points(seed: u64, count: usize) -> Vec<[f64; 3]> {
    let mut rng = Lcg(seed);
    let mut out = Vec::new();
    while out.len() < count {
        let p = [
            rng.range(50.0, 950.0),
            rng.range(50.0, 950.0),
            rng.range(50.0, 950.0),
        ];
        if shape(p) > 20.0 {
            out.push(p);
        }
    }
    out
}

/// The points that the younger fault moves, and the points near its plane, are not used:
/// the points of the data keep 100 away from the plane x = 600.
fn away_from(points: Vec<[f64; 3]>, x: f64) -> Vec<[f64; 3]> {
    points
        .into_iter()
        .filter(|p| (p[0] - x).abs() > 100.0)
        .collect()
}

/// The point after a fault on the plane `x = plane` with the throw `THROW`: the side of the
/// positive normal (+x) moves down by `THROW`: the engine restores a point of this side by +`THROW` along the slip vector (+z).
fn displaced(p: [f64; 3], plane: f64) -> [f64; 3] {
    if p[0] > plane {
        [p[0], p[1], p[2] - THROW]
    } else {
        p
    }
}

fn flat(points: &[[f64; 3]]) -> Vec<f64> {
    points.iter().flatten().copied().collect()
}

// ---- the recipe ----

/// The JSON text of a fault on the plane `x = plane`. The positive side of the normal (+x)
/// moves down by `THROW` (a restore moves it by +`THROW` along +z).
fn fault_entry(name: &str, plane: f64) -> String {
    let center = [plane, 500.0, 500.0];
    let normal = [1.0, 0.0, 0.0];
    let slip = [0.0, 0.0, 1.0];
    let across = [0.0, -1.0, 0.0];
    let mut rows = Vec::new();
    for s in [-300.0, 0.0, 300.0] {
        for u in [-300.0, 0.0, 300.0] {
            let p: [f64; 3] = std::array::from_fn(|k| center[k] + s * slip[k] + u * across[k]);
            rows.push(json!([p[0], p[1], p[2], 0.0, null, null, null, 0.0]));
        }
    }
    rows.push(json!([
        center[0], center[1], center[2], null, normal[0], normal[1], normal[2], 0.0
    ]));
    json!({
        "kind": "fault",
        "name": name,
        "displacement": THROW,
        "steps": 10,
        "profile": {
            "type": "displacement",
            "scale": 1.0,
            "gx": {
                "type": "composite",
                "negative": {"type": "zeros"},
                "positive": {"type": "ones"},
            },
            "gy": {"type": "ones"},
            "gz": {"type": "ones"},
        },
        "settings": {
            "fault_buffer": 0.2,
            "fault_center": center,
            "fault_dip": 90,
            "fault_dip_anisotropy": 0.0,
            "fault_trace_anisotropy": 0.0,
            "fault_normal_vector": normal,
            "fault_slip_vector": slip,
            "force_mesh_geometry": false,
            "intermediate_axis": 2000.0,
            "major_axis": 2000.0,
            "minor_axis": 1000.0,
            "interpolatortype": "FDI",
            "points": false,
            "nelements": 1000,
        },
        "data_source": {"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"],
            "data": rows,
        }},
    })
    .to_string()
}

/// The foliation "strat": no data of its own, the table of the model gives the rows.
fn strat_feature() -> String {
    json!({"kind": "foliation", "name": "strat", "settings": {"nelements": 1000, "interpolatortype": "FDI"}})
        .to_string()
}

/// The feature of the sill.
fn sill_feature() -> String {
    json!({
        "kind": "intrusion",
        "name": "sill_feature",
        "host": "strat",
        "direction": [1, 0, 0],
        // cell 25 m, as plan D10
        "settings": {"nelements": 64000},
        "shape": {
            "type": "tabular",
            "centre": CENTRE,
            "length": 2.0 * HALF_LENGTH,
            "width": 2.0 * HALF_WIDTH,
            "thickness": 2.0 * HALF_THICKNESS,
        },
    })
    .to_string()
}

/// The rows of the host: the value is `z`, the normal points up. A younger fault on the plane
/// `x = plane` moves the rows of its positive side (down): they are given at their present-day
/// position, with the value of the restored position.
fn host_rows(younger_plane: Option<f64>) -> Vec<Value> {
    let mut rows = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for y in [150.0, 350.0, 650.0, 850.0] {
            for z in [200.0, 500.0, 800.0] {
                let unit = if z < 500.0 { "lower" } else { "upper" };
                let q = younger_plane.map_or([x, y, z], |plane| displaced([x, y, z], plane));
                rows.push(json!([
                    unit, "value", q[0], q[1], q[2], z, null, null, null
                ]));
                rows.push(json!([
                    unit,
                    "orientation",
                    q[0],
                    q[1],
                    q[2],
                    null,
                    0,
                    0,
                    1
                ]));
            }
        }
    }
    rows
}

/// The rows of the sill from the data points: contact, inside and outside rows.
fn sill_rows(contact: &[[f64; 3]], inside: &[[f64; 3]], outside: &[[f64; 3]]) -> Vec<Value> {
    let mut rows = Vec::new();
    for (kind, points) in [
        ("contact", contact),
        ("inside", inside),
        ("outside", outside),
    ] {
        for p in points {
            rows.push(json!([
                "sill", kind, p[0], p[1], p[2], null, null, null, null
            ]));
        }
    }
    rows
}

/// The standard rows of the sill. A point of the data is moved by `moved` (it is the
/// position in the present-day model).
fn standard_rows(moved: impl Fn([f64; 3]) -> [f64; 3]) -> Vec<Value> {
    let contact: Vec<[f64; 3]> = contact_points(11, 200).into_iter().map(&moved).collect();
    let inside: Vec<[f64; 3]> = inside_points(12, 20).into_iter().map(&moved).collect();
    let outside: Vec<[f64; 3]> = outside_points(13, 20).into_iter().map(&moved).collect();
    sill_rows(&contact, &inside, &outside)
}

/// The recipe of the sill. `older` and `younger` are the fault events before and after the
/// sill: each one is a fault name. `truncates` is the list of the event. `rows` are the rows
/// of the sill. `extra_features` and `tail` are more features and more events at the end of
/// the history.
struct Options<'a> {
    older: Vec<(&'a str, f64)>,
    younger: Vec<(&'a str, f64)>,
    truncates: Option<Vec<&'a str>>,
    rows: Vec<Value>,
    extra_features: Vec<String>,
    tail: Vec<Value>,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Options {
            older: vec![],
            younger: vec![],
            truncates: None,
            rows: standard_rows(|p| p),
            extra_features: vec![],
            tail: vec![],
        }
    }
}

/// The text of the recipe.
fn recipe(options: &Options) -> String {
    let mut features = vec![strat_feature(), sill_feature()];
    for (name, plane) in options.older.iter().chain(&options.younger) {
        features.push(fault_entry(name, *plane));
    }
    features.extend(options.extra_features.iter().cloned());
    let mut history = vec![
        json!({"kind": "unit", "name": "lower", "id": 1, "thickness": 500.0, "group": {
            "name": "strat", "feature": "strat", "base_value": 0.0}}),
        json!({"kind": "unit", "name": "upper", "id": 2}),
    ];
    for (name, _) in &options.older {
        history.push(json!({"kind": "fault", "feature": name}));
    }
    let mut sill =
        json!({"kind": "intrusion", "name": "sill", "feature": "sill_feature", "id": SILL_ID});
    if let Some(list) = &options.truncates {
        sill["truncates"] = json!(list);
    }
    history.push(sill);
    for (name, _) in &options.younger {
        history.push(json!({"kind": "fault", "feature": name}));
    }
    history.extend(options.tail.iter().cloned());
    let mut root: Value = serde_json::from_str(&recipe_text_raw(&features)).expect("recipe text");
    root["model"]["bounding_box"]["nsteps"] = json!([40, 40, 40]);
    root["model"]["history"] = Value::Array(history);
    let mut table = host_rows(options.younger.first().map(|(_, plane)| *plane));
    table.extend(options.rows.iter().cloned());
    root["model"]["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
        "data": table,
    }});
    root.to_string()
}

fn load_options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Load the model of `options`. The load must work.
fn load(options: &Options) -> Model {
    Model::from_recipe_str(
        &recipe(options),
        true,
        None,
        Arc::new(StandardFactory),
        load_options(),
    )
    .expect("the sill model loads")
}

/// Load the model of `options` and do the first update. The update must work, and must build
/// the intrusion.
fn built(options: &Options) -> Model {
    let mut model = load(options);
    let report = model.update().expect("the first update");
    assert!(
        report.built.iter().any(|n| n == "sill_feature"),
        "the update must build the intrusion; built: {:?}, blocked: {:?}, not built events: {:?}",
        report.built,
        report.blocked,
        report.not_built_events
    );
    model
}

/// The values of a feature at points.
fn values(model: &Model, feature: &str, points: &[[f64; 3]]) -> Vec<f64> {
    model
        .evaluate_feature(feature, &flat(points))
        .expect("values")
}

/// A value inside the sill: it is finite and it is not above 0.
fn is_inside(v: f64) -> bool {
    v.is_finite() && v <= 0.0
}

/// A value outside the sill: it is finite and it is above 0.
fn is_outside(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

// ---- scenario 2: the cut and the unit ----

#[test]
fn cut_the_foliation_has_no_value_at_the_centre() {
    let model = built(&Options::default());
    let points = [CENTRE, [450.0, 520.0, 510.0], [600.0, 500.0, 490.0]];
    for (p, v) in points.iter().zip(values(&model, "strat", &points)) {
        assert!(v.is_nan(), "strat at {p:?} must have no value: {v}");
    }
    // Outside the sill, the foliation keeps its value `z`.
    let outside = [
        [100.0, 100.0, 300.0],
        [500.0, 500.0, 700.0],
        [900.0, 800.0, 450.0],
    ];
    for (p, v) in outside.iter().zip(values(&model, "strat", &outside)) {
        assert!((v - p[2]).abs() < 5.0, "strat at {p:?}: {v}");
    }
}

#[test]
fn cut_the_intrusion_has_a_value_everywhere() {
    let model = built(&Options::default());
    let inside = inside_points(21, 10);
    for (p, v) in inside.iter().zip(values(&model, "sill_feature", &inside)) {
        assert!(is_inside(v), "sill_feature at {p:?} must be inside: {v}");
    }
    let outside = outside_points(22, 10);
    for (p, v) in outside.iter().zip(values(&model, "sill_feature", &outside)) {
        assert!(is_outside(v), "sill_feature at {p:?} must be outside: {v}");
    }
}

#[test]
fn unit_the_centre_has_the_id_of_the_intrusion() {
    let model = built(&Options::default());
    let ids = model.evaluate_ids(&flat(&[CENTRE])).expect("ids");
    assert_eq!(ids, [SILL_ID]);
    let inside = inside_points(23, 10);
    let ids = model.evaluate_ids(&flat(&inside)).expect("ids");
    assert!(ids.iter().all(|&id| id == SILL_ID), "{ids:?}");
}

#[test]
fn unit_outside_the_intrusion_is_the_unit_of_the_foliation() {
    let model = built(&Options::default());
    let points = [
        [100.0, 100.0, 300.0],
        [500.0, 500.0, 700.0],
        [900.0, 800.0, 800.0],
        [500.0, 500.0, 400.0],
        [100.0, 900.0, 200.0],
    ];
    let ids = model.evaluate_ids(&flat(&points)).expect("ids");
    assert_eq!(ids, [1, 2, 2, 1, 1]);
}

// ---- scenario 7: the faults ----

#[test]
fn faults_an_older_fault_has_no_value_and_no_displacement_inside() {
    let options = Options {
        older: vec![("fault_old", 500.0)],
        ..Options::default()
    };
    let model = built(&options);
    // The points are on the positive side of the fault (x > 500), where it displaces.
    let inside = [
        [550.0, 500.0, 500.0],
        [560.0, 520.0, 510.0],
        [650.0, 500.0, 490.0],
    ];
    let outside = [
        [550.0, 500.0, 700.0],
        [560.0, 520.0, 300.0],
        [650.0, 500.0, 800.0],
    ];
    let in_values = values(&model, "fault_old", &inside);
    let out_values = values(&model, "fault_old", &outside);
    let in_displacement = model
        .evaluate_fault_displacement("fault_old", &flat(&inside))
        .expect("displacement");
    let out_displacement = model
        .evaluate_fault_displacement("fault_old", &flat(&outside))
        .expect("displacement");
    for k in 0..3 {
        assert!(
            in_values[k].is_nan(),
            "fault_old at {:?} must have no value: {}",
            inside[k],
            in_values[k]
        );
        assert!(
            in_displacement[k].is_nan() || in_displacement[k] == 0.0,
            "fault_old displaces {:?}: {}",
            inside[k],
            in_displacement[k]
        );
        assert!(
            out_values[k].is_finite(),
            "fault_old at {:?} keeps its value",
            outside[k]
        );
        assert!(
            (out_displacement[k].abs() - THROW).abs() < 1.0,
            "fault_old at {:?} displaces by {}",
            outside[k],
            out_displacement[k]
        );
    }
}

#[test]
fn faults_an_empty_truncates_list_keeps_the_value_of_the_fault() {
    let options = Options {
        older: vec![("fault_old", 500.0)],
        truncates: Some(vec![]),
        ..Options::default()
    };
    let model = built(&options);
    let inside = [
        [550.0, 500.0, 500.0],
        [560.0, 520.0, 510.0],
        [650.0, 500.0, 490.0],
    ];
    let in_values = values(&model, "fault_old", &inside);
    let in_displacement = model
        .evaluate_fault_displacement("fault_old", &flat(&inside))
        .expect("displacement");
    for k in 0..3 {
        assert!(
            in_values[k].is_finite(),
            "fault_old at {:?} keeps its value: {}",
            inside[k],
            in_values[k]
        );
        assert!(
            (in_displacement[k].abs() - THROW).abs() < 1.0,
            "fault_old at {:?} displaces by {}",
            inside[k],
            in_displacement[k]
        );
    }
}

#[test]
fn faults_a_younger_fault_moves_the_contacts_on_both_sides() {
    // The fault is on the plane x = 600. The data of the sill are in the present-day model:
    // the points of the east side (x > 600) are 100 lower. The test points are other
    // points of the contact, moved in the same way.
    let plane = 600.0;
    let moved = |p: [f64; 3]| displaced(p, plane);
    let keep = |points: Vec<[f64; 3]>| away_from(points, plane);
    let contact: Vec<[f64; 3]> = keep(contact_points(11, 300))
        .into_iter()
        .map(moved)
        .collect();
    let inside: Vec<[f64; 3]> = keep(inside_points(12, 30)).into_iter().map(moved).collect();
    let outside: Vec<[f64; 3]> = keep(outside_points(13, 30))
        .into_iter()
        .map(moved)
        .collect();
    let options = Options {
        younger: vec![("fault_young", plane)],
        rows: sill_rows(&contact, &inside, &outside),
        ..Options::default()
    };
    let model = built(&options);

    let test_points: Vec<[f64; 3]> = keep(contact_points(31, 120));
    assert!(test_points.iter().any(|p| p[0] < plane));
    assert!(test_points.iter().any(|p| p[0] > plane));
    let tolerance = 2.5;
    for p in test_points {
        let q = displaced(p, plane);
        // The faces move up or down by the tolerance: the point is inside on the inner side
        // and outside on the outer side of the contact.
        let face = (p[2] - CENTRE[2]).abs() > HALF_THICKNESS - 1e-6;
        // The shape is sampled at the grid nodes (plan, "Limits"): a face point that is less
        // than one cell (25 m) from the rim is not resolved to the tolerance. Such a point
        // is not tested.
        let rim = (((p[0] - CENTRE[0]) / HALF_LENGTH).powi(2)
            + ((p[1] - CENTRE[1]) / HALF_WIDTH).powi(2))
        .sqrt();
        let near_rim = (rim - 1.0) * 200.0 > -25.0;
        if face && !near_rim {
            let up = if p[2] > CENTRE[2] { 1.0 } else { -1.0 };
            let inner = [q[0], q[1], q[2] - up * tolerance];
            let outer = [q[0], q[1], q[2] + up * tolerance];
            let v = values(&model, "sill_feature", &[inner, outer]);
            assert!(is_inside(v[0]), "{inner:?} must be inside: {}", v[0]);
            assert!(is_outside(v[1]), "{outer:?} must be outside: {}", v[1]);
        }
    }
}

#[test]
fn faults_the_younger_fault_is_in_the_faults_of_the_intrusion() {
    let options = Options {
        younger: vec![("fault_young", 600.0)],
        ..Options::default()
    };
    let model = load(&options);
    let resolved = model
        .definition()
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find_map(|f| match f {
            Feature::Intrusion(e) if e.name == "sill_feature" => Some(e.clone()),
            _ => None,
        })
        .expect("the intrusion is in the resolved recipe");
    assert_eq!(
        resolved.faults.as_deref(),
        Some(&["fault_young".to_string()][..])
    );
}

// ---- scenario 8: the domain fault list ----

/// A crop at the value 0.
fn crop(feature: &str, keep: Keep) -> CutEntry {
    CutEntry {
        feature: feature.into(),
        keep,
        value: 0.0,
    }
}

#[test]
fn domain_a_domain_fault_list_can_name_the_intrusion() {
    let options = Options {
        extra_features: vec![json!({"kind": "domain_fault", "name": "D"}).to_string()],
        tail: vec![json!({
            "kind": "domain_fault", "feature": "D", "positive": ["strat"], "negative": ["sill"],
        })],
        ..Options::default()
    };
    let model = load(&options);
    let cuts = model
        .definition()
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find_map(|f| match f {
            Feature::Intrusion(e) if e.name == "sill_feature" => e.cut_by.clone(),
            _ => None,
        })
        .expect("the intrusion has a cut list");
    assert!(
        cuts.contains(&crop("D", Keep::Below)),
        "the intrusion is on the negative side of D: {cuts:?}"
    );
}

// ---- scenario 11: the impact report ----

/// Apply `edit` and return the names and the effects of the report.
fn impact_of(model: &mut Model, edit: Edit) -> Vec<(String, Effect)> {
    model.edit(edit).expect("edit").features
}

fn set_cell(row: usize, column: &str, value: f64) -> Edit {
    Edit::Data {
        target: DataTarget::Model,
        rows: RowEdit::Set {
            row,
            column: column.to_string(),
            value: CellValue::Float(value),
        },
    }
}

#[test]
fn impact_an_edit_of_a_contact_row_solves_only_the_intrusion() {
    let mut model = load(&Options::default());
    // The rows of the host come first. The first row of the sill is a contact row.
    let first = host_rows(None).len();
    let report = impact_of(&mut model, set_cell(first, "X", 450.0));
    // The cut of the older features changes only their regions: no host solve.
    let solved: Vec<&str> = report
        .iter()
        .filter(|(_, effect)| *effect == Effect::NewSolve)
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(solved, ["sill_feature"]);
    assert!(
        report
            .iter()
            .all(|(name, effect)| name == "sill_feature" || *effect == Effect::ExtentOnly)
    );
}

#[test]
fn impact_an_edit_of_the_host_solves_the_host_and_the_intrusion() {
    let mut model = load(&Options::default());
    let report = impact_of(&mut model, set_cell(0, "val", 190.0));
    assert_eq!(
        report,
        [
            ("strat".to_string(), Effect::NewSolve),
            ("sill_feature".to_string(), Effect::NewSolve),
        ]
    );
}

// ---- the block model ----

#[test]
fn block_model_has_the_id_of_the_intrusion_at_the_cell_centres_with_a_negative_value() {
    let model = built(&Options::default());
    let result = model
        .block_model(&BlockModelRequest::default())
        .expect("block model");
    let b = &result.block_model;
    let ids = match &b
        .data
        .iter()
        .find(|a| a.name == UNIT_ID)
        .expect("the unit id array")
        .values
    {
        Values::Integer(v) => v.clone(),
        other => panic!("integer values expected, found {other:?}"),
    };
    let mut centres = Vec::new();
    for k in 0..b.cells[2] {
        for j in 0..b.cells[1] {
            for i in 0..b.cells[0] {
                for (n, axis) in [i, j, k].into_iter().zip(0..3) {
                    centres.push(b.origin[axis] + (n as f64 + 0.5) * b.cell_sizes[axis]);
                }
            }
        }
    }
    assert_eq!(ids.len(), centres.len() / 3);
    let f = model
        .evaluate_feature("sill_feature", &centres)
        .expect("values");
    let mut inside = 0;
    for (k, (&id, &v)) in ids.iter().zip(&f).enumerate() {
        assert!(v.is_finite(), "cell {k} must have a value: {v}");
        if v < 0.0 {
            inside += 1;
            assert_eq!(id, SILL_ID, "cell {k} has f = {v}");
        } else if v > 0.0 {
            assert_ne!(id, SILL_ID, "cell {k} has f = {v}");
        }
    }
    assert!(inside > 0, "the block model has cells inside the sill");
}

// ---- the surfaces ----

#[test]
fn surfaces_have_a_surface_and_a_value_map_entry_of_the_intrusion_unit() {
    let model = built(&Options::default());
    let result = model
        .stratigraphic_surfaces(None, false, None)
        .expect("surfaces");
    let sill = result
        .surfaces
        .iter()
        .find(|s| s.name == "sill")
        .unwrap_or_else(|| panic!("no surface of the sill; skipped: {:?}", result.skipped));
    assert!(!sill.triangles.is_empty());
    // The surface is the margin of the sill: the shape value is near 0 at each vertex.
    for v in &sill.vertices {
        assert!(shape(*v).abs() < 30.0, "{v:?}: {}", shape(*v));
    }
    let block = model
        .block_model(&BlockModelRequest::default())
        .expect("block model");
    let map = block
        .block_model
        .data
        .iter()
        .find(|a| a.name == UNIT_ID)
        .and_then(|a| a.value_map.as_ref())
        .expect("the value map");
    assert!(map.iter().any(|e| e.id == SILL_ID && e.name == "sill"));
}

// ---- the cut of a younger erode and a younger intrusion ----

/// The `cut_by` list of the feature "sill_feature" in the resolved recipe.
fn sill_cut_by(model: &Model) -> Vec<CutEntry> {
    model
        .definition()
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find_map(|f| match f {
            Feature::Intrusion(e) if e.name == "sill_feature" => {
                Some(e.cut_by.clone().unwrap_or_default())
            }
            _ => None,
        })
        .expect("the feature of the sill")
}

#[test]
fn a_younger_erode_cuts_the_intrusion() {
    let options = Options {
        extra_features: vec![
            json!({"kind": "foliation", "name": "cover",
            "settings": {"nelements": 1000, "interpolatortype": "FDI"}})
            .to_string(),
        ],
        tail: vec![
            json!({"kind": "unconformity", "name": "E1", "type": "erode"}),
            json!({"kind": "unit", "name": "top", "id": 3,
                   "group": {"name": "cover", "feature": "cover"}}),
        ],
        ..Options::default()
    };
    let cuts = sill_cut_by(&load(&options));
    assert!(cuts.iter().any(|c| c.feature == "cover"), "{cuts:?}");
}

#[test]
fn a_younger_erode_leaves_the_intrusion_without_value_above_the_surface() {
    let mut rows = standard_rows(|p| p);
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [600.0, 800.0] {
                rows.push(json!(["top", "value", x, y, z, z, null, null, null]));
                rows.push(json!(["top", "orientation", x, y, z, null, 0, 0, 1]));
            }
        }
    }
    let options = Options {
        rows,
        extra_features: vec![
            json!({"kind": "foliation", "name": "cover",
            "settings": {"nelements": 1000, "interpolatortype": "FDI"}})
            .to_string(),
        ],
        tail: vec![
            json!({"kind": "unconformity", "name": "E1", "type": "erode"}),
            json!({"kind": "unit", "name": "top", "id": 3,
                   "group": {"name": "cover", "feature": "cover", "base_value": 515.0}}),
        ],
        ..Options::default()
    };
    let model = built(&options);
    let sill = values(&model, "sill_feature", &[[500.0, 500.0, 522.0]]);
    assert!(
        sill[0].is_nan(),
        "the sill must have no value above the erode surface: {sill:?}"
    );
}

#[test]
fn a_younger_intrusion_cuts_the_older_intrusion() {
    let rows = (0..4)
        .map(|i| {
            json!([
                "sill2",
                "contact",
                500.0 + 10.0 * i as f64,
                500.0,
                800.0,
                null,
                null,
                null,
                null
            ])
        })
        .chain(standard_rows(|p| p))
        .collect();
    let options = Options {
        rows,
        extra_features: vec![
            json!({
                "kind": "intrusion",
                "name": "sill2_feature",
                "host": "strat",
                "direction": [1, 0, 0],
                "settings": {"nelements": 64000},
                "shape": {"type": "tabular", "centre": [500.0, 500.0, 800.0],
                          "length": 600.0, "width": 400.0, "thickness": 50.0},
            })
            .to_string(),
        ],
        tail: vec![json!({"kind": "intrusion", "name": "sill2",
                          "feature": "sill2_feature", "id": 10})],
        ..Options::default()
    };
    let cuts = sill_cut_by(&load(&options));
    assert!(
        cuts.iter().any(|c| c.feature == "sill2_feature"),
        "{cuts:?}"
    );
}

#[test]
fn an_erode_with_a_truncates_list_cuts_the_intrusion() {
    let mut rows = standard_rows(|p| p);
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [600.0, 800.0] {
                rows.push(json!(["top", "value", x, y, z, z, null, null, null]));
                rows.push(json!(["top", "orientation", x, y, z, null, 0, 0, 1]));
            }
        }
    }
    let options = Options {
        older: vec![("f_old", 950.0)],
        rows,
        extra_features: vec![
            json!({"kind": "foliation", "name": "cover",
                   "settings": {"nelements": 1000, "interpolatortype": "FDI"}})
            .to_string(),
        ],
        tail: vec![
            json!({"kind": "unconformity", "name": "E1", "type": "erode", "truncates": ["f_old"]}),
            json!({"kind": "unit", "name": "top", "id": 3,
                   "group": {"name": "cover", "feature": "cover", "base_value": 515.0}}),
        ],
        ..Options::default()
    };
    let model = built(&options);
    let v = values(&model, "sill_feature", &[[500.0, 500.0, 522.0]]);
    assert!(v[0].is_nan(), "{v:?} {:?}", sill_cut_by(&model));
}
