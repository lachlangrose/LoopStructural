//! Time the load of a recipe with a large inline model table.
//! Use: vector_columns_timing --layout old|new [--rows N]
//! The program writes one inline JSON recipe, loads it 5 times with no solve, and prints
//! the median load time as `median_s=<x>`.
//! Each row has a value and a vector. This is the same for both layouts.
//! Layout `old` has the columns gx gy gz. Layout `new` has the columns vx vy vz and
//! vector_type, with the type `gradient`.

use std::fmt::Write;
use std::sync::Arc;
use std::time::Instant;

use loop_model_core::api::{LoadOptions, Model};

const RUNS: usize = 5;
const DEFAULT_ROWS: usize = 1_000_000;
/// The upper corner of the box of the recipe `an_dipping_plane`. The lower corner is 0.
const MAXIMUM: [f64; 3] = [1000.0, 1000.0, 500.0];

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

/// A small linear congruential generator with a fixed seed.
struct Lcg(u64);

impl Lcg {
    /// The next number in [0, 1).
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The JSON text of a version 3 recipe with `rows` rows in the model table.
fn recipe_text(new_layout: bool, rows: usize) -> String {
    let columns = if new_layout {
        r#""X","Y","Z","val","feature_name","vx","vy","vz","vector_type""#
    } else {
        r#""X","Y","Z","val","feature_name","gx","gy","gz""#
    };
    let mut text = String::with_capacity(rows * 110 + 1024);
    text.push_str(concat!(
        r#"{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{"#,
        r#""bounding_box":{"origin":[0,0,0],"maximum":[1000,1000,500],"nsteps":[28,28,14]},"#,
        r#""history":[],"features":[{"kind":"foliation","name":"s"}],"#,
        r#""data_source":{"kind":"inline","dataframe":{"columns":["#
    ));
    text.push_str(columns);
    text.push_str(r#"],"data":["#);
    let mut rng = Lcg(42);
    for row in 0..rows {
        if row > 0 {
            text.push(',');
        }
        let p: Vec<f64> = MAXIMUM.iter().map(|m| rng.next() * m).collect();
        // A unit vector from three numbers in [-1, 1]. Retry for a vector that is too short.
        let v = loop {
            let v: Vec<f64> = (0..3).map(|_| 2.0 * rng.next() - 1.0).collect();
            let length = v.iter().map(|c| c * c).sum::<f64>().sqrt();
            if length > 0.1 {
                break v.iter().map(|c| c / length).collect::<Vec<f64>>();
            }
        };
        let value = rng.next();
        let _ = write!(
            text,
            r#"[{},{},{},{},"s",{},{},{}"#,
            p[0], p[1], p[2], value, v[0], v[1], v[2]
        );
        if new_layout {
            text.push_str(r#","gradient""#);
        }
        text.push(']');
    }
    text.push_str("]}}}}");
    text
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut layout = None;
    let mut rows = DEFAULT_ROWS;
    let mut i = 0;
    while i < args.len() {
        let value = args.get(i + 1);
        match (args[i].as_str(), value) {
            ("--layout", Some(v)) if v == "old" || v == "new" => layout = Some(v == "new"),
            ("--rows", Some(v)) => {
                rows = v
                    .parse()
                    .unwrap_or_else(|_| fail(format!("bad row count '{v}'")))
            }
            _ => fail("use: vector_columns_timing --layout old|new [--rows N]".to_string()),
        }
        i += 2;
    }
    let Some(new_layout) = layout else {
        fail("use: vector_columns_timing --layout old|new [--rows N]".to_string());
    };
    let text = recipe_text(new_layout, rows);
    let mut times = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let options = LoadOptions {
            solved_fields: false,
            threads: 1,
        };
        let start = Instant::now();
        let model = Model::from_recipe_str(
            &text,
            true,
            None,
            Arc::new(loop_interpolation_core::StandardFactory),
            options,
        )
        .unwrap_or_else(|e| fail(format!("cannot load the recipe: {e}")));
        times.push(start.elapsed().as_secs_f64());
        std::hint::black_box(model);
    }
    println!("times_s={times:?}");
    times.sort_by(|a, b| a.total_cmp(b));
    println!("median_s={}", times[RUNS / 2]);
}
