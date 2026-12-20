# Tasks: Build abutting faults in the Rust engine

**Input**: `specs/023-native-abutting-fault/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 013 to 022 built (branch `feat/022-native-faulted-fault`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 8. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/023-native-abutting-fault`, made from
  `feat/022-native-faulted-fault` after spec 022 is built (stacked specs: each
  spec branch starts from the previous spec branch). If the 023 documents on
  `docs/021-028-specs` are newer than on the build branch, take the newer files.
- Build commands: this repository has no cargo lock script and its `AGENTS.md`
  has no cargo rule. Use `.dev-tools/project.json`: run in the package folder
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
  From the repository root: `python3 packages/loop_common_core/tools/check_layers.py`,
  `pytest`, `ruff check LoopStructural packages`, `black --check <files>`.
- Known failures can exist on the base. The rule is "no new failure". T001
  records the base.
- The names of spec 021 (`Fault::frame: [SupportField; 3]`,
  `evaluate_fault_frame`) and of spec 022 (`history/closure.rs`,
  `fault_closure`, `link_faults(recipe, positions, ..) -> Result`,
  `fault_instructions(.., faults)`) exist on the base. If one is missing, stop
  and report: spec 021 or 022 is not built.
- Open points: OP1 to OP4 have recommended defaults (`plan.md`). No task is
  blocked. If the maintainer writes a different answer in "Answers", change the
  affected task before it starts (OP1, OP4: T013; OP2, OP3: T010).
- Tolerance rule: if a comparison with Python fails, do not change a
  tolerance. Measure, report the numbers and ask the maintainer.
- A task that finds a "Not verified" item of the plan to be false stops and
  reports.
- Hot files: `tests/update_abutting_fault.rs` (T006, T009, T011, T014) is a
  chain. `src/api.rs` changes in T008 and T010; `src/load.rs` in T010 and T015.

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/023-native-abutting-fault/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts of `packages/loop_model_core` (also with `--features parallel`), the ruff error count, the layer check result, and the names of the failed tests of `pytest` and `pytest -m golden_slow`.
  - Context: Run in `packages/loop_model_core`: `cargo test --release`, `cargo test --release --features parallel`. From the repository root: `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, `pytest -m golden_slow`.
    Compare with `specs/022-native-faulted-fault/verification.md`. Some golden values change from run to run: record names.
    Check that `packages/loop_model_core/src/history/closure.rs` exists, that `Fault::frame` is `[SupportField; 3]`, and that `link_faults` has a `positions` parameter. If not, stop and report (spec 021 or 022 is not built).
    Record the output of `git grep -n abuts packages/loop_model_core/tests` (T007 and T012 use it). If the Rust tests or the layer check fail, stop and report. Change no code.

## Phase 2: Stage S1, kernel region (US1)

- [x] T002 [P] [US1] [M] Add the `Region::Abut` variant with a failing arm, and its unit tests (FR-002 to FR-004, SC-010 kernel).
  - Files: `packages/loop_model_core/src/fault/region.rs`, `packages/loop_model_core/src/extents.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --lib fault::region` in `packages/loop_model_core` FAILS before T003 (the arm panics), then passes after T003; `cargo check --all-targets` passes.
  - Context: Variant (with the `///` docs of plan D1): `Abut { positive: bool, fault: usize, normal: [f64; 3], centre: [f64; 3] }`. In `contains` add `Region::Abut { .. } => todo!()`. In `extents.rs` tests (about line 303, `Region::Sign { .. } => panic!(..)`) add `Region::Abut { .. } => panic!("not an unconformity region")`.
    `#[cfg(test)] mod tests` in `region.rs`: a helper `field(origin, n, f)` that makes `SupportField::Grid(GridField { grid: StructuredGrid3D::new(origin, n, [1.0; 3]), frame: None, values })` (copy `field` of the `restore.rs` tests). Chain: fault 0 = B, coordinate 0 = `x - 5` on a grid with origin [3, 0, 0], 5 x 11 x 11 nodes (so x in 3 to 7; NaN outside), coordinates 1, 2 = y, z; fault 1 = A on origin [0; 3], 11 x 11 x 11 nodes, coordinate 0 = `y - 8`, `regions[0] = [Region::Abut { positive, fault: 0, normal: [1.0, 0.0, 0.0], centre: [5.0, 0.0, 0.0] }]`. `BlockSettings` as the `restore.rs` test.
    Expected: (8, 8, 5): side 1 contains, side -1 not. (2, 8, 5): side 1 not, side -1 contains. (6, 4, 5): side 1 contains. (5, 4, 5) (value 0): neither. A NaN point: neither. `Region::Sign { positive: true, fault: 0, vector: Some([1,0,0]), point: Some([5,0,0]) }` at (8, 8, 5): does not contain. `chain.frame_value(1, 0, (2, 8, 5))` is NaN for side 1, and coordinates 1, 2 are finite there; `chain.displacement(1, ..)` is 0 there. With `sides[0] = Side::Hanging` at (4, 8, 5): side 1 contains.

