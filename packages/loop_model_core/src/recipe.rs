//! The reader of the model recipe.
//!
//! The types follow the definitions of the schema `recipe_v2.schema.json`.
//! Where the schema has `oneOf`, the Rust type is an enum with an internal tag
//! (`kind` or `type`). Where the schema has `anyOf` of unlike types, the Rust
//! type is an untagged enum.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::data::InlineFrame;
use crate::error::ModelError;

/// The schema name of a recipe.
const SCHEMA_NAME: &str = "LoopStructural.GeologicalModelRecipe";
/// The recipe version that this reader supports.
const SUPPORTED_VERSION: u32 = 2;

/// A parsed recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// The `model` key.
    pub model: ModelSection,
    /// The `schema` key.
    pub schema: String,
    /// The `version` key.
    pub version: u32,
}

/// A number or a list of three numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ScalarOrVec3 {
    /// One number.
    Scalar(f64),
    /// Three numbers.
    Vector([f64; 3]),
}

/// A colour: a name or a list of numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Colour {
    /// A colour name or a hex string.
    Text(String),
    /// The numbers of the colour.
    Numbers(Vec<f64>),
}

/// An element of a column: a unit or an unconformity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ColumnElement {
    /// A unit.
    Unit(UnitEntry),
    /// An unconformity of the column.
    Unconformity(ColumnUnconformityEntry),
}

/// A source of data: inline or a file reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DataSource {
    /// Data in the recipe.
    Inline(InlineDataSource),
    /// Data in a file.
    Reference(ReferenceDataSource),
}

/// A function of a fault profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FunctionSpec {
    /// The function that is always one.
    Ones(OnesFunction),
    /// The function that is always zero.
    Zeros(ZerosFunction),
    /// The smooth peak function.
    SmoothPeak(SmoothPeakFunction),
    /// A cubic function.
    Cubic(CubicFunction),
    /// Two functions, one for each side.
    Composite(Box<CompositeFunction>),
}

/// The `OnesFunction` definition of the schema. The `type` key is the tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnesFunction {}

/// The `ZerosFunction` definition of the schema. The `type` key is the tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZerosFunction {}

/// The `SmoothPeakFunction` definition of the schema. The `type` key is the tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmoothPeakFunction {}

/// The `BaseFaultProfile` definition of the schema. The `type` key is the tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseFaultProfile {}

/// The `BaseFault3DProfile` definition of the schema. The `type` key is the tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseFault3DProfile {}

/// A fault displacement profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Profile {
    /// The profile `BaseFault`.
    BaseFault(BaseFaultProfile),
    /// The profile `BaseFault3D`.
    BaseFault3D(BaseFault3DProfile),
    /// A profile from three functions.
    #[serde(rename = "displacement")]
    Displacement(Box<DisplacementProfile>),
}

/// A feature of the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Feature {
    /// A foliation.
    Foliation(Box<FoliationEntry>),
    /// A fault.
    Fault(Box<FaultEntry>),
    /// A domain fault.
    DomainFault(Box<DomainFaultEntry>),
    /// A fold frame.
    FoldFrame(Box<FoldFrameEntry>),
    /// A folded foliation.
    FoldedFoliation(Box<FoldedFoliationEntry>),
    /// A folded fold frame.
    FoldedFoldFrame(Box<FoldedFoldFrameEntry>),
}

/// The list of interpolator types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterpolatorType {
    /// Finite difference interpolation.
    FDI,
    /// Piecewise linear interpolation.
    PLI,
    /// Linear tetrahedral elements.
    P1,
    /// Quadratic tetrahedral elements.
    P2,
    /// Quadratic elements for folds.
    P2Fold,
    /// Discrete fold interpolation.
    DFI,
    /// FDI with constant norm.
    #[serde(rename = "FDI_CN")]
    FdiCn,
    /// P1 with constant norm.
    #[serde(rename = "P1_CN")]
    P1Cn,
}

/// The rule that samples a constraint in an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleRule {
    /// The centre of the element.
    Centroid,
    /// Four Gauss points.
    Gauss4,
}

/// The type of a fold profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileType {
    /// A Fourier series.
    #[serde(rename = "FOURIER_SERIES")]
    FourierSeries,
    /// A trigonometric function.
    #[serde(rename = "TRIGONOMETRIC")]
    Trigonometric,
}

/// The action for the alignment of the fold gradient.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DgzAlignment {
    /// Do nothing.
    None,
    /// Give a warning.
    Warn,
    /// Correct the alignment.
    Correct,
}

/// The side of a cut that the model keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// Keep the part below the value.
    Below,
    /// Keep the part above the value.
    Above,
}

/// The type of an unconformity in a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnUnconformityType {
    /// An erosion surface.
    Erode,
    /// An onlap surface.
    Onlap,
}

/// The type of an unconformity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnconformityType {
    /// An erosional unconformity.
    Erosional,
    /// An onlap unconformity.
    Onlap,
}

/// The kind of a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionKind {
    /// The whole model.
    Everywhere,
    /// The positive side.
    Positive,
    /// The negative side.
    Negative,
}

/// The kind of a cubic constraint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CubicConstraintType {
    /// A value constraint.
    Value,
    /// A gradient constraint.
    Gradient,
}

/// The side of a fault in an `AbutEntry`. The schema allows only 1 and -1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The value 1.
    Positive,
    /// The value -1.
    Negative,
}

