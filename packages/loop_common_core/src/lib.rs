//! Common types shared by the native core crates.

pub mod error;
pub mod grid;
pub mod report;

pub use error::{BoundKind, CoreError, ViolatedConstraint};
pub use grid::StructuredGrid3D;
pub use report::SolveReport;
