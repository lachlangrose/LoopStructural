//! Row types that the mesh methods share.

use crate::par::*;
use crate::settings::Settings;
use loop_common_core::report::DroppedCount;

/// Quadrature rule for the sample points in a tetrahedron.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SampleRule {
    /// One point at the centroid.
    Centroid,
    /// Four Gauss points.
    Gauss4,
}

/// One named family of rows, before `SparseProblem::add_rows`.
#[derive(Debug, Clone)]
pub(crate) struct RowBlock {
    pub(crate) name: String,
    pub(crate) width: usize,
    pub(crate) cols: Vec<usize>,
    pub(crate) coefs: Vec<f64>,
    pub(crate) rhs: Vec<f64>,
    pub(crate) weights: Vec<f64>,
}

/// One named family of bound rows `lower <= a . x <= upper`.
#[derive(Debug, Clone)]
pub(crate) struct BoundBlock {
    pub(crate) name: String,
    pub(crate) width: usize,
    pub(crate) cols: Vec<usize>,
    pub(crate) coefs: Vec<f64>,
    pub(crate) lower: Vec<f64>,
    pub(crate) upper: Vec<f64>,
}

/// All rows of a mesh problem and the messages from their assembly.
#[derive(Default)]
pub(crate) struct Assembly {
    pub(crate) blocks: Vec<RowBlock>,
    pub(crate) bounds: Vec<BoundBlock>,
    pub(crate) dropped: Vec<DroppedCount>,
    pub(crate) warnings: Vec<String>,
}

/// Settings of a mesh method.
#[derive(Debug, Clone)]
pub(crate) struct MeshSettings {
    pub(crate) solver: Settings,
    pub(crate) ridge_factor: Option<f64>,
    pub(crate) regularisation: f64,
    pub(crate) steepness_weight: f64,
    pub(crate) sample_rule: SampleRule,
}

impl Default for MeshSettings {
    fn default() -> Self {
        MeshSettings {
            solver: Settings::default(),
            ridge_factor: None,
            regularisation: 0.1,
            steepness_weight: 0.01,
            sample_rule: SampleRule::Gauss4,
        }
    }
}

/// One row with at most 20 entries.
pub(crate) struct Row {
    n: usize,
    cols: [usize; 20],
    coefs: [f64; 20],
    rhs: f64,
    w: f64,
}

impl Row {
    /// Join the parts (node indices and their coefficients) into one row.
    pub(crate) fn new(parts: &[(&[u32], &[f64])], rhs: f64, w: f64) -> Row {
        let mut r = Row {
            n: 0,
            cols: [0; 20],
            coefs: [0.0; 20],
            rhs,
            w,
        };
        for (nodes, coefs) in parts {
            for (&c, &a) in nodes.iter().zip(*coefs) {
                r.cols[r.n] = c as usize;
                r.coefs[r.n] = a;
                r.n += 1;
            }
        }
        r
    }
}

/// Make a block of rows. None: no rows.
pub(crate) fn block(
    name: &str,
    width: usize,
    rows: impl IntoIterator<Item = Row>,
) -> Option<RowBlock> {
    let mut b = RowBlock {
        name: name.to_string(),
        width,
        cols: vec![],
        coefs: vec![],
        rhs: vec![],
        weights: vec![],
    };
    for r in rows {
        b.cols.extend_from_slice(&r.cols[..r.n]);
        b.coefs.extend_from_slice(&r.coefs[..r.n]);
        b.rhs.push(r.rhs);
        b.weights.push(r.w);
    }
    (!b.rhs.is_empty()).then_some(b)
}

/// Return the dot product of `v` with the gradient of each of the first `width` shape functions.
pub(crate) fn contract(d: &[[f64; 3]; 10], v: [f64; 3], width: usize) -> [f64; 10] {
    let mut a = [0.0; 10];
    for (a, d) in a.iter_mut().zip(d).take(width) {
        *a = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
    }
    a
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Return the strike and dip vectors of the plane with normal `n`. Each has the length of `n`.
pub(crate) fn strike_dip(n: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let len = norm(n);
    let u = n.map(|x| x / len);
    let strike = (-u[1].atan2(u[0])).to_degrees().to_radians();
    let s = [(-strike).sin(), -(-strike).cos(), 0.0];
    let s = s.map(|x| x / norm(s));
    let d = [
        s[1] * u[2] - s[2] * u[1],
        s[2] * u[0] - s[0] * u[2],
        s[0] * u[1] - s[1] * u[0],
    ];
    let dn = norm(d);
    (s.map(|x| x * len), d.map(|x| x / dn * len))
}

/// Map `f` over `0..n` and keep the order. Use the thread pool with the feature `parallel`.
pub(crate) fn par_map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
    (0..n)
        .into_par_iter()
        .with_min_len(crate::PAR_MIN_LEN)
        .map(f)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    #[test]
    fn block_of_no_rows_is_none() {
        assert!(block("a", 4, Vec::<Row>::new()).is_none());
    }

    #[test]
    fn block_joins_rows() {
        let row = Row::new(&[(&[1, 2], &[3.0, 4.0]), (&[5], &[6.0])], 7.0, 8.0);
        let b = block("a", 3, [row]).unwrap();
        assert_eq!((b.name.as_str(), b.width), ("a", 3));
        assert_eq!(b.cols, [1, 2, 5]);
        assert_eq!(b.coefs, [3.0, 4.0, 6.0]);
        assert_eq!((b.rhs, b.weights), (vec![7.0], vec![8.0]));
    }

    #[test]
    fn contract_is_the_dot_product_of_each_gradient() {
        let mut d = [[0.0; 3]; 10];
        d[0] = [1.0, 2.0, 3.0];
        d[3] = [-1.0, 0.0, 1.0];
        d[4] = [9.0, 9.0, 9.0];
        let a = contract(&d, [4.0, 5.0, 6.0], 4);
        assert_eq!(a, [32.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn strike_dip_gives_orthogonal_vectors() {
        let n = [0.0, 0.0, 1.0];
        let (s, d) = strike_dip(n);
        assert!(dot(s, n).abs() < 1e-12);
        assert!(dot(d, n).abs() < 1e-12);
        assert!(dot(s, d).abs() < 1e-12);
        assert!((dot(s, s) - 1.0).abs() < 1e-12);
        assert!((dot(d, d) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn par_map_keeps_the_order() {
        let n = 5 * crate::PAR_MIN_LEN;
        let out = par_map(n, |i| 2 * i);
        assert_eq!(out, (0..n).map(|i| 2 * i).collect::<Vec<_>>());
    }

    #[test]
    fn default_settings() {
        let c = MeshSettings::default();
        assert_eq!(c.ridge_factor, None);
        assert_eq!((c.regularisation, c.steepness_weight), (0.1, 0.01));
        assert_eq!(c.sample_rule, SampleRule::Gauss4);
    }
}
