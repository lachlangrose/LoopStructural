//! Helpers for the tests of the `Model`: a test method, a test factory, recipe text,
//! a job source with a call log and one engine builder.
//!
//! `TestFactory` and `TestMethod` are a copy of the helper of `test_interpolator.rs`.
//! The factory accepts the method names "fdi" and "test" for a grid support without a frame.

#[allow(dead_code)]
pub mod v3;

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Capabilities, Interpolator, SettingValue};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::SolveReport;
use loop_common_core::support_constraint::SupportConstraint;
use loop_model_core::api::{JobSource, LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::model::ModelSnapshot;
use loop_model_core::model::build::{Data, FeatureShell, Inputs, Job, Pairs, Rows, Table, Target};
use std::sync::{Arc, Mutex};

/// Settings that the method accepts. It ignores their values.
const SETTINGS: [&str; 10] = [
    "regularisation_dxx",
    "regularisation_dyy",
    "regularisation_dzz",
    "regularisation_dxy",
    "regularisation_dxz",
    "regularisation_dyz",
    "border_dx",
    "border_dy",
    "border_dz",
    "ridge_factor",
];

/// Weight of the ridge term on the diagonal of the normal equations.
const RIDGE: f64 = 1e-10;

/// One row of the least-squares problem: sum(coef * x[index]) = rhs.
struct Row {
    index: [usize; 8],
    coef: [f64; 8],
    rhs: f64,
    weight: f64,
}

struct TestMethod {
    grid: StructuredGrid3D,
    caps: Capabilities,
    rows: Vec<Row>,
    x: Vec<f64>,
}

/// The violation that each report of `TestMethod` has.
pub const TEST_MAX_VIOLATION: f64 = 0.25;
/// The peak memory that each report of `TestMethod` has.
pub const TEST_PEAK_BYTES: u64 = 4096;

impl TestMethod {
    fn new(grid: StructuredGrid3D) -> Self {
        Self {
            grid,
            caps: Capabilities {
                method: "test",
                observations: vec![ObservationKind::Value, ObservationKind::Normal],
                support_constraints: vec![],
                settings: SETTINGS.to_vec(),
            },
            rows: vec![],
            x: vec![],
        }
    }

    fn unsupported(&self, kind: String) -> CoreError {
        CoreError::UnsupportedConstraint {
            kind,
            method: "test".into(),
        }
    }
}

fn point(p: &[f64], i: usize) -> [f64; 3] {
    [p[3 * i], p[3 * i + 1], p[3 * i + 2]]
}

/// Solve the dense system `a x = b` with Gauss-Jordan elimination and row pivoting.
fn gauss_jordan(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-300 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        let d = a[c][c];
        for v in a[c].iter_mut() {
            *v /= d;
        }
        b[c] /= d;
        for r in 0..n {
            if r == c {
                continue;
            }
            let f = a[r][c];
            if f == 0.0 {
                continue;
            }
            let pivot_row = a[c].clone();
            for (v, pv) in a[r].iter_mut().zip(&pivot_row) {
                *v -= f * pv;
            }
            b[r] -= f * b[c];
        }
    }
    Some(b)
}

impl Interpolator for TestMethod {
    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    fn add_observation(&mut self, o: Observation) -> Result<(), CoreError> {
        match o {
            Observation::Value {
                points,
                values,
                weights,
            } => {
                for (i, (v, w)) in values.iter().zip(&weights).enumerate() {
                    let (index, coef) = self
                        .grid
                        .trilinear_coeffs(point(&points, i))
                        .ok_or(CoreError::PointOutsideGrid { index: i })?;
                    self.rows.push(Row {
                        index,
                        coef,
                        rhs: *v,
                        weight: *w,
                    });
                }
                Ok(())
            }
            Observation::Normal {
                points,
                vectors,
                weights,
            } => {
                for (i, w) in weights.iter().enumerate() {
                    let (index, g) = self
                        .grid
                        .trilinear_gradient(point(&points, i))
                        .ok_or(CoreError::PointOutsideGrid { index: i })?;
                    for axis in 0..3 {
                        let mut coef = [0.0; 8];
                        for (c, gc) in coef.iter_mut().zip(&g) {
                            *c = gc[axis];
                        }
                        self.rows.push(Row {
                            index,
                            coef,
                            rhs: vectors[3 * i + axis],
                            weight: *w,
                        });
                    }
                }
                Ok(())
            }
            other => Err(self.unsupported(format!("{:?}", other.kind()))),
        }
    }

