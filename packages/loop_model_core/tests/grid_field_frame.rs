//! Test of the frame rule of `GridField`: the new code must equal the code from before spec 013.

use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::transform::RigidTransform;
use loop_model_core::fault::GridField;

const ORIGIN: [f64; 3] = [1.0, -2.0, 0.5];
const NSTEPS: [usize; 3] = [6, 5, 7];
const STEP: [f64; 3] = [0.5, 0.8, 1.1];
const FRAME_ORIGIN: [f64; 3] = [10.0, -4.0, 3.0];

/// A simple linear congruential generator, so the test needs no new dependency.
struct Lcg(u64);

impl Lcg {
    /// Return the next number in the range [0, 1).
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Return the product of two matrices.
fn mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

/// Return a rotation about two axes: about z, then about x.
fn rotation() -> [[f64; 3]; 3] {
    let (s, c) = 0.6f64.sin_cos();
    let rz = [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]];
    let (s, c) = (-0.35f64).sin_cos();
    let rx = [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]];
    mul(rx, rz)
}

/// Return the node values: a smooth function of the node index.
fn node_values() -> Vec<f64> {
    let n = NSTEPS[0] * NSTEPS[1] * NSTEPS[2];
    (0..n)
        .map(|i| (i as f64 * 0.37).sin() + 0.01 * i as f64)
        .collect()
}

/// The code of `GridField` before spec 013, with the frame as two optional parts.
struct OldGridField {
    local_origin: Option<[f64; 3]>,
    local_rotation: Option<[[f64; 3]; 3]>,
    values: Vec<f64>,
}

impl OldGridField {
    fn value(&self, p: [f64; 3]) -> f64 {
        match self.lookup(p) {
            Some((corners, t)) => {
                let w = trilinear(t);
                (0..8).map(|c| w[c] * self.values[corners[c]]).sum()
            }
            None => f64::NAN,
        }
    }

    fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        if p.iter().any(|v| v.is_nan()) {
            return [f64::NAN; 3];
        }
        let Some((corners, t)) = self.lookup(p) else {
            return [0.0; 3];
        };
        let w = gradient_weights(t);
        let mut g = [0.0; 3];
        for (axis, ga) in g.iter_mut().enumerate() {
            *ga = (0..8)
                .map(|c| w[axis][c] * self.values[corners[c]])
                .sum::<f64>()
                / STEP[axis];
        }
        match self.local_rotation {
            Some(r) => std::array::from_fn(|i| (0..3).map(|j| r[j][i] * g[j]).sum()),
            None => g,
        }
    }

    fn lookup(&self, p: [f64; 3]) -> Option<([usize; 8], [f64; 3])> {
        let mut q = p;
        if let Some(o) = self.local_origin {
            q = std::array::from_fn(|i| p[i] - o[i]);
        }
        if let Some(r) = self.local_rotation {
            q = std::array::from_fn(|i| (0..3).map(|j| r[i][j] * q[j]).sum());
        }
        let mut cell = [0usize; 3];
        let mut t = [0.0; 3];
        for a in 0..3 {
            let ncells = NSTEPS[a] - 1;
            let max = ORIGIN[a] + ncells as f64 * STEP[a];
            let tol = f64::EPSILON * 32.0 * (max - ORIGIN[a]).abs().max(1.0);
            if !(q[a] >= ORIGIN[a] - tol && q[a] <= max + tol) {
                return None;
            }
            let f = ((q[a] - ORIGIN[a]) / STEP[a]).floor();
            cell[a] = (f.max(0.0) as usize).min(ncells - 1);
            let local = (q[a] - (ORIGIN[a] + STEP[a] * cell[a] as f64)) / STEP[a];
            t[a] = local.clamp(0.0, 1.0);
        }
        let (nx, ny) = (NSTEPS[0], NSTEPS[1]);
        let g = cell[0] + nx * cell[1] + nx * ny * cell[2];
        let offsets = [
            0,
            1,
            nx,
            nx + 1,
            nx * ny,
            nx * ny + 1,
            nx * ny + nx,
            nx * ny + nx + 1,
        ];
        Some((offsets.map(|o| g + o), t))
    }
}

