//! The API of the model crate: the `Engine` and its traits.

use crate::error::ModelError;
use crate::model::Model;
use crate::model::build::Job;
use loop_common_core::factory::MethodFactory;
use loop_common_core::report::SolveReport;
use std::sync::Arc;

/// A callback that evaluates a feature that Python defines.
pub trait FeatureCallback: Send + Sync {
    /// Evaluate the feature. `points` holds 3n world values. Return n values.
    fn evaluate(&self, feature: &str, points: &[f64]) -> Result<Vec<f64>, String>;
}

/// A source of build jobs for the stale features.
pub trait JobSource: Send + Sync {
    /// Return the build job of one stale feature.
    fn job(&self, feature: &str, model: &Model) -> Result<Job, ModelError>;
}

/// Options for the load of a model.
#[derive(Debug, Clone)]
pub struct LoadOptions {
    /// Read the solved fields from the fields file.
    pub solved_fields: bool,
    /// The number of threads to use.
    pub threads: usize,
}

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions {
            solved_fields: true,
            threads: 1,
        }
    }
}

/// The result of an update.
#[derive(Debug, Clone)]
pub struct UpdateReport {
    /// The names of the features that the update built, in build order.
    pub built: Vec<String>,
    /// The solve reports of the built features.
    pub reports: Vec<SolveReport>,
}

/// A model with its recipe. It owns all its data and shares nothing with other engines.
pub struct Engine {
    _private: (),
}

impl Engine {
    /// Make an engine from a recipe file.
    pub fn from_recipe_file(
        path: &std::path::Path,
        factory: Arc<dyn MethodFactory>,
        opts: LoadOptions,
    ) -> Result<Engine, ModelError> {
        let _ = (path, factory, opts);
        todo!()
    }

    /// Make an engine from recipe text. `base` is the folder for relative paths.
    pub fn from_recipe_str(
        text: &str,
        json: bool,
        base: Option<&std::path::Path>,
        factory: Arc<dyn MethodFactory>,
        opts: LoadOptions,
    ) -> Result<Engine, ModelError> {
        let _ = (text, json, base, factory, opts);
        todo!()
    }

    /// Set the callback for the features that Python defines.
    pub fn set_callback(&mut self, cb: Arc<dyn FeatureCallback>) {
        let _ = cb;
        todo!()
    }

    /// Set the source of the build jobs.
    pub fn set_job_source(&mut self, js: Arc<dyn JobSource>) {
        let _ = js;
        todo!()
    }

    /// Add a feature that the caller defines (for example in Python). It is not in the recipe.
    /// It depends on the named features, joins the stale set, and the callback evaluates it.
    /// A name that is in use gives `Recipe`. An unknown dependency gives `UnknownFeature`.
    pub fn add_external_feature(
        &mut self,
        name: &str,
        depends_on: &[&str],
    ) -> Result<(), ModelError> {
        let _ = (name, depends_on);
        todo!()
    }

    /// Return the current snapshot of the model.
    pub fn model(&self) -> &Model {
        let _ = &self._private;
        todo!()
    }

    /// Return the names of the stale features, in build order.
    pub fn stale(&self) -> Vec<String> {
        todo!()
    }

    /// Mark a feature as changed. The features that depend on it become stale.
    pub fn mark_changed(&mut self, feature: &str) -> Result<(), ModelError> {
        let _ = feature;
        todo!()
    }

    /// Build only the stale features. On an error, the last good snapshot stays.
    pub fn update(&mut self) -> Result<UpdateReport, ModelError> {
        todo!()
    }

    /// Evaluate a feature at 3n world values. The result is NaN outside the feature.
    pub fn evaluate_feature(&self, name: &str, points: &[f64]) -> Result<Vec<f64>, ModelError> {
        let _ = (name, points);
        todo!()
    }

    /// Return the unit id for each of 3n world values.
    pub fn evaluate_ids(&self, points: &[f64]) -> Result<Vec<i64>, ModelError> {
        let _ = points;
        todo!()
    }
}