impl Serialize for Side {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(match self {
            Side::Positive => 1,
            Side::Negative => -1,
        })
    }
}

impl<'de> Deserialize<'de> for Side {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match i64::deserialize(deserializer)? {
            1 => Ok(Side::Positive),
            -1 => Ok(Side::Negative),
            other => Err(serde::de::Error::custom(format!(
                "side must be 1 or -1, found {other}"
            ))),
        }
    }
}

/// The `AbutEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbutEntry {
    /// The `fault` key.
    pub fault: String,
    /// The `side` key.
    pub side: Side,
}

/// The `BoundingBoxEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundingBoxEntry {
    /// The `local_origin` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_origin: Option<[f64; 3]>,
    /// The `local_rotation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_rotation: Option<[[f64; 3]; 3]>,
    /// The `maximum` key.
    pub maximum: [f64; 3],
    /// The `nsteps` key.
    pub nsteps: [i64; 3],
    /// The `origin` key.
    pub origin: [f64; 3],
}

/// The `ColumnEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnEntry {
    /// The `elements` key.
    pub elements: Vec<ColumnElement>,
    /// The `group_mapping` key.
    pub group_mapping: BTreeMap<String, String>,
}

/// The `ColumnUnconformityEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnUnconformityEntry {
    /// The `name` key.
    pub name: String,
    /// The `unconformity_type` key.
    pub unconformity_type: ColumnUnconformityType,
    /// The `uuid` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
}

/// The `CompositeFunction` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositeFunction {
    /// The `negative` key.
    pub negative: FunctionSpec,
    /// The `positive` key.
    pub positive: FunctionSpec,
}

/// The `CubicConstraint` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CubicConstraint {
    /// The `type` key.
    #[serde(rename = "type")]
    pub kind: CubicConstraintType,
    /// The `x` key.
    pub x: f64,
    /// The `y` key.
    pub y: f64,
}

/// The `CubicFunction` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CubicFunction {
    /// The `constraints` key.
    pub constraints: Vec<CubicConstraint>,
    /// The `lim` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lim: Option<[f64; 2]>,
    /// The `max` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// The `min` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
}

/// The `CutEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutEntry {
    /// The `feature` key.
    pub feature: String,
    /// The `keep` key.
    pub keep: Keep,
    /// The `value` key.
    pub value: f64,
}

/// The `DisplacementProfile` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplacementProfile {
    /// The `gx` key.
    pub gx: FunctionSpec,
    /// The `gy` key.
    pub gy: FunctionSpec,
    /// The `gz` key.
    pub gz: FunctionSpec,
    /// The `scale` key.
    pub scale: f64,
}

/// The `DomainFaultEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainFaultEntry {
    /// The `cut_by` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_by: Option<Vec<CutEntry>>,
    /// The `faults` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faults: Option<Vec<String>>,
    /// The `name` key.
    pub name: String,
    /// The `regions` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regions: Option<Vec<RegionEntry>>,
    /// The `settings` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<ScalarSettings>,
}

/// The `FaultEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaultEntry {
    /// The `abuts` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abuts: Option<Vec<AbutEntry>>,
    /// The `cut_by` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_by: Option<Vec<CutEntry>>,
    /// The `data_source` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The `displacement` key.
    pub displacement: f64,
    /// The `faults` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faults: Option<Vec<String>>,
    /// The `geometry_updates` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geometry_updates: Option<Vec<GeometryUpdate>>,
    /// The `name` key.
    pub name: String,
    /// The `profile` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<Profile>,
    /// The `regions` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regions: Option<Vec<RegionEntry>>,
    /// The `settings` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<FaultSettings>,
    /// The `splays` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub splays: Option<Vec<String>>,
    /// The `steps` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<i64>,
}

/// The `FaultSettings` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaultSettings {
    /// The `buffer` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<f64>,
    /// The `cpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpw: Option<f64>,
    /// The `fault_bounding_box_buffer` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_bounding_box_buffer: Option<f64>,
    /// The `fault_buffer` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_buffer: Option<f64>,
    /// The `fault_center` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_center: Option<[f64; 3]>,
    /// The `fault_dip` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_dip: Option<f64>,
    /// The `fault_dip_anisotropy` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_dip_anisotropy: Option<f64>,
    /// The `fault_normal_vector` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_normal_vector: Option<[f64; 3]>,
    /// The `fault_pitch` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_pitch: Option<f64>,
    /// The `fault_slip_vector` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_slip_vector: Option<[f64; 3]>,
    /// The `fault_trace_anisotropy` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_trace_anisotropy: Option<f64>,
    /// The `force_mesh_geometry` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub force_mesh_geometry: Option<bool>,
    /// The `gpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpw: Option<f64>,
    /// The `intermediate_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intermediate_axis: Option<f64>,
    /// The `interpolatortype` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpolatortype: Option<InterpolatorType>,
    /// The `ipw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipw: Option<f64>,
    /// The `major_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub major_axis: Option<f64>,
    /// The `minor_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minor_axis: Option<f64>,
    /// The `nelements` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nelements: Option<f64>,
    /// The `npw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub npw: Option<f64>,
    /// The `orthogonal_sample_rule` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orthogonal_sample_rule: Option<SampleRule>,
    /// The `points` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<bool>,
    /// The `position_tolerance` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_tolerance: Option<f64>,
    /// The `regularisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regularisation: Option<ScalarOrVec3>,
    /// The `solver` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver: Option<String>,
    /// The `solver_kwargs` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver_kwargs: Option<SolverKwargs>,
    /// The `step` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<i64>,
    /// The `tol` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tol: Option<f64>,
    /// The `tpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tpw: Option<f64>,
    /// The `w1` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w1: Option<f64>,
    /// The `w2` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w2: Option<f64>,
    /// The `w3` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w3: Option<f64>,
}

