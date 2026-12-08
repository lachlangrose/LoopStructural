#![cfg(feature = "recipe")]
//! Tests of the solved fields of spec 017.
//!
//! The `probe_` tests check the assumptions of the save and of the update with the public
//! API of the crate.

pub mod common;

use common::{FlatJobs, PROBE, recipe_text};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{NO_NEIGHBOUR, Order, Orientation, TetraSupport};
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{Engine, JobSource, LoadOptions};
use loop_model_core::data::{RawColumn, RawTable};
use loop_model_core::edit::Edit;
use loop_model_core::error::ModelError;
use loop_model_core::mesh::field::{FieldEval, SupportField, TetraField};
use loop_model_core::mesh::search::Search;
use loop_model_core::model::Model;
use loop_model_core::model::build::{
    Data, FeatureShell, Inputs, Job, MeshJob, MeshWeights, Pairs, Rows, Table, Target,
};
use loop_model_core::model::mesh_extra::{MeshExtra, RecipeFaces};
use loop_model_core::recipe;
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
    let field = TetraField {
        support: support.clone(),
        search: Arc::new(search),
        values: support.nodes().iter().map(|&p| quadratic(p)).collect(),
    };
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
    fn job(&self, feature: &str, _model: &Model) -> Result<Job, ModelError> {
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
        })
    }
}

/// Make an engine with the real methods and no fields file.
fn engine(features: &[common::Spec]) -> Engine {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Engine::from_recipe_str(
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
    let feature = engine.model().features[0].as_ref().expect("slot 0");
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
fn engine_with_two_new_features() -> Engine {
    let mut engine = engine(&[("foliation", "a", &[])]);
    engine.set_job_source(FlatJobs::new(&["a"], 0.0));
    // The test method of `FlatJobs` is the real "fdi" method here.
    engine.update().expect("first update");

    for name in ["b", "c"] {
        let text = recipe_text(&[("foliation", name, &[])]);
        let parsed = recipe::parse(&text, true).expect("recipe");
        let entry = parsed.model.features.into_iter().flatten().next();
        engine
            .edit(Edit::AddFeature {
                entry: Box::new(entry.expect("entry")),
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
    assert_eq!(gap.model().features.len(), 1);

    let mut engine = engine_with_two_new_features();
    let old = engine.model().features[0].clone().expect("slot 0");
    let values = engine.evaluate_feature("a", &PROBE).expect("a");

    // The next free indices (1 and 2) are accepted. Index 2 is larger than the 1 old slot.
    engine.set_job_source(FlatJobs::new(&["a", "b", "c"], 0.0));
    let report = engine.update().expect("second update");
    assert_eq!(report.built, ["b", "c"]);
    assert_eq!(engine.model().features.len(), 3);
    let kept = engine.model().features[0].as_ref().expect("slot 0");
    assert!(Arc::ptr_eq(&old, kept), "the old slot did not change");
    assert_eq!(engine.evaluate_feature("a", &PROBE).expect("a"), values);
    engine.evaluate_feature("c", &PROBE).expect("c");
}
