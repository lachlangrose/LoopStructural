//! Tests of the frame check in the report of an update (spec 035, US5 and US6-5).

#![cfg(feature = "recipe")]

#[path = "common/frames.rs"]
mod frames;

use std::sync::Arc;

use frames::{Case, Datum, Options, P, Rng};
use loop_interpolation_core::StandardFactory;
use loop_model_core::UpdateReport;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::frame_check::{FrameCheck, NodeFlag};
use serde_json::{Value, json};

/// Build the recipe `text` with the real methods.
fn built(text: &str) -> (Model, UpdateReport) {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut model =
        Model::from_recipe_str(text, true, None, Arc::new(StandardFactory), options).expect("load");
    let report = model.update().expect("update");
    (model, report)
}

/// The check of coordinate `coordinate` of the frame `frame`.
fn check<'a>(report: &'a UpdateReport, frame: &str, coordinate: usize) -> &'a FrameCheck {
    report
        .frames
        .iter()
        .find(|c| c.frame == frame && c.coordinate == coordinate)
        .unwrap_or_else(|| panic!("no frame check of {frame}, coordinate {coordinate}"))
}

/// The points of a regular lattice on the box from `lo` to `hi`, borders included.
fn lattice((lo, hi): (P, P)) -> Vec<f64> {
    let at = |k: usize, i: usize| lo[k] + (hi[k] - lo[k]) * i as f64 / 12.0;
    (0..13 * 13 * 13)
        .flat_map(|n| [at(0, n % 13), at(1, n / 13 % 13), at(2, n / 169)])
        .collect()
}

#[test]
fn wrong_value_is_first() {
    let case = Case::SimilarFold;
    for seed in 0..20 {
        let mut rng = Rng(seed);
        // The streamline of each datum stays in the box, so each datum has a path.
        let mut values: Vec<Datum> = (0..12)
            .map(|_| {
                let (x, y) = (rng.range(0.5, 11.5), rng.range(0.4, 1.6));
                let z = rng.range(-1.4, 1.4) - case.f0([x, y, 0.0]);
                Datum {
                    point: [x, y, z],
                    coordinate: 1,
                    value: case.distance([x, y, z]),
                }
            })
            .collect();
        let wrong = (rng.unit() * 12.0) as usize;
        let error = rng.range(0.5, 2.0) * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        values[wrong].value += error;

        let options = Options {
            nelements: 1000.0,
            values: &values,
            ..Options::default()
        };
        let mut recipe: Value = serde_json::from_str(&case.recipe(&options)).expect("JSON");
        // The exact distance starts at x = 6. With this surface there is no data offset.
        recipe["model"]["features"][0]["settings"]["start_surface"] =
            json!({"point": [6.0, 1.0, 0.0], "normal": [1.0, 0.0, 0.0]});
        let (_, report) = built(&recipe.to_string());

        let c = check(&report, "frame", 1);
        assert_eq!(c.data.len(), 12, "seed {seed}");
        assert_eq!(c.data_offset, 0.0, "seed {seed}");
        let first = &c.data[0];
        assert_eq!(first.row, wrong, "seed {seed}: {:?}", c.data);
        assert!((first.value - values[wrong].value).abs() < 1e-9);
        let path = first.path_value.expect("path value");
        let difference = first.difference.expect("difference");
        assert!(
            (difference - (first.value - path)).abs() < 1e-9,
            "seed {seed}"
        );
        assert!(
            (difference - error).abs() < 0.35,
            "seed {seed}: difference {difference}, error {error}"
        );
        let partner = first.partner.expect("partner");
        assert!(partner < 12 && partner != wrong, "seed {seed}: {partner}");
        let sizes: Vec<f64> = c
            .data
            .iter()
            .map(|d| d.difference.expect("difference").abs())
            .collect();
        assert!(sizes.is_sorted_by(|a, b| a >= b), "seed {seed}: {sizes:?}");
        assert!(
            report.warnings.iter().any(|w| w.contains("frame")),
            "seed {seed}: {:?}",
            report.warnings
        );
    }
}

#[test]
fn unconnected_nodes() {
    let case = Case::SimilarFold;
    // The streamlines are waves along x, so many of them do not reach a flat start surface.
    let mut recipe: Value = serde_json::from_str(&case.recipe(&Options::default())).expect("JSON");
    recipe["model"]["features"][0]["settings"]["start_surface"] =
        json!({"point": [6.0, 1.0, 2.0], "normal": [0.0, 0.0, 1.0]});
    let (model, report) = built(&recipe.to_string());
    let c = check(&report, "frame", 1);
    println!(
        "{} of {} nodes, {} closed: {:?}",
        c.unconnected, c.nodes, c.closed, report.warnings
    );
    assert!(c.unconnected > 0 && c.unconnected < c.nodes);
    assert_eq!(c.flags.len(), c.nodes);
    let flagged = c.flags.iter().filter(|&&f| f == NodeFlag::Unconnected);
    assert_eq!(flagged.count(), c.unconnected);
    let t = model
        .evaluate_fold_frame("frame", 1, &lattice(case.bounds()))
        .expect("T1");
    assert!(t.iter().all(|v| v.is_finite()));
    let count = c.unconnected.to_string();
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("frame") && w.contains(&count)),
        "{:?}",
        report.warnings
    );
}