/// The `FoldBlock` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldBlock {
    /// The `fold_frame` key.
    pub fold_frame: String,
    /// The `settings` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<FoldSettings>,
}

/// The `FoldFrameEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldFrameEntry {
    /// The `cut_by` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_by: Option<Vec<CutEntry>>,
    /// The `data_source` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The `faults` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faults: Option<Vec<String>>,
    /// The `name` key.
    pub name: String,
    /// The `regions` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regions: Option<Vec<RegionEntry>>,
    /// The `settings` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<FrameSettings>,
}

/// The `FoldSettings` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldSettings {
    /// The `av_fold_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub av_fold_axis: Option<bool>,
    /// The `axis_calculate_wavelength` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_calculate_wavelength: Option<bool>,
    /// The `axis_profile_type` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_profile_type: Option<ProfileType>,
    /// The `axis_wl` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_wl: Option<f64>,
    /// The `fold_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_axis: Option<[f64; 3]>,
    /// The `fold_axis_w` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_axis_w: Option<f64>,
    /// The `fold_norm` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_norm: Option<f64>,
    /// The `fold_normalisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_normalisation: Option<f64>,
    /// The `fold_orientation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_orientation: Option<f64>,
    /// The `fold_regularisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_regularisation: Option<[f64; 3]>,
    /// The `fold_weights` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_weights: Option<FoldWeights>,
    /// The `invert_fold_norm` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invert_fold_norm: Option<bool>,
    /// The `limb_calculate_wavelength` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_calculate_wavelength: Option<bool>,
    /// The `limb_profile_type` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_profile_type: Option<ProfileType>,
    /// The `limb_wl` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_wl: Option<f64>,
    /// The `svario` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub svario: Option<bool>,
}

/// The `FoldWeights` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldWeights {
    /// The `dgz_alignment` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dgz_alignment: Option<DgzAlignment>,
    /// The `fold_axis_w` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_axis_w: Option<f64>,
    /// The `fold_norm` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_norm: Option<f64>,
    /// The `fold_normalisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_normalisation: Option<f64>,
    /// The `fold_orientation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_orientation: Option<f64>,
    /// The `fold_regularisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_regularisation: Option<[f64; 3]>,
    /// The `sample_rule` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_rule: Option<SampleRule>,
}

/// The `FoldedFoldFrameEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldedFoldFrameEntry {
    /// The `cut_by` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_by: Option<Vec<CutEntry>>,
    /// The `data_source` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The `faults` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faults: Option<Vec<String>>,
    /// The `fold_frame` key.
    pub fold_frame: String,
    /// The `name` key.
    pub name: String,
    /// The `regions` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regions: Option<Vec<RegionEntry>>,
    /// The `settings` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<FoldedFoldFrameSettings>,
}

/// The `FoldedFoldFrameSettings` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldedFoldFrameSettings {
    /// The `av_fold_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub av_fold_axis: Option<bool>,
    /// The `axis_calculate_wavelength` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_calculate_wavelength: Option<bool>,
    /// The `axis_profile_type` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_profile_type: Option<ProfileType>,
    /// The `axis_wl` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_wl: Option<f64>,
    /// The `buffer` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<f64>,
    /// The `cpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpw: Option<f64>,
    /// The `fold_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_axis: Option<[f64; 3]>,
    /// The `fold_axis_w` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_axis_w: Option<f64>,
    /// The `fold_norm` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_norm: Option<f64>,
    /// The `fold_normalisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_normalisation: Option<f64>,
    /// The `fold_orientation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_orientation: Option<f64>,
    /// The `fold_regularisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_regularisation: Option<[f64; 3]>,
    /// The `fold_weights` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_weights: Option<FoldWeights>,
    /// The `gpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpw: Option<f64>,
    /// The `interpolatortype` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpolatortype: Option<InterpolatorType>,
    /// The `ipw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipw: Option<f64>,
    /// The `limb_calculate_wavelength` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_calculate_wavelength: Option<bool>,
    /// The `limb_profile_type` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_profile_type: Option<ProfileType>,
    /// The `limb_wl` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_wl: Option<f64>,
    /// The `nelements` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nelements: Option<f64>,
    /// The `npw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub npw: Option<f64>,
    /// The `orthogonal_sample_rule` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orthogonal_sample_rule: Option<SampleRule>,
    /// The `position_tolerance` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_tolerance: Option<f64>,
    /// The `regularisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regularisation: Option<ScalarOrVec3>,
    /// The `solver` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver: Option<String>,
    /// The `solver_kwargs` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver_kwargs: Option<SolverKwargs>,
    /// The `step` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<i64>,
    /// The `svario` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub svario: Option<bool>,
    /// The `tol` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tol: Option<f64>,
    /// The `tpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tpw: Option<f64>,
    /// The `w1` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w1: Option<f64>,
    /// The `w2` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w2: Option<f64>,
    /// The `w3` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w3: Option<f64>,
}

