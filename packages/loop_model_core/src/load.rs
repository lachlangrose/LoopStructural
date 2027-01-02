//! The load of a model from a recipe: the recipe digest and the model from solved fields.

use crate::definition::{BoundaryValues, Definition};
use crate::error::ModelError;
use crate::extents::{
    RegionFrames, abut_planes, apply_extents_framed, extents_of, link_faults,
    refresh_faults_framed, steps_of,
};
use crate::fault::{BlockSettings, Extension, Fault, FaultChain, GridField};
use crate::fields_file::{
    FieldGrid, FieldSupport, SavedFold, SavedProfile, SolvedField, SolvedFields,
};
use crate::fold_fit::ProfileSource;
use crate::frame_direction::FrameDirection;
use crate::groups::snapshot_groups;
use crate::history::{GroupMode, closure::fault_closure};
use crate::instructions::{blocked_features, profile_of};
use crate::mesh::field::FieldEval;
use crate::mesh::field::{SupportField, TetraField};
use crate::mesh::search::Search;
use crate::model::fold::{AxisSource, FoldReport, ProfileReport, RotationProfile};
use crate::model::{Feature, ModelSnapshot};
use crate::observations::interface_boundaries;
use crate::recipe::{self, FrameModel, Recipe, RegionKind};
use crate::region_frame::region_frame;
use loop_common_core::bbox::BoundingBox;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_common_core::transform::RigidTransform;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

/// A recipe value. It can hold the values that JSON text cannot (NaN and infinity).
pub(crate) enum Value {
    Null,
    Bool(bool),
    Int(String),
    Float(f64),
    Text(String),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
}

/// Make the error for a recipe that has no digest.
fn bad(reason: impl Into<String>) -> ModelError {
    ModelError::Recipe {
        path: String::new(),
        reason: reason.into(),
    }
}

/// Write a float as the Python function `repr` does.
fn float_repr(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0" } else { "0.0" }.to_string();
    }
    // The shortest digits that read back to the same float: "d.ddde<exp>".
    let text = format!("{:e}", x.abs());
    let (mantissa, exp) = text.split_once('e').unwrap_or((&text, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let sign = if x < 0.0 { "-" } else { "" };
    let n = digits.len() as i32;
    if (-4..16).contains(&exp) {
        if exp < 0 {
            format!("{sign}0.{}{digits}", "0".repeat((-exp - 1) as usize))
        } else if n > exp + 1 {
            let (a, b) = digits.split_at((exp + 1) as usize);
            format!("{sign}{a}.{b}")
        } else {
            format!("{sign}{digits}{}.0", "0".repeat((exp + 1 - n) as usize))
        }
    } else {
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        let exp_sign = if exp < 0 { '-' } else { '+' };
        format!("{sign}{first}{point}{rest}e{exp_sign}{:02}", exp.abs())
    }
}

/// Write a string as Python `json.dumps` does with `ensure_ascii`.
fn write_text(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for u in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{u:04x}");
                }
            }
        }
    }
    out.push('"');
}

/// Write a value as Python `json.dumps(sort_keys=True, separators=(",", ":"))` does.
pub(crate) fn write_value(out: &mut String, v: &Value) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(s) => out.push_str(s),
        Value::Float(x) => out.push_str(&float_repr(*x)),
        Value::Text(s) => write_text(out, s),
        Value::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(out, item);
            }
            out.push(']');
        }
        Value::Map(entries) => {
            let mut sorted: Vec<&(String, Value)> = entries.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            out.push('{');
            for (i, (k, item)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_text(out, k);
                out.push(':');
                write_value(out, item);
            }
            out.push('}');
        }
    }
}

/// Make a recipe value from a number of a JSON or YAML text.
fn from_json(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) if n.is_f64() => Value::Float(n.as_f64().unwrap_or(f64::NAN)),
        serde_json::Value::Number(n) => Value::Int(n.to_string()),
        serde_json::Value::String(s) => Value::Text(s.clone()),
        serde_json::Value::Array(a) => Value::List(a.iter().map(from_json).collect()),
        serde_json::Value::Object(o) => {
            Value::Map(o.iter().map(|(k, v)| (k.clone(), from_json(v))).collect())
        }
    }
}

/// Make a recipe value from a YAML value. A scalar key becomes its text, as in JSON.
pub(crate) fn from_yaml(v: &serde_yaml_ng::Value) -> Result<Value, ModelError> {
    use serde_yaml_ng::Value as Y;
    Ok(match v {
        Y::Null => Value::Null,
        Y::Bool(b) => Value::Bool(*b),
        Y::Number(n) if n.is_f64() => Value::Float(n.as_f64().unwrap_or(f64::NAN)),
        Y::Number(n) => Value::Int(n.to_string()),
        Y::String(s) => Value::Text(s.clone()),
        Y::Sequence(a) => Value::List(a.iter().map(from_yaml).collect::<Result<_, _>>()?),
        Y::Mapping(m) => {
            let mut out = Vec::with_capacity(m.len());
            for (k, item) in m {
                let key = match from_yaml(k)? {
                    Value::Text(s) => s,
                    Value::Int(s) => s,
                    Value::Float(x) => float_repr(x),
                    Value::Bool(b) => b.to_string(),
                    Value::Null => "null".to_string(),
                    _ => return Err(bad("a key of the recipe is not a scalar")),
                };
                out.push((key, from_yaml(item)?));
            }
            Value::Map(out)
        }
        Y::Tagged(t) => from_yaml(&t.value)?,
    })
}

/// Return the digest of a recipe: the SHA-256 hex of its canonical JSON text.
///
/// The text is the one that the Python function `recipe_digest` makes: sorted keys, no spaces,
/// ASCII only. `json` is true for JSON text and false for YAML text.
pub fn recipe_digest(text: &str, json: bool) -> Result<String, ModelError> {
    let value = if json {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
        from_json(&v)
    } else {
        let v: serde_yaml_ng::Value =
            serde_yaml_ng::from_str(text).map_err(|e| bad(e.to_string()))?;
        from_yaml(&v)?
    };
    let mut out = String::new();
    write_value(&mut out, &value);
    let hash = Sha256::digest(out.as_bytes());
    Ok(hash.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    }))
}

/// The model that a load makes, and the features that it holds.
pub(crate) struct Loaded {
    /// The snapshot.
    pub model: ModelSnapshot,
    /// The index in `ModelSnapshot::features` of each built feature.
    pub indices: HashMap<String, usize>,
    /// The index in `ModelSnapshot::chain` of each built fault.
    pub fault_indices: HashMap<String, usize>,
    /// The 3 slots in `ModelSnapshot::features` of each loaded fold frame.
    pub frame_slots: HashMap<String, [usize; 3]>,
    /// The fold of each loaded folded feature.
    pub folds: HashMap<String, Arc<FoldReport>>,
    /// The frames of the region entries of the loaded features that have a field.
    pub region_frames: RegionFrames,
}

