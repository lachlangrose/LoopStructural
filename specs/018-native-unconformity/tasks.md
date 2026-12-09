# Tasks: Build unconformities in the Rust engine

**Input**: `specs/018-native-unconformity/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 016 and 017 built on the base branch

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 13. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Base branch: do NOT use the default `git worktree add` of the orchestrator.
  Start `feat/018-native-unconformity` from the branch `docs/018-019-specs`.
  That branch has the 018 documents and sits on `feat/017-native-foliation-build`
  (pull request 16). The 018 documents must be committed on it first.
- Build commands: as in `.dev-tools/project.json`. For `loop_model_core`, run in
  `packages/loop_model_core`: `cargo check --all-targets`,
  `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. For `loop_model_core_py`:
  `cargo check --all-targets`. No cargo lock script (`lock: none`): run one
  cargo command at a time. From the repository root:
  `python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
  `ruff check LoopStructural packages`.
- Known failures can exist on the base
  (`specs/017-native-foliation-build/verification.md`). The rule is "no new
  failure". T001 records the base.
- Open points: OP1 to OP4 are accepted (`plan.md`, "Answers").
- T002 and T003 check "Not verified" items of the plan. If one is false, its
  task stops and reports: do not continue with the tasks that need it.
- Hot files: `src/api.rs` is a chain (T005, T011, T015). The new test file
  `tests/unconformity.rs` is a chain (T003, T008, T012, T013, T014, T016).
- In waves 8 and 9, one task edits `tests/unconformity.rs` while the other task
  compiles it. Run the `Done when` of the other task again after both finish.
- All Rust paths in a `Context` are under `packages/loop_model_core/`, if the
  path does not say otherwise.

## Phase 1: Setup and checks of the assumptions

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/018-native-unconformity/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts, the ruff error count, the layer check result and the names of the failed tests of `pytest` and `pytest -m golden_slow`.
  - Context: Run from the repository root: `cargo test --workspace --release`, `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, `pytest -m golden_slow`.
    Compare with `specs/017-native-foliation-build/verification.md`. Some golden values change from run to run: record names.
    If the Rust tests or the layer check fail, stop and report. Change no code.

- [x] T002 [P] [Setup] [M] Write the 7 reference jobs with their cuts from Python (SC-001).
  - Files: `tests/native/make_instruction_fixtures.py`, `tests/native/test_instruction_fixtures.py`, `packages/loop_model_core/tests/data/instructions/`
  - Needs: T001
  - Wave: 2
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes (the new files do not skip), there are 7 new JSON files and the 6 old job files do not change. If `make_job` fails after `regions.clear()`, STOP and report.
  - Context: Add `CUT_CASES = {"an_erosional_unconformity": ("upper", "lower"), "ex_basic_4_multiple_groups": ("strati2", "strati"), "ex_basic_5_using_stratigraphic_column": ("strati2", "strati"), "ex_advanced_1_map_processor": ("supergroup_0",)}`. Do not change `CASES` (a test asserts 6 items).
    `NAMES` adds `<case>__<feature>`. For these: load the model as `build_case` does, add the key `cuts` = `[{"source": r.parent.name, "value": r.value, "keep": "below" if r.sign else "above"} for r in feature.regions]` (keep the order), then `feature.regions.clear()`, then make the job. Solve nothing.
    The other keys are those of `build_case`; `feature` stays a key. The `strati` files are about 1.5 MB each.
    The native packages can be necessary: `maturin develop --release -m packages/loop_*_core_py/Cargo.toml` (see `.github/workflows/native.yml`).
    Rules: numpy docstrings, type hints, py39, `black` (line length 100, no string normalization).

