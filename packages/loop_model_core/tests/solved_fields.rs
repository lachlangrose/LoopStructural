#![cfg(feature = "recipe")]
//! Tests of the solved fields of spec 017.
//!
//! The `probe_` tests check the assumptions of the save and of the update with the public
//! API of the crate. The `file_` tests check the write and the read of a fields file. The
//! other tests check `save_with_fields` and the load of its files.

pub mod common;

use common::{FlatJobs, PROBE, recipe_text, recipe_text_raw};
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::Interpolator;
use loop_common_core::mesh::{NO_NEIGHBOUR, Order, Orientation, TetraSupport};
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{JobSource, LoadOptions, Model};
use loop_model_core::data::{DataTarget, RawColumn, RawTable};
use loop_model_core::edit::{Edit, RowEdit, SettingsBlock};
use loop_model_core::error::ModelError;
use loop_model_core::mesh::field::{FieldEval, SupportField, TetraField};
use loop_model_core::mesh::search::Search;
use loop_model_core::model::ModelSnapshot;
use loop_model_core::model::build::{
    Data, FeatureShell, Inputs, Job, MeshJob, MeshWeights, Pairs, Rows, Table, Target,
};
use loop_model_core::model::mesh_extra::{MeshExtra, RecipeFaces};
use loop_model_core::recipe;
use loop_model_core::{FieldGrid, FieldSupport, SolvedField};
use loop_model_core::{load_solved_fields, write_solved_fields};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The Python `to_dict` of a P2 support of 2 x 2 x 2 cells (probes.md, section 4).
fn p2_file() -> serde_json::Value {
    serde_json::from_str(include_str!("data/instructions/p2_support.json")).expect("JSON")
}

/// Make a P2 support from the keys `nodes` and `elements`, and check the key `neighbours`.
fn p2_from_arrays(file: &serde_json::Value) -> TetraSupport {
    let nodes: Vec<[f64; 3]> = serde_json::from_value(file["nodes"].clone()).expect("nodes");
    let elements: Vec<[u32; 10]> =
        serde_json::from_value(file["elements"].clone()).expect("elements");
    // `neighbours` is not given to `new`: the slot order of Python is not the slot order
    // of the crate (slot `i` is across corner `i`), so `new` rejects the Python table.
    let support = TetraSupport::new(
        Order::P2,
        nodes,
        elements.as_flattened().to_vec(),
        None,
        Orientation::Any,
        None,
    )
    .expect("P2 support");
    // The two tables have the same neighbours for each element.
    let neighbours: Vec<[i64; 4]> =
        serde_json::from_value(file["neighbours"].clone()).expect("neighbours");
    assert_eq!(neighbours.len(), support.n_elements());
    for (e, row) in neighbours.iter().enumerate() {
        let mut python = row.map(|n| u32::try_from(n).unwrap_or(NO_NEIGHBOUR));
        let mut made = support.neighbours(e);
        python.sort_unstable();
        made.sort_unstable();
        assert_eq!(python, made, "element {e}");
    }
    support
}

/// The bucket search of the Python `UnStructuredTetMesh`. It uses only the mesh.
fn python_buckets(s: &TetraSupport) -> Search {
    let bounds = |points: &mut dyn Iterator<Item = [f64; 3]>| {
        points.fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| {
            (
                std::array::from_fn(|k| lo[k].min(p[k])),
                std::array::from_fn(|k| hi[k].max(p[k])),
            )
        })
    };
    let boxes: Vec<([f64; 3], [f64; 3])> = (0..s.n_elements())
        .map(|e| bounds(&mut s.element(e)[..4].iter().map(|&n| s.nodes()[n as usize])))
        .collect();
    let (lo, hi) = bounds(&mut s.nodes().iter().copied());
    let length: [f64; 3] = std::array::from_fn(|k| hi[k] - lo[k]);
    let origin: [f64; 3] = std::array::from_fn(|k| lo[k] - 0.1 * length[k]);
    let size: [f64; 3] = std::array::from_fn(|k| hi[k] + 0.1 * length[k] - origin[k]);
    let longest = length.into_iter().fold(0.0, f64::max);
    let nsteps: [usize; 3] = std::array::from_fn(|k| {
        let mut extent: Vec<f64> = boxes.iter().map(|b| b.1[k] - b.0[k]).collect();
        extent.sort_by(f64::total_cmp);
        let n = extent.len();
        let median = 0.5 * (extent[(n - 1) / 2] + extent[n / 2]);
        let step = 0.5 * median.max(longest * 1e-6);
        ((size[k] / step).ceil() as usize).max(2)
    });
    let step_vector: [f64; 3] = std::array::from_fn(|k| size[k] / (nsteps[k] - 1) as f64);
    let cells: [usize; 3] = std::array::from_fn(|k| nsteps[k] - 1);
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); cells.iter().product()];
    for (e, b) in boxes.iter().enumerate() {
        let cell = |p: [f64; 3], k: usize| {
            let i = ((p[k] - origin[k]) / step_vector[k]).floor().max(0.0) as usize;
            i.min(cells[k] - 1)
        };
        for z in cell(b.0, 2)..=cell(b.1, 2) {
            for y in cell(b.0, 1)..=cell(b.1, 1) {
                for x in cell(b.0, 0)..=cell(b.1, 0) {
                    lists[x + cells[0] * (y + cells[1] * z)].push(e as u32);
                }
            }
        }
    }
    let mut starts = vec![0u32];
    let mut items = Vec::new();
    for l in lists {
        items.extend(l);
        starts.push(items.len() as u32);
    }
    Search::Buckets {
        origin,
        nsteps,
        step_vector,
        starts,
        items,
    }
}

