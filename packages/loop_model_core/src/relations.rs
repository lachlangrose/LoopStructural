//! The events of a model, their relationships and the build order.

use crate::definition::Definition;
use crate::error::ModelError;
use crate::recipe::{AbutEntry, CutEntry, RegionEntry, UnconformityType};

/// The kind of an event.
#[derive(Debug, Clone, PartialEq)]
pub enum EventKind {
    /// A foliation.
    Foliation,
    /// A fault.
    Fault,
    /// A domain fault.
    DomainFault,
    /// A fold frame.
    FoldFrame,
    /// A folded foliation.
    FoldedFoliation,
    /// A folded fold frame.
    FoldedFoldFrame,
    /// An unconformity.
    Unconformity,
}

/// One geological event of a model.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// The feature name. For an unconformity, the name of the base feature.
    pub name: String,
    /// The kind of the event.
    pub kind: EventKind,
    /// The value of the base feature. Unconformity only.
    pub value: Option<f64>,
    /// The type of the contact. `None` is a cut with no match.
    pub contact: Option<UnconformityType>,
    /// The feature has a `frame` block.
    pub frame_block: bool,
}

/// A link from one event to a different event.
#[derive(Debug, Clone, PartialEq)]
pub enum Relationship {
    /// A fault displaces the target.
    FaultActs { target: String, fault: String },
    /// The target abuts a fault.
    Abut { target: String, entry: AbutEntry },
    /// The target is a splay of the host.
    Splay { target: String, host: String },
    /// A fold frame folds the target.
    Folds { target: String, frame: String },
    /// A cut of the target.
    Cut { target: String, entry: CutEntry },
    /// A region of the target.
    Region { target: String, entry: RegionEntry },
    /// The feature is the base of an unconformity.
    UnconformityBase {
        feature: String,
        value: f64,
        kind: UnconformityType,
    },
}

impl Definition {
    /// Return the events of the model.
    pub fn events(&self) -> Vec<Event> {
        Vec::new()
    }

    /// Return the relationships of the model.
    pub fn relationships(&self) -> Vec<Relationship> {
        Vec::new()
    }

    /// Return the feature names in the order of the build.
    pub fn build_order(&self) -> Result<Vec<String>, ModelError> {
        Err(ModelError::Edit {
            reason: "not implemented".into(),
        })
    }
}