/// The `FoldedFoliationEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldedFoliationEntry {
    /// The `cut_by` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_by: Option<Vec<CutEntry>>,
    /// The `data_source` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The `faults` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faults: Option<Vec<String>>,
    /// The `fold_frame` key.
    pub fold_frame: String,
    /// The `name` key.
    pub name: String,
    /// The `regions` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regions: Option<Vec<RegionEntry>>,
    /// The `settings` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<FoldedFoliationSettings>,
}

/// The `FoldedFoliationSettings` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldedFoliationSettings {
    /// The `av_fold_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub av_fold_axis: Option<bool>,
    /// The `axis_calculate_wavelength` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_calculate_wavelength: Option<bool>,
    /// The `axis_profile_type` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_profile_type: Option<ProfileType>,
    /// The `axis_wl` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_wl: Option<f64>,
    /// The `buffer` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<f64>,
    /// The `cgw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cgw: Option<f64>,
    /// The `cpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpw: Option<f64>,
    /// The `fold_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_axis: Option<[f64; 3]>,
    /// The `fold_axis_w` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_axis_w: Option<f64>,
    /// The `fold_norm` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_norm: Option<f64>,
    /// The `fold_normalisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_normalisation: Option<f64>,
    /// The `fold_orientation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_orientation: Option<f64>,
    /// The `fold_regularisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_regularisation: Option<[f64; 3]>,
    /// The `fold_weights` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_weights: Option<FoldWeights>,
    /// The `gpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpw: Option<f64>,
    /// The `interpolatortype` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpolatortype: Option<InterpolatorType>,
    /// The `invert_fold_norm` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invert_fold_norm: Option<bool>,
    /// The `ipw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipw: Option<f64>,
    /// The `limb_calculate_wavelength` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_calculate_wavelength: Option<bool>,
    /// The `limb_profile_type` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_profile_type: Option<ProfileType>,
    /// The `limb_wl` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_wl: Option<f64>,
    /// The `nelements` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nelements: Option<f64>,
    /// The `npw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub npw: Option<f64>,
    /// The `position_tolerance` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_tolerance: Option<f64>,
    /// The `regularisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regularisation: Option<f64>,
    /// The `solver` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver: Option<String>,
    /// The `solver_kwargs` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver_kwargs: Option<SolverKwargs>,
    /// The `svario` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub svario: Option<bool>,
    /// The `tol` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tol: Option<f64>,
    /// The `tpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tpw: Option<f64>,
}

/// The `FoliationEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoliationEntry {
    /// The `cut_by` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_by: Option<Vec<CutEntry>>,
    /// The `data_source` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The `faults` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faults: Option<Vec<String>>,
    /// The `fold` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold: Option<FoldBlock>,
    /// The `frame` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<FrameBlock>,
    /// The `name` key.
    pub name: String,
    /// The `regions` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regions: Option<Vec<RegionEntry>>,
    /// The `settings` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<ScalarSettings>,
}

/// The `FrameBlock` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameBlock {
    /// The `settings` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<FrameBlockSettings>,
}

/// The `FrameBlockSettings` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameBlockSettings {
    /// The `buffer` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<f64>,
}

/// The `FrameSettings` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameSettings {
    /// The `buffer` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<f64>,
    /// The `cpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpw: Option<f64>,
    /// The `gpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpw: Option<f64>,
    /// The `interpolatortype` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpolatortype: Option<InterpolatorType>,
    /// The `ipw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipw: Option<f64>,
    /// The `nelements` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nelements: Option<f64>,
    /// The `npw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub npw: Option<f64>,
    /// The `orthogonal_sample_rule` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orthogonal_sample_rule: Option<SampleRule>,
    /// The `position_tolerance` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_tolerance: Option<f64>,
    /// The `regularisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regularisation: Option<ScalarOrVec3>,
    /// The `solver` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver: Option<String>,
    /// The `solver_kwargs` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver_kwargs: Option<SolverKwargs>,
    /// The `step` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<i64>,
    /// The `tol` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tol: Option<f64>,
    /// The `tpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tpw: Option<f64>,
    /// The `w1` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w1: Option<f64>,
    /// The `w2` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w2: Option<f64>,
    /// The `w3` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w3: Option<f64>,
}

/// The `GeometryUpdate` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryUpdate {
    /// The `fault_centre` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_centre: Option<[f64; 3]>,
    /// The `fault_intermediate_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_intermediate_axis: Option<f64>,
    /// The `fault_major_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_major_axis: Option<f64>,
    /// The `fault_minor_axis` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_minor_axis: Option<f64>,
    /// The `fault_normal_vector` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_normal_vector: Option<[f64; 3]>,
    /// The `fault_slip_vector` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_slip_vector: Option<[f64; 3]>,
    /// The `fault_strike_vector` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault_strike_vector: Option<[f64; 3]>,
}

/// The `InlineDataSource` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InlineDataSource {
    /// The `dataframe` key.
    pub dataframe: InlineFrame,
}

/// The `ModelSection` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSection {
    /// The `bounding_box` key.
    pub bounding_box: BoundingBoxEntry,
    /// The `data_source` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The `features` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub features: Option<Vec<Feature>>,
    /// The `position_tolerance` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_tolerance: Option<f64>,
    /// The `stratigraphic_column` key.
    pub stratigraphic_column: ColumnEntry,
    /// The `unconformities` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unconformities: Option<Vec<UnconformityEntry>>,
}