/// Make the model with no feature.
pub(crate) fn empty_model(recipe: &Recipe) -> Result<ModelSnapshot, ModelError> {
    let b = &recipe.model.bounding_box;
    Ok(ModelSnapshot {
        chain: FaultChain {
            faults: Vec::new(),
            block: BlockSettings {
                side_epsilon: 1e-9,
                extension: Extension::Smooth,
                exact: 0.25,
                limit: 0.5,
                step: 1e-3,
            },
        },
        features: Vec::new(),
        groups: Arc::new(Vec::new()),
        bounds: BoundingBox::new(b.origin, b.maximum)?,
        basement: None,
        frame_directions: Default::default(),
    })
}

/// Make a field on a grid from the values of a solved field.
fn grid_field(f: &SolvedField, frame: Option<RigidTransform>) -> Option<GridField> {
    let FieldSupport::Grid(grid) = &f.support else {
        return None;
    };
    if grid.nsteps.iter().any(|&n| n < 2) {
        return None;
    }
    Some(GridField {
        grid: StructuredGrid3D::new(grid.origin, grid.nsteps, grid.step_vector),
        frame,
        data: f.values.clone().into(),
    })
}

/// The largest number of nodes of a mesh on a grid. The file is not trusted, and a mesh needs
/// far more memory for each node than a grid.
const MAX_MESH_NODES: usize = 1 << 22;
/// The largest mean number of search buckets of one element.
const MAX_BUCKETS_PER_ELEMENT: usize = 64;
/// The largest number of cells of a regular grid on one axis.
const MAX_CELLS_AXIS: usize = 2048;

/// The low and the high corner of a box.
type Bounds = ([f64; 3], [f64; 3]);

/// Return the box that holds the points.
fn bounds(points: impl Iterator<Item = [f64; 3]>) -> Bounds {
    points.fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| {
        (
            std::array::from_fn(|k| lo[k].min(p[k])),
            std::array::from_fn(|k| hi[k].max(p[k])),
        )
    })
}

/// A regular grid of cells that holds element boxes.
struct Cells {
    origin: [f64; 3],
    step: [f64; 3],
    count: [usize; 3],
}

impl Cells {
    /// Return the size of one cell on each axis.
    fn step(&self) -> [f64; 3] {
        self.step
    }

    /// Return the first and the last cell of a box on each axis.
    fn range(&self, b: &Bounds) -> [[usize; 2]; 3] {
        let step = self.step();
        std::array::from_fn(|k| {
            [b.0[k], b.1[k]].map(|x| {
                // `as` maps NaN and a negative number to 0.
                (((x - self.origin[k]) / step[k]).floor() as usize).min(self.count[k] - 1)
            })
        })
    }

    /// Return the number of (cell, box) pairs.
    fn entries(&self, boxes: &[Bounds]) -> usize {
        boxes.iter().fold(0, |sum, b| {
            let n = self.range(b).iter().map(|r| r[1] - r[0] + 1).product();
            sum.saturating_add(n)
        })
    }

    /// Call `f` with the index of each cell of a box. The x index changes first.
    fn each(&self, b: &Bounds, mut f: impl FnMut(usize)) {
        let [x, y, z] = self.range(b);
        for k in z[0]..=z[1] {
            for j in y[0]..=y[1] {
                for i in x[0]..=x[1] {
                    f(i + self.count[0] * (j + self.count[1] * k));
                }
            }
        }
    }
}

/// Make the bucket search of a P2 mesh from the corner nodes of its elements.
pub(crate) fn mesh_buckets(support: &TetraSupport) -> Search {
    let nodes = support.nodes();
    let boxes: Vec<Bounds> = (0..support.n_elements())
        .map(|e| bounds(support.element(e)[..4].iter().map(|&n| nodes[n as usize])))
        .collect();
    buckets(&boxes, bounds(nodes.iter().copied()))
}

/// Make the bucket search of the Python class `UnStructuredTetMesh`. `boxes` has the box of
/// each element and `mesh` is the box of all nodes.
///
/// The buckets are made larger if they need too much memory. The element that the search finds
/// does not change, because each bucket keeps its elements in the order of their index.
pub(crate) fn buckets(boxes: &[Bounds], mesh: Bounds) -> Search {
    let (lo, hi) = mesh;
    let length: [f64; 3] = std::array::from_fn(|k| hi[k] - lo[k]);
    let origin: [f64; 3] = std::array::from_fn(|k| lo[k] - 0.1 * length[k]);
    let size: [f64; 3] = std::array::from_fn(|k| hi[k] + 0.1 * length[k] - origin[k]);
    let longest = length.into_iter().fold(0.0, f64::max);
    // The step is half of the median element size on each axis.
    let count = std::array::from_fn(|k| {
        let mut extent: Vec<f64> = boxes.iter().map(|b| b.1[k] - b.0[k]).collect();
        extent.sort_by(f64::total_cmp);
        let n = extent.len();
        let median = 0.5 * (extent[(n - 1) / 2] + extent[n / 2]);
        // Python counts steps: 2 or more. It makes this number of cells, with the size of the
        // box divided by 1 less than this number as the step. The last cell is empty.
        let nodes = (size[k] / (0.5 * median.max(longest * 1e-6))).ceil() as usize;
        nodes.clamp(2, MAX_CELLS_AXIS + 1)
    });
    let step = std::array::from_fn(|k| size[k] / (count[k] - 1) as f64);
    let mut grid = Cells {
        origin,
        step,
        count,
    };
    let n = boxes.len();
    // With 1 cell on each axis, both limits are true. Thus the loop stops.
    while grid.count.iter().product::<usize>() > n.saturating_mul(8).max(64)
        || grid.entries(boxes) > n.saturating_mul(MAX_BUCKETS_PER_ELEMENT)
    {
        grid.count = grid.count.map(|c| c.div_ceil(2));
        grid.step = grid.step.map(|s| 2.0 * s);
    }
    let mut starts = vec![0u32; grid.count.iter().product::<usize>() + 1];
    for b in boxes {
        grid.each(b, |c| starts[c + 1] += 1);
    }
    for c in 1..starts.len() {
        starts[c] += starts[c - 1];
    }
    let mut next = starts.clone();
    let mut items = vec![0u32; starts[starts.len() - 1] as usize];
    for (e, b) in boxes.iter().enumerate() {
        grid.each(b, |c| {
            items[next[c] as usize] = e as u32;
            next[c] += 1;
        });
    }
    Search::Buckets {
        origin,
        nsteps: grid.count.map(|c| c + 1),
        step_vector: grid.step(),
        starts,
        items,
    }
}

