//! Helpers shared by the mesh tests.

#![allow(dead_code)]

use std::fs;

/// A small random number generator (xorshift64*).
pub struct Rng(u64);

impl Rng {
    /// Make a generator. A seed of 0 is changed to a fixed non-zero value.
    pub fn new(seed: u64) -> Rng {
        Rng(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    /// Return the next number in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let x = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (x >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Rotate a point about the x axis, then about the y axis, by `deg` degrees.
pub fn rotate_xy(p: [f64; 3], deg: f64) -> [f64; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    let [x, y, z] = p;
    let (y1, z1) = (c * y - s * z, s * y + c * z);
    [c * x + s * z1, y1, -s * x + c * z1]
}

/// Read the reference values of the split grid.
pub fn load_reference() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/split_reference.json"
    );
    let text = fs::read_to_string(path).expect("reference file");
    serde_json::from_str(&text).expect("reference json")
}

/// Read a TetGen fixture file by name.
pub fn fixture_text(name: &str) -> String {
    let path = format!("{}/tests/data/tetgen/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(path).expect("fixture file")
}