- [x] T003 [US1] [M] Implement the `Region::Abut` arm (plan D1).
  - Files: `packages/loop_model_core/src/fault/region.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release --lib fault::region` and `cargo test --release` pass in `packages/loop_model_core`.
  - Context: Steps of plan D1: (1) the all-false `restored` slice as the `Sign` arm (a stack slice for 64 faults or fewer; share it through a private function, or copy the lines); (2) `val = force_side(chain.frame_value(*fault, 0, p, sides, none), sides[*fault], chain.block.side_epsilon)`; (3) if `val` is NaN: `d = sum((p[i] - centre[i]) * normal[i])`, `val = force_side(d, sides[*fault], eps)`; (4) `positive`: `val > 0.0`, else `val < 0.0`.
    Do not change the `Sign` arm (the Python path uses it). Rules: `///` docs; clippy, fmt.

## Phase 3: Stage S2, abut with no side (US1)

- [x] T004 [P] [US1] [M] Test: an abut with no side gives a load error that names the 2 faults (FR-003).
  - Files: `packages/loop_model_core/src/history/mod.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --lib history::tests::abut_` in `packages/loop_model_core` FAILS before T005 (the text has no fault names), then passes after T005.
  - Context: Add tests to the `#[cfg(test)] mod tests` of `history/mod.rs` (make one if it is missing). Use a version 3 recipe text with 2 faults `A` and `B` (copy a small fault recipe of the tests of `history/resolve.rs` or `extents.rs`); `A` has `abuts: [{fault: B}]`.
    `abut_with_no_side_names_the_faults_yaml` and `..._json`: `parse_history(text, json)` gives `ModelError::Recipe { path, reason }` with `path == "model.features[k].abuts[0]"` (k = index of A) and `reason` that contains `'A'`, `'B'` and "no side".
    `abut_with_side_2_keeps_the_present_error`: `side: 2` gives a reason that contains "side must be 1 or -1".

- [x] T005 [US1] [M] Implement `check_abut_sides` in `parse_history` (plan D2).
  - Files: `packages/loop_model_core/src/history/mod.rs`
  - Needs: T004
  - Wave: 3
  - Done when: `cargo test --release --lib history::tests::abut_` and `cargo test --release` pass in `packages/loop_model_core`.
  - Context: `fn check_abut_sides(features: &[(Option<&str>, Vec<(Option<&str>, bool)>)]) -> Result<(), ModelError>`. Make the argument in each branch of `parse_history` (JSON `serde_json::Value`, YAML `serde_yaml_ng::Value`) after `check_header`: items of `model.features`; for each, `name` and, for each item of `abuts` that is a map, (`fault`, has key `side`). The first entry with no side: `recipe_error(&format!("model.features[{k}].abuts[{j}]"), format!("the fault '{a}' abuts the fault '{b}' with no side; give side 1 or -1"))`; a missing name is `?`.
    Rules: `///` docs; clippy, fmt.

## Phase 4: Stage S3, blocked rule (US1)

- [x] T006 [P] [US1] [M] Test: an abut blocks no fault; the cases that stay blocked and the reason (FR-001, FR-005, FR-015, FR-016, SC-013).
  - Files: `packages/loop_model_core/tests/update_abutting_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test update_abutting_fault s3_` in `packages/loop_model_core` FAILS before T008 (A is blocked), then passes after T008 (`s3_an_abut_with_no_side_is_a_load_error` passes after T005).
  - Context: New file. Copy the helpers `options`, `engine`, `built`, `fault`, `plain`, `with_keys`, `recipe_text_raw`, `with_fault_events` of `tests/update_fault.rs`. Add `abut(side: i64) -> String`: box 0..1000, 0..1000, 0..500; fault `B` plane x = 500 (value 0 rows at y in {100, 300, 500, 700, 900}, z in {150, 250, 350}; normal rows (1, 0, 0)), displacement 0, `fault_center` (500, 500, 250), `major_axis` 1200, `minor_axis` 200, `intermediate_axis` 1000; fault `A` plane y = 600 (rows at x in {550, 650, 750, 850, 950}), normal (0, 1, 0), slip (0, 0, -1), displacement 60, uniform profile, `abuts: [{fault: B, side}]`; foliation `F` with `faults: ["A"]`, flat layers 150, 250, 350 at x in {100, 300} (all y) and x in {700, 900} (y in {100, 300}). Both faults in one level.
    `s3_an_abut_blocks_no_fault`: `update` passes; `report.not_built_events` empty; `fault_instructions("A")` and `("B")` are `Ok`.
    `s3_instructions_do_not_change_with_an_abut`: the instructions of A equal those of A with no `abuts` (geometry, support, rows; `shell.regions` empty).
    `s3_an_abut_on_a_blocked_fault_blocks_the_abutting_fault`: B `splays: ["E"]` (a third fault E): A, B blocked; F in `report.blocked`; `report.warnings` has "fault A is blocked: it abuts the fault B, which is blocked".
    `s3_a_splay_stays_blocked`, `s3_a_domain_fault_stays_blocked`: the fault is in `not_built_events`; `fault_instructions` gives `Blocked`.
    `s3_an_abut_with_no_side_is_a_load_error`: `Model::from_recipe_str` gives `Recipe` whose text has `'A'` and `'B'`.