/// The `ReferenceDataSource` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceDataSource {
    /// The `path` key.
    pub path: String,
}

/// The `RegionEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionEntry {
    /// The `feature` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// The `kind` key.
    pub kind: RegionKind,
    /// The `point` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 3]>,
    /// The `vector` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vector: Option<[f64; 3]>,
}

/// The `ScalarSettings` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalarSettings {
    /// The `buffer` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<f64>,
    /// The `cgw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cgw: Option<f64>,
    /// The `cpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpw: Option<f64>,
    /// The `gpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpw: Option<f64>,
    /// The `interpolatortype` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpolatortype: Option<InterpolatorType>,
    /// The `ipw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipw: Option<f64>,
    /// The `nelements` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nelements: Option<f64>,
    /// The `npw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub npw: Option<f64>,
    /// The `position_tolerance` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_tolerance: Option<f64>,
    /// The `regularisation` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regularisation: Option<f64>,
    /// The `solver` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver: Option<String>,
    /// The `solver_kwargs` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solver_kwargs: Option<SolverKwargs>,
    /// The `tol` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tol: Option<f64>,
    /// The `tpw` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tpw: Option<f64>,
}

/// The `SolverKwargs` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolverKwargs {
    /// The `atol` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atol: Option<f64>,
    /// The `maxiter` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maxiter: Option<i64>,
    /// The `rtol` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtol: Option<f64>,
}

/// The `UnconformityEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnconformityEntry {
    /// The `feature` key.
    pub feature: String,
    /// The `type` key.
    #[serde(rename = "type")]
    pub kind: UnconformityType,
    /// The `value` key.
    pub value: f64,
}

/// The `UnitEntry` definition of the schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitEntry {
    /// The `colour` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// The `id` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    /// The `max_value` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    /// The `min_value` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_value: Option<f64>,
    /// The `name` key.
    pub name: String,
    /// The `thickness` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    /// The `uuid` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
}

/// Return the key path text of a position in the recipe text.
fn at(line: usize, column: usize) -> String {
    format!("line {line}, column {column}")
}

/// Make a recipe error from a message and no key path.
fn recipe_error(path: &str, reason: String) -> ModelError {
    ModelError::Recipe {
        path: path.to_string(),
        reason,
    }
}

/// Parse recipe text. `json` is true for JSON and false for YAML.
pub fn parse(text: &str, json: bool) -> Result<Recipe, ModelError> {
    let value: Value = if json {
        serde_json::from_str(text)
            .map_err(|e| recipe_error(&at(e.line(), e.column()), e.to_string()))?
    } else {
        serde_yaml_ng::from_str(text).map_err(|e| {
            let path = e
                .location()
                .map(|l| at(l.line(), l.column()))
                .unwrap_or_default();
            recipe_error(&path, e.to_string())
        })?
    };
    if value.get("schema").and_then(Value::as_str) != Some(SCHEMA_NAME) {
        return Err(recipe_error(
            "schema",
            format!("the schema name must be {SCHEMA_NAME}"),
        ));
    }
    match value.get("version").and_then(Value::as_u64) {
        Some(2) => {}
        Some(found) => {
            return Err(ModelError::RecipeVersion {
                found: u32::try_from(found).unwrap_or(u32::MAX),
                supported: SUPPORTED_VERSION,
            });
        }
        None => {
            return Err(recipe_error(
                "version",
                "the version must be an integer".into(),
            ));
        }
    }
    if json {
        serde_json::from_str(text)
            .map_err(|e| recipe_error(&at(e.line(), e.column()), e.to_string()))
    } else {
        serde_yaml_ng::from_str(text).map_err(|e| {
            let path = e
                .location()
                .map(|l| at(l.line(), l.column()))
                .unwrap_or_default();
            recipe_error(&path, e.to_string())
        })
    }
}

impl Feature {
    /// Return the name of the feature.
    pub fn name(&self) -> &str {
        match self {
            Feature::Foliation(e) => &e.name,
            Feature::Fault(e) => &e.name,
            Feature::DomainFault(e) => &e.name,
            Feature::FoldFrame(e) => &e.name,
            Feature::FoldedFoliation(e) => &e.name,
            Feature::FoldedFoldFrame(e) => &e.name,
        }
    }

    /// Return the name of the kind of the feature.
    fn kind(&self) -> &'static str {
        match self {
            Feature::Foliation(_) => "foliation",
            Feature::Fault(_) => "fault",
            Feature::DomainFault(_) => "domain_fault",
            Feature::FoldFrame(_) => "fold_frame",
            Feature::FoldedFoliation(_) => "folded_foliation",
            Feature::FoldedFoldFrame(_) => "folded_fold_frame",
        }
    }
}

/// Return the elements of an optional list.
fn items<T>(list: &Option<Vec<T>>) -> &[T] {
    list.as_deref().unwrap_or(&[])
}

/// A needed name and the place of the need.
struct Need<'a> {
    place: String,
    name: &'a str,
    allowed: &'static [&'static str],
}

