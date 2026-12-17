//! Test helper: the reader of the mesh fixtures `fixtures/mesh/<name>.json`.
//! `fixtures/make_mesh_fixtures.py` makes the files and describes the keys.

use std::sync::Arc;

use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_common_core::observation::Observation;
use loop_interpolation_core::mesh_method::MeshMethod;
use loop_interpolation_core::mesh_method::method::{SAMPLE_RULE, STEEPNESS_WEIGHT};
use serde_json::Value;

/// The solver settings of a fixture.
pub struct FixtureSettings {
    /// Weight of the regularisation rows.
    pub regularisation: f64,
    /// Weight of the steepness rows (order 2).
    pub steepness_weight: f64,
    /// Name of the sample rule.
    pub sample_rule: String,
    /// Tolerance of the solve.
    pub tol: f64,
    /// Maximum number of iterations.
    pub max_iter: usize,
}

/// One mesh problem and its Python solution. Arrays of points are flat.
pub struct MeshFixture {
    /// Fixture name.
    pub name: String,
    /// Order of the elements.
    pub order: Order,
    /// Node coordinates.
    pub nodes: Vec<[f64; 3]>,
    /// 4 (P1) or 10 (P2) node indices for each element, Python node order.
    pub elements: Vec<u32>,
    /// The data.
    pub observations: Vec<Observation>,
    /// The solver settings.
    pub settings: FixtureSettings,
    /// Evaluation points, 3n values.
    pub eval_points: Vec<f64>,
    /// Expected value at each node.
    pub expected_nodes: Vec<f64>,
    /// Expected value at each evaluation point.
    pub expected_values: Vec<f64>,
    /// Expected gradients, 3n values.
    pub expected_gradients: Vec<f64>,
    /// Expected second derivatives, 6n values (order 2 only).
    /// Component order: xx, xy, xz, yy, yz, zz.
    pub expected_d2: Option<Vec<f64>>,
}

/// Return the number in `v`.
fn number(v: &Value) -> f64 {
    v.as_f64().expect("a number")
}

/// Return the string in `v`.
fn text(v: &Value) -> String {
    v.as_str().expect("a string").to_string()
}

/// Return the items of the array `v`.
fn array(v: &Value) -> &[Value] {
    v.as_array().expect("an array")
}

/// Return the numbers of a flat array.
fn flat(v: &Value) -> Vec<f64> {
    array(v).iter().map(number).collect()
}

/// Return the numbers of a nested array (one inner array for each row), flat.
fn flatten(v: &Value) -> Vec<f64> {
    array(v).iter().flat_map(flat).collect()
}

/// Read one observation.
fn observation(v: &Value) -> Observation {
    let points = flatten(&v["points"]);
    let weights = flat(&v["weights"]);
    match text(&v["kind"]).as_str() {
        "value" => Observation::Value {
            points,
            values: flat(&v["values"]),
            weights,
        },
        "gradient" => Observation::Gradient {
            points,
            vectors: flatten(&v["vectors"]),
            weights,
        },
        "normal" => Observation::Normal {
            points,
            vectors: flatten(&v["vectors"]),
            weights,
        },
        "tangent" => Observation::Tangent {
            points,
            vectors: flatten(&v["vectors"]),
            weights,
            element_weighted: false,
        },
        kind => panic!("unknown observation kind {kind}"),
    }
}

/// Read the fixture `fixtures/mesh/<name>.json`.
pub fn load(name: &str) -> MeshFixture {
    let path = format!("{}/fixtures/mesh/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let v: Value = serde_json::from_str(&file).unwrap_or_else(|e| panic!("{path}: {e}"));
    let s = &v["settings"];
    MeshFixture {
        name: text(&v["name"]),
        order: match v["order"].as_u64() {
            Some(1) => Order::P1,
            Some(2) => Order::P2,
            other => panic!("unknown order {other:?}"),
        },
        nodes: array(&v["nodes"])
            .iter()
            .map(|p| flat(p).try_into().expect("3 coordinates"))
            .collect(),
        elements: array(&v["elements"])
            .iter()
            .flat_map(array)
            .map(|n| u32::try_from(n.as_u64().expect("a node index")).expect("a u32"))
            .collect(),
        observations: array(&v["observations"]).iter().map(observation).collect(),
        settings: FixtureSettings {
            regularisation: number(&s["regularisation"]),
            steepness_weight: number(&s["steepness_weight"]),
            sample_rule: text(&s["sample_rule"]),
            tol: number(&s["tol"]),
            max_iter: s["max_iter"].as_u64().expect("an integer") as usize,
        },
        eval_points: flatten(&v["eval_points"]),
        expected_nodes: flat(&v["expected_nodes"]),
        expected_values: flat(&v["expected_values"]),
        expected_gradients: flatten(&v["expected_gradients"]),
        expected_d2: v.get("expected_d2").map(flatten),
    }
}

impl MeshFixture {
    /// Build the mesh. Some elements have a negative volume.
    pub fn mesh(&self) -> Arc<TetraSupport> {
        let mesh = TetraSupport::new(
            self.order,
            self.nodes.clone(),
            self.elements.clone(),
            None,
            Orientation::Any,
            None,
        );
        Arc::new(mesh.unwrap_or_else(|e| panic!("{}: {e:?}", self.name)))
    }

    /// Build the method with the observations and the settings of the fixture.
    pub fn method(&self) -> MeshMethod {
        let new = match self.order {
            Order::P1 => MeshMethod::new_pli,
            Order::P2 => MeshMethod::new_p2,
        };
        let mut m = new(self.mesh()).unwrap_or_else(|e| panic!("{}: new: {e}", self.name));
        for o in &self.observations {
            m.add_observation(o.clone())
                .unwrap_or_else(|e| panic!("{}: add_observation: {e}", self.name));
        }
        let s = &self.settings;
        let mut settings = vec![
            (
                setting::REGULARISATION,
                SettingValue::Float(s.regularisation),
            ),
            (setting::TOL, SettingValue::Float(s.tol)),
            (setting::MAX_ITER, SettingValue::Int(s.max_iter as i64)),
        ];
        if self.order == Order::P2 {
            settings.push((STEEPNESS_WEIGHT, SettingValue::Float(s.steepness_weight)));
            settings.push((SAMPLE_RULE, SettingValue::Text(s.sample_rule.clone())));
        }
        for (name, value) in settings {
            m.set_setting(name, value)
                .unwrap_or_else(|e| panic!("{}: set_setting {name}: {e}", self.name));
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_reads_a_fixture() {
        // Each test target with `mod common;` compiles this test. Only one target does the
        // work: the allocations would disturb the memory measurements of other targets.
        if env!("CARGO_CRATE_NAME") != "mesh_pli_parity" {
            return;
        }
        let f = load("cube_split_p1");
        assert_eq!(f.nodes.len(), f.expected_nodes.len());
        assert_eq!(f.eval_points.len(), 30000);
        assert_eq!(f.mesh().n_nodes(), f.nodes.len());
    }
}