fn trilinear(t: [f64; 3]) -> [f64; 8] {
    let [x, y, z] = t;
    [
        (1.0 - x) * (1.0 - y) * (1.0 - z),
        x * (1.0 - y) * (1.0 - z),
        (1.0 - x) * y * (1.0 - z),
        x * y * (1.0 - z),
        (1.0 - x) * (1.0 - y) * z,
        x * (1.0 - y) * z,
        (1.0 - x) * y * z,
        x * y * z,
    ]
}

fn gradient_weights(t: [f64; 3]) -> [[f64; 8]; 3] {
    let [x, y, z] = t;
    [
        [
            (1.0 - z) * (y - 1.0),
            (1.0 - y) * (1.0 - z),
            -y * (1.0 - z),
            y * (1.0 - z),
            -(1.0 - y) * z,
            (1.0 - y) * z,
            -y * z,
            y * z,
        ],
        [
            (x - 1.0) * (1.0 - z),
            -x * (1.0 - z),
            (1.0 - x) * (1.0 - z),
            x * (1.0 - z),
            -(1.0 - x) * z,
            -x * z,
            (1.0 - x) * z,
            x * z,
        ],
        [
            -(1.0 - x) * (1.0 - y),
            -x * (1.0 - y),
            -(1.0 - x) * y,
            -x * y,
            (1.0 - x) * (1.0 - y),
            x * (1.0 - y),
            (1.0 - x) * y,
            x * y,
        ],
    ]
}

/// Build the new `GridField` with the frame.
fn new_field(frame: Option<RigidTransform>) -> GridField {
    GridField {
        grid: StructuredGrid3D::new(ORIGIN, NSTEPS, STEP),
        frame,
        data: node_values().into(),
    }
}

/// Return true when both numbers are NaN, or are equal to 1e-12.
fn same(a: f64, b: f64) -> bool {
    if a.is_nan() || b.is_nan() {
        return a.is_nan() && b.is_nan();
    }
    (a - b).abs() <= 1e-12 * b.abs().max(1.0)
}

/// Return the test points: random points in and around the grid, and points on its edges.
fn points(frame: &RigidTransform) -> Vec<[f64; 3]> {
    let mut rng = Lcg(12345);
    let max: [f64; 3] = std::array::from_fn(|a| ORIGIN[a] + (NSTEPS[a] - 1) as f64 * STEP[a]);
    let mut pts = Vec::new();
    for _ in 0..10_000 {
        // A local point from 20 percent before the origin to 20 percent after the maximum.
        let q: [f64; 3] = std::array::from_fn(|a| {
            let len = max[a] - ORIGIN[a];
            ORIGIN[a] - 0.2 * len + 1.4 * len * rng.next()
        });
        pts.push(frame.to_world(q));
    }
    // The 8 corners and the middle of each face of the grid, on its edge.
    for m in 0..27 {
        let q: [f64; 3] = std::array::from_fn(|a| match (m / 3usize.pow(a as u32)) % 3 {
            0 => ORIGIN[a],
            1 => 0.5 * (ORIGIN[a] + max[a]),
            _ => max[a],
        });
        pts.push(frame.to_world(q));
    }
    pts.push([f64::NAN, 0.0, 0.0]);
    pts
}

fn compare(frame: Option<RigidTransform>, old: OldGridField) {
    let new = new_field(frame);
    let pts = points(&frame.unwrap_or(RigidTransform::IDENTITY));
    let mut inside = 0;
    for p in pts {
        let (a, b) = (new.value(p), old.value(p));
        assert!(same(a, b), "value at {p:?}: new {a}, old {b}");
        if !a.is_nan() {
            inside += 1;
        }
        let (ga, gb) = (new.gradient(p), old.gradient(p));
        for i in 0..3 {
            assert!(
                same(ga[i], gb[i]),
                "gradient at {p:?}: new {ga:?}, old {gb:?}"
            );
        }
    }
    assert!(inside > 2_000 && inside < 10_000, "inside count {inside}");
}

#[test]
fn rotated_grid_equals_old_code() {
    let r = rotation();
    let frame = RigidTransform::new(FRAME_ORIGIN, r).unwrap();
    let old = OldGridField {
        local_origin: Some(FRAME_ORIGIN),
        local_rotation: Some(r),
        values: node_values(),
    };
    compare(Some(frame), old);
}

#[test]
fn grid_without_frame_equals_old_code() {
    let old = OldGridField {
        local_origin: None,
        local_rotation: None,
        values: node_values(),
    };
    compare(None, old);
}