#[test]
fn full_ring_gives_a_warning() {
    // The full ring is a fault, so the warning names the fault.
    let (_, report) = built(&Case::FullRing.recipe(&Options::default()));
    let c = check(&report, "fault", 1);
    assert!(c.closed > c.nodes / 4, "{} of {}", c.closed, c.nodes);
    let percentage = 100.0 * c.closed as f64 / c.nodes as f64;
    // The number before a `%` sign of a warning that names the fault.
    let found = report
        .warnings
        .iter()
        .filter(|w| w.contains("fault"))
        .flat_map(|w| w.match_indices('%').map(|(i, _)| w[..i].trim_end()))
        .filter_map(|head| {
            let number = head.rsplit(|ch: char| !ch.is_ascii_digit() && ch != '.');
            number.into_iter().next()?.parse::<f64>().ok()
        })
        .any(|n| (n - percentage).abs() < 0.6);
    assert!(found, "{percentage} %: {:?}", report.warnings);

    let (_, report) = built(&Case::SimilarFold.recipe(&Options::default()));
    assert_eq!(check(&report, "frame", 1).closed, 0);
    assert_eq!(check(&report, "frame", 2).closed, 0);
}

/// The box of the fold frames of `undefined_direction`.
const BOUNDS: (P, P) = ([0.0, 0.0, -3.0], [12.0, 2.0, 3.0]);

/// A fold frame with `f0 = z + max(x - bend, 0)^2 / 2`, the fold axis `axis` and the values
/// `values` of the coordinate 1.
fn bent_frame(bend: f64, axis: P, values: &[(P, f64)]) -> String {
    let case = Case::SimilarFold;
    let row = |p: P, val: Option<f64>, v: [Option<f64>; 3], kind: Option<&str>, coord: u8| {
        json!([p[0], p[1], p[2], val, v[0], v[1], v[2], kind, coord])
    };
    let mut rows = Vec::new();
    for p in case.points(300, 100) {
        let d = (p[0] - bend).max(0.0);
        let gradient = [Some(d), Some(0.0), Some(1.0)];
        rows.push(row(
            p,
            Some(p[2] + d * d / 2.0),
            gradient,
            Some("gradient"),
            0,
        ));
    }
    for p in case.points(12, 1) {
        rows.push(row(p, None, axis.map(Some), Some("normal"), 1));
    }
    for &(p, value) in values {
        rows.push(row(p, Some(value), [None; 3], None, 1));
    }
    json!({
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 3,
        "model": {
            "bounding_box": {"origin": BOUNDS.0, "maximum": BOUNDS.1, "nsteps": [11, 11, 11]},
            "history": [],
            "features": [{
                "kind": "fold_frame",
                "name": "frame",
                "settings": {"interpolatortype": "FDI", "nelements": 4000.0},
                "data_source": {"kind": "inline", "dataframe": {
                    "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "vector_type", "coord"],
                    "data": rows,
                }},
            }],
        },
    })
    .to_string()
}

#[test]
fn undefined_direction() {
    // Good data: a flat f0 and the axis y. The exact T1 is y - 1.
    let values: Vec<(P, f64)> = Case::SimilarFold
        .points(12, 2)
        .into_iter()
        .map(|p| (p, p[1] - 1.0))
        .collect();
    let (_, report) = built(&bent_frame(12.0, [0.0, 1.0, 0.0], &values));
    assert_eq!(check(&report, "frame", 1).undefined, 0);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);

    // The axis z is parallel to n0 where x < 9, which is 75 % of the box.
    let (model, report) = built(&bent_frame(9.0, [0.0, 0.0, 1.0], &[]));
    let c = check(&report, "frame", 1);
    assert!(c.undefined > c.nodes / 2, "{} of {}", c.undefined, c.nodes);
    let points = lattice(BOUNDS);
    for coordinate in [1, 2] {
        let t = model
            .evaluate_fold_frame("frame", coordinate, &points)
            .expect("T");
        assert!(t.iter().all(|v| v.is_finite()), "coordinate {coordinate}");
    }
    let direction = model
        .evaluate_frame_direction("frame", 1, &[3.0, 1.0, 0.0])
        .expect("direction");
    assert!(direction[0].iter().all(|v| v.is_nan()), "{direction:?}");
    assert!(
        report.warnings.iter().any(|w| w.contains("frame")),
        "{:?}",
        report.warnings
    );
}
