# Tasks: Domain faults and `regions` entries in the Rust engine

**Input**: `specs/026-native-domain-faults-regions/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 016 to 025 and 029 built (branch `feat/026-native-domain-faults-regions`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 10. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/026-native-domain-faults-regions` in the worktree
  `/Users/lgrose/dev/LoopStructural-rs-026`. It holds 025 with 024 merged in.
- Build commands: use `.dev-tools/project.json`. In `packages/loop_model_core`:
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
  From the repository root: `pytest`, `ruff check LoopStructural packages`,
  `black --check <files>`. The Python environment is `.venv` of the worktree.
- Known failure on the base: `update_fault gold_uncut_advanced_1_gives_the_reference_unit_ids`.
  The rule is "no new failure". T001 records the base.
- Open points: OP1 to OP15 are answered in `plan.md` ("Answers"). No task is
  blocked.
- Tolerance rule: if a comparison with Python fails, do not change a
  tolerance. Measure, report the numbers and ask the managing session.
- CG results differ by about 1e-9 between thread counts: no test asserts
  bit-equality of solved values across thread counts.
- Hot files: `src/api.rs` (T003, T007, T012, T015), `src/instructions/mod.rs`
  (T007, T012), `src/extents.rs` (T007, T012), `src/history/resolve.rs` (T003,
  T004, T005).
- No timing task: the spec has no time criterion.
- Paths without a prefix in a `Context` are under `packages/loop_model_core/`.

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/026-native-domain-faults-regions/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts of `packages/loop_model_core` and `packages/loop_interpolation_core` (model core also with `--features parallel`), the ruff error count, and the failed tests of `pytest tests/model_golden` and `pytest packages/loop_interpolation/tests`.
  - Context: Run in `packages/loop_model_core`: `cargo test --release --no-fail-fast`, `cargo test --release --features parallel --no-fail-fast`.
    Record the output of `git grep -n -e domain_fault -e '"regions"' packages/loop_model_core/tests packages/loop_model_core/src/instructions/mod.rs` (T013 uses it).
    Check that `src/history/mod.rs` has `enum HistoryEvent` with no `DomainFault` variant, that `src/fault/region.rs` has `Region::Sign`, and that `blocked_features` has `Feature::DomainFault(_) => true`. If not, stop and report. Change no code.

## Phase 2: Stage S1, the history event (US1)

- [x] T002 [P] [US1] [M] Test: the domain fault event in the history: load errors, paths, crops, relations, fold events (FR-005, FR-015, FR-017, FR-019 to FR-021).
  - Files: `packages/loop_model_core/tests/history_domain.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test history_domain` in `packages/loop_model_core` FAILS before T005 (the event kind is unknown), then passes after T005.
  - Context: New file. Use the v3 recipe helpers of `tests/common/` and the patterns of `tests/update_splay_fault.rs` (inline v3 JSON recipes, `Model::from_recipe_str` or the load function those tests use; read the resolved recipe with `model.definition().recipe()` or the accessor those tests use).
    Event JSON: `{"kind": "domain_fault", "feature": "D", "positive": [...], "negative": [...]}`; `D` is a declared `domain_fault` feature. Items name a group, a unit, a fault feature, an unconformity, a fold, an intrusion or an older domain fault event.
    Tests (prefix `s1_`): a recipe with no event loads as before (FR-017); an older event in no list, in both lists, or an item that is not older: `ModelError::Recipe` whose text names the event and `D`; a list that is not consecutive: error; a fold event younger than the event: error that names the fold and `D`; a stated relation (`faults`, `abuts`, `splays`) between a fault of each list: error that names both faults and `D`; an `acts_on` item on the other side: error (OP4).
    Derived lists: a group function of the positive list gets `cut_by {feature: D, value: 0, keep: above}`, of the negative list `keep: below`; an older fault in the positive list acts only on the positive groups; a younger fault acts on the groups of both lists and is in the `faults` of `D`; a younger erode truncates `D` (`cut_by {feature: <above group function>, value: 0, keep: below}`); the end of a list ends a group (2 groups, no unconformity); a group function with an explicit domain crop of `D` keeps it (it replaces the derived crop); another explicit `cut_by` is still an error; a nested event `D2` in the positive list of `D`: a group in a list of `D2` has both crops, outer first (OP1).
    Fold: a fold event in the positive list folds only positive groups; a group older than a fold in the other list and one more fold: no error (spec 025 edge case, amended).

- [x] T003 [P] [US1] [M] Add the event type `DomainFaultEvent` and an arm for it in each match (plan D1).
  - Files: `packages/loop_model_core/src/history/mod.rs`, `packages/loop_model_core/src/history/resolve.rs`, `packages/loop_model_core/src/history_edit.rs`, `packages/loop_model_core/src/relations.rs`, `packages/loop_model_core/src/edit.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/tests/history_edit.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` and `cargo test --release --lib` pass in `packages/loop_model_core`.
  - Context: `pub struct DomainFaultEvent { pub feature: String, pub positive: Vec<String>, pub negative: Vec<String> }` with `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)] #[serde(deny_unknown_fields)]`; variant `HistoryEvent::DomainFault(DomainFaultEvent)` (kind `domain_fault`).
    Arms: `resolve.rs` `event_label` ("domain fault event '<feature>'"), `check_events`, `split_groups` (as `Fault` for now), `find_levels` (as `Fault`); `history_edit.rs` `event_name` (`feature`); `relations.rs` `events()` (`EventKind::DomainFault`, name `feature`); `edit.rs` (about 248, 553, 635, 776: as a `Fault` event); `api.rs` `fold_frame_ok` (`true`).
    No new behaviour: the checks and relations come in T004 and T005. A recipe without the event must load as before.