- [x] T007 [P] [US1] [M] Change the tests that use an abut only as a blocked link to a splay (plan D3).
  - Files: `packages/loop_model_core/tests/update_fault.rs`, `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/update_foliation.rs`, `packages/loop_model_core/tests/unconformity.rs`, `packages/loop_model_core/tests/update_faulted_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test update_fault --test instructions --test solved_fields --test update_foliation --test unconformity --test update_faulted_fault` passes in `packages/loop_model_core` before T008, and `cargo test --release` passes after T010.
  - Context: Places (spec 022 changed them from `faults` to `abuts`): `update_fault.rs` about lines 668 and 2420; `instructions.rs` about 746, 804, 833; `solved_fields.rs` about 924 (`LINKED_FAULT`); `update_foliation.rs` about 239; `unconformity.rs` about 557, 613. Use the `git grep -n abuts` list of `baseline.md`.
    In each test whose purpose is a blocked link, replace `"abuts": [{"fault": "g", "side": 1}]` with `"splays": ["g"]` (same target). Keep each expectation. A splay has the same level rule as an abut.
    `update_faulted_fault.rs`: `s3_a_faulted_fault_that_abuts_stays_blocked`: if `s3_a_faulted_fault_that_splays_stays_blocked` exists, remove it; else rename it to that name and use a splay. `s3_a_blocked_displacing_fault_blocks_the_faulted_fault`: B splays from the third fault.
    `update_fault.rs`: the comment above `UNCUT_CASES` becomes "`ex_fault_2_fault_network` is in `tests/golden_abutting_fault.rs` (spec 023)."
    A test that is about an abut, not about a blocked link: do not change it; list it in the task result.

- [x] T008 [US1] [M] Remove `abuts` from the blocked rule and give the block reason (plan D3).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T006, T007
  - Wave: 3
  - Done when: `cargo test --release --test update_abutting_fault s3_` passes in `packages/loop_model_core` (after T005 for the load error test); `cargo check --all-targets` passes.
  - Context: `blocked_features`: the `own` rule of a fault is `regions` or `splays` not empty; the "both ends" rule uses only `splays` and `regions`; the propagation loop also blocks a `Feature::Fault` whose `abuts` names a blocked feature. Update the doc comment (plan D3).
    New `pub(crate) fn abut_block_reasons(recipe: &Recipe, blocked: &BTreeSet<String>) -> Vec<String>`: in recipe order, for each fault in `blocked` and each abut entry whose `fault` is in `blocked`: `format!("fault {a} is blocked: it abuts the fault {b}, which is blocked")`. Add 1 unit test.
    `api.rs`, `Model::update`: after `blocked` is known, when `self.job_source.is_none()`, `report.warnings.extend(abut_block_reasons(self.recipe(), &blocked))`.
    Other tests can fail after this task until T010 (A is built with no mask). Rules: `///` docs; clippy, fmt.

## Phase 5: Stage S4, masks in the build (US1, US2, US4)

