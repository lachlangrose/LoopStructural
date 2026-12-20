//! Tests of the build of an intrusion in the cases of story 2 of spec 032: an ellipsoid in a
//! flat host, a dyke with a fault as host, and a sill that a younger fault moves (scenarios 1
//! to 3; SC-001, SC-002).
//!
//! The box is `[0, 1000]^3`. The model grid of each intrusion has the cell 25 m (plan D10).

#![cfg(feature = "recipe")]

pub mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::surfaces::Isovalues;
use serde_json::{Value, json};

/// The name of the intrusion feature.
const FEATURE: &str = "intrusion_feature";
/// The centre of each intrusion.
const CENTRE: [f64; 3] = [500.0, 500.0, 500.0];
/// The side of the box.
const SIDE: f64 = 1000.0;
/// The size of a cell of the model grid.
const CELL: f64 = 25.0;
/// The throw of the fault of the faulted case.
const THROW: f64 = 100.0;

// ---- the helpers ----

/// A simple generator of numbers in [0, 1): a linear congruential generator.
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

/// Make an engine with the real methods and no job source.
fn engine(text: &str) -> Model {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(text, true, None, Arc::new(StandardFactory), options).expect("engine")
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

/// A row of the intrusion unit.
fn row(unit: &str, kind: &str, p: [f64; 3]) -> Value {
    let value = if kind == "contact" {
        json!(0.0)
    } else {
        Value::Null
    };
    json!([unit, kind, p[0], p[1], p[2], value, null, null, null])
}

/// The flat list of the coordinates of points.
fn flat(points: &[[f64; 3]]) -> Vec<f64> {
    points.iter().flatten().copied().collect()
}

/// The values of a feature at points.
fn values(model: &Model, feature: &str, points: &[[f64; 3]]) -> Vec<f64> {
    model
        .evaluate_feature(feature, &flat(points))
        .expect("values")
}

/// The mean of the absolute values.
fn mean_abs(values: &[f64]) -> f64 {
    values.iter().map(|v| v.abs()).sum::<f64>() / values.len() as f64
}

/// The number of boundary edges of the 0 isosurface of the intrusion that are farther than one
/// cell from the faces of the box. A boundary edge is an edge of one triangle.
fn open_edges(model: &Model) -> usize {
    let result = model
        .isosurfaces(FEATURE, &Isovalues::Values(vec![0.0]), None)
        .expect("surface of the intrusion");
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
    uses.iter()
        .filter(|&(&(a, b), &n)| n == 1 && far(a) && far(b))
        .count()
}

/// The text of a recipe. `rows` are the rows of the table of the model, `features` the
/// features, and `history` the events.
fn recipe(features: &[String], history: Vec<Value>, rows: Vec<Value>) -> String {
    let mut root: Value = serde_json::from_str(&recipe_text_raw(features)).expect("recipe");
    root["model"]["bounding_box"]["nsteps"] = json!([40, 40, 40]);
    root["model"]["history"] = Value::Array(history);
    root["model"]["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "val", "nx", "ny", "nz"],
        "data": rows,
    }});
    root.to_string()
}

/// The foliation "host": no data of its own, the table of the model gives the rows.
fn host_feature() -> String {
    json!({"kind": "foliation", "name": "host", "settings": {"nelements": 1000}}).to_string()
}

// ---- scenario 1: the ellipsoid ----

/// The radii of the ellipsoid along the frame coordinates 0 (z), 1 (x) and 2 (y).
const RADII: [f64; 3] = [150.0, 300.0, 200.0];

/// The point of the ellipsoid scaled by `scale` in the direction of a random unit vector.
fn ellipsoid_point(rng: &mut Lcg, scale: f64) -> [f64; 3] {
    let z = rng.range(-1.0, 1.0);
    let angle = rng.range(0.0, std::f64::consts::TAU);
    let r = (1.0 - z * z).sqrt();
    let unit = [z, r * angle.cos(), r * angle.sin()];
    // The frame coordinates 0, 1, 2 are z, x, y.
    [
        CENTRE[0] + scale * RADII[1] * unit[1],
        CENTRE[1] + scale * RADII[2] * unit[2],
        CENTRE[2] + scale * RADII[0] * unit[0],
    ]
}

