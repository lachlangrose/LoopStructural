# Tasks: Build splay faults in the Rust engine

**Input**: `specs/024-native-splay-fault/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 013 to 023 and 029 built (branch `feat/029-pli-orthogonal-weight`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 9. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/024-native-splay-fault`, made from
  `feat/029-pli-orthogonal-weight` after spec 029 is built (stacked specs: each
  spec branch starts from the previous spec branch; 029 starts from 023). If
  the 024 documents on `docs/021-028-specs` are newer than on the build branch,
  take the newer files.
- The only place that spec 029 also changes is `ModelSnapshot::build_mesh_job`
  (`src/model/build.rs`): 029 sets `element_weighted: true` in the orthogonal
  loop; T010 adds the splay loop after that loop. Keep the 029 line.
- Build commands: use `.dev-tools/project.json`. In `packages/loop_model_core`:
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time
  (there is no cargo lock script). From the repository root:
  `python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
  `ruff check LoopStructural packages`, `black --check <files>`.
- Known failures can exist on the base. The rule is "no new failure". T001
  records the base.
- Open points: OP1 to OP6 are answered in `plan.md` ("Answers"). No task is
  blocked.
- Tolerance rule: if a comparison with Python fails, do not change a
  tolerance. Measure, report the numbers and ask the maintainer (spec risk 1).
- A task that finds a "Not verified" item of the plan to be false stops and
  reports.
- Hot files: `tests/update_splay_fault.rs` is a chain (T002, T006, T009, T012,
  T014). `src/api.rs` changes in T008, T010 and T013. `src/model/build.rs`
  changes in T005 and T010.
- No timing task: the plan has no run-time measurement.
- Paths without a prefix in a `Context` are under `packages/loop_model_core/`.

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/024-native-splay-fault/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts of `packages/loop_model_core` (also with `--features parallel`), the ruff error count, the layer check result, and the names of the failed tests of `pytest` and `pytest -m golden_slow`.
  - Context: Run in `packages/loop_model_core`: `cargo test --release`, `cargo test --release --features parallel`. From the repository root: `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, `pytest -m golden_slow`.
    Compare with `specs/029-pli-orthogonal-weight/verification.md` (if it exists) and `specs/023-native-abutting-fault/verification.md`. Some golden values change from run to run: record names.
    Check that `src/model/build.rs` has `pub struct Equality` and that `build_mesh_job` sets `element_weighted: true` (spec 029 is built); that `src/model/constraints.rs` has `pub fn splay_constraint`; that `src/impact.rs` has `propagate(def, direct)`. If not, stop and report.
    Record the output of `git grep -n splays packages/loop_model_core/tests packages/loop_model_core/src/instructions/mod.rs` (T003 uses it). If the Rust tests or the layer check fail, stop and report. Change no code.

## Phase 2: Stage S1, blocked rule (US1)

- [x] T002 [P] [US1] [M] Test: a splay blocks no fault; a blocked main fault blocks the splay (FR-003).
  - Files: `packages/loop_model_core/tests/update_splay_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test update_splay_fault s1_` in `packages/loop_model_core` FAILS before T004 (S is blocked), then passes after T004.
  - Context: New file. Copy the helpers `options`, `engine`, `with_keys`, `recipe_with` and `horizon_depth` of `tests/update_abutting_fault.rs`. Add the base model `splay() -> String` with the geometry of `_fault_splay` (`tests/model_golden/analytic.py:294`) inline: box as the case; M = `fault_a` (plane x = 500, displacement 50, centre `_FAULT_CENTRE`, normal (1, 0, 0), slip (0, 0, -1), `major_axis` 1000, `minor_axis` 400, `intermediate_axis` 1000); S = `fault_b` (the 45 value-0 points and normals of the splay at 60 degrees, displacement 20, `major_axis` 800, `minor_axis` 200, `intermediate_axis` 1000, `splays: ["M"]`); F = `strati` with `faults: ["S", "M"]` and the rows and units of the case; G = a flat foliation with no fault. FDI, the tight solve settings of the case (`_TIGHT`).
    `s1_a_splay_blocks_no_fault`: `update` passes; `report.not_built_events` is empty; `fault_instructions("S")` and `("M")` are `Ok`.
    `s1_a_blocked_main_fault_blocks_the_splay`: M has `regions: [{"kind": "positive", "feature": "E"}]` on a third fault E: M, S and F are blocked (`not_built_events`, `report.blocked`); G is built.