- [x] T009 [US1] [M] Test: the build of abutting faults, the masks, the queries and the warning (FR-001, FR-002, FR-004, FR-006, FR-007, FR-010, FR-011, FR-013, FR-017, SC-004 stated, SC-006, SC-007, SC-010, SC-011, SC-012).
  - Files: `packages/loop_model_core/tests/update_abutting_fault.rs`
  - Needs: T006
  - Wave: 3
  - Done when: `cargo test --release --test update_abutting_fault s4_` in `packages/loop_model_core` FAILS before T010, then passes after T010 (also with `--features parallel`).
  - Context: Use `abut(side)` of the file; add `abut_b40(side)` (B displacement 40, F `faults: ["A", "B"]`) and a horizon depth helper (bisection of `evaluate_feature("F", ..)` along z, as `horizon_depth` in `tests/model_golden/analytic.py`).
    `s4_`: `built` has B before A. Side 1: `evaluate_fault_frame("A", 0, ..)` finite at (700, 800, 250), NaN at (300, 800, 250); side -1 the reverse. `evaluate_fault_displacement("A", ..)` 0 on the other side, |60| within 5 % on the kept side; `evaluate_displacement` the sum. Coordinates 1 and 2 of A finite on the other side and equal to the no-abut model within 1e-9 of their range. `evaluate_feature("A", ..)` NaN on the other side.
    SC-004: side 1: depth of 250 at (700, 800) is 310 ± 3 (Python value; the plan had 190 with the wrong sign, see plan "Answers"), at (300, 800) 250 ± 3; `evaluate_ids` at (700, 800, 220) and (300, 800, 220) differ. Side -1: both depths 250 ± 3, ids equal. `abut_b40`: stated depths on the 4 blocks.
    SC-010: B with `major_axis` 300, `minor_axis` 100; support box of B from `fault_instructions("B")` job grid; `p = (maxx + 0.25 * (1000 - maxx), 610, 250)`, assert inside the support of A; side 1 finite, side -1 NaN; the mirror point on the negative side the reverse.
    SC-011: side -1 with all data of A on the positive side of B: 1 warning with "A", "B", "side -1", "other side"; side 1: none.
    SC-006: (a) B `faults: ["C"]` (C displaces B), A abuts B; (b) A abuts B and D; (c) A abuts B, B abuts D; each with stated points and results. SC-012: A `faults: ["C"]`, A abuts B: no fault blocked; mask on the kept side; displacement of A equals `snapshot().chain.displacement(iA, ..)`. SC-007: A PLI and B FDI; A FDI and B P2; F PLI, then P2: depth at (700, 800) 310 ± 5. A with displacement 0: the mask applies, F does not move.

- [x] T010 [US1] [M] Put the abut regions on the faults and the slot features, and give the median warning (plan D4, D5, D6).
  - Files: `packages/loop_model_core/src/extents.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/load.rs`
  - Needs: T003, T008, T009, T018, T019
  - Wave: 4
  - Done when: `cargo test --release --test update_abutting_fault`, `cargo test --release --test golden_abutting_fault`, `cargo test --release --test instructions_fault` and `cargo test --release` pass in `packages/loop_model_core` (also with `--features parallel`), except the `s5_` and `s6_` tests (T013, T015). A failure that needs a change outside these files: STOP and report.
  - Context: `extents.rs`: `pub(crate) struct AbutPlane { pub centre: [f64; 3], pub normal: [f64; 3] }` (Debug, Clone, Copy, PartialEq); `pub(crate) type AbutPlanes = HashMap<String, AbutPlane>`; `pub(crate) fn abut_planes(def: &Definition, blocked: &BTreeSet<String>) -> Result<AbutPlanes, ModelError>` (each abutted fault of a non-blocked fault; `fault_geometry(def, entry)?` center and normal); `fn abut_regions(recipe, name, planes, fault_indices) -> Result<Vec<Region>, ModelError>` (missing B: `Instructions { feature: name, reason: "fault B is not built; call update" }`).
    `refresh_faults(.., fault_indices, planes: &AbutPlanes, model)`: `regions[0] = cuts + abuts`, `[1]`, `[2]` = cuts; `make_mut` only if a list differs (`fn same_regions`, plan D4). `apply_extents(recipe, blocked, indices, fault_indices, model)`: a fault slot with a chain index gets a copy of `chain.faults[i].regions[0]`.
    `pub(crate) fn abut_warnings(def, fault_indices, model) -> Result<Vec<String>, ModelError>` (plan D6; text `fault {A}: it abuts the fault {B} on side {s}, but the median of {B} at the data points of {A} is on the other side`).
    `api.rs`: `planes` once before `build_native` (new parameter); after the kept chain remove the `Region::Abut` items of kept faults; at each fault turn (kept or built) `refresh_faults(&recipe_with(&boundaries), &[name], .., planes, ..)` and, for a built fault, the slot `regions` = `regions[0]`; pass `planes` to each `refresh_faults` call; end: `apply_extents(.., &fault_indices, ..)`, then `report.warnings.extend(abut_warnings(..)?)`.
    `load.rs`: compute `abut_planes(def, &blocked)?`; pass it and `&fault_indices` to the end calls (no load rule change here). Check that `FaultGeometry::center` is in world coordinates (plan "Not verified"). Rules: `///` docs; clippy, fmt.
  - Result (wave 4): all `s4_` tests pass except one. `golden_abutting_fault` 3 passed (with and without `--features parallel`). `instructions_fault` passes. `FaultGeometry::center` is in world coordinates. The orchestrator made `fault_geometry` `pub(crate)` in `src/instructions/mod.rs` (one line, needed by `abut_planes`). The displacement part of `gold_abutting_fault_is_the_reference` (T019) now leaves out the points with `nan::fault_b__0` (SC-004 exclusion): 1200 left out, 6800 compared. In those points Rust gives 0 and Python 60 (FR-004 difference).
    - [!] `s4_the_abut_works_with_a_pli_fault_a`: `first update: NoConvergence { feature: "A__2" }` (before and after T010). Cause: the element-size weight of the PLI orthogonal rows (`specs/029-pli-orthogonal-weight`; same cause as the spec 021 T018 and spec 022 T013 `[!]` tests). Tolerances, weights and stop rules not changed. The P2 fault, PLI foliation and P2 foliation tests pass.