/// Make the P1 mesh of a grid and its cell search.
fn tet_mesh(
    grid: &FieldGrid,
    frame: Option<RigidTransform>,
) -> Result<(TetraSupport, Search), String> {
    let nodes = grid
        .nsteps
        .iter()
        .try_fold(1usize, |a, &n| a.checked_mul(n));
    if nodes.is_none_or(|n| n > MAX_MESH_NODES) {
        return Err(format!("the mesh has more than {MAX_MESH_NODES} nodes"));
    }
    let support = TetraSupport::from_grid(
        &StructuredGrid3D::new(grid.origin, grid.nsteps, grid.step_vector),
        Order::P1,
        frame,
    )
    .map_err(|e| e.to_string())?;
    // `from_grid` accepts only 2 or more nodes on each axis.
    let search = Search::Cells {
        origin: grid.origin,
        nsteps_cells: grid.nsteps.map(|n| n - 1),
        step_vector: grid.step_vector,
    };
    Ok((support, search))
}

/// The keys of the JSON text of a P2 support that the load uses.
#[derive(Deserialize)]
struct P2Arrays {
    nodes: Vec<[f64; 3]>,
    elements: Vec<[u32; 10]>,
}

/// Make the P2 mesh of the arrays of `support_json` and its bucket search.
///
/// The load does not use the key `neighbours`, because Python has a different order, nor the
/// grid keys.
fn p2_mesh(
    support_json: &str,
    frame: Option<RigidTransform>,
) -> Result<(TetraSupport, Search), String> {
    let P2Arrays { nodes, elements } =
        serde_json::from_str(support_json).map_err(|e| format!("support_json: {e}"))?;
    if elements.is_empty() {
        return Err("the mesh has no element".to_string());
    }
    if nodes.iter().flatten().any(|c| !c.is_finite()) {
        return Err("a node of the mesh is not finite".to_string());
    }
    if elements
        .iter()
        .flatten()
        .any(|&i| i as usize >= nodes.len())
    {
        return Err("an element has a node index that is out of range".to_string());
    }
    let mesh = bounds(nodes.iter().copied());
    let length: [f64; 3] = std::array::from_fn(|k| mesh.1[k] - mesh.0[k]);
    if length.iter().any(|l| !l.is_finite()) {
        return Err("the mesh is too large".to_string());
    }
    let boxes: Vec<Bounds> = elements
        .iter()
        .map(|e| {
            bounds(
                [e[0], e[1], e[2], e[3]]
                    .into_iter()
                    .map(|n| nodes[n as usize]),
            )
        })
        .collect();
    let support = TetraSupport::new(
        Order::P2,
        nodes,
        elements.as_flattened().to_vec(),
        None,
        Orientation::Any,
        frame,
    )
    .map_err(|e| e.to_string())?;
    Ok((support, buckets(&boxes, mesh)))
}

/// Make the field of a foliation from its solved field.
///
/// `None`: a structured grid that has fewer than 2 nodes on an axis. A bad mesh is an error,
/// because the file is not trusted.
fn support_field(
    f: &SolvedField,
    frame: Option<RigidTransform>,
) -> Result<Option<SupportField>, ModelError> {
    let mesh = match &f.support {
        FieldSupport::Grid(_) => return Ok(grid_field(f, frame).map(SupportField::Grid)),
        FieldSupport::Tet(grid) => tet_mesh(grid, frame),
        FieldSupport::P2 { support_json } => p2_mesh(support_json, frame),
    };
    let fail = |reason: String| ModelError::Recipe {
        path: f.name.clone(),
        reason,
    };
    let (support, search) = mesh.map_err(fail)?;
    if f.values.len() != support.n_nodes() {
        return Err(fail("the values do not match the mesh".to_string()));
    }
    Ok(Some(SupportField::Tetra(TetraField::new(
        Arc::new(support),
        Arc::new(search),
        f.values.clone(),
    ))))
}

/// The `faults` list of a foliation or a domain fault entry. Any other entry gives `None`.
fn foliation_faults(entry: Option<&recipe::Feature>) -> Option<&Option<Vec<String>>> {
    match entry? {
        recipe::Feature::Foliation(e) => Some(&e.faults),
        recipe::Feature::DomainFault(e) => Some(&e.faults),
        _ => None,
    }
}

/// `true` if the source of each `positive` and `negative` entry in `regions` is loaded.
fn regions_loaded(
    regions: Option<&[recipe::RegionEntry]>,
    indices: &HashMap<String, usize>,
) -> bool {
    regions.into_iter().flatten().all(|r| {
        r.kind == RegionKind::Everywhere
            || r.feature.as_ref().is_some_and(|s| indices.contains_key(s))
    })
}

/// Make the 3 member fields of a fault or a fold frame from the fields `name__0..2`.
///
/// A member that is not on a support, or a bad mesh, is an error or `None`. A missing third
/// field is a zero field on the support of the first. With `same_kind`, the 3 members must be
/// all grids or all meshes, else the result is `None`. The members of a fold frame can have
/// different kinds of support.
fn member_fields(
    fields: &SolvedFields,
    name: &str,
    frame: Option<RigidTransform>,
    same_kind: bool,
) -> Result<Option<[SupportField; 3]>, ModelError> {
    let field = |k: usize| {
        let key = format!("{name}__{k}");
        fields.fields.iter().find(|f| f.name == key)
    };
    let Some(a) = field(0)
        .map(|f| support_field(f, frame))
        .transpose()?
        .flatten()
    else {
        return Ok(None);
    };
    let Some(b) = field(1)
        .map(|f| support_field(f, frame))
        .transpose()?
        .flatten()
    else {
        return Ok(None);
    };
    let c = match field(2) {
        None => match &a {
            SupportField::Grid(g) => SupportField::Grid(GridField {
                data: vec![0.0; g.data.len()].into(),
                ..g.clone()
            }),
            SupportField::Tetra(t) => SupportField::Tetra(TetraField::new(
                t.support.clone(),
                t.search.clone(),
                vec![0.0; t.values.len()],
            )),
        },
        Some(f) => match support_field(f, frame)? {
            Some(c) => c,
            None => return Ok(None),
        },
    };
    let same = matches!(
        (&a, &b, &c),
        (
            SupportField::Grid(_),
            SupportField::Grid(_),
            SupportField::Grid(_)
        ) | (
            SupportField::Tetra(_),
            SupportField::Tetra(_),
            SupportField::Tetra(_)
        )
    );
    Ok((same || !same_kind).then_some([a, b, c]))
}

/// The number of evaluation points that a saved profile has.
const EVALUATION_POINTS: usize = 300;

/// Make the saved profile of a profile report (the Python `_profile_state`).
fn saved_profile(report: &ProfileReport) -> SavedProfile {
    let (kind, params) = match report.profile {
        RotationProfile::Fourier { c0, c1, c2, w } => (
            "FourierSeriesFoldRotationAngleProfile",
            vec![("c0", c0), ("c1", c1), ("c2", c2), ("w", w)],
        ),
        RotationProfile::Trigonometric {
            origin,
            wavelength,
            min,
            max,
        } => (
            "TrigoFoldRotationAngleProfile",
            vec![
                ("origin", origin),
                ("wavelength", wavelength),
                ("inflectionpointangle_min", min),
                ("inflectionpointangle_max", max),
            ],
        ),
    };
    let low = report
        .coordinate
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let high = report
        .coordinate
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    // A profile with no data has no range of coordinates to evaluate.
    let evaluation_points = if report.coordinate.is_empty() {
        Vec::new()
    } else {
        let last = (EVALUATION_POINTS - 1) as f64;
        (0..EVALUATION_POINTS)
            .map(|i| low + (high - low) * (i as f64) / last)
            .collect()
    };
    SavedProfile {
        kind: kind.to_string(),
        rotation_angle: report.angles.clone(),
        fold_frame_coordinate: report.coordinate.clone(),
        params: params
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        evaluation_points,
    }
}