/// A quadratic function. A P2 field with the Python node numbering gives it exactly.
fn quadratic(p: [f64; 3]) -> f64 {
    let [x, y, z] = p;
    x * x + 2.0 * y * y - z * z + x * y - 3.0 * y * z + 0.5 * x * z + x - 2.0 * z + 4.0
}

/// Check the element, the value and the gradient of a search inside each element.
fn check_search(support: &Arc<TetraSupport>, search: Search) {
    let field = TetraField::new(
        support.clone(),
        Arc::new(search),
        support.nodes().iter().map(|&p| quadratic(p)).collect(),
    );
    for e in 0..support.n_elements() {
        let c = support.barycentre(e);
        // A point that is not the barycentre: it shows a wrong order of the edge nodes.
        let corner = support.nodes()[support.element(e)[0] as usize];
        let p: [f64; 3] = std::array::from_fn(|k| 0.5 * (c[k] + corner[k]));
        for q in [c, p] {
            let found = field.search.locate(support, q).expect("element");
            assert_eq!(found.element, e);
            assert!((field.value(q) - quadratic(q)).abs() < 1e-9, "element {e}");
        }
        let [x, y, z] = p;
        let g = [
            2.0 * x + y + 0.5 * z + 1.0,
            4.0 * y + x - 3.0 * z,
            -2.0 * z - 3.0 * y + 0.5 * x - 2.0,
        ];
        for (a, b) in field.gradient(p).iter().zip(g) {
            assert!((a - b).abs() < 1e-9, "element {e}: {a} {b}");
        }
    }
    assert!(field.value([-50.0; 3]).is_nan());
}

#[test]
fn probe_p2_support_from_the_python_arrays() {
    let file = p2_file();
    let support = Arc::new(p2_from_arrays(&file));
    assert_eq!((support.n_nodes(), support.n_elements()), (117, 40));
    // With the 3 grid keys: the cell search finds the elements of the Python order.
    let key = |k: &str| file[k].clone();
    check_search(
        &support,
        Search::Cells {
            origin: serde_json::from_value(key("origin")).expect("origin"),
            nsteps_cells: serde_json::from_value(key("nsteps_cells")).expect("nsteps_cells"),
            step_vector: serde_json::from_value(key("step_vector")).expect("step_vector"),
        },
    );
}

#[test]
fn probe_p2_search_without_the_grid_keys() {
    let mut file = p2_file();
    let map = file.as_object_mut().expect("object");
    for key in ["origin", "step_vector", "nsteps_cells"] {
        map.remove(key).expect("grid key");
    }
    let support = Arc::new(p2_from_arrays(&file));
    let search = python_buckets(&support);
    check_search(&support, search);
}

/// The number of nodes of the small PLI grid on each axis.
const NODES: [usize; 3] = [5, 4, 3];

/// One P1 mesh job with the target `Target::Feature(0)`: flat layers, value = z - 500.
struct PliJobs;

impl JobSource for PliJobs {
    fn job(&self, feature: &str, _model: &ModelSnapshot) -> Result<Job, ModelError> {
        let step = std::array::from_fn(|a| 1000.0 / (NODES[a] - 1) as f64);
        let grid = StructuredGrid3D::new([0.0; 3], NODES, step);
        let support = TetraSupport::from_grid(&grid, Order::P1, None).expect("P1 mesh");
        let f = support.faces();
        let extra = MeshExtra {
            search: Arc::new(Search::Cells {
                origin: grid.origin,
                nsteps_cells: NODES.map(|n| n - 1),
                step_vector: grid.step_vector,
            }),
            faces: Some(RecipeFaces {
                pairs: f.pairs.clone(),
                nodes: f.nodes.clone(),
                normals: f.normals.clone(),
                quadrature: None,
            }),
        };
        let (mut value, mut normal) = (vec![], vec![]);
        for x in [250.0, 500.0, 750.0] {
            for y in [250.0, 500.0, 750.0] {
                for z in [250.0, 750.0] {
                    value.extend([x, y, z, z - 500.0, 1.0]);
                    normal.extend([x, y, z, 0.0, 0.0, 1.0, 1.0]);
                }
            }
        }
        let n = value.len() / 5;
        let all = || Rows {
            rows: (0..n).collect(),
            weights: vec![1.0; n],
        };
        Ok(Job {
            target: Target::Feature(0),
            name: feature.to_string(),
            grid,
            frame: None,
            order: vec![],
            vector_order: vec![],
            data: Data {
                value: Table {
                    cols: 5,
                    values: value,
                },
                normal: Table {
                    cols: 7,
                    values: normal,
                },
                ..Data::default()
            },
            inputs: Inputs {
                value: all(),
                gradient: Rows::default(),
                normal: all(),
                tangent: Rows::default(),
                interface: None,
                value_bound: Rows::default(),
                pair_bound: Pairs::default(),
                regularisation: [1.0; 6],
                border: [1.0; 3],
                directional: vec![],
                ridge_factor: None,
                settings: vec![],
            },
            orthogonal: vec![],
            equality: vec![],
            warm_start: false,
            feature: Some(FeatureShell {
                order: vec![],
                regions: vec![],
            }),
            mesh: Some(MeshJob {
                support: Arc::new(support),
                extra,
                weights: MeshWeights {
                    cgw: 0.1,
                    cpw: 1.0,
                    npw: 1.0,
                    gpw: 1.0,
                    tpw: 1.0,
                    steepness: 0.0,
                    quadrature_points: None,
                },
                fold: None,
            }),
            data_restored: false,
            distance: None,
        })
    }
}

