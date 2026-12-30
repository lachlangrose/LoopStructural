//! WebAssembly binding (wasm-bindgen) of the geological model of `loop-model-core`.
//!
//! `wasm-bindgen` writes the JavaScript signatures and their types from this file. The file
//! `README.md` of this package has the examples.
//!
//! A panic is a WebAssembly trap. The module is not usable after it: start a new worker.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use loop_io_core::{Association, DataArray, Values};
use loop_model_core::data::from_inline;
use loop_model_core::edit_json::edit_from_json;
use loop_model_core::{
    BlockModelRequest, Isovalues, LoadOptions, ModelError, ProgressEvent, SkipReason, Skipped,
    Stage, SurfaceResult, UpdateControl, report_json,
};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
/** The message of each `Error` that `Model` throws is this object as JSON text. */
export interface ModelErrorInfo {
  /** For example "Recipe", "Data", "Edit", "UnknownFeature", "PendingEdits" or "InvalidInput". */
  kind: string;
  message: string;
}
export interface ProgressEvent {
  feature: string;
  stage: 'start' | 'end';
  index: number;
}
export interface UpdateReport {
  /** The names of the features that the update built. */
  built: string[];
  /** One report for each solve. `dropped` has the count of the rows that were left out. */
  reports: {
    converged: boolean;
    iterations: number;
    residual: number | null;
    max_violation: number | null;
    warnings: string[];
    dropped: Record<string, number>;
  }[];
  warnings: string[];
  blocked: unknown;
  groups: unknown[];
  [key: string]: unknown;
}
export interface NamedArray {
  name: string;
  association: 'vertex' | 'cell' | 'object';
  components: number;
  values: Float64Array | Int32Array | string[];
  valueMap: { id: number; name: string; colour: number[] }[] | null;
}
export interface Skipped {
  feature: string;
  unit: string | null;
  value: number | null;
  reason: 'no_surface' | 'no_values' | 'no_boundary' | 'blocked' | 'not_built';
}
export interface Surface {
  name: string;
  /** x, y, z of each vertex, in world coordinates. */
  vertices: Float64Array;
  /** Three vertex indices of each triangle. */
  triangles: Uint32Array;
  data: NamedArray[];
}
export interface SurfaceResult {
  surfaces: Surface[];
  skipped: Skipped[];
  stale: string[];
}
export interface BlockModel {
  name: string;
  origin: [number, number, number];
  cellSizes: [number[], number[], number[]];
  cells: [number, number, number];
  frame: { origin: number[]; rotation: number[][] } | null;
  data: NamedArray[];
  skipped: Skipped[];
  stale: string[];
}
"#;

#[wasm_bindgen]
extern "C" {
    /// A JavaScript function.
    #[wasm_bindgen(typescript_type = "(event: ProgressEvent) => void")]
    pub type ProgressFunction;
    #[wasm_bindgen(method, catch, js_name = call)]
    fn call(this: &ProgressFunction, receiver: &JsValue, event: &JsValue) -> Result<(), JsValue>;

    #[wasm_bindgen(js_namespace = JSON, catch)]
    fn parse(text: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = Reflect, catch, js_name = get)]
    fn get_key(target: &JsValue, key: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = Reflect, catch, js_name = get)]
    fn get_index(target: &JsValue, index: usize) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = Reflect, catch, js_name = set)]
    fn set_f64(target: &JsValue, key: &str, values: Vec<f64>) -> Result<bool, JsValue>;
    #[wasm_bindgen(js_namespace = Reflect, catch, js_name = set)]
    fn set_i32(target: &JsValue, key: &str, values: Vec<i32>) -> Result<bool, JsValue>;
    #[wasm_bindgen(js_namespace = Reflect, catch, js_name = set)]
    fn set_u32(target: &JsValue, key: &str, values: Vec<u32>) -> Result<bool, JsValue>;
}

/// Make a JavaScript error. Its message is JSON text with the keys `kind` and `message`.
fn error(kind: &str, message: impl ToString) -> JsValue {
    let text = json!({"kind": kind, "message": message.to_string()}).to_string();
    JsError::new(&text).into()
}

fn invalid(message: impl ToString) -> JsValue {
    error("InvalidInput", message)
}

fn model_error(e: ModelError) -> JsValue {
    let kind = match &e {
        ModelError::Recipe { .. } => "Recipe",
        ModelError::RecipeVersion { .. } => "RecipeVersion",
        ModelError::Cancelled { .. } => "Cancelled",
        ModelError::NoCallback { .. } => "NoCallback",
        ModelError::Callback { .. } => "Callback",
        ModelError::UnknownFeature { .. } => "UnknownFeature",
        ModelError::Data { .. } => "Data",
        ModelError::Edit { .. } => "Edit",
        ModelError::InUse { .. } => "InUse",
        ModelError::Instructions { .. } => "Instructions",
        ModelError::UnsupportedEvents { .. } => "UnsupportedEvents",
        ModelError::NoConvergence { .. } => "NoConvergence",
        ModelError::PendingEdits => "PendingEdits",
        ModelError::Blocked { .. } => "Blocked",
        ModelError::Core(_) => "Core",
        ModelError::Build(_) => "Build",
    };
    error(kind, e)
}

