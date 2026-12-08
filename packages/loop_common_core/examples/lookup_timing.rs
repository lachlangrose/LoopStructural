//! Time the build and the point lookup of `TetraSupport`.
//!
//! Prints one JSON line with the keys `build_s`, `query_s_1thread`,
//! `query_s_all_threads`, `query_s_turned`, `n_elements` and `n_points`.
//! Each time is the median of 3 runs. Without the feature `parallel`,
//! all query times come from the same serial loop.

use std::time::Instant;

use loop_common_core::{Order, Orientation, StructuredGrid3D, TetraSupport};

const N_POINTS: usize = 500_000;
const RUNS: usize = 3;
const NODES: [usize; 3] = [64, 64, 51];

/// Make the next value of a xorshift64* generator, scaled to `[0, 1)`.
fn next_unit(state: &mut u64) -> f64 {
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    let r = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
    (r >> 11) as f64 / (1u64 << 53) as f64
}

/// Turn a point by 45 degrees about x, then by 45 degrees about y.
fn turn(p: [f64; 3]) -> [f64; 3] {
    let (s, c) = std::f64::consts::FRAC_PI_4.sin_cos();
    let [x, y, z] = p;
    let (y, z) = (c * y - s * z, s * y + c * z);
    let (x, z) = (c * x + s * z, -s * x + c * z);
    [x, y, z]
}

/// Return the median of the times of `RUNS` calls of `f`, in seconds.
fn median_time<T>(mut f: impl FnMut() -> T) -> f64 {
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(f());
            start.elapsed().as_secs_f64()
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[RUNS / 2]
}

/// Time `locate_batch` on one thread.
#[cfg(feature = "parallel")]
fn time_one_thread(mesh: &TetraSupport, points: &[f64]) -> f64 {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .expect("pool with one thread");
    pool.install(|| median_time(|| mesh.locate_batch(points)))
}

/// Time `locate_batch` on one thread (serial build).
#[cfg(not(feature = "parallel"))]
fn time_one_thread(mesh: &TetraSupport, points: &[f64]) -> f64 {
    median_time(|| mesh.locate_batch(points))
}

fn main() {
    let grid = StructuredGrid3D::new([0.0; 3], NODES, [1.0; 3]);
    let build_s = median_time(|| TetraSupport::from_grid(&grid, Order::P1, None).expect("grid"));
    let mesh = TetraSupport::from_grid(&grid, Order::P1, None).expect("grid");
    let n_elements = mesh.n_elements();

    let mut state: u64 = 14;
    let extent = NODES.map(|n| (n - 1) as f64);
    let mut points = Vec::with_capacity(3 * N_POINTS);
    for _ in 0..N_POINTS {
        for e in extent {
            points.push(next_unit(&mut state) * e);
        }
    }

    let query_s_1thread = time_one_thread(&mesh, &points);
    let query_s_all_threads = median_time(|| mesh.locate_batch(&points));

    // The turned mesh has the same elements; every node and point is turned.
    let nodes: Vec<[f64; 3]> = mesh.nodes().iter().map(|&p| turn(p)).collect();
    let elements: Vec<u32> = (0..n_elements)
        .flat_map(|e| mesh.element(e).to_vec())
        .collect();
    let turned_mesh = TetraSupport::new(Order::P1, nodes, elements, None, Orientation::Any, None)
        .expect("turned mesh");
    let (chunks, _) = points.as_chunks::<3>();
    let turned_points: Vec<f64> = chunks.iter().flat_map(|&p| turn(p)).collect();
    let query_s_turned = median_time(|| turned_mesh.locate_batch(&turned_points));

    println!(
        "{{\"build_s\": {build_s}, \"query_s_1thread\": {query_s_1thread}, \
         \"query_s_all_threads\": {query_s_all_threads}, \"query_s_turned\": {query_s_turned}, \
         \"n_elements\": {n_elements}, \"n_points\": {N_POINTS}}}"
    );
}
