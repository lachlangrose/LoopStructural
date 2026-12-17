//! Surfaces and block models from the engine: the marching cubes kernel, the grids, the exact
//! end of a surface at a cut or a fault, and the result types.

pub mod clip;
pub mod grid;
pub mod kernel;
pub mod report;
mod table;

pub use kernel::Isovalues;
pub use report::{BlockModelRequest, BlockModelResult, SkipReason, Skipped, SurfaceResult};
