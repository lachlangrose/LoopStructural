//! Reports of the observations that a group of a geological history uses.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::data::{DataTarget, PreparedData, RawTable};
use crate::error::ModelError;
use crate::history::{GroupMode, History, HistoryRecipe};

/// The value of an open bound of a boundary.
pub const OPEN_BOUND: f64 = 1.0e300;

/// The class of the method that builds a group.
// A stub until T017 and T018 use it.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MethodClass {
    /// The method works on a grid.
    Grid,
    /// The method works on a mesh.
    Mesh,
}

/// The report of the observations of one group.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupReport {
    /// The name of the group.
    pub group: String,
    /// The name of the function of the group.
    pub function: String,
    /// The mode of the group.
    pub mode: GroupMode,
    /// True when the mode was forced and not chosen from the data.
    pub forced: bool,
    /// The boundaries between the units of the group.
    pub boundaries: Vec<BoundaryReport>,
    /// The thicknesses of the units of the group.
    pub thicknesses: Vec<ThicknessReport>,
    /// The observations that the group does not use.
    pub excluded: Vec<ExcludedObservation>,
    /// The number of value rows that the group uses.
    pub value_rows: usize,
    /// The reason why the group cannot be built, if it cannot.
    pub blocked: Option<String>,
}

/// The report of one boundary between two units.
#[derive(Debug, Clone, PartialEq)]
pub struct BoundaryReport {
    /// The name of the unit below the boundary, if there is one.
    pub below: Option<String>,
    /// The name of the unit above the boundary, if there is one.
    pub above: Option<String>,
    /// The value of the field at the boundary.
    pub value: f64,
    /// The number of contacts on the boundary.
    pub contacts: usize,
    /// The spread of the field values of the contacts.
    pub spread: f64,
}

/// The report of the thickness of one unit.
#[derive(Debug, Clone, PartialEq)]
pub struct ThicknessReport {
    /// The name of the unit.
    pub unit: String,
    /// The number of thickness observations of the unit.
    pub count: usize,
    /// The median of the thickness observations.
    pub median: f64,
    /// The spread of the thickness observations.
    pub spread: f64,
    /// True when the build uses the thickness.
    pub used: bool,
}

/// An observation that a group does not use.
#[derive(Debug, Clone, PartialEq)]
pub struct ExcludedObservation {
    /// The table that holds the observation.
    pub table: DataTarget,
    /// The row of the observation in the table.
    pub row: usize,
    /// The name of the unit of the observation, if there is one.
    pub unit: Option<String>,
    /// The reason why the observation is not used.
    pub reason: String,
}

/// Make the rows of a group and the report of the group.
// A stub until T017 and T018 use it.
#[allow(dead_code)]
pub(crate) fn group_rows(
    _source: &HistoryRecipe,
    _history: &History,
    _tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    _group: &str,
    _method: MethodClass,
) -> Result<(PreparedData, GroupReport), ModelError> {
    Err(not_implemented())
}

/// Make the reports of the boundaries of a group from a field.
// A stub until T017 and T018 use it.
#[allow(dead_code)]
pub(crate) fn boundary_reports(
    _source: &HistoryRecipe,
    _history: &History,
    _tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    _group: &str,
    _field: &dyn Fn(&[[f64; 3]]) -> Vec<f64>,
) -> Result<Vec<BoundaryReport>, ModelError> {
    Err(not_implemented())
}

