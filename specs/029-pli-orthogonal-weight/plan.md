# Implementation plan: One measure weight for the PLI and P2 mesh terms

**Feature**: `029-pli-orthogonal-weight` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

Specs 013 to 023 are built on the branch `feat/023-native-abutting-fault`. This
plan is made against that code (read only, worktree `LoopStructural-rs-023`). The
build branch is `feat/029-pli-orthogonal-weight`, made from
`feat/023-native-abutting-fault` after spec 023 is built.

The spec has no open `[NEEDS CLARIFICATION]` item. The decisions of the spec
(Clarifications, 2026-12-15 and 2026-12-16) are not open points here:

- Factor `measure / reference measure` for each element or face term of PLI and
  P2. Reference volume = support box volume / element count. Reference area =
  mean area of the faces of the mesh (build answer B, 2026-12-16; was reference
  volume^(2/3)). An orthogonal row uses the volume of the element that
  holds its point.
- The factor multiplies the PLI regularisation scale. The P2 `wtfunc` branch
  loses its own `element_size` factor.
- Point data rows keep `w` (FR-002). A measure of 0 is an error (FR-009).
- No opt-out in Python. Minor change. `ROADMAP.md` and release note (FR-006).
- Each engine keeps its own default stop rule. `scaled_stop` is removed when
  SC-002 passes (FR-010).
- The SC-003 tolerance can be wider for PLI and P2 only with a recorded value and
  reason.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | What is the "support box" of a mesh? Python unstructured supports pad their box by 10 % (`_3d_unstructured_tetra.py:73-76`). The `origin` of the Python P2 support is stale (spec 021 OP1 answer). A Rust `TetraSupport` has no grid box; it has only the oriented box of its lookup (`Lookup::obb`). A TetGen mesh has no box. | The axis-aligned box of the mesh nodes in the local frame of the support (`min` and `max` of each axis over all nodes, edge nodes included). Both engines compute it from the nodes. Do not use the Python `origin`/`maximum`, the padded box or the oriented box. For a split grid this is the grid box. For a mesh that does not fill its box (a TetGen mesh), the mean volume factor is less than 1. This is accepted (spec FR-001 says "a uniform mesh that fills the box"). | T for S2 and S3 (the default applies) |
| OP2 | Where is the reference measure computed and kept? | Rust: `MeshView` computes the reference volume, the volume factor of each element and the area factor of each face one time, in `MeshView::new`, and again for the faces in `MeshView::set_overrides`. Python: the functions of the new module `_measure.py` compute the factors at each call from `support` (no cache; a cache needs a reset rule for a changed mesh, and the cost is one pass over the nodes). | none |
| OP3 | Python tangent data (`add_tangent_constraints`, `_discrete_interpolator.py:805-819`) calls `add_gradient_orthogonal_constraints`. The Rust engine uses `Observation::Tangent` for tangent data and for the frame orthogonality rows (spec 021 OP3). Today, P1 tangent data rows get `w * element size`. FR-002 lists value, normal, gradient, interface and inequality rows as point data, but not tangent rows. | Answered 2026-12-16 (see Answers): tangent data rows keep the plain weight `w` (FR-002). Only the orthogonal rows of a frame (fault or fold builder) get the volume factor. D2 adds the keyword `element_weighted` in Python; D4 adds the field `element_weighted` to `Observation::Tangent` in Rust. | none |
| OP4 | Which other Rust mesh rows use the same row functions? `SupportConstraint::GradientOrthogonal` (fold support constraint) has no volume factor today for P1 or P2 (`mesh_method/support.rs`, `gradient_rows`). `SupportConstraint::DirectionalRegularisation` uses `edge_jumps_p1`/`edge_jumps_p2`. Python P1 `_add_directional_regularisation` calls `minimise_edge_jumps`. | `GradientOrthogonal` rows get the volume factor (they are orthogonal rows, FR-001, FR-004). Directional regularisation rows get the area factor (they are face jump rows; the factor is in the shared jump functions, as in Python). `GradientNorm` and `FixedValues` rows do not change (not in FR-001). | none |
| OP5 | Which golden files change (FR-007, FR-008)? | S4 first runs each suite below and lists each changed file or failed case with the old and the new value in `verification.md`. Then it regenerates only the listed files. Candidates: `packages/loop_interpolation_core/fixtures/mesh/*.json` (all 8), `packages/loop_model_core/tests/data/mesh_faults/*.npz` (all 8; the `.json` instruction files keep `w` and do not change), the PLI and P2 cases of `packages/loop_interpolation/tests/golden/golden_files/`, the data of `packages/loop_model_core/tests/golden_pli.rs`, and the `tests/model_golden/cases/` with PLI or P2 in `recipe.yaml` (`ex_fold_1_folded_foliation`, `ex_fold_1_foliation`, `ex_fold_3_p2_fold`). Also each golden, fixture or test with P1 tangent data in Python or Rust (OP3 answer: those rows lose the factor `element_size`): the tangent cases of `fixtures/mesh/*.json` (`_observations` has tangent data), `packages/loop_interpolation/tests/test_gradient_and_weight_columns.py`, `test_native_interpolator.py`, and each PLI golden case whose data has tangent rows. S4 marks these "tangent data change" in the list. | S4 tasks (the default applies) |
| OP6 | What iteration limit does a Rust fault mesh job use after `scaled_stop` goes? The `scaled_stop` block of `model/build.rs` (about lines 466-488) also sets `rtol = 1e-8`, `atol = tol` and, for P1, `max_iter = 10 * nodes`. The Rust default `max_iter` is 5000 (`loop_interpolation_core/src/settings.rs:36`). | Remove `scaled_stop`, `rtol` and `atol` from the block. Keep `max_iter = 10 * nodes` for P1 fault members (it is the SC-002 limit). P2 keeps its present limit. The settings of the job can replace the limit, as today. | S5 |
| OP7 | How does the fixture script get the iteration count and the convergence of a Python solve (FR-007)? | `make_mesh_fault_fixtures.py` wraps the solve function of `loop_interpolation/_solver_strategy.py` (the task reads lines 64-75 and 306-313 first) and records `converged` and `iterations` for each coordinate. The script raises an error if a coordinate does not converge or uses more than `10 * nodes` iterations. It writes `iterations::<fault>::<c>` and `nodes::<fault>` into each `.npz`. | S4 |
| OP8 | Python `P1Interpolator` also works on 2D supports (`_2d_base_unstructured.py` has `element_size` = area and `shared_element_size` = edge length). | Use the same rule with the dimension `d` of the support: reference measure = box measure / element count; face reference = reference measure^((d-1)/d). One code path. No 2D golden is planned to change; S4 lists any that does. | none |
| OP9 | What is "the release note" (FR-006)? The changelogs are made by release-please from the commits (`.release-please-config.json`). | Do not edit a `CHANGELOG.md` by hand. The commit of the Python change uses the type `feat(loop_interpolation)` (minor) with a body that states: "PLI and P2 results change: element and face terms have the weight w * measure / reference measure". The Rust commits use the scopes `loop_interpolation_core` and `loop_model_core`. | none |
| OP10 | What is "a measure of 0" (FR-009)? Rust `TetraSupport::new` already refuses an element with `|det| <= 1e-14 * l^3` (`MeshError::EmptyElement`). A face of area 0 is possible in Rust only through caller faces (`MeshOverrides::faces`). | A measure that is `<= 0` or not finite is an error. Rust elements: the present mesh check stays and is the error. Rust faces: `MeshView::set_overrides` gives the error. Python: the `_measure.py` functions raise `ValueError`. No relative threshold is added. | none |
| OP11 | Other Python rows that read the element size: the constant-norm polish (`_constant_norm.py:86-90`, `_discrete_interpolator.py:1019-1024`) and the fold rows of `DiscreteFoldInterpolator`. | No change. They are not PLI or P2 element or face terms of FR-001. Record this as a limit. | none |

