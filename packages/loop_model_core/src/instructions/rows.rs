//! The data rows and the weights of a build job.
//!
//! Call [`data_tables`] first. Then call [`grid_inputs`] (FDI) or [`mesh_inputs`] (PLI, P2).

use crate::data::PreparedData;
use crate::error::ModelError;
use crate::model::build::{Data, Inputs, Pairs, Rows, Table};
use loop_common_core::error::CoreError;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::transform::RigidTransform;

/// A vector with a smaller norm (world frame) is excluded, as in Python.
const MIN_NORM: f64 = 1e-14;
/// The largest number of inequality pair rows.
const MAX_PAIR_ROWS: u128 = 100_000;

/// The weights of the data families (the recipe settings).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DataWeights {
    pub cpw: f64,
    pub npw: f64,
    pub gpw: f64,
    pub tpw: f64,
    pub ipw: f64,
}

fn error(feature: &str, reason: impl Into<String>) -> ModelError {
    ModelError::Instructions {
        feature: feature.to_string(),
        reason: reason.into(),
    }
}

/// Return an empty list with space for `n` items.
fn reserve<T>(n: usize) -> Result<Vec<T>, ModelError> {
    let mut list = Vec::new();
    list.try_reserve_exact(n)
        .map_err(|_| CoreError::OutOfMemory {
            requested_bytes: (n as u64).saturating_mul(size_of::<T>() as u64),
        })?;
    Ok(list)
}

/// Make a table from the data rows `0..rows`. `row` returns `None` for a data row that is not
/// in the table. The function calls `row` two times for each data row.
fn table<const N: usize>(
    rows: usize,
    mut row: impl FnMut(usize) -> Result<Option<[f64; N]>, ModelError>,
) -> Result<Table, ModelError> {
    let mut n = 0;
    for i in 0..rows {
        n += usize::from(row(i)?.is_some());
    }
    let mut values = reserve(n * N)?;
    for i in 0..rows {
        if let Some(r) = row(i)? {
            values.extend(r);
        }
    }
    Ok(Table { cols: N, values })
}

fn finite(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite())
}

/// Make the data tables of a feature, in the local frame, in the row order of `data`. All
/// gradient rows become normal rows. See [`data_tables_with`]. Also return the number of excluded data rows: rows that
/// are not finite, have a short vector or have a weight of 0. A row with a weight of 0 stays
/// in its table, but no selection takes it.
///
/// A weight that is not finite is 1. An inequality or pair row that is not valid gives an
/// `Instructions` error.
pub(crate) fn data_tables(
    feature: &str,
    data: &PreparedData,
    frame: Option<&RigidTransform>,
) -> Result<(Data, usize), ModelError> {
    data_tables_with(feature, data, frame, false)
}