/// The rows of the ellipsoid: contact, inside and outside rows.
fn ellipsoid_rows(contacts: usize) -> Vec<Value> {
    let mut rng = Lcg(2024);
    let mut rows = Vec::new();
    for _ in 0..contacts {
        rows.push(row("body", "contact", ellipsoid_point(&mut rng, 1.0)));
    }
    for _ in 0..20 {
        let scale = rng.range(0.3, 0.8);
        rows.push(row("body", "inside", ellipsoid_point(&mut rng, scale)));
    }
    for _ in 0..20 {
        let scale = rng.range(1.25, 1.5);
        rows.push(row("body", "outside", ellipsoid_point(&mut rng, scale)));
    }
    rows
}

/// The points of the rows of one kind.
fn points_of(rows: &[Value], kind: &str) -> Vec<[f64; 3]> {
    rows.iter()
        .filter(|r| r[1] == kind)
        .map(|r| std::array::from_fn(|i| r[2 + i].as_f64().expect("coordinate")))
        .collect()
}

/// The model of the ellipsoid, and its rows.
fn ellipsoid_model() -> (Model, Vec<Value>) {
    let rows = ellipsoid_rows(300);
    let features = [
        host_feature(),
        json!({
            "kind": "intrusion",
            "name": FEATURE,
            "host": "host",
            "direction": [1, 0, 0],
            // cell 25 m, as plan D10
            "settings": {"nelements": 64000},
            "shape": {"type": "ellipsoid", "centre": CENTRE, "radii": RADII},
        })
        .to_string(),
    ];
    let history = vec![
        json!({"kind": "unit", "name": "strat", "id": 1, "group": {"feature": "host"}}),
        json!({"kind": "intrusion", "name": "body", "feature": FEATURE, "id": 2}),
    ];
    let mut table = host_rows();
    table.extend(rows.iter().cloned());
    let mut model = engine(&recipe(&features, history, table));
    let report = model.update().expect("update");
    assert!(
        report.built.iter().any(|n| n == FEATURE),
        "built: {:?}, blocked: {:?}",
        report.built,
        report.blocked
    );
    (model, rows)
}

#[test]
fn ellipsoid_the_contacts_have_a_mean_misfit_of_at_most_2_5_metres() {
    // SC-001.
    let (model, rows) = ellipsoid_model();
    let contacts = points_of(&rows, "contact");
    let mean = mean_abs(&values(&model, FEATURE, &contacts));
    eprintln!("ellipsoid: mean |f| at contacts {mean}");
    assert!(mean <= 2.5, "mean |f| at contacts: {mean}");
}

#[test]
fn ellipsoid_inside_points_are_negative_and_outside_points_are_positive() {
    let (model, rows) = ellipsoid_model();
    for v in values(&model, FEATURE, &points_of(&rows, "inside")) {
        assert!(v < 0.0, "inside: {v}");
    }
    for v in values(&model, FEATURE, &points_of(&rows, "outside")) {
        assert!(v > 0.0, "outside: {v}");
    }
}

#[test]
fn ellipsoid_the_zero_surface_is_closed_away_from_the_box_faces() {
    // SC-002.
    let (model, _) = ellipsoid_model();
    let open = open_edges(&model);
    eprintln!("ellipsoid: open edges {open}");
    assert_eq!(open, 0, "boundary edges away from the box faces");
}

// ---- scenario 2: the dyke ----

/// The length of the dyke along y, and its width along z.
const DYKE_LENGTH: f64 = 600.0;
const DYKE_WIDTH: f64 = 400.0;
/// The thickness of the dyke across the host fault.
// 50 m: two cells of the 25 m grid (plan Answers, T012); a 30 m dyke is below the resolution limit
const DYKE_THICKNESS: f64 = 50.0;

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
            "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz", "coord"],
            "data": rows,
        }},
    })
    .to_string()
}

