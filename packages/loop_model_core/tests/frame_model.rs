//! The direction and distance model of frames, through a solved model: the direction and gradient
//! queries, the frame check of the update report, edits, and a save with a load.
#![cfg(feature = "recipe")]

#[path = "common/frames.rs"]
mod frames;

use std::sync::Arc;

use frames::{Case, Datum, Options, P};
use loop_common_core::transform::RigidTransform;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model, UpdateReport};
use loop_model_core::edit::{Edit, SettingsBlock};
use loop_model_core::error::ModelError;
use loop_model_core::impact::Effect;
use loop_model_core::mesh::field::SupportField;
use serde_json::{Value, json};

fn model(text: &str) -> Model {
    Model::from_recipe_str(
        text,
        true,
        None,
        Arc::new(StandardFactory),
        LoadOptions::default(),
    )
    .expect("model")
}

/// The errors of the 2 queries are the errors of the value queries.
#[test]
fn errors_are_those_of_the_value_queries() {
    for (case, other) in [(Case::PlanarFault, "x"), (Case::SimilarFold, "fault")] {
        let mut model = model(&case.recipe(&Options::default()));
        let check = |model: &Model, name: &str, coordinate: usize, points: &[f64]| {
            let value = if case.is_fault() {
                model.evaluate_fault_frame(name, coordinate, points)
            } else {
                model.evaluate_fold_frame(name, coordinate, points)
            };
            let expected = value.expect_err("an error").to_string();
            for found in [
                model.evaluate_frame_direction(name, coordinate, points),
                model.evaluate_frame_gradient(name, coordinate, points),
            ] {
                assert_eq!(found.expect_err("an error").to_string(), expected);
            }
        };
        check(&model, case.name(), 0, &[0.0; 3]); // not built
        model.update().expect("update");
        check(&model, other, 0, &[0.0; 3]); // unknown name
        check(&model, case.name(), 3, &[0.0; 3]);
        check(&model, case.name(), 0, &[0.0; 2]);
        for coordinate in 0..3 {
            let far = [1e6; 3];
            for found in [
                model.evaluate_frame_direction(case.name(), coordinate, &far),
                model.evaluate_frame_gradient(case.name(), coordinate, &far),
            ] {
                assert!(found.expect("a result")[0].iter().all(|v| v.is_nan()));
            }
        }
    }
}

/// The gradient of a cut fault goes through its cutter, and agrees with a finite
/// difference of the values away from the cutter.
#[test]
fn gradient_of_a_cut_fault() {
    let text = Case::PlanarFault.recipe(&Options::default());
    let mut recipe: Value = serde_json::from_str(&text).expect("JSON");
    let mut cutter = recipe["model"]["features"][0].clone();
    cutter["name"] = json!("cutter");
    cutter["settings"]["fault_normal_vector"] = json!([0.0, 0.0, 1.0]);
    cutter["settings"]["fault_slip_vector"] = json!([1.0, 0.0, 0.0]);
    for row in cutter["data_source"]["dataframe"]["data"]
        .as_array_mut()
        .expect("rows")
    {
        let z = row[2].clone();
        row[2] = row[0].clone();
        row[0] = z;
    }
    recipe["model"]["features"][0]["faults"] = json!(["cutter"]);
    recipe["model"]["features"]
        .as_array_mut()
        .expect("features")
        .push(cutter);
    recipe["model"]["history"] = json!([
        {"kind": "fault", "feature": "fault", "acts_on": []},
        {"kind": "fault", "feature": "cutter", "acts_on": []},
    ]);
    let mut model = model(&recipe.to_string());
    model.update().expect("update");
    assert!(
        model
            .snapshot()
            .chain
            .faults
            .iter()
            .any(|f| !f.cutters.is_empty())
    );
    let points: Vec<P> = Case::PlanarFault
        .points(200, 5)
        .into_iter()
        .filter(|p| p[2].abs() > 2.0)
        .collect();
    let gradients = model
        .evaluate_frame_gradient("fault", 0, points.as_flattened())
        .expect("gradients");
    let directions = model
        .evaluate_frame_direction("fault", 1, points.as_flattened())
        .expect("directions");
    let h = 1e-3;
    let mut errors = Vec::new();
    for ((&p, g), t) in points.iter().zip(&gradients).zip(&directions) {
        let fd: P = std::array::from_fn(|k| {
            let shift = |d: f64| {
                let mut q = p;
                q[k] += d;
                model.evaluate_fault_frame("fault", 0, &q).expect("value")[0]
            };
            (shift(h) - shift(-h)) / (2.0 * h)
        });
        let norm = |v: P| v.iter().map(|x| x * x).sum::<f64>().sqrt();
        errors.push(norm(std::array::from_fn(|k| g[k] - fd[k])) / norm(fd));
        let along: f64 = (0..3).map(|k| t[k] * g[k]).sum::<f64>() / norm(*g);
        assert!(along.abs() < 1e-9 && (norm(*t) - 1.0).abs() < 1e-9, "{t:?}");
    }
    errors.sort_by(f64::total_cmp);
    let (median, largest) = (errors[errors.len() / 2], errors[errors.len() - 1]);
    println!("cut fault gradient: median {median}, largest {largest}");
    assert!(median <= 1e-2, "{median}");
}

