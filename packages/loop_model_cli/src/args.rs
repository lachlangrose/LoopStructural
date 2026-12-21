//! The command line arguments of `loop-model`.

use std::path::PathBuf;

use loop_model_core::data::VectorType;

use clap::{Args, Parser, Subcommand, ValueEnum};

/// Build, evaluate and convert geological models from a recipe.
#[derive(Debug, Parser)]
#[command(name = "loop-model", version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// The commands of `loop-model`.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Build a model from a recipe and write the result to a folder.
    Build(BuildArgs),
    /// Evaluate a built model at the points of a file.
    Evaluate(EvaluateArgs),
    /// Convert a recipe or model file to the current format.
    Convert(ConvertArgs),
}

/// The arguments of `loop-model build`.
#[derive(Debug, Args)]
pub struct BuildArgs {
    /// The recipe file.
    pub recipe: PathBuf,
    /// The output folder.
    #[arg(long)]
    pub out: PathBuf,
    /// Replace the output folder if it exists.
    #[arg(long)]
    pub force: bool,
    /// The number of threads.
    #[arg(long)]
    pub threads: Option<usize>,
    /// Do not use the saved fields of the recipe.
    #[arg(long)]
    pub no_saved_fields: bool,
    /// Write the surfaces.
    #[arg(long)]
    pub surfaces: bool,
    /// Write the block model.
    #[arg(long)]
    pub block_model: bool,
    /// The number of cells of the block model in x, y and z.
    #[arg(long, num_args = 3, value_names = ["NX", "NY", "NZ"])]
    pub cells: Option<Vec<usize>>,
    /// Write the summary as JSON.
    #[arg(long)]
    pub json: bool,
    /// Write the progress to the error output.
    #[arg(long)]
    pub progress: bool,
}

/// The arguments of `loop-model evaluate`.
#[derive(Debug, Args)]
pub struct EvaluateArgs {
    /// The recipe file.
    pub recipe: PathBuf,
    /// The file of the points.
    #[arg(long)]
    pub points: PathBuf,
    /// The output file.
    #[arg(long)]
    pub out: PathBuf,
    /// What to evaluate: value:<feature>, gradient:<feature>, ids, displacement
    /// or displacement:<fault>.
    #[arg(long)]
    pub what: String,
    /// The number of threads.
    #[arg(long)]
    pub threads: Option<usize>,
}

/// The arguments of `loop-model convert`.
#[derive(Debug, Args)]
pub struct ConvertArgs {
    /// The input file.
    #[arg(name = "IN")]
    pub input: PathBuf,
    /// The output file.
    #[arg(name = "OUT")]
    pub output: PathBuf,
    /// Accept a conversion that changes the result.
    #[arg(long)]
    pub accept_differences: bool,
    /// Convert a CSV table: import strike, dip, polarity and old vector columns, or export
    /// strike and dip. IN and OUT are then CSV tables.
    #[arg(long, value_enum)]
    pub orientations: Option<OrientationMode>,
    /// The vector type of imported strike and dip rows.
    #[arg(long, value_enum, default_value_t = VectorTypeArg::Gradient)]
    pub vector_type: VectorTypeArg,
}

/// The mode of `loop-model convert --orientations`.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum OrientationMode {
    /// Write the columns `vx`, `vy`, `vz` and `vector_type`.
    Import,
    /// Write the columns `strike` and `dip`.
    Export,
}

/// The value of `--vector-type`.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum VectorTypeArg {
    /// The vector is the normal of the surface.
    Normal,
    /// The vector is parallel to the gradient.
    Gradient,
    /// The vector is in the surface.
    Tangent,
}

impl From<VectorTypeArg> for VectorType {
    fn from(value: VectorTypeArg) -> Self {
        match value {
            VectorTypeArg::Normal => VectorType::Normal,
            VectorTypeArg::Gradient => VectorType::Gradient,
            VectorTypeArg::Tangent => VectorType::Tangent,
        }
    }
}