- [x] T003 [P] [Setup] [M] Check that the Rust solve of the base `strati2` converges in `ex_basic_4` and `ex_basic_5`.
  - Files: `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test unconformity probe_` in `packages/loop_model_core` passes. If a solve does not converge or `update` fails, STOP and report. Change no source file.
  - Context: This is a check, not a test-first task. Test names start with `probe_`. First line `#![cfg(feature = "recipe")]`.
    Cases: `../../tests/model_golden/cases/{ex_basic_4_multiple_groups,ex_basic_5_using_stratigraphic_column}/recipe.yaml`, loaded with `Engine::from_recipe_file(path, Arc::new(loop_interpolation_core::StandardFactory), LoadOptions { solved_fields: false, threads: 1 })`.
    Today `strati2` is blocked (it is a base). So first remove its relations with `engine.edit(Edit::RemoveRelationship(..))`: `Relationship::Cut { target: "strati", entry: CutEntry { feature: "strati2", keep: Keep::Below, value: 1.0 } }` and `Relationship::UnconformityBase { feature: "strati2", value: 1.0, kind: UnconformityType::Erosional }`.
    The job of a feature holds no region, so the solve is the same as with the cut.
    `engine.update()` must succeed, `report.built` has `strati2`, and each `report.reports[..].converged` is true.

## Phase 2: Foundation

- [x] T004 [Found] [M] Make `Region::Unconformity` hold a field of any support (plan D1, FR-003).
  - Files: `packages/loop_model_core/src/fault/region.rs`, `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core_py/src/lib.rs`, `packages/loop_model_core/tests/model_eval.rs`, `packages/loop_model_core/tests/fault_restore.rs`, `packages/loop_model_core/tests/model_build.rs`
  - Needs: T003
  - Wave: 3
  - Done when: `cargo test --release` in `packages/loop_model_core` and `cargo check --all-targets` in `packages/loop_model_core_py` pass, with no change of an expected value in a test.
  - Context: `Region::Unconformity { field: std::sync::Arc<SupportField>, faults: Vec<usize>, value: f64, sign: bool }` (`field` was `GridField`; `SupportField` is in `src/mesh/field.rs`). `contains` calls `FieldEval::value` on the field. `sign` true keeps `v <= value`, false keeps `v >= value`; a NaN `v` is outside for both.
    `model/build.rs` own-field fill (near line 1052): fill only when the field is `SupportField::Grid` with empty `values`; the new value is `Arc::new(SupportField::Grid(grid_field.clone()))`.
    `loop_model_core_py/src/lib.rs`, `parse_region`: `Arc::new(SupportField::Grid(parse_grid_with(ctx, &g, has)?))`. No change of Python behaviour.
    Tests: the same wrap; `model_build.rs` `own_unconformity_region_reads_the_new_field_and_others_stay` matches `SupportField::Grid` to read the values.
    Rules: `///` docs; clippy, fmt.

- [ ] T005 [Found] [M] Add the `Extent` and `Disagreement` types, the new report field and stubs (plan D2, D5).
  - Files: `packages/loop_model_core/src/extents.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/groups.rs`, `packages/loop_model_core/src/lib.rs`
  - Needs: T004
  - Wave: 4
  - Done when: `cargo test --release` in `packages/loop_model_core` passes (no behaviour change).
  - Context: `extents.rs` (feature `recipe`): `#[derive(Debug, Clone, PartialEq)] pub struct Extent { pub source: String, pub value: f64, pub keep: Keep }` (`Keep` is in `crate::recipe`); `pub(crate) fn extents_of(recipe: &Recipe, feature: &str) -> Vec<Extent>`; `pub(crate) fn apply_extents(recipe: &Recipe, blocked: &BTreeSet<String>, indices: &HashMap<String, usize>, model: &mut Model) -> Vec<String>`.
    `Engine::extents`: `pub fn extents(&self, feature: &str) -> Result<Vec<Extent>, ModelError>`.
    `api.rs`, OUTSIDE `mod engine` (it compiles with no `recipe` feature, use no recipe type): `#[derive(Debug, Clone, PartialEq)] pub struct Disagreement { pub marker: String, pub onlap: bool, pub feature: String }`, each field with a doc. `UpdateReport` adds `pub disagreements: Vec<Disagreement>` (empty for now).
    `groups.rs`: `pub(crate) fn column_disagreements(recipe: &Recipe) -> Vec<Disagreement>`.
    `lib.rs`: `#[cfg(feature = "recipe")] mod extents;`, `pub use extents::Extent;` (same cfg), `pub use api::Disagreement;`.
    Stubs never panic: the two lists are empty, `apply_extents` changes nothing, `Engine::extents` returns an `Instructions` error.
    Rules: `///` docs; clippy, fmt; no `static` and no `add_rows(`, `Problem::`, `SparseProblem`, `loop_interpolation_core` in `src/` (layer check).