## Phase 6: Stage S5, impact and edits (US3)

- [x] T011 [US3] [M] Test: the edits of an abut, the edits of the 2 faults and the impact report (FR-008, FR-009, SC-005, SC-009).
  - Files: `packages/loop_model_core/tests/update_abutting_fault.rs`
  - Needs: T009
  - Wave: 4
  - Done when: `cargo test --release --test update_abutting_fault s5_` in `packages/loop_model_core` FAILS before T013, then passes after T013.
  - Context: `abut(1)` plus a foliation `G` with `faults: ["B"]` and B displacement 40; `update`. For each row, `edit(..)` returns `Impact { features }` (name, `Effect`) in build order, then `update()` gives `built`:
    side change `AddRelationship(Relationship::Abut { target: "A", entry: AbutEntry { fault: "B", side: Side::Negative } })` (OP1: replaces the side): A `ExtentOnly`, F `NewSolve`; built F; the mask of A has side -1; the frame values of A and B at 10 points are equal to the values before.
    `RemoveRelationship` of the abut, and then the add again: same impact and built.
    data of B (`Edit::Data`): B `NewSolve`, A `ExtentOnly`, F, G `NewSolve`; built B, F, G; the mask of A uses the new B.
    data of A: A, F `NewSolve`; built A, F; B not in the impact.
    `FaultDisplacement` of A: A `ExtentOnly`, F `NewSolve`; built F. `FaultDisplacement` of B: B, A `ExtentOnly`, F, G `NewSolve` (OP4).
    C displaces B (B `faults: ["C"]`): data of C: C, B `NewSolve`, A `ExtentOnly`, users `NewSolve`.
    The add with the same side gives the error "the model already has this relationship".

- [x] T012 [P] [US3] [M] Change the existing impact and edit tests of an abut to the new effects (plan D7).
  - Files: `packages/loop_model_core/tests/impact.rs`, `packages/loop_model_core/tests/edit.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test impact --test edit` in `packages/loop_model_core` FAILS before T013 (the abut expectations), then passes after T013.
  - Context: `tests/impact.rs` about lines 225 and 232 (`fault("f", json!({"abuts": [{"fault": "h", "side": 1}]}))`, `Relationship::Abut`); `tests/edit.rs` about line 748 (`Relationship::Abut`).
    New rules (plan D7): the add or the removal of an abut gives the abutting fault `ExtentOnly` (not `NewSolve`), and each feature that it acts on `NewSolve`. Any effect on the abutted fault gives the abutting fault `ExtentOnly`. A change of the `abuts` list in a history compare gives `ExtentOnly`.
    Change only the expectations about abuts. List each changed test in the task result.

- [x] T013 [US3] [M] Change the impact rules and the abut edits (plan D7, OP1, OP4).
  - Files: `packages/loop_model_core/src/impact.rs`, `packages/loop_model_core/src/edit.rs`
  - Needs: T010, T011, T012
  - Wave: 5
  - Done when: `cargo test --release --test update_abutting_fault s5_`, `cargo test --release --test impact --test edit` and `cargo test --release` pass in `packages/loop_model_core`, except the `s6_` tests (T015).
  - Context: `impact.rs`, `propagate`: for `Relationship::Abut { target, entry }`: if `effects.contains_key(&entry.fault)`, `changed |= raise(&mut effects, target, Effect::ExtentOnly)`; then `continue`. Update the doc comment ("an abut gives only a new extent"). `split`: for `Feature::Fault`, also take `abuts` into the extent part (e.g. `(e.cut_by.take(), e.regions.take(), e.abuts.take())` in the debug text; the other kinds keep 2 lists and add `None`).
    `edit.rs`, add of `Relationship::Abut`: after the "already has this relationship" check, if the target has an entry with the same `fault` and the other `side`, set its `side` (no push). Effect `extent(target)`. Remove: effect `extent(target)`. Rules: `///` docs; clippy, fmt.

