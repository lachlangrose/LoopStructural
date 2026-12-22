//! Golden tests of the surfaces and the block model against Python (spec 027, task T015).
//!
//! The references are `tests/model_golden/cases/<case>/surfaces.npz`, made by
//! `tests/native/make_surface_references.py`. No test needs Python.
//!
//! - SC-001: the kernel on the Python node values gives the Python mesh (1e-6 L).
//! - SC-002: the engine surfaces give the Python meshes by feature and isovalue (1e-3 L).
//! - SC-003: the analytic depths of `an_flat_layers` and the plane of `an_fault_throw`.
//! - SC-004: the block model gives the Python unit ids.
//! - SC-005: 1 thread and 8 threads give the same bits (feature `parallel`).
//! - SC-013: the exact end at cuts and faults, with the trilinear measure of OP2.
//!
//! L is the longest side of the box and h the largest cell side of the surface grid. A test
//! does not change a tolerance. A failed test prints the measured numbers (`MEASURE` lines).

#![cfg(feature = "recipe")]

pub mod common;
#[allow(dead_code)]
#[path = "common/surfaces.rs"]
mod support;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use loop_interpolation_core::StandardFactory;
#[cfg(feature = "parallel")]
use loop_io_core::{Association, DataArray};
use loop_io_core::{BlockModel, FEATURE, Surface, UNIT_ID, VALUE, Values};
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::fault::{Region, Side};
use loop_model_core::surfaces::grid::NodeGrid;
use loop_model_core::surfaces::kernel::isosurface;
use loop_model_core::surfaces::{BlockModelRequest, Isovalues, Skipped, SurfaceResult};
use support::{Lattice, MeshIndex, Reference, weld};

/// The 16 cases of SC-002.
const CASES: [&str; 16] = [
    "an_flat_layers",
    "an_dipping_plane",
    "an_erosional_unconformity",
    "ex_basic_4_multiple_groups",
    "ex_basic_5_using_stratigraphic_column",
    "an_fault_throw",
    "an_fault_tip",
    "ex_basic_6_unconformities_and_faults",
    "ex_basic_7_fault_parameters_a",
    "ex_basic_7_fault_parameters_b",
    "ex_basic_7_fault_parameters_c",
    "ex_basic_7_fault_parameters_d",
    "ex_advanced_1_map_with_faults",
    "ex_fault_1_fault_only",
    "ex_fault_2_fault_network",
    "an_fault_splay",
];

/// The cells of the block model of the references.
const BLOCK_CELLS: [usize; 3] = [100, 100, 50];

// ---- the engine of a case ----

fn case_dir(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
}

/// Return the version 3 recipe of the golden case `case`. The tests run in parallel and
/// convert one at a time.
fn v3_recipe_of(case: &str) -> PathBuf {
    static CONVERT: Mutex<()> = Mutex::new(());
    let _guard = CONVERT.lock().unwrap_or_else(|e| e.into_inner());
    common::v3::v3_recipe(&case_dir(case).join("recipe.yaml"))
}

/// Make an engine from a golden recipe, with no solved fields, and do the first update.
fn golden(case: &str) -> Model {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut engine =
        Model::from_recipe_file(&v3_recipe_of(case), Arc::new(StandardFactory), options)
            .expect("engine of the golden recipe");
    engine.update().expect("update");
    engine
}

/// A case with its engine, its reference and its surfaces on the default grid.
struct Fixture {
    case: &'static str,
    engine: Model,
    reference: Reference,
    strat: SurfaceResult,
    faults: SurfaceResult,
}

impl Fixture {
    /// The engine surfaces in the order of Python: stratigraphic, then fault.
    fn surfaces(&self) -> Vec<&Surface> {
        self.strat
            .surfaces
            .iter()
            .chain(&self.faults.surfaces)
            .collect()
    }

    /// The largest cell side of the surface grid.
    fn h(&self) -> f64 {
        self.reference.steps().into_iter().fold(0.0, f64::max)
    }

    /// The node grid of the surface grid of the reference.
    fn grid(&self) -> NodeGrid {
        NodeGrid {
            origin: self.reference.origin,
            step: self.reference.steps(),
            nodes: self.reference.nsteps,
        }
    }
}

/// Build a case one time for all the tests of the process.
fn fixture(case: &'static str) -> Arc<Fixture> {
    static CACHE: Mutex<BTreeMap<&'static str, Arc<OnceLock<Arc<Fixture>>>>> =
        Mutex::new(BTreeMap::new());
    let cell = CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(case)
        .or_default()
        .clone();
    cell.get_or_init(|| {
        let engine = golden(case);
        let reference = Reference::load(&case_dir(case));
        let strat = engine
            .stratigraphic_surfaces(None, false, None)
            .expect("stratigraphic surfaces");
        let faults = engine.fault_surfaces(None, None).expect("fault surfaces");
        Arc::new(Fixture {
            case,
            engine,
            reference,
            strat,
            faults,
        })
    })
    .clone()
}

// ---- the distance measures ----

/// The vertices at 2 grid cell sizes or less from a fault or an unconformity surface of the
/// engine. SC-001 and SC-002 do not compare them (spec: "Assumptions").
struct Exclusion<'a> {
    /// The name and the mesh of each fault surface.
    faults: Vec<(String, MeshIndex)>,
    /// The unconformity regions with the source feature and the value of their cut.
    regions: Vec<(&'a Region, String, f64)>,
    engine: &'a Model,
    limit: f64,
    step: f64,
}

impl<'a> Exclusion<'a> {
    fn new(fixture: &'a Fixture) -> Exclusion<'a> {
        let faults: Vec<(String, MeshIndex)> = fixture
            .faults
            .surfaces
            .iter()
            .map(|s| (s.name.clone(), MeshIndex::new(&s.vertices, &s.triangles)))
            .collect();
        let snapshot = fixture.engine.snapshot();
        // The regions of a feature, or the first list of regions of a fault, are one region
        // for each extent of `Model::extents`, in the same order. The extent names the source
        // feature and the value of the cut. Abut regions of a fault come after the cuts.
        let mut regions: Vec<(&Region, String, f64)> = Vec::new();
        let mut add = |name: &str, list: &'a [Region]| {
            let extents = fixture.engine.extents(name).expect("extents");
            for (region, extent) in list.iter().zip(&extents) {
                if matches!(region, Region::Unconformity { .. }) {
                    regions.push((region, extent.source.clone(), extent.value));
                }
            }
        };
        for f in snapshot.features.iter().flatten() {
            add(&f.name, &f.regions);
        }
        // The chain index of a fault is its place among the faults of the recipe
        // (`fault_indices` checks this).
        let fault_names = fixture
            .engine
            .recipe()
            .model
            .features
            .iter()
            .flatten()
            .filter_map(|f| match f {
                loop_model_core::recipe::Feature::Fault(e) => Some(e.name.as_str()),
                _ => None,
            });
        for (index, name) in fault_names.enumerate() {
            if let Some(list) = snapshot
                .chain
                .faults
                .get(index)
                .and_then(|f| f.regions.first())
            {
                add(name, list);
            }
        }
        let h = fixture.h();
        Exclusion {
            faults,
            regions,
            engine: &fixture.engine,
            limit: 2.0 * h,
            step: 0.1 * h,
        }
    }