## Phase 3: User story 1, build with unconformities (P1)

- [ ] T006 [P] [US1] [M] Test: golden instructions with cuts, the blocked rule and `Engine::extents` errors (SC-001, FR-004).
  - Files: `packages/loop_model_core/tests/instructions.rs`
  - Needs: T002, T005
  - Wave: 5
  - Done when: `cargo test --release --test instructions` in `packages/loop_model_core` FAILS in the new and changed tests, then passes after T011.
  - Context: 7 new tests `golden_cuts_<case>_<feature>` (no double underscore in a function name) call `golden("<case>__<feature>")`. The recipe folder is the part before `__`. When the file has the key `cuts` (`[{source, value, keep: "below"|"above"}]`), also compare `engine.extents(feature)` (`Vec<loop_model_core::Extent { source, value, keep }>`) with it, in order, with the same length.
    `rules_a_blocked_foliation_gives_blocked`: `base` and `cut` now give a job. Add a cut whose source is the fault `f`, and a cut whose source is a blocked foliation: both give `Blocked`. `faulted`, `region`, `framed`, `folded` stay blocked.
    New `rules_extents_errors`: `extents` gives `UnknownFeature` (unknown name), `UnsupportedEvents` (a fault), `Blocked` (a blocked foliation), and an empty list for a free foliation. It calls no method factory (`PanicFactory`).

- [ ] T007 [P] [US1] [M] Test: change the 017 expectations about unconformities (FR-004, FR-010).
  - Files: `packages/loop_model_core/tests/update_foliation.rs`, `packages/loop_model_core/tests/engine_update.rs`
  - Needs: T005
  - Wave: 5
  - Done when: `cargo test --release --test update_foliation --test engine_update` in `packages/loop_model_core` FAILS in the changed tests only, then passes after T011.
  - Context: `us1_the_base_of_an_unconformity_is_blocked`: rename it. The base `base` (erosional, value 500, `flat` level 0, so value = z) now builds, `blocked` and `not_built_events` are empty, it has values only at z >= 500 (NaN below), and `evaluate_ids` succeeds.
    `us2_a_blocked_foliation_has_no_values_and_the_removal_of_its_cut_builds_it` and `us2_the_removal_of_the_last_cut_of_a_new_engine_builds_the_foliation`: make "A" blocked with a cut whose source is a fault (`fault("f")`), not with the cut by "B". "B" is not blocked and is built.
    `engine_update.rs` `a_stale_feature_with_no_job_source_is_an_error`: `base` is not blocked now, so the "no data" `Instructions` error names `base`. The snapshot and `stale` do not change.
    Do not weaken another assertion.

