//! Write an update report and an impact as JSON values.

use serde_json::{Map, Value, json};

use crate::api::UpdateReport;
use crate::data::DataTarget;
use crate::impact::{Effect, Impact};
use crate::observations::{BoundaryReport, ExcludedObservation, GroupReport, ThicknessReport};

/// Write a float as a JSON number. A NaN or an infinite value becomes `null`.
fn num(x: f64) -> Value {
    serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
}

/// Write an optional text as a JSON value.
fn opt_text(text: &Option<String>) -> Value {
    text.as_ref().map_or(Value::Null, |t| json!(t))
}

/// Write the owner of a data table as a JSON value.
fn target(target: &DataTarget) -> Value {
    match target {
        DataTarget::Model => json!("model"),
        DataTarget::Feature(name) => json!({ "feature": name }),
        DataTarget::Unit(name) => json!({ "unit": name }),
    }
}

fn boundary(report: &BoundaryReport) -> Value {
    json!({
        "below": opt_text(&report.below),
        "above": opt_text(&report.above),
        "value": num(report.value),
        "contacts": report.contacts,
        "spread": num(report.spread),
    })
}

fn thickness(report: &ThicknessReport) -> Value {
    json!({
        "unit": report.unit,
        "count": report.count,
        "median": num(report.median),
        "spread": num(report.spread),
        "used": report.used,
    })
}

fn excluded(observation: &ExcludedObservation) -> Value {
    json!({
        "table": target(&observation.table),
        "row": observation.row,
        "unit": opt_text(&observation.unit),
        "reason": observation.reason,
    })
}

fn group(report: &GroupReport) -> Value {
    json!({
        "group": report.group,
        "function": report.function,
        "mode": report.mode,
        "forced": report.forced,
        "boundaries": report.boundaries.iter().map(boundary).collect::<Vec<_>>(),
        "thicknesses": report.thicknesses.iter().map(thickness).collect::<Vec<_>>(),
        "excluded": report.excluded.iter().map(excluded).collect::<Vec<_>>(),
        "value_rows": report.value_rows,
        "blocked": opt_text(&report.blocked),
    })
}

/// Write an update report as a JSON value.
pub fn update_report(report: &UpdateReport) -> Value {
    let reports: Vec<Value> = report
        .reports
        .iter()
        .enumerate()
        .map(|(i, solve)| {
            let dropped: Map<String, Value> = solve
                .dropped
                .iter()
                .map(|d| (d.constraint.clone(), json!(d.count)))
                .collect();
            let mut entry = json!({
                "converged": solve.converged,
                "iterations": solve.iterations,
                "residual": num(solve.residual),
                "max_violation": num(solve.max_violation),
                "warnings": solve.warnings,
                "dropped": dropped,
            });
            // Only the report of an intrusion has the key.
            if let Some(misfit) = report.contact_misfits.get(i).copied().flatten() {
                entry["largest_contact_misfit"] = num(misfit);
            }
            entry
        })
        .collect();
    let build_seconds: Vec<Value> = report
        .build_seconds
        .iter()
        .map(|(name, seconds)| json!([name, num(*seconds)]))
        .collect();
    let excluded_rows: Map<String, Value> = report
        .excluded_rows
        .iter()
        .map(|(name, count)| (name.clone(), json!(count)))
        .collect();
    json!({
        "built": report.built,
        "reports": reports,
        "build_seconds": build_seconds,
        "not_built_events": report.not_built_events,
        "blocked": report.blocked,
        "excluded_rows": excluded_rows,
        "warnings": report.warnings,
        "groups": report.groups.iter().map(group).collect::<Vec<_>>(),
    })
}

/// Write an impact as a JSON value.
pub fn impact(impact: &Impact) -> Value {
    let features: Vec<Value> = impact
        .features
        .iter()
        .map(|(name, effect)| {
            let effect = match effect {
                Effect::NewSolve => "new_solve",
                Effect::ExtentOnly => "extent_only",
            };
            json!([name, effect])
        })
        .collect();
    json!({ "features": features })
}