    /// True if `p` is within 2 cell sizes of a fault surface or of an unconformity. The
    /// distance to an unconformity is the margin divided by the norm of its gradient. The
    /// vertices of the surface of the fault `own` do not count its own mesh: only the other
    /// cuts and faults end the surface. For a surface that is not a fault, `own` is its
    /// feature name and matches no fault.
    fn excluded(&self, p: [f64; 3], own: &str, value: f64) -> bool {
        if self
            .faults
            .iter()
            .any(|(name, mesh)| name != own && mesh.distance(p, self.limit) <= self.limit)
        {
            return true;
        }
        let chain = &self.engine.snapshot().chain;
        let free = vec![Side::Free; chain.faults.len()];
        let none = vec![false; chain.faults.len()];
        self.regions.iter().any(|(region, source, cut)| {
            // The cut that defines the surface does not exclude it.
            if source == own && same_value(*cut, value) {
                return false;
            }
            let m = region.margin(chain, p, &free, &none);
            if !m.is_finite() {
                return false;
            }
            let mut norm = 0.0;
            for a in 0..3 {
                let (mut up, mut down) = (p, p);
                up[a] += self.step;
                down[a] -= self.step;
                let slope = (region.margin(chain, up, &free, &none)
                    - region.margin(chain, down, &free, &none))
                    / (2.0 * self.step);
                norm += if slope.is_finite() {
                    slope * slope
                } else {
                    0.0
                };
            }
            let norm = f64::sqrt(norm);
            m.abs() <= self.limit * norm || (norm == 0.0 && m == 0.0)
        })
    }
}

/// The result of the distance of one list of vertices to a mesh.
#[derive(Clone, Copy, Debug, Default)]
struct Stat {
    /// The largest distance of a counted vertex.
    max: f64,
    /// The number of counted vertices above the limit.
    over: usize,
    /// The number of counted vertices.
    counted: usize,
    /// The number of vertices that the exclusion removed.
    excluded: usize,
    /// The number of vertices on a box face where the node values equal the isovalue.
    on_face: usize,
}

/// The distance of each vertex of `points` to `mesh`, without the excluded ones.
fn directed(
    points: &[[f64; 3]],
    mesh: &MeshIndex,
    limit: f64,
    exclusion: &Exclusion,
    own: (&str, f64),
    faces: &[(usize, f64)],
    face_tolerance: f64,
) -> Stat {
    let mut stat = Stat::default();
    for &p in points {
        if faces
            .iter()
            .any(|&(axis, at)| (p[axis] - at).abs() <= face_tolerance)
        {
            stat.on_face += 1;
            continue;
        }
        if exclusion.excluded(p, own.0, own.1) {
            stat.excluded += 1;
            continue;
        }
        let d = mesh.distance(p, f64::INFINITY);
        stat.counted += 1;
        stat.max = stat.max.max(d);
        if d.is_nan() || d > limit {
            stat.over += 1;
        }
    }
    stat
}

/// A mesh as vertices and triangles.
type Mesh = (Vec<[f64; 3]>, Vec<[u32; 3]>);

/// Compare two meshes at their vertices, in both directions. Return the statistic of the
/// distance of the vertices of `a` to `b` and of `b` to `a`.
fn both_directions(
    a: &Mesh,
    b: &Mesh,
    limit: f64,
    exclusion: &Exclusion,
    own: (&str, f64),
    faces: &[(usize, f64)],
    face_tolerance: f64,
) -> (Stat, Stat) {
    let (index_a, index_b) = (MeshIndex::new(&a.0, &a.1), MeshIndex::new(&b.0, &b.1));
    (
        directed(&a.0, &index_b, limit, exclusion, own, faces, face_tolerance),
        directed(&b.0, &index_a, limit, exclusion, own, faces, face_tolerance),
    )
}

/// The failures of a test. A test prints all measures, then fails with all failures.
#[derive(Default)]
struct Verdict {
    failures: Vec<String>,
}

impl Verdict {
    /// Print one measure line and record a failure if `ok` is false.
    fn check(&mut self, ok: bool, line: String) {
        println!("MEASURE {line} -> {}", if ok { "pass" } else { "FAIL" });
        if !ok {
            self.failures.push(line);
        }
    }

    fn finish(self) {
        assert!(
            self.failures.is_empty(),
            "{} failed:\n{}",
            self.failures.len(),
            self.failures.join("\n")
        );
    }
}

/// The text of a statistic for a `MEASURE` line.
fn stat_text(label: &str, s: &Stat) -> String {
    format!(
        "{label} max={:.3e} over={} counted={} excluded={} on_face={}",
        s.max, s.over, s.counted, s.excluded, s.on_face
    )
}

/// The Python surfaces of a case as meshes with their isovalue and feature, in Python order.
fn python_surfaces(reference: &Reference) -> Vec<(String, String, f64, Mesh)> {
    (0..reference.names.len())
        .map(|i| {
            (
                reference.names[i].clone(),
                reference.feature(i),
                reference.value(i),
                (reference.vertices(i), reference.triangles(i)),
            )
        })
        .collect()
}

fn mesh_of(surface: &Surface) -> Mesh {
    (surface.vertices.clone(), surface.triangles.clone())
}

/// The cases where SC-001 or SC-002 measure no vertex, because the exclusion removes every
/// vertex: (case, reason). The surface that a cut defines is not excluded by that cut. The test
/// fails if a listed case measures a vertex, so the list is exact.
const NOTHING_FAR_FROM_A_CUT: [(&str, &str); 2] = [
    (
        "ex_basic_5_using_stratigraphic_column",
        "the only surface unit1 is strati2 = 0 and the unconformity of strati2 is at value 1.0, not 0: at its vertices the margin to this cut is at most 1.0 (measured range -0.99997 to 0.99997), and the grid of 22 x 32 x 16 nodes has 2 cells = 352.4, so all 704 vertices are within 2 cells of this cut",
    ),
    (
        "ex_basic_7_fault_parameters_c",
        "surface grid 37 x 37 x 8: besides the cuts strati2 = 0 and strati = 0 this case has the unconformity nconf at value 0. The cut strati excludes all vertices of series1 (strati2 = 0) and the cut nconf too; the cuts strati2 and nconf exclude all vertices of series3 (strati = 0); all 3 cuts and the fault exclude the fault surface. So every vertex is within 2 cells of a cut that does not define its surface",
    ),
];

/// The reason of a case in `NOTHING_FAR_FROM_A_CUT`, if it is in the list.
fn nothing_far_reason(case: &str) -> Option<&'static str> {
    NOTHING_FAR_FROM_A_CUT
        .iter()
        .find(|(c, _)| *c == case)
        .map(|(_, reason)| *reason)
}

/// The rule of the measured vertices of SC-001 and SC-002: at least 1 measured vertex, or
/// no Python surface to compare, or the case is in `NOTHING_FAR_FROM_A_CUT` and measures none.
fn check_measured(verdict: &mut Verdict, sc: &str, case: &str, counted: usize, nothing: bool) {
    match (nothing_far_reason(case), counted) {
        (Some(_), 1..) => verdict.check(
            false,
            format!("{sc} {case}: {counted} vertices measured: remove {case} from NOTHING_FAR_FROM_A_CUT"),
        ),
        (Some(reason), 0) => {
            println!("MEASURE {sc} {case}: nothing farther than 2 cells from a cut: {reason} -> pass");
        }
        (None, 0) if nothing => {
            println!("MEASURE {sc} {case}: no Python surface to compare -> pass");
        }
        (None, _) => verdict.check(
            counted > 0,
            format!("{sc} {case}: vertices measured in both directions={counted} (at least 1)"),
        ),
    }
}