- [ ] T008 [P] [US1] [M] Test: extents, edge cases, onlap, PLI and P2 (FR-001 to FR-005, FR-010, SC-004).
  - Files: `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T005
  - Wave: 5
  - Done when: `cargo test --release --test unconformity us1_` in `packages/loop_model_core` FAILS with the stubs, then passes after T011.
  - Context: Names start with `us1_`. `StandardFactory`, no `JobSource`. Copy the helpers `flat` (value = z - level), `fault`, `unit`, `with_column`, `engine`, `column_points` from `tests/update_foliation.rs`; `mod common;`.
    Onlap: the base has values only at or below the value; the cut foliation with `keep: above` only at or above it; with a column, `evaluate_ids` gives the stated unit ids. Erosional: the base keeps at or above.
    PLI base, P2 base (small `nelements`), one cut foliation PLI and one P2: away from the surface, the NaN points of the cut foliation are those above the level. All methods build: `report.blocked` is empty.
    2 cuts on one foliation (both must keep); a cut that leaves no value (update succeeds); a cut with no list entry applies; a list entry with no cut restricts the base; a blocked base and a chain of 2 cuts are named in `report.blocked`.
    A cut reads the raw field of its source: base `m` cut by `top`, `low` cut by `m`: `low` follows `m` also where `m` has no value.
    A cut from a fault source: the foliation is blocked. A cut of a fault: `evaluate_ids` and `save_with_fields` still fail.
    `evaluate_gradients` is NaN where `evaluate_feature` is NaN (FR-005).

- [ ] T009 [P] [US1] [S] Test: a point on the value is kept by both sides, a NaN source by none (spec edge cases).
  - Files: `packages/loop_model_core/tests/model_eval.rs`
  - Needs: T004
  - Wave: 4
  - Done when: `cargo test --release --test model_eval unconformity_` in `packages/loop_model_core` passes. This test pins present behaviour: it does not fail first.
  - Context: Add `#[test] fn unconformity_region_keeps_both_sides_on_the_value()`. Use the helpers of the file: `grid(|x, y, z| ..)` (grid on [-5, 5]^3, 11 nodes), `chain(vec![])`, `feature(field, vec![], vec![region])`, `model(chain, features, vec![])`, and `m.feature_values(0, &[[x, y, z]], 1)`.
    `Region::Unconformity { field: Arc::new(SupportField::Grid(grid(|x, _, _| x))), faults: vec![], value: 1.0, sign }` with `SupportField` from `loop_model_core::mesh::field`. The feature field is `grid(|_, y, _| y)`.
    For `sign` true and false: at the point [1.0, 2.0, 0.0] the value is 2.0 (not NaN).
    For `sign` true: [0.0, 2.0, 0.0] has a value, [2.0, 2.0, 0.0] is NaN. For false: the opposite.
    For both signs, with a source grid `grid(|_, _, _| f64::NAN)`: the value is NaN.

- [ ] T010 [P] [US1] [M] Make `extents_of` and `apply_extents` (plan D2, FR-001, FR-002).
  - Files: `packages/loop_model_core/src/extents.rs`
  - Needs: T008
  - Wave: 6
  - Done when: `cargo test --release --lib extents` in `packages/loop_model_core` passes, with unit tests of the order of the extents, the removal of old regions and a source with no field.
  - Context: `extents_of`, in this order: (1) each entry of `recipe.model.unconformities` with `feature` = the name, in list order: `source` = the feature itself, `keep` `Above` for `Erosional`, `Below` for `Onlap`; (2) each `cut_by` entry (`Feature::cuts_and_regions().0`): `source`, `value`, `keep` as written. It works for each feature kind. No cut from order or age.
    `apply_extents`: for each `Feature::Foliation` of the recipe that is not in `blocked` and has a field. First compute all changes from the input model, then apply: a region reads the RAW field of its source. One `Arc<SupportField>` for each source slot (a clone of `Feature::field`), shared by all targets.
    Region: `Region::Unconformity { field, faults: source.order.clone(), value, sign: keep == Keep::Below }`.
    Skip a target with no extent and no region. Else replace the whole list: `Arc::make_mut(slot).regions = regions`.
    A source with no field: set the target slot to `None` and return the target name.
    Add the comment `shortcut: each update clones each source field; add a cache only if a measurement shows a need.`
    Rules: `///` docs; clippy, fmt; layer check words of T005.

- [ ] T011 [P] [US1] [M] Remove the unconformity cases of the blocked rule and apply the extents in `update` (plan D2 to D4, FR-004, FR-007, FR-010).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T006, T007, T010, T013
  - Wave: 8
  - Done when: `cargo test --release --test instructions --test update_foliation --test engine_update` and `cargo test --release --test unconformity -- us1_ golden_ us2_` pass in `packages/loop_model_core`. If only the golden NaN or id comparison fails and the regions are correct, STOP and report the counts; do not change the margin.
  - Context: `pub(crate) fn blocked_foliations(recipe: &Recipe) -> BTreeSet<String>` (was `&Definition`). Start: a `Foliation` with a fault, a `regions` entry, a `frame` block, a `fold` block, or a cut whose source is not a `Feature::Foliation`. Repeat until no change: add each foliation with a cut whose source is blocked. A base, or a cut, is not a reason by itself.
    `unsupported_events(def)`: leave out `Foliation` events, and `Unconformity` events whose `name` is a foliation that is not blocked. All other events stay.
    `Engine::extents` returns `extents_of`; errors as `instructions`: `UnknownFeature`, `UnsupportedEvents` (not a foliation), `Blocked`. `make_job` keeps `regions: []`.
    `Engine::build`, only with no `JobSource`: after the solves and the removal of blocked and removed slots, before `column_groups`: `apply_extents(self.definition.recipe(), &blocked, &indices, &mut model)`. The result is empty here. It runs also with 0 jobs. The build set and the undo do not change. `build_features` does not change.
    `SetUnconformity` does not change the `keep` side of a cut: keep this.
    Update the doc comments of `from_recipe_file` and `update`. Rules: `///` docs; clippy, fmt.