- [x] T004 [US1] [M] History checks, domain paths and group split of the domain fault event (plan D1, D2, D3 first part).
  - Files: `packages/loop_model_core/src/history/resolve.rs`, `packages/loop_model_core/src/groups.rs` (only the test literals of `HistoryGroup` and `History`)
  - Needs: T002, T003
  - Wave: 3
  - Done when: the `s1_` load-error tests and the "end of a list ends a group" test of `cargo test --release --test history_domain` pass in `packages/loop_model_core`; `cargo test --release --lib` passes.
  - Context: Plan D1 items 1 to 5 in `check_events` (texts in plan D1), and the OP4 check in `check_names`. New `pub struct DomainSide { pub fault: String, pub positive: bool }` (derive Debug, Clone, PartialEq, Eq, PartialOrd, Ord); `fn domain_paths(history: &[HistoryEvent]) -> Vec<Vec<DomainSide>>`; `fn acts_on_path(e: &[DomainSide], x: &[DomainSide]) -> bool` (prefix).
    `HistoryGroup` gets `pub path: Vec<DomainSide>`; `History` gets `pub domains: BTreeMap<String, Vec<DomainSide>>` (path of each domain fault event). A list item that is a domain fault event covers its two lists (OP1).
    `split_groups`: a unit whose path differs from the path of the open group starts a new group with `below: None`. A domain fault event between two units with the same path: the `pending` error of spec 020 FR-017.
    OP2 (b): a unit with a group block after a unit of an open group starts a new group with no contact if both group functions have explicit domain crops of one domain fault with opposite `keep`; else the error "the group has one already" stays.

- [x] T005 [US1] [M] Derived relations by path, crops, domain crops, the lists of the domain fault, cross-list relations and fold events (plan D3, D4).
  - Files: `packages/loop_model_core/src/history/resolve.rs`
  - Needs: T004
  - Wave: 4
  - Done when: `cargo test --release --test history_domain` and `cargo test --release --lib` pass in `packages/loop_model_core`.
  - Context: `derive_relations` (about :1167): a fault event acts on a group, an erode truncates a fault, an erode or onlap cuts a group only if `acts_on_path(event path, target path)`. Younger faults on a prefix path give the domain fault of an event a `faults` list (in `restore_order`) unless it has its own `faults` key (OP3); a younger erode truncates it with `(above, 0) Keep::Below`.
    Crop: each group function, fault event feature and nested domain fault with `(D, side)` in its path gets `CutEntry { feature: D, value: 0.0, keep: Above if positive else Below }`, outer first, after the other derived cuts. An explicit domain crop of the same D replaces it.
    `check_group_function` (about :488) and the fault-event `cut_by` check of `check_events`: an explicit `cut_by` entry whose source is a declared `DomainFault` is permitted; others stay an error. `set_relations` (about :1485) sets `faults` and `cut_by` of a `DomainFault`.
    `check_levels` (about :1004): a stated relation between faults whose paths are not prefix-related is an error that names both faults and the domain fault.
    `apply_fold_events` (about :1391): a fold event folds a group only on a prefix path; the count for the error at about :1430 uses only these events.

## Phase 3: Stage S2 and S3, build and unit lookup (US1)

- [x] T006 [P] [US1] [M] Test: build of a domain fault, crops, unit ids by side, crossing check, PLI and P2 (US1; FR-001 to FR-006, FR-016, FR-022; SC-009, SC-010, SC-011).
  - Files: `packages/loop_model_core/tests/domain_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test domain_fault` in `packages/loop_model_core` FAILS before T008 (the domain fault is unsupported), then passes after T008.
  - Context: New file, patterns of `tests/update_splay_fault.rs`. Box 0..1000 in x, y, z, FDI unless said.
    `s2_`: a free domain fault with explicit crops builds; `update` solves it before the cropped features; a cropped foliation has NaN on the other side; the domain fault displaces no point (`evaluate_fault_displacement` is 0 or not a fault); `faults` and `cut_by` of a domain fault act as for a foliation; a domain fault with no data rows: error that names it; the FR-016 error with all data values at least 1 and a value gradient along x (SC-010 second test); `Model::instructions("D")` is `Ok`.
    SC-009: event `D` = vertical plane x = 500 (data rows on x = 500, normals (1,0,0)), 2 flat groups in the positive list, 1 in the negative list, basement on. On a regular 20 x 20 x 20 grid, each point farther than 1e-3 x 1000 from a unit boundary or x = 500 has the unit that the plane and the layer heights give; points below the lowest group of each side get the basement; no point has an id of D.
    SC-010 first test: an older fault in the positive list has displacement exactly 0 on the negative side (20 x 20 x 20 grid, points farther than 1 from x = 500).
    SC-011: the domain fault with `interpolatortype` PLI, then P2, each with a crop of 1 group: the unit ids of the SC-009 rule. A point on the zero surface gets the positive side (FR-022).