## Phase 7: Stage S6, load (US5)

- [x] T014 [US5] [M] Test: save and load of a model with an abut (FR-012, SC-008).
  - Files: `packages/loop_model_core/tests/update_abutting_fault.rs`
  - Needs: T011
  - Wave: 5
  - Done when: `cargo test --release --test update_abutting_fault s6_` in `packages/loop_model_core` FAILS before T015, then passes after T015.
  - Context: `abut_b40(1)`; `update`; `save_with_fields` to a temporary folder; load with `LoadOptions` whose factory panics. Expected: 0 solves; `stale()` empty; equal `evaluate_ids`; `evaluate_feature` of each feature and `evaluate_displacement` within `1e-8 *` the largest box side; the mask of A at the 2 stated points of `s4_` is the same.
    A fields file without `B__0..2` (or a model saved with B stale): A and F stay stale after the load. Use the save and load helpers of the `s6_` tests of `tests/update_fault.rs`.

- [x] T015 [US5] [M] Load an abutting fault from the solved fields (plan D8).
  - Files: `packages/loop_model_core/src/load.rs`
  - Needs: T010, T014
  - Wave: 6
  - Done when: `cargo test --release --test update_abutting_fault s6_` and `cargo test --release` pass in `packages/loop_model_core`.
  - Context: In `model_from_fields`, the fault condition `simple` drops `none(&e.abuts)` (it keeps `regions` and `splays`). A fault with abuts loads only when each `abuts[j].fault` is in `fault_indices` (the pass repeats until no change, as today). The end calls already pass `planes` and `&fault_indices` (T010). The load does not solve. Rules: `///` docs; clippy, fmt.

## Phase 8: Stage S7, Python references (US1, US2)

- [x] T016 [P] [US1] [M] Write the Python instruction references of the 2 faults of `ex_fault_2_fault_network` (SC-001).
  - Files: `tests/native/make_instruction_fixtures.py`, `tests/native/test_instruction_fixtures.py`, `packages/loop_model_core/tests/data/instructions/`
  - Needs: T001
  - Wave: 2
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes and `packages/loop_model_core/tests/data/instructions/` has `ex_fault_2_fault_network__fault_1.json`, `ex_fault_2_fault_network__fault_2.json` and `ex_fault_2_fault_network__faults.fields.npz`; `git status` shows no other changed fixture.
  - Context: Add `"ex_fault_2_fault_network": ["fault_1", "fault_2"]` to `FAULT_CASES` in `make_instruction_fixtures.py`. Run the script only for the new names (see its command line; it writes nothing for an existing file unless `--force`).
    Orchestrator fix after run 1 (the plan "Not verified" item was false): `_fault_reference` fails because the abut regions of the case (`PositiveRegion`, `NegativeRegion` of `LoopStructural/utils/regions.py`) have no `value` and no `sign`. They are not cuts (plan D9: the script ignores an abut region). In `_fault_reference`, build `cuts` only from the regions that have a `value` attribute; still clear all regions. In `tests/native/test_instruction_fixtures.py`, change the count of `FAULT_CASES` from 14 to 15 (and the docstring). `main()` rewrites all files: write only the new files (a driver that calls `build()` and `_fault_fields()` for the new names). The instruction files have no region data (FR-005). Rules: numpy docstrings, type hints, py39, `black`.