    fn add_support_constraint(&mut self, c: SupportConstraint) -> Result<(), CoreError> {
        let kind = match c {
            SupportConstraint::FixedValues { .. } => "FixedValues",
            SupportConstraint::GradientOrthogonal { .. } => "GradientOrthogonal",
            SupportConstraint::GradientNorm { .. } => "GradientNorm",
            SupportConstraint::DirectionalRegularisation { .. } => "DirectionalRegularisation",
        };
        Err(self.unsupported(kind.into()))
    }

    fn set_setting(&mut self, name: &str, _value: SettingValue) -> Result<(), CoreError> {
        if SETTINGS.contains(&name) {
            Ok(())
        } else {
            Err(CoreError::UnsupportedSetting {
                setting: name.into(),
                method: "test".into(),
            })
        }
    }

    fn set_start(&mut self, _x0: &[f64]) -> Result<(), CoreError> {
        Ok(())
    }

    fn solve(&mut self) -> Result<SolveReport, CoreError> {
        if self.rows.is_empty() {
            return Err(CoreError::NoConstraints);
        }
        let n = self.grid.n_nodes();
        let mut a = vec![vec![0.0; n]; n];
        let mut b = vec![0.0; n];
        for r in &self.rows {
            for p in 0..8 {
                b[r.index[p]] += r.weight * r.coef[p] * r.rhs;
                for q in 0..8 {
                    a[r.index[p]][r.index[q]] += r.weight * r.coef[p] * r.coef[q];
                }
            }
        }
        for (i, row) in a.iter_mut().enumerate() {
            row[i] += RIDGE;
        }
        let x = gauss_jordan(a, b).ok_or(CoreError::InvalidInput {
            constraint: "normal equations".into(),
            reason: "singular matrix".into(),
        })?;
        let mut res = 0.0;
        for r in &self.rows {
            let f: f64 = (0..8).map(|p| r.coef[p] * x[r.index[p]]).sum();
            res += r.weight * (f - r.rhs).powi(2);
        }
        self.x = x;
        Ok(SolveReport {
            converged: true,
            iterations: 1,
            residual: res.sqrt(),
            max_violation: TEST_MAX_VIOLATION,
            peak_bytes: TEST_PEAK_BYTES,
            warnings: vec![],
            dropped: vec![],
        })
    }

    fn values(&self) -> &[f64] {
        &self.x
    }

    fn evaluate(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        Ok((0..points.len() / 3)
            .map(|i| match self.grid.trilinear_coeffs(point(points, i)) {
                Some((idx, c)) => (0..8).map(|p| c[p] * self.x[idx[p]]).sum(),
                None => f64::NAN,
            })
            .collect())
    }

    fn evaluate_gradient(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        let mut out = Vec::with_capacity(points.len());
        for i in 0..points.len() / 3 {
            match self.grid.trilinear_gradient(point(points, i)) {
                Some((idx, g)) => {
                    let mut s = [0.0; 3];
                    for (gp, &node) in g.iter().zip(&idx) {
                        for (sa, ga) in s.iter_mut().zip(gp) {
                            *sa += ga * self.x[node];
                        }
                    }
                    out.extend(s);
                }
                None => out.extend([f64::NAN; 3]),
            }
        }
        Ok(out)
    }
}

pub struct TestFactory;

impl MethodFactory for TestFactory {
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        let bad = || CoreError::UnsupportedSetting {
            setting: "method".into(),
            method: method.into(),
        };
        if method != "test" && method != "fdi" {
            return Err(bad());
        }
        match support {
            SupportSpec::Grid { grid, frame: None } => Ok(Box::new(TestMethod::new(*grid))),
            _ => Err(bad()),
        }
    }
}