- [x] T007 [US1] [M] Build a domain fault: blocked rule, `buildable_scalar`, supported event, crossing check, extents (plan D6).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/extents.rs`
  - Needs: T005, T006, T010
  - Wave: 5
  - Done when: the `s2_` tests of `cargo test --release --test domain_fault` pass in `packages/loop_model_core`; `cargo test --release --lib` passes.
  - Context: `blocked_features`: `Feature::DomainFault(_) => bad_faults()` (the region rule comes in T012); the valid cut sources also hold each `DomainFault`; the propagation loop does not skip a domain fault. New `pub(crate) struct ScalarView<'a> { pub name: &'a str, pub settings: Option<&'a ScalarSettings>, pub fold: Option<&'a FoldBlock> }` and `pub(crate) fn buildable_scalar<'a>(def: &'a Definition, feature: &str) -> Result<ScalarView<'a>, ModelError>`; `make_job` uses it.
    `api.rs`: `unsupported_events` `EventKind::DomainFault => true`; `foliations(def)` holds each `DomainFault`; `is_blocked_fault` treats a domain fault as not a fault; no `interface_values` for a domain fault. After the solve of a domain fault that is in `History::domains`: OP13 check with `SupportField::node_values` (from T010): at least 1 value > 0 and 1 value < 0, else `ModelError::Instructions { feature, reason: "the zero surface of the domain fault '<name>' does not cross its support" }`.
    `extents.rs` `apply_extents`: also `Feature::DomainFault`.
    Update the unit tests of `instructions/mod.rs` that expect a blocked domain fault.

