//! The command line arguments of `loop-model`.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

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
}