// ---- SC-001 ----

/// SC-001: the kernel on the Python node values against the Python mesh, 1e-6 L.
fn sc001(case: &'static str) {
    let fixture = fixture(case);
    let reference = &fixture.reference;
    let limit = 1e-6 * reference.longest_side();
    let exclusion = Exclusion::new(&fixture);
    let grid = fixture.grid();
    let mut verdict = Verdict::default();
    println!(
        "MEASURE SC-001 {case}: L={} limit={limit:.3e}",
        reference.longest_side()
    );
    let mut counted = 0usize;
    for (name, feature, value, python) in python_surfaces(reference) {
        let nodes = reference.nodes(&feature);
        let mesh = isosurface(&grid, &nodes, value, &|_| false);
        let kernel: Mesh = (mesh.vertices, mesh.triangles);
        if python.0.is_empty() {
            verdict.check(
                kernel.0.is_empty(),
                format!(
                    "SC-001 {case} {name}: python has no vertex, kernel has {}",
                    kernel.0.len()
                ),
            );
            continue;
        }
        let (kernel_to_python, python_to_kernel) = both_directions(
            &kernel,
            &python,
            limit,
            &exclusion,
            (&feature, value),
            &[],
            0.0,
        );
        counted += kernel_to_python.counted + python_to_kernel.counted;
        let ok = kernel_to_python.over == 0 && python_to_kernel.over == 0;
        verdict.check(
            ok,
            format!(
                "SC-001 {case} {name}: {}; {}",
                stat_text("kernel->python", &kernel_to_python),
                stat_text("python->kernel", &python_to_kernel)
            ),
        );
    }
    let nothing = python_surfaces(reference).iter().all(|p| p.3.0.is_empty());
    check_measured(&mut verdict, "SC-001", case, counted, nothing);
    verdict.finish();
}

// ---- SC-002 ----

/// One engine surface for SC-002: name, feature, isovalue and mesh.
struct EngineSurface {
    name: String,
    feature: String,
    value: f64,
    mesh: Mesh,
}

/// The feature name of a surface.
fn surface_feature(surface: &Surface) -> String {
    surface
        .data
        .iter()
        .find(|a| a.name == FEATURE)
        .and_then(|a| match &a.values {
            Values::Text(t) => t.first().cloned(),
            _ => None,
        })
        .unwrap_or_default()
}

/// The isovalue of a surface.
fn surface_value(surface: &Surface) -> f64 {
    surface
        .data
        .iter()
        .find(|a| a.name == VALUE)
        .and_then(|a| match &a.values {
            Values::Float(v) => v.first().copied(),
            _ => None,
        })
        .unwrap_or(f64::NAN)
}

fn engine_surface(surface: &Surface) -> EngineSurface {
    EngineSurface {
        name: surface.name.clone(),
        feature: surface_feature(surface),
        value: surface_value(surface),
        mesh: mesh_of(surface),
    }
}

/// True if two isovalues are the same number, to the rounding of a solve.
fn same_value(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * (1.0 + a.abs().max(b.abs()))
}

/// The engine surfaces to compare with the Python surfaces, in engine order, and the skipped
/// entries of the case. `an_dipping_plane` holds 3 isosurfaces in Python.
fn engine_side(fixture: &Fixture) -> (Vec<EngineSurface>, Vec<Skipped>) {
    if fixture.case == "an_dipping_plane" {
        let result = fixture
            .engine
            .isosurfaces("strati", &Isovalues::Count(3), None)
            .expect("isosurfaces");
        return (
            result.surfaces.iter().map(engine_surface).collect(),
            Vec::new(),
        );
    }
    let surfaces = fixture.surfaces().into_iter().map(engine_surface).collect();
    let skipped = fixture
        .strat
        .skipped
        .iter()
        .chain(&fixture.faults.skipped)
        .cloned()
        .collect();
    (surfaces, skipped)
}

/// The box faces where all the Python node values of the surface equal the isovalue, to
/// 1e-4 (1 + |value|). The nodes are float32, so they have noise of about 6e-5 there. Each
/// face is the axis and the coordinate.
fn flat_faces(reference: &Reference, feature: &str, value: f64) -> Vec<(usize, f64)> {
    let nodes = reference.nodes(feature);
    let n = reference.nsteps;
    let mut faces = Vec::new();
    for axis in 0..3 {
        for last in [false, true] {
            let at = if last { n[axis] - 1 } else { 0 };
            let mut all = true;
            for k in 0..n[2] {
                for j in 0..n[1] {
                    for i in 0..n[0] {
                        if [i, j, k][axis] == at
                            && (nodes[i + n[0] * (j + n[1] * k)] - value).abs()
                                > 1e-4 * (1.0 + value.abs())
                        {
                            all = false;
                        }
                    }
                }
            }
            if all {
                let x = if last {
                    reference.maximum[axis]
                } else {
                    reference.origin[axis]
                };
                faces.push((axis, x));
            }
        }
    }
    faces
}

/// The Python surfaces that the spec 020 history changes: case, feature, value, reason. The
/// test prints them and does not compare them. The table "Changed references" of
/// `specs/020-geological-history/verification.md` does not hold these two entries (its row
/// for `an_erosional_unconformity` says "no change" for the ids, and its row for `ex_basic_5`
/// is about the basement id).
const CHANGED_BY_SPEC_020: [(&str, &str, f64, &str); 3] = [
    (
        "an_erosional_unconformity",
        "upper",
        0.0,
        "the engine group `upper` has only upper_1, with its base at the erode value 300",
    ),
    (
        "an_erosional_unconformity",
        "upper",
        100.0,
        "the engine group `upper` has only upper_1, with its base at the erode value 300",
    ),
    (
        "ex_basic_5_using_stratigraphic_column",
        "strati2",
        0.0,
        "the engine boundaries of strati2 are [1, 9]",
    ),
];

/// The known difference of spec 020 in `ex_advanced_1_map_with_faults` (see
/// `update_fault.rs`, `gold_uncut_advanced_1_gives_the_reference_unit_ids`): the surface name,
/// its isovalue, the largest measured distance (rounded up to a whole unit) and the largest number of
/// vertices over the limit in one direction. These surfaces keep these limits in place of
/// 1e-3 L. All other surfaces of the case keep 1e-3 L.
const ADVANCED_1_SPEC_020: [(&str, f64, f64, usize); 8] = [
    // Measured first after T025 (the surface was fully on its own cut before): engine to
    // Python 43.4 with 16 over, Python to engine 86.7 with 12 over. Cause: the field of
    // supergroup_0 differs from Python (spec 020). SC-001 on the Python node values passes for
    // this surface, so the mesh code is correct (managing session decision).
    // Measured again after the cell-by-cell fault slip (PR 34), in CI and on Windows: engine
    // to Python 43.66 with 19 over, Python to engine 87.12 with 12 over. The restored
    // supergroup_0 data near the faults move with the new slip path; the Rust/Python
    // difference itself is the same with the old Euler steps (max 62.5 m, user decision).
    ("Bunjinah_Formation", 0.0, 88.0, 19),
    ("Wittenoom_Formation", 1224.0, 38.0, 4),
    (
        "Mount_McRae_Shale_and_Mount_Sylvia_Formation",
        1460.0,
        36.0,
        2,
    ),
    ("Brockman_Iron_Formation", 1684.5, 49.0, 4),
    ("Weeli_Wolli_Formation", 2241.5, 55.0, 5),
    ("Woongarra_Rhyolite", 2483.0, 35.0, 2),
    ("Boolgeeda_Iron_Formation", 2872.0, 79.0, 3),
    ("Turee_Creek_Group", 3038.5, 43.0, 2),
];

