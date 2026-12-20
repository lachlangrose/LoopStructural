//! Reports of the observations that a group of a geological history uses.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use loop_common_core::error::CoreError;

use crate::data::{DataTarget, PreparedData, RawColumn, RawTable, prepare_data};
use crate::definition::Definition;
use crate::error::ModelError;
use crate::history::{
    ContactType, GroupMode, History, HistoryEvent, HistoryGroup, HistoryRecipe, ObservationFilter,
    UnitDataKind,
};

/// The value of an open bound of a boundary.
pub const OPEN_BOUND: f64 = 1.0e300;

/// The class of the method that builds a group.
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

/// The names of the columns of the rows of a group.
///
/// The first 20 are the columns of `prepare_data`. `chain` is 1.0 on a row with a `pair_id`.
const COLUMNS: [&str; 21] = [
    "X",
    "Y",
    "Z",
    "nx",
    "ny",
    "nz",
    "tx",
    "ty",
    "tz",
    "gx",
    "gy",
    "gz",
    "w",
    "val",
    "coord",
    "interface",
    "polarity",
    "l",
    "u",
    "pair_id",
    "chain",
];
/// The place of the first column of the vector (`nx`) in `COLUMNS`.
const VECTOR_START: usize = 3;
/// The place after the last column of the vector (`gz`) in `COLUMNS`.
const VECTOR_END: usize = 12;
/// The place of `val` in `COLUMNS`.
const VAL: usize = 13;
/// The place of `interface` in `COLUMNS`.
const INTERFACE: usize = 15;
/// The place of `l` in `COLUMNS`.
const LOWER: usize = 17;
/// The place of `u` in `COLUMNS`.
const UPPER: usize = 18;
/// The place of `pair_id` in `COLUMNS`.
const PAIR_ID: usize = 19;
/// The place of `chain` in `COLUMNS`.
const CHAIN: usize = 20;

/// Where a unit name is in the history.
#[derive(Clone, Copy)]
enum Place {
    /// The unit is the basement.
    Basement,
    /// The unit is the unit `unit` of the group `group`.
    Unit { group: usize, unit: usize },
}

/// An observation row that a group uses.
struct Kept {
    /// The row in the table.
    row: usize,
    /// The index of the table in `Selection::tables`.
    table: u32,
    /// The index of the unit in the group.
    unit: u32,
    /// The kind of the row.
    kind: UnitDataKind,
    /// True when the row is a row of the basement.
    basement: bool,
}

impl Kept {
    /// True when the row gives a constraint row. A thickness row gives none.
    fn is_constraint(&self) -> bool {
        self.kind != UnitDataKind::Thickness
    }

    /// The index of the boundary that the row touches, if the row is a contact.
    fn boundary(&self) -> Option<usize> {
        let unit = self.unit as usize;
        match self.kind {
            UnitDataKind::Top if self.basement => Some(0),
            UnitDataKind::Top => Some(unit + 1),
            UnitDataKind::Base => Some(unit),
            _ => None,
        }
    }
}

/// The rows that a group uses and the rows that it does not use.
struct Selection<'a> {
    /// The index of the group in the history.
    index: usize,
    /// The tables of the rows, in the order of the rows.
    tables: Vec<(DataTarget, &'a RawTable)>,
    /// The rows that are used, in the order of the tables.
    kept: Vec<Kept>,
    /// The rows that are not used.
    excluded: Vec<ExcludedObservation>,
}

/// The error of an allocation that fails.
fn out_of_memory(items: usize) -> ModelError {
    let bytes = items.saturating_mul(std::mem::size_of::<f64>());
    ModelError::Core(CoreError::OutOfMemory {
        requested_bytes: u64::try_from(bytes).unwrap_or(u64::MAX),
    })
}

/// The error of a group that has a wrong name or data.
fn group_error(group: &str, reason: String) -> ModelError {
    ModelError::Recipe {
        path: format!("group '{group}'"),
        reason,
    }
}

/// The column of a table with this name.
fn column<'a>(table: &'a RawTable, name: &str) -> Option<&'a RawColumn> {
    table
        .names
        .iter()
        .zip(&table.columns)
        .find(|(n, _)| *n == name)
        .map(|(_, c)| c)
}

/// The numbers of a column of numbers. A column of another type gives `None`.
fn numbers<'a>(table: &'a RawTable, name: &str) -> Option<&'a [f64]> {
    match column(table, name) {
        Some(RawColumn::Number(values)) => Some(values),
        _ => None,
    }
}

