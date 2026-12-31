//! Progress events and cancel control of a model update.

use std::sync::atomic::AtomicBool;

/// The stage of a feature in an update.
///
/// Variants
/// --------
/// Start
///     The build of the feature starts.
/// End
///     The build of the feature ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Start,
    End,
}

/// One progress event of an update.
///
/// Parameters
/// ----------
/// feature : String
///     The name of the feature.
/// stage : Stage
///     `Start` or `End` of the build of the feature.
/// index : usize
///     The position of the solve in the update: 1 for the first solve,
///     2 for the next.
/// seconds : Option<f64>
///     The build time of the feature. `None` for `Start`. NaN on
///     `wasm32-unknown-unknown`, which has no clock.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressEvent {
    pub feature: String,
    pub stage: Stage,
    pub index: usize,
    pub seconds: Option<f64>,
}

/// The progress callback and the cancel flag of an update.
///
/// Parameters
/// ----------
/// progress : Option<&dyn Fn(&ProgressEvent) + Sync>
///     Called for each event. `None` means no calls.
/// cancel : Option<&AtomicBool>
///     When the flag is set, also before the update, the update stops soon: each solver
///     reads the flag before each iteration. A step that prepares a solve runs to its end.
///     The update does not reset the flag. The caller does this.
#[derive(Clone, Copy, Default)]
pub struct UpdateControl<'a> {
    pub progress: Option<&'a (dyn Fn(&ProgressEvent) + Sync)>,
    pub cancel: Option<&'a AtomicBool>,
}