/// Make the data tables as [`data_tables`] does. If `gradient_table`, a row with a gradient
/// goes to the gradient table and a row with a normal goes to the normal table (a fault).
pub(crate) fn data_tables_with(
    feature: &str,
    data: &PreparedData,
    frame: Option<&RigidTransform>,
    gradient_table: bool,
) -> Result<(Data, usize), ModelError> {
    let column = |name: &str| -> &[f64] {
        data.columns
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(&[], |(_, values)| values)
    };
    let at = |values: &[f64], i: usize| values.get(i).copied().unwrap_or(f64::NAN);
    let xyz = ["X", "Y", "Z"].map(column);
    let [g, n, t] =
        [["gx", "gy", "gz"], ["nx", "ny", "nz"], ["tx", "ty", "tz"]].map(|names| names.map(column));
    let [val, interface, l, u, pair_id, w] =
        ["val", "interface", "l", "u", "pair_id", "w"].map(column);
    let chain = column("chain");

    let point = |i: usize| xyz.map(|c| at(c, i));
    let local = |p| frame.map_or(p, |f| f.to_local(p));
    let weight = |i: usize| Some(at(w, i)).filter(|w| w.is_finite()).unwrap_or(1.0);
    let vector = |columns: [&[f64]; 3], i: usize| {
        let v = columns.map(|c| at(c, i));
        v.iter().all(|c| !c.is_nan()).then_some(v)
    };

    let mut excluded: Vec<bool> = reserve(data.rows)?;
    excluded.resize(data.rows, false);

    // A value or interface row: x y z v w.
    let mut scalar = |values: &[f64], weighted: bool| {
        table(data.rows, |i| {
            let (p, v) = (point(i), at(values, i));
            if v.is_nan() {
                return Ok(None);
            }
            if !finite(&p) || !v.is_finite() {
                excluded[i] = true;
                return Ok(None);
            }
            // The interface selection uses `ipw`, not the weight of the row.
            excluded[i] |= weighted && weight(i) == 0.0;
            let [x, y, z] = local(p);
            Ok(Some([x, y, z, v, weight(i)]))
        })
    };
    let value = scalar(val, true)?;
    let interface = scalar(interface, false)?;

    let mut vectors = |of_row: &dyn Fn(usize) -> Option<[f64; 3]>| {
        table(data.rows, |i| {
            let Some(v) = of_row(i) else {
                return Ok(None);
            };
            let p = point(i);
            let norm = v.iter().map(|c| c * c).sum::<f64>().sqrt();
            if !finite(&p) || !finite(&v) || norm < MIN_NORM {
                excluded[i] = true;
                return Ok(None);
            }
            excluded[i] |= weight(i) == 0.0;
            let [x, y, z] = local(p);
            let [vx, vy, vz] = frame.map_or(v, |f| f.vector_to_local(v));
            Ok(Some([x, y, z, vx, vy, vz, weight(i)]))
        })
    };
    // The gradient of a row replaces its normal, unless the gradient has its own table.
    let (normal, gradient) = if gradient_table {
        let normal = vectors(&|i| vector(n, i))?;
        (normal, vectors(&|i| vector(g, i))?)
    } else {
        let normal = vectors(&|i| vector(g, i).or_else(|| vector(n, i)))?;
        let gradient = Table {
            cols: 7,
            values: Vec::new(),
        };
        (normal, gradient)
    };
    let tangent = vectors(&|i| vector(t, i))?;

    // The local position of a row of an inequality family.
    let member = |i: usize, kind: &str| {
        let p = point(i);
        if finite(&p) {
            Ok(local(p))
        } else {
            let reason = format!("{kind} data row {i}: the position is not finite");
            Err(error(feature, reason))
        }
    };
    let inequality = table(data.rows, |i| {
        let (l, u) = (at(l, i), at(u, i));
        if l.is_nan() || u.is_nan() {
            return Ok(None);
        }
        let [x, y, z] = member(i, "inequality")?;
        if !finite(&[l, u]) || l >= u {
            let reason = format!("inequality data row {i}: the bounds {l}, {u} are not valid");
            return Err(error(feature, reason));
        }
        Ok(Some([x, y, z, l, u]))
    })?;
    let inequality_pairs = table(data.rows, |i| {
        let id = at(pair_id, i);
        if id.is_nan() {
            return Ok(None);
        }
        let [x, y, z] = member(i, "inequality pair")?;
        if !id.is_finite() {
            let reason = format!("inequality pair data row {i}: the pair id is not finite");
            return Err(error(feature, reason));
        }
        // A chain flag that is absent or not 1 is 0.
        let chain = f64::from(u8::from(at(chain, i) == 1.0));
        Ok(Some([x, y, z, id, chain]))
    })?;

    let tables = Data {
        value,
        gradient,
        normal,
        tangent,
        interface,
        inequality,
        inequality_pairs,
    };
    Ok((tables, excluded.into_iter().filter(|&e| e).count()))
}

/// Return the rows of a table. A table with no column has no row.
fn rows_of(t: &Table) -> std::slice::ChunksExact<'_, f64> {
    t.values.chunks_exact(t.cols.max(1))
}

fn all_tables(data: &Data) -> [&Table; 7] {
    [
        &data.value,
        &data.gradient,
        &data.normal,
        &data.tangent,
        &data.interface,
        &data.inequality,
        &data.inequality_pairs,
    ]
}

/// Check that the data has at least one row.
fn check_not_empty(feature: &str, data: &Data) -> Result<(), ModelError> {
    if all_tables(data).iter().all(|t| t.values.is_empty()) {
        return Err(error(feature, "no data"));
    }
    Ok(())
}

