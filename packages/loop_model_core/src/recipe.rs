//! The resolved recipe; it is never read from text and never saved.
//!
//! The types follow the shapes of the entries of the version 3 recipe.
//! Where the schema has `oneOf`, the Rust type is an enum with an internal tag
//! (`kind` or `type`). Where the schema has `anyOf` of unlike types, the Rust
//! type is an untagged enum.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use serde::{Deserialize, Serialize};

use crate::data::InlineFrame;
use crate::error::ModelError;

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

/// The model of the frame coordinates 1 and 2 (spec 035).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameModel {
    /// A unit direction and a distance for each coordinate.
    #[default]
    DirectionDistance,
    /// One scalar field for each coordinate, with orthogonality rows.
    Scalar,
}

/// The plane where the distance of coordinate 1 is 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSurfaceEntry {
    /// A point of the plane, world coordinates.
    pub point: [f64; 3],
    /// The normal of the plane.
    pub normal: [f64; 3],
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
    /// A monotone piecewise cubic through knots.
    Pchip(PchipFunction),
    /// Two functions, one for each side.
    Composite(Box<CompositeFunction>),
}

/// A piecewise cubic through knots (scipy `PchipInterpolator`), held at the end values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PchipFunction {
    /// The knots, strictly increasing, at least 2.
    pub x: Vec<f64>,
    /// The values at the knots.
    pub y: Vec<f64>,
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

/// A rotation profile that the recipe gives (FR-007). The engine does not fit it.
///
/// `c0 + c1 cos(2 pi s / w) + c2 sin(2 pi s / w)` is the tangent of the angle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SuppliedProfile {
    /// A Fourier series profile.
    #[serde(rename = "FOURIER_SERIES")]
    FourierSeries(FourierParams),
    /// The trigonometric profile of Laurent 2016. The angles are in radians.
    #[serde(rename = "TRIGONOMETRIC")]
    Trigonometric(TrigonometricParams),
}

/// The parameters of a Fourier series profile.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FourierParams {
    /// The constant term.
    pub c0: f64,
    /// The cosine coefficient.
    pub c1: f64,
    /// The sine coefficient.
    pub c2: f64,
    /// The period.
    pub w: f64,
}

/// The parameters of a trigonometric profile.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrigonometricParams {
    /// The origin of the profile.
    pub origin: f64,
    /// The wavelength of the profile.
    pub wavelength: f64,
    /// The minimum inflection point angle.
    pub inflectionpointangle_min: f64,
    /// The maximum inflection point angle.
    pub inflectionpointangle_max: f64,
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
    /// The `axis_profile` key: a supplied fold axis rotation profile (FR-007).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_profile: Option<SuppliedProfile>,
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
    /// The `limb_profile` key: a supplied fold limb rotation profile (FR-007).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_profile: Option<SuppliedProfile>,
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
    /// The `axis_profile` key: a supplied fold axis rotation profile (FR-007).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_profile: Option<SuppliedProfile>,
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
    /// The `domain_buffer` key: the grid always holds the model box grown by this fraction of its
    /// largest side. The default is 0.3, as in Python.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_buffer: Option<f64>,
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
    /// The `limb_profile` key: a supplied fold limb rotation profile (FR-007).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_profile: Option<SuppliedProfile>,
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
    /// The `start_surface` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_surface: Option<StartSurfaceEntry>,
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
    /// The `axis_profile` key: a supplied fold axis rotation profile (FR-007).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_profile: Option<SuppliedProfile>,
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
    /// The `domain_buffer` key: the grid always holds the model box grown by this fraction of its
    /// largest side. The default is 0.3, as in Python.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_buffer: Option<f64>,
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
    /// The `limb_profile` key: a supplied fold limb rotation profile (FR-007).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limb_profile: Option<SuppliedProfile>,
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
    /// The `domain_buffer` key: the grid always holds the model box grown by this fraction of its
    /// largest side. The default is 0.3, as in Python.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_buffer: Option<f64>,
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
    /// The `start_surface` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_surface: Option<StartSurfaceEntry>,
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
    /// The `frame_model` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_model: Option<FrameModel>,
    /// The `position_tolerance` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_tolerance: Option<f64>,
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
    /// The `domain_buffer` key: the grid always holds the model box grown by this fraction of its
    /// largest side. The default is 0.3, as in Python.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_buffer: Option<f64>,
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

/// The preconditioner of a grid solve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preconditioner {
    /// The diagonal.
    Jacobi,
    /// One V-cycle over coarser grids.
    Multigrid,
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
    /// The `preconditioner` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preconditioner: Option<Preconditioner>,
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

