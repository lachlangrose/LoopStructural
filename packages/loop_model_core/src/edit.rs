//! The edits of a model definition.

use crate::data::{CellValue, DataTarget, RawTable};
use crate::definition::Definition;
use crate::error::ModelError;
use crate::impact::Effect;
use crate::recipe::{BoundingBoxEntry, ColumnElement, Feature, UnconformityType};
use crate::relations::Relationship;

/// A change of a model definition.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// Change the rows of a data table.
    Data { target: DataTarget, rows: RowEdit },
    /// Set a setting of a feature. A `value` of `None` removes it.
    Setting {
        feature: String,
        block: SettingsBlock,
        key: String,
        value: Option<serde_json::Value>,
    },
    /// Replace the bounding box.
    BoundingBox(BoundingBoxEntry),
    /// Add a feature. `data` becomes its inline data source.
    AddFeature {
        entry: Box<Feature>,
        data: Option<RawTable>,
    },
    /// Remove a feature.
    RemoveFeature { name: String },
    /// Add a relationship.
    AddRelationship(Relationship),
    /// Remove a relationship.
    RemoveRelationship(Relationship),
    /// Change the value and the type of an unconformity.
    SetUnconformity {
        feature: String,
        value: f64,
        new_value: f64,
        kind: UnconformityType,
    },
    /// Change the stratigraphic column.
    Column(ColumnEdit),
}

/// A change of the rows of a table.
#[derive(Debug, Clone, PartialEq)]
pub enum RowEdit {
    /// Set one cell.
    Set {
        row: usize,
        column: String,
        value: CellValue,
    },
    /// Add the rows of a table.
    Add(RawTable),
    /// Remove the rows with these indices.
    Remove(Vec<usize>),
}

/// The settings block of a feature.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsBlock {
    /// The settings of the feature.
    Main,
    /// The settings of the fold.
    Fold,
    /// The settings of the frame.
    Frame,
}

/// A change of the stratigraphic column.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnEdit {
    /// Insert an element at `index`.
    Insert {
        index: usize,
        element: ColumnElement,
    },
    /// Remove an element.
    Remove { uuid: String },
    /// Replace an element.
    Replace {
        uuid: String,
        element: ColumnElement,
    },
    /// Set the foliation of the group of a unit.
    MapGroup {
        unit_uuid: String,
        feature: Option<String>,
    },
}

/// Apply `edit` to `def`. Return the direct effects.
pub(crate) fn apply(def: &mut Definition, edit: Edit) -> Result<Vec<(String, Effect)>, ModelError> {
    let _ = (def, edit);
    Err(ModelError::Edit {
        reason: "not implemented".into(),
    })
}