/// Make an engine with the real methods and no fields file.
fn engine(features: &[common::Spec]) -> Model {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(
        &recipe_text(features),
        true,
        None,
        Arc::new(StandardFactory),
        opts,
    )
    .expect("engine")
}

#[test]
fn probe_mesh_field_data_is_readable_after_a_pli_build() {
    let mut engine = engine(&[("foliation", "a", &[])]);
    engine.set_job_source(Arc::new(PliJobs));
    engine.update().expect("build");
    let feature = engine.snapshot().features[0].as_ref().expect("slot 0");
    let SupportField::Tetra(field) = &feature.field else {
        panic!("a mesh field is expected");
    };
    let Search::Cells {
        origin,
        nsteps_cells,
        step_vector,
    } = field.search.as_ref()
    else {
        panic!("a cell search is expected");
    };
    let nsteps = nsteps_cells.map(|n| n + 1);
    assert_eq!(field.support.order(), Order::P1);
    assert!(field.support.frame().is_none());
    assert_eq!(*origin, [0.0; 3]);
    assert_eq!(nsteps, NODES);
    assert_eq!(field.values.len(), NODES.iter().product::<usize>());
    // The node order is the order of the Python grid: x changes first.
    for (i, node) in field.support.nodes().iter().enumerate() {
        let index = [
            i % nsteps[0],
            i / nsteps[0] % nsteps[1],
            i / nsteps[0] / nsteps[1],
        ];
        for k in 0..3 {
            let want = origin[k] + step_vector[k] * index[k] as f64;
            assert!((node[k] - want).abs() < 1e-9, "node {i}");
        }
        assert!((field.values[i] - (node[2] - 500.0)).abs() < 1.0);
    }
}

/// Make an engine that built "a", then add the features "b" and "c" and do not update.
fn engine_with_two_new_features() -> Model {
    let mut engine = engine(&[("foliation", "a", &[])]);
    engine.set_job_source(FlatJobs::new(&["a"], 0.0));
    // The test method of `FlatJobs` is the real "fdi" method here.
    engine.update().expect("first update");

    for name in ["b", "c"] {
        // Spec 020: the version 2 reader is gone, so the entry is read from its own JSON text.
        let entry: recipe::Feature =
            serde_json::from_value(json!({"kind": "foliation", "name": name})).expect("entry");
        engine
            .edit(Edit::AddFeature {
                entry: Box::new(entry),
                data: Some(RawTable {
                    names: ["X", "Y", "Z", "val"].map(String::from).to_vec(),
                    columns: vec![RawColumn::Number(vec![500.0]); 4],
                }),
            })
            .expect("add");
    }
    engine
}

#[test]
fn probe_update_takes_a_new_slot_and_keeps_the_old_slots() {
    // A gap in the new indices (3 and 4, with 1 slot) is not accepted. A failed update
    // can undo the pending edits, so this check has its own engine.
    let mut gap = engine_with_two_new_features();
    gap.set_job_source(FlatJobs::new(&["a", "x", "y", "b", "c"], 0.0));
    gap.update().expect_err("a gap");
    assert_eq!(gap.snapshot().features.len(), 1);

    let mut engine = engine_with_two_new_features();
    let old = engine.snapshot().features[0].clone().expect("slot 0");
    let values = engine.evaluate_feature("a", &PROBE).expect("a");

    // The next free indices (1 and 2) are accepted. Index 2 is larger than the 1 old slot.
    engine.set_job_source(FlatJobs::new(&["a", "b", "c"], 0.0));
    let report = engine.update().expect("second update");
    assert_eq!(report.built, ["b", "c"]);
    assert_eq!(engine.snapshot().features.len(), 3);
    let kept = engine.snapshot().features[0].as_ref().expect("slot 0");
    assert!(Arc::ptr_eq(&old, kept), "the old slot did not change");
    assert_eq!(engine.evaluate_feature("a", &PROBE).expect("a"), values);
    engine.evaluate_feature("c", &PROBE).expect("c");
}

/// Make an empty folder for one test.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("solved_fields_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

/// A digest text. The writer and the reader only compare it.
const DIGEST: &str = "0123456789abcdef";

/// One field of each support type. The values have no short decimal form.
fn three_fields() -> Vec<SolvedField> {
    let grid = FieldGrid {
        origin: [-1.5, 2.25, 1.0 / 3.0],
        step_vector: [0.1, 200.0 / 7.0, 3.0],
        nsteps: [4, 3, 2],
        rotation_xy: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };
    let values = |n: usize| (0..n).map(|i| (i as f64 - 3.0) / 7.0).collect();
    let nodes = p2_file()["nodes"].as_array().expect("nodes").len();
    // The list is in the order of the names, as the reader gives it.
    vec![
        SolvedField {
            name: "grid".to_string(),
            support: FieldSupport::Grid(grid.clone()),
            values: values(24),
        },
        SolvedField {
            name: "p2".to_string(),
            support: FieldSupport::P2 {
                support_json: p2_file().to_string(),
            },
            values: values(nodes),
        },
        SolvedField {
            name: "tet".to_string(),
            support: FieldSupport::Tet(grid),
            values: values(24),
        },
    ]
}