/// A point of the dyke at the frame coordinates `c0` (x), `rho` and `angle` in the plan
/// (c1 is y, c2 is z).
fn dyke_point(c0: f64, rho: f64, angle: f64) -> [f64; 3] {
    [
        CENTRE[0] + c0,
        CENTRE[1] + rho * 0.5 * DYKE_LENGTH * angle.cos(),
        CENTRE[2] + rho * 0.5 * DYKE_WIDTH * angle.sin(),
    ]
}

/// The rows of the dyke: contact, inside and outside rows.
fn dyke_rows(contacts: usize) -> Vec<Value> {
    let mut rng = Lcg(99);
    let tau = std::f64::consts::TAU;
    let half = DYKE_THICKNESS / 2.0;
    let mut rows = Vec::new();
    // The two faces, inside the ellipse, and the rim.
    let faces = contacts * 7 / 20;
    for i in 0..contacts {
        let angle = rng.range(0.0, tau);
        let point = if i < 2 * faces {
            let rho = rng.next().sqrt();
            let c0 = if i % 2 == 0 { half } else { -half };
            dyke_point(c0, rho, angle)
        } else {
            dyke_point(rng.range(-half, half), 1.0, angle)
        };
        rows.push(row("dyke", "contact", point));
    }
    for _ in 0..20 {
        let rho = 0.8 * rng.next().sqrt();
        let c0 = rng.range(-6.0, 6.0);
        rows.push(row(
            "dyke",
            "inside",
            dyke_point(c0, rho, rng.range(0.0, tau)),
        ));
    }
    for i in 0..20 {
        let angle = rng.range(0.0, tau);
        let point = if i % 2 == 0 {
            // Beside the dyke, east or west.
            let dx = rng.range(60.0, 200.0);
            let c0 = if i % 4 == 0 { dx } else { -dx };
            dyke_point(c0, 0.8 * rng.next().sqrt(), angle)
        } else {
            // Beyond the rim, at the level of the dyke.
            dyke_point(rng.range(-10.0, 10.0), 1.3, angle.cos().signum() * 0.2)
        };
        rows.push(row("dyke", "outside", point));
    }
    rows
}

/// The model of the dyke, and its rows. The host is a fault, older than the dyke.
fn dyke_model() -> (Model, Vec<Value>) {
    let rows = dyke_rows(300);
    let features = [
        host_feature(),
        fault_entry("host_fault", 500.0),
        json!({
            "kind": "intrusion",
            "name": FEATURE,
            "host": "host_fault",
            // The direction of the frame coordinate 1 is y, so that coordinate 2 is z.
            "direction": [0, 1, 0],
            // cell 25 m, as plan D10
            "settings": {"nelements": 64000},
            "shape": {
                "type": "tabular",
                "centre": CENTRE,
                "length": DYKE_LENGTH,
                "width": DYKE_WIDTH,
                "thickness": DYKE_THICKNESS,
            },
        })
        .to_string(),
    ];
    let history = vec![
        json!({"kind": "unit", "name": "strat", "id": 1, "group": {"feature": "host"}}),
        json!({"kind": "fault", "feature": "host_fault"}),
        json!({"kind": "intrusion", "name": "dyke", "feature": FEATURE, "id": 2}),
    ];
    let mut table = host_rows();
    table.extend(rows.iter().cloned());
    let mut model = engine(&recipe(&features, history, table));
    let report = model.update().expect("update");
    assert!(
        report.built.iter().any(|n| n == FEATURE),
        "built: {:?}, blocked: {:?}, not built events: {:?}",
        report.built,
        report.blocked,
        report.not_built_events
    );
    (model, rows)
}

#[test]
fn dyke_the_gradient_at_the_centre_is_along_x() {
    let (model, _) = dyke_model();
    let g = model
        .evaluate_gradients(FEATURE, &[CENTRE])
        .expect("gradient")[0];
    let norm = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
    let angle = (g[0].abs() / norm).acos().to_degrees();
    eprintln!("dyke: gradient {g:?}, angle to x {angle} degrees");
    assert!(norm > 0.0 && angle <= 5.0, "gradient {g:?}, angle {angle}");
}