## Answers

<!-- The maintainer writes the answers to OP1 to OP11 here. -->

- OP3 (maintainer, 2026-12-16): tangent data rows keep the plain weight `w`, as
  FR-002 says. They do not get the measure factor. Only the gradient orthogonal rows
  of the frame and fold builder path get it. This changes today's Python P1 tangent
  data results: they had the weight `w * element_size`; now they have `w`. D2, D4, D5
  and the OP5 list follow this answer.
- OP1, OP2, OP4 to OP11 (maintainer, 2026-12-16): the defaults apply.
- Build answers (managing session, 2026-12-16, after T009): (a) T012 may regenerate the 18
  pre-spec PLI and P2 pairs of `packages/loop_interpolation/tests/golden/golden_files/`; record
  old and new differences in `verification.md`. (b) Do not regenerate
  `tests/model_golden/cases/ex_fold_1_foliation` and do not retune yet: a diagnosis of the row
  weights of each row kind comes first (also for `ex_fold_1_folded_foliation`). (c)
  `test_p2_normal_weight_has_effect`: lower the limit to 5e-5, with the reason in the test and in
  `verification.md` (npw effect 7.98e-5 with the measure weight; the test checks only that npw
  has an effect). (d) `ex_fault_1_fault_only__fault__PLI.json` may change (orthogonal rows to
  coordinate 1 are no longer dropped).
- Fold decision (user, through the managing session, 2026-12-16): option B. The reference
  area is the mean area of all faces of the mesh, so the mean area factor is 1 (the
  reference volume does not change). Reason: the area refvol^(2/3) gave a mean factor of 1.9
  on split grids, and `ex_fold_1_foliation` failed (diagnosis in `verification.md`). T019
  changes the rule; T020 makes the references of T009 to T012 again. Acceptance:
  `ex_fold_1_foliation` passes its spec 008 limits with no regeneration.
- Fold decision C (user, through the managing session, 2026-12-16): keep decision B and regenerate the goldens `ex_fold_1_foliation` and `ex_fold_1_folded_foliation`. Reason: s0 has 20 normals and no value data, so the scale and offset of the field come from the regularisation only. A uniform change of -24% of the edge jump weight moves the surfaces by about 50, while the orientation misfit stays within its limit (0.8147 <= 0.863). The distance check measures the scale of the field, not its geometry. T020 carries this.
- T014 decisions (user, through the managing session, 2026-12-17): (1) `s5_the_displacement_of_a_mesh_fault_is_the_python_displacement`: `an_fault_tip` only gets the limit `|native - python| <= 1e-2 * max|python displacement|` over the case, PLI and P2 ("throw within 1%" applied to the throw; a per-point relative limit failed near the tip, where the displacement goes to 0: 4.5% PLI, 2.4% P2 at |python| 2.4; reason: the 2 stop rules, as SC-003; max diff 0.294 PLI, 0.288 P2 against 0.987); the other cases keep 0.1. (2) `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace` P2 stays `[!]`: known P2 gap, the measure weight gives dot 0.1134 against 0.05, `scaled_stop` has no effect; no P2 default weight change, no new task. (3) The coordinate-1 limit of `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list` is the absolute 1e-3 in frame units. (4) The run time of `update_mesh_fault` (about 1 h 50 min, the 3 P2 frame cases now converge) is accepted.
- P2 parked (user, 2026-12-17): P2 mesh fault solves take 20 to 40 min each, so P2 is parked and a later spec studies its speed. The 4 `s4_frame_*_p2` tests, the P2 parts of `s5_the_ids_...`, `s5_the_displacement_...` and `s5_a_mesh_fault_with_trace_anisotropy_1_...` (update_mesh_fault.rs) and the P2 part of `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault` (update_fault.rs, new failure in T015: jump 99.98 against throw 100, limit 1e-2) are `#[ignore]` with that reason. No production code changes. T018 may run before T017; T017 runs on the user's other machine after a push of the branch.
- Fold rows (managing session, 2026-12-17, end review): the Rust `SupportConstraint::GradientOrthogonal` rows (fold orientation and fold axis) carry no measure factor, as the Python fold rows (OP11). This replaces the OP4 answer for these rows. Fold rows carry no measure factor in either engine; spec 025 (fold frames) decides if they should.

## Summary

Stage S1 records the baseline. Stage S2 adds the measure factor in Python
(`_measure.py`, P1 and P2 interpolators). Stage S3 adds the same factor in the Rust
mesh method (`MeshView`, regularisation, observation and support rows) and a
row-weight comparison with Python (SC-005). Stage S4 lists and regenerates the
changed references, with a convergence check of each Python reference solve. Stage
S5 removes `scaled_stop` and runs the fault checks of specs 021 to 023 (SC-001 to
SC-004). Stage S6 measures the build time (SC-006). Stage S7 updates `ROADMAP.md`
and writes `verification.md`.

New numerical code: the reference volume, the volume factor of each element and
the area factor of each face. All rows, solvers and meshes exist.