/// Return true if the point of a row is in the grid (the border included).
fn inside(row: &[f64], grid: &StructuredGrid3D) -> bool {
    (0..3).all(|k| {
        let cells = grid.nsteps[k].saturating_sub(1);
        let end = grid.origin[k] + grid.step_vector[k] * cells as f64;
        (grid.origin[k]..=end).contains(&row[k])
    })
}

/// Select the rows of a point family. The weight of a row is `|scale * w|`, where `w` is the
/// last column. A weight of 0 does not select the row.
fn select(t: &Table, scale: f64) -> Result<Rows, ModelError> {
    let n = rows_of(t).len();
    let mut out = Rows {
        rows: reserve(n)?,
        weights: reserve(n)?,
    };
    for (i, row) in rows_of(t).enumerate() {
        let weight = (scale * row[row.len() - 1]).abs();
        if weight.is_finite() && weight != 0.0 {
            out.rows.push(i);
            out.weights.push(weight);
        }
    }
    Ok(out)
}

/// Select the interface rows: the rows with an id that two or more rows have.
fn select_interface(t: &Table, ipw: f64) -> Result<Option<(Vec<usize>, f64)>, ModelError> {
    if !ipw.is_finite() || ipw == 0.0 {
        return Ok(None);
    }
    let id = |row: &[f64]| row[3] + 0.0; // -0 and 0 are one id
    let n = rows_of(t).len();
    let mut ids = reserve(n)?;
    ids.extend(rows_of(t).map(id));
    ids.sort_unstable_by(f64::total_cmp);
    let mut rows = reserve(n)?;
    for (i, row) in rows_of(t).enumerate() {
        let first = ids.partition_point(|v| v.total_cmp(&id(row)).is_lt());
        if ids.get(first + 1) == Some(&id(row)) {
            rows.push(i);
        }
    }
    Ok((!rows.is_empty()).then(|| (rows, ipw.abs())))
}

/// Make the pair bounds. A row with the chain flag 0 follows the rule of all pairs: for each
/// two ids `a < b`, each row of `a` with each row of `b`. The rows with the chain flag 1 follow
/// the chain rule: for each id and the next id, each row of the id with the first row of the
/// next id, and the first row of the id with each row of the next id. The first row of a
/// pair has the lower id.
fn select_pairs(feature: &str, t: &Table) -> Result<Pairs, ModelError> {
    let id = |i: usize| t.values[i * t.cols + 3] + 0.0; // -0 and 0 are one id
    let chained = |i: usize| t.cols > 4 && t.values[i * t.cols + 4] == 1.0;
    let same = |&i: &usize, &j: &usize| id(i) == id(j);
    let count = rows_of(t).len();
    let mut order = reserve(count)?;
    order.extend(0..count);
    order.sort_unstable_by(|&i, &j| id(i).total_cmp(&id(j)).then(i.cmp(&j)));
    // Each list keeps the order of the ids.
    let mut all_pairs: Vec<usize> = reserve(count)?;
    let mut chain: Vec<usize> = reserve(count)?;
    for i in order {
        if chained(i) {
            chain.push(i);
        } else {
            all_pairs.push(i);
        }
    }

    // Count the pair rows before the allocation.
    let (mut total, mut before) = (0_u128, 0_u128);
    for group in all_pairs.chunk_by(same) {
        total += before * group.len() as u128;
        before += group.len() as u128;
    }
    if total > MAX_PAIR_ROWS {
        let reason =
            format!("inequality pair data gives {total} rows, the limit is {MAX_PAIR_ROWS}");
        return Err(error(feature, reason));
    }
    let mut chain_total = 0_usize;
    let mut last = None;
    for group in chain.chunk_by(same) {
        if let Some(previous) = last {
            chain_total += previous + group.len() - 1;
        }
        last = Some(group.len());
    }
    let n = total as usize + chain_total;
    let mut out = Pairs {
        a: reserve(n)?,
        b: reserve(n)?,
        lower: reserve(n)?,
        upper: reserve(n)?,
        weights: reserve(n)?,
    };
    let mut rest = all_pairs.as_slice();
    for group_a in all_pairs.chunk_by(same) {
        rest = &rest[group_a.len()..];
        for group_b in rest.chunk_by(same) {
            for &a in group_a {
                for &b in group_b {
                    out.a.push(a);
                    out.b.push(b);
                }
            }
        }
    }
    let mut groups = chain.chunk_by(same);
    if let Some(mut group_a) = groups.next() {
        for group_b in groups {
            for &a in group_a {
                out.a.push(a);
                out.b.push(group_b[0]);
            }
            for &b in &group_b[1..] {
                out.a.push(group_a[0]);
                out.b.push(b);
            }
            group_a = group_b;
        }
    }
    out.lower.resize(n, f64::NEG_INFINITY);
    out.upper.resize(n, f64::EPSILON);
    out.weights.resize(n, 1.0);
    Ok(out)
}