#[test]
fn file_round_trip_of_the_three_supports() {
    let dir = folder("round_trip");
    let path = dir.join("m.fields.npz");
    let written = three_fields();
    write_solved_fields(&path, DIGEST, &written, &Default::default()).expect("write");
    let read = load_solved_fields(&path, DIGEST).expect("load").fields;
    assert_eq!(read.len(), written.len());
    for (r, w) in read.iter().zip(&written) {
        assert_eq!(r.name, w.name);
        assert_eq!(r.support, w.support, "{}", w.name);
        assert_eq!(r.values, w.values, "{}", w.name);
    }
    load_solved_fields(&path, "other").expect_err("a wrong digest");
    std::fs::remove_dir_all(&dir).expect("remove");
}

/// The keys that the Python reader needs (`_recipe_io.py`).
#[test]
fn file_metadata_has_the_keys_of_python() {
    let dir = folder("metadata");
    let path = dir.join("m.fields.npz");
    let written = three_fields();
    write_solved_fields(&path, DIGEST, &written, &Default::default()).expect("write");

    let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).expect("open")).expect("zip");
    let mut npy = Vec::new();
    let mut entry = archive.by_name("__metadata__.npy").expect("metadata");
    assert_eq!(entry.compression(), zip::CompressionMethod::Deflated);
    entry.read_to_end(&mut npy).expect("read");
    // A version 1 npy file: a 0-d array of UTF-32 text.
    assert_eq!(npy[..8], *b"\x93NUMPY\x01\x00");
    let start = 10 + usize::from(u16::from_le_bytes([npy[8], npy[9]]));
    let header = std::str::from_utf8(&npy[10..start]).expect("header");
    let text: String = npy[start..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&c| char::from_u32(u32::from_le_bytes(c)).expect("character"))
        .collect();
    let descr = format!("'<U{}'", text.chars().count());
    assert!(header.contains(&descr), "{header}");
    assert!(header.contains("'shape': ()"), "{header}");

    let metadata: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(metadata["schema"], "LoopStructural.SolvedFields");
    assert_eq!(metadata["version"], 1);
    assert_eq!(metadata["recipe_sha256"], DIGEST);
    assert_eq!(metadata["folds"], json!({}));
    let info = &metadata["fields"];
    for (name, support_type) in [("grid", "StructuredGrid"), ("tet", "TetMesh")] {
        assert_eq!(
            info[name],
            json!({
                "support_type": support_type,
                "origin": [-1.5, 2.25, 1.0 / 3.0],
                "step_vector": [0.1, 200.0 / 7.0, 3.0],
                "nsteps": [4, 3, 2],
                "rotation_xy": [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                "dof": 24,
            })
        );
    }
    assert_eq!(
        info["p2"],
        json!({
            "support_type": "P2UnstructuredTetMesh",
            "support_json": p2_file().to_string(),
            "dof": written[1].values.len(),
        })
    );
    std::fs::remove_dir_all(&dir).expect("remove");
}

/// A factory that panics. A load must not solve.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("a solve called the method factory for {method}");
    }
}

/// A foliation with curved layers. The value is `z + (x - 500)^2 / 2000 + y / 5 - 100` and
/// the normal is its gradient. `extra` is the JSON text of more keys, each with a leading
/// comma.
fn curved(name: &str, method: &str, extra: &str) -> String {
    let mut data = Vec::new();
    for x in [100.0_f64, 300.0, 500.0, 700.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                let value = z + (x - 500.0).powi(2) / 2000.0 + y / 5.0 - 100.0;
                let dx = (x - 500.0) / 1000.0;
                data.push(format!("[{x},{y},{z},{value},null,null,null]"));
                data.push(format!("[{x},{y},{z},null,{dx},0.2,1]"));
            }
        }
    }
    format!(
        concat!(
            r#"{{"kind":"foliation","name":"{}","#,
            r#""settings":{{"nelements":500,"interpolatortype":"{}"}},"#,
            r#""data_source":{{"kind":"inline","dataframe":{{"#,
            r#""columns":["X","Y","Z","val","vx","vy","vz"],"data":[{}]}}}}{}}}"#
        ),
        name,
        method,
        data.join(","),
        extra
    )
}

/// A foliation with no data and the settings of `curved`. A group can use it as its function.
fn curved_function(name: &str, method: &str) -> String {
    format!(
        r#"{{"kind":"foliation","name":"{name}","settings":{{"nelements":500,"interpolatortype":"{method}"}}}}"#
    )
}