/// The largest number of far cells that differ in `ex_advanced_1_map_with_faults` (SC-004).
const ADVANCED_1_FAR_CELLS: usize = 72;

/// SC-002: the engine surfaces against the Python meshes, matched by feature and isovalue,
/// 1e-3 L. The matched pairs of one feature have the same relative order in both lists.
fn sc002(case: &'static str) {
    let fixture = fixture(case);
    let reference = &fixture.reference;
    let limit = 1e-3 * reference.longest_side();
    let face_tolerance = 1e-6 * reference.longest_side();
    let exclusion = Exclusion::new(&fixture);
    let (engine, skipped) = engine_side(&fixture);
    let mut verdict = Verdict::default();
    let engine_list: Vec<(&str, &str, f64)> = engine
        .iter()
        .map(|e| (e.name.as_str(), e.feature.as_str(), e.value))
        .collect();
    println!(
        "MEASURE SC-002 {case}: L={} limit={limit:.3e} engine (name, feature, value)={engine_list:?} skipped={:?}",
        reference.longest_side(),
        skipped
            .iter()
            .map(|s| (&s.feature, &s.unit, s.value))
            .collect::<Vec<_>>()
    );
    let python = python_surfaces(reference);
    let mut used = vec![false; engine.len()];
    let mut order: Vec<(usize, &str)> = Vec::new();
    let mut counted = 0usize;
    for (position, (name, feature, value, mesh)) in python.iter().enumerate() {
        if let Some((.., reason)) = CHANGED_BY_SPEC_020
            .iter()
            .find(|(c, f, v, _)| *c == case && f == feature && same_value(*v, *value))
        {
            println!(
                "MEASURE SC-002 {case} {name} ({feature}, {value}): changed by spec 020: {reason}"
            );
            continue;
        }
        // The isosurfaces of `an_dipping_plane` are compared by position: the values have the
        // rounding of the solve.
        let found = if case == "an_dipping_plane" {
            (position < engine.len()).then_some(position)
        } else {
            (0..engine.len()).find(|&i| {
                !used[i] && engine[i].feature == *feature && same_value(engine[i].value, *value)
            })
        };
        if let Some(i) = found {
            used[i] = true;
        }
        if mesh.0.is_empty() {
            let is_skipped = skipped
                .iter()
                .any(|s| s.feature == *feature && s.value.is_some_and(|v| same_value(v, *value)));
            let none_of_feature = !engine.iter().any(|e| e.feature == *feature);
            verdict.check(
                found.is_none() && (is_skipped || none_of_feature),
                format!(
                    "SC-002 {case} {name} ({feature}, {value}): python has no vertex; engine surface={} skipped={is_skipped} no engine surface of the feature={none_of_feature}",
                    found.is_some()
                ),
            );
            continue;
        }
        let Some(i) = found else {
            verdict.check(
                false,
                format!("SC-002 {case} {name} ({feature}, {value}): no engine surface of this feature and value"),
            );
            continue;
        };
        order.push((i, feature.as_str()));
        let faces = flat_faces(reference, feature, *value);
        let (to_python, to_engine) = both_directions(
            &engine[i].mesh,
            mesh,
            limit,
            &exclusion,
            (feature, *value),
            &faces,
            face_tolerance,
        );
        counted += to_python.counted + to_engine.counted;
        let known = (case == "ex_advanced_1_map_with_faults")
            .then(|| {
                ADVANCED_1_SPEC_020
                    .iter()
                    .find(|(n, v, ..)| n == name && same_value(*v, *value))
            })
            .flatten();
        let ok = match known {
            Some(&(_, _, max, over)) => [to_python, to_engine]
                .iter()
                .all(|s| s.max <= max && s.over <= over),
            None => to_python.over == 0 && to_engine.over == 0,
        };
        if known.is_some() {
            println!(
                "MEASURE SC-002 {case} {name}: known difference of spec 020, limits from ADVANCED_1_SPEC_020"
            );
        }
        verdict.check(
            ok,
            format!(
                "SC-002 {case} {name} ({feature}, {value}) = engine {} (index {i}): flat faces={faces:?}; {}; {}",
                engine[i].name,
                stat_text("engine->python", &to_python),
                stat_text("python->engine", &to_engine)
            ),
        );
    }
    let extras: Vec<&str> = (0..engine.len())
        .filter(|&i| !used[i])
        .map(|i| engine[i].name.as_str())
        .collect();
    println!("MEASURE SC-002 {case}: engine surfaces that Python lacks: {extras:?}");
    // The order is checked inside one feature. The order of the groups (features) is not
    // checked: `verification.md` of spec 020 records it as a possible defect of spec 020.
    let mut features: Vec<&str> = order.iter().map(|&(_, f)| f).collect();
    features.sort_unstable();
    features.dedup();
    for f in features {
        let inside: Vec<usize> = order
            .iter()
            .filter(|&&(_, g)| g == f)
            .map(|&(i, _)| i)
            .collect();
        verdict.check(
            inside.windows(2).all(|w| w[0] < w[1]),
            format!("SC-002 {case} feature {f}: the matched pairs have the Python order (engine indices {inside:?})"),
        );
    }
    let nothing_to_compare = python.iter().all(|(_, feature, value, mesh)| {
        mesh.0.is_empty()
            || CHANGED_BY_SPEC_020
                .iter()
                .any(|(c, f, v, _)| *c == case && f == feature && same_value(*v, *value))
    });
    check_measured(&mut verdict, "SC-002", case, counted, nothing_to_compare);
    let all: Vec<usize> = order.iter().map(|&(i, _)| i).collect();
    println!(
        "MEASURE SC-002 {case}: engine indices of the matched pairs in Python order {all:?} (information only)"
    );
    if case == "an_dipping_plane" {
        verdict.check(
            engine.len() == python.len(),
            format!(
                "SC-002 {case}: {} engine isosurfaces, {} Python",
                engine.len(),
                python.len()
            ),
        );
    }
    verdict.finish();
}

// ---- SC-003 ----

/// SC-003 for `an_flat_layers`: the surface of `unit_i` is at z = 100 i (the data of
/// `tests/model_golden/analytic.py`, `_flat_layers`).
fn sc003_flat_layers() {
    let fixture = fixture("an_flat_layers");
    let limit = 1e-3 * fixture.reference.longest_side();
    let mut verdict = Verdict::default();
    for i in 0..5 {
        let name = format!("unit_{i}");
        let found = fixture.strat.surfaces.iter().find(|s| s.name == name);
        let Some(surface) = found else {
            verdict.check(
                false,
                format!(
                    "SC-003 flat layers {name}: no engine surface (skipped: {:?})",
                    fixture.strat.skipped
                ),
            );
            continue;
        };
        let depth = 100.0 * i as f64;
        let worst = surface
            .vertices
            .iter()
            .map(|v| (v[2] - depth).abs())
            .fold(0.0, f64::max);
        verdict.check(
            worst <= limit && !surface.vertices.is_empty(),
            format!(
                "SC-003 flat layers {name}: z={depth} max |dz|={worst:.3e} limit={limit:.3e} vertices={}",
                surface.vertices.len()
            ),
        );
    }
    verdict.finish();
}

