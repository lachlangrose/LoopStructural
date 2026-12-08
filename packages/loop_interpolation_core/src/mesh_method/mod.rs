//! Interpolation methods on tetrahedral meshes (PLI and P2).

pub(crate) mod bounds;
pub(crate) mod evaluate;
pub mod factory;
pub mod method;
pub(crate) mod points;
pub(crate) mod regularise;
pub(crate) mod rows;
pub(crate) mod support;
pub(crate) mod view;

pub use method::{MeshMethod, P2Method, PliMethod};
pub use rows::SampleRule;
