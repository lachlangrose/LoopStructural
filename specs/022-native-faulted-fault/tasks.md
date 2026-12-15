# Tasks: Build faulted faults in the Rust engine

**Input**: `specs/022-native-faulted-fault/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 013 to 021 built (branch `feat/021-native-mesh-fault-frames`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 9. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/022-native-faulted-fault`, made from
  `feat/021-native-mesh-fault-frames` after spec 021 is built (stacked specs:
  each spec branch starts from the previous spec branch). If the 022 documents
  on `docs/021-028-specs` are newer than on the build branch, take the newer
  files.
- Build commands: this repository has no cargo lock script and its `AGENTS.md`
  has no cargo rule. Use `.dev-tools/project.json`: run in the package folder
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
  From the repository root: `python3 packages/loop_common_core/tools/check_layers.py`,
  `pytest`, `ruff check LoopStructural packages`, `black --check <files>`.
- Known failures can exist on the base. The rule is "no new failure". T001
  records the base.
- The names of spec 021 (`check_shared`, `mesh_frame`, `Fault::frame:
  [SupportField; 3]`, `install_member`, `evaluate_fault_frame`,
  `UpdateReport::build_seconds`) exist on the base. If one is missing, stop and
  report: spec 021 is not built.
- Open points: OP1 to OP3 have recommended defaults (`plan.md`). No task is
  blocked. T005 records the Python facts of OP1 and OP3. If they differ from the
  defaults, or the maintainer writes a different answer in "Answers", change the
  affected task before it starts (OP1: T010; OP2 and OP3: T008).
- Tolerance rule (spec Risks): if a comparison with Python fails, do not change
  a tolerance. Measure, report the numbers and ask the maintainer.
- A task that finds a "Not verified" item of the plan to be false stops and
  reports.
- Hot files: `tests/update_faulted_fault.rs` (T009, T012, T014, T015) and
  `src/history/closure.rs` (T004, T007, T008) are chains. `src/api.rs` changes
  in T010 and T013; `src/load.rs` in T013 and T016.

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/022-native-faulted-fault/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts of `packages/loop_model_core` (also with `--features parallel`), the ruff error count, the layer check result, and the names of the failed tests of `pytest` and `pytest -m golden_slow`.
  - Context: Run in `packages/loop_model_core`: `cargo test --release`, `cargo test --release --features parallel`. From the repository root: `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, `pytest -m golden_slow`.
    Compare with `specs/021-native-mesh-fault-frames/verification.md`. Some golden values change from run to run: record names.
    Check that `packages/loop_model_core/src/instructions/frame.rs` and `settings.rs` exist and that `Fault::frame` is `[SupportField; 3]`. If not, stop and report (spec 021 is not built).
    If the Rust tests or the layer check fail, stop and report. Change no code.

## Phase 2: Stage S1, level check of "displaces" (US2, US3)

- [x] T002 [P] [US2] [M] Test: the level check, the cycle check and the refused edits (SC-008, SC-010, SC-015, FR-009, FR-013).
  - Files: `packages/loop_model_core/tests/history_displaces.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test history_displaces` in `packages/loop_model_core` FAILS before T003 (the `sc010_older_fault_` test), then passes after T003.
  - Context: New file. Version 3 recipes as text, `Model::from_recipe_str`. Copy the recipe helpers of `tests/update_fault.rs` (`fault`, `plain`, `with_keys`, `recipe_text_raw`, `with_fault_events`); add a helper that puts a unit event between 2 fault events, so the 2 faults are in 2 levels.
    `sc010_older_fault_displacing_a_younger_fault_is_an_error`: history `[units, fault_a, unit, fault_b]`, `fault_b` has `faults: [fault_a]`: `ModelError::Recipe`; `reason` contains `'fault_a'` and `'fault_b'` and "later level".
    `sc010_two_faults_of_one_level_are_accepted`: `[units, fault_a, fault_b]`, each list direction: load passes.
    `sc008_cycle_of_three_names_the_three_faults`: 3 faults of one level, A has B, B has C, C has A: 1 `Recipe` error whose `reason` has A, B and C. Also a fault with its own name in `faults`: `Recipe` error.
    `sc015_edit_that_breaks_the_level_rule_fails` and `sc015_edit_that_makes_a_cycle_fails`: after `update`, make 1 pending data edit; then `edit(Edit::AddRelationship(Relationship::FaultActs { target, fault }))` gives `Err(Recipe)`; `stale()` and the saved source text (`save` to a temporary folder) are equal before and after.
    Rules: plan D1. Do not change `src/`.

- [x] T003 [US2] [M] Add the "displaces" row to `check_levels` (plan D1).
  - Files: `packages/loop_model_core/src/history/resolve.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release --test history_displaces` and `cargo test --release` pass in `packages/loop_model_core`.
  - Context: `fn check_levels(history: &[HistoryEvent], declared: &BTreeMap<&str, &FaultEntry>, level_of: &BTreeMap<String, usize>) -> Result<(), ModelError>` (line about 996).
    After the abut and splay rows of each fault event `i` with fault `F`: for each `D` in `entry.faults`: if `level_of[D] < level_of[F]` give `history_error(i, format!("the fault '{D}' displaces the fault '{F}', which is in a later level"))`. A name with no level: no error here. Same level: no error.
    Update the doc comment: "Check that no fault abuts or splays from a fault of a later level, and that no fault displaces a fault of a later level (FR-015, spec 022 FR-009)."
    Add 2 unit tests in the `tests` module of the file with the helpers `source`, `fault_event`, `fault_feature`, `unit` of that module. Rules: `///` docs; clippy, fmt.