/// The similar fold as a fold frame, with a start surface and the box `(origin, rotation)`.
fn fold_recipe(rotation: Option<([f64; 3], [[f64; 3]; 3])>) -> String {
    let options = Options {
        nelements: 20000.0,
        ..Options::default()
    };
    let mut recipe: Value =
        serde_json::from_str(&Case::SimilarFold.recipe(&options)).expect("JSON");
    recipe["model"]["features"][0]["settings"]["start_surface"] =
        json!({"point": [6.0, 1.0, 0.0], "normal": [1.0, 0.0, 0.0]});
    if let Some((origin, rotation)) = rotation {
        recipe["model"]["bounding_box"]["local_origin"] = json!(origin);
        recipe["model"]["bounding_box"]["local_rotation"] = json!(rotation);
    }
    recipe.to_string()
}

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

fn nodes(report: &UpdateReport) -> Vec<usize> {
    report.frames.iter().map(|c| c.nodes).collect()
}

#[test]
fn an_edit_of_the_box_gives_the_nodes_of_a_new_model() {
    let (mut model, before) = built(&fold_recipe(None));
    let mut bbox = model.recipe().model.bounding_box.clone();
    bbox.maximum[0] -= 3.0;
    model.edit(Edit::BoundingBox(bbox.clone())).expect("edit");
    let after = model.update().expect("update");

    let mut recipe: Value = serde_json::from_str(&fold_recipe(None)).expect("JSON");
    recipe["model"]["bounding_box"]["maximum"] = json!(bbox.maximum);
    let (_, new) = built(&recipe.to_string());
    assert_eq!(nodes(&after), nodes(&new));
    assert_ne!(nodes(&after), nodes(&before));
}

#[test]
fn a_rotated_box_counts_the_nodes_of_the_world_box() {
    let (sin, cos) = 30_f64.to_radians().sin_cos();
    let rotation = [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]];
    let (origin, maximum) = Case::SimilarFold.bounds();
    RigidTransform::new(origin, rotation).expect("a rotation");
    let (model, report) = built(&fold_recipe(Some((origin, rotation))));
    let Some(SupportField::Grid(f0)) = model.snapshot().features[0].as_ref().map(|f| &f.field)
    else {
        panic!("no grid field");
    };
    let cell: f64 = f0.grid.step_vector.iter().product();
    let volume: f64 = (0..3).map(|a| maximum[a] - origin[a]).product();
    let want = volume / cell;
    for check in &report.frames {
        let n = check.nodes as f64;
        assert!((n / want - 1.0).abs() < 0.3, "{n} {want}");
        assert!(check.nodes < f0.grid.n_nodes());
        assert_eq!(check.flags.len(), check.nodes);
    }
    assert_eq!(report.frames.len(), 2);
}

/// Each datum of the check of coordinate 1 is one of `values`.
fn assert_input_data(report: &UpdateReport, values: &[Datum]) {
    let check = &report.frames[0];
    assert_eq!((check.coordinate, check.data.len()), (1, values.len()));
    for d in &check.data {
        let found = values.iter().any(|v| {
            (0..3).all(|a| (d.point[a] - v.point[a]).abs() < 1e-9)
                && (d.value - v.value).abs() < 1e-9
        });
        assert!(found, "not an input datum: {:?} {}", d.point, d.value);
        if let (Some(path), Some(difference)) = (d.path_value, d.difference) {
            assert!((difference - (d.value - path)).abs() < 1e-9);
        }
    }
}