/// Make a JavaScript value from a JSON value. A number that is not finite is `null`.
fn to_js(value: &Value) -> Result<JsValue, JsValue> {
    parse(&value.to_string())
}

/// Change integers to 32 bits, because JavaScript numbers do not mix with 64 bit integers.
fn int32(values: &[i64]) -> Result<Vec<i32>, JsValue> {
    let small = values.iter().map(|&v| i32::try_from(v));
    small
        .collect::<Result<_, _>>()
        .map_err(|_| invalid("an id does not fit in 32 bits"))
}

fn check_points(points: &[f64]) -> Result<(), JsValue> {
    if points.len().is_multiple_of(3) {
        Ok(())
    } else {
        Err(invalid("the number of coordinates must be a multiple of 3"))
    }
}

/// Read three counts, for example `[20, 20, 10]`.
fn counts(name: &str, values: Option<Vec<u32>>) -> Result<Option<[usize; 3]>, JsValue> {
    let Some(values) = values else {
        return Ok(None);
    };
    let three: [u32; 3] = values
        .try_into()
        .map_err(|_| invalid(format!("{name} must have 3 numbers")))?;
    Ok(Some(three.map(|v| v as usize)))
}

fn skipped(list: &[Skipped]) -> Value {
    let entry = |s: &Skipped| {
        let reason = match s.reason {
            SkipReason::NoSurface => "no_surface",
            SkipReason::NoValues => "no_values",
            SkipReason::NoBoundary => "no_boundary",
            SkipReason::Blocked => "blocked",
            SkipReason::NotBuilt => "not_built",
        };
        json!({"feature": s.feature, "unit": s.unit, "value": s.value, "reason": reason})
    };
    list.iter().map(entry).collect()
}

/// Write the arrays with no numbers. `fill_arrays` adds the numbers as typed arrays.
fn arrays(list: &[DataArray]) -> Value {
    let entry = |a: &DataArray| {
        let association = match a.association {
            Association::Vertex => "vertex",
            Association::Cell => "cell",
            Association::Object => "object",
        };
        let map = a.value_map.as_ref().map(|entries| {
            let entry = entries
                .iter()
                .map(|e| json!({"id": e.id, "name": e.name, "colour": e.colour}));
            entry.collect::<Value>()
        });
        let text = match &a.values {
            Values::Text(v) => json!(v),
            _ => Value::Null,
        };
        json!({
            "name": a.name,
            "association": association,
            "components": a.components,
            "values": text,
            "valueMap": map,
        })
    };
    list.iter().map(entry).collect()
}

/// Put the numbers of the arrays into the key `data` of `target`.
fn fill_arrays(target: &JsValue, list: &[DataArray]) -> Result<(), JsValue> {
    let data = get_key(target, "data")?;
    for (i, a) in list.iter().enumerate() {
        let entry = get_index(&data, i)?;
        match &a.values {
            Values::Float(v) => set_f64(&entry, "values", v.clone())?,
            Values::Integer(v) => set_i32(&entry, "values", int32(v)?)?,
            Values::Text(_) => true,
        };
    }
    Ok(())
}

fn surfaces(result: &SurfaceResult) -> Result<JsValue, JsValue> {
    let list = result.surfaces.iter();
    let list: Value = list
        .map(|s| json!({"name": s.name, "data": arrays(&s.data)}))
        .collect();
    let out = to_js(&json!({
        "surfaces": list,
        "skipped": skipped(&result.skipped),
        "stale": result.stale,
    }))?;
    let list = get_key(&out, "surfaces")?;
    for (i, s) in result.surfaces.iter().enumerate() {
        let entry = get_index(&list, i)?;
        set_f64(&entry, "vertices", s.vertices.as_flattened().to_vec())?;
        set_u32(&entry, "triangles", s.triangles.as_flattened().to_vec())?;
        fill_arrays(&entry, &s.data)?;
    }
    Ok(out)
}

const OPTIONS: LoadOptions = LoadOptions {
    solved_fields: false,
    threads: 1,
};

fn factory() -> Arc<loop_interpolation_core::StandardFactory> {
    Arc::new(loop_interpolation_core::StandardFactory)
}

/// A geological model. Points are flat: x, y, z of the first point, then of the second point.
#[wasm_bindgen]
pub struct Model {
    inner: loop_model_core::Model,
}

