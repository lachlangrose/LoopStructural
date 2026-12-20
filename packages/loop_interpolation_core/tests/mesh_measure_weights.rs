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

use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_common_core::observation::Observation;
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

/// The rows of a fold constraint carry no volume factor, as in Python: PLI gives the same
/// weight on all elements, although the element volumes differ.
#[test]
fn p1_gradient_orthogonal_rows_have_no_volume_factor() {
    struct Constant;
    impl loop_common_core::evaluate::VectorEvaluator for Constant {
        fn vectors(&self, points: &[f64]) -> Vec<f64> {
            [1.0, 0.0, 0.0].repeat(points.len() / 3)
        }
    }
    let case = Case::load(1);
    let mut m = MeshMethod::new_pli(case.mesh.clone()).expect("a method");
    m.add_support_constraint(
        loop_common_core::support_constraint::SupportConstraint::GradientOrthogonal {
            vectors: Arc::new(Constant),
            weight: 2.5,
        },
    )
    .expect("a constraint");
    let weights = m
        .row_weights()
        .expect("the rows")
        .into_iter()
        .find(|(name, _)| name == "gradient_orthogonal")
        .expect("a gradient_orthogonal block")
        .1;
    assert!(!weights.is_empty());
    for (i, &w) in weights.iter().enumerate() {
        assert!(
            (w - weights[0]).abs() <= 1e-12 * weights[0],
            "row {i}: weight {w:e}, first row {:e}",
            weights[0]
        );
    }
}