#[test]
fn data_of_a_rotated_box_with_an_offset_are_the_input_data() {
    let mut values = Case::SimilarFold.values(6, 1);
    for v in &mut values {
        v.value += 5.0;
    }
    let options = Options {
        values: &values,
        ..Options::default()
    };
    let mut recipe: Value =
        serde_json::from_str(&Case::SimilarFold.recipe(&options)).expect("JSON");
    let (sin, cos) = 30_f64.to_radians().sin_cos();
    let bbox = &mut recipe["model"]["bounding_box"];
    bbox["local_origin"] = json!([1.0, -2.0, 0.5]);
    bbox["local_rotation"] = json!([[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]]);
    let (_, report) = built(&recipe.to_string());
    assert!(report.frames[0].data_offset.abs() > 1.0);
    assert_input_data(&report, &values);
}

#[test]
fn data_of_a_cut_fault_are_the_input_data() {
    let values = Case::PlanarFault.values(12, 1);
    let options = Options {
        values: &values,
        ..Options::default()
    };
    let mut recipe: Value =
        serde_json::from_str(&Case::PlanarFault.recipe(&options)).expect("JSON");
    // A younger fault on the plane z = 0 with the slip y displaces the data above it.
    let mut young: Value =
        serde_json::from_str(&Case::PlanarFault.recipe(&Options::default())).expect("JSON");
    let mut young = young["model"]["features"][0].take();
    young["name"] = json!("young");
    young["settings"]["fault_normal_vector"] = json!([0.0, 0.0, 1.0]);
    young["settings"]["fault_slip_vector"] = json!([0.0, 1.0, 0.0]);
    for row in young["data_source"]["dataframe"]["data"]
        .as_array_mut()
        .expect("rows")
    {
        // The points (0, y, a) of the plane x = 0 go to (a, y, 0).
        row[0] = row[2].clone();
        row[2] = json!(0.0);
    }
    let model = &mut recipe["model"];
    model["features"][0]["faults"] = json!(["young"]);
    model["features"]
        .as_array_mut()
        .expect("features")
        .push(young);
    model["history"] = json!([
        {"kind": "fault", "feature": "fault", "acts_on": []},
        {"kind": "fault", "feature": "young", "acts_on": []},
    ]);
    let (model, report) = built(&recipe.to_string());
    let chain = &model.snapshot().chain;
    assert!(chain.faults.iter().any(|f| !f.cutters.is_empty()));
    let cut = report.frames.iter().position(|c| c.frame == "fault");
    let mut report = report.clone();
    report
        .frames
        .drain(..cut.expect("the check of the cut fault"));
    assert_input_data(&report, &values);
}

/// Save the model and load it again. `name` gives the folder.
fn saved_and_loaded(model: &Model, name: &str) -> Model {
    let dir = std::env::temp_dir().join(format!("{name}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let path = dir.join("m.json");
    model.save_with_fields(&path).expect("save");
    let loaded = Model::from_recipe_file(&path, Arc::new(StandardFactory), Default::default())
        .expect("load");
    std::fs::remove_dir_all(&dir).expect("remove");
    loaded
}

#[test]
fn a_rotated_and_moved_box_loads_with_equal_directions() {
    let (sin, cos) = 30_f64.to_radians().sin_cos();
    let rotation = [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]];
    for case in [Case::SimilarFold, Case::PlanarFault] {
        let mut recipe: Value =
            serde_json::from_str(&case.recipe(&Options::default())).expect("JSON");
        let bbox = &mut recipe["model"]["bounding_box"];
        bbox["local_origin"] = json!([1.0, -2.0, 0.5]);
        bbox["local_rotation"] = json!(rotation);
        let (model, _) = built(&recipe.to_string());
        let loaded = saved_and_loaded(&model, case.name());
        assert_eq!(loaded.stale(), Vec::<String>::new());
        let direction = |m: &Model| {
            let s = m.snapshot();
            let fault = s.chain.faults.first().and_then(|f| f.direction);
            fault.or_else(|| s.frame_directions.values().next().copied())
        };
        let want = direction(&model).expect("a direction");
        assert_eq!(
            direction(&loaded),
            Some(want),
            "{case:?}: heading and gradient"
        );
        let points: Vec<f64> = case.points(50, 3).into_iter().flatten().collect();
        for k in 1..3 {
            let of = |m: &Model| {
                let d = m.evaluate_frame_direction(case.name(), k, &points);
                d.expect("directions")
            };
            let (a, b) = (of(&model), of(&loaded));
            assert!(a.iter().any(|v| v[0].is_finite()));
            for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
                assert!(
                    (a - b).abs() <= 1e-12 || (a.is_nan() && b.is_nan()),
                    "{a} {b}"
                );
            }
        }
    }
}

