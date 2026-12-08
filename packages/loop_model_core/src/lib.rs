//! Native model evaluation for LoopStructural: fault restoration, field values and gradients.

pub mod api;
#[cfg(feature = "recipe")]
pub mod data;
pub mod error;
pub mod fault;
#[cfg(feature = "recipe")]
pub mod fields_file;
#[cfg(feature = "recipe")]
pub mod load;
pub mod mesh;
pub mod model;
#[cfg(feature = "recipe")]
pub mod recipe;

#[cfg(feature = "recipe")]
pub use api::Engine;
pub use api::{FeatureCallback, JobSource, LoadOptions, UpdateReport};
#[cfg(feature = "recipe")]
pub use data::{CellValue, DataTarget, InlineFrame, PreparedData, RawColumn, RawTable};
pub use error::ModelError;
#[cfg(feature = "recipe")]
pub use fields_file::{SolvedFields, load_solved_fields};
#[cfg(feature = "recipe")]
pub use load::recipe_digest;
#[cfg(feature = "recipe")]
pub use recipe::Recipe;
