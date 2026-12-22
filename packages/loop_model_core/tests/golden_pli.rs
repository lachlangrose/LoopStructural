//! A golden build case runs with the FDI method and with the PLI method (SC-007 of spec 015).
//!
//! Case id: `an_flat_layers` (spec 008, analytic, one stratigraphic feature, value and normal data).
//!
//! The two runs use one build of the model crate. The only difference is the recipe key
//! `interpolatortype`: `FDI` on the grid of the box, `PLI` on a P1 mesh of the same grid.
//! The `Model` does not make jobs from a recipe, so the job source of this test reads the
//! key and makes a grid job or a mesh job.
//!
//! The factory of the two runs is `StandardFactory`. A wrapper records each request. The PLI
//! run MUST ask the factory for "pli" on a tetrahedral support (FR-009, D9): this shows that
//! the model uses the `Interpolator` and does not build the mesh rows itself.
//!
//! `Model::evaluate_ids` cannot be used: an engine from a recipe has no stratigraphic group,
//! so all ids are -1. The test makes the unit ids from the field values and the unit limits of
//! the stratigraphic column of the case.

#![cfg(feature = "recipe")]

pub mod common;

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::Interpolator;
use loop_common_core::mesh::{Order, TetraSupport};
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{JobSource, LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::mesh::search::Search;
use loop_model_core::model::ModelSnapshot;
use loop_model_core::model::build::{
    Data, FeatureShell, Inputs, Job, MeshJob, MeshWeights, Pairs, Rows, Table, Target,
};
use loop_model_core::model::mesh_extra::{MeshExtra, RecipeFaces};
use loop_model_core::recipe::{Feature, InterpolatorType};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const FEATURE: &str = "strati";
const BOX_MAX: [f64; 3] = [1000.0, 1000.0, 500.0];
/// The `nsteps` of the bounding box of the case (nodes on each axis).
const NSTEPS: [usize; 3] = [28, 28, 14];
/// The unit limits of the stratigraphic column of the case.
const LEVELS: [f64; 4] = [100.0, 200.0, 300.0, 400.0];
const N_POINTS: usize = 10_000;

/// `StandardFactory` with a log of the requests: the method name and "grid" or "tetra".
#[derive(Default)]
struct Recording {
    requests: Mutex<Vec<(String, &'static str)>>,
}

impl MethodFactory for Recording {
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        let kind = match support {
            SupportSpec::Grid { .. } => "grid",
            SupportSpec::Tetra(_) | SupportSpec::TetraWith { .. } => "tetra",
        };
        self.requests
            .lock()
            .expect("request log")
            .push((method.to_string(), kind));
        StandardFactory.create(method, support)
    }
}

fn case_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/model_golden/cases/an_flat_layers")
}

/// Read the value rows (x y z v w) and the normal rows (x y z nx ny nz w) of the case.
fn data_tables() -> (Vec<f64>, Vec<f64>) {
    let text = std::fs::read_to_string(case_dir().join("data.csv")).expect("data.csv");
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().expect("header").split(',').collect();
    let column = |name: &str| header.iter().position(|h| *h == name).expect("column");
    let [x, y, z, val, nx, ny, nz] = ["X", "Y", "Z", "val", "nx", "ny", "nz"].map(column);
    let (mut value, mut normal) = (Vec::new(), Vec::new());
    for line in lines {
        let cells: Vec<&str> = line.split(',').collect();
        let number = |c: usize| cells[c].parse::<f64>().expect("number");
        if !cells[val].is_empty() {
            value.extend([x, y, z, val].map(number));
            value.push(1.0);
        }
        if !cells[nx].is_empty() {
            normal.extend([x, y, z, nx, ny, nz].map(number));
            normal.push(1.0);
        }
    }
    (value, normal)
}

/// All rows of a table with `n` rows, each with weight 1.
fn all_rows(n: usize) -> Rows {
    Rows {
        rows: (0..n).collect(),
        weights: vec![1.0; n],
    }
}

/// Make the one job of the case: a grid job for `FDI`, a P1 mesh job for `PLI`.
struct CaseJobs {
    interpolator: InterpolatorType,
}

