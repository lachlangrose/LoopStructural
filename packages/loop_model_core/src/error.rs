//! The error type of the model crate.

use crate::model::build::NativeBuildError;
use loop_common_core::error::CoreError;
use std::fmt;

/// An error of the model crate.
#[derive(Debug, Clone)]
pub enum ModelError {
    /// The recipe is not valid. `path` names the key, `reason` tells why.
    Recipe { path: String, reason: String },
    /// The recipe version is not supported.
    RecipeVersion { found: u32, supported: u32 },
    /// The update stopped on request before the named feature was built. The pending edits stay.
    Cancelled { before: String },
    /// A feature that Python defines has no callback.
    NoCallback { feature: String },
    /// The callback of a feature failed.
    Callback { feature: String, reason: String },
    /// The model has no feature of this name.
    UnknownFeature { name: String },
    /// A data table is not valid. `line` is the line in `file`.
    Data {
        file: String,
        line: u64,
        column: String,
        reason: String,
    },
    /// An edit of the model is not valid.
    Edit { reason: String },
    /// `users` need the item `name`.
    InUse { name: String, users: Vec<String> },
    /// The model cannot make the build instructions of a feature.
    Instructions { feature: String, reason: String },
    /// The model has events that the model cannot build.
    UnsupportedEvents { events: Vec<String> },
    /// The solve of a feature did not converge.
    NoConvergence { feature: String },
    /// The model has edits that no update has applied.
    PendingEdits,
    /// The model cannot build these features.
    Blocked { features: Vec<String> },
    /// An error of the core crate.
    Core(CoreError),
    /// An error of a native build.
    Build(NativeBuildError),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::Recipe { path, reason } => write!(f, "recipe error at {path}: {reason}"),
            ModelError::RecipeVersion {
                found: 2,
                supported,
            } => {
                write!(
                    f,
                    "recipe version 2 is not supported (supported: {supported}); convert it with: loop-model convert IN OUT"
                )
            }
            ModelError::RecipeVersion { found, supported } => {
                write!(
                    f,
                    "recipe version {found} is not supported (supported: {supported})"
                )
            }
            ModelError::Cancelled { before } => write!(
                f,
                "the update was cancelled before feature {before} was built; the pending edits are kept"
            ),
            ModelError::NoCallback { feature } => {
                write!(f, "feature {feature} needs a callback, and there is none")
            }
            ModelError::Callback { feature, reason } => {
                write!(f, "the callback of feature {feature} failed: {reason}")
            }
            ModelError::UnknownFeature { name } => write!(f, "unknown feature {name}"),
            ModelError::Data {
                file,
                line,
                column,
                reason,
            } => write!(
                f,
                "data error in {file}, line {line}, column {column}: {reason}"
            ),
            ModelError::Edit { reason } => write!(f, "edit error: {reason}"),
            ModelError::InUse { name, users } => {
                write!(f, "{name} is in use by: {}", users.join(", "))
            }
            ModelError::Instructions { feature, reason } => {
                write!(f, "instruction error for feature {feature}: {reason}")
            }
            ModelError::UnsupportedEvents { events } => {
                write!(f, "unsupported events: {}", events.join(", "))
            }
            ModelError::NoConvergence { feature } => {
                write!(f, "the solve of feature {feature} did not converge")
            }
            ModelError::PendingEdits => write!(f, "there are pending edits, update first"),
            ModelError::Blocked { features } => {
                write!(f, "blocked features: {}", features.join(", "))
            }
            ModelError::Core(e) => write!(f, "{e}"),
            ModelError::Build(e) => write!(f, "build error: {e}"),
        }
    }
}

impl std::error::Error for ModelError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ModelError::Core(e) => Some(e),
            ModelError::Build(e) => Some(e),
            _ => None,
        }
    }
}

impl From<CoreError> for ModelError {
    fn from(e: CoreError) -> Self {
        ModelError::Core(e)
    }
}

impl From<NativeBuildError> for ModelError {
    fn from(e: NativeBuildError) -> Self {
        ModelError::Build(e)
    }
}