- [x] T003 [P] [US1] [M] Change the tests that use a splay only as a blocked link to a `regions` entry (plan D1).
  - Files: `packages/loop_model_core/tests/update_fault.rs`, `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/update_foliation.rs`, `packages/loop_model_core/tests/unconformity.rs`, `packages/loop_model_core/tests/update_faulted_fault.rs`, `packages/loop_model_core/tests/update_abutting_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test update_fault --test instructions --test solved_fields --test update_foliation --test unconformity --test update_faulted_fault --test update_abutting_fault` passes in `packages/loop_model_core` before T004 and after T004.
  - Context: Places (use the `git grep` list of `baseline.md`): `update_fault.rs` about 668, 2418; `instructions.rs` about 745, 802, 833; `solved_fields.rs` about 924 (`LINKED_FAULT`); `update_foliation.rs` about 239; `unconformity.rs` about 557, 613; `update_faulted_fault.rs` about 342, 379 to 381; `update_abutting_fault.rs` about 299 to 345.
    Replace `"splays": ["g"]` with `"regions": [{"kind": "positive", "feature": "g"}]` (same target). Keep each expectation: a fault with a `regions` entry and the fault that it names are blocked. Change "splay" to "region" in test names and comments.
    `update_abutting_fault.rs`: remove `s3_a_splay_stays_blocked`; `s3_an_abut_on_a_blocked_fault_blocks_the_abutting_fault` uses a `regions` entry on B. `update_faulted_fault.rs`: rename `s3_a_faulted_fault_that_splays_stays_blocked` to `s3_a_faulted_fault_with_a_region_stays_blocked`.
    If a changed recipe does not load because of a level rule of `regions`, put the named fault at the earlier level and report it. List each changed test in the task result.