/// Make the fold state of a fold report (the Python `_fold_state`).
pub(crate) fn saved_fold(report: &FoldReport) -> SavedFold {
    let (fold_axis, fold_axis_rotation) = match &report.axis {
        AxisSource::Given(a) | AxisSource::MeanLineation(a) => (Some(*a), None),
        AxisSource::Rotation(p) => (None, Some(saved_profile(p))),
    };
    SavedFold {
        fold_axis,
        invert_norm: report.invert_norm,
        fold_axis_rotation,
        fold_limb_rotation: Some(saved_profile(&report.limb)),
    }
}

/// Make the profile report of a saved profile. A load fits nothing, so the profile has the
/// source `Fitted { converged: true }` and no S-variogram. A profile of an unknown kind, or
/// with a missing parameter, gives `None`.
fn profile_report(saved: &SavedProfile) -> Option<ProfileReport> {
    let param = |key: &str| saved.params.iter().find(|(k, _)| k == key).map(|&(_, v)| v);
    let profile = match saved.kind.as_str() {
        "FourierSeriesFoldRotationAngleProfile" => RotationProfile::Fourier {
            c0: param("c0")?,
            c1: param("c1")?,
            c2: param("c2")?,
            w: param("w")?,
        },
        "TrigoFoldRotationAngleProfile" => RotationProfile::Trigonometric {
            origin: param("origin")?,
            wavelength: param("wavelength")?,
            min: param("inflectionpointangle_min")?,
            max: param("inflectionpointangle_max")?,
        },
        _ => return None,
    };
    Some(ProfileReport {
        source: ProfileSource::Fitted { converged: true },
        profile,
        angles: saved.rotation_angle.clone(),
        coordinate: saved.fold_frame_coordinate.clone(),
        svariogram: None,
    })
}

/// Make the fold report of the folded feature `feature` from its saved fold. The feature
/// has the fold frame `frame`. A saved fold that the load cannot use gives `None`.
fn fold_report_of(feature: &str, frame: &str, saved: &SavedFold) -> Option<FoldReport> {
    let axis = match (saved.fold_axis, &saved.fold_axis_rotation) {
        (Some(a), _) => AxisSource::Given(a),
        (None, Some(p)) => AxisSource::Rotation(profile_report(p)?),
        (None, None) => return None,
    };
    Some(FoldReport {
        feature: feature.to_string(),
        frame: frame.to_string(),
        axis,
        limb: profile_report(saved.fold_limb_rotation.as_ref()?)?,
        invert_norm: saved.invert_norm,
    })
}

/// The fold frame of a feature, and whether the feature has 3 fields. A fold frame has no
/// fold frame of its own.
struct FoldKind<'a> {
    faults: Option<&'a Vec<String>>,
    frame: Option<&'a str>,
    three: bool,
}

/// Return the fold kind of a recipe entry, or `None` if the entry is not a fold kind.
fn fold_kind(entry: Option<&recipe::Feature>) -> Option<FoldKind<'_>> {
    match entry? {
        recipe::Feature::FoldFrame(e) => Some(FoldKind {
            faults: e.faults.as_ref(),
            frame: None,
            three: true,
        }),
        recipe::Feature::FoldedFoldFrame(e) => Some(FoldKind {
            faults: e.faults.as_ref(),
            frame: Some(&e.fold_frame),
            three: true,
        }),
        recipe::Feature::FoldedFoliation(e) => Some(FoldKind {
            faults: e.faults.as_ref(),
            frame: Some(&e.fold_frame),
            three: false,
        }),
        recipe::Feature::Foliation(e) if e.frame.is_none() => {
            e.fold.as_ref().map(|block| FoldKind {
                faults: e.faults.as_ref(),
                frame: Some(&block.fold_frame),
                three: false,
            })
        }
        _ => None,
    }
}

/// Make the model of the solved fields. `order` is the build order of the recipe.
///
/// The load makes a fault whose cut sources, region sources, abutted faults and splay faults
/// are all loaded, with a profile that it can make, and a foliation or a domain fault that is
/// not blocked (see `blocked_features`). A fault needs 3 members on structured grids, or 3 on
/// one mesh. A foliation or a domain fault can have a structured grid or a tetrahedral mesh.
/// The frames of the region entries come from the file; a missing frame comes from the loaded
/// fields.
///
/// A fold frame is loaded like a foliation, from its 3 fields `name__0..2`, into 3 new
/// slots. A folded feature is loaded only if its fold frame is loaded and the `folds` entry
/// of the file has its fold (key `name`, or `name__0` for a folded fold frame). The load
/// makes its fold report from that entry. A folded foliation that has no such entry stays
/// stale. A folded fold frame with no such entry stays stale in the same way. The load does
/// no solve and no fit.
///
/// With the new frame model (spec 035), a fault or a fold frame also needs its heading in
/// the file. Without it, its fields are of the old model: it is not loaded.
///
/// The load then applies the cuts and base restrictions of the unconformities to the
/// foliations. A foliation whose cut source has no field is not loaded. Any feature that is
/// not loaded is not in `Loaded::indices`: the caller keeps it stale. The stratigraphic
/// groups come from the history; a group whose feature is not loaded has no feature.
///
/// The boundaries of a group in values mode come from the history. The boundaries of a group
/// in interfaces mode come from its loaded field, with no region applied.
pub(crate) fn model_from_fields(
    def: &Definition,
    order: &[String],
    fields: &SolvedFields,
) -> Result<Loaded, ModelError> {
    let recipe = def.recipe();
    let mut model = empty_model(recipe)?;
    let b = &recipe.model.bounding_box;
    let entries: HashMap<&str, &recipe::Feature> = recipe
        .model
        .features
        .iter()
        .flatten()
        .map(|f| (f.name(), f))
        .collect();
    // The first slot of each feature, in build order: a fold frame and a folded fold frame
    // have 3 slots, any other feature has 1. Thus the slots are the slots of the first update.
    let mut starts = Vec::with_capacity(order.len());
    let mut total = 0;
    for name in order {
        starts.push(total);
        let three = fold_kind(entries.get(name.as_str()).copied()).is_some_and(|k| k.three);
        total += if three { 3 } else { 1 };
    }
    model.features = vec![None; total];
    let mut loader = Loader {
        recipe,
        fields,
        frame: RigidTransform::from_optional(b.local_origin, b.local_rotation)?,
        entries,
        blocked: blocked_features(recipe, &std::collections::BTreeSet::new()),
        new_model: recipe.model.frame_model != Some(FrameModel::Scalar),
        out: Loaded {
            model,
            indices: HashMap::new(),
            fault_indices: HashMap::new(),
            frame_slots: HashMap::new(),
            folds: HashMap::new(),
            region_frames: RegionFrames::new(),
        },
    };
    // The build order puts the faults of a foliation first. The cut source of a fault can
    // come after the fault: the build order has no edge from a feature to its own cut source,
    // and a group function of the history is a late feature. Thus the pass repeats until it
    // loads no more features.
    loop {
        let loaded = loader.out.indices.len();
        for (name, &index) in order.iter().zip(&starts) {
            if !loader.out.indices.contains_key(name) {
                loader.load_feature(name, index)?;
            }
        }
        if loader.out.indices.len() == loaded {
            break;
        }
    }
    let values = loaded_boundaries(def, &loader.out)?;
    let recipe = def.recipe_with(&values);
    let out = &mut loader.out;
    link_faults(&recipe, &out.indices, &out.fault_indices, &mut out.model)?;
    share_frame_orders(out);
    loader.out.region_frames = loader.region_frames(def, order);
    let Loader {
        blocked, mut out, ..
    } = loader;
    let fault_names: Vec<String> = out.fault_indices.keys().cloned().collect();
    let planes = abut_planes(def, &blocked)?;
    refresh_faults_framed(
        &recipe,
        &fault_names,
        &out.indices,
        &out.fault_indices,
        &planes,
        &out.region_frames,
        &mut out.model,
    )?;
    for name in apply_extents_framed(
        &recipe,
        &blocked,
        &out.indices,
        &out.fault_indices,
        &out.region_frames,
        &mut out.model,
    ) {
        out.indices.remove(&name);
        out.region_frames.remove(&name);
    }
    // `indices` has only the features that have a field.
    out.model.groups = Arc::new(snapshot_groups(def.history(), &values, &out.indices));
    out.model.basement = def.history().basement.as_ref().map(|u| u.id);
    Ok(out)
}