- [x] T008 [US1] [M] Unit lookup by side: `Group::path`, lookup order and bottom in `lookup_units` (plan D5).
  - Files: `packages/loop_model_core/src/model/mod.rs`, `packages/loop_model_core/src/model/eval.rs`, `packages/loop_model_core/src/groups.rs`, `packages/loop_model_core/tests/model_eval.rs`, `packages/loop_model_core/tests/unit_lookup.rs`
  - Needs: T007
  - Wave: 6
  - Done when: `cargo test --release --test domain_fault` and `cargo test --release --lib` pass in `packages/loop_model_core`.
  - Context: Design changed by the orchestrator (2026-12-18), so that no `ModelSnapshot` literal changes: `ModelSnapshot` gets no new field. `Group` (model/mod.rs:45) gets one new field `pub path: Vec<DomainSide>` (`crate::history::resolve::DomainSide`; use the public re-export if one exists). `snapshot_groups` (groups.rs:14) copies `HistoryGroup::path` (T004) into it. The `Group` literals in tests/model_eval.rs and tests/unit_lookup.rs get `path: Vec::new()`.
    `lookup_units` (eval.rs:122) computes, once for each call, before the point loop: the lookup order = the group indices sorted by path, compared step by step (`positive` before negative), a shorter path (a prefix) before a longer one, then youngest (the higher index) first; and for each group `bottom` = no older group (lower index) whose path has the path of this group as a prefix. It walks that order and calls `unit_of(group, bottom[index], v)`. With all paths empty: the order is youngest first and only the oldest group is `bottom` (today's result).

## Phase 4: Stage S4, region entries (US2)

- [x] T009 [P] [US2] [M] Test: region entries on a foliation, a domain fault and a fault (US2; FR-007 to FR-010, FR-013; SC-005, SC-006).
  - Files: `packages/loop_model_core/tests/regions.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test regions` in `packages/loop_model_core` FAILS before T012 (a region blocks), then passes after T012.
  - Context: New file, patterns of `tests/update_splay_fault.rs`. Region entry JSON: `{"kind": "everywhere"}` or `{"kind": "positive"|"negative", "feature": "<source>", "point": [x,y,z], "vector": [x,y,z]}` (point and vector optional).
    SC-005, one test with a stated result for each: `everywhere` (values equal to no entry); `positive` and `negative` with a foliation, a domain fault and a fault source (the fault sign is coordinate 0); value 0 is outside for both signs.
    Story 2 scenario 3: a source with a crop: where the crop removes the source value, the side comes from d = (point - x) . vector (positive region: d > 0).
    FR-009: no point and no vector: the point is the source data row with the smallest |value| (ties by row order), the vector the horizontal gradient there; SC-006: 2 queries of the same points in reverse order give identical values. A gradient of length 0 at the point: `ModelError::Instructions` that names the feature and the entry.
    FR-010: a fault with a `negative` region displaces 0 outside it (displacement query) and the restored data of the acted-on foliation change.
    FR-008: a fold frame as a source blocks the holder; the report gives a text with the holder and the entry index. A region on a fold kind or a splay main fault stays blocked.

- [x] T010 [P] [US2] [M] `SupportField::value_extended`, `SupportField::node_values`, `Region::FeatureSign`, and the fault sign region read with its cutters restored (plan D7, OP5, OP13).
  - Files: `packages/loop_model_core/src/mesh/field.rs`, `packages/loop_model_core/src/fault/region.rs`, `packages/loop_model_core/src/extents.rs` (only the match arm of `Region::FeatureSign` in `same_regions`)
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --lib region` and `cargo test --release --lib field` pass in `packages/loop_model_core`, with new unit tests for each item.
  - Context: `pub fn value_extended(&self, p: [f64; 3]) -> f64`: `value(p)`; if NaN, the value at `p` clamped into the bounding box of the support nodes shrunk by 1e-9 of its largest side. `pub fn node_values(&self) -> &[f64]` (all nodes, P2 edge nodes too) if no such accessor exists.
    New variant `Region::FeatureSign { positive: bool, field: Arc<SupportField>, faults: Vec<usize>, extents: Vec<Region>, point: [f64; 3], vector: [f64; 3] }`. `contains`: if all `extents` contain p, v = `field.value_extended(chain.restore(&faults, p, false, sides, restored))` and the result is `v > 0` (positive) or `v < 0`; else d = (point - p) . vector, `d > 0` or `d < 0`.
    `Region::Sign`: read coordinate 0 of the fault with the cutters of that fault restored (the fault's own `cutters` in the chain), extended outside the support; the NaN rule (the fault's own regions) then uses the distance. Keep the `Option` fields.

- [x] T011 [P] [US2] [M] `RegionFrame`, `region_frame` (point and vector of FR-009) and the build edge of a fault to its region sources (plan D8, OP7, OP8).
  - Files: `packages/loop_model_core/src/region_frame.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/recipe.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --lib region_frame` and `cargo test --release --lib recipe` pass in `packages/loop_model_core`, with new unit tests (ties by row order; a recipe point kept; length 0 error; a fault built after its region source).
  - Context: New module `pub struct RegionFrame { pub point: [f64; 3], pub vector: [f64; 3] }` (Debug, Clone, Copy, PartialEq) and `pub(crate) fn region_frame(def: &Definition, model: &ModelSnapshot, indices: &HashMap<String, usize>, fault_indices: &HashMap<String, usize>, feature: &str, index: usize, entry: &RegionEntry) -> Result<RegionFrame, ModelError>`.
    Rule (OP7): rows of `def.prepared_data(source)` in row order (for a fault source only coordinate 0 rows); value = source field at the row position restored through `source.order` (fault: its cutters), no extent; skip NaN; point = smallest |value|, first in row order on a tie; vector = field gradient at the restored point, z = 0, divided by its length; length < 1e-12 or no row: `ModelError::Instructions { feature, reason }` with the entry index. A recipe `point` or `vector` is kept; only the missing one is set.
    `recipe.rs` `build_needs` (about :1277): a `Fault` also needs the `feature` of each `positive` or `negative` region entry.

- [x] T012 [US2] [M] Wire the region entries: blocked rule, block reasons, regions of foliations, domain faults and faults, frames in the model (plan D7, D8, D9).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/extents.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/lib.rs`
  - Needs: T007, T009, T010, T011
  - Wave: 6
  - Done when: `cargo test --release --test regions`, `--test domain_fault` and `--lib` pass in `packages/loop_model_core`.
  - Context: `blocked_features`: a `regions` entry is not a reason by itself on a `Foliation`, `DomainFault` or `Fault`; remove the "both ends" rule of fault regions; a source that is a `FoldFrame`, `FoldedFoldFrame` or not declared blocks the holder; a blocked source blocks the holder; a region on a fold kind, or on a fault that has `splays` or is named in another fault's `splays`, blocks it. New `region_block_reasons(recipe) -> Vec<String>` (as `abut_block_reasons`), given in the update report as those are.
    `extents.rs`: `apply_extents` handles features in `Recipe::build_order` order; after the cuts, `positive`/`negative` entries give `Region::FeatureSign` (foliation or domain fault source; `extents` = the new regions of the source) or `Region::Sign` (fault source), with the frame; `everywhere` gives none. `refresh_faults`: regions of a fault = `[cuts + abuts + regions, cuts + regions, cuts + regions]`. `same_regions` (extents.rs about :252) gets an arm for `Region::FeatureSign` that compares `positive`, `Arc::ptr_eq(field)`, `faults`, `point`, `vector` and the `extents` (with `same_regions`), so a fault with such a region is not seen as changed on each refresh (wave 2 review finding).
    `api.rs`: `Model` gets `region_frames: BTreeMap<String, BTreeMap<usize, RegionFrame>>`, committed and undone with the other state; a frame is set again after each new solve of its source and when its entry changes; a fault gets its frames before `refresh_faults` in `build_native`; foliations and domain faults before `apply_extents`.
    Remove the temporary `#[allow(dead_code)]` on `mod region_frame` in `src/lib.rs` (T011 put it there until a caller exists); add `src/lib.rs` changes only for that line. Block texts go in `report.warnings` and name the holder, the word "region" and the entry index (the T009 tests expect this); the length-0 error comes from `update()` with the holder and entry index in `feature` or `reason`.

- [x] T013 [P] [US2] [M] Change the tests that use a domain fault or a `regions` entry only to get a blocked feature (plan "Tests that change").
  - Files: `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/update_fault.rs`, `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/unconformity.rs`, `packages/loop_model_core/tests/update_abutting_fault.rs`, `packages/loop_model_core/tests/update_faulted_fault.rs`, `packages/loop_model_core/tests/update_splay_fault.rs`, `packages/loop_model_core/tests/update_foliation.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test instructions --test update_fault --test solved_fields --test unconformity --test update_abutting_fault --test update_faulted_fault --test update_splay_fault --test update_foliation` passes in `packages/loop_model_core` before and after T012 (only the known base failure).
  - Context: Use the `git grep` list of `baseline.md`. A blocked link made with `"regions": [{"kind": "positive", "feature": "g"}]` changes to a reason that stays after this spec: the region source is a fold frame (add a minimal declared `fold_frame` feature if needed), or the region is on a fold kind. A test that expects a blocked domain fault changes to the region-on-fold-kind reason, or asserts the new behaviour (built) if no reason fits. Keep each other expectation. List each changed test in the task result.

## Phase 5: Stage S5, save, load and impact (US3, US4)

- [x] T014 [P] [US3] [M] Test: edits and update report; save and load (US3, US4; FR-011, FR-012; SC-004, SC-007).
  - Files: `packages/loop_model_core/tests/update_domain_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test update_domain_fault` in `packages/loop_model_core` FAILS before T015, then passes after T015.
  - Context: New file, patterns of `tests/update_splay_fault.rs` (edits, `UpdateReport` solved names, `save_with_fields`, load with `LoadOptions { solved_fields: true, .. }` and a factory that panics on a solve).
    Model of story 3: event D with 2 groups (one per list), a foliation F with a `positive` region on D with no point and no vector, a fault X with a `negative` region on D that acts on the positive group.
    SC-004: a data edit of D gives 1 solved feature (D) and new extents; a crop or region edit of F gives 0 solves; a region edit of X gives 1 solve for each feature that X acts on and none of X; a new solve of D (data edit) when D crops X solves the features that X acts on (US3 scenario 4).
    SC-007: save and load give 0 solves, identical unit ids, the same point and vector of the F entry, each value within 1e-8 x 1000. A fields file with no `regions` key loads and sets the frame from the loaded fields.

- [x] T015 [US4] [M] Save and load the domain faults and the region frames (plan D10, OP12); fix the impact if a T014 test shows a need (plan D11).
  - Files: `packages/loop_model_core/src/fields_file.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/impact.rs`
  - Needs: T008, T012, T014
  - Wave: 7
  - Done when: `cargo test --release --test update_domain_fault`, `--test fields_file`, `--test solved_fields` and `--lib` pass in `packages/loop_model_core`.
  - Context: `SolvedFields` (fields_file.rs:82) gets `pub regions: BTreeMap<String, BTreeMap<usize, RegionFrame>>`. New `pub fn write_solved_fields_full(path: &Path, digest: &str, fields: &SolvedFields) -> Result<(), ModelError>`; `write_solved_fields` keeps its 4 arguments and writes no `regions` key. Metadata key `regions`: `{"<feature>": {"<index>": {"point": [x,y,z], "vector": [x,y,z]}}}`, finite numbers only (as `fold_info`); `load_solved_fields` reads it, missing = empty.
    `api.rs` `save_with_fields` writes `region_frames` with `write_solved_fields_full`.
    `load.rs` `model_from_fields` (about :748): a `DomainFault` loads as a foliation (not blocked, faults of its list loaded, a saved field); a fault with `regions` loads if its region sources are loaded (remove `simple`); frames from the file, a missing frame set by `region_frame` from the loaded fields. T012 left `refresh_faults` and `apply_extents` (extents.rs) as wrappers that pass empty frames; load.rs must call `refresh_faults_framed` and `apply_extents_framed` (extents.rs, T012) with the frames, so that a holder with positive or negative regions keeps its field after a load from a fields file. Wave 6 review (minor, fix here): `set_region_frames` (api.rs) keeps frames of a holder that is blocked, has no field or is removed; drop the frames of names that are not holders with a field after each update, so that `save_with_fields` writes no out-of-date frame.
    `impact.rs`: change only if a T014 test fails; report the change.

## Phase 6: Stage S6, converter and Python references (US1, US2)

- [x] T016 [P] [US1] [M] Converter: keep the domain crops of v2 group functions and faults; two v2 groups split only by domain crops stay two groups (plan D12, OP2 c and d; FR-023).
  - Files: `packages/loop_model_core/examples/convert_recipe/convert.rs`, `packages/loop_model_core/tests/convert_v2.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test convert_v2` passes in `packages/loop_model_core`, with new tests that fail before the change.
  - Context: A `cut_by` entry whose source is a v2 `domain_fault` feature is a domain crop. A v2 group function with domain crops stays a declared feature with its settings and only its domain crops, and the group block names it (today it is dropped at about :175). A v2 group with no unconformity to the group below (about :796) stays a group when its function and the function below have domain crops of one domain fault with opposite `keep`: write a group block on its first unit, no unconformity event. A v2 fault keeps its domain crops on the declared fault. A v2 domain fault stays a free declared feature with its keys; no domain fault event. Each change is in the notes.
    New tests: a v2 recipe with a domain fault D and 2 groups cropped `keep: above` and `keep: below`: the v3 recipe has 2 groups, both functions declared with their crop, D free, no `domain_fault` event.

- [x] T017 [P] [US1] [M] Python golden cases `an_domain_fault` and `an_regions` (plan D13; SC-001).
  - Files: `tests/model_golden/analytic.py`, `tests/model_golden/cases.py`, `tests/model_golden/stages/010.yaml`, `tests/model_golden/stages/011.yaml`, `tests/model_golden/cases/an_domain_fault/`, `tests/model_golden/cases/an_regions/`
  - Needs: T001
  - Wave: 2
  - Done when: `.venv/bin/python -m pytest tests/model_golden -k "an_domain_fault or an_regions or stage"` passes from the repository root, and `black --check` and `ruff check` pass on the changed Python files.
  - Context: Add `_domain_fault()` (box as `_fault_splay`; a domain fault plane x = 500 by `create_and_add_domain_fault` with rows of the model table named after it; the older group, a flat foliation, added before it so it is cropped to `>= 0`; the younger group added after it, cropped to `<= 0`) and `_regions()` (a foliation with a `positive` region on a flat source foliation with a stated point and vector; a fault with a `negative` region on a source foliation with a stated point and vector; a second foliation region with no point and no vector). Use `RegionEverywhere`/`PositiveRegion`/`NegativeRegion` of `LoopStructural/utils/regions.py` and `add_region`. Register in `MODELS`, `_CHECKS`, `cases.py` `ANALYTIC_CASES`.
    Run `python -m tests.model_golden.regenerate --write --reason "spec 026: domain fault and region references" --case an_domain_fault` and the same for `an_regions`. Add `an_domain_fault` to `stages/010.yaml` and `011.yaml` only if `case_tags` gives no excluded tag (`test_real_stage_files_list_the_cases_without_excluded_tags`). Python production code does not change.

- [x] T018 [US1] [M] Instruction fixtures of the domain faults and the `onlap_domain` reference files (plan D13, OP14, OP15).
  - Files: `tests/native/make_instruction_fixtures.py`, `tests/native/make_onlap_domain.py`, `packages/loop_model_core/tests/data/instructions/`, `packages/loop_model_core/tests/data/onlap_domain/`
  - Needs: T017
  - Wave: 3
  - Done when: the two scripts run with `.venv/bin/python` from the repository root and write the files; `black --check` and `ruff check` pass on the scripts; `git status` shows only the new fixture files and the new entries.
  - Context: `make_instruction_fixtures.py`: add `"an_domain_fault": "<domain fault name>"` to `CASES` (`_native_build.make_job` accepts the plain builder of a domain fault), and the domain fault of `onlap_domain` if the script can load that model. Run only the new names (the `build(name)` dispatch); other fixtures must not change.
    `make_onlap_domain.py` (numpy docstrings, type hints): build `onlap_domain` with `tests/fault_evaluation/models.py`, write `recipe.yaml` (`to_recipe_dict(data_reference="data.csv")`), `data.csv`, and `reference.npz` with the 166 `points`, `model_ids` and the value of each feature at the points, from `tests/fault_evaluation/data/onlap_domain.npz`, into `packages/loop_model_core/tests/data/onlap_domain/`.

- [x] T019 [US1] [M] Golden test of the domain fault cases: instructions, unit ids, values, no Python (FR-002, FR-014; SC-001, SC-002, SC-003, SC-008).
  - Files: `packages/loop_model_core/tests/golden_domain_fault.rs`
  - Needs: T008, T016, T018
  - Wave: 7
  - Done when: `cargo test --release --test golden_domain_fault` passes in `packages/loop_model_core`.
  - Context: Pattern of `tests/golden_splay_fault.rs`: `v3_recipe_of` (converter), `fresh`/`golden`, `same_within` 1e-9 for the instruction JSON (`Model::instructions(<domain fault>)` against `tests/data/instructions/an_domain_fault.json`), ids on the cell centres with a margin of 1e-3 x the largest box side from a unit boundary, a crop or a fault (SC-002), values within 1e-3 x the largest box side and the same NaN points (SC-003).
    `onlap_domain`: the recipe and reference of `tests/data/onlap_domain/` with the same margins at its 166 points. If the conversion fails, do not ignore the test: stop and report the exact conversion error (OP14 condition: the orchestrator sends it to the managing session; a small fix in the domain fault handling of the converter is made in this spec).
    SC-008: the cases build from the recipe to unit ids in the Rust process only (no Python call exists in the path; state it in a test comment).
    Tolerance rule: do not change a tolerance; report numbers.

- [x] T020 [US2] [M] Golden test of `an_regions`: values and unit ids inside the support of each region source (FR-007; SC-001, SC-002, SC-003).
  - Files: `packages/loop_model_core/tests/golden_regions.rs`
  - Needs: T008, T012, T016, T017, T023
  - Wave: 8
  - Done when: `cargo test --release --test golden_regions` passes in `packages/loop_model_core`.
  - Context: Pattern of `tests/golden_splay_fault.rs`. Compare only the points inside the support of each region source (FR-007 difference 2) and farther than 1e-3 x the largest box side from a boundary. The region with no point and no vector: the engine point comes from FR-009, Python from the first query point below 0 (FR-007 difference 1): compare the values only where the source has a value. Tolerance rule: do not change a tolerance; report numbers.

- [x] T023 [US2] [M] Fix the 2 Python region bugs, then regenerate `an_regions` with no patch and with an `everywhere` entry (managing session answer, 2026-12-18).
  - Files: `LoopStructural/modelling/core/_recipe_loader.py`, `LoopStructural/utils/regions.py`, `tests/unit/modelling/test_region_loader_026.py`, `tests/model_golden/analytic.py`, `tests/model_golden/cases/an_regions/`
  - Needs: T012, T017
  - Wave: 7
  - Done when: `.venv/bin/python -m pytest tests/unit/modelling/test_region_loader_026.py` fails before the fix and passes after; `.venv/bin/python -m pytest tests/model_golden -k "an_regions or stage"` passes; the existing Python tests of regions and of the recipe loader pass (`.venv/bin/python -m pytest tests -k "region or recipe" -q`), with no new failure against `baseline.md`; `.venv/bin/ruff check` passes on the changed files.
  - Context: Bug 1: `_region` (`_recipe_loader.py` about :193) passes `region.point` and `region.vector` as lists to `PositiveRegion`/`NegativeRegion`; `regions.py` about :77 fails with "list indices must be integers or slices, not tuple". Fix: convert each with `np.asarray(..., dtype=float)` when it is not None. Bug 2: `RegionEverywhere()` (`regions.py` about :26) raises TypeError because the base `__init__` needs `feature`; give it a `feature=None` default. Change only these two places (no API change, a bug fix). One unit test for each in the new test file (numpy docstrings, type hints).
    Then in `analytic.py` `_regions()`: add a foliation with a `RegionEverywhere` entry, remove any patch of `_region`, and run `python -m tests.model_golden.regenerate --write --reason "spec 026: region references with the loader fix" --case an_regions`. Report the new feature list of the recipe. The orchestrator commits this task with a `fix(...)` message.

- [x] T024 [US2] [M] Engine test of FR-007 difference 2: outside the support of the source, the side comes from the sign of the clamped source value (OP5), also where Python's d sign differs (managing session, 2026-12-18).
  - Files: `packages/loop_model_core/tests/regions.rs`
  - Needs: T012, T020
  - Wave: 9
  - Done when: `cargo test --release --features recipe --test regions` passes in `packages/loop_model_core`.
  - Context: Add one test `s4_outside_the_support_the_side_is_the_sign_of_the_clamped_source_value` to tests/regions.rs, with the helpers of that file. The box is 0..1000 on each axis (check `recipe_text_raw` in tests/common). A domain fault source `D` (rows in the model table, `feature_name` column, as `domain_source`) is the tilted plane with the value v = (x - 500) + 2 (z - 500): value rows on that plane (value 0) and normal rows with the unit normal of (1, 0, 2). A domain fault support has no domain growth: buffer 0.2, so its nodes start at -200 on each axis. A foliation holder `H` (value z, as the other holders of the file) has a domain growth to -300, so H has values at z = -250. `H` has the region entry `{"kind": "positive", "feature": "D", "point": [500, 500, 500], "vector": [1, 0, 0]}`. Point P = (550, 500, -250) is outside the support of D and inside the support of H. Python's rule gives d = (P - point) · vector = 50 > 0 (positive side). The engine clamps P into the support of D: v(550, 500, -200) = 50 - 1400 < 0 (negative side), so `evaluate_feature("H", P)` is NaN. Point Q = (550, 500, 1250): the clamped value is 50 + 1400 > 0 and d = 50 > 0, so H has a finite value at Q. Assert both, and assert that `evaluate_feature("D", P)` gives NaN or that P is outside the support (state which in a comment). Write in a comment that this is FR-007 difference 2 and OP5 (`SupportField::value_extended`). If the engine gives another result, do not change the test to pass: report the values.

## Phase 7: Finish

- [x] T021 [Finish] [M] `ROADMAP.md`: decision entry for the domain fault event, the domain crops and group split of OP2, and the FR-007 differences; the step row of spec 026 (FR-018).
  - Files: `ROADMAP.md`
  - Needs: T015, T019, T020
  - Wave: 9
  - Done when: `ROADMAP.md` has the entry and the row; `git diff ROADMAP.md` changes no other step.
  - Context: Write in the form of the 024 and 025 rows (step list near line 327) and their decision entries. Name: the event (positive and negative lists, crops at value 0, one column for each side, one shared basement, the positive side on the zero surface), the load errors (FR-019, FR-020, FR-021, cross-list relations), the domain crops and the group split of OP2, and the FR-007 differences (FR-009 rule; the sign outside the support).

- [x] T022 [Finish] [M] Final checks, `specs/README.md` and `verification.md`.
  - Files: `specs/README.md`, `specs/026-native-domain-faults-regions/verification.md`
  - Needs: T001, T002, T003, T004, T005, T006, T007, T008, T009, T010, T011, T012, T013, T014, T015, T016, T017, T018, T019, T020, T021, T023, T024
  - Wave: 10
  - Done when: `verification.md` has the results of: in `packages/loop_model_core` `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (also `--features parallel`), `cargo test --release --no-fail-fast` and `cargo test --release --features parallel --no-fail-fast`; in `packages/loop_interpolation_core` `cargo test --release --no-fail-fast`; from the root `ruff check LoopStructural packages`, `.venv/bin/python -m pytest packages/loop_interpolation/tests`, `.venv/bin/python -m pytest tests/model_golden`; each FR and SC with its test; no new failure against `baseline.md`.
  - Context: Use the form of `specs/025-native-fold/verification.md`. Name the final commit. Update the 026 row of `specs/README.md` (built on `feat/026-native-domain-faults-regions`). List each task marked `[!]` with its reason. Also record (orchestrator, 2026-12-18): (1) a section "Possible spec 020 defects": onlap_domain is ignored; the converter returns no error but gives the note "group group_0 has no unconformity to the group below: it becomes a free feature and its units are dropped: unit_0_high, unit_0_low"; cause: `age_order` (rule R3) makes group_1 older from its cut `keep: below` of group_0, and `keep_groups` (rule R5, examples/convert_recipe/convert.rs about line 870, `entry_of(&below.feature, Onlap)`) accepts an onlap entry only on the lower group, but the entry is on group_0, the younger group; 59 of 158 compared ids differ at the 166 points; a recipe with the same onlap pattern and no domain fault fails the same way: the ignored test `groups_onlap_entry_of_the_younger_group_gives_an_onlap` in tests/convert_v2.rs waits for the fix. (2) The two Python fixes (T023, commit daf87ae5): `_region` converts point and vector with `np.asarray(..., dtype=float)`; `RegionEverywhere` has `feature=None`; an_regions made again with no patch and with an `everywhere` entry. (3) Engine fixes found by T019 that match Python: a domain fault support has no domain growth (Python has no `domain` build argument), and a domain fault with no `tol` gets no `tol` solver setting. (4) tests/fault_evaluation/test_native_field.py::test_unconformity_region_uses_native_path fails with and without the T023 change (not in baseline.md): check it at the start commit and report it. (6) Why the an_regions source dips (T020): with the flat source (value z - 250), `Model::update` failed with `Instructions { feature: "top", reason: "regions[0]: the gradient of the source source at the point has the length 0" }`. The entry of `top` (positive on `source`, no point, no vector) needs the horizontal gradient of FR-009; a flat source has none, and the spec edge case requires this error. Python passed because it takes the vector from the first query point (FR-007 difference 1). The source is now z - 250 - 0.2 (x - 500). Coverage kept: `upper` and `fault` still have a stated point and vector; the golden test compares only the points inside the support of each source (FR-007 difference 2); the zero-gradient error stays covered by tests/regions.rs `s4_a_gradient_of_length_0_is_an_error_that_names_the_feature_and_the_entry` (a flat source). (5) The v3 recipe cache of tests/common/v3.rs is keyed by the converter hash and the case name only: a changed v2 recipe needs its cache folder in target/tmp/v3 removed.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T003, T006, T009, T010, T011, T013, T014, T016, T017 | 0 | 10 |
| 3 | T004, T018 | 0 | 2 |
| 4 | T005 | 0 | 1 |
| 5 | T007 | 0 | 1 |
| 6 | T008, T012 | 0 | 2 |
| 7 | T015, T019, T023 | 0 | 3 |
| 8 | T020 | 0 | 1 |
| 9 | T024, T021 | 0 | 2 |
| 10 | T022 | 0 | 1 |

## Critical path

T001 -> T002 -> T004 -> T005 -> T007 -> T012 -> T023 -> T020 -> T021 -> T022

## Dependencies

- S1 (history): T003 and the test T002, then T004, then T005.
- S2 and S3 (build, lookup): T007 needs T005, the test T006 and the field items
  of T010; T008 needs T007.
- S4 (regions): T012 needs T007, the test T009, T010 and T011. T013 changes the
  old blocked-link tests, alone.
- S5 (save, load): T015 needs T008, T012 and the test T014.
- S6 (references): T016 (converter) and T017 (Python cases) start at once;
  T018 needs T017; T019 and T020 need the engine and the references.
- T023 fixes the 2 Python region bugs and regenerates `an_regions` before T020.
- Finish: T021 (`ROADMAP.md`), then T022 (checks, `verification.md`).