impl JobSource for CaseJobs {
    fn job(&self, feature: &str, _model: &ModelSnapshot) -> Result<Job, ModelError> {
        let step = std::array::from_fn(|a| BOX_MAX[a] / (NSTEPS[a] - 1) as f64);
        let grid = StructuredGrid3D::new([0.0; 3], NSTEPS, step);
        let mesh = match self.interpolator {
            InterpolatorType::FDI => None,
            InterpolatorType::PLI => {
                let support = TetraSupport::from_grid(&grid, Order::P1, None).expect("P1 mesh");
                let f = support.faces();
                // The recipe data of the mesh: the Python search of the cells and the faces.
                let extra = MeshExtra {
                    search: Arc::new(Search::Cells {
                        origin: grid.origin,
                        nsteps_cells: NSTEPS.map(|n| n - 1),
                        step_vector: grid.step_vector,
                    }),
                    faces: Some(RecipeFaces {
                        pairs: f.pairs.clone(),
                        nodes: f.nodes.clone(),
                        normals: f.normals.clone(),
                        quadrature: None,
                    }),
                };
                Some(MeshJob {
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
                })
            }
            other => panic!("the case has no job for {other:?}"),
        };
        let (value, normal) = data_tables();
        let (n_value, n_normal) = (value.len() / 5, normal.len() / 7);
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
                value: all_rows(n_value),
                gradient: Rows::default(),
                normal: all_rows(n_normal),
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
            mesh,
            data_restored: false,
            intrusion: None,
        })
    }
}

/// Random world points in the box (a fixed linear congruential generator).
fn random_points() -> Vec<f64> {
    let mut state: u64 = 1;
    (0..3 * N_POINTS)
        .map(|i| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1_u64 << 53) as f64 * BOX_MAX[i % 3]
        })
        .collect()
}

/// Build the case from the recipe file and return the unit id at each point.
fn unit_ids(recipe: &Path, factory: Arc<Recording>, points: &[f64]) -> Vec<usize> {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut engine = Model::from_recipe_file(recipe, factory, opts).expect("engine");
    let interpolator = engine
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find_map(|f| match f {
            Feature::Foliation(e) if e.name == FEATURE => {
                e.settings.as_ref().and_then(|s| s.interpolatortype)
            }
            _ => None,
        })
        .expect("interpolatortype");
    engine.set_job_source(Arc::new(CaseJobs { interpolator }));
    let report = engine.update().expect("build");
    assert_eq!(report.built, [FEATURE]);
    assert!(
        report.reports.iter().all(|r| r.converged),
        "{interpolator:?}: the solver did not converge"
    );
    let values = engine.evaluate_feature(FEATURE, points).expect("values");
    assert_eq!(values.len(), N_POINTS);
    assert!(
        values.iter().all(|v| v.is_finite()),
        "{interpolator:?}: a value is not finite"
    );
    values
        .iter()
        .map(|&v| LEVELS.iter().filter(|&&level| v > level).count())
        .collect()
}

#[test]
fn golden_case_builds_with_fdi_and_with_pli() {
    // The case recipe has version 2 text. The test uses the version 3 recipe of the converter.
    let fdi_recipe = common::v3::v3_recipe(&case_dir().join("recipe.yaml"));
    let text = std::fs::read_to_string(&fdi_recipe).expect("version 3 recipe");
    assert!(text.contains("interpolatortype: FDI"));
    let pli_folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("golden_pli");
    std::fs::create_dir_all(&pli_folder).expect("PLI folder");
    let pli_recipe = pli_folder.join("recipe.yaml");
    std::fs::write(
        &pli_recipe,
        text.replace("interpolatortype: FDI", "interpolatortype: PLI"),
    )
    .expect("PLI recipe");
    // The recipe can refer to files in the folder of the converted recipe.
    for entry in std::fs::read_dir(fdi_recipe.parent().expect("folder")).expect("folder") {
        let path = entry.expect("entry").path();
        if path != fdi_recipe {
            std::fs::copy(&path, pli_folder.join(path.file_name().expect("name"))).expect("copy");
        }
    }

    let points = random_points();
    let fdi_factory = Arc::new(Recording::default());
    let fdi = unit_ids(&fdi_recipe, fdi_factory.clone(), &points);
    let pli_factory = Arc::new(Recording::default());
    let pli = unit_ids(&pli_recipe, pli_factory.clone(), &points);

    // All 5 units are present: the agreement below is not trivial.
    for id in 0..=LEVELS.len() {
        assert!(fdi.contains(&id), "no point has the unit id {id}");
    }
    let same = fdi.iter().zip(&pli).filter(|(a, b)| a == b).count();
    println!("unit ids agree on {same} of {N_POINTS} points");
    assert!(
        same * 10 >= N_POINTS * 9,
        "unit ids agree on {same} of {N_POINTS} points only"
    );

    let requests = |f: &Recording| f.requests.lock().expect("request log").clone();
    assert_eq!(requests(&fdi_factory), [("fdi".to_string(), "grid")]);
    assert_eq!(
        requests(&pli_factory),
        [("pli".to_string(), "tetra")],
        "the PLI run did not use the method of the factory"
    );
}