- [ ] T004 [US1] [M] Remove `splays` from the blocked rule; a blocked main fault blocks its splay (plan D1).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`
  - Needs: T002, T003
  - Wave: 3
  - Done when: `cargo test --release --test update_splay_fault s1_` and `cargo test --release --lib instructions` pass in `packages/loop_model_core`; `cargo check --all-targets` passes.
  - Context: `blocked_features` (about line 126): `own` of a `Feature::Fault(e)` is `!regions.is_empty()` only. "Both ends": extend `blocked` only with the faults that `regions` names (remove `named`, the `splays` iterator). Propagation loop: beside `abuts_blocked`, a fault is also blocked if a name of its `splays` is blocked.
    Doc comment: "A fault is blocked if it has `regions`, or a cut whose source is not a foliation. ... A fault is also blocked if a fault of its `faults` list, a fault that its `abuts` names, or a main fault of its `splays` is blocked." Remove the text that says `splays` blocks.
    Unit test `abut_recipe` (about line 426, `fault("B", r#""splays":["C"],"#)`): use `"regions":[{"kind":"positive","feature":"C"}]`, same expectations; rename tests that say "splay" to "region".
    Other tests can fail after this task until T008 (a splay builds with no splay rows). Rules: `///` docs; clippy, fmt.

## Phase 3: Stage S2, splay entries in the instructions (US1)

- [x] T005 [P] [Found] [S] Add the field `host_name` to `Equality` (plan D2).
  - Files: `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/tests/model_build.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` and `cargo test --release --test model_build` pass in `packages/loop_model_core`.
  - Context: `src/model/build.rs` about line 128, `pub struct Equality { pub host: usize, pub scale: f64, pub weight: f64, pub surface_points: Vec<[f64; 3]> }`. Add after `host`:
    `/// The name of the main fault, for the warning of a splay with no region.`
    `pub host_name: String,`
    `tests/model_build.rs`: the 3 `Equality { .. }` literals (about lines 565, 600, 838) get `host_name: "host".into(),`. No other file builds an `Equality` literal (`instructions/fault.rs` uses `equality: Vec::new()`). Change nothing else. Rules: `///` docs; fmt.

- [ ] T006 [US1] [M] Test: the splay entry of the instructions, the missing major axis and the stale main fault (FR-001, FR-014, US1 scenario 6, SC-006).
  - Files: `packages/loop_model_core/tests/update_splay_fault.rs`
  - Needs: T002, T005
  - Wave: 3
  - Done when: `cargo test --release --test update_splay_fault s2_` in `packages/loop_model_core` FAILS before T008 (no entry), then passes after T008.
  - Context: Use `splay()` of the file.
    `s2_the_splay_entry_has_the_scale_the_weight_and_the_points`: after `update`, `fault_instructions("S")?.jobs[0].equality` has 1 entry: `host_name == "M"`, `host` = the chain index of M, `scale == 1000.0 / 800.0`, `weight == 100.0`; `surface_points` are the 45 value-0 data points of S plus each value-0 geometry row of coordinate 0, world coordinates, row order. `jobs[1].equality` and `jobs[2].equality` are empty. Then read the instructions with a factory that panics (copy `PanicFactory` of `tests/instructions_faulted_fault.rs`): no solve runs.
    `s2_no_major_axis_is_an_error` (FR-014): M with no `major_axis` and no trace (raw data fallback): `update` gives `ModelError::Instructions` whose text has "S" and "M" and "major axis". The same for S with no major axis.
    `s2_a_stale_main_fault_gives_not_built`: after `update`, edit the data of M (`Edit::Data`), then `fault_instructions("S")` gives `Instructions` with "fault M is not built; call update".

- [x] T007 [P] [US1] [M] Move the junction search of `splay_constraint` into the new public function `splay_junction` (plan D8).
  - Files: `packages/loop_model_core/src/model/constraints.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release` and `cargo check --all-targets` pass in `packages/loop_model_core` (no behaviour change).
  - Context: `splay_constraint(model: &ModelSnapshot, spec: &Equality) -> Option<SupportConstraint>` (about line 224) finds `iv` (the coordinate-2 value of the host at the value-0 point nearest to the host surface, NaN skipped), the median `med` of the finite coordinate-2 values, and returns `None` for no point, `iv` NaN or `med == iv`.
    New function, with this doc:
    `/// The junction value and the side of a splay entry: (junction, low_side). low_side is`
    `/// true when the region is extent < junction. None: the region cannot be found.`
    `pub fn splay_junction(model: &ModelSnapshot, spec: &Equality) -> Option<(f64, bool)>;`
    `low_side` = `med > iv` (today "median above `iv`" gives the region `e < iv`). `splay_constraint` calls `splay_junction` and keeps its result. Move the code; do not change the arithmetic. Export it as `model::constraints` exports `splay_constraint` (check the `pub use` lines). Rules: `///` docs; clippy, fmt.

- [ ] T008 [US1] [M] Make the splay entries in `fault_instructions` and pass the built faults from the callers (plan D2, D3).
  - Files: `packages/loop_model_core/src/instructions/fault.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T004, T005, T006
  - Wave: 4
  - Done when: `cargo test --release --test update_splay_fault -- s1_ s2_` passes in `packages/loop_model_core`; `cargo check --all-targets` passes in `packages/loop_model_core` and `packages/loop_model_core_py`.
  - Context: `fault_instructions(def, fault, index, faults)` (`instructions/fault.rs:660`) gets a last parameter `hosts: &HashMap<String, usize>`. After `data` and `geometry` are known, for each name `m` of `entry.splays` in list order: (1) `hosts.get(m)`; None: `ModelError::Instructions { feature: fault, reason: format!("fault {m} is not built; call update") }`. (2) `main = fault_geometry(def, e)?.0` for the `Feature::Fault` named `m`. (3) `geometry.major_axis` or `main.major_axis` is `None`: `Instructions { feature: fault, reason: format!("the splay fault {fault} or its main fault {m} has no major axis") }`. (4) `Equality { host: index, host_name: m, scale: main_major / splay_major, weight: SPLAY_WEIGHT, surface_points }`; `surface_points`: the rows of `data` with `coord == 0`, `val == 0` and finite X, Y, Z, in row order, world, not restored (OP1).
    Put the entries on `jobs[0].equality` (about line 971); jobs 1 and 2 keep `Vec::new()`. `const SPLAY_WEIGHT: f64 = 100.0; // Python EQUALITY_WEIGHT`.
    `api.rs`: `build_native` (about line 1410) passes `&fault_indices` of this update. `Model::fault_instructions` (about line 808) passes `hosts` = `self.fault_indices` without the names in `self.stale`.
    Rules: `///` docs; clippy, fmt.

## Phase 4: Stage S3, build, warning and count (US1, US2, US4)

- [ ] T009 [US1] [M] Test: the build of a splay, the region, the warning, the count and the mesh methods (FR-004 to FR-008, FR-010, SC-006, SC-009 stated).
  - Files: `packages/loop_model_core/tests/update_splay_fault.rs`
  - Needs: T006, T007
  - Wave: 4
  - Done when: `cargo test --release --test update_splay_fault s3_` in `packages/loop_model_core` FAILS before T010 (no mesh rows, old warning text, empty `dropped`), then passes after T010 (also with `--features parallel`).
  - Context: Use `splay()`. Each test has a stated result:
    US1 scenario 2: `report.built` has M before S. US1 scenario 3, SC-009: at 20 points on the region side of the junction near the surface of M, `|S0 - 1.25 * M0| <= 1e-3 * 1000` (`evaluate_fault_frame(.., 0, ..)`). SC-006 other side: the splay points mirrored to the other side of the junction: `splay_junction(&snapshot, &entry)` gives `low_side == false`, and the SC-009 check holds on that side.
    US1 scenario 4: S with no value-0 data point: the update passes, 1 warning "Not adding splay, cannot identify splay overlap region for S and M".
    US1 scenario 5, FR-006: M `cut_by` a foliation so that M is NaN on a part of the region: the `SolveReport` of job `S__0` has `DroppedCount { constraint: "equality", count: n }`, `n > 0`, equal to the count of region nodes where `evaluate_fault_frame("M", 0, ..)` is NaN.
    US2: the restore order of F is S, M; `evaluate_displacement` of F at 4 stated points is the sum of `evaluate_fault_displacement` of S and M; F with FDI, PLI, P2: the horizon 250 on the 4 sides of the 2 faults is at the stated depth within 5.
    US4: S PLI and M FDI; S P2 and M PLI; S FDI and M P2: no warning, SC-009 within `1e-3 * 1000`.
    Edge cases: S with 2 main faults (2 entries); S splays from and abuts M (mask of S and SC-009); a splay of a splay (`built` order); S displaced by a third fault C (surface points as given, OP1). A failed solve of S (a factory that fails for `S__0`): the error names `S__0`, all pending edits are undone.

- [ ] T010 [US1] [M] Use the splay entries in the mesh build, the new warning text and the count in the report (plan D4, D5).
  - Files: `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T005, T008, T009, T017, T018
  - Wave: 5
  - Done when: `cargo test --release --test update_splay_fault -- s1_ s2_ s3_`, `cargo test --release --test golden_splay_fault`, `cargo test --release --test instructions_fault an_fault_splay` and `cargo test --release` pass in `packages/loop_model_core` (also with `--features parallel`), except the `s4_` and `s5_` tests (T013, T015). A failure that needs a change outside these files: STOP and report.
  - Context: `build.rs`: new private `fn no_splay_region(job: &Job, e: &Equality) -> String`: `format!("Not adding splay, cannot identify splay overlap region for {splay} and {}", e.host_name)`, `splay` = `job.name` without the suffix `__0`. The grid loop (about line 1154) uses it in place of the present text.
    Grid path (about line 1196): sum all `rep.dropped` items with `constraint == "fixed_values"` (today: the first only); push `("equality", sum)` if the sum is not 0.
    `build_mesh_job` (about line 741): after the orthogonal loop (keep the 029 `element_weighted: true`), `let mut constraints = constraints;` and for each `e` of `job.equality`: `splay_constraint(work, e)` gives `Some(c)` (push) or `None` (`warnings.push(no_splay_region(job, e))`). The `rep.dropped` loop gets an arm `"fixed_values"`: sum into `excluded` as `("equality", n)`, no warning. The weight is `e.weight` (029 does not scale `FixedValues`).
    `api.rs`, `Model::solve` (about line 1285): `dropped: r.excluded.iter().map(|(c, n)| DroppedCount { constraint: c.clone(), count: *n }).collect()`; import `loop_common_core::report::DroppedCount`. The orthogonal count also shows there. Rules: `///` docs; clippy, fmt.

## Phase 5: Stage S4, impact (US3)

- [x] T011 [P] [US3] [S] Test: a displacement edit of a main fault gives no new solve to the splay (FR-009 item 2).
  - Files: `packages/loop_model_core/tests/impact.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test impact impact_displacement_of_a_splay_host` in `packages/loop_model_core` FAILS before T013 (s gets `NewSolve`), then passes after T013; `impact_extent_change_of_a_splay_host_gives_its_users_a_new_solve` still passes.
  - Context: Copy the form of `impact_splay_gives_the_target_a_new_solve` (about line 260): features `fault("s", json!({"splays": ["h"]}))`, `fault("h", json!({}))`, `foliation("layer", json!({"faults": ["s", "h"]}))`, `foliation("other", json!({}))`; `let mut e = engine(&features);`.
    New test `impact_displacement_of_a_splay_host_gives_no_splay_solve`: `check(&mut e, Edit::FaultDisplacement { fault: "h".into(), value: 10.0 }, &[("h", ExtentOnly), ("layer", NewSolve)])`. Add the same check for `Edit::FaultSteps { fault: "h".into(), steps: Some(3) }`.
    Do not change `impact_extent_change_of_a_splay_host_gives_its_users_a_new_solve` (a cut of the host still gives the splay `NewSolve`). Change nothing else.

- [ ] T012 [US3] [M] Test: the edits of a model with a splay and the solved features (FR-009, SC-005).
  - Files: `packages/loop_model_core/tests/update_splay_fault.rs`
  - Needs: T009
  - Wave: 5
  - Done when: `cargo test --release --test update_splay_fault s4_` in `packages/loop_model_core` FAILS before T013 (the displacement row), then passes after T013.
  - Context: Use `splay()` (M, S, F with `faults: [S, M]`, G with no fault); `update`. For each row, `edit(..)` returns `Impact { features }` (name, `Effect`) in build order, then `update()` gives `report.built`:
    data or a setting of M, or a geometry update of M: M, S, F `NewSolve`; built M, S, F (3 solved features, SC-005).
    a cut of M (`cut_by` a foliation): M `ExtentOnly`; S, F `NewSolve`; built S, F.
    `Edit::FaultDisplacement`, `Edit::FaultProfile`, `Edit::FaultSteps` of M: M `ExtentOnly`; F `NewSolve`; built F.
    data or a setting of S: S, F `NewSolve`; built S, F (2 solved features, SC-005); M not in the impact.
    `Edit::RemoveRelationship(Relationship::Splay { target: "S", host: "M" })`, then `AddRelationship` of it: S, F `NewSolve`; built S, F.
    G is never in an impact.

- [ ] T013 [US3] [M] A displacement, profile or steps edit of a main fault does not reach its splay (plan D6, OP3).
  - Files: `packages/loop_model_core/src/impact.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T010, T011, T012
  - Wave: 6
  - Done when: `cargo test --release --test update_splay_fault s4_`, `cargo test --release --test impact` and `cargo test --release` pass in `packages/loop_model_core`, except the `s5_` tests (T015).
  - Context: `impact.rs`: `pub(crate) fn propagate(def: &Definition, direct: Vec<(String, Effect)>, moved: &BTreeSet<String>) -> Result<Impact, ModelError>`, doc: "`moved`: the faults whose direct effect comes only from an edit of the displacement, the profile or the steps. Their frame does not change."
    `let mut moved = moved.clone();`. Each `raise` from a relationship arm that returns `true` removes the target from `moved`. The `Splay` arm: `match effects.get(host)`: `Some(NewSolve)` gives the splay `NewSolve`; `Some(ExtentOnly)` gives `NewSolve` only if `host` is not in `moved`; else nothing. The other arms do not change. Add to the doc: "A splay needs a new solve when its main fault changes, except for a change of the displacement, the profile or the steps only."
    `api.rs`, `Model::edit` (about line 516): before `crate::edit::apply(&mut next, edit)`, `let moved: BTreeSet<String> = match &edit { Edit::FaultDisplacement { fault, .. } | Edit::FaultProfile { fault, .. } | Edit::FaultSteps { fault, .. } => [fault.clone()].into(), _ => BTreeSet::new() };` and pass `&moved` to `propagate` (about line 548, the only call).
    Known limit (record in the result): a displacement edit of a fault that the main fault abuts still solves the splay. Rules: `///` docs; clippy, fmt.

## Phase 6: Stage S5, load (US5)

- [ ] T014 [US5] [M] Test: save and load of a model with a splay (FR-011, SC-007, OP5).
  - Files: `packages/loop_model_core/tests/update_splay_fault.rs`
  - Needs: T012
  - Wave: 6
  - Done when: `cargo test --release --test update_splay_fault s5_` in `packages/loop_model_core` FAILS before T015 (S is stale after the load), then passes after T015.
  - Context: `splay()`; `update`; `save_with_fields` to a temporary folder; load with `LoadOptions` whose factory panics (`PanicFactory`). Expected: 0 solves; `stale()` empty; equal `evaluate_ids`; `evaluate_feature` of each feature, `evaluate_fault_frame` of M and S and `evaluate_displacement` within `1e-8 * 1000`.
    A fields file without `M__0`, `M__1`, `M__2` (or a model saved with M stale): S and F stay stale after the load (OP5). Use the save and load helpers of the `s6_` tests of `tests/update_abutting_fault.rs`.

- [ ] T015 [US5] [M] Load a splay from the solved fields (plan D7).
  - Files: `packages/loop_model_core/src/load.rs`
  - Needs: T010, T014
  - Wave: 7
  - Done when: `cargo test --release --test update_splay_fault` and `cargo test --release` pass in `packages/loop_model_core`.
  - Context: `model_from_fields`, about line 540: `let simple = none(&e.regions) && none(&e.splays);` becomes `none(&e.regions)`. Add `splays_loaded`: each name of `e.splays` is in `fault_indices`, as `abuts_loaded` (about line 542); the fault loads only if `simple && abuts_loaded && splays_loaded` (the pass repeats until no change, as today). The doc comment of the function drops "or splay" and states the new condition. `save.rs` does not change. The load does not solve. Rules: `///` docs; clippy, fmt.

## Phase 7: Stage S6, Python references (US1, US2)

- [x] T016 [P] [US1] [M] Write the Python instruction and splay references of `an_fault_splay` (SC-001, SC-009).
  - Files: `tests/native/make_instruction_fixtures.py`, `packages/loop_model_core/tests/data/instructions/`, `tests/native/test_instruction_fixtures.py` (added in the build: the count of `FAULT_CASES`)
  - Needs: T001
  - Wave: 2
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes, `black --check tests/native/make_instruction_fixtures.py` passes, and `packages/loop_model_core/tests/data/instructions/` has `an_fault_splay__fault_a.json`, `an_fault_splay__fault_b.json` (with the key `"splay"`) and `an_fault_splay__faults.fields.npz`; `git status` shows no other changed fixture.
  - Context: Add `"an_fault_splay": ["fault_a", "fault_b"]` to `FAULT_CASES` (about line 120). New `_splay_reference(case: str, fault: str) -> list` (numpy docstring, type hints, py39): `model = _faulted_model(case)`, `builder = model[fault].builder.builders[0]`; for each `(host, region, scale)` of `builder._equality_constraints.values()`: `pts` = rows of `builder.data` with `val == 0`; `ext = host[2].evaluate_value(pts)`, `surf = host[0].evaluate_value(pts)`; `junction = ext[nanargmin(abs(surf))]`; `median = nanmedian(ext)`; `nodes` = world nodes of `builder.interpolator`; `region_nodes = flatnonzero(region(nodes))`; `values = host.evaluate_value(nodes[region_nodes]) * scale`. Each item: `{"host", "scale", "weight": EQUALITY_WEIGHT, "surface_points", "junction", "low_side": median > junction, "region_nodes", "values"}` (NaN kept; write NaN as the file format allows, `allow_nan=False` is set: use `None` for NaN and say so in the docstring).
    `build_fault_case` (about line 490) adds `"splay"` when the list is not empty. `main()` writes all names: write only the 3 new files (for example call `build(name)` for the 2 names and the fields function for the case), so other fixtures do not change.
    If the script needs a change of its fault code for `an_fault_splay`, stop and report (plan "Not verified").

- [ ] T017 [US1] [S] Test: the instructions of `fault_a` and `fault_b` of `an_fault_splay` against Python (SC-001).
  - Files: `packages/loop_model_core/tests/instructions_fault.rs`
  - Needs: T016
  - Wave: 3
  - Done when: `cargo test --release --test instructions_fault an_fault_splay` in `packages/loop_model_core` FAILS before T004 (`fault_b` is blocked), then passes after T008.
  - Context: The macro block of golden rows is in `tests/instructions_fault.rs` (search `golden_support_ex_fault_2_fault_1`); each row has the form `golden_support_ex_fault_2_fault_1, golden_ex_fault_2_fault_1: "ex_fault_2_fault_network", "fault_1";`.
    Add 2 rows in the same form: `golden_support_an_fault_splay_fault_a, golden_an_fault_splay_fault_a: "an_fault_splay", "fault_a";` and `golden_support_an_fault_splay_fault_b, golden_an_fault_splay_fault_b: "an_fault_splay", "fault_b";`. Change nothing else.

- [ ] T018 [US1] [M] Test: the splay entry, junction, region and values against Python, and the golden values of `an_fault_splay` (SC-001 to SC-004, SC-008, SC-009).
  - Files: `packages/loop_model_core/tests/golden_splay_fault.rs`
  - Needs: T007, T016
  - Wave: 3
  - Done when: `cargo test --release --test golden_splay_fault` in `packages/loop_model_core` FAILS before T004 and T008 (blocked, no entry), then passes after T010. Tolerance rule: on a failure after T010 report the numbers; do not change a tolerance.
  - Context: New file. Copy helpers of `tests/golden_abutting_fault.rs` (`options`, `v3_recipe_of`, `case_dir`, `golden`, `npz_bytes`, `npz_names`, `cell_centres`, `surface_distance`, `recipe_displacement`, `reference`, `nan_mask`, `nearest_surface_point`) and of `tests/instructions_faulted_fault.rs` (`PanicFactory`, `CaseFolder`, `engine_with_fields`, `reference_json`, `same_within`).
    SC-001: load with `an_fault_splay__faults.fields.npz` (no solve). `fault_instructions("fault_b")?.jobs[0].equality[0]` against `"splay"[0]`: host name `fault_a`, scale, weight, surface points (1e-9); `splay_junction(snapshot, entry)` against `junction`, `low_side`; region nodes (grid nodes of the `fault_b__0` job on the region side of `evaluate_fault_frame("fault_a", 2, ..)`) equal `region_nodes`; `evaluate_fault_frame("fault_a", 0, nodes) * scale` against `values` (1e-9 of the range; NaN where null). A fresh update: `report.built` has `fault_a` before `fault_b`.
    SC-002: `golden("an_fault_splay")`, `update`; for y in {700, 800}: the zero of `evaluate_fault_frame("fault_b", 0, ..)` along x in 500 to 1000 at z = 250 (bisection, as `_check_splay` in `tests/model_golden/analytic.py:534`) is within 1.0 of `500 + (y - 380) * 0.5 / (sqrt(3) / 2)`.
    SC-003: `evaluate_ids` against `ids`, leaving out points within `1e-3 *` the largest box side of a unit boundary or of `surface::fault_*__0@0.0`. SC-004: `evaluate_fault_displacement` against `displacement::fault_a` and `::fault_b` within `1e-3 *` the fault displacement, same exclusion.
    SC-009: at the region nodes of the built splay, `|S0 - 1.25 * M0| <= 1.0`. SC-008: the file runs with no Python.

## Phase 8: Finish

- [ ] T019 [Finish] [S] Record the stage status and the impact change in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T013, T015, T017, T018
  - Wave: 8
  - Done when: `git diff ROADMAP.md` shows only the change of the step 7 line and 1 new decision item.
  - Context: Step 7 line (about line 327): "7. Splay (`specs/024-native-splay-fault`, draft)." Replace it with "7. Splay fault (`specs/024-native-splay-fault`). Built on branch `feat/024-native-splay-fault`. A splay fault builds with rows that fix its surface to the main fault surface in the default region of Python, with FDI, PLI or P2. A splay blocks no fault. Only `regions` still blocks a fault (spec 026)."
    Add 1 decision item after the last item of the decisions list of the steps: "Spec 024 refines the impact rule of spec 016 FR-007: an edit of the displacement, the profile or the steps of a main fault does not solve its splay frame again." Simplified Technical English.

- [ ] T020 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/024-native-splay-fault/verification.md`
  - Needs: T019
  - Wave: 9
  - Done when: `verification.md` lists each command with its result, each FR and SC with its test, the result of the "Not verified" items of the plan, and there is no new failure against `baseline.md`.
  - Context: In `packages/loop_model_core`: `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` (also `--features parallel`); `cargo test --release` (also `--features parallel`). In `packages/loop_model_core_py`: `cargo check --all-targets`. From the root: `python3 packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`; `black --check tests/native/make_instruction_fixtures.py`; `pytest`; `pytest -m golden_slow`.
    Compare each golden test of specs 017 to 023 and 029 with `baseline.md` (expected: no change). List the tests that T003 changed, the limits of the plan "Gaps and limits" (OP1, OP3, OP6, one FR-006 sum for 2 main faults, no Python reference for PLI and P2 splays), and the answers to OP1 to OP6. Pass rule: no new failed test and no new ruff error. Say what was not run. Change no code.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T003, T005, T007, T011, T016 | 2 | 4 |
| 3 | T004, T006, T017, T018 | 1 | 3 |
| 4 | T008, T009 | 0 | 2 |
| 5 | T010, T012 | 0 | 2 |
| 6 | T013, T014 | 0 | 2 |
| 7 | T015 | 0 | 1 |
| 8 | T019 | 1 | 0 |
| 9 | T020 | 0 | 1 |

## Critical path

T001 -> T002 -> T006 -> T009 -> T012 -> T014 -> T015 -> T019 -> T020

## Dependencies

- T001 first. No task waits for an open point or another spec.
- S1 (blocked rule): T002, T003 -> T004.
- S2 (entries): T005 (field), T007 (`splay_junction`); T002, T005 -> T006; T004, T005, T006 -> T008.
- S3 (build): T006, T007 -> T009; T008, T009, T017, T018 -> T010.
- S4 (impact): T009 -> T012; T010, T011, T012 -> T013.
- S5 (load): T012 -> T014; T010, T014 -> T015.
- S6 (references): T016 -> T017; T007, T016 -> T018 (tests; they pass after T010).
- Finish: T013, T015, T017, T018 -> T019 -> T020.