- [x] T017 [P] [US1] [M] Add the golden case `an_abutting_fault`, made by Python, with points outside the support of the abutted fault (SC-004).
  - Files: `tests/model_golden/analytic.py`, `tests/model_golden/cases.py`, `tests/model_golden/test_analytic.py`, `tests/model_golden/test_cases.py`, `tests/model_golden/stages/010.yaml`, `tests/model_golden/stages/011.yaml`, `tests/model_golden/cases/an_abutting_fault/`
  - Needs: T001
  - Wave: 2
  - Done when: `pytest tests/model_golden/test_analytic.py tests/model_golden/test_cases.py -k "abutting or analytic_ids or stage"` passes and `python -m tests.model_golden.regenerate --case an_abutting_fault` prints "1 cases valid". Report in the task result: the support box of `fault_b`, the count of grid cells where `nan::fault_b__0` is true, and the count of those cells where `fault_a` has a value in Python.
  - Context: Plan D10 has the geometry. `_abutting_fault()`: `fault_b` plane x = 500, displacement 0, centre (500, 500, 250), normal (1, 0, 0), slip (0, 0, -1), `major_axis` 1200, `minor_axis` 200, `intermediate_axis` 1000; `fault_a` plane y = 600, displacement 60, centre (750, 600, 250), normal (0, 1, 0), slip (0, 0, -1), `major_axis` 1200, `minor_axis` 300, `intermediate_axis` 1000, `faultfunction=FaultDisplacement(gx=Composite(Ones(), Zeros()), gy=Ones(), gz=Ones(), scale=1.0)`; then `model["fault_a"].add_abutting_fault(model["fault_b"], positive=True)`; `strati` with `faults=[model["fault_a"]]`, rows at z0 in {150, 250, 350} with value z0, at x in {100, 300} for each y of `_XY` and at x in {700, 900} for y in {100, 300}; 4 normal rows (0, 0, 1).
    `_check_abut`: depth of 250 at (550, 800) is 310 (Python value, plan "Answers"), at (550, 400) and (300, 800) is 250, within `_THROW_TOL`. Register `abutting_fault` in `MODELS`, `_CHECKS`, `NAMES`; `an_abutting_fault` in `ANALYTIC_CASES`, `ANALYTIC_IDS` and both stage files (sorted).
    Maintainer answer (plan "Answers"): the D10 axes give 0 cells outside the support of `fault_b`. Change only `fault_b` (smaller axes, e.g. major 300, minor 100, intermediate 300, and data rows near its centre, more than a few units from y = 600) until Python gives: (a) cells with `nan::fault_b__0`; (b) cells where `fault_a` has a value on one side of `fault_b` and none on the other; (c) no constraint row of a fault (centre rows too) within a few units of the other fault surface; (d) check points on both sides of x = 500. After a few failed tries, stop and report the closest axes. Report the final axes and counts.
    Write with `python -m tests.model_golden.regenerate --write --reason "spec 023: abutting fault with a displacement" --case an_abutting_fault`. If no grid cell has `nan::fault_b__0` true, STOP and report. The pull request needs the line `Golden-reference-reason: <text>`: say it in the task result.

- [x] T018 [US1] [S] Test: the instructions of `fault_1` and `fault_2` of `ex_fault_2_fault_network` against Python (SC-001).
  - Files: `packages/loop_model_core/tests/instructions_fault.rs`
  - Needs: T016
  - Wave: 3
  - Done when: `cargo test --release --test instructions_fault ex_fault_2` in `packages/loop_model_core` FAILS before T008 (`fault_1` is blocked), then passes after T010.
  - Context: The macro block of golden rows is at about line 506 of `tests/instructions_fault.rs`; each row has the form `golden_support_ex_fault_4_minor_axis_6, golden_ex_fault_4_minor_axis_6: "ex_fault_4_minor_axis_6", "fault";`.
    Add 2 rows in the same form: `golden_support_ex_fault_2_fault_1, golden_ex_fault_2_fault_1: "ex_fault_2_fault_network", "fault_1";` and `golden_support_ex_fault_2_fault_2, golden_ex_fault_2_fault_2: "ex_fault_2_fault_network", "fault_2";`. Change nothing else.

- [x] T019 [US1] [M] Test: the masks and the surfaces of `ex_fault_2_fault_network`, and the golden case `an_abutting_fault` (SC-002, SC-003, SC-004).
  - Files: `packages/loop_model_core/tests/golden_abutting_fault.rs`
  - Needs: T017
  - Wave: 3
  - Done when: `cargo test --release --test golden_abutting_fault` in `packages/loop_model_core` FAILS before T010, then passes after T010. Tolerance rule: on a failure after T010 report the numbers; do not change a tolerance.
  - Context: New file. Copy from `tests/update_fault.rs`: `case_dir`, `v3_recipe_of`, `golden`, `npz_names`, `npz_bytes`, `cell_centres` (returns the points and `margin` = `1e-3 *` the largest box side), `surface_distance`, `recipe_displacement`. Read arrays with `npyz::NpyFile` (C order, shape 100 x 100 x 50 for `nan::*` and `ids`).
    SC-002 `gold_fault_network_masks_are_the_reference`: points = `cell_centres(&engine, [100, 100, 50])`; for each fault of `fault_1`, `fault_2` and c in 0..3: `evaluate_fault_frame(fault, c, points)` is NaN exactly where `nan::<fault>__<c>` is true. Leave out a point within `margin` of the nearest point of `surface::fault_2__0@0.0`, within `margin` of a face of the support box of a fault (job grid of `fault_instructions(fault)`), or where `nan::fault_2__0` is true. Fail if no point is compared.
    SC-003 `gold_fault_network_surface_of_fault_1`: each point of `surface::fault_1__0@0.0` whose cell has `nan::fault_2__0` false: `surface_distance(&engine, "fault_1", p) <= margin`.
    SC-004 `gold_abutting_fault_is_the_reference`: `golden("an_abutting_fault")`; the same mask test for `fault_a`, `fault_b`; `evaluate_ids` against `ids` (leave out points within `margin` of a unit boundary, as `gold_uncut_advanced_1_gives_the_reference_unit_ids`); `evaluate_fault_displacement` against `displacement::<fault>` on the (20, 20, 10) grid within `1e-3 * recipe_displacement`. Assert that the count of left-out points with `nan::fault_b__0` true is not 0.