#[test]
fn a_folded_fold_frame_loads_with_equal_directions() {
    let case = Case::SimilarFold;
    let mut recipe: Value = serde_json::from_str(&case.recipe(&Options::default())).expect("JSON");
    let rows: Vec<Value> = case
        .points(60, 7)
        .iter()
        .map(|&p| {
            let n = case.grad_f0(p);
            json!([p[0], p[1], p[2], case.f0(p), n[0], n[1], n[2]])
        })
        .collect();
    let features = recipe["model"]["features"].as_array_mut();
    features.expect("features").push(json!({
        "name": "s0",
        "kind": "folded_fold_frame",
        "fold_frame": case.name(),
        "settings": {"interpolatortype": "FDI", "nelements": 500, "fold_axis": [0, 1, 0],
            "limb_wl": 7.0, "limb_calculate_wavelength": false},
        "data_source": {"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"],
            "data": rows,
        }},
    }));
    let (model, _) = built(&recipe.to_string());
    let loaded = saved_and_loaded(&model, "folded_frame");
    assert_eq!(loaded.stale(), Vec::<String>::new());
    assert_eq!(loaded.snapshot().frame_directions.len(), 2);
    let points: Vec<f64> = case.points(50, 3).into_iter().flatten().collect();
    for k in 1..3 {
        let of = |m: &Model| {
            let d = m.evaluate_frame_direction("s0", k, &points);
            d.expect("directions")
        };
        let (a, b) = (of(&model), of(&loaded));
        assert!(a.iter().any(|v| v[0].is_finite()));
        for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
            assert!(
                (a - b).abs() <= 1e-12 || (a.is_nan() && b.is_nan()),
                "{a} {b}"
            );
        }
    }
}

#[test]
fn a_removed_fold_frame_has_no_direction() {
    let (mut model, _) = built(&fold_recipe(None));
    assert_eq!(model.snapshot().frame_directions.len(), 1);
    let name = Case::SimilarFold.name().to_string();
    model.edit(Edit::RemoveFeature { name }).expect("edit");
    model.update().expect("update");
    assert!(model.snapshot().frame_directions.is_empty());
}

/// The similar fold as the fold frame "frame". Its data are f0 = z only, so the heading
/// comes from the `fold_axis` of the first user.
fn frame_without_axis_data() -> Value {
    let case = Case::SimilarFold;
    let mut recipe: Value = serde_json::from_str(&case.recipe(&Options::default())).expect("JSON");
    let rows: Vec<Value> = case
        .points(100, 100)
        .iter()
        .map(|p| json!([p[0], p[1], p[2], p[2], 0.0, 0.0, 1.0, "gradient", 0]))
        .collect();
    let frame = &mut recipe["model"]["features"][0];
    frame["data_source"]["dataframe"]["data"] = json!(rows);
    frame["settings"]["nelements"] = json!(500);
    recipe
}

/// A folded foliation "s0" that uses the frame "frame".
fn user(axis: [f64; 3]) -> Value {
    let rows: Vec<Value> = Case::SimilarFold
        .points(40, 7)
        .iter()
        .map(|p| json!([p[0], p[1], p[2], p[2], 0.0, 0.0, 1.0]))
        .collect();
    json!({"name": "s0", "kind": "folded_foliation", "fold_frame": "frame",
        "settings": {"interpolatortype": "FDI", "nelements": 500, "fold_axis": axis,
            "limb_wl": 7.0, "limb_calculate_wavelength": false},
        "data_source": {"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"], "data": rows}}})
}

fn with_user(mut recipe: Value, axis: [f64; 3]) -> Value {
    let features = recipe["model"]["features"].as_array_mut();
    features.expect("features").push(user(axis));
    recipe
}

fn loaded_text(recipe: &Value) -> Model {
    let options = LoadOptions::default();
    let text = recipe.to_string();
    Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options).expect("load")
}

fn set_axis(axis: [f64; 3]) -> Edit {
    Edit::Setting {
        feature: "s0".into(),
        block: SettingsBlock::Main,
        key: "fold_axis".into(),
        value: Some(json!(axis)),
    }
}

fn add_user(axis: [f64; 3]) -> Edit {
    Edit::AddFeature {
        entry: Box::new(serde_json::from_value(user(axis)).expect("a feature")),
        data: None,
    }
}

