//! The check of the streamlines and the data of a distance coordinate (spec 035).

use loop_common_core::grid::StructuredGrid3D;

/// The result of the upwind pass at one node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeFlag {
    /// The streamline of the node reaches the start surface.
    Connected,
    /// The streamline of the node does not reach the start surface.
    Unconnected,
    /// The streamline is closed or crosses the start surface two times.
    Closed,
    /// The node has no direction.
    Undefined,
}

/// The check of one value datum.
#[derive(Debug, Clone, PartialEq)]
pub struct DatumCheck {
    /// The row in the value table of the coordinate.
    pub row: usize,
    /// The world point of the datum as the job gives it, not restored. For a job with
    /// `data_restored`, this is the restored point.
    pub point: [f64; 3],
    /// The value of the datum as the job gives it. The build adds `FrameCheck::data_offset`
    /// back.
    pub value: f64,
    /// Path length to the start surface times the rate, plus `FrameCheck::data_offset`, so it
    /// compares with `value`. `None`: the path does not reach the surface.
    pub path_value: Option<f64>,
    /// The difference of `value` and `path_value`.
    pub difference: Option<f64>,
    /// The row of the datum nearest to the streamline of this datum.
    pub partner: Option<usize>,
}

/// The check of one distance coordinate.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameCheck {
    /// The name of the frame.
    pub frame: String,
    /// The coordinate: 1 or 2.
    pub coordinate: usize,
    /// The number of nodes in the model box (all nodes if none is in it).
    pub nodes: usize,
    /// The number of unconnected nodes.
    pub unconnected: usize,
    /// The number of closed nodes.
    pub closed: usize,
    /// The number of undefined nodes.
    pub undefined: usize,
    /// The offset that the build removed from the value rows for the solve. `value` and
    /// `path_value` of `data` include it.
    pub data_offset: f64,
    /// Largest absolute difference first. Data with no path are last.
    pub data: Vec<DatumCheck>,
    /// One flag for each node of `Distance::grid` in the model box, x fastest (all nodes if none
    /// is in it).
    pub flags: Vec<NodeFlag>,
}

/// A node weight at or below this value gives no dependency.
const MIN_WEIGHT: f64 = 1e-9;

/// A direction component or a plane distance below this fraction is 0.
const ZERO: f64 = 1e-9;

/// A border segment that goes out of the box by less than this part of a cell stays in it.
const MIN_EXIT: f64 = 0.01;

/// The number of data that get a partner.
const PARTNERS: usize = 20;

/// The upwind result of a node before the queue.
#[derive(Clone, Copy)]
enum Upwind {
    Seed,
    Stop,
    /// The nodes of the face, their bilinear weights and the number of nodes.
    Deps([usize; 4], [f64; 4], usize),
}

/// The upwind result of a node in one pass.
#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Connected,
    Unconnected,
    Cyclic,
}

/// Map `f` over `0..n`, on the thread pool with the feature `parallel`.
fn map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
    #[cfg(feature = "parallel")]
    {
        use rayon::prelude::*;
        crate::fault::pool::scoped(0, || (0..n).into_par_iter().map(&f).collect())
    }
    #[cfg(not(feature = "parallel"))]
    (0..n).map(f).collect()
}

/// The signed distance to the plane. A distance near 0 is 0.
fn height(p: [f64; 3], point: [f64; 3], unit: [f64; 3], zero: f64) -> f64 {
    let h: f64 = (0..3).map(|a| (p[a] - point[a]) * unit[a]).sum();
    if h.abs() <= zero { 0.0 } else { h }
}

fn unit_vector(v: [f64; 3]) -> [f64; 3] {
    let length = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.map(|x| x / length)
}

fn min_step(grid: &StructuredGrid3D) -> f64 {
    grid.step_vector.into_iter().fold(f64::INFINITY, f64::min)
}