- [ ] T012 [P] [US1] [M] Test: golden points with no value and reference unit ids (SC-001, SC-002, SC-006).
  - Files: `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T008
  - Wave: 6
  - Done when: `cargo test --release --test unconformity golden_` in `packages/loop_model_core` FAILS before T011, then passes after T011.
  - Context: Cases in `../../tests/model_golden/cases/`: `an_erosional_unconformity`, `ex_basic_4_multiple_groups`, `ex_basic_5_using_stratigraphic_column`, `ex_advanced_1_map_processor`. Build from `recipe.yaml`; evaluate each foliation at the 100 x 100 x 50 cell centres of the box (x slowest); `is_nan` must equal the bool array `nan::<feature>.npy` of `reference.npz` (see `reference_ids` in `tests/update_foliation.rs` for the npz read).
    Leave out a point when, for any region of any built foliation (`engine.model().features[i].regions`), `|v - value| / |grad v| <= 1e-3 * largest box side` (`v`, `grad v` from the region field). The test fails if no point is compared, or if no point with no value is compared.
    Unit ids (`ids`, int32), only `an_erosional_unconformity` and `ex_advanced_1_map_processor`: also leave out points near a unit boundary (same distance rule from the raw field of each group feature to each finite `min_value` and `max_value`). 100 % must agree; fail if none is compared.
    The ids of `ex_basic_4` and `ex_basic_5` are all -1: do not use them. Names start with `golden_`.

## Phase 4: User story 2, edit and update (P1)

- [ ] T013 [US2] [M] Test: edits of extents solve nothing (FR-007, SC-003).
  - Files: `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T012
  - Wave: 7
  - Done when: `cargo test --release --test unconformity us2_` in `packages/loop_model_core` FAILS before T011, then passes after T011.
  - Context: Names start with `us2_`. One test for each of 6 edits of a built model: new value and new type (`Edit::SetUnconformity { feature, value, new_value, kind }`), add and remove an unconformity (`Edit::AddRelationship` / `RemoveRelationship` of `Relationship::UnconformityBase { feature, value, kind }`), add and remove a cut (`Relationship::Cut { target, entry: CutEntry { feature, keep, value } }`).
    Each asserts: `report.built` and `report.reports` are empty, values at points that stay are bit-equal, and the NaN points and unit ids are the expected ones.
    `SetUnconformity` changes the type of the list entry and the value of each cut, not the `keep` side of a cut. So a type change moves only the restriction of the base.
    A data edit of a base (`Edit::Data`) builds the base only and moves the extent of the cut foliation.
    A failed update (for example `solver_kwargs.maxiter: 1` on the base) undoes all pending edits: the extents and values are those from before (spec 017).

## Phase 5: Column disagreements (user story 1)