/// One feature of a test recipe: its kind (always "foliation"), its name and the features that cut it.
pub type Spec<'a> = (&'a str, &'a str, &'a [&'a str]);

/// Make the JSON text of a version 3 recipe from feature specs. The box is 1000 long on each axis.
pub fn recipe_text(features: &[Spec]) -> String {
    let entries: Vec<String> = features
        .iter()
        .map(|(kind, name, cut_by)| {
            let cuts: Vec<String> = cut_by
                .iter()
                .map(|c| format!(r#"{{"feature":"{c}","keep":"below","value":0.0}}"#))
                .collect();
            format!(
                r#"{{"kind":"{kind}","name":"{name}","cut_by":[{}]}}"#,
                cuts.join(",")
            )
        })
        .collect();
    recipe_text_raw(&entries)
}

/// Make the JSON text of a version 3 recipe from the JSON text of each feature entry.
pub fn recipe_text_raw(entries: &[String]) -> String {
    format!(
        concat!(
            r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{"#,
            r#""bounding_box":{{"origin":[0,0,0],"maximum":[1000,1000,1000],"nsteps":[5,5,5]}},"#,
            r#""history":[],"features":[{}]}}}}"#
        ),
        entries.join(",")
    )
}

/// Add a fault event at the end of the history for each declared fault that has no event.
/// The event acts on no group. Spec 020 needs an event for each fault; the spec 019 tests
/// declare their faults only. `text` is JSON.
#[allow(dead_code)]
pub fn with_fault_events(text: &str) -> String {
    let mut root: serde_json::Value = serde_json::from_str(text).expect("a JSON recipe");
    let model = &mut root["model"];
    let faults: Vec<String> = model["features"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["kind"] == "fault")
        .filter_map(|f| f["name"].as_str().map(str::to_string))
        .collect();
    let history = model["history"].as_array_mut().expect("a history list");
    for name in faults {
        let known = history
            .iter()
            .any(|e| e["kind"] == "fault" && e["feature"] == name.as_str());
        if !known {
            history.push(serde_json::json!({"kind": "fault", "feature": name, "acts_on": []}));
        }
    }
    root.to_string()
}

/// Three world points inside the box, as 9 values.
pub const PROBE: [f64; 9] = [
    300.0, 400.0, 500.0, 600.0, 450.0, 350.0, 520.0, 700.0, 640.0,
];

/// Make an engine from the text of a recipe. It reads no fields file and uses `threads` threads.
pub fn make_engine(text: &str, threads: usize) -> Model {
    let opts = LoadOptions {
        solved_fields: false,
        threads,
    };
    Model::from_recipe_str(text, true, None, Arc::new(TestFactory), opts).expect("engine")
}

/// A job source for flat layers. The feature at index `i` of the list is the target
/// `Target::Feature(i)` and has the level `100 * (i + 1) + offset`. It gives
/// `UnknownFeature` for a name that is not in the list. It logs each call.
pub struct FlatJobs {
    names: Vec<String>,
    offset: f64,
    calls: Mutex<Vec<String>>,
}

impl FlatJobs {
    pub fn new(names: &[&str], offset: f64) -> Arc<FlatJobs> {
        Arc::new(FlatJobs {
            names: names.iter().map(|n| n.to_string()).collect(),
            offset,
            calls: Mutex::new(vec![]),
        })
    }

    /// The names of the calls so far, in call order.
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("call log").clone()
    }
}

fn rows(n: usize) -> Rows {
    Rows {
        rows: (0..n).collect(),
        weights: vec![1.0; n],
    }
}

impl JobSource for FlatJobs {
    fn job(&self, feature: &str, _model: &ModelSnapshot) -> Result<Job, ModelError> {
        let index = self
            .names
            .iter()
            .position(|n| n == feature)
            .ok_or_else(|| ModelError::UnknownFeature {
                name: feature.to_string(),
            })?;
        self.calls
            .lock()
            .expect("call log")
            .push(feature.to_string());
        let level = 100.0 * (index as f64 + 1.0) + self.offset;
        let mut value = vec![];
        let mut normal = vec![];
        for x in [250.0, 500.0, 750.0] {
            for y in [250.0, 500.0, 750.0] {
                for z in [250.0, 500.0, 750.0] {
                    value.extend([x, y, z, z - level, 1.0]);
                    normal.extend([x, y, z, 0.0, 0.0, 1.0, 1.0]);
                }
            }
        }
        let n = value.len() / 5;
        Ok(Job {
            target: Target::Feature(index),
            name: feature.to_string(),
            grid: StructuredGrid3D::new([0.0; 3], [5; 3], [250.0; 3]),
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
                value: rows(n),
                gradient: Rows::default(),
                normal: rows(n),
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
            mesh: None,
            data_restored: false,
            distance: None,
        })
    }
}