/// Follow `d` from the node `flat` to the first cell face.
fn upwind(
    grid: &StructuredGrid3D,
    flat: usize,
    d: [f64; 3],
    point: [f64; 3],
    unit: [f64; 3],
) -> Upwind {
    let ijk: [usize; 3] = grid.node_ijk(flat).into();
    let largest = d.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    let mut d = d.map(|x| if x.abs() <= ZERO * largest { 0.0 } else { x });
    // The length to the face, in units of `d`, and the axis of the face.
    let (mut lambda, mut face) = (f64::INFINITY, 0);
    for (a, x) in d.iter().enumerate() {
        if *x == 0.0 {
            continue;
        }
        let l = grid.step_vector[a] / x.abs();
        if l < lambda {
            (lambda, face) = (l, a);
        }
    }
    // A small outward component on the border is noise. It is never the axis of the face.
    let mut exit = false;
    for a in 0..3 {
        if (d[a] < 0.0 && ijk[a] == 0) || (d[a] > 0.0 && ijk[a] + 1 == grid.nsteps[a]) {
            if lambda * d[a].abs() / grid.step_vector[a] < MIN_EXIT {
                d[a] = 0.0;
            } else {
                exit = true;
            }
        }
    }
    let node: [f64; 3] =
        std::array::from_fn(|a| grid.origin[a] + ijk[a] as f64 * grid.step_vector[a]);
    // A segment that leaves the box at its start has the length 0.
    let end: [f64; 3] = if exit {
        node
    } else {
        std::array::from_fn(|a| node[a] + lambda * d[a])
    };
    let zero = ZERO * min_step(grid);
    let h0 = height(node, point, unit, zero);
    let h1 = height(end, point, unit, zero);
    // The plane is on the positive side. Thus a node on the plane is a seed in one pass only.
    // A node on a plane that is a box face has no segment. The sense of `d` gives the side.
    let leaves_from_plane = exit && h0 == 0.0 && (0..3).map(|a| d[a] * unit[a]).sum::<f64>() < 0.0;
    if (h0 < 0.0) != (h1 < 0.0) || leaves_from_plane {
        return Upwind::Seed;
    }
    if exit {
        return Upwind::Stop;
    }
    let strides = [1, grid.nsteps[0], grid.nsteps[0] * grid.nsteps[1]];
    let step_to = |from: usize, a: usize| {
        if d[a] > 0.0 {
            from + strides[a]
        } else {
            from - strides[a]
        }
    };
    let mut nodes = [(step_to(flat, face), 1.0); 4];
    let mut count = 1;
    for a in (0..3).filter(|&a| a != face && d[a] != 0.0) {
        let w = (lambda * d[a].abs() / grid.step_vector[a]).min(1.0);
        for n in 0..count {
            let (from, weight) = nodes[n];
            nodes[count + n] = (step_to(from, a), weight * w);
            nodes[n].1 = weight * (1.0 - w);
        }
        count *= 2;
    }
    // A value from the other side of the plane gives a false closed loop at an oblique plane.
    let same_side = |from: usize| {
        let ijk: [usize; 3] = grid.node_ijk(from).into();
        let p = std::array::from_fn(|a| grid.origin[a] + ijk[a] as f64 * grid.step_vector[a]);
        (height(p, point, unit, zero) < 0.0) == (h1 < 0.0)
    };
    let used_nodes = &nodes[..count];
    let any_same = used_nodes
        .iter()
        .any(|&(from, weight)| weight > MIN_WEIGHT && same_side(from));
    let (mut deps, mut weights) = ([0; 4], [0.0; 4]);
    let mut used = 0;
    for &(from, weight) in used_nodes {
        if weight > MIN_WEIGHT && (!any_same || same_side(from)) {
            (deps[used], weights[used]) = (from, weight);
            used += 1;
        }
    }
    Upwind::Deps(deps, weights, used)
}

/// Resolve the nodes with a queue (Kahn). The nodes that stay in no order are cyclic.
fn resolve(nodes: &[Upwind]) -> Vec<Pass> {
    let n = nodes.len();
    let deps = |i: usize| match &nodes[i] {
        Upwind::Deps(deps, _, used) => &deps[..*used],
        _ => &[],
    };
    // The dependents of node `i` are `dependents[start[i]..start[i + 1]]`.
    let mut start = vec![0usize; n + 1];
    for i in 0..n {
        for &d in deps(i) {
            start[d + 1] += 1;
        }
    }
    for i in 0..n {
        start[i + 1] += start[i];
    }
    let mut next = start.clone();
    let mut dependents = vec![0usize; start[n]];
    for i in 0..n {
        for &d in deps(i) {
            dependents[next[d]] = i;
            next[d] += 1;
        }
    }
    let mut waiting: Vec<usize> = (0..n).map(|i| deps(i).len()).collect();
    // The part of the node that reaches the plane, 0 to 1.
    let mut value = vec![0.0f64; n];
    let mut pass = vec![Pass::Cyclic; n];
    let mut queue: Vec<usize> = (0..n).filter(|&i| waiting[i] == 0).collect();
    let mut head = 0;
    while head < queue.len() {
        let i = queue[head];
        head += 1;
        value[i] = match &nodes[i] {
            Upwind::Seed => 1.0,
            Upwind::Stop => 0.0,
            Upwind::Deps(deps, weights, used) => {
                let (sum, total) = (0..*used).fold((0.0, 0.0), |(sum, total), k| {
                    (sum + weights[k] * value[deps[k]], total + weights[k])
                });
                sum / total
            }
        };
        pass[i] = if value[i] > 0.5 {
            Pass::Connected
        } else {
            Pass::Unconnected
        };
        for &node in &dependents[start[i]..start[i + 1]] {
            waiting[node] -= 1;
            if waiting[node] == 0 {
                queue.push(node);
            }
        }
    }
    pass
}