fn remove_user() -> Edit {
    Edit::RemoveFeature { name: "s0".into() }
}

/// The effect of `edit` on the frame "frame" of `recipe`.
fn frame_effect(recipe: &Value, edit: Edit) -> Option<Effect> {
    let impact = loaded_text(recipe).edit(edit).expect("edit");
    let mut features = impact.features.into_iter();
    features.find(|(n, _)| n == "frame").map(|(_, e)| e)
}

#[test]
fn an_edit_of_the_fold_axis_gives_the_directions_of_a_new_model() {
    let recipe = |axis| with_user(frame_without_axis_data(), axis).to_string();
    let (mut model, _) = built(&recipe([1.0, 0.0, 0.0]));
    model.edit(set_axis([0.0, 1.0, 0.0])).expect("edit");
    let path = std::env::temp_dir().join("frame_axis_pending.json");
    assert!(matches!(
        model.save_with_fields(&path),
        Err(ModelError::PendingEdits)
    ));
    model.update().expect("update");
    let (new, _) = built(&recipe([0.0, 1.0, 0.0]));
    let of = |m: &Model| {
        let d = m.evaluate_frame_direction("frame", 1, &[6.0, 1.0, 0.0]);
        d.expect("directions")
    };
    assert_eq!(of(&model), of(&new));
}

#[test]
fn a_new_heading_makes_the_frame_stale() {
    let alone = frame_without_axis_data();
    let used = with_user(alone.clone(), [1.0, 0.0, 0.0]);
    let new = Some(Effect::NewSolve);
    assert_eq!(frame_effect(&used, set_axis([0.0, 1.0, 0.0])), new);
    assert_eq!(frame_effect(&alone, add_user([1.0, 0.0, 0.0])), new);
    assert_eq!(frame_effect(&used, remove_user()), new);
    // The same direction is the same heading.
    assert_eq!(frame_effect(&used, set_axis([2.0, 0.0, 0.0])), None);
}

#[test]
fn a_fold_axis_does_not_change_a_frame_with_axis_data_or_the_old_model() {
    let data: Value =
        serde_json::from_str(&Case::SimilarFold.recipe(&Options::default())).expect("JSON");
    let mut old = frame_without_axis_data();
    old["model"]["frame_model"] = json!("scalar");
    for alone in [data, old] {
        let used = with_user(alone.clone(), [1.0, 0.0, 0.0]);
        assert_eq!(frame_effect(&used, set_axis([0.0, 1.0, 0.0])), None);
        assert_eq!(frame_effect(&alone, add_user([1.0, 0.0, 0.0])), None);
        assert_eq!(frame_effect(&used, remove_user()), None);
    }
}

#[test]
fn inequality_rows_get_the_offset_of_the_value_rows() {
    let case = Case::SimilarFold;
    let recipe = |origin: f64| {
        let mut recipe = frame_without_axis_data();
        let table = &mut recipe["model"]["features"][0]["data_source"]["dataframe"];
        table["columns"] = json!([
            "X",
            "Y",
            "Z",
            "val",
            "vx",
            "vy",
            "vz",
            "vector_type",
            "coord",
            "l",
            "u"
        ]);
        let rows = table["data"].as_array_mut().expect("rows");
        for row in rows.iter_mut() {
            let row = row.as_array_mut().expect("row");
            row.extend([Value::Null, Value::Null]);
        }
        rows.push(json!([3, 1, 0, null, 1, 0, 0, "normal", 1, null, null]));
        for p in case.points(12, 1) {
            let v = p[0] - 6.0 + origin;
            rows.push(json!([
                p[0], p[1], p[2], v, null, null, null, null, 1, null, null
            ]));
        }
        for p in case.points(6, 2) {
            let v = p[0] - 6.0 + origin;
            let (l, u) = (v - 0.5, v + 0.5);
            rows.push(json!([
                p[0], p[1], p[2], null, null, null, null, null, 1, l, u
            ]));
        }
        recipe.to_string()
    };
    let points: Vec<f64> = case.points(100, 3).into_iter().flatten().collect();
    let of = |origin| {
        let (model, _) = built(&recipe(origin));
        let v = model.evaluate_fold_frame("frame", 1, &points);
        v.expect("values")
    };
    let worst = of(0.0)
        .iter()
        .zip(of(100.0))
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    assert!(worst < 1e-6, "{worst}");
}