## Phase 3: Stage S2, closure of a fault list (US2)

- [x] T004 [P] [Found] [M] Add `history/closure.rs` with the type and a failing stub (plan D2).
  - Files: `packages/loop_model_core/src/history/closure.rs`, `packages/loop_model_core/src/history/mod.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` passes in `packages/loop_model_core`.
  - Context: `#[derive(Debug, Clone, PartialEq, Eq)] pub(crate) struct FaultClosure { pub order: Vec<String>, pub added: Vec<String> }` with the `///` docs of plan D2.
    `pub(crate) fn fault_closure(recipe: &Recipe, positions: &BTreeMap<String, usize>, list: &[String]) -> Result<FaultClosure, ModelError>`: body `todo!()`, with the `///` doc of plan D2.
    `history/mod.rs`: `pub(crate) mod closure;`. Imports: `crate::recipe::{Recipe, Feature}`, `crate::error::ModelError`, `std::collections::BTreeMap`.
    Rules: `#[allow(dead_code)]` only on the stub and the type; clippy, fmt.

- [x] T005 [P] [US1] [M] Write the version 2 and version 3 recipes and the Python instruction references of `cutting_faults` and `an_crossing_faults` (SC-001, OP1, OP3).
  - Files: `tests/native/make_faulted_fault_fixtures.py`, `tests/native/test_faulted_fault_fixtures.py`, `packages/loop_model_core/tests/data/faulted_faults/`
  - Needs: T001
  - Wave: 2
  - Done when: `pytest tests/native/test_faulted_fault_fixtures.py` passes (not skipped); each case folder has `recipe.yaml`, `recipe.v3.yaml` and one `<fault>.json` for each faulted fault. Report in the task result: the OP1 support compare, the OP3 result, and `jobs_from` of each file.
  - Context: Plan D9 has the full layout. Import helpers of `make_instruction_fixtures.py` (same folder). `cutting_faults`: `tests/fault_evaluation/models.py::build_model("cutting_faults")`, Python path (no native build), `model.update()`; faulted fault `fault_1` (`faults=[fault_0]`). `an_crossing_faults`: box 0..1000 on each axis, nelements 10000; `fault_b` vertical E-W, normal [0,1,0], slip [0,0,1], displacement 30; `fault_a` N-S, dip 60 to the east, displacement 50, `faults=[fault_b]`; foliation `strati` flat layers 300, 500, 700 (12 points each, moved by the block throws); history: `strati` units, `fault_a`, `fault_b`.
    Write `<case>/recipe.yaml` with `model.save_recipe` (inline data). Then run in `packages/loop_model_core`: `cargo run --release --example convert_recipe -- <case>/recipe.yaml <case>/recipe.v3.yaml` (full paths). If the converter fails or puts the 2 faults in 2 levels with the older one displacing, STOP and report.
    `<fault>.json`: `geometry`, `support`, `support_unfaulted` (same model, empty `faults` list), the 3 jobs (raw rows, local frame, orthogonality entries; `_native_build.make_fault_jobs`, else rows from `builder.builders[c].data` and `"jobs_from": "builder"`), `order` (names of `cutters_first(with_cutters(builder.faults))`), `restored` (3 tables after `add_data_to_interpolator`, local frame).
    OP3: `an_crossing_faults/zero_b/` with `fault_b` displacement 0 (instruction file only). Write nothing for an existing file unless `--force`.
    The test: keys and sizes; `order` of `fault_1` is `["fault_0"]`, of `fault_a` is `["fault_b"]`. Rules: numpy docstrings, type hints, py39, `black`.