/// Make a recipe error from a message and no key path.
fn recipe_error(path: &str, reason: String) -> ModelError {
    ModelError::Recipe {
        path: path.to_string(),
        reason,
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
            // The side of a region needs the field of its source (plan D8).
            for (j, r) in items(&e.regions).iter().enumerate() {
                if let (RegionKind::Positive | RegionKind::Negative, Some(name)) =
                    (r.kind, r.feature.as_deref())
                {
                    needs.push(Need {
                        place: format!("regions[{j}].feature"),
                        name,
                        allowed: &[],
                    });
                }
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

/// Return true if the vector is finite and its length is not 0.
fn is_direction(v: &[f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite()) && v.iter().any(|x| *x != 0.0)
}

impl Recipe {
    /// Check the settings of the frames. The old model has no check.
    pub(crate) fn check_frame_settings(&self) -> Result<(), ModelError> {
        if self.model.frame_model == Some(FrameModel::Scalar) {
            return Ok(());
        }
        const VECTOR: &str = "the vector must be finite and its length must not be 0";
        let surface = |s: &Option<StartSurfaceEntry>| {
            s.as_ref()
                .is_none_or(|s| s.point.iter().all(|x| x.is_finite()) && is_direction(&s.normal))
        };
        let vector = |v: Option<[f64; 3]>| v.as_ref().is_none_or(is_direction);
        for feature in items(&self.model.features) {
            let fail = |key: &str, reason: &str| {
                Err(recipe_error(
                    &format!("features[{}].settings.{key}", feature.name()),
                    reason.to_string(),
                ))
            };
            let mut fold_axis = None;
            match feature {
                Feature::Fault(e) => {
                    let settings = e.settings.as_ref();
                    let mut slips = settings.map(|s| s.fault_slip_vector).into_iter().chain(
                        items(&e.geometry_updates)
                            .iter()
                            .map(|u| u.fault_slip_vector),
                    );
                    if !slips.all(vector) {
                        return fail("fault_slip_vector", VECTOR);
                    }
                    if settings
                        .and_then(|s| s.fault_pitch)
                        .is_some_and(|p| !p.is_finite())
                    {
                        return fail("fault_pitch", "the pitch must be finite");
                    }
                }
                Feature::FoldFrame(e) => {
                    if !e
                        .settings
                        .as_ref()
                        .is_none_or(|s| surface(&s.start_surface))
                    {
                        return fail(
                            "start_surface",
                            "the point and the normal must be finite and the length of the \
                             normal must not be 0",
                        );
                    }
                }
                Feature::FoldedFoldFrame(e) => {
                    if !e
                        .settings
                        .as_ref()
                        .is_none_or(|s| surface(&s.start_surface))
                    {
                        return fail(
                            "start_surface",
                            "the point and the normal must be finite and the length of the \
                             normal must not be 0",
                        );
                    }
                    fold_axis = e.settings.as_ref().and_then(|s| s.fold_axis);
                }
                Feature::FoldedFoliation(e) => {
                    fold_axis = e.settings.as_ref().and_then(|s| s.fold_axis);
                }
                Feature::Foliation(e) => {
                    fold_axis = e
                        .fold
                        .as_ref()
                        .and_then(|f| f.settings.as_ref())
                        .and_then(|s| s.fold_axis);
                }
                Feature::DomainFault(_) => {}
            }
            if !vector(fold_axis) {
                return fail("fold_axis", VECTOR);
            }
        }
        Ok(())
    }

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
            // A sign entry needs a source feature. `region_needs` skips an entry with none.
            for (j, entry) in f.cuts_and_regions().1.iter().enumerate() {
                if entry.kind != RegionKind::Everywhere && entry.feature.is_none() {
                    return Err(recipe_error(
                        &format!("model.features[{i}] ({}).regions[{j}].feature", f.name()),
                        "a positive or negative region entry has no source feature".to_string(),
                    ));
                }
            }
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

    /// A feature from the text of its entry.
    fn feature(text: &str) -> Feature {
        serde_yaml_ng::from_str(text).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The reason of an entry that the reader refuses, or a failure of the test.
    fn reason(text: &str) -> String {
        match serde_yaml_ng::from_str::<Feature>(text) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("the entry was accepted"),
        }
    }

    /// The text of a fault entry with the given abut side.
    fn abut(side: &str) -> String {
        format!(
            "{{kind: fault, name: fault, displacement: 1.0, abuts: [{{fault: fault, side: {side}}}]}}"
        )
    }

    /// The text of a fault entry with a displacement profile of the given
    /// function text.
    fn displacement(gx: &str) -> String {
        format!(
            "{{kind: fault, name: fault, displacement: 1.0, profile: {{type: displacement, scale: 1.0, gx: {gx}, gy: {{type: zeros}}, gz: {{type: smooth_peak}}}}}}"
        )
    }

    /// A recipe with the given features and unconformities.
    fn recipe(features: Vec<Feature>, unconformities: Option<Vec<UnconformityEntry>>) -> Recipe {
        Recipe {
            model: ModelSection {
                frame_model: None,
                bounding_box: BoundingBoxEntry {
                    local_origin: None,
                    local_rotation: None,
                    maximum: [1.0, 1.0, 1.0],
                    nsteps: [2, 2, 2],
                    origin: [0.0, 0.0, 0.0],
                },
                data_source: None,
                features: Some(features),
                position_tolerance: None,
                unconformities,
            },
            schema: "LoopStructural.GeologicalModelRecipe".to_string(),
            version: 3,
        }
    }

    #[test]
    fn side_accepts_one_and_minus_one() {
        for (text, want) in [("1", Side::Positive), ("-1", Side::Negative)] {
            let Feature::Fault(f) = feature(&abut(text)) else {
                panic!("the entry is not a fault");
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
            let r = reason(&format!(
                "{{kind: fault, name: fault, displacement: 1.0, profile: {{type: {kind}, typo: 1}}}}"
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
        for kind in ["BaseFault", "BaseFault3D"] {
            feature(&format!(
                "{{kind: fault, name: fault, displacement: 1.0, profile: {{type: {kind}}}}}"
            ));
        }
        for kind in ["ones", "zeros", "smooth_peak"] {
            feature(&displacement(&format!("{{type: {kind}}}")));
        }
    }

    #[test]
    fn unconformity_error_names_the_index() {
        let unconformities: Vec<UnconformityEntry> = serde_yaml_ng::from_str(
            "[{feature: strati, type: erosional, value: 0.0}, {feature: missing, type: onlap, value: 1.0}]",
        )
        .expect("the unconformities parse");
        let recipe = recipe(
            vec![feature("{kind: foliation, name: strati}")],
            Some(unconformities),
        );
        match recipe.build_order() {
            Err(ModelError::Recipe { path, .. }) => {
                assert_eq!(path, "model.unconformities[1].feature");
            }
            other => panic!("wrong result: {other:?}"),
        }
    }

    #[test]
    fn self_cut_adds_no_build_edge() {
        let recipe = recipe(
            vec![feature(
                "{kind: foliation, name: a, cut_by: [{feature: a, keep: above, value: 0.0}]}",
            )],
            None,
        );
        assert_eq!(
            recipe.build_order().map_err(|e| e.to_string()),
            Ok(vec!["a".to_string()])
        );
    }

    #[test]
    fn a_fault_builds_after_the_source_of_its_region() {
        // The fault is first in the list. Its region source is later.
        let recipe = recipe(
            vec![
                feature(
                    "{kind: fault, name: f, displacement: 1.0, regions: [{kind: positive, feature: d}]}",
                ),
                feature("{kind: fault, name: d, displacement: 1.0}"),
            ],
            None,
        );
        assert_eq!(
            recipe.build_order().map_err(|e| e.to_string()),
            Ok(vec!["d".to_string(), "f".to_string()])
        );
    }

    #[test]
    fn a_fault_region_of_kind_everywhere_adds_no_build_edge() {
        let recipe = recipe(
            vec![
                feature(
                    "{kind: fault, name: f, displacement: 1.0, regions: [{kind: everywhere, feature: d}]}",
                ),
                feature("{kind: fault, name: d, displacement: 1.0}"),
            ],
            None,
        );
        assert_eq!(
            recipe.build_order().map_err(|e| e.to_string()),
            Ok(vec!["f".to_string(), "d".to_string()])
        );
    }

    #[test]
    fn mutual_cuts_are_a_cycle() {
        let recipe = recipe(
            vec![
                feature(
                    "{kind: foliation, name: a, cut_by: [{feature: b, keep: above, value: 0.0}]}",
                ),
                feature(
                    "{kind: foliation, name: b, cut_by: [{feature: a, keep: above, value: 0.0}]}",
                ),
            ],
            None,
        );
        match recipe.build_order() {
            Err(ModelError::Recipe { path, reason }) => {
                assert_eq!(path, "model.features");
                assert!(reason.contains("cycle"), "{reason}");
            }
            other => panic!("wrong result: {other:?}"),
        }
    }

    #[test]
    fn inline_data_keeps_nan_infinity_and_text() {
        use crate::data::CellValue;

        let text = r#"
kind: inline
dataframe:
  columns: [a, b, c, d, e]
  data:
    - [.nan, .inf, -.inf, null, "null"]
    - [1, 1.0, true, ".nan", "1"]
"#;
        let first: DataSource = serde_yaml_ng::from_str(text).expect("the source parses");
        let out = serde_yaml_ng::to_string(&first).expect("the source serialises");
        let second: DataSource = serde_yaml_ng::from_str(&out).expect("the output parses");
        assert_eq!(first, second);
        let DataSource::Inline(source) = &first else {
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
