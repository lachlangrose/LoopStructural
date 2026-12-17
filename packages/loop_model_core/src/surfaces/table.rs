//! The case table of the marching cubes kernel.
//!
//! Corner c has the offset (c & 1, (c >> 1) & 1, (c >> 2) & 1) in (i, j, k). The 12 edges are
//! the 4 x edges, then the 4 y edges, then the 4 z edges (see `EDGE_CORNERS`).

/// The corner pair (lower corner, upper corner) of each of the 12 cell edges.
pub(crate) const EDGE_CORNERS: [[u8; 2]; 12] = [
    [0, 1],
    [2, 3],
    [4, 5],
    [6, 7],
    [0, 2],
    [1, 3],
    [4, 6],
    [5, 7],
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];

/// The triangles of each of the 256 cases of a cell.
///
/// Each item is one triangle given as 3 cell-edge numbers from 0 to 11. Bit c of the case is
/// set when corner c is "above" (its value is not less than the isovalue). Each triangle has
/// the order `(v1 - v0) x (v2 - v0)` that points to the "above" side.
pub(crate) struct CaseTable {
    cases: Vec<Vec<[u8; 3]>>,
}

/// Return the number of the edge that joins two corners.
fn edge_between(c: u8, d: u8) -> usize {
    let (lo, hi) = (c.min(d), c.max(d));
    EDGE_CORNERS
        .iter()
        .position(|e| e[0] == lo && e[1] == hi)
        .expect("two corners of a face share an edge")
}

/// Return the 6 faces as 4 corners in a cycle that is counter-clockwise seen from outside.
fn faces() -> Vec<[u8; 4]> {
    let bit = |c: u8, a: usize| (c >> a) & 1;
    let mut out = Vec::new();
    for a in 0..3usize {
        for side in 0..2u8 {
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            let corner = |du: u8, dv: u8| (side << a) | (du << u) | (dv << v);
            // With the axes (a, u, v) in cyclic order, u then v is counter-clockwise seen
            // from the positive side of axis a.
            let mut cyc = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
            if side == 0 {
                cyc.reverse();
            }
            debug_assert!(cyc.iter().all(|&c| bit(c, a) == side));
            out.push(cyc);
        }
    }
    out
}

impl CaseTable {
    /// Make the table. For each case, the crossed edges of each face are joined in directed
    /// segments (the "above" side is on the left, seen from outside the cell). On an
    /// ambiguous face (4 crossed edges), the "below" corners stay connected. The segments
    /// make closed loops. Each loop is a fan of triangles from its first vertex.
    pub(crate) fn new() -> Self {
        let faces = faces();
        let mut cases = Vec::with_capacity(256);
        for case in 0..256usize {
            let above = |c: u8| (case >> c) & 1 == 1;
            let mut next: [Option<usize>; 12] = [None; 12];
            for f in &faces {
                // Edge i of the face joins corner i and corner i + 1.
                let edge = |i: usize| edge_between(f[i], f[(i + 1) % 4]);
                let crossed: Vec<usize> = (0..4)
                    .filter(|&i| above(f[i]) != above(f[(i + 1) % 4]))
                    .collect();
                // An exit edge goes from "above" to "below" in the cycle.
                let exits: Vec<usize> = crossed.iter().copied().filter(|&i| above(f[i])).collect();
                let entries: Vec<usize> =
                    crossed.iter().copied().filter(|&i| !above(f[i])).collect();
                match crossed.len() {
                    2 => next[edge(exits[0])] = Some(edge(entries[0])),
                    4 => {
                        for &i in &exits {
                            next[edge(i)] = Some(edge((i + 3) % 4));
                        }
                    }
                    _ => {}
                }
            }
            let mut seen = [false; 12];
            let mut triangles = Vec::new();
            for start in 0..12 {
                if seen[start] || next[start].is_none() {
                    continue;
                }
                let mut ring = vec![start as u8];
                seen[start] = true;
                let mut at = next[start];
                while let Some(e) = at {
                    if e == start {
                        break;
                    }
                    seen[e] = true;
                    ring.push(e as u8);
                    at = next[e];
                }
                for w in 1..ring.len().saturating_sub(1) {
                    triangles.push([ring[0], ring[w], ring[w + 1]]);
                }
            }
            cases.push(triangles);
        }
        CaseTable { cases }
    }

    /// Return the triangles of a case (a number from 0 to 255).
    pub(crate) fn triangles(&self, case: u8) -> &[[u8; 3]] {
        &self.cases[case as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corner_point(c: u8) -> [f64; 3] {
        [(c & 1) as f64, ((c >> 1) & 1) as f64, ((c >> 2) & 1) as f64]
    }

    fn mid(e: u8) -> [f64; 3] {
        let [a, b] = EDGE_CORNERS[e as usize];
        let (p, q) = (corner_point(a), corner_point(b));
        [
            (p[0] + q[0]) / 2.0,
            (p[1] + q[1]) / 2.0,
            (p[2] + q[2]) / 2.0,
        ]
    }

    #[test]
    fn empty_and_full_cases_have_no_triangle() {
        let t = CaseTable::new();
        assert!(t.triangles(0).is_empty());
        assert!(t.triangles(255).is_empty());
        assert_eq!(t.triangles(1).len(), 1);
    }

    #[test]
    fn triangles_point_to_the_above_side() {
        let t = CaseTable::new();
        // The centroid direction is a reliable test for one corner on one side only.
        for case in (1..255u8).filter(|c| matches!(c.count_ones(), 1 | 7)) {
            let (mut sa, mut sb, mut na, mut nb) = ([0.0; 3], [0.0; 3], 0.0, 0.0);
            for c in 0..8u8 {
                let p = corner_point(c);
                let (s, n) = if (case >> c) & 1 == 1 {
                    (&mut sa, &mut na)
                } else {
                    (&mut sb, &mut nb)
                };
                for a in 0..3 {
                    s[a] += p[a];
                }
                *n += 1.0;
            }
            let dir: [f64; 3] = std::array::from_fn(|a| sa[a] / na - sb[a] / nb);
            let mut total = 0.0;
            for tri in t.triangles(case) {
                let [a, b, c] = tri.map(mid);
                let u: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
                let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
                let n = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                total += n[0] * dir[0] + n[1] * dir[1] + n[2] * dir[2];
            }
            assert!(total > 0.0, "case {case} points to the below side");
        }
    }
}