/// The load of the features from the solved fields. A feature that it cannot load is not in
/// `out.indices`.
struct Loader<'a> {
    recipe: &'a Recipe,
    fields: &'a SolvedFields,
    /// The local frame of the model.
    frame: Option<RigidTransform>,
    entries: HashMap<&'a str, &'a recipe::Feature>,
    blocked: std::collections::BTreeSet<String>,
    /// True for the new frame model (spec 035).
    new_model: bool,
    out: Loaded,
}

impl Loader<'_> {
    /// The heading of a fault or a fold frame. The old model has no use for it.
    fn heading(&self, name: &str) -> Option<crate::frame_direction::FrameHeading> {
        self.fields
            .frames
            .get(name)
            .copied()
            .filter(|_| self.new_model)
    }

    /// Load the feature `name` into the slot `index`, if all that it needs is loaded.
    fn load_feature(&mut self, name: &String, index: usize) -> Result<(), ModelError> {
        let entry = self.entries.get(name.as_str()).copied();
        if let Some(recipe::Feature::Fault(e)) = entry {
            self.load_fault(name, e, index)
        } else if let Some(kind) = fold_kind(entry) {
            self.load_fold_kind(name, &kind, index)
        } else if let Some(faults) = foliation_faults(entry) {
            let regions = entry.map_or(&[][..], |f| f.cuts_and_regions().1);
            self.load_scalar(name, faults, regions, index)
        } else {
            Ok(())
        }
    }

    /// Load the one field of the feature `name`. Return false if the file has no such field.
    fn load_field(&mut self, name: &String, index: usize) -> Result<bool, ModelError> {
        let field = self.fields.fields.iter().find(|f| f.name == *name);
        let field = field.map(|f| support_field(f, self.frame)).transpose()?;
        let Some(field) = field.flatten() else {
            return Ok(false);
        };
        self.out.model.features[index] = Some(Arc::new(Feature {
            name: name.clone(),
            field,
            order: Vec::new(),
            regions: Vec::new(),
        }));
        self.out.indices.insert(name.clone(), index);
        Ok(true)
    }

    fn load_fault(
        &mut self,
        name: &String,
        e: &recipe::FaultEntry,
        index: usize,
    ) -> Result<(), ModelError> {
        // Each abutted fault must be loaded, else the fault stays stale.
        let abuts_loaded = e
            .abuts
            .iter()
            .flatten()
            .all(|a| self.out.fault_indices.contains_key(&a.fault));
        // Each splay fault must be loaded, else the fault stays stale.
        let splays_loaded = e
            .splays
            .iter()
            .flatten()
            .all(|s| self.out.fault_indices.contains_key(s));
        // Each fault of the closure that displaces must be loaded. A closure error
        // stays an error.
        let list: Vec<String> = e.faults.iter().flatten().cloned().collect();
        let closure_loaded = fault_closure(self.recipe, &list)?.order.iter().all(|n| {
            let moves = match self.entries.get(n.as_str()) {
                Some(recipe::Feature::Fault(f)) => f.displacement != 0.0,
                _ => false,
            };
            !moves || self.out.fault_indices.contains_key(n)
        });
        // A cut source must be loaded, else the fault stays stale.
        let sources_loaded = extents_of(self.recipe, name)
            .iter()
            .all(|x| self.out.indices.contains_key(&x.source))
            && regions_loaded(e.regions.as_deref(), &self.out.indices);
        let heading = self.heading(name);
        if self.blocked.contains(name)
            || (self.new_model && heading.is_none())
            || !abuts_loaded
            || !splays_loaded
            || !closure_loaded
            || !sources_loaded
        {
            return Ok(());
        }
        let Some([a, b, c]) = member_fields(self.fields, name, self.frame, true)? else {
            return Ok(());
        };
        let profile = profile_of(e)?;
        let direction = heading.map(|h| FrameDirection::new(h, &a));
        let feature = Feature {
            name: name.clone(),
            field: a.clone(),
            order: Vec::new(),
            regions: Vec::new(),
        };
        self.out
            .fault_indices
            .insert(name.clone(), self.out.model.chain.faults.len());
        self.out.model.chain.faults.push(Arc::new(Fault {
            frame: [a, b, c],
            cutters: Vec::new(),
            regions: [Vec::new(), Vec::new(), Vec::new()],
            profile,
            displacement: e.displacement,
            steps: steps_of(e),
            direction,
        }));
        self.out.model.features[index] = Some(Arc::new(feature));
        self.out.indices.insert(name.clone(), index);
        Ok(())
    }

    fn load_fold_kind(
        &mut self,
        name: &String,
        kind: &FoldKind<'_>,
        index: usize,
    ) -> Result<(), ModelError> {
        let faults_loaded = kind
            .faults
            .iter()
            .flat_map(|l| l.iter())
            .all(|n| self.out.fault_indices.contains_key(n));
        let heading = self.heading(name);
        if self.blocked.contains(name)
            || !faults_loaded
            || (self.new_model && kind.three && heading.is_none())
        {
            return Ok(());
        }
        // A folded feature needs its loaded fold frame and its saved fold. Without
        // them it stays stale: it needs a fit and a solve.
        let report = match kind.frame {
            None => None,
            Some(frame_name) => {
                let key = if kind.three {
                    format!("{name}__0")
                } else {
                    name.clone()
                };
                let report = self
                    .fields
                    .folds
                    .get(&key)
                    .and_then(|saved| fold_report_of(name, frame_name, saved));
                if !self.out.frame_slots.contains_key(frame_name) {
                    return Ok(());
                }
                // A folded fold frame with no valid saved fold stays stale, as a
                // folded foliation does: its fields have no fold applied.
                if report.is_none() {
                    return Ok(());
                }
                report
            }
        };
        if kind.three {
            let Some(members) = member_fields(self.fields, name, self.frame, false)? else {
                return Ok(());
            };
            let first = index;
            if let Some(h) = heading {
                let direction = FrameDirection::new(h, &members[0]);
                self.out.model.frame_directions.insert(first, direction);
            }
            for (k, field) in members.into_iter().enumerate() {
                self.out.model.features[first + k] = Some(Arc::new(Feature {
                    name: format!("{name}__{k}"),
                    field,
                    order: Vec::new(),
                    regions: Vec::new(),
                }));
            }
            self.out
                .frame_slots
                .insert(name.clone(), [first, first + 1, first + 2]);
            self.out.indices.insert(name.clone(), first);
        } else if !self.load_field(name, index)? {
            return Ok(());
        }
        if let Some(report) = report {
            self.out.folds.insert(name.clone(), Arc::new(report));
        }
        Ok(())
    }

    /// Load a foliation or a domain fault with one scalar field.
    fn load_scalar(
        &mut self,
        name: &String,
        faults: &Option<Vec<String>>,
        regions: &[recipe::RegionEntry],
        index: usize,
    ) -> Result<(), ModelError> {
        let faults_loaded = faults
            .iter()
            .flatten()
            .all(|n| self.out.fault_indices.contains_key(n));
        // Each region source must be loaded, else the feature stays stale.
        if self.blocked.contains(name)
            || !faults_loaded
            || !regions_loaded(Some(regions), &self.out.indices)
        {
            return Ok(());
        }
        self.load_field(name, index)?;
        Ok(())
    }

    /// Return the frames of the region entries. A frame of the file stays. A missing frame
    /// comes from the loaded fields.
    fn region_frames(&self, def: &Definition, order: &[String]) -> RegionFrames {
        let (model, indices) = (&self.out.model, &self.out.indices);
        let mut region_frames = RegionFrames::new();
        for name in order.iter().filter(|n| indices.contains_key(*n)) {
            let regions = match self.entries.get(name.as_str()) {
                Some(f @ (recipe::Feature::Foliation(_) | recipe::Feature::DomainFault(_)))
                | Some(f @ recipe::Feature::Fault(_)) => f.cuts_and_regions().1,
                _ => &[],
            };
            let mut found = std::collections::BTreeMap::new();
            for (i, entry) in regions.iter().enumerate() {
                if entry.kind == RegionKind::Everywhere {
                    continue;
                }
                let saved = self.fields.regions.get(name).and_then(|m| m.get(&i));
                let source_loaded = entry
                    .feature
                    .as_ref()
                    .is_some_and(|s| indices.contains_key(s));
                let frame = match saved {
                    Some(frame) => *frame,
                    // `apply_extents_framed` drops a holder that has no frame.
                    None if !source_loaded => continue,
                    // A frame that cannot be set is not a load error. The holder gets no frame
                    // for this entry, as for a source that is not loaded.
                    None => match region_frame(
                        def,
                        model,
                        indices,
                        &self.out.fault_indices,
                        name,
                        i,
                        entry,
                    ) {
                        Ok(frame) => frame,
                        Err(_) => continue,
                    },
                };
                found.insert(i, frame);
            }
            if !found.is_empty() {
                region_frames.insert(name.clone(), found);
            }
        }
        region_frames
    }
}