- [ ] T014 [P] [US1] [M] Test: column disagreements in the update report (FR-006, SC-004).
  - Files: `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T013
  - Wave: 8
  - Done when: `cargo test --release --test unconformity dis_` in `packages/loop_model_core` FAILS with the stub, then passes after T015.
  - Context: Names start with `dis_`. `report.disagreements: Vec<loop_model_core::Disagreement { marker: String, onlap: bool, feature: String }>`.
    Column elements are from the bottom. A marker is `{"name":"unc","unconformity_type":"erode"}` (or `onlap`). The group immediately above a marker has the feature `group_mapping["Group_<i>"]` (Group_0 is the top group).
    An erode marker over a feature with only an onlap entry gives exactly one `Disagreement` with `onlap: false`; an onlap marker over only erosional entries gives `onlap: true`. The build succeeds.
    None for: no entry of the feature (also when it has a cut), a marker with no unit above it, a group with no foliation, one entry of each type, matching types.
    2 adjacent markers: only the marker immediately below the lowest unit of the group is compared.
    A second update with no edit reports the same list. With a `JobSource` the list is also filled (see `tests/common/mod.rs`).

- [ ] T015 [P] [US1] [M] Make `column_disagreements` and fill the report (plan D5, FR-006).
  - Files: `packages/loop_model_core/src/groups.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T011, T014
  - Wave: 9
  - Done when: `cargo test --release --test unconformity dis_` and `cargo test --release --lib groups` pass in `packages/loop_model_core`.
  - Context: `column_disagreements(recipe: &Recipe) -> Vec<Disagreement>`. For each group of `crate::edit::column_group_units(column)` (keys `Group_<i>`, units top first), take the index in `column.elements` of its lowest unit. Continue only if the element below it is `ColumnElement::Unconformity`.
    Feature = `column.group_mapping[key]`, else the name `key`; it must be a foliation of the recipe. Entries = `recipe.model.unconformities` with that `feature` (cuts are not entries).
    Report when there is at least one entry and none has the type of the marker (`ColumnUnconformityType::Erode` matches `UnconformityType::Erosional`, `Onlap` matches `Onlap`). `marker` = the marker name. The result has the order of the groups.
    `update` fills `UpdateReport.disagreements` on each successful update, with and with no `JobSource`. It never gives an error.
    Rules: `///` docs; clippy, fmt.

## Phase 6: User story 3, save and load (P2)

- [ ] T016 [P] [US3] [M] Test: save and load a model with unconformities (FR-008, FR-010, SC-005).
  - Files: `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T014
  - Wave: 9
  - Done when: `cargo test --release --test unconformity save_` in `packages/loop_model_core` FAILS before T017, then passes after T017.
  - Context: Names start with `save_`. 1 FDI, 1 PLI and 1 P2 model with an unconformity (a base, a cut foliation, a column with units). `update`, `engine.save_with_fields(path)` (it must succeed), then `Engine::from_recipe_file(path, factory, LoadOptions::default())` with a factory that panics (see `PanicFactory` in `tests/solved_fields.rs`).
    Expected: `stale()` is empty, `update` gives 0 solves (`built` and `reports` empty), `evaluate_ids` is equal, the NaN points of each foliation are equal, values agree within `1e-8 * largest box side`, `extents(name)` is equal.
    One test: a loaded base with a list entry and no `cut_by` keeps its restriction (check right after the load, before `update`).
    One test: a cut foliation with no value left is saved and loaded.
    Use a temporary folder and remove it.

- [ ] T017 [US3] [M] Load the foliations with unconformities and apply their extents (plan D6, FR-008).
  - Files: `packages/loop_model_core/src/load.rs`
  - Needs: T011, T016
  - Wave: 10
  - Done when: `cargo test --release --test unconformity save_`, `cargo test --release --test solved_fields --test fields_file --test recipe_digest --test engine_update` and `cargo test --release --lib load` pass in `packages/loop_model_core`.
  - Context: In `model_from_fields`: `let blocked = blocked_foliations(recipe);` (`crate::instructions`). A `Foliation` is loaded when it is not in `blocked` and the file has its field. This replaces the test of `cut_by`, `regions`, `faults` and `fold`. A foliation with a `frame` block is now not loaded. The fault arm does not change.
    Before `column_groups`: call `crate::extents::apply_extents(recipe, &blocked, &indices, &mut model)` and remove each returned name from `indices`, so that it stays stale.
    The writer does not change: the file has the raw field of each foliation, also of a cut foliation with no value.
    Update the doc comment of `model_from_fields`. The file is not trusted: no panic.
    Rules: `///` docs; clippy, fmt.

