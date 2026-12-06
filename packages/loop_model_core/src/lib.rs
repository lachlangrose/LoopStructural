//! Native model evaluation for LoopStructural: fault restoration, field values and gradients.

pub mod api;
pub mod error;
pub mod fault;
#[cfg(feature = "recipe")]
pub mod fields_file;
pub mod mesh;
pub mod model;
#[cfg(feature = "recipe")]
pub mod recipe;

pub use api::{Engine, FeatureCallback, JobSource, LoadOptions, UpdateReport};
pub use error::ModelError;
#[cfg(feature = "recipe")]
pub use fields_file::{SolvedFields, load_solved_fields};
#[cfg(feature = "recipe")]
pub use recipe::Recipe;

#[cfg(feature = "python")]
mod python;