/// Return the boundary values of the groups. The raw fields have no region yet.
fn loaded_boundaries(def: &Definition, out: &Loaded) -> Result<BoundaryValues, ModelError> {
    let (model, indices) = (&out.model, &out.indices);
    let mut values = BoundaryValues::new();
    for group in &def.history().groups {
        match group.mode {
            GroupMode::Values => {
                values.insert(group.name.clone(), group.boundaries.clone());
            }
            GroupMode::Interfaces => {
                let Some(feature) = indices
                    .get(&group.function)
                    .and_then(|&i| model.features.get(i))
                    .and_then(Option::as_ref)
                else {
                    continue;
                };
                let field = |points: &[[f64; 3]]| -> Vec<f64> {
                    points.iter().map(|&p| feature.field.value(p)).collect()
                };
                let reports = interface_boundaries(def, &group.name, &field)?;
                values.insert(
                    group.name.clone(),
                    reports.iter().map(|r| r.value).collect(),
                );
            }
        }
    }
    Ok(values)
}

/// `link_faults` gives the fault order to slot 0 of a fold frame only. The build gives all
/// three coordinates of the frame the same order, so the load does the same.
fn share_frame_orders(out: &mut Loaded) {
    let model = &mut out.model;
    for slots in out.frame_slots.values() {
        let order = match &model.features[slots[0]] {
            Some(feature) => feature.order.clone(),
            None => continue,
        };
        for &slot in &slots[1..] {
            if let Some(Some(feature)) = model.features.get_mut(slot)
                && feature.order != order
            {
                Arc::make_mut(feature).order = order.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::field::FieldEval;

    /// A trigonometric limb profile goes through the saved fold and the file, and the load
    /// gives the same profile. The saved parameters have the Python names in the Python order.
    #[test]
    fn a_trigonometric_profile_round_trips_through_the_fields_file() {
        use crate::fields_file::{load_solved_fields, write_solved_fields};
        use crate::fold_fit::ProfileSource;
        use crate::model::fold::{AxisSource, FoldReport, ProfileReport, RotationProfile};
        let profile = RotationProfile::Trigonometric {
            origin: 1.0,
            wavelength: 2.0,
            min: -0.3,
            max: 0.4,
        };
        let report = FoldReport {
            feature: "s0".into(),
            frame: "s1".into(),
            axis: AxisSource::Given([0.0, 1.0, 0.0]),
            limb: ProfileReport {
                source: ProfileSource::Supplied,
                profile: profile.clone(),
                angles: vec![10.0, 20.0],
                coordinate: vec![0.0, 5.0],
                svariogram: None,
            },
            invert_norm: false,
        };
        let saved = saved_fold(&report);
        let limb = saved.fold_limb_rotation.as_ref().expect("limb");
        let keys: Vec<&str> = limb.params.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            [
                "origin",
                "wavelength",
                "inflectionpointangle_min",
                "inflectionpointangle_max"
            ]
        );
        let folds = std::collections::BTreeMap::from([("s0".to_string(), saved)]);
        let path =
            std::env::temp_dir().join(format!("trigo_load_{}.fields.npz", std::process::id()));
        write_solved_fields(&path, "d", &[], &folds).expect("write");
        let read = load_solved_fields(&path, "d").expect("read");
        std::fs::remove_file(&path).expect("remove");
        let back = fold_report_of("s0", "s1", &read.folds["s0"]).expect("report");
        assert_eq!(back.limb.profile, profile);
    }

    /// Load the field of the foliation `a`. The foliation `b` has no field. Each of them is
    /// the feature of one group. The unconformity is an onlap: it gives no cut.
    fn load(support: FieldSupport, values: Vec<f64>) -> Result<Loaded, ModelError> {
        let def = definition(
            r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {origin: [0, 10, 20], maximum: [2, 14, 26], nsteps: [3, 3, 3]}
  features:
    - {kind: foliation, name: a}
    - {kind: foliation, name: b}
  history:
    - {kind: unit, name: low, id: 1, group: {name: ga, feature: a}}
    - {kind: unconformity, name: u, type: onlap}
    - {kind: unit, name: high, id: 2, group: {name: gb, feature: b}}
"#,
        );
        let fields = SolvedFields {
            regions: Default::default(),
            folds: Default::default(),
            fields: vec![SolvedField {
                name: "a".to_string(),
                support,
                values,
            }],
            frames: Default::default(),
        };
        model_from_fields(&def, &["a".to_string(), "b".to_string()], &fields)
    }

    /// Make the definition of a version 3 text.
    fn definition(text: &str) -> Definition {
        let source = crate::history::parse_history(text, false).expect("history");
        Definition::load(source, None).expect("definition")
    }

    /// The Python `to_dict` of a P2 support of 2 x 2 x 2 cells.
    fn p2_json() -> serde_json::Value {
        serde_json::from_str(include_str!("../tests/data/instructions/p2_support.json"))
            .expect("JSON")
    }

    /// Check a loaded field that has the value `z` at each node, and check the groups.
    fn check_z(loaded: &Loaded) {
        assert_eq!(loaded.indices, HashMap::from([("a".to_string(), 0)]));
        assert!(loaded.model.features[1].is_none());
        let feature = loaded.model.features[0].as_ref().expect("a");
        assert!(matches!(feature.field, SupportField::Tetra(_)));
        for x in [0.1, 0.7, 1.3, 1.9] {
            for y in [10.3, 11.9, 13.1] {
                for z in [20.2, 22.9, 25.7] {
                    let v = feature.field.value([x, y, z]);
                    assert!((v - z).abs() < 1e-9, "{x} {y} {z}: {v}");
                }
            }
        }
        assert!(feature.field.value([-5.0, 12.0, 23.0]).is_nan());
        let groups: Vec<(Option<usize>, usize)> = loaded
            .model
            .groups
            .iter()
            .map(|g| (g.feature, g.ids.len()))
            .collect();
        // The order is from the bottom. The group of `b` has no feature.
        assert_eq!(groups, [(Some(0), 1), (None, 1)]);
        // The basement is on by default. It has the smallest free id.
        assert_eq!(loaded.model.basement, Some(0));
    }

    fn tet_grid(nsteps: [usize; 3]) -> FieldGrid {
        FieldGrid {
            origin: [0.0, 10.0, 20.0],
            step_vector: [1.0, 2.0, 3.0],
            nsteps,
            rotation_xy: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    #[test]
    fn a_tet_field_of_a_foliation_is_loaded() {
        let values = (0..27).map(|i| 20.0 + 3.0 * (i / 9) as f64).collect();
        let loaded = load(FieldSupport::Tet(tet_grid([3, 3, 3])), values).expect("load");
        check_z(&loaded);
    }

    #[test]
    fn a_p2_field_of_a_foliation_is_loaded() {
        let file = p2_json();
        let nodes: Vec<[f64; 3]> = serde_json::from_value(file["nodes"].clone()).expect("nodes");
        let support_json = file.to_string();
        let values = nodes.iter().map(|p| p[2]).collect();
        let loaded = load(FieldSupport::P2 { support_json }, values).expect("load");
        check_z(&loaded);
    }

    /// Load a fault `f` and a foliation `a` with `f` in its faults. The fault event is after
    /// the group of `a`, so the history gives `f` to `a`. The file has the fields `names` on
    /// a grid of 3 x 3 x 3 nodes.
    fn load_fault(names: &[&str]) -> Loaded {
        let def = definition(
            r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {origin: [0, 10, 20], maximum: [2, 14, 26], nsteps: [3, 3, 3]}
  frame_model: scalar
  features:
    - {kind: fault, name: f, displacement: 2.0}
    - {kind: foliation, name: a}
  history:
    - {kind: unit, name: low, id: 1, group: {name: ga, feature: a}}
    - {kind: fault, feature: f, acts_on: [ga]}
"#,
        );
        let fields = SolvedFields {
            regions: Default::default(),
            folds: Default::default(),
            fields: names
                .iter()
                .map(|n| SolvedField {
                    name: (*n).to_string(),
                    support: FieldSupport::Grid(tet_grid([3, 3, 3])),
                    values: vec![1.0; 27],
                })
                .collect(),
            frames: Default::default(),
        };
        let order = ["f".to_string(), "a".to_string()];
        model_from_fields(&def, &order, &fields).expect("load")
    }

    #[test]
    fn a_fault_with_three_fields_is_loaded() {
        let loaded = load_fault(&["f__0", "f__1", "f__2", "a"]);
        assert_eq!(loaded.fault_indices, HashMap::from([("f".to_string(), 0)]));
        assert_eq!(loaded.indices.len(), 2);
        let fault = &loaded.model.chain.faults[0];
        let SupportField::Grid(c) = &fault.frame[2] else {
            panic!("a grid field")
        };
        assert!((c.data.get(0) - 1.0).abs() < 1e-12);
        assert_eq!(fault.displacement, 2.0);
        assert_eq!(fault.steps, 10);
        let a = loaded.model.features[1].as_ref().expect("a");
        assert_eq!(a.order, [0]);
    }

    #[test]
    fn a_fault_with_no_third_field_gets_a_zero_field() {
        let loaded = load_fault(&["f__0", "f__1", "a"]);
        let fault = &loaded.model.chain.faults[0];
        let SupportField::Grid(c) = &fault.frame[2] else {
            panic!("a grid field")
        };
        assert_eq!(c.data.to_f64(), vec![0.0; 27]);
        assert!(loaded.indices.contains_key("f"));
    }

    #[test]
    fn a_fault_with_a_missing_field_is_not_loaded_and_its_foliation_stays_stale() {
        let loaded = load_fault(&["f__0", "a"]);
        assert!(loaded.fault_indices.is_empty());
        assert!(loaded.indices.is_empty());
    }

    #[test]
    fn a_target_of_a_cut_source_with_no_field_is_not_loaded() {
        // The history gives `cut_by` to `a` (the old group), with the source `b` (the young
        // group).
        let def = definition(
            r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {origin: [0, 10, 20], maximum: [2, 14, 26], nsteps: [3, 3, 3]}
  features:
    - {kind: foliation, name: a}
    - {kind: foliation, name: b}
  history:
    - {kind: unit, name: low, id: 1, group: {name: ga, feature: a}}
    - {kind: unconformity, name: u, type: erode}
    - {kind: unit, name: high, id: 2, group: {name: gb, feature: b}}
"#,
        );
        // The file has the field of the target `a`, but not the field of its source `b`.
        let fields = SolvedFields {
            regions: Default::default(),
            folds: Default::default(),
            fields: vec![SolvedField {
                name: "a".to_string(),
                support: FieldSupport::Tet(tet_grid([3, 3, 3])),
                values: vec![0.0; 27],
            }],
            frames: Default::default(),
        };
        let order = ["a".to_string(), "b".to_string()];
        let loaded = model_from_fields(&def, &order, &fields).expect("load");
        assert!(loaded.indices.is_empty());
        assert!(loaded.model.features.iter().all(Option::is_none));
        let groups = &loaded.model.groups;
        assert_eq!(groups.len(), 2);
        assert!(groups.iter().all(|g| g.feature.is_none()));
        assert_eq!(groups[0].ids, [1]);
    }

    /// Check that the load of a bad field is a recipe error.
    fn rejected(support: FieldSupport, values: usize) {
        let result = load(support, vec![0.0; values]);
        assert!(matches!(result, Err(ModelError::Recipe { .. })));
    }

    #[test]
    fn a_bad_mesh_is_an_error() {
        rejected(FieldSupport::Tet(tet_grid([1, 3, 3])), 9);
        rejected(FieldSupport::Tet(tet_grid([1 << 30; 3])), 1);
        rejected(FieldSupport::Tet(tet_grid([3, 3, 3])), 26);
        let flat = FieldGrid {
            step_vector: [1.0, 0.0, 3.0],
            ..tet_grid([3, 3, 3])
        };
        rejected(FieldSupport::Tet(flat), 27);

        let p2 = |support_json: String| rejected(FieldSupport::P2 { support_json }, 117);
        p2("not JSON".to_string());
        p2(r#"{"nodes": [], "elements": []}"#.to_string());
        type Change = fn(&mut serde_json::Value);
        let changes: [Change; 6] = [
            |f| f["nodes"][0] = serde_json::json!([0.0, 1.0]),
            |f| f["nodes"][0][0] = serde_json::json!(1e308),
            |f| f["elements"][0][9] = serde_json::json!(117),
            |f| f["elements"][0][0] = serde_json::json!(-1),
            |f| f["elements"][0] = serde_json::json!([0, 1, 2, 3]),
            |f| f["elements"][0] = serde_json::json!([0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        ];
        for change in changes {
            let mut file = p2_json();
            change(&mut file);
            p2(file.to_string());
        }
        // The count of values is not the count of nodes.
        let support_json = p2_json().to_string();
        rejected(FieldSupport::P2 { support_json }, 116);
    }

    #[test]
    fn p2_elements_that_cover_the_mesh_need_little_memory() {
        // Each element is as large as the mesh. The mesh checks refuse copies of one element.
        let corners = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let element = [0u32, 1, 2, 3, 0, 0, 0, 0, 0, 0];
        let file = serde_json::json!({"nodes": corners, "elements": vec![element; 2000]});
        p2_mesh(&file.to_string(), None).expect_err("copies of one element");
        // Separate elements of the same size load. The lookup table of the mesh has a limit.
        let n = 2000u32;
        let nodes: Vec<[f64; 3]> = (0..n)
            .flat_map(|e| corners.map(|c| c.map(|x| x + f64::from(e) * 1e-6)))
            .collect();
        let elements: Vec<[u32; 10]> = (0..n)
            .map(|e| std::array::from_fn(|k| 4 * e + (k % 4) as u32))
            .collect();
        let file = serde_json::json!({"nodes": nodes, "elements": elements});
        let (support, _) = p2_mesh(&file.to_string(), None).expect("load");
        assert_eq!(support.n_elements(), 2000);
    }

    #[test]
    fn buckets_stay_small_with_a_wide_range_of_element_sizes() {
        // Many small boxes and one large box: the median step gives too many buckets.
        let mut boxes: Vec<Bounds> = (0..100)
            .map(|i| {
                let x = f64::from(i) * 1e-3;
                ([x; 3], [x + 1e-3; 3])
            })
            .collect();
        boxes.push(([0.0; 3], [1000.0; 3]));
        let Search::Buckets { starts, items, .. } = buckets(&boxes, ([0.0; 3], [1000.0; 3])) else {
            panic!("a bucket search is expected");
        };
        assert!(starts.len() <= 8 * boxes.len() + 1);
        assert!(items.len() <= MAX_BUCKETS_PER_ELEMENT * boxes.len());
    }

    #[test]
    fn float_repr_matches_python() {
        let cases: [(f64, &str); 14] = [
            (1e-5, "1e-05"),
            (1e16, "1e+16"),
            (123456789012345680.0, "1.2345678901234568e+17"),
            (0.1, "0.1"),
            (5e-324, "5e-324"),
            (1.5e300, "1.5e+300"),
            (1.0, "1.0"),
            (-0.0, "-0.0"),
            (100.0, "100.0"),
            (0.0001, "0.0001"),
            (1e15, "1000000000000000.0"),
            (-2.5, "-2.5"),
            (123.456, "123.456"),
            (0.00015, "0.00015"),
        ];
        for (x, s) in cases {
            assert_eq!(float_repr(x), s, "{x:e}");
        }
        assert_eq!(float_repr(f64::NAN), "NaN");
        assert_eq!(float_repr(f64::INFINITY), "Infinity");
        assert_eq!(float_repr(f64::NEG_INFINITY), "-Infinity");
    }

    #[test]
    fn text_is_escaped_as_python_does() {
        let mut s = String::new();
        write_text(&mut s, "a\"b\\c\n\u{7f}\u{e9}\u{1f600}");
        assert_eq!(s, "\"a\\\"b\\\\c\\n\\u007f\\u00e9\\ud83d\\ude00\"");
    }

    #[test]
    fn keys_are_sorted_and_compact() {
        let d = recipe_digest("b: 1\na: [1.0, .nan, null, true]\n", false).unwrap();
        let mut s = String::new();
        let v = Value::Map(vec![
            ("b".into(), Value::Int("1".into())),
            (
                "a".into(),
                Value::List(vec![
                    Value::Float(1.0),
                    Value::Float(f64::NAN),
                    Value::Null,
                    Value::Bool(true),
                ]),
            ),
        ]);
        write_value(&mut s, &v);
        assert_eq!(s, "{\"a\":[1.0,NaN,null,true],\"b\":1}");
        assert_eq!(d.len(), 64);
    }
}