#[test]
fn dyke_the_contacts_have_a_mean_misfit_of_at_most_2_5_metres() {
    // SC-001.
    let (model, rows) = dyke_model();
    let contacts = points_of(&rows, "contact");
    let mean = mean_abs(&values(&model, FEATURE, &contacts));
    eprintln!("dyke: mean |f| at contacts {mean}");
    assert!(mean <= 2.5, "mean |f| at contacts: {mean}");
}

#[test]
fn dyke_inside_points_are_negative_and_outside_points_are_positive() {
    let (model, rows) = dyke_model();
    for v in values(&model, FEATURE, &points_of(&rows, "inside")) {
        assert!(v < 0.0, "inside: {v}");
    }
    for v in values(&model, FEATURE, &points_of(&rows, "outside")) {
        assert!(v > 0.0, "outside: {v}");
    }
}

#[test]
fn dyke_the_zero_surface_is_closed_away_from_the_box_faces() {
    // SC-002.
    let (model, _) = dyke_model();
    let open = open_edges(&model);
    eprintln!("dyke: open edges {open}");
    assert_eq!(open, 0, "boundary edges away from the box faces");
}

// ---- scenario 3: the faulted intrusion ----

/// The sill: half length along x, half width along y and half thickness along z.
const HALF_LENGTH: f64 = 300.0;
const HALF_WIDTH: f64 = 200.0;
const HALF_THICKNESS: f64 = 25.0;
/// The plane of the younger fault.
const PLANE: f64 = 600.0;

/// A point of the plan of the sill at the relative radius `rho` and the height `z`.
fn on_plan(rng: &mut Lcg, rho: f64, z: f64) -> [f64; 3] {
    let angle = rng.range(0.0, std::f64::consts::TAU);
    [
        CENTRE[0] + rho * HALF_LENGTH * angle.cos(),
        CENTRE[1] + rho * HALF_WIDTH * angle.sin(),
        z,
    ]
}

/// Points on the margin of the sill: the 2 faces and the rim.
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
        let c0 = p[2] - CENTRE[2];
        let rho = (((p[0] - CENTRE[0]) / HALF_LENGTH).powi(2)
            + ((p[1] - CENTRE[1]) / HALF_WIDTH).powi(2))
        .sqrt();
        if (c0.abs() - HALF_THICKNESS).max((rho - 1.0) * 200.0) > 20.0 {
            out.push(p);
        }
    }
    out
}

/// Keep the points that are more than 100 from the plane `x = x`.
fn away_from(points: Vec<[f64; 3]>, x: f64) -> Vec<[f64; 3]> {
    points
        .into_iter()
        .filter(|p| (p[0] - x).abs() > 100.0)
        .collect()
}

/// The point after the fault on the plane `x = plane`: the side of the positive normal (+x)
/// moves down by `THROW`.
fn displaced(p: [f64; 3], plane: f64) -> [f64; 3] {
    if p[0] > plane {
        [p[0], p[1], p[2] - THROW]
    } else {
        p
    }
}