/// SC-003 for `an_fault_throw`: each vertex of the fault surface is on the plane through
/// (500, 500, 250) with the normal (sin 60, 0, cos 60) (`_FAULT_NORMAL`, `_FAULT_CENTRE`).
fn sc003_fault_throw() {
    let fixture = fixture("an_fault_throw");
    let limit = 1e-3 * fixture.reference.longest_side();
    let normal = [60f64.to_radians().sin(), 0.0, 60f64.to_radians().cos()];
    let centre = [500.0, 500.0, 250.0];
    let mut verdict = Verdict::default();
    let surface = fixture
        .faults
        .surfaces
        .iter()
        .find(|s| s.name == "fault")
        .expect("fault surface");
    let worst = surface
        .vertices
        .iter()
        .map(|v| {
            (0..3)
                .map(|a| normal[a] * (v[a] - centre[a]))
                .sum::<f64>()
                .abs()
        })
        .fold(0.0, f64::max);
    verdict.check(
        worst <= limit && !surface.vertices.is_empty(),
        format!(
            "SC-003 fault throw: max distance to the plane={worst:.3e} limit={limit:.3e} vertices={}",
            surface.vertices.len()
        ),
    );
    verdict.finish();
}

// ---- SC-004 ----

/// SC-004: the block model of 100 x 100 x 50 cells against the Python unit ids. All the
/// cells that are farther than 1e-3 L from a surface of the engine must agree, and 99.5 % of
/// all cells.
fn sc004(case: &'static str) {
    let fixture = fixture(case);
    let reference = &fixture.reference;
    let limit = 1e-3 * reference.longest_side();
    let request = BlockModelRequest {
        cells: Some(BLOCK_CELLS),
        ..BlockModelRequest::default()
    };
    let block = fixture.engine.block_model(&request).expect("block model");
    let ids = unit_ids(&block.block_model);
    let python = reference.block_ids();
    assert_eq!(ids.len(), python.len(), "{case}: cell count");
    // The unit boundaries, the cuts and the faults, on a grid of the same size as the cells.
    let nodes = Some(BLOCK_CELLS.map(|n| n + 1));
    let mut all = Vec::new();
    for tops in [false, true] {
        all.push(
            fixture
                .engine
                .stratigraphic_surfaces(None, tops, nodes)
                .expect("stratigraphic surfaces"),
        );
    }
    all.push(
        fixture
            .engine
            .fault_surfaces(None, nodes)
            .expect("fault surfaces"),
    );
    let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
    for surface in all.iter().flat_map(|r| &r.surfaces) {
        let base = vertices.len() as u32;
        vertices.extend_from_slice(&surface.vertices);
        triangles.extend(surface.triangles.iter().map(|t| t.map(|i| i + base)));
    }
    let index = MeshIndex::new(&vertices, &triangles);
    let size: [f64; 3] = std::array::from_fn(|a| {
        (reference.maximum[a] - reference.origin[a]) / BLOCK_CELLS[a] as f64
    });
    let centre = |n: usize| -> [f64; 3] {
        let (i, j, k) = (
            n % BLOCK_CELLS[0],
            (n / BLOCK_CELLS[0]) % BLOCK_CELLS[1],
            n / (BLOCK_CELLS[0] * BLOCK_CELLS[1]),
        );
        let at = [i, j, k];
        std::array::from_fn(|a| reference.origin[a] + (at[a] as f64 + 0.5) * size[a])
    };
    let points: Vec<f64> = (0..ids.len()).flat_map(centre).collect();
    // The reference ids (spec 020 changed them, see `update_fault.rs`,
    // `gold_cut_cases_give_the_reference_unit_ids`): a reference -1 where the value of the
    // youngest group function is above its top boundary is the id of the top unit. A reference
    // id that is not a unit id of the history (groups and basement) is not compared.
    let history = fixture.engine.history();
    let mut expected = python.clone();
    let mut above = 0usize;
    if let Some(youngest) = history.groups.last() {
        let top = fixture
            .engine
            .boundary_values(&youngest.name)
            .expect("boundary values")
            .into_iter()
            .filter(|v| v.is_finite())
            .fold(f64::NEG_INFINITY, f64::max);
        if let (true, Some(top_unit)) = (top.is_finite(), youngest.units.last()) {
            let values = fixture
                .engine
                .evaluate_feature(&youngest.function, &points)
                .expect("values of the youngest group");
            for (id, value) in expected.iter_mut().zip(&values) {
                if *id == -1 && *value > top {
                    *id = top_unit.id;
                    above += 1;
                }
            }
        }
    }
    let known: std::collections::BTreeSet<i64> = history
        .groups
        .iter()
        .flat_map(|g| g.units.iter())
        .chain(history.basement.iter())
        .map(|u| u.id)
        .collect();
    let mut verdict = Verdict::default();
    let (mut compared, mut unknown, mut different) = (0usize, 0usize, 0usize);
    let (mut far_cells, mut far_different) = (0usize, 0usize);
    let mut worst_far = 0.0f64;
    let mut nearest_of_far = f64::INFINITY;
    for n in 0..ids.len() {
        if !known.contains(&expected[n]) {
            unknown += 1;
            continue;
        }
        compared += 1;
        let differs = ids[n] != expected[n];
        different += usize::from(differs);
        if index.distance(centre(n), limit) <= limit {
            continue;
        }
        far_cells += 1;
        if differs {
            far_different += 1;
            let d = index.distance(centre(n), f64::INFINITY);
            worst_far = worst_far.max(d);
            nearest_of_far = nearest_of_far.min(d);
        }
    }
    println!(
        "MEASURE SC-004 {case}: limit={limit:.3e} cells={} compared={compared} not compared (no unit in the history)={unknown} reference -1 above the top mapped={above} different={different} agreement of all compared cells={:.4} % (information only) far compared cells={far_cells} far different={far_different} engine ids={:?} python ids={:?} known ids={known:?}",
        ids.len(),
        100.0 * (compared - different) as f64 / compared.max(1) as f64,
        distinct(&ids),
        distinct(&python)
    );
    if compared == 0 {
        // Only a reference with no unit at all (all ids -1) has no cell to compare.
        let only_outside = distinct(&python) == [-1];
        verdict.check(
            only_outside,
            format!(
                "SC-004 {case}: no compared cell; python ids={:?} (allowed only if they are [-1])",
                distinct(&python)
            ),
        );
        verdict.finish();
        return;
    }
    let allowed = if case == "ex_advanced_1_map_with_faults" {
        println!(
            "MEASURE SC-004 {case}: known difference of spec 020, at most {ADVANCED_1_FAR_CELLS} far cells differ"
        );
        ADVANCED_1_FAR_CELLS
    } else {
        0
    };
    verdict.check(
        far_different <= allowed,
        format!(
            "SC-004 {case}: compared cells farther than 1e-3 L from a surface that differ={far_different} (allowed {allowed}; smallest distance {nearest_of_far:.3e}, largest {worst_far:.3e})"
        ),
    );
    if far_cells == 0 {
        println!("MEASURE SC-004 {case}: no far compared cell");
    } else {
        let agree = 100.0 * (far_cells - far_different) as f64 / far_cells as f64;
        verdict.check(
            agree >= 99.5,
            format!(
                "SC-004 {case}: agreement of the far compared cells={agree:.4} % (limit 99.5 %)"
            ),
        );
    }
    verdict.finish();
}