- [x] T006 [US1] [M] Write the Python fault fields and the solved references of the 2 cases (SC-001 to SC-003).
  - Files: `tests/native/make_faulted_fault_fixtures.py`, `tests/native/test_faulted_fault_fixtures.py`, `packages/loop_model_core/tests/data/faulted_faults/`
  - Needs: T005
  - Wave: 3
  - Done when: `pytest tests/native/test_faulted_fault_fixtures.py` passes and each case folder has `faults.fields.npz` and `reference.npz`. Report the count of finite `ids` and of displacement values other than 0.
  - Context: Reuse the model that T005 builds (one solve for each case).
    `faults.fields.npz`: the fields of the solved Python displacing faults (`fault_0`; `fault_b`), in the solved-field format with the recipe digest of `recipe.v3.yaml`, as the spec 019 `<case>__faults.fields.npz` files (see `make_instruction_fixtures.py`).
    `reference.npz`: `model_points` = cell centres of a (20, 20, 10) grid in the model box, x slowest; `ids` = `model.evaluate_model(model_points)`; `displacement::<fault>` = `model[fault].evaluate_displacement(model_points)` for each fault (model units).
    The test: arrays exist, sizes agree, some `ids` finite, some displacement not 0. Rules: numpy docstrings, type hints, py39, `black`.

- [x] T007 [US2] [M] Test: `fault_closure` and the restore of a chain of 3 hand-made faults (FR-005, FR-021, FR-022, SC-004, SC-014 part).
  - Files: `packages/loop_model_core/src/history/closure.rs`
  - Needs: T004
  - Wave: 3
  - Done when: `cargo test --release --lib history::closure` in `packages/loop_model_core` FAILS before T008 (the stub panics), then passes after T008.
  - Context: `#[cfg(test)] mod tests` in `closure.rs`. Make a `Recipe` with `crate::history::parse_history` + `Definition::load` (see the `definition` helper in `instructions/mod.rs` tests), or build `Recipe` features in code.
    Table: chain C displaces B displaces A (A.faults = [B], B.faults = [C]): closure of `["A"]` = order `[C, B, A]`, added `[C, B]`; of `["B"]` = `[C, B]`, added `[C]`. List `[x, y]` with no relation: `[x, y]`; `[y, x]`: `[y, x]`. 2 added faults with no relation and positions 5 and 9: position 9 first. A name that is not a fault is not followed. A fault with displacement 0 in the chain is still followed. A cycle (A has B, B has A) gives `ModelError::Recipe` with "cycle of relations among". 65 faults, fault k displaces fault k-1: closure of `["f0"]` has 65 names, each one time.
    SC-004: a `FaultChain` of 3 planar faults on `StructuredGrid3D::new([0.0; 3], [11; 3], [100.0; 3])` with linear frame fields, `Region::Sign` hanging walls, `Profile` of `Profile1::Ones`, `steps: 1`, displacements 50, 30, 20; `cutters` from the closure (as chain indices). Restore 10 data points of A with `chain.restore_batch(&order, ..)`; each within `1e-6 * 50` of the point that the test computes by hand. Copy the field helper of `planar_chain` in `instructions/mod.rs` tests.