#[wasm_bindgen]
impl Model {
    /// Read a recipe (JSON text). The data must be inline tables. This does not solve.
    #[wasm_bindgen(constructor)]
    pub fn new(#[wasm_bindgen(js_name = recipeJson)] recipe_json: &str) -> Result<Self, JsValue> {
        loop_model_core::Model::from_recipe_str(recipe_json, true, None, factory(), OPTIONS)
            .map(|inner| Self { inner })
            .map_err(model_error)
    }

    /// Edit the model. `argsJson` is the JSON text of the arguments of the edit kind. A table
    /// is `{"columns": [...], "data": [[...], ...]}`: the key `add` of the kind `data`, and
    /// the key `data` of the kinds `add_feature` and `history`. Returns the effect on each
    /// feature.
    #[wasm_bindgen(unchecked_return_type = "Record<string, 'new_solve' | 'extent_only'>")]
    pub fn edit(
        &mut self,
        kind: &str,
        #[wasm_bindgen(js_name = argsJson)] args_json: &str,
    ) -> Result<JsValue, JsValue> {
        let mut args: Value = serde_json::from_str(args_json).map_err(invalid)?;
        let key = if kind == "data" { "add" } else { "data" };
        let is_table = |v: &Value| matches!(v, Value::Object(_));
        let table = match args.get_mut(key) {
            Some(v) if is_table(v) && ["data", "add_feature", "history"].contains(&kind) => {
                // The edit reader wants `add: true` or an empty `data` with the rows apart.
                Some(std::mem::replace(
                    v,
                    if key == "add" {
                        json!(true)
                    } else {
                        Value::Null
                    },
                ))
            }
            _ => None,
        };
        let rows = match table {
            Some(table) => {
                let frame = serde_json::from_value(table).map_err(invalid)?;
                Some(from_inline(&frame).map_err(model_error)?)
            }
            None => None,
        };
        let edit = edit_from_json(kind, &args, rows).map_err(|e| error("Edit", e.to_string()))?;
        let impact = self.inner.edit(edit).map_err(model_error)?;
        let mut out = serde_json::Map::new();
        for pair in report_json::impact(&impact)["features"]
            .as_array()
            .into_iter()
            .flatten()
        {
            out.insert(pair[0].as_str().unwrap_or_default().into(), pair[1].clone());
        }
        to_js(&Value::Object(out))
    }

    /// Solve the stale features. `onProgress` gets an event at the start and at the end of
    /// each feature. If it throws, the update stops before the next feature, the model does
    /// not change and `update` throws the same value. Do not call the model from it.
    #[wasm_bindgen(unchecked_return_type = "UpdateReport")]
    pub fn update(
        &mut self,
        #[wasm_bindgen(js_name = onProgress)] on_progress: Option<ProgressFunction>,
    ) -> Result<JsValue, JsValue> {
        let thrown: Mutex<Option<JsValue>> = Mutex::new(None);
        let keep = |e: JsValue| {
            if let Ok(mut first) = thrown.lock() {
                first.get_or_insert(e);
            }
        };
        let cancel = AtomicBool::new(false);
        let progress = |event: &ProgressEvent| {
            let Some(function) = &on_progress else { return };
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let stage = match event.stage {
                Stage::Start => "start",
                Stage::End => "end",
            };
            let event = json!({"feature": event.feature, "stage": stage, "index": event.index});
            if let Err(e) = to_js(&event).and_then(|e| function.call(&JsValue::NULL, &e)) {
                keep(e);
                cancel.store(true, Ordering::Relaxed);
            }
        };
        let result = self.inner.update_with(UpdateControl {
            progress: Some(&progress),
            cancel: Some(&cancel),
        });
        let thrown = thrown.into_inner().unwrap_or_default();
        match (result, thrown) {
            (Err(_), Some(e)) => Err(e),
            (Err(e), None) => Err(model_error(e)),
            (Ok(report), thrown) => {
                let mut report = report_json::update_report(&report);
                if let (Some(_), Some(list)) = (thrown, report["warnings"].as_array_mut()) {
                    list.push(json!(
                        "onProgress threw after the last solve started: the update is complete"
                    ));
                }
                to_js(&report)
            }
        }
    }

    /// The names of the features that the next update solves.
    pub fn stale(&self) -> Vec<String> {
        self.inner.stale()
    }

    /// The recipe with the edits, as JSON text. Store it with `fieldsBytes()`.
    #[wasm_bindgen(js_name = recipeJson)]
    pub fn recipe_json(&self) -> Result<String, JsValue> {
        self.inner.recipe_json().map_err(model_error)
    }

    /// The solved fields as the bytes of an npz file. An edit with no update is an error.
    #[wasm_bindgen(js_name = fieldsBytes)]
    pub fn fields_bytes(&self) -> Result<Vec<u8>, JsValue> {
        self.inner.fields_bytes().map_err(model_error)
    }