/// Flag each node of `grid` by its streamline of `t` to the plane of `point` and `normal`.
pub fn flag_nodes(
    grid: &StructuredGrid3D,
    t: &(dyn Fn([f64; 3]) -> [f64; 3] + Sync),
    point: [f64; 3],
    normal: [f64; 3],
) -> Vec<NodeFlag> {
    let n = grid.n_nodes();
    let unit = unit_vector(normal);
    let directions = map(n, |i| {
        let ijk: [usize; 3] = grid.node_ijk(i).into();
        let d = t(std::array::from_fn(|a| {
            grid.origin[a] + ijk[a] as f64 * grid.step_vector[a]
        }));
        (d.iter().all(|x| x.is_finite()) && d != [0.0; 3]).then_some(d)
    });
    let [against, along] = [-1.0, 1.0].map(|sense: f64| {
        let nodes = map(n, |i| match directions[i] {
            Some(d) => upwind(grid, i, d.map(|x| sense * x), point, unit),
            None => Upwind::Stop,
        });
        resolve(&nodes)
    });
    (0..n)
        .map(|i| {
            use Pass::{Connected, Cyclic};
            let (a, b) = (against[i], along[i]);
            if directions[i].is_none() {
                NodeFlag::Undefined
            } else if (a == Connected && b == Connected)
                || (a == Cyclic && b != Connected)
                || (b == Cyclic && a != Connected)
            {
                NodeFlag::Closed
            } else if a == Connected || b == Connected {
                NodeFlag::Connected
            } else {
                NodeFlag::Unconnected
            }
        })
        .collect()
}

/// One RK4 step of `ds` along `t`. `None`: `t` has no value.
fn rk4(t: &(dyn Fn([f64; 3]) -> [f64; 3] + Sync), p: [f64; 3], ds: f64) -> Option<[f64; 3]> {
    let add = |k: [f64; 3], c: f64| std::array::from_fn(|a| p[a] + c * k[a]);
    let k1 = t(p);
    let k2 = t(add(k1, 0.5 * ds));
    let k3 = t(add(k2, 0.5 * ds));
    let k4 = t(add(k3, ds));
    let q: [f64; 3] =
        std::array::from_fn(|a| p[a] + ds / 6.0 * (k1[a] + 2.0 * k2[a] + 2.0 * k3[a] + k4[a]));
    q.iter().all(|x| x.is_finite()).then_some(q)
}

fn inside(grid: &StructuredGrid3D, p: [f64; 3]) -> bool {
    (0..3).all(|a| {
        let rel = (p[a] - grid.origin[a]) / grid.step_vector[a];
        rel >= -ZERO && rel <= (grid.nsteps[a] - 1) as f64 + ZERO
    })
}

/// The RK4 step length and the maximum number of steps in one sense.
fn path_steps(grid: &StructuredGrid3D) -> (f64, usize) {
    let diagonal = (0..3)
        .map(|a| ((grid.nsteps[a] - 1) as f64 * grid.step_vector[a]).powi(2))
        .sum::<f64>()
        .sqrt();
    let ds = 0.5 * min_step(grid);
    (ds, (4.0 * diagonal / ds).ceil() as usize)
}

/// The path length from `p` to the plane in the sense `sense`.
fn length_to_plane(
    grid: &StructuredGrid3D,
    t: &(dyn Fn([f64; 3]) -> [f64; 3] + Sync),
    point: [f64; 3],
    unit: [f64; 3],
    mut p: [f64; 3],
    sense: f64,
) -> Option<f64> {
    let (ds, steps) = path_steps(grid);
    let zero = ZERO * min_step(grid);
    let mut h = height(p, point, unit, zero);
    if !inside(grid, p) {
        return None;
    }
    if h == 0.0 {
        return Some(0.0);
    }
    for step in 0..steps {
        let q = rk4(t, p, sense * ds)?;
        let hq = height(q, point, unit, zero);
        if hq == 0.0 || (hq < 0.0) != (h < 0.0) {
            let f = h / (h - hq);
            let cross = std::array::from_fn(|a| p[a] + f * (q[a] - p[a]));
            return inside(grid, cross).then_some((step as f64 + f) * ds);
        }
        if !inside(grid, q) || q == p {
            return None;
        }
        (p, h) = (q, hq);
    }
    None
}

