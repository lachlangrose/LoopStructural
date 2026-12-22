//! Measure the default weights of an intrusion (spec 032, plan D10, OP4): a scan of the
//! screening weight and the anisotropy across the contact for the sill, the ellipsoid and a
//! sparse sill. Run it by hand:
//! `cargo test --release --test intrusion_weights -- --ignored --nocapture`.

#![cfg(feature = "recipe")]

pub mod common;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::surfaces::Isovalues;
use serde_json::{Value, json};

/// The name of the intrusion feature.
const FEATURE: &str = "intrusion_feature";
/// The centre of each intrusion.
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
/// The radii of the ellipsoid along the frame coordinates 0 (z), 1 (x) and 2 (y).
const RADII: [f64; 3] = [150.0, 300.0, 200.0];

/// The screening weights of the scan.
const SCREENINGS: [f64; 6] = [0.005, 0.01, 0.02, 0.05, 0.1, 0.2];
/// The anisotropy weights across the contact of the scan.
const ACROSS: [f64; 3] = [0.01, 0.1, 1.0];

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

/// A row of an intrusion unit.
fn row(unit: &str, kind: &str, p: [f64; 3]) -> Value {
    let value = if kind == "contact" {
        json!(0.0)
    } else {
        Value::Null
    };
    json!([unit, kind, p[0], p[1], p[2], value, null, null, null])
}

/// A point of the plan of the sill: the sill coordinates `rho` and the angle give a point at
/// height `z`.
fn plan_point(rho: f64, angle: f64, z: f64) -> [f64; 3] {
    [
        CENTRE[0] + rho * 0.5 * LENGTH * angle.cos(),
        CENTRE[1] + rho * 0.5 * WIDTH * angle.sin(),
        z,
    ]
}

/// The rows of the sill: `contacts` on the margin, `inside` and `outside` points.
fn sill_rows(seed: u64, contacts: usize, inside: usize, outside: usize) -> Vec<Value> {
    let mut rng = Lcg(seed);
    let mut rows = Vec::new();
    let half = THICKNESS / 2.0;
    let tau = std::f64::consts::TAU;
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
        rows.push(row("body", "contact", point));
    }
    for _ in 0..inside {
        let rho = 0.8 * rng.next().sqrt();
        let z = CENTRE[2] + 14.0 * (2.0 * rng.next() - 1.0);
        rows.push(row("body", "inside", plan_point(rho, tau * rng.next(), z)));
    }
    for i in 0..outside {
        let angle = tau * rng.next();
        let point = if i % 2 == 0 {
            let dz = 100.0 + 200.0 * rng.next();
            let z = if i % 4 == 0 {
                CENTRE[2] + dz
            } else {
                CENTRE[2] - dz
            };
            plan_point(0.8 * rng.next().sqrt(), angle, z)
        } else {
            plan_point(
                1.33,
                angle.cos().signum() * 0.2,
                CENTRE[2] + 25.0 * (rng.next() - 0.5),
            )
        };
        rows.push(row("body", "outside", point));
    }
    rows
}

/// The point of the ellipsoid scaled by `scale` in the direction of a random unit vector.
fn ellipsoid_point(rng: &mut Lcg, scale: f64) -> [f64; 3] {
    let z = rng.range(-1.0, 1.0);
    let angle = rng.range(0.0, std::f64::consts::TAU);
    let r = (1.0 - z * z).sqrt();
    let unit = [z, r * angle.cos(), r * angle.sin()];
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

/// The flat coordinates of the points of the rows of one kind.
fn points_of(rows: &[Value], kind: &str) -> Vec<f64> {
    rows.iter()
        .filter(|r| r[1] == kind)
        .flat_map(|r| (2..5).map(|i| r[i].as_f64().expect("coordinate")))
        .collect()
}

/// The mean of the absolute values.
fn mean_abs(values: &[f64]) -> f64 {
    values.iter().map(|v| v.abs()).sum::<f64>() / values.len() as f64
}

/// The text of a recipe with the host and one intrusion.
fn recipe(shape: Value, rows: Vec<Value>, screening: f64, across: f64) -> String {
    let features = [
        json!({"kind": "foliation", "name": "host", "settings": {"nelements": 1000}}).to_string(),
        json!({
            "kind": "intrusion",
            "name": FEATURE,
            "host": "host",
            "direction": [1, 0, 0],
            "settings": {"nelements": 64000},
            "screening": screening,
            "anisotropy": [across, 1.0, 1.0],
            "shape": shape,
        })
        .to_string(),
    ];
    let mut root: Value = serde_json::from_str(&recipe_text_raw(&features)).expect("recipe");
    root["model"]["bounding_box"]["nsteps"] = json!([40, 40, 40]);
    root["model"]["history"] = json!([
        {"kind": "unit", "name": "strat", "id": 1, "group": {"feature": "host"}},
        {"kind": "intrusion", "name": "body", "feature": FEATURE, "id": 2},
    ]);
    let mut table = host_rows();
    table.extend(rows);
    root["model"]["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
        "data": table,
    }});
    root.to_string()
}

