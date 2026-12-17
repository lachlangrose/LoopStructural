//! Write an update report and an impact as JSON values.

use crate::api::UpdateReport;
use crate::impact::Impact;

/// Write an update report as a JSON value.
pub fn update_report(report: &UpdateReport) -> serde_json::Value {
    let _ = report;
    serde_json::Value::Null
}

/// Write an impact as a JSON value.
pub fn impact(impact: &Impact) -> serde_json::Value {
    let _ = impact;
    serde_json::Value::Null
}