impl Feature {
    /// Return the faults that displace this feature and the fold frame that folds it.
    pub(crate) fn faults_and_frame(&self) -> (&[String], Option<&str>) {
        let (faults, frame) = match self {
            Feature::Foliation(e) => (&e.faults, e.fold.as_ref().map(|f| &f.fold_frame)),
            Feature::Fault(e) => (&e.faults, None),
            Feature::DomainFault(e) => (&e.faults, None),
            Feature::FoldFrame(e) => (&e.faults, None),
            Feature::FoldedFoliation(e) => (&e.faults, Some(&e.fold_frame)),
            Feature::FoldedFoldFrame(e) => (&e.faults, Some(&e.fold_frame)),
        };
        (items(faults), frame.map(String::as_str))
    }

    /// Return the cuts and the regions of this feature.
    pub(crate) fn cuts_and_regions(&self) -> (&[CutEntry], &[RegionEntry]) {
        let (cut_by, regions) = match self {
            Feature::Foliation(e) => (&e.cut_by, &e.regions),
            Feature::Fault(e) => (&e.cut_by, &e.regions),
            Feature::DomainFault(e) => (&e.cut_by, &e.regions),
            Feature::FoldFrame(e) => (&e.cut_by, &e.regions),
            Feature::FoldedFoliation(e) => (&e.cut_by, &e.regions),
            Feature::FoldedFoldFrame(e) => (&e.cut_by, &e.regions),
        };
        (items(cut_by), items(regions))
    }

    /// Return the names that this feature needs to build, with their places.
    fn build_needs(&self) -> Vec<Need<'_>> {
        const FAULT: &[&str] = &["fault"];
        const FRAME: &[&str] = &["fold_frame", "folded_fold_frame"];
        let mut needs = Vec::new();
        let (faults, own_frame) = self.faults_and_frame();
        for (j, name) in faults.iter().enumerate() {
            needs.push(Need {
                place: format!("faults[{j}]"),
                name,
                allowed: FAULT,
            });
        }
        if let Some(name) = own_frame {
            let place = match self {
                Feature::Foliation(_) => "fold.fold_frame",
                _ => "fold_frame",
            };
            needs.push(Need {
                place: place.to_string(),
                name,
                allowed: FRAME,
            });
        }
        if let Feature::Fault(e) = self {
            for (j, a) in items(&e.abuts).iter().enumerate() {
                needs.push(Need {
                    place: format!("abuts[{j}].fault"),
                    name: &a.fault,
                    allowed: FAULT,
                });
            }
            for (j, name) in items(&e.splays).iter().enumerate() {
                needs.push(Need {
                    place: format!("splays[{j}]"),
                    name,
                    allowed: FAULT,
                });
            }
        }
        needs
    }

    /// Return the names that this feature uses in a region, with their places.
    ///
    /// A cut that names this feature itself is not a need. It is the own
    /// restriction of a free feature.
    fn region_needs(&self) -> Vec<Need<'_>> {
        let (cut_by, regions) = self.cuts_and_regions();
        let own = self.name();
        let cuts = cut_by
            .iter()
            .enumerate()
            .filter(|(_, c)| c.feature != own)
            .map(|(j, c)| Need {
                place: format!("cut_by[{j}].feature"),
                name: &c.feature,
                allowed: &[],
            });
        let regs = regions.iter().enumerate().filter_map(|(j, r)| {
            r.feature.as_deref().map(|name| Need {
                place: format!("regions[{j}].feature"),
                name,
                allowed: &[],
            })
        });
        cuts.chain(regs).collect()
    }
}

/// Run Kahn's algorithm. Return the order, smallest index first among the
/// ready nodes. The nodes that a cycle blocks are not in the order.
fn kahn(edges: &[Vec<usize>]) -> Vec<usize> {
    let mut waiting: Vec<usize> = edges.iter().map(Vec::len).collect();
    let mut users: Vec<Vec<usize>> = vec![Vec::new(); edges.len()];
    for (user, needed) in edges.iter().enumerate() {
        for &n in needed {
            if let Some(list) = users.get_mut(n) {
                list.push(user);
            }
        }
    }
    let mut ready: BinaryHeap<Reverse<usize>> = waiting
        .iter()
        .enumerate()
        .filter(|&(_, &w)| w == 0)
        .map(|(i, _)| Reverse(i))
        .collect();
    let mut order = Vec::new();
    while let Some(Reverse(node)) = ready.pop() {
        order.push(node);
        for &user in users.get(node).map(Vec::as_slice).unwrap_or(&[]) {
            if let Some(w) = waiting.get_mut(user) {
                *w = w.saturating_sub(1);
                if *w == 0 {
                    ready.push(Reverse(user));
                }
            }
        }
    }
    order
}

/// Add the build edges that come from the extent of a used feature.
///
/// A cut or region of a fault, fold frame or splay host `d` with the source `s`
/// changes the result of each user `u` of `d`. Thus `s` builds before `u`.
/// `build[u]` and `region[u]` hold the indices of the features that `u` uses and
/// of the sources of its cuts and regions. The new edges also go into `all`,
/// which the cycle check uses.
fn add_extent_edges(build: &mut [Vec<usize>], all: &mut [Vec<usize>], region: &[Vec<usize>]) {
    // Find all edges first: a new edge does not make `s` a feature that `u` uses.
    let edges: Vec<(usize, usize)> = build
        .iter()
        .enumerate()
        .flat_map(|(u, used)| {
            used.iter()
                .filter_map(|&d| region.get(d))
                .flatten()
                .filter_map(move |&s| (s != u).then_some((u, s)))
        })
        .collect();
    for (u, s) in edges {
        for list in [build.get_mut(u), all.get_mut(u)].into_iter().flatten() {
            if !list.contains(&s) {
                list.push(s);
            }
        }
    }
}