/// The number of boundary edges of the 0 isosurface farther than one cell from the faces of
/// the box, or `None` if there is no single surface.
fn open_edges(model: &Model) -> Option<usize> {
    let result = model
        .isosurfaces(FEATURE, &Isovalues::Values(vec![0.0]), None)
        .ok()?;
    if result.surfaces.len() != 1 || result.surfaces[0].triangles.is_empty() {
        return None;
    }
    let surface = &result.surfaces[0];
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
    Some(
        uses.iter()
            .filter(|&(&(a, b), &n)| n == 1 && far(a) && far(b))
            .count(),
    )
}

/// Find the zero of the feature between two heights on the line x = 500, y = 500.
fn zero_between(model: &Model, mut low: f64, mut high: f64) -> f64 {
    let at = |z: f64| {
        model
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

/// Scan one case and print a table row for each pair of weights. `held_out` are the flat
/// coordinates of the held-out margin points of the sparse case.
fn scan(name: &str, shape: &Value, rows: &[Value], held_out: Option<&[f64]>) {
    for &screening in &SCREENINGS {
        for &across in &ACROSS {
            let started = Instant::now();
            let mut model = engine(&recipe(shape.clone(), rows.to_vec(), screening, across));
            let built = model
                .update()
                .map(|r| r.built.iter().any(|n| n == FEATURE))
                .unwrap_or(false);
            let seconds = started.elapsed().as_secs_f64();
            if !built {
                println!(
                    "| {name} | {screening} | {across} | not built | - | - | - | {seconds:.1} |"
                );
                continue;
            }
            let contacts = model
                .evaluate_feature(FEATURE, &points_of(rows, "contact"))
                .expect("values at contacts");
            let mean = mean_abs(&contacts);
            let open = open_edges(&model).map_or("no surface".to_string(), |n| n.to_string());
            let (held, thickness) = match held_out {
                Some(points) => {
                    let values = model.evaluate_feature(FEATURE, points).expect("held out");
                    let thick =
                        zero_between(&model, 500.0, 600.0) - zero_between(&model, 400.0, 500.0);
                    (format!("{:.3}", mean_abs(&values)), format!("{thick:.1}"))
                }
                None => ("-".into(), "-".into()),
            };
            println!(
                "| {name} | {screening} | {across} | {mean:.3} | {open} | {held} | {thickness} | {seconds:.1} |"
            );
        }
    }
}

#[test]
#[ignore = "a scan of 54 builds: run it by hand"]
fn scan_the_default_weights() {
    let sill = json!({
        "type": "tabular", "centre": CENTRE, "length": LENGTH,
        "width": WIDTH, "thickness": THICKNESS,
    });
    let ellipsoid = json!({"type": "ellipsoid", "centre": CENTRE, "radii": RADII});
    let held_out = points_of(&sill_rows(999, 200, 0, 0), "contact");
    println!(
        "| case | screening | across | mean abs f at contacts | open edges | held-out mean abs f | thickness | build time (s) |"
    );
    println!("|---|---|---|---|---|---|---|---|");
    scan("sill", &sill, &sill_rows(12345, 200, 20, 20), None);
    scan("ellipsoid", &ellipsoid, &ellipsoid_rows(300), None);
    scan(
        "sparse",
        &sill,
        &sill_rows(12345, 20, 5, 5),
        Some(&held_out),
    );
}