/// The error of a stub that has no body yet.
// A stub until T017 and T018 use it.
#[allow(dead_code)]
fn not_implemented() -> ModelError {
    ModelError::Recipe {
        path: String::new(),
        reason: "not implemented".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CellValue, RawColumn};
    use crate::history::resolve::resolve_history;

    type Tables = BTreeMap<DataTarget, Arc<RawTable>>;

    /// A source with the given history events (JSON text).
    fn source(history: &[String]) -> HistoryRecipe {
        let text = format!(
            r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{
            "bounding_box":{{"origin":[0,0,0],"maximum":[10,10,10],"nsteps":[5,5,5]}},
            "history":[{}]}}}}"#,
            history.join(",")
        );
        serde_json::from_str::<HistoryRecipe>(&text).expect("the test recipe is valid")
    }

    /// A unit event with an optional thickness and an optional group block (JSON text).
    fn unit(name: &str, thickness: Option<f64>, group: Option<&str>) -> String {
        let mut text = format!(r#"{{"kind":"unit","name":"{name}""#);
        if let Some(t) = thickness {
            text.push_str(&format!(r#","thickness":{t:?}"#));
        }
        if let Some(block) = group {
            text.push_str(&format!(r#","group":{block}"#));
        }
        text.push('}');
        text
    }

    fn unconformity() -> String {
        r#"{"kind":"unconformity","name":"u","type":"erode"}"#.to_string()
    }

    /// The groups `g0` (units `a` and `b`) and `g1` (units `c1` and `d1`).
    ///
    /// The boundaries of `g0` are 0, 10 and 30. The boundaries of `g1` are 0, 5 and NaN.
    /// `extra` is text for the group block of `g1`, for example `,"exclude":{...}`.
    fn two_groups(extra: &str) -> HistoryRecipe {
        source(&[
            unit("a", Some(10.0), Some(r#"{"name":"g0"}"#)),
            unit("b", Some(20.0), None),
            unconformity(),
            unit("c1", Some(5.0), Some(&format!(r#"{{"name":"g1"{extra}}}"#))),
            unit("d1", None, None),
        ])
    }

    /// One group `g0` with the units `a` and `b`. No unit has a thickness.
    fn one_group() -> HistoryRecipe {
        source(&[
            unit("a", None, Some(r#"{"name":"g0"}"#)),
            unit("b", None, None),
        ])
    }

    /// One row of a table.
    #[derive(Clone)]
    struct Row {
        unit: &'static str,
        kind: &'static str,
        p: [f64; 3],
        n: [f64; 3],
        val: f64,
        thickness: f64,
    }

    /// The position of the row at `index`.
    fn position(index: usize) -> [f64; 3] {
        let i = index as f64;
        [i, i + 10.0, i + 20.0]
    }

    /// Rows of `(unit, kind)`. The row at `index` has the position `position(index)`.
    fn rows(spec: &[(&'static str, &'static str)]) -> Vec<Row> {
        spec.iter()
            .enumerate()
            .map(|(i, &(unit, kind))| Row {
                unit,
                kind,
                p: position(i),
                n: [f64::NAN; 3],
                val: f64::NAN,
                thickness: f64::NAN,
            })
            .collect()
    }

    /// A table of the rows. A table of a unit has no `unit` column.
    fn table(rows: &[Row], with_unit: bool) -> RawTable {
        let text = |f: fn(&Row) -> &'static str| {
            RawColumn::Value(
                rows.iter()
                    .map(|r| CellValue::Text(f(r).to_string()))
                    .collect(),
            )
        };
        let number = |f: &dyn Fn(&Row) -> f64| RawColumn::Number(rows.iter().map(f).collect());
        let mut names = Vec::new();
        let mut columns = Vec::new();
        if with_unit {
            names.push("unit");
            columns.push(text(|r| r.unit));
        }
        names.push("kind");
        columns.push(text(|r| r.kind));
        for (name, column) in [
            ("X", number(&|r| r.p[0])),
            ("Y", number(&|r| r.p[1])),
            ("Z", number(&|r| r.p[2])),
            ("nx", number(&|r| r.n[0])),
            ("ny", number(&|r| r.n[1])),
            ("nz", number(&|r| r.n[2])),
            ("val", number(&|r| r.val)),
            ("thickness", number(&|r| r.thickness)),
        ] {
            names.push(name);
            columns.push(column);
        }
        RawTable {
            names: names.iter().map(|s| s.to_string()).collect(),
            columns,
        }
    }

    /// Tables with the model table of these rows.
    fn model_tables(rows: &[Row]) -> Tables {
        let mut tables = Tables::new();
        tables.insert(DataTarget::Model, Arc::new(table(rows, true)));
        tables
    }

    /// The history of a source.
    fn history_of(source: &HistoryRecipe, tables: &Tables) -> History {
        resolve_history(source, tables)
            .unwrap_or_else(|e| panic!("the test history resolves: {e:?}"))
            .history
    }

    /// The rows and the report of a group, or the panic of an error.
    fn run(
        source: &HistoryRecipe,
        tables: &Tables,
        group: &str,
        method: MethodClass,
    ) -> (PreparedData, GroupReport) {
        let history = history_of(source, tables);
        group_rows(source, &history, tables, group, method)
            .unwrap_or_else(|e| panic!("group_rows gives rows: {e:?}"))
    }

    /// One expected row of the prepared data. `src` is the row of the table.
    struct Expected {
        src: usize,
        n: [f64; 3],
        val: f64,
        l: f64,
        u: f64,
        interface: f64,
        pair_id: f64,
    }

    /// An expected row with no value but the position.
    fn expect(src: usize) -> Expected {
        Expected {
            src,
            n: [f64::NAN; 3],
            val: f64::NAN,
            l: f64::NAN,
            u: f64::NAN,
            interface: f64::NAN,
            pair_id: f64::NAN,
        }
    }

    /// The prepared data that is written by hand.
    ///
    /// `w` is 1, `coord` is 0 and `polarity` is 1. Other columns that are not given are NaN.
    fn prepared(expected: &[Expected]) -> PreparedData {
        let column = |name: &'static str, f: &dyn Fn(&Expected) -> f64| {
            (name, expected.iter().map(f).collect::<Vec<f64>>())
        };
        let nan = |name: &'static str| column(name, &|_| f64::NAN);
        PreparedData {
            rows: expected.len(),
            columns: vec![
                column("X", &|e| position(e.src)[0]),
                column("Y", &|e| position(e.src)[1]),
                column("Z", &|e| position(e.src)[2]),
                column("nx", &|e| e.n[0]),
                column("ny", &|e| e.n[1]),
                column("nz", &|e| e.n[2]),
                nan("tx"),
                nan("ty"),
                nan("tz"),
                nan("gx"),
                nan("gy"),
                nan("gz"),
                column("w", &|_| 1.0),
                column("val", &|e| e.val),
                column("coord", &|_| 0.0),
                column("interface", &|e| e.interface),
                column("polarity", &|_| 1.0),
                column("l", &|e| e.l),
                column("u", &|e| e.u),
                column("pair_id", &|e| e.pair_id),
            ],
        }
    }

    /// NaN is equal to NaN.
    fn same(a: f64, b: f64) -> bool {
        a == b || (a.is_nan() && b.is_nan())
    }

    /// The column `name` of the prepared data.
    fn column_of<'a>(data: &'a PreparedData, name: &str) -> &'a [f64] {
        data.columns
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_slice())
            .unwrap_or_else(|| panic!("the prepared data has the column {name}"))
    }

    /// Check that the prepared data has the rows and the columns of `expected`.
    fn assert_prepared(actual: &PreparedData, expected: &PreparedData) {
        assert_eq!(actual.rows, expected.rows, "the number of rows");
        for (name, values) in &expected.columns {
            let got = column_of(actual, name);
            assert_eq!(got.len(), values.len(), "the length of {name}");
            for (row, (a, e)) in got.iter().zip(values).enumerate() {
                assert!(same(*a, *e), "column {name}, row {row}: {a} is not {e}");
            }
        }
    }

    /// The excluded observation of a row of the model table.
    fn excluded_row(report: &GroupReport, row: usize) -> &ExcludedObservation {
        let found: Vec<_> = report
            .excluded
            .iter()
            .filter(|e| e.table == DataTarget::Model && e.row == row)
            .collect();
        assert_eq!(found.len(), 1, "one excluded entry for the row {row}");
        assert!(!found[0].reason.is_empty(), "the reason of the row {row}");
        found[0]
    }

    /// The rows of the model table of an exclusion case: `c1` top, `c1` base, `d1` inside.
    fn filter_rows() -> Vec<Row> {
        rows(&[("c1", "top"), ("c1", "base"), ("d1", "inside")])
    }

    #[test]
    fn values_mode_rows_of_each_kind() {
        let mut data = rows(&[
            ("a", "top"),
            ("a", "base"),
            ("a", "inside"),
            ("b", "top"),
            ("b", "orientation"),
            ("b", "thickness"),
            ("b", "value"),
            ("basement", "top"),
        ]);
        // The value of a top or a base row is not used.
        data[0].val = 99.0;
        data[1].val = 99.0;
        data[4].n = [0.0, 0.0, 1.0];
        data[5].thickness = 20.0;
        data[6].val = 2.5;
        let tables = model_tables(&data);
        let (rows, report) = run(&two_groups(""), &tables, "g0", MethodClass::Grid);
        let mut inside = expect(2);
        inside.l = 0.0;
        inside.u = 10.0;
        let mut top_a = expect(0);
        top_a.val = 10.0;
        let mut base_a = expect(1);
        base_a.val = 0.0;
        let mut top_b = expect(3);
        top_b.val = 30.0;
        let mut orientation = expect(4);
        orientation.n = [0.0, 0.0, 1.0];
        let mut value = expect(6);
        value.val = 2.5;
        // The top of the basement is the base of the lowest unit.
        let mut basement = expect(7);
        basement.val = 0.0;
        let expected = prepared(&[top_a, base_a, inside, top_b, orientation, value, basement]);
        assert_prepared(&rows, &expected);
        assert_eq!(report.group, "g0");
        assert_eq!(report.mode, GroupMode::Values);
        assert!(!report.forced);
        assert_eq!(report.blocked, None);
    }

    #[test]
    fn values_mode_inside_has_an_open_side() {
        let tables = model_tables(&rows(&[("c1", "inside"), ("d1", "inside")]));
        let (rows, _) = run(&two_groups(""), &tables, "g1", MethodClass::Grid);
        let mut c1 = expect(0);
        c1.l = 0.0;
        c1.u = 5.0;
        let mut d1 = expect(1);
        d1.l = 5.0;
        d1.u = OPEN_BOUND;
        assert_prepared(&rows, &prepared(&[c1, d1]));
    }

    #[test]
    fn interfaces_mode_rows_have_pair_ids_and_a_chain() {
        let mut data = rows(&[
            ("a", "top"),
            ("a", "base"),
            ("a", "inside"),
            ("b", "base"),
            ("b", "top"),
            ("b", "orientation"),
            ("basement", "top"),
        ]);
        data[5].n = [1.0, 0.0, 0.0];
        let tables = model_tables(&data);
        let (rows, report) = run(&one_group(), &tables, "g0", MethodClass::Grid);
        assert_eq!(report.mode, GroupMode::Interfaces);
        let mut top_a = expect(0);
        top_a.interface = 1.0;
        top_a.pair_id = 1.0;
        let mut base_a = expect(1);
        base_a.interface = 0.0;
        base_a.pair_id = 0.0;
        let mut inside = expect(2);
        inside.pair_id = 0.5;
        let mut base_b = expect(3);
        base_b.interface = 1.0;
        base_b.pair_id = 1.0;
        let mut orientation = expect(5);
        orientation.n = [1.0, 0.0, 0.0];
        let mut basement = expect(6);
        basement.interface = 0.0;
        basement.pair_id = 0.0;
        // The top of the top unit of the model is not used.
        let expected = prepared(&[top_a, base_a, inside, base_b, orientation, basement]);
        assert_prepared(&rows, &expected);
        let chain = column_of(&rows, "chain");
        for row in [0, 1, 2, 3, 5] {
            assert_eq!(chain[row], 1.0, "chain of the row {row}");
        }
        assert_eq!(excluded_row(&report, 4).unit.as_deref(), Some("b"));
    }

    #[test]
    fn rows_are_excluded_with_a_reason() {
        let mut data = rows(&[
            ("zzz", "top"),
            ("a", "inside"),
            ("d1", "top"),
            ("c1", "top"),
            ("c1", "base"),
        ]);
        data[4].p[0] = f64::NAN;
        let tables = model_tables(&data);
        let (rows, report) = run(&two_groups(""), &tables, "g1", MethodClass::Grid);
        let mut top = expect(3);
        top.val = 5.0;
        assert_prepared(&rows, &prepared(&[top]));
        assert_eq!(report.excluded.len(), 4);
        assert_eq!(excluded_row(&report, 0).unit.as_deref(), Some("zzz"));
        assert!(excluded_row(&report, 0).reason.contains("zzz"));
        assert_eq!(excluded_row(&report, 1).unit.as_deref(), Some("a"));
        assert_eq!(excluded_row(&report, 2).unit.as_deref(), Some("d1"));
        assert_eq!(excluded_row(&report, 4).unit.as_deref(), Some("c1"));
    }

    #[test]
    fn basement_and_mesh_exclusions() {
        let tables = model_tables(&rows(&[
            ("basement", "top"),
            ("basement", "base"),
            ("basement", "inside"),
            ("a", "inside"),
            ("a", "top"),
        ]));
        let source = two_groups("");
        let (grid, report) = run(&source, &tables, "g0", MethodClass::Grid);
        assert_eq!(grid.rows, 3);
        assert_eq!(report.excluded.len(), 2);
        assert_eq!(excluded_row(&report, 1).unit.as_deref(), Some("basement"));
        assert_eq!(excluded_row(&report, 2).unit.as_deref(), Some("basement"));
        let (mesh, report) = run(&source, &tables, "g0", MethodClass::Mesh);
        assert_eq!(mesh.rows, 2);
        assert_eq!(report.excluded.len(), 3);
        assert_eq!(excluded_row(&report, 3).unit.as_deref(), Some("a"));
    }

    #[test]
    fn filter_by_kind() {
        let source = two_groups(r#","exclude":{"kinds":["base"]}"#);
        let tables = model_tables(&filter_rows());
        let (rows, report) = run(&source, &tables, "g1", MethodClass::Grid);
        assert_eq!(rows.rows, 2);
        assert_eq!(report.excluded.len(), 1);
        let excluded = excluded_row(&report, 1);
        assert_eq!(excluded.unit.as_deref(), Some("c1"));
        assert!(excluded.reason.contains("base"));
    }

    #[test]
    fn filter_by_unit() {
        let source = two_groups(r#","exclude":{"units":["d1"]}"#);
        let tables = model_tables(&filter_rows());
        let (rows, report) = run(&source, &tables, "g1", MethodClass::Grid);
        assert_eq!(rows.rows, 2);
        assert_eq!(report.excluded.len(), 1);
        let excluded = excluded_row(&report, 2);
        assert_eq!(excluded.unit.as_deref(), Some("d1"));
        assert!(excluded.reason.contains("d1"));
    }

    #[test]
    fn filter_by_row() {
        let source = two_groups(r#","exclude":{"rows":[{"row":1}]}"#);
        let tables = model_tables(&filter_rows());
        let (rows, report) = run(&source, &tables, "g1", MethodClass::Grid);
        assert_eq!(rows.rows, 2);
        assert_eq!(report.excluded.len(), 1);
        assert_eq!(excluded_row(&report, 1).unit.as_deref(), Some("c1"));
    }

    #[test]
    fn model_table_and_unit_tables_are_both_used() {
        let mut tables = model_tables(&rows(&[("a", "top")]));
        tables.insert(
            DataTarget::Unit("a".into()),
            Arc::new(table(&rows(&[("", "inside"), ("", "base")]), false)),
        );
        tables.insert(
            DataTarget::Unit("b".into()),
            Arc::new(table(&rows(&[("", "base")]), false)),
        );
        let (data, report) = run(&two_groups(""), &tables, "g0", MethodClass::Grid);
        assert_eq!(data.rows, 4);
        assert!(report.excluded.is_empty());
        let mut values: Vec<f64> = column_of(&data, "val")
            .iter()
            .copied()
            .filter(|v| !v.is_nan())
            .collect();
        values.sort_by(f64::total_cmp);
        // The tops and bases of `a` and `b`: 10 (top of a), 0 (base of a), 10 (base of b).
        assert_eq!(values, [0.0, 10.0, 10.0]);
    }

    #[test]
    fn report_counts_thickness_and_value_rows() {
        let mut data = rows(&[
            ("a", "thickness"),
            ("a", "thickness"),
            ("a", "thickness"),
            ("b", "value"),
            ("b", "value"),
        ]);
        data[0].thickness = 4.0;
        data[1].thickness = 6.0;
        data[2].thickness = 10.0;
        data[3].val = 1.0;
        data[4].val = 2.0;
        let tables = model_tables(&data);
        let (rows, report) = run(&one_group(), &tables, "g0", MethodClass::Grid);
        assert_eq!(report.mode, GroupMode::Values);
        assert_eq!(report.value_rows, 2);
        assert_eq!(rows.rows, 2);
        let a = report
            .thicknesses
            .iter()
            .find(|t| t.unit == "a")
            .expect("the report has the unit a");
        assert_eq!(a.count, 3);
        assert_eq!(a.median, 6.0);
        assert_eq!(a.spread, 6.0);
    }

    #[test]
    fn mesh_group_in_interfaces_mode_is_blocked() {
        let mut data = rows(&[("a", "inside"), ("b", "orientation")]);
        data[1].n = [0.0, 0.0, 1.0];
        let tables = model_tables(&data);
        let source = one_group();
        let (_, grid) = run(&source, &tables, "g0", MethodClass::Grid);
        assert_eq!(grid.mode, GroupMode::Interfaces);
        assert_eq!(grid.blocked, None);
        let (_, mesh) = run(&source, &tables, "g0", MethodClass::Mesh);
        assert_eq!(mesh.mode, GroupMode::Interfaces);
        assert!(mesh.blocked.is_some());
    }

    #[test]
    fn boundary_reports_use_the_field_at_the_contacts() {
        let mut data = rows(&[
            ("a", "top"),
            ("a", "top"),
            ("a", "top"),
            ("b", "base"),
            ("b", "inside"),
        ]);
        for (row, z) in [9.0, 10.0, 12.0, 11.0, 50.0].into_iter().enumerate() {
            data[row].p[2] = z;
        }
        let tables = model_tables(&data);
        let source = two_groups("");
        let history = history_of(&source, &tables);
        let field = |points: &[[f64; 3]]| -> Vec<f64> { points.iter().map(|p| p[2]).collect() };
        let reports = boundary_reports(&source, &history, &tables, "g0", &field)
            .unwrap_or_else(|e| panic!("boundary_reports gives reports: {e:?}"));
        let between = reports
            .iter()
            .find(|r| r.below.as_deref() == Some("a") && r.above.as_deref() == Some("b"))
            .expect("the report has the boundary between a and b");
        // The contacts are three tops of `a` and one base of `b`. The inside row is not a contact.
        assert_eq!(between.contacts, 4);
        assert_eq!(between.value, 10.5);
        assert_eq!(between.spread, 3.0);
        let lowest = reports
            .iter()
            .find(|r| r.above.as_deref() == Some("a"))
            .expect("the report has the lowest boundary of the group");
        assert_eq!(lowest.contacts, 0);
        assert!(lowest.value.is_nan());
    }
}