impl Recipe {
    /// Return the feature names in build order.
    ///
    /// A feature builds after the features that it uses. It also builds after
    /// the sources of the cuts and regions of those features. A cut that names
    /// the feature itself adds no edge. A cycle of cuts or other relations is an
    /// error.
    pub fn build_order(&self) -> Result<Vec<String>, ModelError> {
        let features = &self.model.features;
        let features: &[Feature] = features.as_deref().unwrap_or(&[]);
        let mut index: BTreeMap<&str, usize> = BTreeMap::new();
        for (i, f) in features.iter().enumerate() {
            if index.insert(f.name(), i).is_some() {
                return Err(recipe_error(
                    &format!("model.features[{i}].name"),
                    format!("duplicate feature name {}", f.name()),
                ));
            }
        }
        let mut build: Vec<Vec<usize>> = Vec::new();
        let mut all: Vec<Vec<usize>> = Vec::new();
        let mut region: Vec<Vec<usize>> = Vec::new();
        for (i, f) in features.iter().enumerate() {
            let mut b: Vec<usize> = Vec::new();
            let mut a: Vec<usize> = Vec::new();
            let mut r: Vec<usize> = Vec::new();
            for (is_build, needs) in [(true, f.build_needs()), (false, f.region_needs())] {
                for need in needs {
                    let found = index.get(need.name).copied().and_then(|k| {
                        let kind = features.get(k)?.kind();
                        (need.allowed.is_empty() || need.allowed.contains(&kind)).then_some(k)
                    });
                    let Some(k) = found else {
                        let what = if need.allowed.is_empty() {
                            "feature".to_string()
                        } else {
                            need.allowed.join(" or ")
                        };
                        return Err(recipe_error(
                            &format!("model.features[{i}] ({}).{}", f.name(), need.place),
                            format!("'{}' is not a {what} of the recipe", need.name),
                        ));
                    };
                    let list = if is_build { &mut b } else { &mut r };
                    if !list.contains(&k) {
                        list.push(k);
                    }
                    if !a.contains(&k) {
                        a.push(k);
                    }
                }
            }
            build.push(b);
            all.push(a);
            region.push(r);
        }
        add_extent_edges(&mut build, &mut all, &region);
        for (i, u) in items(&self.model.unconformities).iter().enumerate() {
            if !index.contains_key(u.feature.as_str()) {
                return Err(recipe_error(
                    &format!("model.unconformities[{i}].feature"),
                    format!("'{}' is not a feature of the recipe", u.feature),
                ));
            }
        }
        let checked = kahn(&all);
        if checked.len() < features.len() {
            let names: Vec<&str> = features
                .iter()
                .enumerate()
                .filter(|(i, _)| !checked.contains(i))
                .map(|(_, f)| f.name())
                .collect();
            return Err(recipe_error(
                "model.features",
                format!("cycle of relations among {}", names.join(", ")),
            ));
        }
        Ok(kahn(&build)
            .into_iter()
            .filter_map(|i| features.get(i).map(|f| f.name().to_string()))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest valid recipe of the test data.
    const BASE: &str =
        include_str!("../../../tests/native/data/recipes/fault_3_default_displacement.yaml");

    /// The base recipe with one text replaced. The text must exist.
    fn with(from: &str, to: &str) -> String {
        assert!(BASE.contains(from), "the base recipe has no '{from}'");
        BASE.replacen(from, to, 1)
    }

    /// The reason of a recipe error, or a failure of the test.
    fn reason(text: &str) -> String {
        match parse(text, false) {
            Err(ModelError::Recipe { path, reason }) => format!("{path}: {reason}"),
            Err(e) => panic!("wrong error: {e}"),
            Ok(_) => panic!("the recipe was accepted"),
        }
    }

    /// A recipe with one abut entry of the given side.
    fn abut(side: &str) -> String {
        with(
            "abuts: []",
            &format!("abuts: [{{fault: fault, side: {side}}}]"),
        )
    }

    /// A recipe with a displacement profile of the given function text.
    fn displacement(gx: &str) -> String {
        with(
            "{type: BaseFault}",
            &format!(
                "{{type: displacement, scale: 1.0, gx: {gx}, gy: {{type: zeros}}, gz: {{type: smooth_peak}}}}"
            ),
        )
    }

    #[test]
    fn base_recipe_is_valid() {
        assert!(parse(BASE, false).is_ok());
    }

    #[test]
    fn side_accepts_one_and_minus_one() {
        for (text, want) in [("1", Side::Positive), ("-1", Side::Negative)] {
            let recipe = parse(&abut(text), false).expect("valid side");
            let Some(Feature::Fault(f)) = items(&recipe.model.features).first() else {
                panic!("the first feature is not a fault");
            };
            assert_eq!(
                f.abuts.as_deref().and_then(|a| a.first()).map(|a| a.side),
                Some(want)
            );
        }
    }

    #[test]
    fn side_rejects_other_values() {
        for bad in ["5", "0", "2", "-2"] {
            let r = reason(&abut(bad));
            assert!(r.contains("1 or -1"), "{r}");
        }
    }

    #[test]
    fn profile_rejects_unknown_keys() {
        for kind in ["BaseFault", "BaseFault3D"] {
            let r = reason(&with(
                "{type: BaseFault}",
                &format!("{{type: {kind}, typo: 1}}"),
            ));
            assert!(r.contains("typo"), "{r}");
        }
    }

    #[test]
    fn function_rejects_unknown_keys() {
        for kind in ["ones", "zeros", "smooth_peak"] {
            let r = reason(&displacement(&format!("{{type: {kind}, foo: 2}}")));
            assert!(r.contains("foo"), "{r}");
        }
    }

    #[test]
    fn valid_profiles_and_functions_are_accepted() {
        assert!(parse(&with("{type: BaseFault}", "{type: BaseFault3D}"), false).is_ok());
        for kind in ["ones", "zeros", "smooth_peak"] {
            assert!(parse(&displacement(&format!("{{type: {kind}}}")), false).is_ok());
        }
    }

    #[test]
    fn unconformity_error_names_the_index() {
        let text = with(
            "unconformities: []",
            "unconformities:\n  - {feature: strati, type: erosional, value: 0.0}\n  - {feature: missing, type: onlap, value: 1.0}",
        );
        let recipe = parse(&text, false).expect("the recipe parses");
        match recipe.build_order() {
            Err(ModelError::Recipe { path, .. }) => {
                assert_eq!(path, "model.unconformities[1].feature");
            }
            other => panic!("wrong result: {other:?}"),
        }
    }

    /// A recipe with the given flow list of features and no other feature.
    fn with_features(features: &str) -> String {
        format!(
            "schema: LoopStructural.GeologicalModelRecipe
version: 2
model:
  bounding_box: {{origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}}
  stratigraphic_column: {{elements: [], group_mapping: {{}}}}
  data_source:
    kind: inline
    dataframe:
      columns: [X, Y, Z, val]
      data:
        - [0, 0, 0, 0]
  features: {features}
"
        )
    }

    #[test]
    fn self_cut_adds_no_build_edge() {
        let text = with_features(
            "[{kind: foliation, name: a, cut_by: [{feature: a, keep: above, value: 0.0}]}]",
        );
        let recipe = parse(&text, false).expect("the recipe parses");
        assert_eq!(
            recipe.build_order().map_err(|e| e.to_string()),
            Ok(vec!["a".to_string()])
        );
    }

    #[test]
    fn mutual_cuts_are_a_cycle() {
        let text = with_features(
            "[{kind: foliation, name: a, cut_by: [{feature: b, keep: above, value: 0.0}]}, {kind: foliation, name: b, cut_by: [{feature: a, keep: above, value: 0.0}]}]",
        );
        let recipe = parse(&text, false).expect("the recipe parses");
        match recipe.build_order() {
            Err(ModelError::Recipe { path, reason }) => {
                assert_eq!(path, "model.features");
                assert!(reason.contains("cycle"), "{reason}");
            }
            other => panic!("wrong result: {other:?}"),
        }
    }
}

#[cfg(test)]
mod round_trip_tests {
    use super::*;
    use crate::data::CellValue;

    /// Parse the text, serialise the recipe and parse the output. The two
    /// recipes must be equal. Return the first one.
    fn round_trip(text: &str, name: &str) -> Recipe {
        let first = parse(text, false).unwrap_or_else(|e| panic!("{name}: {e}"));
        let out = serde_yaml_ng::to_string(&first).unwrap_or_else(|e| panic!("{name}: {e}"));
        let second = parse(&out, false).unwrap_or_else(|e| panic!("{name}: {e}\n{out}"));
        assert_eq!(first, second, "{name}");
        first
    }

    #[test]
    fn each_recipe_file_survives_serialisation() {
        let folder = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/native/data/recipes"
        );
        let mut count = 0;
        for entry in std::fs::read_dir(folder).expect("the recipe folder") {
            let path = entry.expect("a folder entry").path();
            if path.extension().is_some_and(|e| e == "yaml") {
                let text = std::fs::read_to_string(&path).expect("a readable file");
                round_trip(&text, &path.display().to_string());
                count += 1;
            }
        }
        assert!(count > 0, "no recipe file in {folder}");
    }

    #[test]
    fn inline_data_keeps_nan_infinity_and_text() {
        let text = r#"
schema: LoopStructural.GeologicalModelRecipe
version: 2
model:
  bounding_box: {origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}
  stratigraphic_column: {elements: [], group_mapping: {}}
  data_source:
    kind: inline
    dataframe:
      columns: [a, b, c, d, e]
      data:
        - [.nan, .inf, -.inf, null, "null"]
        - [1, 1.0, true, ".nan", "1"]
"#;
        let recipe = round_trip(text, "inline data");
        let Some(DataSource::Inline(source)) = &recipe.model.data_source else {
            panic!("the data source is not inline");
        };
        let rows = [
            vec![
                CellValue::Float(f64::NAN),
                CellValue::Float(f64::INFINITY),
                CellValue::Float(f64::NEG_INFINITY),
                CellValue::Null,
                CellValue::Text("null".into()),
            ],
            vec![
                CellValue::Int(1),
                CellValue::Float(1.0),
                CellValue::Bool(true),
                CellValue::Text(".nan".into()),
                CellValue::Text("1".into()),
            ],
        ];
        assert_eq!(source.dataframe.data, rows);
    }
}