/// The rows of the host layers "lower" and "upper". The younger fault moves the rows of its
/// positive side: they are given at their present-day position, with the value of the
/// restored position.
fn layer_rows() -> Vec<Value> {
    let mut rows = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for y in [150.0, 350.0, 650.0, 850.0] {
            for z in [200.0, 500.0, 800.0] {
                let unit = if z < 500.0 { "lower" } else { "upper" };
                let q = displaced([x, y, z], PLANE);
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

/// The model of the sill with a younger fault, and the test points of the contact (in the
/// present-day model).
fn faulted_model() -> (Model, Vec<[f64; 3]>) {
    let moved = |points: Vec<[f64; 3]>| -> Vec<[f64; 3]> {
        away_from(points, PLANE)
            .into_iter()
            .map(|p| displaced(p, PLANE))
            .collect()
    };
    let mut rows = layer_rows();
    for (kind, points) in [
        ("contact", moved(contact_points(11, 300))),
        ("inside", moved(inside_points(12, 30))),
        ("outside", moved(outside_points(13, 30))),
    ] {
        rows.extend(points.into_iter().map(|p| row("sill", kind, p)));
    }
    let features = [
        json!({"kind": "foliation", "name": "strat", "settings": {"nelements": 1000, "interpolatortype": "FDI"}})
            .to_string(),
        json!({
            "kind": "intrusion",
            "name": FEATURE,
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
        .to_string(),
        fault_entry("fault_young", PLANE),
    ];
    let history = vec![
        json!({"kind": "unit", "name": "lower", "id": 1, "thickness": 500.0, "group": {
            "name": "strat", "feature": "strat", "base_value": 0.0}}),
        json!({"kind": "unit", "name": "upper", "id": 2}),
        json!({"kind": "intrusion", "name": "sill", "feature": FEATURE, "id": 9}),
        json!({"kind": "fault", "feature": "fault_young"}),
    ];
    let mut model = engine(&recipe(&features, history, rows));
    let report = model.update().expect("update");
    assert!(
        report.built.iter().any(|n| n == FEATURE),
        "built: {:?}, blocked: {:?}, not built events: {:?}",
        report.built,
        report.blocked,
        report.not_built_events
    );
    let test_points = away_from(contact_points(31, 200), PLANE);
    (model, test_points)
}

#[test]
fn faulted_the_contacts_on_both_sides_of_the_fault_have_a_mean_misfit_of_at_most_2_5_metres() {
    // SC-001. The test points are other points of the margin, moved in the same way.
    let (model, test_points) = faulted_model();
    assert!(test_points.iter().any(|p| p[0] < PLANE));
    assert!(test_points.iter().any(|p| p[0] > PLANE));
    let moved: Vec<[f64; 3]> = test_points.iter().map(|&p| displaced(p, PLANE)).collect();
    let all = mean_abs(&values(&model, FEATURE, &moved));
    for (side, keep) in [("west", true), ("east", false)] {
        let part: Vec<[f64; 3]> = test_points
            .iter()
            .filter(|p| (p[0] < PLANE) == keep)
            .map(|&p| displaced(p, PLANE))
            .collect();
        let mean = mean_abs(&values(&model, FEATURE, &part));
        eprintln!(
            "faulted: {side} mean |f| at contacts {mean} ({} points)",
            part.len()
        );
        assert!(mean <= 2.5, "{side}: mean |f| at contacts: {mean}");
    }
    eprintln!("faulted: mean |f| at contacts {all}");
    assert!(all <= 2.5, "mean |f| at contacts: {all}");
}

#[test]
fn faulted_the_faces_are_inside_and_outside_by_the_tolerance_on_both_sides() {
    let (model, test_points) = faulted_model();
    let tolerance = 2.5;
    for p in test_points {
        let q = displaced(p, PLANE);
        let face = (p[2] - CENTRE[2]).abs() > HALF_THICKNESS - 1e-6;
        // The shape is sampled at the grid nodes (plan, "Limits"): a face point that is less
        // than one cell (25 m) from the rim is not tested.
        let rim = (((p[0] - CENTRE[0]) / HALF_LENGTH).powi(2)
            + ((p[1] - CENTRE[1]) / HALF_WIDTH).powi(2))
        .sqrt();
        if face && (rim - 1.0) * 200.0 <= -25.0 {
            let up = if p[2] > CENTRE[2] { 1.0 } else { -1.0 };
            let inner = [q[0], q[1], q[2] - up * tolerance];
            let outer = [q[0], q[1], q[2] + up * tolerance];
            let v = values(&model, FEATURE, &[inner, outer]);
            assert!(
                v[0].is_finite() && v[0] <= 0.0,
                "{inner:?} inside: {}",
                v[0]
            );
            assert!(
                v[1].is_finite() && v[1] > 0.0,
                "{outer:?} outside: {}",
                v[1]
            );
        }
    }
}