/// Return inputs with no selection, no regulariser, no ridge factor and no setting.
fn empty_inputs() -> Inputs {
    Inputs {
        value: Rows::default(),
        gradient: Rows::default(),
        normal: Rows::default(),
        tangent: Rows::default(),
        interface: None,
        value_bound: Rows::default(),
        pair_bound: Pairs::default(),
        regularisation: [0.0; 6],
        border: [0.0; 3],
        directional: Vec::new(),
        ridge_factor: None,
        settings: Vec::new(),
    }
}

/// Make the selections, the regulariser and the border weights of a grid (FDI) job. `grid` is
/// in the local frame of `data`. The caller sets `ridge_factor` and `settings`.
///
/// No row, or no row in the grid, gives an error "no data", but not with `allow_empty` (a
/// distance job has other rows). More than 100 000 pair rows also give an error.
pub(crate) fn grid_inputs(
    feature: &str,
    data: &Data,
    grid: &StructuredGrid3D,
    weights: &DataWeights,
    regularisation: f64,
    allow_empty: bool,
) -> Result<Inputs, ModelError> {
    if !allow_empty {
        check_not_empty(feature, data)?;
    }
    if !allow_empty
        && !all_tables(data)
            .iter()
            .any(|t| rows_of(t).any(|row| inside(row, grid)))
    {
        return Err(error(feature, "no data in the grid"));
    }
    let bounds = rows_of(&data.inequality).len();
    let mut value_bound = Rows {
        rows: reserve(bounds)?,
        weights: reserve(bounds)?,
    };
    value_bound.rows.extend(0..bounds);
    value_bound.weights.resize(bounds, 1.0);
    let (full, mixed) = (regularisation, regularisation / 4.0);
    Ok(Inputs {
        value: select(&data.value, weights.cpw)?,
        gradient: select(&data.gradient, weights.gpw)?,
        normal: select(&data.normal, weights.npw / 3.0)?,
        tangent: select(&data.tangent, weights.tpw)?,
        interface: select_interface(&data.interface, weights.ipw)?,
        value_bound,
        pair_bound: select_pairs(feature, &data.inequality_pairs)?,
        regularisation: [full, full, full, mixed, mixed, mixed],
        border: [1.0; 3],
        ..empty_inputs()
    })
}