/// The number of rows of a table.
fn row_count(table: &RawTable) -> usize {
    table.columns.first().map_or(0, |c| match c {
        RawColumn::Number(v) => v.len(),
        RawColumn::Value(v) => v.len(),
    })
}

/// The text of a cell. An empty text and a cell of another type give `None`.
fn text_at(column: Option<&RawColumn>, row: usize) -> Option<&str> {
    use crate::data::CellValue;
    match column {
        Some(RawColumn::Value(cells)) => match cells.get(row) {
            Some(CellValue::Text(t)) if !t.is_empty() => Some(t.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// The value of a column of numbers at a row. A missing value is NaN.
fn number_at(values: Option<&[f64]>, row: usize) -> f64 {
    values.and_then(|v| v.get(row)).copied().unwrap_or(f64::NAN)
}

/// The kind that a text names.
pub(crate) fn parse_kind(text: &str) -> Option<UnitDataKind> {
    match text {
        "top" => Some(UnitDataKind::Top),
        "base" => Some(UnitDataKind::Base),
        "inside" => Some(UnitDataKind::Inside),
        "orientation" => Some(UnitDataKind::Orientation),
        "thickness" => Some(UnitDataKind::Thickness),
        "contact" => Some(UnitDataKind::Contact),
        "outside" => Some(UnitDataKind::Outside),
        "value" => Some(UnitDataKind::Value),
        _ => None,
    }
}

/// The name of a kind, as it is in a table.
pub(crate) fn kind_name(kind: UnitDataKind) -> &'static str {
    match kind {
        UnitDataKind::Top => "top",
        UnitDataKind::Base => "base",
        UnitDataKind::Inside => "inside",
        UnitDataKind::Orientation => "orientation",
        UnitDataKind::Thickness => "thickness",
        UnitDataKind::Contact => "contact",
        UnitDataKind::Outside => "outside",
        UnitDataKind::Value => "value",
    }
}

/// The filter of the group block of a group.
fn filter_of<'a>(source: &'a HistoryRecipe, group: &HistoryGroup) -> Option<&'a ObservationFilter> {
    source.model.history.iter().find_map(|event| match event {
        HistoryEvent::Unit(u) if group.units.iter().any(|g| g.name == u.name) => {
            u.group.as_ref().and_then(|block| block.exclude.as_ref())
        }
        _ => None,
    })
}

/// The columns of a table that the row rules read.
pub(crate) struct RowColumns<'a> {
    /// The column `unit`.
    unit: Option<&'a RawColumn>,
    /// The column `kind`.
    kind: Option<&'a RawColumn>,
    /// The columns `X`, `Y` and `Z`.
    position: [Option<&'a [f64]>; 3],
    /// The column `val`.
    val: Option<&'a [f64]>,
}

impl<'a> RowColumns<'a> {
    /// The columns of a table.
    pub(crate) fn new(table: &'a RawTable) -> Self {
        RowColumns {
            unit: column(table, "unit"),
            kind: column(table, "kind"),
            position: ["X", "Y", "Z"].map(|name| numbers(table, name)),
            val: numbers(table, "val"),
        }
    }

    /// The name of the unit of a row. A table of a unit gives `fixed`. A row with no `unit`
    /// cell gives `None`.
    pub(crate) fn unit_of(&self, fixed: Option<&'a str>, row: usize) -> Option<&'a str> {
        fixed.or_else(|| text_at(self.unit, row))
    }
}

/// The rules of the rows of one group that do not depend on the mode, the boundaries or the
/// method (the steps 1 and 2 of the plan D9).
///
/// `select` and the counts of the resolve use the same rules, so that the block decisions and
/// the thickness median come from the rows that the group keeps.
pub(crate) struct RowRules<'a> {
    /// The place of each unit name.
    places: BTreeMap<&'a str, Place>,
    /// The index of the group.
    index: usize,
    /// The number of units of the group.
    unit_count: usize,
    /// True when the group is the last group, so the top of the model is open.
    open_above: bool,
    /// True when an onlap is directly above the group, so its top unit has a top boundary.
    onlap_above: bool,
    /// The filter of the group block.
    filter: Option<&'a ObservationFilter>,
    /// The rows that the filter leaves out, as `(unit table, row)`.
    skipped_rows: BTreeSet<(Option<&'a str>, usize)>,
}

impl<'a> RowRules<'a> {
    /// The rules of the group `index`.
    ///
    /// `groups` has the unit names of each group, oldest first. `onlap_above` is true when an
    /// onlap is directly above the group.
    pub(crate) fn new(
        basement: Option<&'a str>,
        groups: &[Vec<&'a str>],
        index: usize,
        onlap_above: bool,
        filter: Option<&'a ObservationFilter>,
    ) -> Self {
        let mut places: BTreeMap<&str, Place> = BTreeMap::new();
        if let Some(name) = basement {
            places.insert(name, Place::Basement);
        }
        for (g, names) in groups.iter().enumerate() {
            for (u, &name) in names.iter().enumerate() {
                places.insert(name, Place::Unit { group: g, unit: u });
            }
        }
        let skipped_rows = filter
            .and_then(|f| f.rows.as_ref())
            .map(|rows| rows.iter().map(|r| (r.unit.as_deref(), r.row)).collect())
            .unwrap_or_default();
        RowRules {
            places,
            index,
            unit_count: groups.get(index).map_or(0, Vec::len),
            open_above: index + 1 == groups.len(),
            onlap_above,
            filter,
            skipped_rows,
        }
    }

    /// Check one row. A row that the group keeps gives its unit index in the group, whether it
    /// is a basement row and its kind. A row that it does not use gives the reason.
    ///
    /// `fixed` is the unit of a table of a unit, `None` for the table of the model. In
    /// `interfaces` mode, the `top` of the top unit of a group has no top boundary unless an
    /// onlap lies on the group. In values mode a group that is not the last group has a top
    /// boundary when the thickness of its top unit is known, and `select` checks that.
    pub(crate) fn check(
        &self,
        columns: &RowColumns<'_>,
        fixed: Option<&str>,
        name: &str,
        row: usize,
        interfaces: bool,
    ) -> Result<(usize, bool, UnitDataKind), String> {
        let place = self
            .places
            .get(name)
            .ok_or_else(|| format!("the unit '{name}' is not in the history"))?;
        let (unit, basement) = match *place {
            Place::Basement if self.index == 0 => (0, true),
            Place::Unit { group: g, unit } if g == self.index => (unit, false),
            _ => return Err(format!("the unit '{name}' belongs to another group")),
        };
        let kind_text = text_at(columns.kind, row).unwrap_or("");
        let kind =
            parse_kind(kind_text).ok_or_else(|| format!("the kind '{kind_text}' is not known"))?;
        if let Some(f) = self.filter {
            if f.kinds.as_ref().is_some_and(|k| k.contains(&kind)) {
                return Err(format!(
                    "the filter of the group leaves out the kind '{}'",
                    kind_name(kind)
                ));
            }
            if f.units
                .as_ref()
                .is_some_and(|u| u.iter().any(|n| n == name))
            {
                return Err(format!(
                    "the filter of the group leaves out the unit '{name}'"
                ));
            }
        }
        if self.skipped_rows.contains(&(fixed, row)) {
            return Err(format!("the filter of the group leaves out the row {row}"));
        }
        if basement && kind != UnitDataKind::Top {
            return Err(format!(
                "the basement '{name}' gives only the kind 'top', not '{}'",
                kind_name(kind)
            ));
        }
        if kind != UnitDataKind::Thickness {
            let point = columns.position.map(|c| number_at(c, row));
            if !point.iter().all(|v| v.is_finite()) {
                return Err("the position is not finite".into());
            }
        }
        if kind == UnitDataKind::Top
            && !basement
            && !self.onlap_above
            && (self.open_above || interfaces)
            && unit + 1 == self.unit_count
        {
            return Err(if self.open_above {
                "the top of the top unit of the model is open above".into()
            } else {
                "the top of the top unit of the group has no top boundary".into()
            });
        }
        if kind == UnitDataKind::Value && number_at(columns.val, row).is_nan() {
            return Err("the row has no value".into());
        }
        Ok((unit, basement, kind))
    }

    /// The boundary of the group that a row of this kind sets, if it sets one.
    ///
    /// `unit` is the index of the unit in the group. A basement row sets the boundary 0.
    pub(crate) fn boundary_of(kind: UnitDataKind, basement: bool, unit: usize) -> Option<usize> {
        match (kind, basement) {
            (UnitDataKind::Top, true) => Some(0),
            (UnitDataKind::Top, false) => Some(unit + 1),
            (UnitDataKind::Base, _) => Some(unit),
            _ => None,
        }
    }

    /// The reason that the method leaves out a row of this kind, if it does.
    pub(crate) fn method_reason(kind: UnitDataKind, method: MethodClass) -> Option<String> {
        (kind == UnitDataKind::Inside && method == MethodClass::Mesh)
            .then(|| "a method on a mesh does not use inside rows".to_string())
    }

    /// The reason that a group in values mode leaves out a row that sets `boundary`, if it
    /// does. `boundaries` are the boundary values of the group.
    pub(crate) fn boundary_reason(boundary: Option<usize>, boundaries: &[f64]) -> Option<String> {
        boundary
            .is_some_and(|b| boundaries.get(b).is_none_or(|v| v.is_nan()))
            .then(|| "the boundary of the row has no value".to_string())
    }
}

/// Choose the rows that a group uses (steps 1 and 2 of the plan D9).
///
/// The rows are the rows of the table of the model that have a `unit` cell, then the rows of
/// each table of a unit in the order of the history. The function passes the table once and
/// makes no allocation for a row that it keeps.
fn select<'a>(
    source: &HistoryRecipe,
    history: &History,
    tables: &'a BTreeMap<DataTarget, Arc<RawTable>>,
    group: &str,
    method: MethodClass,
) -> Result<Selection<'a>, ModelError> {
    let index = history
        .groups
        .iter()
        .position(|g| g.name == group)
        .ok_or_else(|| group_error(group, "the history has no group of this name".into()))?;
    let this = &history.groups[index];
    let values_mode = this.mode == GroupMode::Values;
    let unit_names: Vec<Vec<&str>> = history
        .groups
        .iter()
        .map(|g| g.units.iter().map(|u| u.name.as_str()).collect())
        .collect();
    let onlap = matches!(this.above, Some((_, ContactType::Onlap)));
    let rules = RowRules::new(
        history.basement.as_ref().map(|b| b.name.as_str()),
        &unit_names,
        index,
        onlap,
        filter_of(source, this),
    );
    let mut list: Vec<(DataTarget, &RawTable)> = Vec::new();
    if let Some(table) = tables.get(&DataTarget::Model) {
        list.push((DataTarget::Model, table.as_ref()));
    }
    let names = history.basement.iter().map(|b| &b.name).chain(
        history
            .groups
            .iter()
            .flat_map(|g| g.units.iter().map(|u| &u.name)),
    );
    for name in names {
        let target = DataTarget::Unit(name.clone());
        if let Some(table) = tables.get(&target) {
            list.push((target, table.as_ref()));
        }
    }
    let total: usize = list.iter().map(|(_, t)| row_count(t)).sum();
    let mut kept: Vec<Kept> = Vec::new();
    kept.try_reserve_exact(total)
        .map_err(|_| out_of_memory(total))?;
    let mut excluded: Vec<ExcludedObservation> = Vec::new();
    for (t, (target, raw)) in list.iter().enumerate() {
        let fixed = match target {
            DataTarget::Unit(name) => Some(name.as_str()),
            _ => None,
        };
        let columns = RowColumns::new(raw);
        for row in 0..row_count(raw) {
            let Some(name) = columns.unit_of(fixed, row) else {
                continue;
            };
            let verdict: Result<Kept, String> = (|| {
                let (unit, basement, kind) =
                    rules.check(&columns, fixed, name, row, !values_mode)?;
                if let Some(reason) = RowRules::method_reason(kind, method) {
                    return Err(reason);
                }
                if values_mode
                    && let Some(reason) = RowRules::boundary_reason(
                        RowRules::boundary_of(kind, basement, unit),
                        &this.boundaries,
                    )
                {
                    return Err(reason);
                }
                Ok(Kept {
                    row,
                    table: t as u32,
                    unit: unit as u32,
                    kind,
                    basement,
                })
            })();
            match verdict {
                Ok(row_kept) => kept.push(row_kept),
                Err(reason) => excluded.push(ExcludedObservation {
                    table: target.clone(),
                    row,
                    unit: Some(name.to_string()),
                    reason,
                }),
            }
        }
    }
    Ok(Selection {
        index,
        tables: list,
        kept,
        excluded,
    })
}

/// The reports of the boundaries of a group, with no value and no contact.
fn empty_boundaries(history: &History, index: usize) -> Vec<BoundaryReport> {
    let group = &history.groups[index];
    let count = group.units.len();
    (0..=count)
        .map(|k| BoundaryReport {
            below: match k {
                0 if index == 0 => history.basement.as_ref().map(|b| b.name.clone()),
                0 => None,
                _ => Some(group.units[k - 1].name.clone()),
            },
            above: group.units.get(k).map(|u| u.name.clone()),
            value: f64::NAN,
            contacts: 0,
            spread: f64::NAN,
        })
        .collect()
}

/// The median of values that are sorted.
fn median_of_sorted(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    match n {
        0 => f64::NAN,
        _ if n % 2 == 1 => sorted[n / 2],
        _ => (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0,
    }
}

/// The median and the spread (`max - min`) of values. No value gives NaN for both.
fn median_and_spread(values: &mut [f64]) -> (f64, f64) {
    values.sort_by(f64::total_cmp);
    match (values.first(), values.last()) {
        (Some(low), Some(high)) => (median_of_sorted(values), high - low),
        _ => (f64::NAN, f64::NAN),
    }
}

/// Make the rows of a group and the report of the group.
///
/// The rows follow the steps 1 to 6 of the plan D9. A row of a table of the model needs a
/// `unit` cell. The columns are those of `prepare_data` and `chain`, which is 1.0 on a row
/// that has a `pair_id`. A row that the group does not use is in `GroupReport::excluded`,
/// with the reason. A table with a column that is not a column of numbers gives an error. A
/// failed allocation gives `ModelError::Core(CoreError::OutOfMemory { .. })`.
pub(crate) fn group_rows(
    source: &HistoryRecipe,
    history: &History,
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    group: &str,
    method: MethodClass,
) -> Result<(PreparedData, GroupReport), ModelError> {
    let selection = select(source, history, tables, group, method)?;
    let this = &history.groups[selection.index];
    let mode = this.mode;
    let b = &this.boundaries;
    let kept = &selection.kept;
    let total = kept.iter().filter(|k| k.is_constraint()).count();
    let mut out: Vec<Vec<f64>> = Vec::new();
    out.try_reserve_exact(COLUMNS.len())
        .map_err(|_| out_of_memory(COLUMNS.len()))?;
    for _ in COLUMNS {
        let mut values: Vec<f64> = Vec::new();
        values
            .try_reserve_exact(total)
            .map_err(|_| out_of_memory(total))?;
        out.push(values);
    }
    let mut start = 0;
    while start < kept.len() {
        let table = kept[start].table;
        let end = start
            + kept[start..]
                .iter()
                .take_while(|k| k.table == table)
                .count();
        let run = &kept[start..end];
        start = end;
        let rows: Vec<usize> = run
            .iter()
            .filter(|k| k.is_constraint())
            .map(|k| k.row)
            .collect();
        if rows.is_empty() {
            continue;
        }
        let first = out[0].len();
        let prepared = prepare_data(selection.tables[table as usize].1, &rows)?;
        for (name, values) in &prepared.columns {
            if let Some(place) = COLUMNS.iter().position(|c| c == name) {
                out[place].extend_from_slice(values);
            }
        }
        out[CHAIN].resize(first + rows.len(), 0.0);
        for (offset, k) in run.iter().filter(|k| k.is_constraint()).enumerate() {
            let at = first + offset;
            let (unit, nan) = (k.unit as usize, f64::NAN);
            let written = out[VAL][at];
            let (mut val, mut lower, mut upper, mut interface, mut pair) =
                (nan, nan, nan, nan, nan);
            match (k.kind, mode) {
                (UnitDataKind::Top, GroupMode::Values) => {
                    val = if k.basement { b[0] } else { b[unit + 1] };
                }
                (UnitDataKind::Base, GroupMode::Values) => val = b[unit],
                (UnitDataKind::Inside, GroupMode::Values) => {
                    lower = if b[unit].is_nan() {
                        -OPEN_BOUND
                    } else {
                        b[unit]
                    };
                    upper = if b[unit + 1].is_nan() {
                        OPEN_BOUND
                    } else {
                        b[unit + 1]
                    };
                }
                (UnitDataKind::Top, GroupMode::Interfaces) => {
                    let id = if k.basement { 0.0 } else { unit as f64 + 1.0 };
                    (interface, pair) = (id, id);
                }
                (UnitDataKind::Base, GroupMode::Interfaces) => {
                    (interface, pair) = (unit as f64, unit as f64);
                }
                (UnitDataKind::Inside, GroupMode::Interfaces) => pair = unit as f64 + 0.5,
                (UnitDataKind::Value, _) => val = written,
                _ => {}
            }
            if k.kind != UnitDataKind::Orientation {
                for column in &mut out[VECTOR_START..VECTOR_END] {
                    column[at] = nan;
                }
            }
            out[VAL][at] = val;
            out[LOWER][at] = lower;
            out[UPPER][at] = upper;
            out[INTERFACE][at] = interface;
            out[PAIR_ID][at] = pair;
            out[CHAIN][at] = if pair.is_nan() { 0.0 } else { 1.0 };
        }
    }
    let data = PreparedData {
        rows: total,
        columns: COLUMNS.iter().copied().zip(out).collect(),
    };
    let mut boundaries = empty_boundaries(history, selection.index);
    for (k, report) in boundaries.iter_mut().enumerate() {
        report.value = b[k];
    }
    let mut values: Vec<Vec<f64>> = vec![Vec::new(); this.units.len()];
    let mut seen = vec![false; this.units.len()];
    let mut value_rows = 0;
    for k in kept {
        if let Some(boundary) = k.boundary() {
            boundaries[boundary].contacts += 1;
        }
        match k.kind {
            UnitDataKind::Value => value_rows += 1,
            UnitDataKind::Thickness => {
                let unit = k.unit as usize;
                seen[unit] = true;
                let value = number_at(
                    numbers(selection.tables[k.table as usize].1, "thickness"),
                    k.row,
                );
                if value.is_finite() && value > 0.0 {
                    values[unit].push(value);
                }
            }
            _ => {}
        }
    }
    let thicknesses = (0..this.units.len())
        .filter(|&u| seen[u])
        .map(|u| {
            let count = values[u].len();
            let (median, spread) = median_and_spread(&mut values[u]);
            ThicknessReport {
                unit: this.units[u].name.clone(),
                count,
                median,
                spread,
                used: mode == GroupMode::Values
                    && this.units[u].thickness.is_none()
                    && this.thicknesses[u].is_some(),
            }
        })
        .collect();
    let blocked = this.blocked.clone().or_else(|| {
        (method == MethodClass::Mesh && mode == GroupMode::Interfaces).then(|| {
            format!(
                "the group '{}' uses interfaces mode, but its method works on a mesh",
                this.name
            )
        })
    });
    let report = GroupReport {
        group: this.name.clone(),
        function: this.function.clone(),
        mode,
        forced: this.forced,
        boundaries,
        thicknesses,
        excluded: selection.excluded,
        value_rows,
        blocked,
    };
    Ok((data, report))
}

/// Make the reports of the boundaries of a group from a field.
///
/// Boundary `k` uses the `top` rows of the unit `k - 1` and the `base` rows of the unit `k`
/// that `group_rows` keeps (the `top` rows of the basement for `k = 0`). The value is the
/// median of the field values that are not NaN and the spread is `max - min`. A boundary
/// with no value has the value NaN and no contact. `field` gives the values at all points in
/// one call.
// A caller in a later task uses it.
#[allow(dead_code)]
pub(crate) fn boundary_reports(
    source: &HistoryRecipe,
    history: &History,
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    group: &str,
    field: &dyn Fn(&[[f64; 3]]) -> Vec<f64>,
) -> Result<Vec<BoundaryReport>, ModelError> {
    let selection = select(source, history, tables, group, MethodClass::Grid)?;
    let mut reports = empty_boundaries(history, selection.index);
    let contacts = selection
        .kept
        .iter()
        .filter(|k| k.boundary().is_some())
        .count();
    if contacts == 0 {
        return Ok(reports);
    }
    let mut points: Vec<[f64; 3]> = Vec::new();
    points
        .try_reserve_exact(contacts)
        .map_err(|_| out_of_memory(contacts * 3))?;
    let mut owners: Vec<usize> = Vec::new();
    owners
        .try_reserve_exact(contacts)
        .map_err(|_| out_of_memory(contacts))?;
    for k in &selection.kept {
        let Some(boundary) = k.boundary() else {
            continue;
        };
        let raw = selection.tables[k.table as usize].1;
        points.push(["X", "Y", "Z"].map(|name| number_at(numbers(raw, name), k.row)));
        owners.push(boundary);
    }
    let values = field(&points);
    if values.len() != points.len() {
        let reason = format!(
            "the field gave {} values for {} points",
            values.len(),
            points.len()
        );
        return Err(group_error(group, reason));
    }
    let mut buckets: Vec<Vec<f64>> = vec![Vec::new(); reports.len()];
    for (&boundary, &value) in owners.iter().zip(&values) {
        reports[boundary].contacts += 1;
        if !value.is_nan() {
            buckets[boundary].push(value);
        }
    }
    for (report, bucket) in reports.iter_mut().zip(&mut buckets) {
        (report.value, report.spread) = median_and_spread(bucket);
    }
    Ok(reports)
}

/// Make the rows of a group from the tables of a definition.
///
/// The function is `group_rows` without the report.
pub(crate) fn group_data(
    def: &Definition,
    group: &str,
    method: MethodClass,
) -> Result<PreparedData, ModelError> {
    group_rows(&def.source, &def.history, &def.tables, group, method).map(|(data, _)| data)
}

/// Make the reports of the boundaries of a group of a definition from a field.
///
/// The function is `boundary_reports` for the tables of a definition.
// A caller in a later task uses it.
#[allow(dead_code)]
pub(crate) fn interface_boundaries(
    def: &Definition,
    group: &str,
    field: &dyn Fn(&[[f64; 3]]) -> Vec<f64>,
) -> Result<Vec<BoundaryReport>, ModelError> {
    boundary_reports(&def.source, &def.history, &def.tables, group, field)
}

/// The columns of the Python intrusion data that the engine does not read.
const OLD_INTRUSION_COLUMNS: [&str; 3] = [
    "intrusion_contact_type",
    "intrusion_side",
    "intrusion_anisotropy",
];

/// The rows of an intrusion unit, as the data of its feature.
// A caller in a later task uses it.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) struct IntrusionRows {
    /// The rows. The columns are those of `group_rows`.
    pub data: PreparedData,
    /// The rows that the intrusion does not use, with the reason.
    pub excluded: Vec<ExcludedObservation>,
    /// The warnings of the conversion.
    pub warnings: Vec<String>,
}

/// The name of a table, for an error text.
fn target_name(target: &DataTarget) -> String {
    match target {
        DataTarget::Model => "the table of the model".to_string(),
        DataTarget::Feature(name) => format!("the table of the feature '{name}'"),
        DataTarget::Unit(name) => format!("the table of the unit '{name}'"),
    }
}

/// Check the rows of the intrusion units (the plan D2 and D3).
///
/// A row of kind `contact` or `outside` on a unit that is not the unit of an intrusion event
/// gives a recipe error that names the row and the unit. An intrusion event with a `feature`
/// and no row of kind `contact` gives a recipe error that names the intrusion.
pub(crate) fn check_intrusion_rows(
    source: &HistoryRecipe,
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
) -> Result<(), ModelError> {
    let intrusions: Vec<(&str, bool)> = source
        .model
        .history
        .iter()
        .filter_map(|event| match event {
            HistoryEvent::Intrusion(i) => Some((i.name.as_str(), i.feature.is_some())),
            _ => None,
        })
        .collect();
    let mut contacts: BTreeSet<&str> = BTreeSet::new();
    for (target, raw) in tables {
        let fixed = match target {
            DataTarget::Model => None,
            DataTarget::Unit(name) => Some(name.as_str()),
            DataTarget::Feature(_) => continue,
        };
        let columns = RowColumns::new(raw);
        for row in 0..row_count(raw) {
            let Some(unit) = columns.unit_of(fixed, row) else {
                continue;
            };
            let kind = parse_kind(text_at(columns.kind, row).unwrap_or(""));
            let is_intrusion = intrusions.iter().any(|(name, _)| *name == unit);
            match kind {
                Some(UnitDataKind::Contact) if is_intrusion => {
                    contacts.insert(unit);
                }
                Some(kind @ (UnitDataKind::Contact | UnitDataKind::Outside)) if !is_intrusion => {
                    return Err(ModelError::Recipe {
                        path: format!("{}, row {row}", target_name(target)),
                        reason: format!(
                            "the row of kind '{}' is on the unit '{unit}', which is not an intrusion unit",
                            kind_name(kind)
                        ),
                    });
                }
                _ => {}
            }
        }
    }
    for &(name, declared) in &intrusions {
        if declared && !contacts.contains(name) {
            return Err(ModelError::Recipe {
                path: format!("intrusion '{name}'"),
                reason: "the intrusion has no row of kind 'contact'".to_string(),
            });
        }
    }
    Ok(())
}

/// Make the data rows of the intrusion feature of an intrusion event (the plan D3).
///
/// The rows are the rows of the unit `event` in the table of the model and in the table of the
/// unit. The columns are those of `group_rows`. A row of kind `contact` has `val` 0. A row of
/// kind `inside` has the bounds `-D` and 0, a row of kind `outside` the bounds 0 and `D`, where
/// `D` is the diagonal of the bounding box. A row of kind `orientation` keeps its vector. Each
/// other kind is in `excluded` with the reason. If a table has a column of the Python intrusion
/// data, there is one warning that names the columns.
// A caller in a later task uses it.
#[allow(dead_code)]
pub(crate) fn intrusion_rows(def: &Definition, event: &str) -> Result<IntrusionRows, ModelError> {
    let known = def
        .source
        .model
        .history
        .iter()
        .any(|e| matches!(e, HistoryEvent::Intrusion(i) if i.name == event));
    if !known {
        return Err(ModelError::Recipe {
            path: format!("intrusion '{event}'"),
            reason: "the history has no intrusion event of this name".to_string(),
        });
    }
    let bbox = &def.source.model.bounding_box;
    let diagonal = (0..3)
        .map(|i| (bbox.maximum[i] - bbox.origin[i]).powi(2))
        .sum::<f64>()
        .sqrt();
    let mut out: Vec<Vec<f64>> = vec![Vec::new(); COLUMNS.len()];
    let mut excluded: Vec<ExcludedObservation> = Vec::new();
    let mut old: BTreeSet<&str> = BTreeSet::new();
    let mut total = 0;
    let own = DataTarget::Unit(event.to_string());
    for target in [DataTarget::Model, own] {
        let Some(raw) = def.tables.get(&target) else {
            continue;
        };
        let fixed = match &target {
            DataTarget::Unit(name) => Some(name.as_str()),
            _ => None,
        };
        let columns = RowColumns::new(raw);
        let mut rows: Vec<usize> = Vec::new();
        let mut kinds: Vec<UnitDataKind> = Vec::new();
        for row in 0..row_count(raw) {
            if columns.unit_of(fixed, row) != Some(event) {
                continue;
            }
            let kind_text = text_at(columns.kind, row).unwrap_or("");
            let verdict = match parse_kind(kind_text) {
                None => Err(format!("the kind '{kind_text}' is not known")),
                Some(
                    kind @ (UnitDataKind::Contact
                    | UnitDataKind::Inside
                    | UnitDataKind::Outside
                    | UnitDataKind::Orientation),
                ) if columns
                    .position
                    .map(|c| number_at(c, row))
                    .iter()
                    .all(|v| v.is_finite()) =>
                {
                    Ok(kind)
                }
                Some(UnitDataKind::Contact | UnitDataKind::Inside | UnitDataKind::Outside)
                | Some(UnitDataKind::Orientation) => Err("the position is not finite".to_string()),
                Some(_) => Err("not a kind of an intrusion unit".to_string()),
            };
            match verdict {
                Ok(kind) => {
                    rows.push(row);
                    kinds.push(kind);
                }
                Err(reason) => excluded.push(ExcludedObservation {
                    table: target.clone(),
                    row,
                    unit: Some(event.to_string()),
                    reason,
                }),
            }
        }
        if rows.is_empty() {
            continue;
        }
        old.extend(
            OLD_INTRUSION_COLUMNS
                .into_iter()
                .filter(|name| column(raw, name).is_some()),
        );
        let first = total;
        let prepared = prepare_data(raw, &rows)?;
        for (name, values) in &prepared.columns {
            if let Some(place) = COLUMNS.iter().position(|c| c == name) {
                out[place].extend_from_slice(values);
            }
        }
        total += rows.len();
        out[CHAIN].resize(total, 0.0);
        for (offset, kind) in kinds.iter().enumerate() {
            let at = first + offset;
            let nan = f64::NAN;
            let (val, lower, upper) = match kind {
                UnitDataKind::Contact => (0.0, nan, nan),
                UnitDataKind::Inside => (nan, -diagonal, 0.0),
                UnitDataKind::Outside => (nan, 0.0, diagonal),
                _ => (nan, nan, nan),
            };
            if *kind != UnitDataKind::Orientation {
                for column in &mut out[VECTOR_START..VECTOR_END] {
                    column[at] = nan;
                }
            }
            out[VAL][at] = val;
            out[LOWER][at] = lower;
            out[UPPER][at] = upper;
            out[INTERFACE][at] = nan;
            out[PAIR_ID][at] = nan;
        }
    }
    let warnings = if old.is_empty() {
        Vec::new()
    } else {
        let names: Vec<&str> = old.into_iter().collect();
        vec![format!(
            "the intrusion '{event}' has the columns {}, which the engine does not use",
            names.join(", ")
        )]
    };
    Ok(IntrusionRows {
        data: PreparedData {
            rows: total,
            columns: COLUMNS.iter().copied().zip(out).collect(),
        },
        excluded,
        warnings,
    })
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