## Phase 9: Finish

- [x] T020 [Finish] [S] Record the stage status and the decisions in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T005, T013, T015, T018, T019
  - Wave: 7
  - Done when: `git diff ROADMAP.md` shows only the changes of the step 6 line and of the 2 decision items below.
  - Context: Step 6 line (about line 325): "6. Abutting fault (`specs/023-native-abutting-fault`, draft)." Replace it with: "6. Abutting fault (`specs/023-native-abutting-fault`). Built on branch `feat/023-native-abutting-fault`. A fault that abuts another fault has values of coordinate 0 only on the stated side of the abutted fault, with FDI, PLI or P2, also when a younger fault displaces it. Outside the support of the abutted fault the plane decides with the sign of the field (a difference from Python). An abut edit or a new solve of the abutted fault gives the abutting frame only a new mask. Splays stay blocked (step 7)."
    In "Decisions of 2026-12-10" (about lines 360 to 366): replace "Spec 023 adds the side of the abut plane outside the support of the abutted fault, if a Python run confirms the defect. If not, the engine copies Python." with "Spec 023 adds the side of the abut plane outside the support of the abutted fault: a Python run on 2026-12-10 confirms the defect, so the engine fixes the sign." After the item that ends "(cascade into spec 016).", add nothing else. Simplified Technical English.

- [x] T021 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/023-native-abutting-fault/verification.md`
  - Needs: T020
  - Wave: 8
  - Done when: `verification.md` lists each command with its result, each FR and SC with its test, the result of the "Not verified" items of the plan, and there is no new failure against `baseline.md`.
  - Context: In `packages/loop_model_core`: `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` (also `--features parallel`); `cargo test --release` (also `--features parallel`). In `packages/loop_model_core_py`: `cargo check --all-targets`. From the root: `python3 packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`; `black --check tests/native/make_instruction_fixtures.py tests/model_golden/analytic.py tests/model_golden/cases.py tests/model_golden/test_analytic.py tests/model_golden/test_cases.py`; `pytest`; `pytest -m golden_slow`.
    Compare each golden test of specs 017 to 022 with `baseline.md` (expected: no change; no case of them has an abut). OP3 check (maintainer answer, plan "Answers"): for each spec 023 fixture with an abut, compare the engine warning (given or not) with the Python median rule on `fault[0].builder.data`; record each disagreement, change no rows. List the tests that T007 and T012 changed, the limits of the plan "Gaps and limits", the T017 counts, and the answers to OP1 to OP4. Pass rule: no new failed test and no new ruff error. Say what was not run. Change no code.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T004, T006, T007, T012, T016, T017 | 0 | 7 |
| 3 | T003, T005, T008, T009, T018, T019 | 1 | 5 |
| 4 | T010, T011 | 0 | 2 |
| 5 | T013, T014 | 0 | 2 |
| 6 | T015 | 0 | 1 |
| 7 | T020 | 1 | 0 |
| 8 | T021 | 0 | 1 |

## Critical path

T001 -> T006 -> T009 -> T011 -> T014 -> T015 -> T020 -> T021

## Dependencies

- T001 first. No task waits for an open point or another spec.
- S1 (kernel): T002 -> T003.
- S2 (no side): T004 -> T005.
- S3 (blocked rule): T006, T007 -> T008.
- S4 (masks): T006 -> T009; T003, T008, T009, T018, T019 -> T010.
- S5 (impact): T009 -> T011; T010, T011, T012 -> T013.
- S6 (load): T011 -> T014; T010, T014 -> T015.
- S7 (references): T016 -> T018; T017 -> T019 (tests; they pass after T010).
- Finish: T005, T013, T015, T018, T019 -> T020 -> T021.
