//! A test interpolator builds a golden case with no change in the model crate (SC-006).
//!
//! Case id: `an_flat_layers` (spec 008, analytic, Value and Normal data, no fault).
//!
//! The stored `reference.npz` of the case holds vertices of the planes z = 100, 200,
//! 300 and 400. The file is deflate-compressed. A Rust test cannot read it without a
//! new dependency. So the test compares with the analytic planes of the recipe. The
//! measure is the loose tier of spec 008 ("re-solve"): |f - level| / |grad f| at
//! sample points on each plane, with the tolerance `position_rel * box_size`
//! = 1e-3 * 1000 = 1.0. The data comes from `data.csv` of the case. The levels, the
//! box and the tolerance are constants here, because the recipe holds them in a form
//! that this test does not parse.
//!
//! `build_features` asks the factory for the method name "fdi" (`GRID_METHOD`), and
//! the test cannot change `src/`. So `TestFactory` accepts "fdi" and "test" for a grid
//! support without a frame. It gives an error for `SupportSpec::Tetra` and for a frame.

use loop_common_core::bbox::BoundingBox;
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Capabilities, Interpolator, SettingValue};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::SolveReport;
use loop_common_core::support_constraint::SupportConstraint;
use loop_model_core::fault::{BlockSettings, Extension, FaultChain};
use loop_model_core::mesh::field::SupportField;
use loop_model_core::model::ModelSnapshot;
use loop_model_core::model::build::{Data, FeatureShell, Inputs, Job, Pairs, Rows, Table, Target};
use std::sync::Arc;
use std::time::Instant;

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
            max_violation: 0.0,
            peak_bytes: 0,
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

struct TestFactory;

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

/// Box of the case `an_flat_layers`.
const BOX_MAX: [f64; 3] = [1000.0, 1000.0, 500.0];
/// Levels of the planes of the case.
const LEVELS: [f64; 4] = [100.0, 200.0, 300.0, 400.0];

/// Read the Value rows and the Normal rows of the case from its `data.csv`.
fn case_data() -> Data {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/model_golden/cases/an_flat_layers/data.csv"
    );
    let text = std::fs::read_to_string(path).expect("data.csv of an_flat_layers");
    let mut value = vec![];
    let mut normal = vec![];
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let num = |i: usize| f[i].parse::<f64>().ok();
        let (x, y, z) = (num(0).unwrap(), num(1).unwrap(), num(2).unwrap());
        if let Some(v) = num(3) {
            value.extend([x, y, z, v, 1.0]);
        } else {
            normal.extend([
                x,
                y,
                z,
                num(5).unwrap(),
                num(6).unwrap(),
                num(7).unwrap(),
                1.0,
            ]);
        }
    }
    Data {
        value: Table {
            cols: 5,
            values: value,
        },
        normal: Table {
            cols: 7,
            values: normal,
        },
        ..Data::default()
    }
}

fn rows(n: usize) -> Rows {
    Rows {
        rows: (0..n).collect(),
        weights: vec![1.0; n],
    }
}

#[test]
fn test_method_builds_an_flat_layers_with_no_model_change() {
    let data = case_data();
    let (nv, nn) = (data.value.values.len() / 5, data.normal.values.len() / 7);
    assert!(nv > 0 && nn > 0);
    let job = Job {
        target: Target::Feature(0),
        name: "strati".into(),
        grid: StructuredGrid3D::new([0.0; 3], [5; 3], [250.0, 250.0, 125.0]),
        frame: None,
        order: vec![],
        vector_order: vec![],
        data,
        inputs: Inputs {
            value: rows(nv),
            gradient: Rows::default(),
            normal: rows(nn),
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
    };
    let model = ModelSnapshot {
        chain: FaultChain {
            faults: vec![],
            block: BlockSettings {
                side_epsilon: 1e-9,
                extension: Extension::Smooth,
                exact: 0.25,
                limit: 0.5,
                step: 1e-3,
            },
        },
        features: vec![None],
        groups: Arc::new(vec![]),
        bounds: BoundingBox {
            origin: [0.0; 3],
            maximum: BOX_MAX,
        },
        basement: None,
        frame_directions: Default::default(),
    };
    let started = Instant::now();
    let (built, reports) = model
        .build_features(vec![job], vec![], 1, Arc::new(TestFactory))
        .expect("build with TestFactory");
    assert!(reports[0].converged, "{:?}", started.elapsed());
    let feature = built.features[0].as_ref().expect("feature");
    let SupportField::Grid(field) = &feature.field else {
        panic!("a grid field is expected");
    };

    // Loose tier of spec 008: position_rel * box_size.
    let tolerance = 1e-3 * 1000.0;
    // 20x20 points on each plane, one cell away from the box edge.
    let (lo, hi) = ([250.0, 250.0], [750.0, 750.0]);
    let mut worst: f64 = 0.0;
    for level in LEVELS {
        for i in 0..20 {
            for j in 0..20 {
                let x = lo[0] + (hi[0] - lo[0]) * i as f64 / 19.0;
                let y = lo[1] + (hi[1] - lo[1]) * j as f64 / 19.0;
                let p = [x, y, level];
                let g = field.gradient(p);
                let norm = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
                let d = (field.value(p) - level).abs() / norm;
                assert!(d.is_finite(), "no distance at {p:?}");
                worst = worst.max(d);
            }
        }
    }
    assert!(worst <= tolerance, "surface distance {worst} > {tolerance}");
}

#[test]
fn test_method_refuses_other_kinds_and_supports() {
    let grid = StructuredGrid3D::new([0.0; 3], [5; 3], [1.0; 3]);
    let mut m = TestMethod::new(grid);
    let o = Observation::Gradient {
        points: vec![1.0; 3],
        vectors: vec![1.0; 3],
        weights: vec![1.0],
    };
    assert!(matches!(
        m.add_observation(o),
        Err(CoreError::UnsupportedConstraint { .. })
    ));
    assert!(matches!(
        m.set_setting("unknown", SettingValue::Float(1.0)),
        Err(CoreError::UnsupportedSetting { .. })
    ));
    assert!(
        TestFactory
            .create("pli", &SupportSpec::Grid { grid, frame: None })
            .is_err()
    );
}
