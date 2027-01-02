//! The API of the model crate: the `Model` and its traits.

use crate::error::ModelError;
use crate::model::ModelSnapshot;
use crate::model::build::Job;
use loop_common_core::report::SolveReport;

/// A callback that evaluates a feature that Python defines.
pub trait FeatureCallback: Send + Sync {
    /// Evaluate the feature. `points` holds 3n world values. Return n values.
    fn evaluate(&self, feature: &str, points: &[f64]) -> Result<Vec<f64>, String>;
}

/// A source of build jobs for the stale features.
pub trait JobSource: Send + Sync {
    /// Return the build job of one stale feature.
    fn job(&self, feature: &str, model: &ModelSnapshot) -> Result<Job, ModelError>;
}

/// Options for the load of a model.
#[derive(Debug, Clone)]
pub struct LoadOptions {
    /// Read the solved fields from the fields file.
    pub solved_fields: bool,
    /// The number of threads to use.
    pub threads: usize,
}

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions {
            solved_fields: true,
            threads: 1,
        }
    }
}

/// The result of an update.
#[derive(Debug, Clone)]
pub struct UpdateReport {
    /// The names of the features that the update built, in build order.
    pub built: Vec<String>,
    /// The solve reports of the built features.
    pub reports: Vec<SolveReport>,
    /// For each solved job, its name and its build time in seconds, in build order. The time is NaN
    /// on `wasm32-unknown-unknown`, which has no clock.
    pub build_seconds: Vec<(String, f64)>,
    /// The events of the recipe that the update cannot build.
    pub not_built_events: Vec<String>,
    /// The features that the update did not build because a relationship blocks them.
    pub blocked: Vec<String>,
    /// For each feature with excluded data rows, its name and the number of these rows.
    pub excluded_rows: Vec<(String, usize)>,
    /// The warnings of the update.
    pub warnings: Vec<String>,
    /// The frame checks of the distance jobs (spec 035).
    pub frames: Vec<crate::frame_check::FrameCheck>,
    /// The reports of the groups that the update built, oldest group first.
    #[cfg(feature = "recipe")]
    pub groups: Vec<crate::observations::GroupReport>,
}

/// A difference of a datum above this part of the range of the solved values gives a warning.
#[cfg(feature = "recipe")]
const DATA_TOLERANCE: f64 = 1e-3;

/// The warnings of one frame check. `values` are the solved node values of the coordinate.
#[cfg(feature = "recipe")]
fn frame_warnings(check: &crate::frame_check::FrameCheck, values: &[f64]) -> Vec<String> {
    let name = format!("Frame {}, coordinate {}", check.frame, check.coordinate);
    let percentage = |n: usize| 100.0 * n as f64 / check.nodes as f64;
    let mut out = Vec::new();
    if check.closed > 0 {
        out.push(format!(
            "{name}: {} nodes ({:.1} %) are on closed streamlines or on streamlines that cross \
             the start surface two times.",
            check.closed,
            percentage(check.closed)
        ));
    }
    let finite = values.iter().copied().filter(|v| v.is_finite());
    let (low, high) = finite.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
        (low.min(v), high.max(v))
    });
    let limit = DATA_TOLERANCE * (high - low);
    let mut wrong = check.data.iter().filter_map(|d| {
        let difference = d.difference.filter(|x| x.abs() > limit)?;
        Some((d, d.path_value?, difference))
    });
    if let Some((d, path_value, difference)) = wrong.next() {
        out.push(format!(
            "{name}: {} data differ from the path length to the start surface by more than \
             0.1 % of the range. The first is value row {}: value {}, path value {path_value}, \
             difference {difference}.",
            1 + wrong.count(),
            d.row,
            d.value
        ));
    }
    if 2 * check.undefined > check.nodes {
        out.push(format!(
            "{name}: there is no direction at {:.1} % of the nodes. The distance is not \
             reliable there.",
            percentage(check.undefined)
        ));
    }
    if check.unconnected > 0 {
        out.push(format!(
            "{name}: {} nodes do not connect to the start surface. Their values are \
             extrapolated.",
            check.unconnected
        ));
    }
    out
}

/// Move the frame checks of `build` to `report` and add their warnings.
#[cfg(feature = "recipe")]
fn take_frame_checks(report: &mut UpdateReport, build: &mut [crate::model::build::BuildReport]) {
    for r in build {
        if let Some(check) = r.frame_check.take() {
            report.warnings.extend(frame_warnings(&check, &r.values));
            report.frames.push(check);
        }
    }
}

#[cfg(feature = "recipe")]
pub use engine::Model;

#[cfg(feature = "recipe")]
mod engine;

#[cfg(all(test, feature = "recipe"))]
mod frame_report_tests {
    use super::{UpdateReport, frame_warnings};
    use crate::frame_check::{DatumCheck, FrameCheck};

    #[test]
    fn no_direction_warns_and_nan_is_null_in_the_json() {
        let check = FrameCheck {
            frame: "f".into(),
            coordinate: 1,
            nodes: 4,
            unconnected: 0,
            closed: 0,
            undefined: 3,
            data_offset: f64::NAN,
            data: vec![DatumCheck {
                row: 0,
                point: [f64::INFINITY, 0.0, 0.0],
                value: f64::NAN,
                path_value: Some(f64::NAN),
                difference: Some(f64::NAN),
                partner: None,
            }],
            flags: Vec::new(),
        };
        assert_eq!(
            frame_warnings(&check, &[0.0, 1.0]),
            [
                "Frame f, coordinate 1: there is no direction at 75.0 % of the nodes. The \
              distance is not reliable there."
            ]
        );
        let report = UpdateReport {
            built: Vec::new(),
            reports: Vec::new(),
            build_seconds: Vec::new(),
            not_built_events: Vec::new(),
            blocked: Vec::new(),
            excluded_rows: Vec::new(),
            warnings: Vec::new(),
            frames: vec![check],
            groups: Vec::new(),
        };
        let text = crate::report_json::update_report(&report).to_string();
        let json: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        let frame = &json["frames"][0];
        assert!(frame["data_offset"].is_null());
        for key in ["value", "path_value", "difference"] {
            assert!(frame["data"][0][key].is_null(), "{key}: {frame}");
        }
        assert!(frame["data"][0]["point"][0].is_null());
    }
}
