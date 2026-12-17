//! The row weights of the mesh methods agree with Python for each row kind (spec 029, SC-005).
//!
//! `fixtures/make_mesh_fixtures.py` makes `fixtures/mesh/row_weights_box_delaunay_p{1,2}.json`.
//! Each file has the weight of each row of a Python interpolator that is set up and not
//! solved, with a key for each row: the 2 elements of a face row, `[e, e]` for an element row
//! (orthogonal, steepness) and `[i, i]` for the row of data point `i`.
//!
//! Block names: the Rust blocks `value`, `gradient`, `norm`, `edge jump`,
//! `shared element jump cp{i}` and `gradsteepness_{i}` have the same name in the fixture. The
//! Rust blocks of `Observation::Tangent` are all named `tangent`: the first is the tangent
//! data (fixture block `tangent`), the second is the orthogonal entry (fixture block
//! `orthogonal`).

use std::collections::HashMap;
use std::sync::Arc;

use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_common_core::observation::Observation;
use loop_common_core::support_constraint::SupportConstraint;
use loop_interpolation_core::mesh_method::MeshMethod;
use loop_interpolation_core::mesh_method::method::{SAMPLE_RULE, STEEPNESS_WEIGHT};
use serde_json::Value;

/// The fixture and the Rust method made from it.
struct Case {
    json: Value,
    mesh: Arc<TetraSupport>,
    /// Value, gradient, normal and tangent data, in the order of the fixture.
    data: Vec<Observation>,
    /// The orthogonal entry.
    orthogonal: Observation,
    order: Order,
}

fn array(v: &Value) -> &[Value] {
    v.as_array().expect("an array")
}

fn flat(v: &Value) -> Vec<f64> {
    array(v)
        .iter()
        .map(|x| x.as_f64().expect("a number"))
        .collect()
}

fn flatten(v: &Value) -> Vec<f64> {
    array(v).iter().flat_map(flat).collect()
}