- [x] T008 [US2] [M] Implement `fault_closure` (plan D2, OP2, OP3).
  - Files: `packages/loop_model_core/src/history/closure.rs`
  - Needs: T007
  - Wave: 4
  - Done when: `cargo test --release --lib history::closure` and `cargo test --release` pass in `packages/loop_model_core`.
  - Context: Steps of plan D2: (1) the list names, each one time; (2) breadth-first through `FaultEntry::faults` of each fault of the recipe (skip a name that is not a `Feature::Fault`); (3) key `(0, k)` for list index `k`, `(1, usize::MAX - position)` for an added fault, `(1, usize::MAX)` and then the name if it has no position; (4) "a before b": `a` in `b.faults`, or `a.abuts` has `b`, or `a.splays` has `b`; (5) stable topological sort: take the smallest key with no left fault before it; none: `ModelError::Recipe { path: "model.features".into(), reason: format!("cycle of relations among {}", names.join(", ")) }`; (6) `added` = names of `order` not in `list`.
    Do not remove faults with displacement 0 (OP3). Remove the `#[allow(dead_code)]` only if a caller exists; else keep it until T010. Rules: `///` docs; clippy, fmt.

## Phase 4: Stage S3, faulted faults are not blocked; instructions (US1)

- [x] T009 [P] [US1] [M] Test: the instructions of a faulted fault and the cases that stay blocked (FR-001, FR-003, FR-007, FR-017, SC-012).
  - Files: `packages/loop_model_core/tests/update_faulted_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test update_faulted_fault s3_` in `packages/loop_model_core` FAILS before T010, then passes after T010.
  - Context: New file. Copy the helpers `options`, `engine`, `built`, `fault`, `plain`, `with_keys`, `recipe_text_raw`, `with_fault_events` of `tests/update_fault.rs`. Add `crossing()`: 2 planar faults of one level, `B` (vertical E-W, displacement 30) and `A` (N-S, dip 60, displacement 50, `faults: ["B"]`), and foliation `F` with both faults (plan D9 geometry, inline data).
    `s3_instructions_before_the_update_name_the_displacing_fault`: `fault_instructions("A")` gives `ModelError::Instructions` whose `reason` has "fault B is not built".
    `s3_instructions_after_the_update_have_the_chain_order`: after `update`, each of the 3 jobs of `fault_instructions("A")` has `order` and `vector_order` equal to `[i]` with `i` the chain index of B, and `shell.cutters == [i]`; `geometry` equals the geometry of A in the same recipe without `faults` (FR-003).
    `s3_a_faulted_fault_that_abuts_stays_blocked`, `..._splays_...`, `..._has_regions_...`, `s3_a_domain_fault_stays_blocked`: A with B in `faults` plus the link: `update` passes, `fault_instructions("A")` gives `Blocked`, `report.not_built_events` has A (SC-012).
    `s3_a_blocked_displacing_fault_blocks_the_faulted_fault`: B abuts a third fault: A is blocked too.