/// The unit ids of a block model.
fn unit_ids(block: &BlockModel) -> Vec<i64> {
    let array = block
        .data
        .iter()
        .find(|a| a.name == UNIT_ID)
        .expect("unit_id array");
    match &array.values {
        Values::Integer(v) => v.clone(),
        other => panic!("unit_id is not integer: {other:?}"),
    }
}

fn distinct(ids: &[i64]) -> Vec<i64> {
    let mut v = ids.to_vec();
    v.sort_unstable();
    v.dedup();
    v
}

// ---- SC-013 ----

/// One function that clips a surface: a fault (coordinate 0) or a region (margin).
#[derive(Clone, Copy)]
enum Clipper<'a> {
    Fault(usize),
    Region(&'a Region),
}

/// The corner values of one clipper in one cell.
struct CellFn {
    /// The index in the list of clippers.
    j: usize,
    values: [f64; 8],
    /// More than epsilon above and below zero among the corners.
    crossed: bool,
}

/// What SC-013 measures on one surface.
#[derive(Default, Debug)]
struct Clip {
    triangles: usize,
    crossing_triangles: usize,
    kept_violations: usize,
    kept_min: f64,
    clip_vertices: usize,
    clip_over: usize,
    clip_max: f64,
    mask_boundary_vertices: usize,
    boundary_edges: usize,
    support_edges: usize,
}

struct ClipMeasure<'a> {
    engine: &'a Model,
    lattice: Lattice,
    clippers: Vec<Clipper<'a>>,
    epsilon: f64,
    tolerance: f64,
    cache: HashMap<([usize; 3], usize, Vec<u8>), [f64; 8]>,
}

impl<'a> ClipMeasure<'a> {
    fn value(&self, clipper: Clipper, p: [f64; 3], sides: &[Side]) -> f64 {
        let chain = &self.engine.snapshot().chain;
        let none = vec![false; chain.faults.len()];
        match clipper {
            Clipper::Fault(k) => {
                let free = vec![Side::Free; chain.faults.len()];
                chain.frame_value(k, 0, p, &free, &none)
            }
            Clipper::Region(r) => r.margin(chain, p, sides, &none),
        }
    }

    /// The corner values of clipper `j` in the cell `base`, with the forced `sides`.
    fn corners(&mut self, base: [usize; 3], j: usize, sides: &[Side]) -> [f64; 8] {
        let code: Vec<u8> = sides
            .iter()
            .map(|s| match s {
                Side::Free => 0,
                Side::Absent => 1,
                Side::Hanging => 2,
                Side::Foot => 3,
            })
            .collect();
        let key = (base, j, code);
        if let Some(values) = self.cache.get(&key) {
            return *values;
        }
        let clipper = self.clippers[j];
        let values =
            std::array::from_fn(|c| self.value(clipper, self.lattice.corner(base, c), sides));
        self.cache.insert(key, values);
        values
    }

    /// The values of the clippers in the cell of the triangle with the centroid `centroid`.
    /// The sides of the faults that cross the cell follow the sign at the centroid, as the
    /// block of the triangle.
    fn cell_functions(&mut self, base: [usize; 3], centroid: [f64; 3]) -> Vec<CellFn> {
        let chain_len = self.engine.snapshot().chain.faults.len();
        let free = vec![Side::Free; chain_len];
        let mut out = Vec::new();
        let mut sides = free.clone();
        let t = self.lattice.local(base, centroid);
        for j in 0..self.clippers.len() {
            if let Clipper::Fault(k) = self.clippers[j] {
                let values = self.corners(base, j, &free);
                let crossed = self.crosses(&values);
                if crossed {
                    sides[k] = if Lattice::value(&values, t) > 0.0 {
                        Side::Hanging
                    } else {
                        Side::Foot
                    };
                }
                out.push(CellFn { j, values, crossed });
            }
        }
        for j in 0..self.clippers.len() {
            if matches!(self.clippers[j], Clipper::Region(_)) {
                // A region is crossed at free sides (the rule of the crossed cells).
                let at_free = self.corners(base, j, &free);
                let crossed = self.crosses_sign(&at_free);
                let values = self.corners(base, j, &sides);
                out.push(CellFn { j, values, crossed });
            }
        }
        out
    }

    fn crosses(&self, v: &[f64; 8]) -> bool {
        v.iter().all(|x| x.is_finite())
            && v.iter().any(|&x| x > self.epsilon)
            && v.iter().any(|&x| x < -self.epsilon)
    }

    fn crosses_sign(&self, v: &[f64; 8]) -> bool {
        v.iter().all(|x| x.is_finite()) && v.iter().any(|&x| x > 0.0) && v.iter().any(|&x| x < 0.0)
    }

    /// The signed distance estimate of the trilinear function at the local point `t`.
    fn distance(&self, values: &[f64; 8], t: [f64; 3]) -> f64 {
        let g = Lattice::value(values, t);
        let n = self.lattice.gradient(values, t);
        let norm = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if norm > 0.0 {
            g / norm
        } else {
            g.signum() * f64::INFINITY
        }
    }