    /// Load the bytes of `fieldsBytes()` with no solve. The model must have the same recipe.
    /// An error does not change the model.
    #[wasm_bindgen(js_name = loadFields)]
    pub fn load_fields(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        let recipe = self.recipe_json()?;
        self.inner =
            loop_model_core::Model::from_recipe_and_fields(&recipe, bytes, factory(), OPTIONS)
                .map_err(model_error)?;
        Ok(())
    }

    /// The values of a feature at the points. A point with no value gives NaN.
    #[wasm_bindgen(js_name = evaluateFeature)]
    pub fn evaluate_feature(&self, feature: &str, points: &[f64]) -> Result<Vec<f64>, JsValue> {
        check_points(points)?;
        self.inner
            .evaluate_feature(feature, points)
            .map_err(model_error)
    }

    /// The unit ids at the points.
    #[wasm_bindgen(js_name = evaluateIds)]
    pub fn evaluate_ids(&self, points: &[f64]) -> Result<Vec<i32>, JsValue> {
        check_points(points)?;
        int32(&self.inner.evaluate_ids(points).map_err(model_error)?)
    }

    /// The sum of the displacement of all the faults at the points, in model units.
    #[wasm_bindgen(js_name = evaluateDisplacement)]
    pub fn evaluate_displacement(&self, points: &[f64]) -> Result<Vec<f64>, JsValue> {
        check_points(points)?;
        self.inner
            .evaluate_displacement(points)
            .map_err(model_error)
    }

    /// The isosurfaces of a feature: at `values`, or at `count` values, or at the mean value.
    /// `nodes` is the grid of the surface search.
    #[wasm_bindgen(unchecked_return_type = "SurfaceResult")]
    pub fn isosurfaces(
        &self,
        feature: &str,
        values: Option<Vec<f64>>,
        nodes: Option<Vec<u32>>,
        count: Option<u32>,
    ) -> Result<JsValue, JsValue> {
        let choice = match (values, count) {
            (None, None) => Isovalues::Mean,
            (Some(v), None) => Isovalues::Values(v),
            (None, Some(n)) => Isovalues::Count(n as usize),
            (Some(_), Some(_)) => return Err(invalid("give values or count, not the two")),
        };
        let nodes = counts("nodes", nodes)?;
        let result = self.inner.isosurfaces(feature, &choice, nodes);
        surfaces(&result.map_err(model_error)?)
    }

    /// The surfaces at the base (or at the top, with `tops`) of the units.
    #[wasm_bindgen(js_name = stratigraphicSurfaces, unchecked_return_type = "SurfaceResult")]
    pub fn stratigraphic_surfaces(
        &self,
        units: Option<Vec<String>>,
        tops: Option<bool>,
        nodes: Option<Vec<u32>>,
    ) -> Result<JsValue, JsValue> {
        let nodes = counts("nodes", nodes)?;
        let result =
            self.inner
                .stratigraphic_surfaces(units.as_deref(), tops.unwrap_or(false), nodes);
        surfaces(&result.map_err(model_error)?)
    }

    /// The surfaces of the faults.
    #[wasm_bindgen(js_name = faultSurfaces, unchecked_return_type = "SurfaceResult")]
    pub fn fault_surfaces(
        &self,
        faults: Option<Vec<String>>,
        nodes: Option<Vec<u32>>,
    ) -> Result<JsValue, JsValue> {
        let nodes = counts("nodes", nodes)?;
        let result = self.inner.fault_surfaces(faults.as_deref(), nodes);
        surfaces(&result.map_err(model_error)?)
    }

    /// The unit ids on a block grid, with the values of `features` and the displacement.
    #[wasm_bindgen(js_name = blockModel, unchecked_return_type = "BlockModel")]
    pub fn block_model(
        &self,
        cells: Option<Vec<u32>>,
        features: Option<Vec<String>>,
        displacement: Option<bool>,
    ) -> Result<JsValue, JsValue> {
        let request = BlockModelRequest {
            cells: counts("cells", cells)?,
            features: features.unwrap_or_default(),
            displacement: displacement.unwrap_or(false),
        };
        let result = self.inner.block_model(&request).map_err(model_error)?;
        let b = &result.block_model;
        let frame = b.frame.as_ref();
        let out = to_js(&json!({
            "name": b.name,
            "origin": b.origin,
            "cellSizes": b.cell_sizes,
            "cells": b.cells,
            "frame": frame.map(|f| json!({"origin": f.origin, "rotation": f.rotation})),
            "data": arrays(&b.data),
            "skipped": skipped(&result.skipped),
            "stale": result.stale,
        }))?;
        fill_arrays(&out, &b.data)?;
        Ok(out)
    }
}
