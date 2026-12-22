//! Common types shared by the native core crates.

pub mod bbox;
pub mod error;
pub mod evaluate;
pub mod factory;
pub mod grid;
pub mod grid_field;
pub mod interpolator;
pub mod mesh;
pub mod observation;
pub mod report;
pub mod support_constraint;
pub mod support_rules;
pub mod transform;

pub use error::{BoundKind, CoreError, ViolatedConstraint};
pub use grid::StructuredGrid3D;
pub use grid_field::{FieldData, GridField};
pub use mesh::{
    BARY_TOL, ElementQuality, ElementSearch, FaceQuadrature, Faces, Located, Location, MeshError,
    MeshOverrides, NO_ELEMENT, NO_NEIGHBOUR, Obb, Order, Orientation, QualityReport, TetgenSource,
    TetraSupport, read_tetgen, read_tetgen_paths,
};
pub use report::SolveReport;