- [ ] T018 [US3] [M] Check that Python loads the saved FDI and PLI models (SC-005).
  - Files: `tests/native/test_instruction_fixtures.py`
  - Needs: T002, T017
  - Wave: 11
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes and the 2 new tests run (do not skip). If Python cannot load a model or the values differ, STOP and report.
  - Context: New test `test_python_loads_an_unconformity_model`, for `FDI` and `PLI`. Copy `recipe.yaml` and `data.csv` of `tests/model_golden/cases/an_erosional_unconformity` to `tmp_path`; set `interpolatortype` and `nelements: 2000` in the settings of each feature.
    Run the example as `test_python_loads_the_built_model` does (`cargo run --release -p loop-model-core --example build_recipe -- IN OUT`); do not change the example. It writes `<OUT>.values.json` with `size`, `points`, `features`.
    `GeologicalModel.load_recipe(out)` with `GeologicalFeatureBuilder.build` patched to fail.
    Compare `upper` and `lower` with `evaluate_feature_value`: NaN equals NaN, `rtol=0`, `atol=1e-8 * size`. Each of the two must have finite values and NaN values.
    Skip only with no cargo. Rules: numpy docstrings, type hints, py39, `black`.

## Phase 7: Finish

- [ ] T019 [Finish] [S] Record the stage status of step 3 in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T015, T018
  - Wave: 12
  - Done when: `git diff ROADMAP.md` shows only changes about step 3 (`specs/018-native-unconformity`) of the Rust-only workflow sequence.
  - Context: In the numbered list of the Rust-only workflow, change item "3. Unconformity: erode and onlap." in the style of item 2. Say that it is built (`specs/018-native-unconformity`, branch `feat/018-native-unconformity`): `loop-model-core` applies the cuts and base restrictions of unconformities for FDI, PLI and P2 foliations after the solves, an edit of extents solves nothing, the update report names column disagreements, and the solved fields keep the cuts. Faults and cuts of faults are step 4 (spec 019). `regions` entries are a later spec. Simplified Technical English. Change no other step.

- [ ] T020 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/018-native-unconformity/verification.md`
  - Needs: T009, T019
  - Wave: 13
  - Done when: `verification.md` lists each command with its result and each FR and SC with its test, and there is no new failure against `baseline.md`.
  - Context: From the repository root: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings` (also `--features parallel`); `cargo test --workspace --release` (also `--features parallel`); `python3 packages/loop_common_core/tools/check_layers.py`; `maturin develop --release -m packages/loop_*_core_py/Cargo.toml`, then `pytest tests/native/test_instruction_fixtures.py`; `ruff check LoopStructural packages`; `black --check` on the changed Python files; `pytest`; `pytest -m golden_slow`.
    SC-006 and FR-009: name the Rust test that builds `an_erosional_unconformity` to unit ids with no Python.
    Pass rule: no new failed test and no new ruff error. Say what was not run and what a test does not check (no Python reference for an onlap or for a PLI or P2 base). Change no code.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T003 | 0 | 2 |
| 3 | T004 | 0 | 1 |
| 4 | T005, T009 | 1 | 1 |
| 5 | T006, T007, T008 | 0 | 3 |
| 6 | T010, T012 | 0 | 2 |
| 7 | T013 | 0 | 1 |
| 8 | T011, T014 | 0 | 2 |
| 9 | T015, T016 | 0 | 2 |
| 10 | T017 | 0 | 1 |
| 11 | T018 | 0 | 1 |
| 12 | T019 | 1 | 0 |
| 13 | T020 | 0 | 1 |

## Critical path

T001 -> T003 -> T004 -> T005 -> T008 -> T012 -> T013 -> T014 -> T016 -> T017 -> T018 -> T019 -> T020

## Dependencies

- T001 first. Checks of the assumptions: T002, T003. Then T004 -> T005; T004 -> T009.
- Tests of the build: T005 -> (T006, T007, T008); T008 -> T012 -> T013.
- Build: T008 -> T010; (T006, T007, T010, T013) -> T011.
- Disagreements: T013 -> T014; (T011, T014) -> T015.
- Save and load: T014 -> T016; (T011, T016) -> T017 -> T018.
- Finish: (T015, T018) -> T019; (T009, T019) -> T020.