/// Make the inputs of a mesh (PLI, P2) job: no selection, no regulariser and no border. The
/// caller sets `ridge_factor` and `settings`.
///
/// An interface or inequality row, or no row without `allow_empty`, gives an error.
pub(crate) fn mesh_inputs(
    feature: &str,
    data: &Data,
    allow_empty: bool,
) -> Result<Inputs, ModelError> {
    for (t, kind) in [
        (&data.interface, "interface"),
        (&data.inequality, "inequality"),
        (&data.inequality_pairs, "inequality pair"),
    ] {
        if !t.values.is_empty() {
            let reason = format!("a mesh method cannot use {kind} data");
            return Err(error(feature, reason));
        }
    }
    if !allow_empty {
        check_not_empty(feature, data)?;
    }
    Ok(empty_inputs())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAN: f64 = f64::NAN;
    const INF: f64 = f64::INFINITY;
    const WEIGHTS: DataWeights = DataWeights {
        cpw: 2.0,
        npw: 9.0,
        gpw: 5.0,
        tpw: 4.0,
        ipw: -3.0,
    };

    type Row = Vec<(&'static str, f64)>;

    /// Make prepared data. A column that a row does not name is NaN.
    fn prepared(rows: &[Row]) -> PreparedData {
        let names = "X Y Z val gx gy gz nx ny nz tx ty tz interface l u pair_id chain w";
        let columns = names
            .split(' ')
            .map(|name| {
                let values = rows
                    .iter()
                    .map(|row| row.iter().find(|c| c.0 == name).map_or(NAN, |c| c.1))
                    .collect();
                (name, values)
            })
            .collect();
        PreparedData {
            rows: rows.len(),
            columns,
        }
    }

    /// A row at the point `(1, 2, z)` with more columns.
    fn at(z: f64, more: &[(&'static str, f64)]) -> Row {
        [&[("X", 1.0), ("Y", 2.0), ("Z", z)], more].concat()
    }

    /// The columns of a vector of the family `g`, `n` or `t`.
    fn vector(family: char, v: [f64; 3]) -> Row {
        let names = match family {
            'g' => ["gx", "gy", "gz"],
            'n' => ["nx", "ny", "nz"],
            _ => ["tx", "ty", "tz"],
        };
        names.into_iter().zip(v).collect()
    }

    fn tables(rows: &[Row]) -> Result<(Data, usize), ModelError> {
        data_tables("a", &prepared(rows), None)
    }

    fn inputs(data: &Data) -> Result<Inputs, ModelError> {
        let grid = StructuredGrid3D::new([0.0; 3], [11; 3], [1.0; 3]);
        grid_inputs("a", data, &grid, &WEIGHTS, 2.0, false)
    }

    fn reason<T>(result: Result<T, ModelError>) -> String {
        match result {
            Err(ModelError::Instructions { reason, .. }) => reason,
            _ => panic!("not an instructions error"),
        }
    }

    #[test]
    fn point_families() {
        let mut both = vector('g', [0.0, 2.0, 0.0]);
        both.extend(vector('n', [1.0, 0.0, 0.0]));
        let mut tangent = vector('t', [1.0, 0.0, 0.0]);
        tangent.push(("w", -7.0));
        let (data, excluded) = tables(&[
            at(3.0, &[("val", 5.0), ("w", 2.0)]),
            at(4.0, &vector('n', [0.0, 0.0, 1.0])),
            // The gradient replaces the normal.
            at(5.0, &both),
            at(6.0, &tangent),
        ])
        .expect("tables");
        assert_eq!(excluded, 0);
        assert_eq!(data.value.values, [1.0, 2.0, 3.0, 5.0, 2.0]);
        assert_eq!(
            data.normal.values,
            [
                1.0, 2.0, 4.0, 0.0, 0.0, 1.0, 1.0, //
                1.0, 2.0, 5.0, 0.0, 2.0, 0.0, 1.0
            ]
        );
        assert!(data.gradient.values.is_empty());
        assert_eq!(data.tangent.values, [1.0, 2.0, 6.0, 1.0, 0.0, 0.0, -7.0]);

        let i = inputs(&data).expect("inputs");
        assert_eq!((i.value.rows, i.value.weights), (vec![0], vec![4.0]));
        assert_eq!(i.normal.rows, [0, 1]);
        assert_eq!(i.normal.weights, [3.0, 3.0]);
        assert_eq!((i.tangent.rows, i.tangent.weights), (vec![0], vec![28.0]));
        assert!(i.gradient.rows.is_empty() && i.interface.is_none());
        assert_eq!(i.regularisation, [2.0, 2.0, 2.0, 0.5, 0.5, 0.5]);
        assert_eq!(i.border, [1.0; 3]);
    }

    #[test]
    fn local_frame() {
        // A quarter turn about the z axis.
        let rotation = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let frame = RigidTransform::new([1.0, 1.0, 1.0], rotation).expect("frame");
        let rows = [at(3.0, &vector('t', [1.0, 0.0, 0.0]))];
        let (data, _) = data_tables("a", &prepared(&rows), Some(&frame)).expect("tables");
        assert_eq!(data.tangent.values, [1.0, 0.0, 2.0, 0.0, -1.0, 0.0, 1.0]);
    }

    #[test]
    fn rows_not_finite_and_short_vectors_are_excluded() {
        let mut two_families = vector('t', [0.0; 3]);
        two_families.push(("val", INF));
        let mut no_member = vector('n', [NAN, 0.0, 1.0]);
        no_member.push(("u", 1.0));
        let (data, excluded) = tables(&[
            at(1.0, &[("val", INF)]),
            vec![("Y", 2.0), ("Z", 1.0), ("val", 1.0)],
            at(2.0, &[("interface", INF)]),
            at(3.0, &vector('g', [INF, 0.0, 1.0])),
            at(4.0, &vector('n', [0.0, 0.0, 0.999e-14])),
            at(5.0, &vector('t', [0.0; 3])),
            // Not in a family: not an excluded row.
            at(6.0, &no_member),
            // The limit stays.
            at(7.0, &vector('t', [0.0, 0.0, 1e-14])),
            // One excluded row with two excluded families.
            at(8.0, &two_families),
        ])
        .expect("tables");
        assert_eq!(excluded, 7);
        assert!(data.value.values.is_empty() && data.interface.values.is_empty());
        assert!(data.normal.values.is_empty() && data.inequality.values.is_empty());
        assert_eq!(data.tangent.values.len(), 7);
    }

    #[test]
    fn weights_zero_and_not_finite() {
        let rows = [NAN, INF, -INF, 0.0, -2.0].map(|w| at(1.0, &[("val", 1.0), ("w", w)]));
        let (data, excluded) = tables(&rows).expect("tables");
        assert_eq!(excluded, 1);
        let stored: Vec<f64> = data.value.values.chunks(5).map(|r| r[4]).collect();
        assert_eq!(stored, [1.0, 1.0, 1.0, 0.0, -2.0]);
        let i = inputs(&data).expect("inputs");
        assert_eq!(i.value.rows, [0, 1, 2, 4]);
        assert_eq!(i.value.weights, [2.0, 2.0, 2.0, 4.0]);
    }

    #[test]
    fn interface_family() {
        let rows = [1.0, 2.0, 1.0, 1.0].map(|id| at(1.0, &[("interface", id), ("w", 0.0)]));
        let (data, excluded) = tables(&rows).expect("tables");
        assert_eq!((rows_of(&data.interface).len(), excluded), (4, 0));
        let i = inputs(&data).expect("inputs");
        assert_eq!(i.interface, Some((vec![0, 2, 3], 3.0)));
        assert_eq!(select_interface(&data.interface, 0.0).expect("ipw 0"), None);
    }

    #[test]
    fn inequality_family() {
        let (data, excluded) = tables(&[
            at(1.0, &[("l", 0.0), ("u", 1.0)]),
            at(2.0, &[("u", 1.0)]),
            at(3.0, &[("l", -5.0), ("u", 5.0)]),
        ])
        .expect("tables");
        assert_eq!(excluded, 0);
        assert_eq!(
            data.inequality.values,
            [1.0, 2.0, 1.0, 0.0, 1.0, 1.0, 2.0, 3.0, -5.0, 5.0]
        );
        let i = inputs(&data).expect("inputs");
        assert_eq!(i.value_bound.rows, [0, 1]);
        assert_eq!(i.value_bound.weights, [1.0, 1.0]);
    }

    #[test]
    fn pair_family_and_its_limit() {
        let rows = [1.0, 2.0, 1.0, 3.0].map(|id| at(1.0, &[("pair_id", id)]));
        let (data, _) = tables(&rows).expect("tables");
        let p = inputs(&data).expect("inputs").pair_bound;
        assert_eq!(p.a, [0, 2, 0, 2, 1]);
        assert_eq!(p.b, [1, 1, 3, 3, 3]);
        assert_eq!(p.lower, [-INF; 5]);
        assert_eq!(p.upper, [f64::EPSILON; 5]);
        assert_eq!(p.weights, [1.0; 5]);

        let pairs = |a: usize, b: usize| {
            let rows: Vec<Row> = (0..a + b)
                .map(|i| at(1.0, &[("pair_id", if i < a { 1.0 } else { 2.0 })]))
                .collect();
            inputs(&tables(&rows).expect("tables").0)
        };
        let at_limit = pairs(400, 250).expect("at limit");
        assert_eq!(at_limit.pair_bound.a.len(), 100_000);
        assert!(reason(pairs(317, 317)).contains("pair"));
    }

    #[test]
    fn invalid_inequality_and_pair_rows_give_an_error() {
        let rows = [
            at(1.0, &[("l", 0.0), ("u", INF)]),
            at(1.0, &[("l", -INF), ("u", 0.0)]),
            at(1.0, &[("l", 1.0), ("u", 1.0)]),
            at(INF, &[("l", 0.0), ("u", 1.0)]),
            at(1.0, &[("pair_id", INF)]),
            vec![("X", 1.0), ("Z", 1.0), ("pair_id", 1.0)],
        ];
        for row in rows {
            assert!(reason(tables(std::slice::from_ref(&row))).contains("inequality"));
        }
    }

    #[test]
    fn mesh_inputs_and_their_errors() {
        let (data, _) = tables(&[at(1.0, &[("val", 1.0)])]).expect("tables");
        let i = mesh_inputs("a", &data, false).expect("inputs");
        assert!(i.value.rows.is_empty() && i.regularisation == [0.0; 6]);
        assert_eq!(i.border, [0.0; 3]);
        for (more, kind) in [
            (vec![("interface", 1.0)], "interface"),
            (vec![("l", 0.0), ("u", 1.0)], "inequality"),
            (vec![("pair_id", 1.0)], "pair"),
        ] {
            let (data, _) = tables(&[at(1.0, &more)]).expect("tables");
            assert!(reason(mesh_inputs("a", &data, false)).contains(kind));
        }
    }

    #[test]
    fn no_data() {
        let (empty, _) = tables(&[]).expect("tables");
        assert!(reason(inputs(&empty)).contains("no data"));
        assert!(reason(mesh_inputs("a", &empty, false)).contains("no data"));
        assert!(mesh_inputs("a", &empty, true).is_ok());
        let grid = StructuredGrid3D::new([0.0; 3], [11; 3], [1.0; 3]);
        assert!(grid_inputs("a", &empty, &grid, &WEIGHTS, 2.0, true).is_ok());
        let (outside, _) = tables(&[at(11.0, &[("val", 1.0)])]).expect("tables");
        assert!(reason(inputs(&outside)).contains("no data"));
        let (border, _) = tables(&[at(10.0, &[("val", 1.0)])]).expect("tables");
        assert!(inputs(&border).is_ok());
    }

    /// The pair rows as sorted `(a, b)` pairs.
    fn pair_list(p: &Pairs) -> Vec<(usize, usize)> {
        let mut list: Vec<(usize, usize)> = p.a.iter().copied().zip(p.b.iter().copied()).collect();
        list.sort_unstable();
        list
    }

    #[test]
    fn chain_pairs_each_id_with_the_next_id_only() {
        let rows =
            [0.0, 0.0, 1.0, 1.0, 2.0, 2.0].map(|id| at(1.0, &[("pair_id", id), ("chain", 1.0)]));
        let (data, _) = tables(&rows).expect("tables");
        let p = inputs(&data).expect("inputs").pair_bound;
        assert_eq!(
            pair_list(&p),
            [(0, 2), (0, 3), (1, 2), (2, 4), (2, 5), (3, 4)]
        );
        assert_eq!(p.lower, [-INF; 6]);
        assert_eq!(p.upper, [f64::EPSILON; 6]);
        assert_eq!(p.weights, [1.0; 6]);
    }

    #[test]
    fn chain_zero_keeps_the_rule_of_all_pairs() {
        let rows = [1.0, 2.0, 1.0, 3.0].map(|id| at(1.0, &[("pair_id", id), ("chain", 0.0)]));
        let (data, _) = tables(&rows).expect("tables");
        let p = inputs(&data).expect("inputs").pair_bound;
        assert_eq!(pair_list(&p), [(0, 1), (0, 3), (1, 3), (2, 1), (2, 3)]);
    }

    #[test]
    fn chain_count_is_linear_in_the_rows() {
        let rows: Vec<Row> = (0..15_000)
            .map(|i| at(1.0, &[("pair_id", (i / 5_000) as f64), ("chain", 1.0)]))
            .collect();
        let (data, _) = tables(&rows).expect("tables");
        let p = inputs(&data).expect("no limit error").pair_bound;
        assert!(p.a.len() < 30_000);
        assert!(!p.a.is_empty());
    }
}
