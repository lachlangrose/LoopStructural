//! The solved field.
//!
//! The type is the shared `GridField` of `loop_common_core`. A solve gives a field with no frame.

pub use loop_common_core::grid_field::{FieldData, GridField};

/// A solved field and its grid.
pub type Field = GridField;