- [x] T010 [US1] [M] Unblock faulted faults and give their instructions the closure order (plan D3, D4, OP1).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/instructions/fault.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T008, T009, T011
  - Wave: 5
  - Done when: `cargo test --release --test update_faulted_fault s3_` and `cargo test --release` pass in `packages/loop_model_core`.
  - Context: `blocked_features`: the `own` rule of a fault is `regions`, `abuts` or `splays` not empty (no `faults`); the "both ends" rule does not use `e.faults`. Update its doc comment (plan D3).
    `fault_instructions(def: &Definition, fault: &str, index: usize, faults: Option<(&FaultChain, &[usize])>) -> Result<(FaultInstructions, usize), ModelError>`: with `Some((_, order))` each job gets `order` and `vector_order` = `order.to_vec()`, the shell `cutters` = the same. Geometry and support: no change (OP1 default; if T005 reported a Python growth, add it here with the chain). Doc text: "the cutters" for "the empty cutters".
    `Model::fault_instructions` (`api.rs`): blocked check; `fault_closure(self.recipe(), &self.history().positions, &self.fault_list(fault))?`; for each name of `order` whose recipe displacement is not 0: missing in `self.fault_indices` or in `self.stale` gives `ModelError::Instructions { feature: fault.into(), reason: format!("fault {name} is not built; call update") }`; else take its index. Call with `Some((&self.snapshot.chain, &indices))` if not empty.
    `build_native` passes `None` for now (T013 changes it). Rules: `///` docs; clippy, fmt.

- [x] T011 [P] [US1] [M] Change the spec 019 tests that use a fault `faults` list as a blocked link (plan D3).
  - Files: `packages/loop_model_core/tests/update_fault.rs`, `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/update_foliation.rs`, `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test update_fault --test instructions --test solved_fields --test update_foliation --test unconformity` passes in `packages/loop_model_core` before T010, and `cargo test --release` passes after T010.
  - Context: Places (spec 019 code): `update_fault.rs` about lines 668 and 2420; `instructions.rs` about lines 746, 804, 833; `solved_fields.rs` about line 924 (`LINKED_FAULT`); `update_foliation.rs` about line 239; `unconformity.rs` about lines 557 and 613.
    In each test whose purpose is a blocked link, replace `"faults": ["g"]` on the fault with `"abuts": [{"fault": "g", "side": 1}]` (same target). Keep each expectation. In `s3_a_fault_with_a_link_is_blocked_with_the_other_end_and_the_dependents`, remove the `{"faults": ["g"]}` row of the link list.
    If a recipe of a test then fails at load (the abut level check of spec 020: a fault abuts a fault of a later level), put the 2 fault events in one level.
    A test that is about a faulted fault, not a blocked one: do not change it; list it in the task result (T010 or T013 must change its expectation).

## Phase 5: Stage S4, build and links (US1, US2)

- [x] T012 [US1] [M] Test: the build of faulted faults, chains, queries, warnings and edges (FR-001, FR-002, FR-005, FR-006, FR-008, FR-021 to FR-024, SC-009, SC-013, SC-014).
  - Files: `packages/loop_model_core/tests/update_faulted_fault.rs`
  - Needs: T009
  - Wave: 3
  - Done when: `cargo test --release --test update_faulted_fault s4_` in `packages/loop_model_core` FAILS before T013, then passes after T013 (also with `--features parallel`).
  - Context: Use `crossing()` of the file. Tests `s4_`: `built` has B before A; `evaluate_feature("A", p)` equals the frame 0 of A read at `p` restored through B (`snapshot().chain.restore(&[iB], p, false, &free, &none)`, then `chain.faults[iA].frame[0].value`); `evaluate_fault_displacement("A", p)` equals `snapshot().chain.displacement(iA, &[p])`, and `evaluate_displacement(p)` equals B + A (FR-024); `evaluate_fault_frame("A", 1, p)` is finite inside the support.
    Chain C, B, A of one level: `built` order C, B, A; `snapshot().chain.faults[iA].cutters == [iC, iB]`. A displaced by B1 and B2 of one level: cutters of A put the later history position first (plan OP2).
    Edges: B with displacement 0: the frame of A equals the frame of A with no `faults` (within 1e-9 of the range); the data of A all outside the zone of B: A builds; an erode after A cuts A (`extents("A")` not empty).
    SC-013: a free foliation with `faults: ["A"]` gives 1 warning in `report.warnings` that contains "the fault B" and "does not name it"; the chain C, B, A with `A.faults = ["B"]` and a foliation with `faults: ["C","B","A"]` gives 0 such warnings.
    SC-014: 65 planar faults, fault k displaces fault k-1, `nelements: 500`, 1 foliation with `f0`: `update` passes; cutters of `f0` has 64 entries.
    SC-009: `crossing()` with both faults `interpolatortype` PLI, then P2: `update` passes; at 8 stated points (2 in each block, 100 m from both faults) `F` differs from the FDI result by at most `1e-2 * 80`.