    /// Measure one surface.
    fn measure(&mut self, surface: &Surface, origin: [f64; 3], maximum: [f64; 3]) -> Clip {
        let mut clip = Clip {
            kept_min: f64::INFINITY,
            ..Clip::default()
        };
        let centroid = |t: &[u32; 3]| -> [f64; 3] {
            std::array::from_fn(|a| {
                t.iter()
                    .map(|&i| surface.vertices[i as usize][a])
                    .sum::<f64>()
                    / 3.0
            })
        };
        for triangle in &surface.triangles {
            clip.triangles += 1;
            let c = centroid(triangle);
            let base = self.lattice.cell_of(c);
            let tc = self.lattice.local(base, c);
            let verts = triangle.map(|i| surface.vertices[i as usize]);
            let ts = verts.map(|v| self.lattice.local(base, v));
            for f in self.cell_functions(base, c) {
                let kind = self.clippers[f.j];
                let at_vertices = ts.map(|t| Lattice::value(&f.values, t));
                match kind {
                    Clipper::Fault(_) => {
                        let above = at_vertices.iter().any(|&g| g > self.epsilon);
                        let below = at_vertices.iter().any(|&g| g < -self.epsilon);
                        if above && below {
                            clip.crossing_triangles += 1;
                        }
                        let sign = Lattice::value(&f.values, tc).signum();
                        if Lattice::value(&f.values, tc) != 0.0 {
                            for t in ts {
                                let d = sign * self.distance(&f.values, t);
                                clip.kept_min = clip.kept_min.min(d);
                                if d < -self.tolerance {
                                    clip.kept_violations += 1;
                                }
                            }
                        }
                    }
                    Clipper::Region(_) => {
                        for t in ts {
                            let d = self.distance(&f.values, t);
                            clip.kept_min = clip.kept_min.min(d);
                            if d < -self.tolerance {
                                clip.kept_violations += 1;
                            }
                        }
                    }
                }
            }
        }
        // The boundary edges of the welded mesh.
        let ids = weld(&surface.vertices, self.tolerance);
        let mut edges: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
        for (n, t) in surface.triangles.iter().enumerate() {
            for e in 0..3 {
                let (a, b) = (ids[t[e] as usize], ids[t[(e + 1) % 3] as usize]);
                if a == b {
                    continue;
                }
                let entry = edges.entry((a.min(b), a.max(b))).or_insert((0, n));
                entry.0 += 1;
            }
        }
        let tol = self.tolerance;
        let on_face = |points: &[[f64; 3]]| -> bool {
            (0..3).any(|a| {
                points.iter().all(|p| (p[a] - origin[a]).abs() <= tol)
                    || points.iter().all(|p| (p[a] - maximum[a]).abs() <= tol)
            })
        };
        let mut boundary_vertices: HashMap<usize, usize> = HashMap::new();
        for (&(a, b), &(count, n)) in &edges {
            if count != 1 || on_face(&[surface.vertices[a], surface.vertices[b]]) {
                continue;
            }
            clip.boundary_edges += 1;
            boundary_vertices.entry(a).or_insert(n);
            boundary_vertices.entry(b).or_insert(n);
            // An edge in a cell that has a fault corner with no value is past the support.
            let triangle = surface.triangles[n];
            let c = centroid(&triangle);
            let base = self.lattice.cell_of(c);
            let past = (0..self.clippers.len()).any(|j| {
                matches!(self.clippers[j], Clipper::Fault(_))
                    && self
                        .corners(
                            base,
                            j,
                            &vec![Side::Free; self.engine.snapshot().chain.faults.len()],
                        )
                        .iter()
                        .any(|x| !x.is_finite())
            });
            if past {
                clip.support_edges += 1;
            }
        }
        for (&v, &n) in &boundary_vertices {
            let triangle = surface.triangles[n];
            let c = centroid(&triangle);
            let base = self.lattice.cell_of(c);
            let t = self.lattice.local(base, surface.vertices[v]);
            let nearest = self
                .cell_functions(base, c)
                .into_iter()
                .filter(|f| f.crossed)
                .map(|f| self.distance(&f.values, t).abs())
                .fold(f64::INFINITY, f64::min);
            if nearest.is_finite() {
                clip.clip_vertices += 1;
                clip.clip_max = clip.clip_max.max(nearest);
                if nearest > self.tolerance {
                    clip.clip_over += 1;
                }
            } else {
                clip.mask_boundary_vertices += 1;
            }
        }
        clip
    }
}

/// The chain index of each fault, by name. The check compares `evaluate_fault_frame` with the
/// chain at the nodes of the lattice.
fn fault_indices(fixture: &Fixture, lattice: &Lattice) -> HashMap<String, usize> {
    let names: Vec<String> = fixture
        .engine
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .filter_map(|f| match f {
            loop_model_core::recipe::Feature::Fault(e) => Some(e.name.clone()),
            _ => None,
        })
        .collect();
    let chain = &fixture.engine.snapshot().chain;
    let free = vec![Side::Free; chain.faults.len()];
    let none = vec![false; chain.faults.len()];
    let mut out = HashMap::new();
    for (k, name) in names.iter().enumerate() {
        let points: Vec<[f64; 3]> = (0..5)
            .map(|n| lattice.corner([n * 3 % 5 + 1, n + 2, 2], 0))
            .collect();
        let flat: Vec<f64> = points.iter().flatten().copied().collect();
        let direct = fixture
            .engine
            .evaluate_fault_frame(name, 0, &flat)
            .expect("fault frame");
        for (p, d) in points.iter().zip(direct) {
            let c = chain.frame_value(k, 0, *p, &free, &none);
            assert!(
                (d.is_nan() && c.is_nan()) || (d - c).abs() <= 1e-9 * (1.0 + d.abs()),
                "{name}: the chain index {k} is not the index of this fault"
            );
        }
        out.insert(name.clone(), k);
    }
    out
}

/// SC-013 on one case.
fn sc013(case: &'static str, extra_isosurfaces: bool) {
    let fixture = fixture(case);
    let reference = &fixture.reference;
    let tolerance = 1e-6 * reference.longest_side();
    let lattice = Lattice {
        origin: reference.origin,
        step: reference.steps(),
        nodes: reference.nsteps,
    };
    let faults = fault_indices(&fixture, &lattice);
    let snapshot = fixture.engine.snapshot();
    let epsilon = snapshot.chain.block.side_epsilon;
    let mut surfaces: Vec<Surface> = fixture.surfaces().into_iter().cloned().collect();
    if extra_isosurfaces {
        let result = fixture
            .engine
            .isosurfaces(
                "strati",
                &Isovalues::Values(vec![150.0, 250.0, 350.0]),
                None,
            )
            .expect("isosurfaces of strati");
        surfaces.extend(result.surfaces);
    }
    let mut verdict = Verdict::default();
    println!(
        "MEASURE SC-013 {case}: L={} tolerance={tolerance:.3e} side epsilon={epsilon:.3e} surfaces={}",
        reference.longest_side(),
        surfaces.len()
    );
    let mut measured = 0usize;
    for surface in &surfaces {
        let feature = surface
            .data
            .iter()
            .find(|a| a.name == FEATURE)
            .and_then(|a| match &a.values {
                Values::Text(t) => t.first().cloned(),
                _ => None,
            })
            .expect("feature name");
        let mut clippers: Vec<Clipper> = Vec::new();
        if let Some(&k) = faults.get(&feature) {
            let fault = &snapshot.chain.faults[k];
            clippers.extend(fault.cutters.iter().map(|&c| Clipper::Fault(c)));
            clippers.extend(fault.regions[0].iter().map(Clipper::Region));
        } else if let Some(f) = snapshot
            .features
            .iter()
            .flatten()
            .find(|f| f.name == feature)
        {
            clippers.extend(f.order.iter().map(|&c| Clipper::Fault(c)));
            // The surface is not cut by the region that it defines: the own cut at its value.
            let extents = fixture.engine.extents(&feature).expect("extents");
            let value = surface_value(surface);
            for (region, extent) in f.regions.iter().zip(&extents) {
                let own = extent.source == feature && same_value(extent.value, value);
                if !(own && matches!(region, Region::Unconformity { .. })) {
                    clippers.push(Clipper::Region(region));
                }
            }
        } else {
            panic!("{case}: no feature {feature} for surface {}", surface.name);
        }
        if clippers.is_empty() {
            println!(
                "MEASURE SC-013 {case} {}: no fault and no cut",
                surface.name
            );
            continue;
        }
        measured += 1;
        let mut measure = ClipMeasure {
            engine: &fixture.engine,
            lattice,
            clippers,
            epsilon,
            tolerance,
            cache: HashMap::new(),
        };
        let clip = measure.measure(surface, reference.origin, reference.maximum);
        let name = &surface.name;
        verdict.check(
            clip.crossing_triangles == 0,
            format!(
                "SC-013 {case} {name}: triangles={} crossing a fault={}",
                clip.triangles, clip.crossing_triangles
            ),
        );
        verdict.check(
            clip.kept_violations == 0,
            format!(
                "SC-013 {case} {name}: kept side: smallest signed distance={:.3e} (limit -{tolerance:.1e}), violations={}",
                clip.kept_min, clip.kept_violations
            ),
        );
        verdict.check(
            clip.clip_over == 0,
            format!(
                "SC-013 {case} {name}: clip vertices={} farthest from the zero set={:.3e} over={} (boundary edges not on the box faces={}, boundary vertices in no crossed cell={})",
                clip.clip_vertices,
                clip.clip_max,
                clip.clip_over,
                clip.boundary_edges,
                clip.mask_boundary_vertices
            ),
        );
        if case == "an_fault_tip" && !faults.contains_key(&feature) {
            verdict.check(
                clip.support_edges == 0,
                format!(
                    "SC-013 {case} {name}: boundary edges past the support edge not on the box faces={}",
                    clip.support_edges
                ),
            );
        }
    }
    verdict.check(
        measured > 0,
        format!("SC-013 {case}: surfaces measured={measured} (at least 1)"),
    );
    verdict.finish();
}