## Facts confirmed in the code

Rust paths are under `packages/loop_interpolation_core/src/` unless the path has
a package name. Python paths are under `packages/loop_interpolation/src/loop_interpolation/`.

- Python P1 orthogonal rows: `_p1interpolator.py:279-280`,
  `wt = w[inside] * self.support.element_size[elements[inside]]`. The rows are made
  unit length before the weight (`_discrete_interpolator.py:438-443`).
- Python P1 edge jump rows (`_p1interpolator.py:107-159`): weight `w`; with
  `use_regularisation_weight_scale` the weight is `edge_scale * w`. The face size
  normalisation is a comment (lines 135-137). `_add_directional_regularisation`
  (line 164) calls `minimise_edge_jumps`.
- The face normal of both engines is the cross product of 2 face edges, not a unit
  vector (`_3d_structured_tetra.py:192-199`, `loop_common_core/src/mesh/tetra.rs:346`).
  Both engines make each row unit length, so the row has no hidden area factor.
  `shared_element_size` is `0.5 * |cross|` (the face area).
- Python P2 (`_p2interpolator.py`): orthogonal rows (lines 120-160) have weight `w`.
  Second-derivative rows (lines 189-230): `wt = w` (`# * element_size` in a comment,
  line 214); the `wtfunc` branch is `wtfunc(...) * element_size` (lines 216-219).
  Face jump rows (lines 232-280): `w * weight[:, i]`; a `wtfunc` replaces this with
  `wtfunc(tri_cp)` (about line 272).
- Python tangent data goes through `add_gradient_orthogonal_constraints`
  (`_discrete_interpolator.py:805-819`) (OP3). So today P1 tangent data rows have
  the weight `w * element_size`. The other callers of
  `add_gradient_orthogonal_constraints` are the frame builder
  (`_geological_feature_builder.py:406`), the FD fold interpolator
  (`_fd_fold_interpolator.py:185, 195, 213`; FDI, no measure) and tests. The method is
  defined in `_discrete_interpolator.py:469` (abstract),
  `_finite_difference_interpolator.py:500`, `_p1interpolator.py:249` and
  `_p2interpolator.py:120`.
- Rust `Observation::Tangent { points, vectors, weights }`
  (`loop_common_core/src/observation.rs:34-41`) is made at:
  `loop_model_core/src/model/build.rs:411` (tangent data, grid path),
  `build.rs:831` (frame orthogonal rows, mesh path, spec 021),
  `build.rs:1061` (tangent data, `k = 2`), `build.rs:1142` (frame orthogonal rows,
  grid path), `loop_interpolation_core_py/src/interpolator.rs:191` (kind string
  `"tangent"`), and in tests (`loop_common_core/tests/observation.rs`,
  `loop_interpolation_core/tests/common/mesh_fixture.rs`,
  `tests/mesh_constraints.rs`, `mesh_method/points.rs` unit test,
  `loop_model_core/tests/update_mesh_fault.rs`). It is read at
  `observation.rs:103, 116` (with `..`), `fdi_method.rs:454`,
  `mesh_method/method.rs:121` and `mesh_method/points.rs:89`.
- The Python native path sends the recorded orthogonal rows with the kind
  `"tangent"` (`_native.py:744-760`, `_add_extra_rows`).
- Python orthogonal points (`LoopStructural/modelling/features/builders/_geological_feature_builder.py:361-412`):
  barycentres of each `step`-th element, weight `w` (or `w * sqrt(q)` with a sample
  rule). This file does not change.
- The Python native path (`_native.py`) sends orthogonal rows to the Rust core as
  tangent observations with the weight `w` (`_record_native_orthogonal`,
  `_discrete_interpolator.py:336-347`). It refuses `use_regularisation_weight_scale`
  (`_native.py:180-183, 316-317`). After this spec the native path must
  send frame rows with the kind `"orthogonal"` (D2, D4).
- Rust mesh rows: `mesh_method/regularise.rs` (`edge_jumps_p1`: weight `w`;
  `edge_jumps_p2`: `w * fs.weight_at(p)`; `steepness`: `w`);
  `mesh_method/points.rs:91-113` (`Observation::Tangent`: P1 makes a unit vector and
  multiplies by the element volume; P2 uses `w`); `mesh_method/support.rs`
  (`gradient_rows`: `weight * rule factor`, no volume for P1 or P2). The FDI function
  `interpolator.rs:1047` (`build_orthogonal_constraint`) is a grid row and does not
  change.
- Rust has no regularisation weight scale for meshes.
- `TetraSupport::volume(e)` and `TetraSupport::faces()` are public
  (`loop_common_core/src/mesh/tetra.rs:180, 195`). `Faces { pairs, nodes, normals }`.
- `scaled_stop`: `mesh_method/method.rs:26, 236, 305, 426-430, 505`;
  `sparse.rs:41, 155, 281, 429, 477-478, 514`; `sparse/assembled.rs:126-129` and the
  tests at lines 218 and 247; `loop_model_core/src/model/build.rs:468-488`.