- [x] T013 [US1] [M] Build faulted faults and set the cutters and the restore orders from the closure (plan D5, D6).
  - Files: `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/extents.rs`, `packages/loop_model_core/src/load.rs`
  - Needs: T010, T012, T014, T017
  - Wave: 6
  - Done when: `cargo test --release --test update_faulted_fault`, `cargo test --release --test instructions_faulted_fault` and `cargo test --release` pass in `packages/loop_model_core` (also with `--features parallel`), except the `s6_` tests (T016). A failure that needs a change outside these files: STOP and report.
  - Context: `link_faults(recipe: &Recipe, positions: &BTreeMap<String, usize>, indices: &HashMap<String, usize>, fault_indices: &HashMap<String, usize>, model: &mut ModelSnapshot) -> Result<(), ModelError>`: each non-fault feature with a slot: `Feature::order` = chain indices of `fault_closure(..).order` with displacement not 0; each fault in `fault_indices`: `Fault::cutters` = the same for its own list (`Arc::make_mut` only if it differs), and its slot feature `order` = the cutters. Callers in `api.rs` (2), `load.rs` (1), the `extents.rs` test: pass `&def.history().positions`, add `?`.
    `build_native`: (1) kept chain: a fault stays only if it stays today and each name of its closure order is already in `fault_indices`; (2) fault branch: closure, `refresh_faults(&recipe_with(&boundaries), &closure.order, ..)`, order = indices with displacement not 0, `fault_instructions(.., Some((&model.chain, &order)))` if not empty; the slot feature `order` = the order; (3) foliation branch: `list` = `closure.order`; for each `closure.added` fault with displacement not 0 push the warning `format!("feature {name}: the fault {d} displaces a fault of the list and restores the feature too; the list does not name it")`. Errors use `name_feature`. Rules: `///` docs; clippy, fmt.
  - Result (wave 6): done. `link_faults` and `fault_closure` take no `positions` (the closure follows the Python order, plan "Answers", "Closure order"). Fix rounds in the same wave, each on the file of its owner task: closure.rs (T008, approved exception), the 2 Python fixtures (T005/T006: fault_a centre off fault_b; native-job x4 fallback normal row, spec 019 FR-002 difference 2), and the crossing helpers of `update_faulted_fault.rs` (T009/T012: A centre off B, throw signs; SC-009 split into FDI/P2 and PLI, plus the jump check). The `src/instructions/fault.rs` change was reverted (FR-002 difference 2).
    - [!] `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method`: `update: NoConvergence { feature: "A__2" }` (the same with A plain). Cause: the element-size weight of the PLI orthogonal rows (spec 029-pli-orthogonal-weight; same cause as the spec 021 T018 `[!]` tests). Tolerances and stop rules not changed. FDI/P2: max difference to FDI 0.000/0.249 (tolerance 0.8); jump of F across A 43.18-43.47 (43.30 ± 0.5).

## Phase 6: Stage S5, edits and impact (US3)

- [x] T014 [US3] [M] Test: the edits of a chain, the impact report and a failed solve (FR-010 to FR-014, SC-005, SC-006, US3).
  - Files: `packages/loop_model_core/tests/update_faulted_fault.rs`
  - Needs: T012
  - Wave: 4
  - Done when: `cargo test --release --test update_faulted_fault s5_` in `packages/loop_model_core` FAILS before T013, then passes after T013. A failure after T013 that needs a code change: STOP and report (plan D7 expects no new code).
  - Context: `crossing()` after `update`. For each row, `edit(..)` returns `Impact { features }` (name, `Effect`) in build order, then `update()` gives `built`:
    data of B (`Edit::Data`): B, A, F `NewSolve`; built B, A, F (3). `Edit::Setting` of B (`regularisation`) and `GeometryUpdates` of B: same.
    `FaultDisplacement` of B: B `ExtentOnly`, A and F `NewSolve`; built A, F (2); the frame of B does not change. Same for `FaultProfile` and `FaultSteps`.
    data of A: A, F `NewSolve`; built A, F (2); B not in the impact.
    `AddRelationship(Relationship::FaultActs { target: "A", fault: "B" })` on a recipe without it, and `RemoveRelationship` of it: A and F `NewSolve`; built A, F.
    Chain C, B, A + F: data of C gives C, B, A, F.
    Failed solve: `solver_kwargs: {maxiter: 1}` and `tol: 1e-14` on A by `Edit::Setting`: `update` fails, the error text has `A__`; after it the definition (`recipe()` equal), `evaluate_feature("F", pts)`, `evaluate_ids` and `evaluate_displacement` equal the values before the edit.