// ---- SC-005 ----

/// The bits of all floats of a data array.
#[cfg(feature = "parallel")]
fn array_bits(array: &DataArray) -> (String, Association, usize, Vec<u64>, Option<String>) {
    let bits = match &array.values {
        Values::Float(v) => v.iter().map(|x| x.to_bits()).collect(),
        Values::Integer(v) => v.iter().map(|&x| x as u64).collect(),
        Values::Text(v) => v.iter().flat_map(|s| s.bytes().map(u64::from)).collect(),
    };
    (
        array.name.clone(),
        array.association,
        array.components,
        bits,
        array.value_map.as_ref().map(|m| format!("{m:?}")),
    )
}

/// The bits of a surface: name, vertices, triangles and arrays.
#[cfg(feature = "parallel")]
fn surface_bits(
    s: &Surface,
) -> (
    String,
    Vec<u64>,
    Vec<[u32; 3]>,
    Vec<impl PartialEq + std::fmt::Debug>,
) {
    (
        s.name.clone(),
        s.vertices.iter().flatten().map(|x| x.to_bits()).collect(),
        s.triangles.clone(),
        s.data.iter().map(array_bits).collect(),
    )
}

/// The bits of a block model.
#[cfg(feature = "parallel")]
fn block_bits(
    b: &BlockModel,
) -> (
    Vec<u64>,
    Vec<u64>,
    [u64; 3],
    String,
    Vec<impl PartialEq + std::fmt::Debug>,
) {
    (
        b.origin.iter().map(|x| x.to_bits()).collect(),
        b.cell_sizes.iter().map(|x| x.to_bits()).collect(),
        b.cells,
        format!("{:?} {}", b.frame, b.name),
        b.data.iter().map(array_bits).collect(),
    )
}

/// SC-005: the same requests with 1 thread and with 8 threads give the same bits.
#[cfg(feature = "parallel")]
fn sc005(case: &'static str) {
    let mut engine = golden(case);
    let request = BlockModelRequest {
        cells: Some(BLOCK_CELLS),
        ..BlockModelRequest::default()
    };
    let mut run = |threads: usize| {
        engine.set_threads(threads);
        let strat = engine
            .stratigraphic_surfaces(None, false, None)
            .expect("stratigraphic surfaces");
        let faults = engine.fault_surfaces(None, None).expect("fault surfaces");
        let block = engine.block_model(&request).expect("block model");
        (strat, faults, block)
    };
    let (strat_1, faults_1, block_1) = run(1);
    let (strat_8, faults_8, block_8) = run(8);
    let mut verdict = Verdict::default();
    for (label, one, eight) in [
        ("stratigraphic", &strat_1, &strat_8),
        ("fault", &faults_1, &faults_8),
    ] {
        verdict.check(
            one.surfaces.len() == eight.surfaces.len()
                && one.skipped == eight.skipped
                && one.stale == eight.stale,
            format!(
                "SC-005 {case} {label}: surfaces {} and {}, skipped and stale equal",
                one.surfaces.len(),
                eight.surfaces.len()
            ),
        );
        for (a, b) in one.surfaces.iter().zip(&eight.surfaces) {
            verdict.check(
                surface_bits(a) == surface_bits(b),
                format!(
                    "SC-005 {case} {label} {}: bit for bit equal, {} vertices",
                    a.name,
                    a.vertices.len()
                ),
            );
        }
    }
    verdict.check(
        block_bits(&block_1.block_model) == block_bits(&block_8.block_model)
            && block_1.skipped == block_8.skipped
            && block_1.stale == block_8.stale,
        format!("SC-005 {case} block model: bit for bit equal"),
    );
    verdict.finish();
}

// ---- the tests ----

macro_rules! per_case {
    ($($name:ident: $case:literal),* $(,)?) => {
        mod sc001 {
            $( #[test] fn $name() { super::sc001($case); } )*
        }
        mod sc002 {
            $( #[test] fn $name() { super::sc002($case); } )*
        }
        mod sc004 {
            $( #[test] fn $name() { super::sc004($case); } )*
        }
    };
}

per_case! {
    an_flat_layers: "an_flat_layers",
    an_dipping_plane: "an_dipping_plane",
    an_erosional_unconformity: "an_erosional_unconformity",
    ex_basic_4_multiple_groups: "ex_basic_4_multiple_groups",
    ex_basic_5_using_stratigraphic_column: "ex_basic_5_using_stratigraphic_column",
    an_fault_throw: "an_fault_throw",
    an_fault_tip: "an_fault_tip",
    ex_basic_6_unconformities_and_faults: "ex_basic_6_unconformities_and_faults",
    ex_basic_7_fault_parameters_a: "ex_basic_7_fault_parameters_a",
    ex_basic_7_fault_parameters_b: "ex_basic_7_fault_parameters_b",
    ex_basic_7_fault_parameters_c: "ex_basic_7_fault_parameters_c",
    ex_basic_7_fault_parameters_d: "ex_basic_7_fault_parameters_d",
    ex_advanced_1_map_with_faults: "ex_advanced_1_map_with_faults",
    ex_fault_1_fault_only: "ex_fault_1_fault_only",
    ex_fault_2_fault_network: "ex_fault_2_fault_network",
    an_fault_splay: "an_fault_splay",
}

#[test]
fn the_case_list_is_complete() {
    for case in CASES {
        assert!(case_dir(case).join("surfaces.npz").exists(), "{case}");
    }
}

#[test]
fn sc003_an_flat_layers() {
    sc003_flat_layers();
}

#[test]
fn sc003_an_fault_throw() {
    sc003_fault_throw();
}

#[test]
fn sc013_an_fault_throw() {
    sc013("an_fault_throw", true);
}

#[test]
fn sc013_an_fault_tip() {
    sc013("an_fault_tip", true);
}

#[test]
fn sc013_ex_basic_6_unconformities_and_faults() {
    sc013("ex_basic_6_unconformities_and_faults", false);
}

#[test]
fn sc013_an_erosional_unconformity() {
    sc013("an_erosional_unconformity", false);
}

#[cfg(feature = "parallel")]
#[test]
fn sc005_an_fault_throw() {
    sc005("an_fault_throw");
}

#[cfg(feature = "parallel")]
#[test]
fn sc005_ex_basic_6_unconformities_and_faults() {
    sc005("ex_basic_6_unconformities_and_faults");
}

#[cfg(feature = "parallel")]
#[test]
fn sc005_an_erosional_unconformity() {
    sc005("an_erosional_unconformity");
}