- Rust default `Settings::max_iter` is 5000 (`settings.rs:36`).
- The tests that wait for this spec: the 14 `[!]` tests of `tests/update_mesh_fault.rs`
  (list in `specs/021-native-mesh-fault-frames/verification.md`, "The known failed
  tests"), `tests/update_faulted_fault.rs` `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method`
  (spec 022 T013), and `tests/update_abutting_fault.rs` `s4_the_abut_works_with_a_pli_fault_a`
  (spec 023 T010) (all in `packages/loop_model_core/`).
- The spec 021 SC-002 check is `check_frame` (`tests/update_mesh_fault.rs:342`),
  tolerance `1e-3 * (max - min)` of the finite reference values.
- The spec 021 wave 9 build time of `an_fault_throw` PLI is 8.887 + 0.189 + 5.929 =
  15.005 s (Rust, release, 1 thread, Apple M2 Pro;
  `specs/021-native-mesh-fault-frames/measurements.md`).

## Technical context

- Python 3.9 lint target, NumPy. Rust 2021, crates `loop_common_core` (one field),
  `loop_interpolation_core`, `loop_interpolation_core_py`, `loop_model_core`.
- No new dependency. No file format changes (recipe, `.fields.npz`, fixtures keep
  their keys; `.npz` mesh fault references get 2 new keys, OP7).
- Layer rules (`packages/loop_common_core/tools/check_layers.py`) do not change.
  `loop_common_core` gets only the field `Observation::Tangent::element_weighted`
  (D4). This breaks each struct literal of the variant in other crates; D4 lists them.
- Run the commands of `.dev-tools/project.json` in the package folder, one cargo
  command at a time.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. New `test_measure_weight.py`; changed goldens are listed (FR-008). |
| Format: `black .` | Met for the changed Python files. |
| Lint: `ruff check LoopStructural packages` | Met. New functions have numpy docstrings and type hints. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in `_measure.py` and the changed methods. |
| `ROADMAP.md` is the source of truth | New decision "Measure weight of PLI and P2 mesh terms (spec 029)" (S7). |
| Independent, reversible stages | Met: S1 to S7. Way back: revert the commits of S2 to S5 and the references. |
| `GeologicalModel` API boundary | Met: no API change. Results of PLI and P2 change. Spec FR-006: minor change, no major-version note. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | 5 packages change: `loop_interpolation` (and the root `LoopStructural` builder file), `loop_common_core`, `loop_interpolation_core`, `loop_interpolation_core_py`, `loop_model_core`. One scope for each (OP9). |
| Amendments by pull request | No amendment. |

## Design decisions

### Stage order

| Stage | Content | Test on its own | Needs |
|---|---|---|---|
| S1 | Baseline (`baseline.md`): test state of the branch before the change | none | none |
| S2 | Python factor (D1, D2) | `test_measure_weight.py` | S1 |
| S3 | Rust factor (D3, D4), `scaled_stop` still on; SC-005 (D5) | unit tests, `mesh_measure_weights.rs` | S2 (the fixture of D5 needs the Python rule) |
| S4 | List and regenerate references (D6) | regenerated fixtures load; parity tests pass | S3 |
| S5 | Remove `scaled_stop`; fault checks (D7) | SC-001 to SC-004 | S4 |
| S6 | Measurements (D8) | SC-006 | S5 |
| S7 | `ROADMAP.md`, `verification.md` | final checks | S6 |

### D1. Python measure functions (FR-001, FR-009; S2; OP1, OP2, OP8, OP10)

New file `_measure.py`:

```python
def reference_volume(support) -> float:
    """Return the measure of the node box of `support` divided by its element count.

    The box is the axis-aligned box of `support.nodes` (local frame), in
    `support.dimension` dimensions.
    """

def element_volume_factors(support, elements: np.ndarray | None = None) -> np.ndarray:
    """Return `support.element_size[elements] / reference_volume(support)`.

    `elements` None: all elements. Raise ValueError
    "element {i} has a measure of {m}" for the first measure that is <= 0 or not finite.
    """

def face_area_factors(support) -> np.ndarray:
    """Return `support.shared_element_size / mean(support.shared_element_size)`.

    One value for each row of `support.shared_element_relationships`. Raise ValueError
    "face {k} (elements {a} and {b}) has a measure of {m}" for the first measure that is
    <= 0 or not finite.
    """
```

Use `from __future__ import annotations` for the `|` type hints (py39).
`np.asarray(support.element_size, dtype=float)`; if it is a scalar, use it for each
element.

### D2. Python rows (FR-001, FR-002, FR-004, FR-006; S2; OP3)

**One new keyword (OP3 answer).** `add_gradient_orthogonal_constraints` gets the
keyword `element_weighted: bool = False` as its last parameter in each definition.
`git grep -n -w element_weighted` gives no match today (the name is free). The
signature (P1; the others have the same parameters with their present defaults):

```python
def add_gradient_orthogonal_constraints(
    self,
    points: np.ndarray,
    vectors: np.ndarray,
    w: float = 1.0,
    b: float = 0,
    name="undefined gradient orthogonal constraint",
    element_weighted: bool = False,
):
    """...
    element_weighted : bool, default False
        If True, multiply the weight of each row by the volume of the element that
        holds the point divided by the reference volume (spec 029). Only the
        orthogonal rows of a frame use True. Tangent data rows use False.
    """
```

Definitions that change:

- `_discrete_interpolator.py:469` (abstract): add the keyword and its docstring.
- `_finite_difference_interpolator.py:500`: add the keyword; FDI ignores it (the
  docstring says so). No result change.
- `_p1interpolator.py:249`: see below.
- `_p2interpolator.py:120`: see below.
- `_discrete_interpolator.py:336` `_record_native_orthogonal(self, name, points,
  vectors, weight, rhs, element_weighted: bool = False)`: it stores the 4-tuple
  `(points, vectors, weight, element_weighted)` in `self._native_orthogonal[name]`.
  P1 and P2 pass their `element_weighted` to it.

Callers that change:

- `LoopStructural/modelling/features/builders/_geological_feature_builder.py:406`
  (`install_gradient_constraint`, the fault frame and fold frame path): pass
  `element_weighted=True`.
- `_discrete_interpolator.py:819` (`add_tangent_constraints`): no change; it uses the
  default `False`, so tangent data rows have the weight `w` (FR-002).
- `_fd_fold_interpolator.py:185, 195, 213`: no change (FDI, default `False`).
- `_native.py:744-760` (`_add_extra_rows`): unpack the 4-tuple. Send the rows with the
  kind `"orthogonal"` if `element_weighted` is True, else with the kind `"tangent"`
  (D4). Read the tuple with a length check, so a 3-tuple (old setup) means `False`.
- Tests that call the method (`packages/loop_interpolation/tests/test_native_orthogonal_and_limits.py:35`,
  `tests/unit/interpolator/test_2d_p1_p2_support.py:219, 264`,
  `tests/unit/validation/test_fold_frame_coordinate1.py:130`): no change; they get the
  default. If one of them fails because the P1 weight is now `w` (no element size),
  pass `element_weighted=True` where the test models a frame, else update the
  expected value. List each in `verification.md`.

**Result change.** Today Python P1 tangent data rows have the weight
`w * element_size`. After this spec they have `w`. P1 results with tangent data
change (added to the OP5 list). P2 tangent data rows keep `w` (no change).

`_p1interpolator.py`:

- `minimise_edge_jumps`: `regularisation_w = w * face_area_factors(self.support)`. With
  `use_regularisation_weight_scale`: `regularisation_w = edge_scale * regularisation_w`.
  This also applies to `_add_directional_regularisation` (same function).
- `add_gradient_orthogonal_constraints`: replace
  `size = self.support.element_size[elements[inside]]` with
  `size = element_volume_factors(self.support, elements[inside]) if element_weighted
  else 1.0`. The rest stays (the unit vector stays for both).
- Remove the comment lines 135-137 (the old face size normalisation).

`_p2interpolator.py`:

- `add_gradient_orthogonal_constraints`: if `element_weighted`,
  `wt = wt * element_volume_factors(self.support, elements[inside])` (`elements`
  before the reassignment to node indices). Else `wt` stays.
- `minimise_grad_steepness`: `factors = element_volume_factors(self.support, elements[mask])`.
  `wt = w * factors`. With `wtfunc`: `wt = wtfunc(...) * factors` (no `element_size`).
  Remove the comment `# * self.support.element_size[mask]`. Update the docstring.
- `minimise_edge_jumps`: `area = face_area_factors(self.support)` before the loop.
  `wt[:] = w * weight[:, i] * area`. With `wtfunc`: `wt = wtfunc(tri_cp) * area`.
  Update the docstring.

Value, norm, gradient, interface, inequality and tangent data rows have the weight
`w` (FR-002). The fold interpolators do not change (OP11).

### D3. Rust `MeshView` measures (FR-001, FR-009; S3; OP1, OP2, OP10)

`mesh_method/view.rs`:

```rust
pub(crate) struct MeshView {
    mesh: Arc<TetraSupport>,
    overrides: MeshOverrides,
    shared: Option<Vec<usize>>,
    /// Volume of the axis-aligned box of the nodes (local frame) divided by the element
    /// count.
    reference_volume: f64,
    /// Volume of each element divided by `reference_volume`.
    volume_factors: Vec<f64>,
    /// Area of each face of `faces()` divided by the mean face area.
    area_factors: Vec<f64>,
}

impl MeshView {
    /// Return the reference volume (spec 029 FR-001).
    pub(crate) fn reference_volume(&self) -> f64;
    /// Return the reference area: the mean area of the faces.
    pub(crate) fn reference_area(&self) -> f64;
    /// Return the volume of element `e` divided by the reference volume.
    pub(crate) fn volume_factor(&self, e: usize) -> f64;
    /// Return the area of face `k` of `faces()` divided by the reference area.
    pub(crate) fn area_factor(&self, k: usize) -> f64;
}

/// Return the area of the triangle with the corners `x`.
fn triangle_area(x: [[f64; 3]; 3]) -> f64;
/// Return the area factor of each face, or the error text that names the first face
/// with an area that is not more than 0 or not finite.
fn area_factors(faces: &Faces, nodes: &[[f64; 3]], reference_area: f64) -> Result<Vec<f64>, String>;
```

- `MeshView::new` computes `reference_volume`, `volume_factors` (from
  `mesh.volume(e).abs()`) and `area_factors` (from `mesh.faces()`). The mesh check
  makes each volume more than 0, so `new` stays infallible. A face of a valid mesh
  has an area more than 0; `new` uses `expect` with the text "a face of a valid mesh
  has an area".
- `set_overrides` changes its return type to `Result<(), String>`. With caller faces,
  it computes `area_factors` from the caller faces. Error text:
  `"faces: face {k} (elements {a} and {b}) has an area of {area}"`.
  `MeshMethod::with_overrides` maps the text with `invalid("support", &reason)`.
- The factors use the corner nodes of the P2 mesh (the same corners as P1).

### D4. Rust rows (FR-001, FR-002, FR-004; S3; OP3, OP4)

- `mesh_method/regularise.rs`: `edge_jumps_p1` row weight `w * v.area_factor(k)`;
  `edge_jumps_p2` row weight `w * fs.weight_at(p) * v.area_factor(k)`; `steepness`
  row weight `w * v.volume_factor(e)`. Signatures do not change. The directional
  regularisation of `support.rs` gets the factor through these functions (OP4).
- **How data and frame rows are told apart (OP3 answer).** A new field on the
  present variant, not a new variant (a new variant needs a new `ObservationKind`,
  capability names and a check in each method):

  ```rust
  // loop_common_core/src/observation.rs
  Tangent {
      /// Points, 3n values.
      points: Vec<f64>,
      /// Vectors, 3n values.
      vectors: Vec<f64>,
      /// One weight for each point.
      weights: Vec<f64>,
      /// True for the orthogonal rows of a frame: a mesh method multiplies the weight
      /// by the volume factor of the element of the point (spec 029). False for
      /// tangent data. The FDI method ignores it.
      element_weighted: bool,
  },
  ```

  `git grep -n -w element_weighted` gives no match today (the name is free).
  `observation.rs:103, 116` use `..` and do not change. Each place that makes the
  variant sets the field:
  - `loop_model_core/src/model/build.rs:411` (tangent data, grid path): `false`.
  - `build.rs:831` (frame orthogonal rows, mesh path): `true`.
  - `build.rs:1061` (tangent data, `k = 2`): `false`.
  - `build.rs:1142` (frame orthogonal rows, grid path): `true` (FDI ignores it).
  - `loop_interpolation_core_py/src/interpolator.rs:175-195`: the kind `"tangent"`
    gives `false`; a new kind `"orthogonal"` (same fields as `"tangent"`) gives
    `true`. `git grep '"orthogonal"'` in `loop_interpolation_core_py/src` gives no
    match today. Add `"orthogonal"` to the list of kinds in the error text of an
    unknown kind, if the function has such a list.
  - `fdi_method.rs:454`: add `..` to the pattern (no use of the field).
  - `mesh_method/method.rs:121`: add `..` to the pattern.
  - Tests that make the variant: `loop_common_core/tests/observation.rs`,
    `loop_interpolation_core/tests/common/mesh_fixture.rs`,
    `loop_interpolation_core/tests/mesh_constraints.rs` (2),
    `mesh_method/points.rs` unit test, `loop_model_core/tests/update_mesh_fault.rs`:
    `false` for data, `true` for frame rows.
- `mesh_method/points.rs`, `Observation::Tangent`: P1 keeps the unit vector (data
  and frame rows, as today). The weight is `weights[i] * v.volume_factor(e)` if
  `element_weighted`, else `weights[i]`, for P1 and P2. Remove the private function
  `volume`. Other observation kinds do not change (FR-002).
- **Result change in Rust.** Today the Rust P1 tangent data rows have
  `w * element volume` (`points.rs:101-107`). After this spec they have `w`, as in
  Python.
- `mesh_method/support.rs`: `gradient_rows` gets the parameter `measure: bool`
  after `weight`. The row weight is
  `weight * factor * if measure { v.volume_factor(e) } else { 1.0 }`.
  `GradientOrthogonal` passes `true`, `GradientNorm` passes `false`.

### D5. Row weights of Python and Rust (FR-003, SC-005; S3)

- `mesh_method/method.rs`, new public method (hidden from the docs):

```rust
impl MeshMethod {
    /// Return the name and the row weights of each block of rows, in the order of the
    /// assembly. For tests that compare the rows with Python (spec 029 SC-005).
    #[doc(hidden)]
    pub fn row_weights(&self) -> Result<Vec<(String, Vec<f64>)>, CoreError>;
}
```

  It calls `assemble` and returns `(block.name, block.weights)` for each block.
- `fixtures/make_mesh_fixtures.py`: new function `build_row_weights(name: str) -> dict`
  for `box_delaunay` (an unstructured mesh with elements of different sizes), order 1
  and 2. It sets up a Python interpolator with value, gradient, normal and tangent
  data (`_observations`), regularisation, and (P1) one orthogonal entry at the element
  barycentres with weight 2.0. It does not solve. It writes
  `fixtures/mesh/row_weights_box_delaunay_p1.json` and `..._p2.json`:
  `{"nodes", "elements", "faces": [[a, b], ...] (shared_element_relationships),
  "blocks": {name: {"keys": [[i, j], ...], "weights": [...]}}, "observations",
  "settings"}`. The orthogonal entry uses `element_weighted=True`; the tangent data
  uses `add_tangent_constraints` (no factor). Key of a face row: the 2 elements,
  sorted. Key of an element row (orthogonal, steepness): `[e, e]`. Key of a point data
  row (value, gradient, normal, tangent): `[i, i]` with `i` the point index.
- New test `packages/loop_interpolation_core/tests/mesh_measure_weights.rs`: makes the
  Rust method from the same arrays, adds the same data, calls `row_weights`, maps the
  Rust rows to keys (face rows: `TetraSupport::faces().pairs`, sorted; element rows:
  the element of each point from `locate`, or the inner elements in element order),
  and compares each weight with the Python weight of the same block name and key:
  `|a - b| <= 1e-12 * |b|`. The Rust orthogonal entry is an `Observation::Tangent`
  with `element_weighted: true`; the tangent data is one with `false`. The test also
  checks each point data kind, tangent included, against the data weight with no
  factor (FR-002, OP3 answer).
- New test in the same file,
  `p1_tangent_data_rows_have_the_weight_w_in_both_engines`: on `box_delaunay` P1, the
  Python `tangent` block weights (from the fixture) and the Rust tangent data rows
  (`element_weighted: false`) are equal to the data weight `w` for each point (no
  element volume). The matching Python test is in `test_measure_weight.py` (below).

### D6. References (FR-007, FR-008; S4; OP5, OP7)

1. Run the suites of OP5 with the new rule. Write the list of changed files and
   failed cases, with the old and the new value of each, in
   `specs/029-pli-orthogonal-weight/verification.md` ("Changed references").
2. `tests/native/make_mesh_fault_fixtures.py`: add the solve wrap of OP7 and the
   convergence check. Run it with `--force` for the 4 cases and PLI and P2. The
   `.json` instruction files must not change (they hold `w`); the script run shows
   this. `tests/native/test_mesh_fault_fixtures.py` checks the new keys
   `iterations::<fault>::<c>` (each `<= 10 * nodes::<fault>`).
3. `fixtures/make_mesh_fixtures.py`: regenerate the 8 files of `fixtures/mesh/`.
   `tests/native/test_mesh_fixtures.py` must pass.
4. Regenerate the other listed goldens with their own scripts. Do not change a
   tolerance in this step.

### D7. Remove `scaled_stop` and check the faults (FR-010, SC-001 to SC-004; S5; OP6)

- `loop_model_core/src/model/build.rs`: in the block for `Target::FaultMember`,
  remove the `scaled_stop`, `RTOL` and `ATOL` settings and the comment about the
  Python stop rule. Keep `MAX_ITER = 10 * nodes` for P1, with the comment "the SC-002
  limit of spec 029".
- `loop_interpolation_core`: remove `SCALED_STOP`, the field `scaled_stop`, its
  branch in `set_setting` and the call `set_scaled_stop` (`mesh_method/method.rs`);
  the field, `set_scaled_stop`, the scaled CG branch and the scaled solve function
  (`sparse.rs`, `sparse/assembled.rs`) and the 2 tests
  `scaled_stop_off_keeps_the_old_iterations_and_solution` and
  `scaled_stop_on_stops_on_the_scaled_residual`. Remove a CG function in `cg.rs` only
  if `git grep` shows no other user.
- If SC-002 fails with the default stop rule, stop. Do not remove `scaled_stop`.
  Report the iterations and the residuals to the maintainer (FR-010, FR-005).
- `tests/update_mesh_fault.rs`: `check_frame` also asserts that each of the 3 jobs of
  the fault reports `iterations <= 10 * n_nodes` (SC-002), with the job report of the
  update. It keeps the tolerance `1e-3 * (max - min)`. If a PLI or P2 comparison fails
  and both solves converged, the task may widen the tolerance for PLI and P2 only. It
  records the new value and the reason (the 2 stop rules) in a comment at the constant
  and in `verification.md` (SC-003).
- `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list`: add an
  assert that coordinate 1 of fault "b" has a range of more than `1e-3 * side` at the
  probe points (`evaluate_fault_frame`) (US1 scenario 3).
- No other test change. The 14 `[!]` tests of spec 021, the spec 022 and spec 023
  `[!]` PLI tests must pass (SC-001, SC-004). A default weight changes only if one of
  them fails with the present defaults; each change is listed with its reason
  (FR-005).

### D8. Measurements (SC-006; S6)

- Run `packages/loop_model_core/examples/fault_frame_times.rs` (spec 021) for
  `an_fault_throw` PLI, release, 1 thread. Median of 3 runs (each is less than 60 s).
  Sum of the 3 coordinates must be at most 2 * 15.005 s = 30.01 s on the same machine
  (Apple M2 Pro). If the machine differs, record it and the ratio cannot be checked.
- The Rust wave 9 time is read from `specs/021-native-mesh-fault-frames/measurements.md`.
  It is not measured again. Python is not timed: no criterion needs a Python time.
  The Python PLI and P2 times of spec 021 are now stale; `measurements.md` says this.
- Run the timing task in the background, with no other build or test on the machine.
- Write `specs/029-pli-orthogonal-weight/measurements.md`: machine, commit, date, the 3
  runs, the median, the limit, the result.

## Components and files

| File | Change | Stage |
|---|---|---|
| `packages/loop_interpolation/src/loop_interpolation/_measure.py` (new) | D1 | S2 |
| `packages/loop_interpolation/src/loop_interpolation/_p1interpolator.py` | D2 | S2 |
| `packages/loop_interpolation/src/loop_interpolation/_p2interpolator.py` | D2 | S2 |
| `packages/loop_interpolation/src/loop_interpolation/_discrete_interpolator.py` (abstract method, `_record_native_orthogonal`) | D2 (OP3) | S2 |
| `packages/loop_interpolation/src/loop_interpolation/_finite_difference_interpolator.py` (keyword only) | D2 (OP3) | S2 |
| `packages/loop_interpolation/src/loop_interpolation/_native.py` (`_add_extra_rows`) | D2 (OP3) | S3 (needs the kind `"orthogonal"` of the binding) |
| `LoopStructural/modelling/features/builders/_geological_feature_builder.py` (line 406: `element_weighted=True`) | D2 (OP3) | S2 |
| Python tests that call `add_gradient_orthogonal_constraints` (D2 list), only if they fail | D2 (OP3) | S2 |
| `packages/loop_common_core/src/observation.rs`, `packages/loop_common_core/tests/observation.rs` | D4 (field `element_weighted`) | S3 |
| `packages/loop_interpolation_core_py/src/interpolator.rs` | D4 (kind `"orthogonal"`) | S3 |
| `packages/loop_interpolation_core/src/fdi_method.rs`, `tests/common/mesh_fixture.rs`, `tests/mesh_constraints.rs` | D4 (patterns and literals) | S3 |
| `packages/loop_interpolation/tests/test_measure_weight.py` (new) | D1, D2 tests | S2 |
| `packages/loop_interpolation_core/src/mesh_method/view.rs` | D3 | S3 |
| `packages/loop_interpolation_core/src/mesh_method/regularise.rs` | D4 (and its unit tests) | S3 |
| `packages/loop_interpolation_core/src/mesh_method/points.rs` | D4 (and its unit test) | S3 |
| `packages/loop_interpolation_core/src/mesh_method/support.rs` | D4 | S3 |
| `packages/loop_model_core/src/model/build.rs` (lines 411, 831, 1061, 1142: the field) | D4 | S3 |
| `packages/loop_model_core/tests/update_mesh_fault.rs` (the literal of the variant) | D4 | S3 |
| `packages/loop_interpolation_core/src/mesh_method/method.rs` | D3 (`with_overrides`), D5, D7 | S3, S5 |
| `packages/loop_interpolation_core/tests/mesh_measure_weights.rs` (new) | D5 | S3 |
| `packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py` | D5 | S3 |
| `packages/loop_interpolation_core/fixtures/mesh/row_weights_box_delaunay_p1.json`, `..._p2.json` (new) | D5 | S3 |
| `packages/loop_interpolation_core/fixtures/mesh/*.json` (8 present files) | D6 | S4 |
| `packages/loop_model_core/tests/data/mesh_faults/*.npz` (8 files) | D6 | S4 |
| `tests/native/make_mesh_fault_fixtures.py`, `tests/native/test_mesh_fault_fixtures.py` | D6 (OP7) | S4 |
| Other goldens of the OP5 list | D6 | S4 |
| `packages/loop_interpolation_core/src/sparse.rs`, `src/sparse/assembled.rs` (and `src/cg.rs` only if D7 says so) | D7 | S5 |
| `packages/loop_model_core/src/model/build.rs` (`scaled_stop` block) | D7 | S5 |
| `packages/loop_model_core/tests/update_mesh_fault.rs` | D7 | S5 |
| `specs/029-pli-orthogonal-weight/{baseline.md, measurements.md, verification.md}` (new) | records | S1, S6, S7 |
| `ROADMAP.md` | decision and step lines | S7 |

## Test strategy

**Python** (`packages/loop_interpolation/tests/test_measure_weight.py`, no solve):

- `reference_volume` of a split grid is the grid volume / element count; the mean of
  `element_volume_factors` is 1 (sum of volumes = box volume).
- On a graded unstructured mesh (a Delaunay mesh of non-uniform points), P1: the
  `edge jump` weights are `w * area / reference_area`; the orthogonal weights
  (with `element_weighted=True`) are `w * volume / reference_volume` of the element of
  each point; with
  `use_regularisation_weight_scale` the weight is `edge_scale * w * area factor`.
- P2: `gradsteepness_i` weights `w * volume factor`; with `wtfunc` the weights are
  `wtfunc * volume factor`; `shared element jump cp{i}` weights `w * weight[:, i] *
  area factor`; orthogonal weights (with `element_weighted=True`) `w * volume factor`.
- Value, norm, gradient, interface, inequality and tangent data rows have the data
  weight times `w` with no factor (FR-002).
- `test_p1_tangent_data_rows_have_the_weight_w`: a P1 interpolator on a graded mesh
  with tangent data; after `setup_interpolator`, each weight of the tangent block is
  `tpw * data weight`, with no element size (OP3 answer). The same for P2.
- `add_gradient_orthogonal_constraints` with the default `element_weighted=False`
  gives `w`; with `True` it gives `w * volume factor` (P1 and P2). FDI accepts the
  keyword and gives the same rows for both values.
- The frame builder (`install_gradient_constraint`) passes `element_weighted=True`:
  a fault frame on P1 has orthogonal weights `w * volume factor`.
- `_add_extra_rows` sends `"orthogonal"` for a row with `element_weighted=True` and
  `"tangent"` for a row with `False` or an old 3-tuple (a mock problem records the
  kinds).
- A support with one element of volume 0 gives `ValueError` that names the element; a
  face of area 0 gives `ValueError` that names the face (FR-009).

**Rust unit tests**: `view.rs` (reference volume, factors on 2 tetrahedra of known
volume, caller faces with an area 0 give the error that names the face);
`regularise.rs` and `points.rs` (the present weight asserts get the factor; a tangent
row with `element_weighted: false` has the weight `w` for P1 and P2; with `true` it
has `w * volume factor`); the binding (`loop_interpolation_core_py`) maps the kind
`"orthogonal"` to `element_weighted: true` and `"tangent"` to `false`.

**Row weights** (SC-005): `tests/mesh_measure_weights.rs` (D5).

**References and parity**: `mesh_pli_parity.rs`, `mesh_p2_parity.rs`, `mesh_fold.rs`,
`mesh_overrides.rs`, `mesh_constraints.rs` with the regenerated fixtures (FR-003);
`tests/native/test_mesh_fixtures.py`, `tests/native/test_mesh_fault_fixtures.py`.

**Faults** (SC-001 to SC-004) in `packages/loop_model_core`: all tests of
`update_mesh_fault.rs` (the 8 `s4_frame_*` tests for SC-002 and SC-003;
`s5_the_9_pairs_of_fault_and_foliation_methods_differ_by_the_throw` for SC-001; all
`s5_` tests for SC-004), `update_faulted_fault.rs`, `update_abutting_fault.rs`.

**Old saved fields** (edge case): the present load tests (`fields_file.rs`,
`solved_fields.rs`) must pass with no change.

**Commands**: in `packages/loop_interpolation_core` and `packages/loop_model_core`:
`cargo test --release` (also `--features parallel`),
`cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; from the root:
`python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
`pytest -m golden_slow`, `ruff check LoopStructural packages`, `black --check` on the
changed Python files.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D1, D2, D3, D4 | `test_measure_weight.py`, Rust unit tests, SC-005 |
| FR-002 | D2, D4 (OP3 answer: tangent data keeps `w`; keyword and field `element_weighted`) | `test_measure_weight.py` (`test_p1_tangent_data_rows_have_the_weight_w`), `mesh_measure_weights.rs` (`p1_tangent_data_rows_have_the_weight_w_in_both_engines`), `points.rs` unit test |
| FR-003 | D1 to D5 | SC-005, mesh parity tests |
| FR-004 | D2, D4 (OP4) | fault tests (S5); `mesh_fold.rs` for the fold support rows |
| FR-005 | D7 | S5 report; no default change is planned |
| FR-006 | D2, S7, OP9 | `ROADMAP.md` line; commit body |
| FR-007 | D6 (OP7) | `test_mesh_fault_fixtures.py` iterations |
| FR-008 | D6 (OP5) | "Changed references" in `verification.md` |
| FR-009 | D1, D3 (OP10) | Python and Rust error tests |
| FR-010 | D7 (OP6) | `git grep scaled_stop` gives nothing; S5 tests |
| SC-001 | D7 | `s5_the_9_pairs_of_fault_and_foliation_methods_differ_by_the_throw` |
| SC-002 | D6, D7 | `check_frame` iterations; fixture iterations |
| SC-003 | D6, D7 | 8 `s4_frame_*` tests |
| SC-004 | D7 | all `s5_` tests, the order test with its new assert |
| SC-005 | D5 | `mesh_measure_weights.rs` |
| SC-006 | D8 | `measurements.md` |

Gaps and limits:

- FR-004 fold frames on a mesh: the Rust fold frame build is spec 025 (not built).
  This spec covers the fold support constraint rows (OP4) and the Python fold path
  through `add_gradient_orthogonal_constraints`. No fold frame criterion exists.
- OP3 (answered): tangent data rows keep `w`. This changes today's P1 tangent data
  results in both engines (they had `w * element size`). The changed goldens are in
  the S4 list. A caller outside this repository that calls
  `add_gradient_orthogonal_constraints` for a frame and wants the volume factor must
  pass `element_weighted=True`; with no keyword it gets `w`.
- OP11: the constant-norm polish and the fold rows keep the element size or no
  factor.
- SC-006 can be checked only on the machine of spec 021.
- A mesh that does not fill its node box has a mean volume factor of less than 1
  (OP1). On a split grid, the 5 elements of a cell have different volumes, so the
  factor of each element is not 1; only the mean is 1.
- The plan read 10 code files and parts of `tetra.rs`, `rows.rs`, `build.rs` and
  `_native.py`. Not read (check early in the build): `_solver_strategy.py` (OP7),
  `LoopStructural/common/supports/_3d_p2_tetra.py` (the P2 support must have
  `shared_element_size`, `shared_element_relationships` and `element_size`; else
  `_measure.py` computes them from `nodes` and `shared_elements`), `cg.rs`, and the
  generators of the OP5 goldens.

Not verified, the build must check early:

- The face order of `face_area_factors` is the order of `get_quadrature_points` of
  P2 (both follow `shared_element_relationships`).
- The Rust job report of a fault member gives `iterations` (`model/build.rs:268`) to
  the test through the update report.
- The Python solve converges in `10 * nodes` with the new weight for all 8 mesh fault
  references (FR-007). If not, stop and report (a reference that does not converge is
  an error).

## Cascade

- Spec 015: P1 tangent data rows lose the element volume (weight `w`); tangent rows
  with `element_weighted: true` and the support orthogonal rows get the volume
  factor; the regularisation rows get the measure factor (plan facts and fixtures).
- Spec 021: the frame orthogonal rows (`build.rs:831`, `:1142`) set
  `element_weighted: true`.
- Spec 017: PLI and P2 foliation results change (FR-008 list).
- Spec 021: option B ends. New references, `scaled_stop` is removed, the `[!]` tests of
  T018 pass. `verification.md` items (i) and (ii) point to this spec.
- Specs 022 and 023: the `[!]` PLI tests pass.
- Spec 025: mesh fold frames use the measure factor of the orthogonal rows.
- `ROADMAP.md`: new decision "Measure weight of PLI and P2 mesh terms (spec 029)": the
  rule, the reference measure, no opt-out, minor change.

## Handover

For spec 025 and each later mesh term:

- **Rule.** A PLI or P2 row integrated over an element or a face has the weight
  `w * measure / reference measure`. A point data row has `w`.
- **Orthogonal rows.** A frame or fold orthogonal row asks for the factor:
  `element_weighted=True` in Python, `Observation::Tangent { element_weighted: true, .. }`
  in Rust (kind `"orthogonal"` in the binding). Tangent data uses `False`.
- **Rust.** `MeshView::{reference_volume, reference_area, volume_factor, area_factor}`
  in `mesh_method/view.rs`. Multiply a new element row by `volume_factor(e)` and a new
  face row by `area_factor(k)`. `MeshMethod::row_weights` (hidden) gives the row
  weights for parity tests.
- **Python.** `loop_interpolation._measure.{reference_volume, element_volume_factors,
  face_area_factors}`.
- **Stop rule.** Fault mesh jobs use the default relative rule of the engine. P1 fault
  members keep `max_iter = 10 * nodes`. `scaled_stop` does not exist.