/// Read one data item. `element_weighted` is only for the orthogonal entry.
fn observation(v: &Value) -> Observation {
    let points = flatten(&v["points"]);
    let weights = flat(&v["weights"]);
    match v["kind"].as_str().expect("a kind") {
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

impl Case {
    fn load(order: u8) -> Case {
        let path = format!(
            "{}/fixtures/mesh/row_weights_box_delaunay_p{order}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let file = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let json: Value = serde_json::from_str(&file).unwrap_or_else(|e| panic!("{path}: {e}"));
        let order = if order == 1 { Order::P1 } else { Order::P2 };
        let nodes = array(&json["nodes"])
            .iter()
            .map(|p| flat(p).try_into().expect("3 coordinates"))
            .collect();
        let elements = array(&json["elements"])
            .iter()
            .flat_map(array)
            .map(|n| u32::try_from(n.as_u64().expect("a node index")).expect("a u32"))
            .collect();
        let mesh = TetraSupport::new(order, nodes, elements, None, Orientation::Any, None)
            .expect("a mesh");
        let o = &json["orthogonal"];
        let n = array(&o["points"]).len();
        let orthogonal = Observation::Tangent {
            points: flatten(&o["points"]),
            vectors: flatten(&o["vectors"]),
            weights: vec![o["weight"].as_f64().expect("a weight"); n],
            element_weighted: true,
        };
        let data = array(&json["observations"])
            .iter()
            .map(observation)
            .collect();
        Case {
            json,
            mesh: Arc::new(mesh),
            data,
            orthogonal,
            order,
        }
    }

    /// The row weights of the Rust method: the data, then the orthogonal entry.
    fn rust_weights(&self) -> Vec<(String, Vec<f64>)> {
        let new = match self.order {
            Order::P1 => MeshMethod::new_pli,
            Order::P2 => MeshMethod::new_p2,
        };
        let mut m = new(self.mesh.clone()).expect("a method");
        for o in self.data.iter().chain([&self.orthogonal]) {
            m.add_observation(o.clone()).expect("an observation");
        }
        let s = &self.json["settings"];
        let mut settings = vec![(
            setting::REGULARISATION,
            SettingValue::Float(s["regularisation"].as_f64().expect("a number")),
        )];
        if self.order == Order::P2 {
            settings.push((
                STEEPNESS_WEIGHT,
                SettingValue::Float(s["steepness_weight"].as_f64().expect("a number")),
            ));
            settings.push((
                SAMPLE_RULE,
                SettingValue::Text(s["sample_rule"].as_str().expect("a name").to_string()),
            ));
        }
        for (name, value) in settings {
            m.set_setting(name, value).expect("a setting");
        }
        m.row_weights().expect("the rows")
    }

    /// The Python weight of each key of the block `name`, and the number of rows.
    fn python_block(&self, name: &str) -> (HashMap<[u64; 2], f64>, usize) {
        let b = &self.json["blocks"][name];
        let keys: Vec<[u64; 2]> = array(&b["keys"])
            .iter()
            .map(|k| {
                let k = array(k);
                [k[0].as_u64().expect("a key"), k[1].as_u64().expect("a key")]
            })
            .collect();
        let weights = flat(&b["weights"]);
        assert_eq!(keys.len(), weights.len(), "{name}: keys and weights");
        let mut map = HashMap::new();
        for (k, w) in keys.iter().zip(&weights) {
            map.entry(*k).or_insert(*w);
        }
        (map, weights.len())
    }

    /// The key of each row of a Rust block, in row order.
    fn rust_keys(
        &self,
        name: &str,
        tangent_blocks: &mut usize,
        rows: usize,
    ) -> (String, Vec<[u64; 2]>) {
        let point = |i: usize| [i as u64, i as u64];
        match name {
            "value" => (name.into(), (0..rows).map(point).collect()),
            "gradient" => (
                name.into(),
                (0..rows).map(|r| point(r % (rows / 2))).collect(),
            ),
            "norm" => (name.into(), (0..rows).map(|r| point(r / 3)).collect()),
            "tangent" => {
                *tangent_blocks += 1;
                if *tangent_blocks == 1 {
                    (name.into(), (0..rows).map(point).collect())
                } else {
                    ("orthogonal".into(), self.orthogonal_keys())
                }
            }
            "edge jump" => (name.into(), self.face_keys()),
            n if n.starts_with("shared element jump cp") => (n.into(), self.face_keys()),
            n if n.starts_with("gradsteepness_") => (n.into(), self.inner_keys()),
            other => panic!("unknown block {other}"),
        }
    }

    /// The 2 elements of each shared face, sorted, in the order of the Rust faces.
    fn face_keys(&self) -> Vec<[u64; 2]> {
        self.mesh
            .faces()
            .pairs
            .iter()
            .map(|p| [p[0].min(p[1]) as u64, p[0].max(p[1]) as u64])
            .collect()
    }

    /// The elements with 4 neighbours, as `[e, e]`.
    fn inner_keys(&self) -> Vec<[u64; 2]> {
        let mut count = vec![0usize; self.mesh.n_elements()];
        for p in &self.mesh.faces().pairs {
            count[p[0] as usize] += 1;
            count[p[1] as usize] += 1;
        }
        (0..count.len())
            .filter(|&e| count[e] == 4)
            .map(|e| [e as u64, e as u64])
            .collect()
    }

    /// The element of each orthogonal point, as `[e, e]`.
    fn orthogonal_keys(&self) -> Vec<[u64; 2]> {
        let Observation::Tangent { points, .. } = &self.orthogonal else {
            unreachable!()
        };
        points
            .chunks(3)
            .map(|p| {
                let e = self
                    .mesh
                    .locate([p[0], p[1], p[2]])
                    .expect("inside")
                    .element;
                [e as u64, e as u64]
            })
            .collect()
    }
}

/// Return the rows of `case` where Rust and Python differ, as text.
fn differences(case: &Case) -> Vec<String> {
    let mut out = Vec::new();
    let mut tangent_blocks = 0;
    for (name, weights) in case.rust_weights() {
        let (fixture, keys) = case.rust_keys(&name, &mut tangent_blocks, weights.len());
        let (python, n_python) = case.python_block(&fixture);
        if weights.len() != n_python || keys.len() != n_python {
            out.push(format!(
                "{fixture}: {} Rust rows, {n_python} Python rows",
                weights.len()
            ));
            continue;
        }
        let bad: Vec<(f64, f64)> = keys
            .iter()
            .zip(&weights)
            .map(|(k, &a)| (a, python[k]))
            .filter(|&(a, b)| (a - b).abs() > 1e-12 * b.abs())
            .collect();
        if let Some(&(a, b)) = bad.first() {
            out.push(format!(
                "{fixture}: {} of {n_python} rows differ, first Rust {a:e}, Python {b:e}",
                bad.len()
            ));
        }
    }
    out
}

fn check(order: u8) {
    let case = Case::load(order);
    let bad = differences(&case);
    assert!(bad.is_empty(), "P{order} row weights:\n{}", bad.join("\n"));
}

#[test]
fn p1_row_weights_agree_with_python() {
    check(1);
}

#[test]
fn p2_row_weights_agree_with_python() {
    check(2);
}

/// The weight of each row of a point data kind is the data weight, with no factor (FR-002).
fn point_data_weights(order: u8, kinds: &[&str]) {
    let case = Case::load(order);
    let mut tangent_blocks = 0;
    for (name, weights) in case.rust_weights() {
        if !kinds.contains(&name.as_str()) {
            continue;
        }
        tangent_blocks += usize::from(name == "tangent");
        if name == "tangent" && tangent_blocks > 1 {
            continue; // the orthogonal entry
        }
        let item = array(&case.json["observations"])
            .iter()
            .find(|o| {
                let kind = o["kind"].as_str().expect("a kind");
                kind == name || (kind == "normal" && name == "norm")
            })
            .expect("data of the kind");
        let data = flat(&item["weights"]);
        let per_point = weights.len() / data.len();
        for (r, &w) in weights.iter().enumerate() {
            let expected = data[if name == "gradient" {
                r % data.len()
            } else {
                r / per_point
            }];
            assert!(
                (w - expected).abs() <= 1e-12 * expected.abs(),
                "P{order} {name} row {r}: weight {w:e}, data weight {expected:e}"
            );
        }
    }
}

#[test]
fn p1_value_gradient_and_normal_rows_have_the_data_weight() {
    point_data_weights(1, &["value", "gradient", "norm"]);
}

#[test]
fn p2_point_data_rows_have_the_data_weight() {
    point_data_weights(2, &["value", "gradient", "norm", "tangent"]);
}

#[test]
fn p1_tangent_data_rows_have_the_weight_w_in_both_engines() {
    let case = Case::load(1);
    let python = flat(&case.json["blocks"]["tangent"]["weights"]);
    let data = flat(
        &array(&case.json["observations"])
            .iter()
            .find(|o| o["kind"] == "tangent")
            .expect("tangent data")["weights"],
    );
    // Python: the weight is the data weight, no element size.
    for (i, (&p, &w)) in python.iter().zip(&data).enumerate() {
        assert!(
            (p - w).abs() <= 1e-12 * w,
            "Python tangent row {i}: {p:e}, data weight {w:e}"
        );
    }
    // Rust: the first `tangent` block is the tangent data (`element_weighted: false`).
    let rust = case
        .rust_weights()
        .into_iter()
        .find(|(name, _)| name == "tangent")
        .expect("a tangent block")
        .1;
    assert_eq!(rust.len(), data.len());
    for (i, (&r, &w)) in rust.iter().zip(&data).enumerate() {
        assert!(
            (r - w).abs() <= 1e-12 * w,
            "Rust tangent row {i}: {r:e}, data weight {w:e}"
        );
    }
}

/// The fold angle `atan(A k cos(k x))` of the analytic fold of `tests/mesh_fold.rs`.
fn fold_angle(x: f64) -> f64 {
    let k = 2.0 * std::f64::consts::PI / 500.0;
    (50.0 * k * (k * x).cos()).atan()
}

/// A vector field of the analytic fold: the same function at each point.
struct FoldField(fn([f64; 3]) -> [f64; 3]);

impl VectorEvaluator for FoldField {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        points
            .chunks(3)
            .flat_map(|p| (self.0)([p[0], p[1], p[2]]))
            .collect()
    }
}

/// The fold axis.
fn fold_axis(_p: [f64; 3]) -> [f64; 3] {
    [0.0, 1.0, 0.0]
}

/// The fold direction, tangent to the folded surface.
fn fold_direction(p: [f64; 3]) -> [f64; 3] {
    let t = fold_angle(p[0]);
    [t.cos(), 0.0, t.sin()]
}

/// The dip isogon, the normal of the folded surface.
fn fold_isogon(p: [f64; 3]) -> [f64; 3] {
    let t = fold_angle(p[0]);
    [-t.sin(), 0.0, t.cos()]
}

/// The fold fixture and the mesh made from it.
struct FoldCase {
    json: Value,
    mesh: Arc<TetraSupport>,
    order: Order,
}

impl FoldCase {
    fn load(order: u8) -> FoldCase {
        let path = format!(
            "{}/fixtures/mesh/row_weights_fold_split_p{order}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let file = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let json: Value = serde_json::from_str(&file).unwrap_or_else(|e| panic!("{path}: {e}"));
        let order = if order == 1 { Order::P1 } else { Order::P2 };
        let nodes = array(&json["nodes"])
            .iter()
            .map(|p| flat(p).try_into().expect("3 coordinates"))
            .collect();
        let elements = array(&json["elements"])
            .iter()
            .flat_map(array)
            .map(|n| u32::try_from(n.as_u64().expect("a node index")).expect("a u32"))
            .collect();
        let mesh = TetraSupport::new(order, nodes, elements, None, Orientation::Any, None)
            .expect("a mesh");
        FoldCase {
            json,
            mesh: Arc::new(mesh),
            order,
        }
    }

    /// A method with the data of the fixture and the settings of the fixture.
    fn method(&self, rule: Option<&str>) -> MeshMethod {
        let new = match self.order {
            Order::P1 => MeshMethod::new_pli,
            Order::P2 => MeshMethod::new_p2,
        };
        let mut m = new(self.mesh.clone()).expect("a method");
        for o in array(&self.json["observations"]) {
            m.add_observation(observation(o)).expect("an observation");
        }
        let s = &self.json["settings"];
        m.set_setting(
            setting::REGULARISATION,
            SettingValue::Float(s["regularisation"].as_f64().expect("a number")),
        )
        .expect("a setting");
        if let Some(rule) = rule {
            m.set_setting(
                STEEPNESS_WEIGHT,
                SettingValue::Float(s["steepness_weight"].as_f64().expect("a number")),
            )
            .expect("a setting");
            m.set_setting(SAMPLE_RULE, SettingValue::Text(rule.to_string()))
                .expect("a setting");
        }
        m
    }

    /// The weight of each row of the fixture block `block`, with its key.
    fn fixture(&self, blocks: &Value, name: &str) -> (Vec<[u64; 2]>, Vec<f64>) {
        let b = &blocks[name];
        let keys = array(&b["keys"])
            .iter()
            .map(|k| {
                let k = array(k);
                [k[0].as_u64().expect("a key"), k[1].as_u64().expect("a key")]
            })
            .collect();
        (keys, flat(&b["weights"]))
    }

    /// The sorted pair of elements of each shared face, in the order of the Rust faces.
    fn face_keys(&self) -> Vec<[u64; 2]> {
        self.mesh
            .faces()
            .pairs
            .iter()
            .map(|p| [p[0].min(p[1]) as u64, p[0].max(p[1]) as u64])
            .collect()
    }

    /// Check the Rust rows `rust` against the fixture block `name`, row by row. The Rust
    /// rows are in the order `keys`; the fixture rows can have another order.
    fn check_block(&self, blocks: &Value, name: &str, keys: &[[u64; 2]], rust: &[f64]) {
        let (fixture_keys, weights) = self.fixture(blocks, name);
        assert_eq!(rust.len(), weights.len(), "{name}: the number of rows");
        assert_eq!(keys.len(), weights.len(), "{name}: the number of keys");
        let python: HashMap<[u64; 2], f64> = fixture_keys.into_iter().zip(weights).collect();
        for (r, (k, &a)) in keys.iter().zip(rust).enumerate() {
            let b = python[k];
            assert!(
                (a - b).abs() <= 1e-12 * b.abs(),
                "{name} row {r}: Rust {a:e}, Python {b:e}"
            );
        }
    }

    /// Check the Rust rows `rust` against the fixture block `name`, position by position.
    /// The fixture keys are `[e, e]` in row order, so the keys follow the rows for each
    /// sample point of the rule.
    fn check_element_block(&self, blocks: &Value, name: &str, rust: &[f64]) {
        let (keys, weights) = self.fixture(blocks, name);
        assert_eq!(rust.len(), weights.len(), "{name}: the number of rows");
        assert!(keys.iter().all(|k| k[0] == k[1]), "{name}: the keys");
        assert!(
            keys.windows(2).all(|k| k[0][0] <= k[1][0]),
            "{name}: the order"
        );
        for (r, (&a, &b)) in rust.iter().zip(&weights).enumerate() {
            assert!(
                (a - b).abs() <= 1e-12 * b.abs(),
                "{name} row {r}: Rust {a:e}, Python {b:e}"
            );
        }
    }

    /// The rows of the blocks `name` of the Rust method, in order.
    fn rust_blocks(m: &MeshMethod, name: &str) -> Vec<Vec<f64>> {
        m.row_weights()
            .expect("the rows")
            .into_iter()
            .filter(|(n, _)| n == name)
            .map(|(_, w)| w)
            .collect()
    }

    /// The key `[e, e]` of each element, in element order.
    fn element_keys(&self) -> Vec<[u64; 2]> {
        (0..self.mesh.n_elements() as u64).map(|e| [e, e]).collect()
    }

    /// Check the fold blocks of one fixture block set against a Rust method with the fold
    /// constraints of the fixture.
    fn check_fold(&self, blocks: &Value, rule: Option<&str>, regularisation: bool) {
        let w = &self.json["fold"]["weights"];
        let weight = |name: &str| w[name].as_f64().expect("a weight");
        let mut m = self.method(rule);
        let constraint = |f: fn([f64; 3]) -> [f64; 3]| Arc::new(FoldField(f));
        for c in [
            SupportConstraint::GradientOrthogonal {
                vectors: constraint(fold_direction),
                weight: weight("fold_orientation"),
            },
            SupportConstraint::GradientOrthogonal {
                vectors: constraint(fold_axis),
                weight: weight("fold_axis_w"),
            },
            SupportConstraint::GradientNorm {
                vectors: constraint(fold_isogon),
                weight: weight("fold_normalisation"),
            },
        ] {
            m.add_support_constraint(c).expect("a constraint");
        }
        if regularisation {
            for weight in flat(&self.json["fold"]["regularisation"]) {
                m.add_support_constraint(SupportConstraint::DirectionalRegularisation {
                    directions: constraint(fold_direction),
                    weight,
                })
                .expect("a constraint");
            }
        }
        let orthogonal = Self::rust_blocks(&m, "gradient_orthogonal");
        assert_eq!(orthogonal.len(), 2, "the orientation and the axis blocks");
        self.check_element_block(blocks, "fold orientation", &orthogonal[0]);
        self.check_element_block(blocks, "fold axis", &orthogonal[1]);
        let norm = Self::rust_blocks(&m, "gradient_norm");
        assert_eq!(norm.len(), 1, "the normalisation block");
        self.check_element_block(blocks, "fold normalisation", &norm[0]);
        if regularisation {
            let directional = Self::rust_blocks(&m, "directional regularisation");
            assert_eq!(directional.len(), 3, "the regularisation blocks");
            for (i, rows) in directional.iter().enumerate() {
                let name = format!("fold regularisation {}", i + 1);
                self.check_block(blocks, &name, &self.face_keys(), rows);
            }
        }
    }
}

/// The P1 fold rows have the measure weight of Python: the orientation, axis and
/// normalisation rows and the directional regularisation rows (SC-013).
#[test]
fn fold_rows_have_the_measure_weight_p1() {
    let case = FoldCase::load(1);
    case.check_fold(&case.json["blocks"], None, true);
}

/// The P2 fold rows have the measure weight of Python, for both sample rules (SC-013).
#[test]
fn fold_rows_have_the_measure_weight_p2() {
    let case = FoldCase::load(2);
    for rule in ["centroid", "gauss4"] {
        case.check_fold(&case.json["rules"][rule]["blocks"], Some(rule), false);
    }
}

/// The rows of the fold frame orthogonal entry have the measure weight of Python (SC-013).
#[test]
fn fold_frame_orthogonal_rows_have_the_measure_weight() {
    let case = FoldCase::load(1);
    let mut m = case.method(None);
    let n = case.mesh.n_elements();
    let points: Vec<f64> = (0..n).flat_map(|e| case.mesh.barycentre(e)).collect();
    m.add_observation(Observation::Tangent {
        points,
        vectors: [0.0, 1.0, 0.0].repeat(n),
        weights: vec![1.0; n],
        element_weighted: true,
    })
    .expect("an observation");
    let rows = FoldCase::rust_blocks(&m, "tangent");
    assert_eq!(rows.len(), 1, "the orthogonal block");
    case.check_block(
        &case.json["blocks"],
        "frame orthogonal",
        &case.element_keys(),
        &rows[0],
    );
}