## Phase 7: Stage S6, save and load (US4)

- [x] T015 [US4] [M] Test: save and load of a model with a faulted fault (FR-015, SC-007).
  - Files: `packages/loop_model_core/tests/update_faulted_fault.rs`
  - Needs: T014
  - Wave: 5
  - Done when: `cargo test --release --test update_faulted_fault s6_` in `packages/loop_model_core` FAILS before T016, then passes after T016.
  - Context: `crossing()`; `update`; `save_with_fields` to a temporary folder; load with `LoadOptions` whose factory panics. Expected: 0 solves, `stale()` empty, equal `evaluate_ids`, `evaluate_feature` of each feature and `evaluate_displacement` within `1e-8 *` the largest box side; `snapshot().chain.faults[iA].cutters == [iB]` (new indices).
    A fields file without the fields of B (remove `B__0..2` from the `.fields.npz`, or save a model where B is stale): A and F stay stale after the load.
    Use the save and load helpers of the `s6_` tests of `tests/update_fault.rs`.

- [x] T016 [US4] [M] Load a faulted fault from the solved fields (plan D8).
  - Files: `packages/loop_model_core/src/load.rs`
  - Needs: T013, T015
  - Wave: 7
  - Done when: `cargo test --release --test update_faulted_fault s6_` and `cargo test --release` pass in `packages/loop_model_core`.
  - Context: In `model_from_fields`, the fault condition `simple` keeps `none(&e.regions) && none(&e.abuts) && none(&e.splays)` and drops `none(&e.faults)`.
    A fault with a `faults` list loads only when each name of `fault_closure(recipe, &def.history().positions, faults list).order` with displacement not 0 is in `fault_indices` (the pass repeats until no change, as today). A closure error stays an error.
    `link_faults` (after T013) sets the cutters and the slot order. The load does not solve. Rules: `///` docs; clippy, fmt.

## Phase 8: Stage S7, Python references (US1)

- [x] T017 [US1] [M] Test: the instructions, the restored rows, the unit ids and the displacements of the 2 reference cases against Python (SC-001, SC-002, SC-003, SC-011, FR-018 to FR-020).
  - Files: `packages/loop_model_core/tests/instructions_faulted_fault.rs`
  - Needs: T006
  - Wave: 4
  - Done when: `cargo test --release --test instructions_faulted_fault` in `packages/loop_model_core` FAILS before T013, then passes after T013. Tolerance rule: on a failure after T013 report the numbers; do not change a tolerance.
  - Context: New file. Data in `tests/data/faulted_faults/<case>/` for `cutting_faults` (faulted `fault_1`) and `an_crossing_faults` (faulted `fault_a`).
    SC-001: copy `recipe.v3.yaml` and `faults.fields.npz` (rename to `recipe.v3.fields.npz` if the loader needs the recipe stem) to a temporary folder; load; `fault_instructions(<faulted>)`. Compare with `<fault>.json`: geometry, support, raw rows and orthogonality entries within `1e-12 * max(1, |x|)` (copy the compare helpers of `tests/instructions_fault.rs`); job `order == [0]`. Then `loop_model_core::model::restore_data::restore_data(&model.snapshot().chain, &job.frame, &job.order, &job.vector_order, &job.data, 1)` against `restored` within `1e-9 *` the largest box side. The differences of spec 019 FR-002 apply (scaled fallback row flag).
    SC-002, SC-011: from `recipe.v3.yaml` (no fields), `update`, `evaluate_ids(model_points)` against `ids`; leave out points within `1e-3 *` the largest side of a unit boundary, a cut or a fault surface (filter of `tests/update_fault.rs`).
    SC-003: `evaluate_fault_displacement(fault, model_points)` against `displacement::<fault>` within `1e-3 * |displacement|`, away from the fault surface; fail if no point is compared.