/// The row of the datum nearest to the streamline of the datum `row`.
fn nearest_to_streamline(
    grid: &StructuredGrid3D,
    t: &(dyn Fn([f64; 3]) -> [f64; 3] + Sync),
    values: &[[f64; 4]],
    row: usize,
) -> Option<usize> {
    let (ds, steps) = path_steps(grid);
    let start = [values[row][0], values[row][1], values[row][2]];
    let mut best: Option<(f64, usize)> = None;
    let mut visit = |p: [f64; 3]| {
        for (other, v) in values.iter().enumerate() {
            let d: f64 = (0..3).map(|a| (p[a] - v[a]).powi(2)).sum();
            if other != row && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, other));
            }
        }
    };
    visit(start);
    for sense in [-1.0, 1.0] {
        let mut p = start;
        for _ in 0..steps {
            match rk4(t, p, sense * ds) {
                Some(q) if q != p && inside(grid, q) => p = q,
                _ => break,
            }
            visit(p);
        }
    }
    best.map(|(_, other)| other)
}

/// Trace each datum of `values` along `t` to the plane of `point` and `normal`.
pub fn trace_data(
    grid: &StructuredGrid3D,
    t: &(dyn Fn([f64; 3]) -> [f64; 3] + Sync),
    point: [f64; 3],
    normal: [f64; 3],
    values: &[[f64; 4]],
    rate: f64,
) -> Vec<DatumCheck> {
    let unit = unit_vector(normal);
    let mut data = map(values.len(), |row| {
        let [x, y, z, value] = values[row];
        let p = [x, y, z];
        // A path against `t` gives a positive length.
        let path_value = [-1.0, 1.0]
            .into_iter()
            .filter_map(|sense| length_to_plane(grid, t, point, unit, p, sense).map(|l| -sense * l))
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .map(|length| length * rate);
        DatumCheck {
            row,
            point: p,
            value,
            path_value,
            difference: path_value.map(|v| value - v),
            partner: None,
        }
    });
    // A datum with no path has the key -1, so it is last.
    let key = |d: &DatumCheck| d.difference.map_or(-1.0, f64::abs);
    data.sort_by(|a, b| key(b).total_cmp(&key(a)));
    let partners = map(data.len().min(PARTNERS), |i| {
        nearest_to_streamline(grid, t, values, data[i].row)
    });
    for (datum, partner) in data.iter_mut().zip(partners) {
        datum.partner = partner;
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> StructuredGrid3D {
        StructuredGrid3D::new([0.0; 3], [21; 3], [1.0; 3])
    }

    fn along_x(_: [f64; 3]) -> [f64; 3] {
        [1.0, 0.0, 0.0]
    }

    #[test]
    fn constant_direction_connects_all_nodes_and_gives_exact_paths() {
        let (point, normal) = ([10.0; 3], [1.0, 0.2, 0.0]);
        let flags = flag_nodes(&grid(), &along_x, point, normal);
        assert_eq!(flags.len(), 21 * 21 * 21);
        assert!(flags.iter().all(|&f| f == NodeFlag::Connected));

        let values = [[3.5, 5.0, 7.0, 0.0], [17.25, 15.0, 2.0, 0.0]];
        let data = trace_data(&grid(), &along_x, point, normal, &values, 2.0);
        for d in data {
            let p = values[d.row];
            let exact = (p[0] - (10.0 - 0.2 * (p[1] - 10.0))) * 2.0;
            let path = d.path_value.unwrap();
            assert!((path - exact).abs() < 1e-9, "{path} {exact}");
            assert!((d.difference.unwrap() + exact).abs() < 1e-9);
            assert_eq!(d.partner, Some(1 - d.row));
        }
    }

    #[test]
    fn hole_of_nan_disconnects_the_nodes_behind_it() {
        let t = |p: [f64; 3]| {
            let hole = (13.0..=15.0).contains(&p[0])
                && (8.0..=12.0).contains(&p[1])
                && (8.0..=12.0).contains(&p[2]);
            if hole { [f64::NAN; 3] } else { [1.0, 0.0, 0.0] }
        };
        let flags = flag_nodes(&grid(), &t, [10.5, 0.0, 0.0], [1.0, 0.0, 0.0]);
        let at = |i, j, k| flags[grid().index(i, j, k)];
        assert_eq!(at(14, 10, 10), NodeFlag::Undefined);
        assert_eq!(at(18, 10, 10), NodeFlag::Unconnected);
        assert_eq!(at(12, 10, 10), NodeFlag::Connected);
        assert_eq!(at(18, 2, 10), NodeFlag::Connected);

        let values = [[18.0, 10.0, 10.0, 7.5]];
        let data = trace_data(&grid(), &t, [10.5, 0.0, 0.0], [1.0, 0.0, 0.0], &values, 1.0);
        assert_eq!(data[0].path_value, None);
        assert_eq!(data[0].difference, None);
    }

    fn circular(p: [f64; 3]) -> [f64; 3] {
        let (x, y) = (p[0] - 10.0, p[1] - 10.0);
        let r = x.hypot(y);
        [-y / r, x / r, 0.0]
    }

    /// The largest radius up to which all nodes from 1.5 cells are `Closed`.
    fn closed_radius(flags: &[NodeFlag]) -> f64 {
        (0..flags.len())
            .filter(|&n| flags[n] != NodeFlag::Closed)
            .map(|n| {
                let (i, j, _) = grid().node_ijk(n);
                (i as f64 - 10.0).hypot(j as f64 - 10.0)
            })
            .filter(|&r| r >= 1.5)
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn circular_direction_is_closed() {
        // The plane crosses each loop two times. It is on a node plane, then between two.
        for x in [10.0, 10.5] {
            let flags = flag_nodes(&grid(), &circular, [x, 10.0, 0.0], [1.0, 0.0, 0.0]);
            assert_eq!(flags[grid().index(10, 10, 5)], NodeFlag::Undefined);
            let radius = closed_radius(&flags);
            assert!(radius > 7.0, "x = {x}: {radius}");
        }
    }

    #[test]
    fn closed_loops_that_miss_the_surface_are_closed() {
        let flags = flag_nodes(&grid(), &circular, [100.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        for (i, j) in [(12, 10), (10, 12), (10, 8), (8, 10), (9, 9), (11, 11)] {
            assert_eq!(flags[grid().index(i, j, 5)], NodeFlag::Closed, "{i} {j}");
        }
    }

    #[test]
    fn start_surface_on_a_box_face() {
        let flat = StructuredGrid3D::new([0.0; 3], [21, 21, 3], [1.0; 3]);
        for x in [0.0, 20.0] {
            for sign in [1.0, -1.0] {
                let flags = flag_nodes(&flat, &along_x, [x, 0.0, 0.0], [sign, 0.0, 0.0]);
                let bad = flags.iter().filter(|&&f| f != NodeFlag::Connected).count();
                assert_eq!(bad, 0, "x = {x}, normal {sign}");
            }
        }
    }

    #[test]
    fn small_outward_component_does_not_disconnect_the_border() {
        let grid = StructuredGrid3D::new([0.0; 3], [13, 7, 13], [1.0; 3]);
        let unconnected = |tilt: f64| {
            let t = move |_| [tilt, 1.0, tilt];
            let flags = flag_nodes(&grid, &t, [0.0, 3.0, 0.0], [0.0, 1.0, 0.0]);
            flags
                .iter()
                .filter(|&&f| f == NodeFlag::Unconnected)
                .count()
        };
        assert_eq!(unconnected(1e-6), 0);
        assert_eq!(unconnected(5e-3), 0);
        assert!(unconnected(0.2) > 0);
    }

    #[test]
    fn oblique_plane_gives_no_closed_node() {
        let flat = StructuredGrid3D::new([0.0; 3], [21, 21, 3], [1.0; 3]);
        for (slope, point, normal) in [
            (0.5, [10.0, 20.0, 0.0], [-1.0, 1.2, 0.0]),
            (0.3, [10.5, 10.0, 0.0], [-0.1, 1.0, 0.0]),
        ] {
            let t = move |_| [1.0, slope, 0.0];
            let flags = flag_nodes(&flat, &t, point, normal);
            let count = |flag| flags.iter().filter(|&&f| f == flag).count();
            assert_eq!(count(NodeFlag::Closed), 0, "slope {slope}");
            assert!(count(NodeFlag::Connected) > 0, "slope {slope}");
        }
    }

    #[test]
    fn wrong_value_is_first() {
        let values = [
            [2.0, 3.0, 4.0, -8.0],
            [15.0, 6.0, 4.0, 5.0],
            [18.0, 9.0, 9.0, 1.0],
            [30.0, 0.0, 0.0, 0.0],
        ];
        let data = trace_data(
            &grid(),
            &along_x,
            [10.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            &values,
            1.0,
        );
        assert_eq!(data[0].row, 2);
        assert!((data[0].difference.unwrap() + 7.0).abs() < 1e-9);
        // A datum outside the box has no path. It is last.
        assert_eq!(data[3].row, 3);
        assert_eq!(data[3].path_value, None);
    }
}