/// The rows of the table of the model with the data of `curved`. All rows are rows of `unit`.
fn curved_rows(unit: &str) -> Vec<String> {
    let mut rows = Vec::new();
    for x in [100.0_f64, 300.0, 500.0, 700.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                let value = z + (x - 500.0).powi(2) / 2000.0 + y / 5.0 - 100.0;
                let dx = (x - 500.0) / 1000.0;
                rows.push(format!(
                    r#"["{unit}","value",{x},{y},{z},{value},null,null,null,null]"#
                ));
                rows.push(format!(
                    r#"["{unit}","orientation",{x},{y},{z},null,{dx},0.2,1,null]"#
                ));
            }
        }
    }
    rows
}

/// The recipe text with a history. `rows` are the JSON texts of the rows of the table of the
/// model. `events` are the JSON texts of the events, oldest first.
fn with_history(features: &[String], events: &[String], rows: &[String]) -> String {
    let columns = r#""columns":["unit","kind","X","Y","Z","val","vx","vy","vz","thickness"]"#;
    let history = format!(r#""history":[{}]"#, events.join(","));
    let mut text = recipe_text_raw(features).replacen(r#""history":[]"#, &history, 1);
    // The new table goes before this key.
    text = text.replacen(r#""model":{"#, r#""model":{"frame_model":"scalar","#, 1);
    let table = format!(
        r#""model":{{"data_source":{{"kind":"inline","dataframe":{{{columns},"data":[{}]}}}},"#,
        rows.join(",")
    );
    if !rows.is_empty() {
        text = text.replacen(r#""model":{"#, &table, 1);
    }
    text
}

/// The event of the fault "f".
const FAULT_EVENT: &str = r#"{"kind":"fault","feature":"f"}"#;

/// A recipe with a group of 2 units with the function "a" (the `curved_function` of the
/// features). The limit between the units is 500: the thickness of "lower" is 500. The fault
/// event is in the history when `fault` is true.
///
/// Spec 020: the column and the mapping are gone. The data of "a" is in the table of the model.
fn with_units_and_fault(features: &[String], fault: bool) -> String {
    // The fault event is first: a fault acts on the groups before it, so it acts on no group.
    let mut events = Vec::new();
    if fault {
        events.push(FAULT_EVENT.to_string());
    }
    events.push(r#"{"kind":"unit","name":"lower","id":1,"group":{"feature":"a"}}"#.to_string());
    events.push(r#"{"kind":"unit","name":"upper","id":2}"#.to_string());
    let mut rows = curved_rows("lower");
    rows.push(THICKNESS_ROW.to_string());
    with_history(features, &events, &rows)
}

/// The recipe text of `with_units_and_fault` with no fault event.
fn with_units(features: &[String]) -> String {
    with_units_and_fault(features, false)
}

/// The row of the thickness of "lower" in the table of `with_units`.
const THICKNESS_ROW: &str = r#"["lower","thickness",null,null,null,null,null,null,null,500]"#;

/// The index of `THICKNESS_ROW` in the table of `with_units`.
const THICKNESS_INDEX: usize = 90;

/// Make an engine with the real methods and no job source.
fn real_engine(text: &str) -> Model {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(text, true, None, Arc::new(StandardFactory), opts).expect("engine")
}

/// 125 points in the box, as 3n values. No point is on a face of the box.
fn sample_points() -> Vec<f64> {
    let axis = [50.0, 270.0, 430.0, 630.0, 950.0];
    let mut points = Vec::new();
    for x in axis {
        for y in axis {
            for z in axis {
                points.extend([x, y, z]);
            }
        }
    }
    points
}

/// Load the bytes of the fields of a built model with no file and no solve. Return the model.
fn loaded_from_bytes(built: &Model) -> Model {
    let text = built.recipe_json().expect("recipe text");
    let bytes = built.fields_bytes().expect("bytes");
    let options = LoadOptions::default();
    let mut loaded = Model::from_recipe_and_fields(&text, &bytes, Arc::new(PanicFactory), options)
        .expect("load");
    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());
    assert!(loaded.update().expect("update").built.is_empty());
    loaded
}

/// SC-005: build, save with the fields, load with no solve and compare.
fn check_save_and_load(method: &str) {
    let dir = folder(method);
    let path = dir.join("m.json");
    // A small P2 mesh keeps the test fast.
    let mut feature = curved_function("a", method);
    if method == "P2" {
        feature = feature.replacen(r#""nelements":500"#, r#""nelements":100"#, 1);
    }
    let mut built = real_engine(&with_units(&[feature]));
    built.update().expect("update");
    let points = sample_points();
    let values = built.evaluate_feature("a", &points).expect("values");
    assert!(values.iter().all(|v| v.is_finite()));
    let ids = built.evaluate_ids(&points).expect("ids");
    assert!(ids.contains(&1) && ids.contains(&2), "2 units: {ids:?}");
    built.save_with_fields(&path).expect("save");
    assert!(dir.join("m.fields.npz").exists());

    let mut loaded = Model::from_recipe_file(&path, Arc::new(PanicFactory), LoadOptions::default())
        .expect("load");
    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());
    assert!(loaded.update().expect("update").built.is_empty());
    let groups = &loaded.snapshot().groups;
    assert_eq!(groups.len(), 1);
    assert!(groups[0].feature.is_some());
    // Spec 020: a group has `ids` and `boundaries`. The units are from the bottom, and the
    // boundaries of the units are 0, 500 and the open top.
    assert_eq!(groups[0].ids, [1, 2]);
    assert_eq!(groups[0].boundaries[..2], [0.0, 500.0]);
    assert!(groups[0].boundaries[2].is_nan());
    assert_eq!(
        loaded.snapshot().groups[0].ids,
        built.snapshot().groups[0].ids
    );
    assert_eq!(loaded.evaluate_ids(&points).expect("ids"), ids);
    let found = loaded.evaluate_feature("a", &points).expect("values");
    assert_eq!(found.len(), values.len());
    // The largest side of the box is 1000.
    for (i, (f, v)) in found.iter().zip(&values).enumerate() {
        assert!((f - v).abs() <= 1e-8 * 1000.0, "point {i}: {f} {v}");
    }
    let from_bytes = loaded_from_bytes(&built);
    assert_eq!(from_bytes.evaluate_ids(&points).expect("ids"), ids);
    assert_eq!(
        from_bytes.evaluate_feature("a", &points).expect("values"),
        found
    );
    std::fs::remove_dir_all(&dir).expect("remove");
}

#[test]
fn save_and_load_of_an_fdi_model_needs_no_solve() {
    check_save_and_load("FDI");
}

#[test]
fn save_and_load_of_a_pli_model_needs_no_solve() {
    check_save_and_load("PLI");
}

#[test]
fn save_and_load_of_a_p2_model_needs_no_solve() {
    check_save_and_load("P2");
}

#[test]
fn the_bytes_have_the_edits_and_do_not_load_with_another_recipe() {
    let text = with_units(&[curved_function("a", "FDI")]);
    let mut built = real_engine(&text);
    built.update().expect("update");
    let load = |text: &str, bytes: &[u8]| {
        let options = LoadOptions::default();
        Model::from_recipe_and_fields(text, bytes, Arc::new(PanicFactory), options)
    };
    // The first text also has the fields of the model with no edits.
    let first = built.fields_bytes().expect("bytes");
    assert!(load(&text, &first).expect("load").stale().is_empty());

    let edit = Edit::Setting {
        feature: "a".to_string(),
        block: SettingsBlock::Main,
        key: "nelements".to_string(),
        value: Some(json!(300)),
    };
    built.edit(edit).expect("edit");
    assert!(matches!(
        built.fields_bytes(),
        Err(ModelError::PendingEdits)
    ));
    built.update().expect("update");
    loaded_from_bytes(&built);
    let second = built.fields_bytes().expect("bytes");
    for bytes in [&second[..], &second[..second.len() / 2]] {
        assert!(matches!(load(&text, bytes), Err(ModelError::Recipe { .. })));
    }
}

/// The rows of a group of the units "lower" and "upper" in interfaces mode: the base of
/// "lower" at z = 300, its top at z = 500 and orientations. The units have no thickness.
fn interface_rows() -> Vec<String> {
    let mut rows = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for (kind, z) in [("base", 300.0), ("top", 500.0)] {
                rows.push(format!(
                    r#"["lower","{kind}",{x},{y},{z},null,null,null,null,null]"#
                ));
            }
            for z in [200.0, 500.0, 800.0] {
                rows.push(format!(
                    r#"["lower","orientation",{x},{y},{z},null,0,0,1,null]"#
                ));
            }
        }
    }
    rows
}

/// Spec 020: a group in interfaces mode has boundary values that come from its field. A save
/// with the fields and a load give the same boundary values and the same ids, with no solve.
#[test]
fn save_and_load_of_an_interfaces_group_keeps_the_boundaries_and_the_ids() {
    let dir = folder("interfaces");
    let path = dir.join("m.json");
    let events = [
        r#"{"kind":"unit","name":"lower","id":1,"group":{"feature":"a"}}"#.to_string(),
        r#"{"kind":"unit","name":"upper","id":2}"#.to_string(),
    ];
    let text = with_history(&[curved_function("a", "FDI")], &events, &interface_rows());
    let mut built = real_engine(&text);
    built.update().expect("update");
    let group = &built.snapshot().groups[0];
    assert_eq!(group.ids, [1, 2]);
    // The boundaries 0 and 1 have a value. The top boundary has no contact.
    assert!(group.boundaries[0].is_finite() && group.boundaries[1].is_finite());
    assert!(group.boundaries[2].is_nan());
    assert!(group.boundaries[0] < group.boundaries[1]);
    let points = sample_points();
    let ids = built.evaluate_ids(&points).expect("ids");
    assert!(ids.contains(&1) && ids.contains(&2), "2 units: {ids:?}");
    built.save_with_fields(&path).expect("save");

    let mut loaded = Model::from_recipe_file(&path, Arc::new(PanicFactory), LoadOptions::default())
        .expect("load");
    assert!(loaded.update().expect("update").built.is_empty());
    let found = &loaded.snapshot().groups[0];
    assert_eq!(found.ids, group.ids);
    assert_eq!(found.boundaries.len(), group.boundaries.len());
    for (f, b) in found.boundaries.iter().zip(&group.boundaries) {
        assert!(
            f == b || (f.is_nan() && b.is_nan()) || (f - b).abs() <= 1e-8 * 1000.0,
            "{:?} and {:?}",
            found.boundaries,
            group.boundaries
        );
    }
    assert_eq!(
        loaded
            .boundary_values("lower")
            .expect("boundary values")
            .len(),
        group.boundaries.len()
    );
    assert_eq!(loaded.evaluate_ids(&points).expect("ids"), ids);
    std::fs::remove_dir_all(&dir).expect("remove");
}

/// Return the nodes of the P2 mesh of feature 0 and points on its shared faces and their
/// edges, as 3n values. The box origin is 0, so local values are world values.
fn p2_mesh_points(engine: &Model) -> Vec<f64> {
    let feature = engine.snapshot().features[0].as_ref().expect("slot 0");
    let SupportField::Tetra(field) = &feature.field else {
        panic!("a mesh field is expected");
    };
    let support = &field.support;
    assert_eq!(support.order(), Order::P2);
    let mut points = support.nodes().as_flattened().to_vec();
    // The face centre, more points in the face and points on one edge of the face.
    let weights = [
        [1.0 / 3.0, 1.0 / 3.0],
        [0.1, 0.2],
        [0.13, 0.71],
        [0.45, 0.45],
        [0.31, 0.37],
        [0.1, 0.0],
        [0.3, 0.0],
        [0.7, 0.0],
    ];
    for face in &support.faces().nodes {
        let v = face.map(|n| support.nodes()[n as usize]);
        for [a, b] in weights {
            points.extend((0..3).map(|k| (1.0 - a - b) * v[0][k] + a * v[1][k] + b * v[2][k]));
        }
    }
    points
}

/// The built field and the loaded field do not use the same search. A point on a shared
/// face that has a value before the save has that value after the load.
#[test]
fn a_loaded_p2_field_has_values_on_shared_faces() {
    let dir = folder("p2_faces");
    let path = dir.join("m.json");
    let feature = curved_function("a", "P2").replacen(r#""nelements":500"#, r#""nelements":20"#, 1);
    let mut built = real_engine(&with_units(&[feature]));
    built.update().expect("update");
    let points = p2_mesh_points(&built);
    let values = built.evaluate_feature("a", &points).expect("values");
    built.save_with_fields(&path).expect("save");

    let loaded = Model::from_recipe_file(&path, Arc::new(PanicFactory), LoadOptions::default())
        .expect("load");
    let found = loaded.evaluate_feature("a", &points).expect("values");
    // The largest side of the box is 1000.
    let lost: Vec<usize> = (0..values.len())
        .filter(|&i| values[i].is_finite())
        .filter(|&i| !found[i].is_finite() || (found[i] - values[i]).abs() > 1e-8 * 1000.0)
        .collect();
    assert!(
        lost.is_empty(),
        "{} of {} mesh points differ, first {:?}",
        lost.len(),
        values.len(),
        lost.first()
    );
    std::fs::remove_dir_all(&dir).expect("remove");
}

/// Return the name and the bytes of each file in `dir`.
fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .expect("read folder")
        .map(|entry| {
            let entry = entry.expect("entry");
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, std::fs::read(entry.path()).expect("read"))
        })
        .collect()
}

/// Check that `save_with_fields` fails and changes no file, and that `save` of the
/// definition succeeds. Return the error.
fn refused(engine: &Model, tag: &str) -> ModelError {
    let dir = folder(tag);
    let path = dir.join("m.json");
    std::fs::write(&path, "old recipe").expect("write");
    std::fs::write(dir.join("m.fields.npz"), "old fields").expect("write");
    let before = snapshot(&dir);
    let error = engine.save_with_fields(&path).expect_err("a refusal");
    assert_eq!(snapshot(&dir), before, "{tag}: {error}");
    engine.save(&path).expect("save of the definition");
    std::fs::remove_dir_all(&dir).expect("remove");
    error
}

#[track_caller]
fn assert_pending(error: ModelError) {
    assert!(matches!(error, ModelError::PendingEdits), "{error}");
    assert!(error.to_string().contains("update first"), "{error}");
}

/// Make an engine that built the one FDI feature "a".
fn built_engine() -> Model {
    let mut engine = real_engine(&with_units(&[curved_function("a", "FDI")]));
    engine.update().expect("update");
    engine
}

#[test]
fn refuse_to_save_a_model_with_a_stale_foliation() {
    // Not built.
    let engine = real_engine(&with_units(&[curved_function("a", "FDI")]));
    assert_pending(refused(&engine, "not_built"));
    // Built, then marked as changed.
    let mut engine = built_engine();
    engine.mark_changed("a").expect("mark");
    assert_pending(refused(&engine, "marked"));
}

#[test]
fn refuse_to_save_a_model_with_pending_edits() {
    let mut engine = built_engine();
    engine
        .edit(Edit::Setting {
            feature: "a".to_string(),
            block: SettingsBlock::Main,
            key: "nelements".to_string(),
            value: Some(json!(800)),
        })
        .expect("edit");
    assert_pending(refused(&engine, "setting"));

    // Spec 020: the column edit is gone. A change of a thickness row of a unit is a pending
    // edit of the data of the group, and it makes the function of the group stale.
    let mut engine = built_engine();
    engine
        .edit(Edit::Data {
            target: DataTarget::Model,
            rows: RowEdit::Set {
                row: THICKNESS_INDEX,
                column: "thickness".to_string(),
                value: loop_model_core::CellValue::Float(600.0),
            },
        })
        .expect("edit");
    assert_eq!(engine.stale(), ["a"]);
    assert_pending(refused(&engine, "thickness"));
}

/// A fault with a link to the fold frame "g". A fold frame cannot be a region source, so the
/// fault is blocked and the engine does not build it. The fold frame has a region, so it is
/// blocked too.
/// Each entry is the smallest fault entry that the recipe reader accepts.
const LINKED_FAULT: &str = r#"{"kind":"fault","name":"f","displacement":50.0,"regions":[{"kind":"positive","feature":"g"}]}"#;
const FRAME_G: &str =
    r#"{"kind":"fold_frame","name":"g","regions":[{"kind":"positive","feature":"a"}]}"#;

#[test]
fn refuse_to_save_a_model_with_a_blocked_foliation() {
    // The fault "f" is blocked because of its link. Thus its foliation is blocked.
    let features = [
        LINKED_FAULT.to_string(),
        FRAME_G.to_string(),
        curved("faulted", "FDI", r#","faults":["f"]"#),
        curved_function("a", "FDI"),
    ];
    let mut engine = real_engine(&with_units_and_fault(&features, true));
    engine.update().expect("update");
    match refused(&engine, "blocked") {
        ModelError::Blocked { features } => {
            assert!(features.iter().any(|f| f == "faulted"), "{features:?}");
            assert!(!features.iter().any(|f| f == "a"), "{features:?}");
        }
        other => panic!("Blocked is expected, found {other}"),
    }
}

#[test]
fn refuse_to_save_a_model_with_an_unsupported_event() {
    // A fault with a link is blocked, so it stays an event that the engine cannot save.
    let features = [
        LINKED_FAULT.to_string(),
        FRAME_G.to_string(),
        curved_function("a", "FDI"),
    ];
    let mut engine = real_engine(&with_units_and_fault(&features, true));
    engine.update().expect("update");
    // The save refuses a blocked fault with `Blocked` (spec 019): the blocked rule comes first.
    match refused(&engine, "event") {
        ModelError::Blocked { features } => {
            let mut features = features;
            features.sort();
            assert_eq!(features, ["f", "g"]);
        }
        other => panic!("Blocked is expected, found {other}"),
    }
}

/// A fault on the plane x = 500 with the data that the solve needs. Its slip is vertical.
fn fault_entry(name: &str) -> String {
    let mut rows = Vec::new();
    for y in [200.0, 500.0, 800.0] {
        for z in [200.0, 500.0, 800.0] {
            rows.push(json!([500.0, y, z, 0.0, null, null, null, 0.0]));
        }
    }
    rows.push(json!([500.0, 500.0, 500.0, null, 1.0, 0.0, 0.0, 0.0]));
    json!({
        "kind": "fault",
        "name": name,
        "displacement": 100.0,
        "settings": {
            "fault_buffer": 0.2,
            "fault_center": [500.0, 500.0, 500.0],
            "fault_dip": 90,
            "fault_normal_vector": [1.0, 0.0, 0.0],
            "fault_slip_vector": [0.0, 0.0, 1.0],
            "intermediate_axis": 2000.0,
            "major_axis": 2000.0,
            "minor_axis": 1000.0,
            "interpolatortype": "FDI",
            "nelements": 1000,
        },
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"],
                "data": rows,
            },
        },
    })
    .to_string()
}

/// The names of the arrays of an npz file, without the ".npy" end.
fn array_names(path: &Path) -> Vec<String> {
    let archive = zip::ZipArchive::new(std::fs::File::open(path).expect("open")).expect("zip");
    archive
        .file_names()
        .filter_map(|n| n.strip_suffix(".npy").map(str::to_string))
        .collect()
}

#[test]
fn fault_fields_file_has_3_members_for_each_fault_also_for_an_unused_fault() {
    // The fault "a" acts on the foliation "foliation". The fault "unused" acts on no foliation.
    let features = [
        fault_entry("a"),
        fault_entry("unused"),
        curved("foliation", "FDI", r#","faults":["a"]"#),
    ];
    let text = common::v3::scalar_frames(&common::with_fault_events(&recipe_text_raw(&features)));
    let mut engine = real_engine(&text);
    engine.update().expect("update");
    let dir = folder("fault_members");
    let path = dir.join("m.json");
    engine.save_with_fields(&path).expect("save");

    let names = array_names(&dir.join("m.fields.npz"));
    for fault in ["a", "unused"] {
        for c in 0..3 {
            let member = format!("{fault}__{c}");
            assert!(names.contains(&member), "{member} is not in {names:?}");
        }
    }
    assert!(names.contains(&"foliation".to_string()), "{names:?}");
    // No other member: the foliation and the 3 members of each fault.
    let fields = names.iter().filter(|n| *n != "__metadata__").count();
    assert_eq!(fields, 7, "{names:?}");

    // The bytes give the faults and the faulted foliation too.
    let loaded = loaded_from_bytes(&engine);
    let points = sample_points();
    let values = |m: &Model| m.evaluate_feature("foliation", &points).expect("values");
    let throws = |m: &Model| m.evaluate_displacement(&points).expect("displacement");
    for (a, b) in [
        (values(&engine), values(&loaded)),
        (throws(&engine), throws(&loaded)),
    ] {
        assert!(
            a.iter()
                .zip(&b)
                .all(|(a, b)| (a - b).abs() <= 1e-8 * 1000.0)
        );
    }
    assert!(throws(&loaded).iter().any(|d| *d != 0.0));
    std::fs::remove_dir_all(&dir).expect("remove");
}