## Phase 9: Finish

- [x] T018 [Finish] [S] Record the stage status in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T003, T016
  - Wave: 8
  - Done when: `git diff ROADMAP.md` shows only the change of the step 5 line.
  - Context: Step 5 line (about line 324): "5. Faulted fault: a younger fault displaces an older one (`specs/022-native-faulted-fault`, draft)."
    Replace it with: "5. Faulted fault (`specs/022-native-faulted-fault`). Built on branch `feat/022-native-faulted-fault`. A younger fault displaces an older fault: the older fault is built from data restored through the closure of its `faults` list, with FDI, PLI or P2. An older fault that displaces a younger one is an error at load and at each edit. A foliation is restored through the closure of its list, with a warning for a fault that an explicit list does not name. Abutting faults and splays stay blocked (steps 6 and 7)."
    The decisions of FR-009 and FR-023 are already in "Decisions of 2026-12-10". Do not change them. Simplified Technical English.

- [x] T019 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/022-native-faulted-fault/verification.md`
  - Needs: T018
  - Wave: 9
  - Done when: `verification.md` lists each command with its result, each FR and SC with its test, the answers to OP1 to OP3 from T005, and there is no new failure against `baseline.md`.
  - Context: In `packages/loop_model_core`: `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` (also `--features parallel`); `cargo test --release` (also `--features parallel`). In `packages/loop_model_core_py`: `cargo check --all-targets`. From the root: `python3 packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`; `black --check tests/native/make_faulted_fault_fixtures.py tests/native/test_faulted_fault_fixtures.py`; `pytest`; `pytest -m golden_slow`.
    Compare each golden test of specs 017 to 021 with `baseline.md` (expected: no change; the closure gives the same order when no fault is added).
    List the spec 019 tests that T011 changed, the limits of the plan "Gaps and limits", and the "Not verified" items with their result. Pass rule: no new failed test and no new ruff error. Say what was not run. Change no code.
  - Result (wave 9): `verification.md` written. At `4c1fd193`: Rust 919 passed, 2 failed (OP8 and the PLI `[!]` test of T013), serial and parallel; `update_mesh_fault` 26 passed, 14 failed (the spec 021 `[!]` tests). pytest and golden_slow have the baseline failures. The end review fix `4c1fd193` changed one spec 021 test (manager decision).

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T004, T005, T009, T011 | 0 | 5 |
| 3 | T003, T006, T007, T012 | 0 | 4 |
| 4 | T008, T014, T017 | 0 | 3 |
| 5 | T010, T015 | 0 | 2 |
| 6 | T013 | 0 | 1 |
| 7 | T016 | 0 | 1 |
| 8 | T018 | 1 | 0 |
| 9 | T019 | 0 | 1 |

## Critical path

T001 -> T004 -> T007 -> T008 -> T010 -> T013 -> T016 -> T018 -> T019

## Dependencies

- T001 first. No task waits for an open point or another spec.
- S1 (level check): T002 -> T003.
- S2 (closure): T004 -> T007 -> T008.
- S3 (instructions): T009, T011 and T008 -> T010.
- S4 (build): T009 -> T012; T010, T012, T014, T017 -> T013.
- S5 (edits): T012 -> T014 (test; it passes after T013).
- S6 (save, load): T014 -> T015; T013, T015 -> T016.
- S7 (references): T005 -> T006 -> T017 (test; it passes after T013).
- Finish: T003, T016 -> T018 -> T019.
