//! Native model evaluation for LoopStructural: fault restoration, field values and gradients.

pub mod api;
#[cfg(feature = "recipe")]
pub mod convert;
#[cfg(feature = "recipe")]
pub mod data;
#[cfg(feature = "recipe")]
pub mod definition;
#[cfg(feature = "recipe")]
pub mod edit;
#[cfg(feature = "recipe")]
pub mod edit_json;
pub mod error;
#[cfg(feature = "recipe")]
mod extents;
pub mod fault;
#[cfg(feature = "recipe")]
pub mod fields_file;
#[cfg(feature = "recipe")]
pub(crate) mod fold_fit;
pub mod frame_check;
pub mod frame_direction;
#[cfg(feature = "recipe")]
mod groups;
#[cfg(feature = "recipe")]
pub mod history;
#[cfg(feature = "recipe")]
mod history_edit;
#[cfg(feature = "recipe")]
pub mod impact;
#[cfg(feature = "recipe")]
mod instructions;
#[cfg(feature = "recipe")]
pub mod load;
pub mod mesh;
pub mod model;
#[cfg(feature = "recipe")]
pub mod observations;
#[cfg(feature = "recipe")]
pub mod orientation;
pub mod progress;
#[cfg(feature = "recipe")]
pub mod recipe;
#[cfg(feature = "recipe")]
mod region_frame;
#[cfg(feature = "recipe")]
pub mod relations;
#[cfg(feature = "recipe")]
pub mod report_json;
#[cfg(feature = "recipe")]
mod save;
pub mod surfaces;
#[cfg(all(test, feature = "recipe"))]
mod test_v3;
mod timer;

#[cfg(feature = "recipe")]
pub use api::Model;
pub use api::{FeatureCallback, JobSource, LoadOptions, UpdateReport};
#[cfg(feature = "recipe")]
pub use data::{CellValue, DataTarget, InlineFrame, PreparedData, RawColumn, RawTable};
#[cfg(feature = "recipe")]
pub use definition::Definition;
#[cfg(feature = "recipe")]
pub use edit::{Edit, RowEdit, SettingsBlock};
pub use error::ModelError;
#[cfg(feature = "recipe")]
pub use extents::Extent;
#[cfg(feature = "recipe")]
pub use fields_file::{
    FieldGrid, FieldSupport, SavedFold, SavedProfile, SolvedField, SolvedFields,
    load_solved_fields, load_solved_fields_bytes, solved_fields_bytes, write_solved_fields,
};
#[cfg(feature = "recipe")]
pub use fold_fit::{ProfileSource, Semivariogram};
#[cfg(feature = "recipe")]
pub use history::{
    ContactType, GroupMode, History, HistoryEvent, HistoryGroup, HistoryRecipe, HistoryUnit,
    UnitDataKind,
};
#[cfg(feature = "recipe")]
pub use history_edit::HistoryEdit;
#[cfg(feature = "recipe")]
pub use impact::{Effect, Impact};
#[cfg(feature = "recipe")]
pub use instructions::{FaultGeometry, FaultInstructions, FoldInstructions};
#[cfg(feature = "recipe")]
pub use load::recipe_digest;
#[cfg(feature = "recipe")]
pub use model::fold::{AxisSource, FoldReport, ProfileReport};
#[cfg(feature = "recipe")]
pub use observations::{
    BoundaryReport, ExcludedObservation, GroupReport, OPEN_BOUND, ThicknessReport,
};
pub use progress::{ProgressEvent, Stage, UpdateControl};
#[cfg(feature = "recipe")]
pub use recipe::Recipe;
#[cfg(feature = "recipe")]
pub use relations::{Event, EventKind, Relationship};
pub use surfaces::{
    BlockModelRequest, BlockModelResult, Isovalues, SkipReason, Skipped, SurfaceResult,
};
