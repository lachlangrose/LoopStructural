# Tasks: Build folds in the Rust engine

**Input**: `specs/025-native-fold/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 017 to 021 and 029 built (branch `feat/029-pli-orthogonal-weight`, commit `40fdb604`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 13. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/025-native-fold`, made from
  `feat/029-pli-orthogonal-weight` (commit `40fdb604`). Spec 024 is built
  beside this spec from the same commit. If the 025 documents on
  `docs/021-028-specs` are newer than on the build branch, take the newer
  files.
- Spec 024 also changes `instructions/mod.rs` (blocked rule), `impact.rs`,
  `model/build.rs`, `api.rs` and `load.rs`. This spec changes other parts of
  these files. The second branch to merge does a text merge only (plan
  "Cascade").
- Build commands: use `.dev-tools/project.json`. In `packages/loop_model_core`
  and `packages/loop_interpolation_core`: `cargo check --all-targets`,
  `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a
  time (there is no cargo lock script). In `packages/loop_model_core_py`:
  `cargo check --all-targets`. From the repository root:
  `python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
  `ruff check LoopStructural packages`, `black --check <files>`.
- Known failures can exist on the base. The rule is "no new failure". T001
  records the base.
- Open points: OP1 to OP14 are answered in `plan.md` ("Answers": the
  defaults apply). No task is blocked.
- P2 rule: P2 mesh solves are parked (spec 030; ROADMAP decision of spec 029).
  A Rust test that runs a P2 solve and takes more than 60 s in release gets
  `#[ignore = "P2 mesh solves parked; see spec 030"]`. PLI and FDI tests are
  never ignored. A test that only reads P2 instructions or fits a profile (no
  solve) is not ignored.
- Tolerance rule: if a comparison with Python fails, do not change a
  tolerance. Measure, report the numbers and ask the maintainer (spec risk 1).
- A task that finds a "Not verified" item of the plan to be false stops and
  reports.
- Hot files: `src/api.rs` is a chain (T023, T029, T032, T033, T035, T036).
  `src/instructions/mod.rs` is a chain (T023, T024, T025, T029).
  `src/instructions/fold.rs` is a chain (T023, T025, T026, T027).
  `src/lib.rs`: T014, T023, T035. `tests/update_fold.rs`: T031, T034.
  `tests/golden_fold.rs`: T038, T039. `ROADMAP.md`: T008, T040.
- No timing task: the plan has no run-time measurement.
- Paths without a prefix in a `Context` are under `packages/loop_model_core/`.
  Python model paths are under `LoopStructural/modelling/`.
- Changes from the plan text (see the report of the tasks step): the S4 tests
  with Python numbers are unit tests in the `fold_fit` files (the module is
  `pub(crate)`, so `tests/fold_fit.rs` cannot call it); `FoldReport`,
  `FoldInstructions` and the 3 public API methods are made as stubs in T023,
  because the S5 instructions need them and the S6 build fills
  `frame_slots`; SC-002 reads `fold_instructions(..).fold`, because
  `fold_report` needs a built feature.

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the base results and check the Python facts of plan D1.
  - Files: `specs/025-native-fold/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts (passed, failed, ignored) of `packages/loop_model_core` and `packages/loop_interpolation_core`, the 4 fold golden results, and the result of each D1 fact (a) to (d) and of the 4 "Not verified" items of the plan.
  - Context: Run in `packages/loop_model_core` and `packages/loop_interpolation_core`: `cargo test --release`. From the root: `pytest tests/model_golden -k "an_fold or ex_fold"`, `ruff check LoopStructural packages`, `python3 packages/loop_common_core/tools/check_layers.py`.
    D1 facts, by reading and short Python runs on the golden recipes: (a) OP1: the angle points of a folded feature are `builder.data` (raw), not restored: print the first rows of both for the `faulted_fold` model of `tests/fault_evaluation/models.py`. (b) OP14: `cgw` (0.0) and buffer (0.1) of each fold job of `an_fold`, `ex_fold_1_folded_foliation`, `ex_fold_2_refolded_folds`, `ex_fold_3_p2_fold`. (c) `LoopStructural/modelling/features/fold/_svariogram.py` and `fold_function/` against the `loop_interpolation` copies: equal, or the list of differences. (d) the row count of each data family of `an_fold` s0 in the Python interpolator, against gradient rows converted to normal rows.
    Also: does the Python Fourier fit converge for each folded feature of the 4 cases?
    Check that `packages/loop_interpolation_core/src/mesh_method/support.rs` has the comment "spec 025 decides" in `gradient_rows`, and `src/fields_file.rs` writes `"folds": {}`. If a fact differs from the plan, stop and report. Change no code.

## Phase 2: Stage S2, measure weight of the fold rows (US1, FR-021, FR-023)

- [x] T002 [P] [US1] [M] Test: the Python fold rows have the measure weight (FR-021).
  - Files: `packages/loop_interpolation/tests/test_discrete_fold_interpolator.py`, `packages/loop_interpolation/tests/test_p2_fold_interpolator.py`
  - Needs: T001
  - Wave: 2
  - Done when: `pytest packages/loop_interpolation/tests/test_discrete_fold_interpolator.py packages/loop_interpolation/tests/test_p2_fold_interpolator.py` FAILS before T003 (the changed tests), then passes after T003.
  - Context: `test_discrete_fold_interpolator.py` `test_fold_constraints_use_element_volume_weighting` (about line 278): check `w == weight * fold_x * element_volume_factors(support)` for the orientation, axis and normalisation blocks, and that each row of `A` has unit length (row normalisation). Import `element_volume_factors` from `loop_interpolation._measure`.
    `test_p2_fold_interpolator.py`: the expected `w` at lines about 47, 50 to 78, 94, 158, 172 gets `* element_volume_factors(support, tet_idx)`. Rename `test_rows_have_no_volume_scaling` to `test_rows_have_the_measure_weight` (it checks the factor).
    Rules: numpy docstrings, type hints, py39; `black` line length 100; `ruff`.

- [x] T003 [US1] [M] Put the measure weight on the Python DFI and P2Fold orientation, axis and normalisation rows (plan D2, OP9).
  - Files: `packages/loop_interpolation/src/loop_interpolation/_discrete_fold_interpolator.py`, `packages/loop_interpolation/src/loop_interpolation/_p2_fold_interpolator.py`
  - Needs: T002
  - Wave: 3
  - Done when: `pytest packages/loop_interpolation/tests` passes; `ruff check packages/loop_interpolation` passes.
  - Context: `_discrete_fold_interpolator.py` `add_fold_constraints` (about lines 115 to 205): remove the `vol` computation, `A *= vol[:, None]` (3 times) and `B *= vol`. After the `weight` array is made and masked: `factor = element_volume_factors(self.support)` (import from `._measure`); each of the 3 families uses `w=weight * factor * fold_x`. Keep `B *= fold_normalisation` (the DFI target quirk). The regularisation call does not change (OP8).
    `_p2_fold_interpolator.py` `add_fold_constraints` (about lines 116 to 160): after `sq` is made and masked, `sq = sq * element_volume_factors(support, tet_idx)`. The comment "no volume factor: row normalisation would cancel it" becomes "the measure factor of spec 025 is on the weight; row normalisation does not cancel it".
    Commit message (release note, FR-023): `feat(loop_interpolation): fold rows have the measure weight`, body "Fold rows on a mesh change: orientation, axis and normalisation rows have the weight w * measure / reference measure". Rules: numpy docstrings, type hints, py39, black, ruff.

- [x] T004 [US1] [M] Write the fold row-weight fixtures and regenerate the fold mesh fixtures (plan D2, SC-013).
  - Files: `packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py`, `packages/loop_interpolation_core/fixtures/mesh/row_weights_fold_split_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/row_weights_fold_split_p2.json`, `packages/loop_interpolation_core/fixtures/mesh/fold_an_fold_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/fold_an_fold_p2.json`
  - Needs: T003
  - Wave: 4
  - Done when: `python packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py` writes the 4 files; `ruff check packages/loop_interpolation_core/fixtures` and `black --check packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py` pass.
  - Context: New function `build_fold_row_weights(name)` beside `build_row_weights` (about line 492). Support: `_support("fold_an_fold", order)` (the split grid); fold `_AnalyticFold` (line 250); data `_fold_observations()` (line 276).
    P1: a `DiscreteFoldInterpolator` with fold weights `fold_orientation 2.5, fold_axis_w 1.5, fold_normalisation 0.5, fold_norm -1, fold_regularisation (0.1, 0.02, 0.03)`, set up and not solved. P2: `P2FoldInterpolator` with the same weights and no regularisation, once with `sample_rule` `centroid` and once with `gauss4`.
    For each constraint block, write the `w` array and the element of each row, in the form of the 029 row-weight files; block names `fold orientation`, `fold axis`, `fold normalisation`, `fold regularisation 1`, `2`, `3`. P1 file also: a `StructuralFrameBuilder` on the same support with one value row on coordinates 0 and 1, and the `w` of the orthogonal block of coordinate 1 (block `frame orthogonal`).
    `main()` also writes `fold_an_fold_p1.json` and `fold_an_fold_p2.json` again (they change with FR-021). Rules: numpy docstrings, type hints, py39.

- [x] T005 [US1] [M] Test: the Rust fold rows and the fold frame rows have the measure weight of Python (SC-013).
  - Files: `packages/loop_interpolation_core/tests/mesh_measure_weights.rs`
  - Needs: T004
  - Wave: 5
  - Done when: `cargo test --release --test mesh_measure_weights fold_` in `packages/loop_interpolation_core` FAILS before T006 (the orientation, axis and normalisation rows have no volume factor), then passes after T006.
  - Context: Remove `p1_gradient_orthogonal_rows_have_no_volume_factor` (about line 370). Add `fold_rows_have_the_measure_weight_p1` and `fold_rows_have_the_measure_weight_p2`: load the mesh of `row_weights_fold_split_p{1,2}.json`; the fold fields of the analytic fold of `tests/mesh_fold.rs`; a `MeshMethod` (`new_pli` or the P2 constructor) with the same constraints; `row_weights()` blocks `gradient_orthogonal` (orientation rows, then axis rows), `gradient_norm` and the directional regularisation blocks, against the fixture blocks `fold orientation`, `fold axis`, `fold normalisation`, `fold regularisation 1..3`, row by row in element order, within `1e-12` relative. P2: both sample rules.
    Add `fold_frame_orthogonal_rows_have_the_measure_weight`: the `frame orthogonal` block against an `Observation::Tangent { element_weighted: true, .. }` block.
    Copy the helpers `array`, `flat`, `Case` of the file. Rules: `///` docs; clippy, fmt.

- [x] T006 [US1] [M] Put the volume factor on the Rust `gradient_rows` (plan D2).
  - Files: `packages/loop_interpolation_core/src/mesh_method/support.rs`, `packages/loop_interpolation_core/tests/mesh_fold.rs`
  - Needs: T005
  - Wave: 6
  - Done when: `cargo test --release` passes in `packages/loop_interpolation_core`; `cargo check --all-targets` passes in `packages/loop_interpolation_core_py`.
  - Context: `gradient_rows` (about line 126): the row weight is `weight * factor * v.volume_factor(e)` for `GradientOrthogonal` and `GradientNorm`, P1 and P2. Remove the comment at about line 41 ("Fold rows carry no measure factor ... spec 025 decides"). Doc: "Each row has the volume factor of its element (spec 025 FR-021)." Update the unit tests of `support.rs` that state the old weight.
    `tests/mesh_fold.rs`: change only a stated number that the regenerated `fold_an_fold_p{1,2}.json` (T004) moves; keep each tolerance. Report each change. Rules: `///` docs; clippy, fmt.

- [x] T007 [P] [US1] [M] Regenerate the 4 fold golden references with the reason of FR-021.
  - Files: `tests/model_golden/cases/an_fold/`, `tests/model_golden/cases/ex_fold_1_folded_foliation/`, `tests/model_golden/cases/ex_fold_2_refolded_folds/`, `tests/model_golden/cases/ex_fold_3_p2_fold/`
  - Needs: T003
  - Wave: 4
  - Done when: `pytest tests/model_golden -k "an_fold or ex_fold"` passes, and each changed `reference.json` has the reason text.
  - Context: From the root: `python tests/model_golden/regenerate.py --write --reason "spec 025 FR-021: fold rows have the measure weight" --case an_fold ex_fold_1_folded_foliation ex_fold_2_refolded_folds ex_fold_3_p2_fold`. Before the write, run without `--write` and record, for each case, the largest difference between the old and the new values. A case that does not change is "insensitive" (`ex_fold_1_folded_foliation` was insensitive to spec 029). Put the list in the task result (T041 copies it to `verification.md`). Change no code.

- [x] T008 [P] [US1] [S] Add the decision "Measure weight of the fold rows (spec 025)" to `ROADMAP.md` (FR-023).
  - Files: `ROADMAP.md`
  - Needs: T003
  - Wave: 4
  - Done when: `git diff ROADMAP.md` shows only the new section after the section "Measure weight of PLI and P2 mesh terms (spec 029)".
  - Context: Put this section after the last item of "### Measure weight of PLI and P2 mesh terms (spec 029)" (about line 371), with the build date:
    `### Measure weight of the fold rows (spec 025)` / `Decision date: <build date> (spec 025).`
    `- The fold orientation, fold axis and fold normalisation rows of DFI and P2Fold have the weight w * element volume / reference volume, in Python and Rust.`
    `- Python DFI no longer multiplies these rows by the raw element volume. Row normalisation cancelled that factor, so the weight now carries it.`
    `- The fold regularisation rows and the fold frame orthogonal rows have had the factor since spec 029.`
    `- This is a minor change. It needs no major-version note. The fold references are regenerated.`
    Change nothing else.

- [x] T042 [P] [US1] [M] Regenerate the 4 `loop_interpolation` fold goldens with the reason of FR-021 (plan "Answers", plan gap).
  - Files: `packages/loop_interpolation/tests/golden/golden_files/fold_sparse__DFI.json`, `packages/loop_interpolation/tests/golden/golden_files/fold_sparse__DFI.npz`, `packages/loop_interpolation/tests/golden/golden_files/fold_sparse__P2Fold.json`, `packages/loop_interpolation/tests/golden/golden_files/fold_sparse__P2Fold.npz`, `packages/loop_interpolation/tests/golden/golden_files/refolded_sparse__DFI.json`, `packages/loop_interpolation/tests/golden/golden_files/refolded_sparse__DFI.npz`, `packages/loop_interpolation/tests/golden/golden_files/refolded_sparse__P2Fold.json`, `packages/loop_interpolation/tests/golden/golden_files/refolded_sparse__P2Fold.npz`
  - Needs: T003
  - Wave: 4
  - Done when: `.venv/bin/python -m pytest packages/loop_interpolation/tests` passes; `git status` shows no other changed golden file.
  - Context: After T003, `test_matches_golden_field` and `test_matches_golden_constraints` fail for `fold_sparse` and `refolded_sparse` with `DFI` and `P2Fold` (the files hold the old fold row weights; no Rust test reads them). In `packages/loop_interpolation`: `.venv/bin/python -m pytest tests/golden --update-golden -k "fold_sparse or refolded_sparse"` (only these 4 cases; see `tests/golden/README.md`). Before the write, record for each case the largest difference of the field between the old and the new values. Check that the new constraint weights differ from the old ones only by the measure factor (the old weight becomes `w * element volume / reference volume`); a difference beyond that is a bug of T003: stop and report it. Put the numbers in the task result (T041 copies them to `verification.md`). The orchestrator commits with the line "Golden-reference-reason: spec 025 FR-021: fold rows have the measure weight". Change no code.

## Phase 3: Stage S3, recipe keys and positional folds (US1, US2)

- [x] T009 [P] [US2] [S] Add `SuppliedProfile` and the keys `axis_profile`, `limb_profile` to the recipe (plan D3, FR-007, FR-022).
  - Files: `packages/loop_model_core/src/recipe.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` and `cargo test --release --test recipe_read` pass in `packages/loop_model_core`.
  - Context: Near `pub enum ProfileType` (about line 165) add `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)] #[serde(tag = "type")] pub enum SuppliedProfile { #[serde(rename = "FOURIER_SERIES")] FourierSeries(FourierParams), #[serde(rename = "TRIGONOMETRIC")] Trigonometric(TrigonometricParams) }`, with the docs "A rotation profile that the recipe gives (FR-007). The engine does not fit it.", "`c0 + c1 cos(2 pi s / w) + c2 sin(2 pi s / w)` is the tangent of the angle.", "The trigonometric profile of Laurent 2016. The angles are in radians."
    `#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)] #[serde(deny_unknown_fields)] pub struct FourierParams { pub c0: f64, pub c1: f64, pub c2: f64, pub w: f64 }` and `pub struct TrigonometricParams { pub origin: f64, pub wavelength: f64, pub inflectionpointangle_min: f64, pub inflectionpointangle_max: f64 }` (same derives).
    `FoldSettings` (line 551), `FoldedFoldFrameSettings` (line 657), `FoldedFoliationSettings` (line 787) each get, in alphabetical place, with `#[serde(skip_serializing_if = "Option::is_none")]`: `/// The axis_profile key: a supplied fold axis rotation profile (FR-007).` `pub axis_profile: Option<SuppliedProfile>,` and `/// The limb_profile key: a supplied fold limb rotation profile (FR-007).` `pub limb_profile: Option<SuppliedProfile>,`.
    No struct literal of these 3 types exists in the crate today; if `cargo check` finds one, add `axis_profile: None, limb_profile: None`. Rules: `///` docs; fmt.

- [x] T010 [P] [US1] [S] Add the default fold settings `settings` to `FoldPlaceholder` (plan D3, OP11).
  - Files: `packages/loop_model_core/src/history/mod.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` and `cargo test --release --test history_read` pass in `packages/loop_model_core`.
  - Context: `pub struct FoldPlaceholder { name, frame: Option<String> }` (about line 227, `deny_unknown_fields`). Add after `frame`:
    `/// The default fold settings of the features that the event folds (FR-018, FR-022).`
    `#[serde(skip_serializing_if = "Option::is_none")]`
    `pub settings: Option<FoldSettings>,`
    Import `FoldSettings` from `crate::recipe`. The doc of the variant `HistoryEvent::Fold` (about line 62) becomes "A fold. The engine builds no fold for it. It folds the foliation of each older group (FR-018)." `src/relations.rs:107` matches with `..` and needs no change. Rules: `///` docs; fmt.

- [x] T011 [US1] [M] Test: supplied profiles, optional keys and positional folds (FR-007, FR-018, FR-019, FR-022, US1 scenarios 9 and 10).
  - Files: `packages/loop_model_core/tests/fold_history.rs`, `packages/loop_model_core/tests/recipe_read.rs`, `packages/loop_model_core/tests/history_read.rs`
  - Needs: T009, T010
  - Wave: 3
  - Done when: `cargo test --release --test fold_history` in `packages/loop_model_core` FAILS before T012 and T013, then passes after them; `cargo test --release --test recipe_read --test history_read` passes.
  - Context: New file. Copy the load helpers of `tests/history_relations.rs`. Cases of plan D9 `fold_history.rs`: (1) a supplied Fourier and a trigonometric profile load and round-trip with `save`; `w: 0`, a NaN and an unknown key each give `ModelError::Recipe` with the path `<feature>.settings.limb_profile`. (2) a recipe with no new key loads and builds as before. (3) one fold event `{kind: fold, name: f1, frame: s1, settings: {limb_wl: 500}}` after the group of `s0` (a `foliation`): the resolved `s0` (`definition().recipe()`) has `fold.fold_frame == "s1"` and `limb_wl == 500`. (4) `s0` a `folded_foliation` with `fold_frame: s2`, `limb_wl: 100`; event frame `s1` with `limb_wl: 500, svario: true`: resolved frame `s2`, `limb_wl` 100, `svario` true. (5) 2 fold events younger than a group with no own frame: `Recipe` error whose text names the group and both events; the same with an own `fold_frame`: no error (OP10). (6) a fault and a fold frame older than a fold event are not folded. (7) an event frame that is not a fold frame: `Recipe` error at `model.history[<i>].frame`. (8) an event with no frame: no feature changes. (9) `HistoryEdit::Replace` of the event with a new `limb_wl`: the impact is `NewSolve` of `s0` only.
    `recipe_read.rs`, `history_read.rs`: change an expectation only if the new optional keys change it; report each change.

- [x] T012 [US2] [M] Check the values of a supplied profile at load (plan D3).
  - Files: `packages/loop_model_core/src/definition.rs`
  - Needs: T009, T011
  - Wave: 4
  - Done when: `cargo test --release --test fold_history` case (1) passes in `packages/loop_model_core`; `cargo check --all-targets` passes.
  - Context: In `Definition::load` (about line 215), after the history resolve: for each feature with `limb_profile` or `axis_profile` (in `FoldedFoliationSettings`, `FoldedFoldFrameSettings`, or the `fold.settings` of a `Foliation`): each value is finite; a Fourier `w > 0`; a trigonometric `wavelength != 0`. Else `ModelError::Recipe { path: format!("{feature}.settings.limb_profile"), reason }` (or `axis_profile`). The reason names the value. Unknown keys are serde errors already (`deny_unknown_fields`). Rules: `///` docs; clippy, fmt.

- [x] T013 [US1] [M] Fold the function of each group older than a history fold event (plan D3, FR-018, OP10).
  - Files: `packages/loop_model_core/src/history/resolve.rs`
  - Needs: T010, T011
  - Wave: 4
  - Done when: `cargo test --release --test fold_history` cases (3) to (9) and `cargo test --release --lib history` pass in `packages/loop_model_core`.
  - Context: New `fn apply_fold_events(history: &[HistoryEvent], groups: &[HistoryGroup], spans: &[(usize, usize)], features: &mut [Feature]) -> Result<(), ModelError>`, called in `resolve_history_keeping` (about line 1310) after the `set_relations` loop and before `recipe.build_order()` (line 1364). `groups` and `spans` as in `derive_relations` (line 1160).
    For each group `g` (span end `last`): `events` = fold events at `i > last` with `frame: Some(_)`. If the function feature `f` of `g` has an own fold frame (`FoldedFoliation`, or `Foliation` with a `fold` block), its frame wins. Else, with `events.len() >= 2`: `ModelError::Recipe { path: "model.history[<i>]", reason: "the group {g} is older than the fold events {a} and {b}; give its feature an explicit fold_frame key" }`. With one event `e` (or the first): a `Foliation` with no `fold` and no `frame` block gets `fold = Some(FoldBlock { fold_frame: e.frame, settings: e.settings.clone() })`; a `frame` block: no change. Then merge the defaults: `fn merge_fold_settings(own: &mut FoldSettings, defaults: &FoldSettings)` and `fn merge_into_folded(own: &mut FoldedFoliationSettings, defaults: &FoldSettings)` copy each key that `own` does not set.
    An event frame that is not a declared `fold_frame` or `folded_fold_frame`: `Recipe { path: "model.history[<i>].frame", reason: "the fold frame {name} is not a declared fold frame" }`. Never fold faults or fold frames. Unit tests for both merge functions. Rules: `///` docs; clippy, fmt.

## Phase 4: Stage S4, the fit module (US2)

- [x] T014 [P] [Found] [M] Add the module `fold_fit` with its types and stub functions; move `pairwise_sum` (plan D4).
  - Files: `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/fold_fit/mod.rs`, `packages/loop_model_core/src/fold_fit/svariogram.rs`, `packages/loop_model_core/src/fold_fit/lm.rs`, `packages/loop_model_core/src/fold_fit/profile.rs`, `packages/loop_model_core/src/instructions/fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` and `cargo test --release --lib` pass in `packages/loop_model_core`.
  - Context: `lib.rs`: `#[cfg(feature = "recipe")] pub(crate) mod fold_fit;`. Copy the exact types and signatures of plan D4: `mod.rs` (`FoldData`, `fold_data`, `intersection_lineations`, `mean_lineation`, `axis_rotation_angles`, `limb_rotation_angles`; `pub mod svariogram; pub mod lm; pub mod profile;` with `pub use` of `Semivariogram`, `ProfileSource`, `ProfileFit`); `svariogram.rs` (`Semivariogram`, `peaks_and_troughs`, `semivariogram`); `lm.rs` (`LmResult`, `lmdif`); `profile.rs` (`ProfileSource { Supplied, Fitted { converged: bool } }`, `ProfileFit`, `fit_profile`). Each function body is `unimplemented!("spec 025 T0xx")`. Add `#[allow(dead_code)]` on the module until T033 uses it.
    Move `fn pairwise_sum(values: &[f64]) -> f64` (`instructions/fault.rs:198`) to `fold_fit/mod.rs` as `pub(crate)`, with its doc; `fault.rs` imports it from `crate::fold_fit`. Do not change its arithmetic. Rules: `///` docs; clippy, fmt.

- [x] T015 [P] [US2] [M] Test: the S-variogram and the wavelength guesses against Python (FR-006, SC-003).
  - Files: `packages/loop_model_core/src/fold_fit/svariogram.rs`
  - Needs: T014
  - Wave: 3
  - Done when: `cargo test --release --lib fold_fit::svariogram` in `packages/loop_model_core` FAILS before T019 (stub), then passes after T019.
  - Context: Unit tests in `#[cfg(test)] mod tests`. Get the numbers from a short Python run of `LoopStructural.modelling.features.fold.SVariogram(coordinate, angle)` (`find_wavelengths()`, `lags`, `variogram`, `npairs`) and of `find_peaks_and_troughs`. Paste them as constants (17 digits) and put the Python snippet in a comment above the constants.
    Profiles: (a) a sine profile of 50 points, wavelength 300, coordinate 0 to 1000; (b) the same with 5 NaN angles; (c) a profile with no peak (a straight line); (d) a profile with more than 200 lags (the Python step quirk: the step changes, the lag count does not); (e) `peaks_and_troughs` of an array with zeros and a NaN.
    Expected: `lags`, `variogram`, `npairs` within `1e-12` relative; `wavelengths` within `1e-9` relative (FR-008). A case where Python raises (fewer than 2 lags) gives `Err`.

- [x] T016 [P] [US2] [M] Test: the MINPACK `lmdif` port on the MINPACK test problems (OP7).
  - Files: `packages/loop_model_core/src/fold_fit/lm.rs`
  - Needs: T014
  - Wave: 3
  - Done when: `cargo test --release --lib fold_fit::lm` in `packages/loop_model_core` FAILS before T020 (stub), then passes after T020.
  - Context: Unit tests. `lmdif(f: &dyn Fn(&[f64], &mut [f64]), m: usize, x0: &[f64]) -> LmResult { x, info, nfev }`. Cases: (1) "linear function full rank" (MINPACK test problem 1, n = 5, m = 10, x0 = 1): the published final norm `sqrt(m - n)` and `x = -1`. (2) Rosenbrock (n = 2, m = 2, x0 = (-1.2, 1)): `x = (1, 1)`, `info` in 1 to 4. (3) `m < n`: `info == 0` and `nfev == 0` (no call). (4) a Fourier fit of 20 points against `scipy.optimize.leastsq` with the defaults (`ftol = xtol = 1.49012e-8`, `gtol = 0`, `maxfev = 200 * (n + 1)`, `epsfcn` = machine epsilon, `factor = 100`): `x` within `1e-10` relative and the same `nfev`; paste the scipy numbers and snippet as a comment.

- [x] T017 [P] [US2] [M] Test: the rotation angles and the intersection lineation against Python (FR-005, SC-002).
  - Files: `packages/loop_model_core/src/fold_fit/mod.rs`
  - Needs: T014
  - Wave: 3
  - Done when: `cargo test --release --lib fold_fit::tests` in `packages/loop_model_core` FAILS before T021 (stub), then passes after T021.
  - Context: Unit tests in `mod.rs`. Build a `ModelSnapshot` with a plane fold frame (coordinate 0 = x, coordinate 1 = y, as `plane_frame_model` of `tests/fold_build.rs`) and a `FoldSpec` with a constant axis (as `constant_axis_fold`). Data: 10 points with known normals of a fold (copy the Python numbers from a run of `FoldFrame.calculate_fold_limb_rotation`, `calculate_fold_axis_rotation`, `calculate_intersection_lineation` on the same frame; paste as constants with the snippet as a comment).
    Expected: `limb_rotation_angles` and `axis_rotation_angles` (angles and coordinates) within `1e-8` degrees; `intersection_lineations` within `1e-12`; `mean_lineation` with a NaN row gives NaN; empty data: limb gives `([0.0], [0.0])`, lineations give `Err`. `fold_data`: gradient rows first, then normal rows, raw (OP1).

- [x] T018 [P] [US2] [M] Test: the profile fit against Python (FR-006, FR-008, OP6).
  - Files: `packages/loop_model_core/src/fold_fit/profile.rs`
  - Needs: T014
  - Wave: 3
  - Done when: `cargo test --release --lib fold_fit::profile` in `packages/loop_model_core` FAILS before T022 (stub), then passes after T022.
  - Context: Unit tests of `fit_profile(kind: ProfileType, coordinate: &[f64], angle: &[f64], wavelength: Option<f64>, calculate_wavelength: bool) -> Result<ProfileFit, String>`. Numbers from a Python run of `FourierSeriesFoldRotationAngleProfile` and `TrigoFoldRotationAngleProfile` `.fit(...)` (paste as constants with the snippet as a comment).
    Cases: (1) a sine profile of 50 points, Fourier, `calculate_wavelength`: `converged`, `wavelength_guess` within `1e-9` relative, the fitted angle at each point within 0.1 degree. (2) the same with `wavelength: Some(400)`: the guess is 400. (3) 3 points (`m < n`): `converged == false`, the guess is kept. (4) a guess of 0 (no wavelength, a profile with no peak): `Err` with "give the wavelength". (5) trigonometric: `converged == false`, origin = mean coordinate, wavelength = guess, min = max of `arctan(deg2rad(angle))`, max = 0 (OP6). (6) a Fourier fit that gives `w <= 0`: partial update, `converged == false`.

- [x] T019 [US2] [M] Port the Python S-variogram (plan D4).
  - Files: `packages/loop_model_core/src/fold_fit/svariogram.rs`
  - Needs: T015
  - Wave: 4
  - Done when: `cargo test --release --lib fold_fit::svariogram` passes in `packages/loop_model_core`.
  - Context: Port `LoopStructural/modelling/features/fold/_svariogram.py` (`SVariogram` with no step, no nsteps, no lags; `initialise_lags`, `calc_semivariogram`, `find_wavelengths`, `find_peaks_and_troughs`). Rules: NaN pairs removed; step `4 * nanmean(nanmin(dist))`; the `nsteps > 200` branch sets `step` only (the quirk); `np.arange(start, stop, step)` has `ceil((stop - start) / step)` values `start + k * step`; `tol = lags[1] - lags[0]`; pair test `dist > lag - tol / 2 && dist < lag + tol / 2` over all ordered pairs `(i, j)`, `i == j` included; means with `pairwise_sum` (NumPy order); NumPy `sign` (0 for 0; NaN is not equal to anything). `find_wavelengths` thresholds `py > 10`, `0.7`, `0.90`, `2 * wl1`; returns `[2 * range, 0]`, `[wl2]` (not doubled) or `[2 * wl1, 2 * wl2]`. Keep the order of the operations (spec risk 2). Rules: `///` docs; clippy, fmt.

- [x] T020 [US2] [M] Port MINPACK `lmdif` (plan D4, OP7).
  - Files: `packages/loop_model_core/src/fold_fit/lm.rs`
  - Needs: T016
  - Wave: 4
  - Done when: `cargo test --release --lib fold_fit::lm` passes in `packages/loop_model_core`.
  - Context: Port `lmdif.f`, `lmpar.f`, `qrfac.f`, `qrsolv.f`, `enorm.f`, `fdjac2.f` line by line, with the `enorm` constants (`rdwarf`, `rgiant`), column pivoting, and the forward-difference step `sqrt(max(epsfcn, epsmch)) * |x_j|` (`h = eps` when `x_j == 0`). Defaults of `scipy.optimize.leastsq`: `ftol = xtol = 1.49012e-8`, `gtol = 0`, `maxfev = 200 * (n + 1)`, `epsfcn = f64::EPSILON`, `factor = 100`, `mode = 1`. `info` 1 to 4 is a success. `m < n`: `info = 0`, no call. No new dependency. Rules: `///` docs (cite the MINPACK routine of each function); clippy, fmt.

- [x] T021 [US2] [M] Port the rotation angles and the intersection lineation (plan D4, OP1).
  - Files: `packages/loop_model_core/src/fold_fit/mod.rs`
  - Needs: T017
  - Wave: 4
  - Done when: `cargo test --release --lib fold_fit::tests` passes in `packages/loop_model_core`.
  - Context: Port `LoopStructural/modelling/features/fold/_foldframe.py`: `calculate_fold_axis_rotation` (projections on the plane of coordinate 0, `far = arccos - 90`, wrapped to [-90, 90]; coordinate = frame coordinate 1); `calculate_fold_limb_rotation` (projections on the plane normal to the axis, `flr = arcsin`; coordinate = frame coordinate 0; no points gives `([0.0], [0.0])`); `calculate_intersection_lineation` (coordinate 0 field only, no fault; no points is `Err`).
    Values and gradients: `ModelSnapshot::feature_values` and `feature_gradients(i, p, scale, threads)` (`src/model/eval.rs:63, 77`), with the frame faults. Limb axis: `deformed_orientation(view, fold, points, threads).1` (`src/model/fold.rs:132`); a constant axis is not made unit length. Divide each vector by its length in the Python order. Clip the `arccos` input to [-1, 1]; do not clip `arcsin`. `fold_data`: rows with finite `gx gy gz`, then rows with finite `nx ny nz`, raw (OP1). Rules: `///` docs; clippy, fmt.

- [x] T022 [US2] [M] Port the profile fit `fit_profile` (plan D4 steps 1 to 5, OP6).
  - Files: `packages/loop_model_core/src/fold_fit/profile.rs`
  - Needs: T018, T019, T020
  - Wave: 5
  - Done when: `cargo test --release --lib fold_fit` passes in `packages/loop_model_core`.
  - Context: Port `fold_function/_base_fold_rotation_angle.py` `fit`. (1) Guess (outside the try): if `calculate_wavelength`, `semivariogram(coordinate, angle)?.wavelengths[0]`; a given `wavelength` replaces it. Fourier: a wavelength `<= 0` or not finite is `Err("the wavelength guess is {w}; give the wavelength")`; guess `[0, 0, 0, w]`. Trigonometric: guess `[mean(coordinate), w, max(arctan(deg2rad(angle)))]`. (2) Finite points: coordinate and angle both finite. (3) Fourier: `lmdif` of `tan(deg2rad(angle)) - f(s; p)`; success = `info` 1 to 4. Trigonometric: the fit always fails. (4) Update in order: Fourier `c0, c1, c2`, then `w` (a `w <= 0` stops there); trigonometric `origin`, `wavelength`, `min` from the guess, then stop; `max` stays 0; a `min` outside `[-pi/2, pi/2]` also stops. (5) `converged` only if (3) and (4) succeed.
    Make the profile as `RotationProfile::Fourier { c0, c1, c2, w }` or `Trigonometric { origin, wavelength, min, max }` (`src/model/fold.rs`). Rules: `///` docs; clippy, fmt.

## Phase 5: Stage S5, fold instructions (US1, US4, US5)

- [x] T023 [Found] [M] Add the fold report types, `FoldInstructions` and the stubs of the 3 public fold methods (plan D5, D6).
  - Files: `packages/loop_model_core/src/model/fold.rs`, `packages/loop_model_core/src/instructions/fold.rs`, `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T014
  - Wave: 3
  - Done when: `cargo check --all-targets` and `cargo test --release --lib` pass in `packages/loop_model_core`; `cargo check --all-targets` passes in `packages/loop_model_core_py`.
  - Context: `model/fold.rs`: the types `AxisSource { Given([f64; 3]), MeanLineation([f64; 3]), Rotation(ProfileReport) }`, `ProfileReport { source: ProfileSource, profile: RotationProfile, angles, coordinate: Vec<f64>, svariogram: Option<Semivariogram> }`, `FoldReport { feature, frame: String, axis: AxisSource, limb: ProfileReport, invert_norm: bool }`, with the docs of plan D6. `ProfileSource` and `Semivariogram` come from `crate::fold_fit` (feature `recipe`; put the types under `#[cfg(feature = "recipe")]` if `model` builds without it).
    New `instructions/fold.rs`: `pub(crate) const FOLD_BUFFER: f64 = 0.1;` and `pub struct FoldInstructions { pub jobs: Vec<Job>, pub fold: Option<FoldReport>, pub warnings: Vec<String> }` with the docs of plan D5. `instructions/mod.rs`: `mod fold; pub use fold::FoldInstructions;`. `lib.rs`: re-export `FoldInstructions` beside `FaultInstructions`, and `AxisSource`, `FoldReport`, `ProfileReport`, `ProfileSource`, `Semivariogram`.
    `api.rs` `impl Model`: `pub fn fold_instructions(&self, feature: &str) -> Result<FoldInstructions, ModelError>`, `pub fn fold_report(&self, feature: &str) -> Result<FoldReport, ModelError>`, `pub fn evaluate_fold_frame(&self, frame: &str, coordinate: usize, points: &[f64]) -> Result<Vec<f64>, ModelError>`, each with the doc of plan D5 or D6 and the body `Err(ModelError::Instructions { feature: feature.into(), reason: "folds are not built yet (spec 025)".into() })`. Rules: `///` docs; clippy, fmt.

- [x] T024 [Found] [M] Accept `solver: lu` for fold kinds and share `cell_centres` and `coordinate_rows` (plan D5, OP4).
  - Files: `packages/loop_model_core/src/instructions/settings.rs`, `packages/loop_model_core/src/instructions/frame.rs`, `packages/loop_model_core/src/instructions/fault.rs`, `packages/loop_model_core/src/instructions/mod.rs`
  - Needs: T023
  - Wave: 4
  - Done when: `cargo test --release --lib instructions` and `cargo test --release --test instructions --test instructions_fault --test instructions_settings` pass in `packages/loop_model_core` (no behaviour change for foliations and faults).
  - Context: `settings.rs:11` `pub(crate) struct SharedSettings<'a>` gets `/// Accept solver "lu" (fold frames and folded features, spec 025 FR-013).` `pub allow_lu: bool`. `check_shared` (line 56) accepts `solver == "lu"` when `allow_lu`; else the present error. The 2 present literals (`instructions/fault.rs:697`, `instructions/mod.rs:258`) set `allow_lu: false`. `mesh_order` (line 42) does not change.
    Move `fn coordinate_rows(data: &PreparedData, c: usize) -> PreparedData` (`fault.rs:609`) and `fn cell_centres(grid: &StructuredGrid3D, step: usize) -> Vec<f64>` (`fault.rs:624`) to `frame.rs` as `pub(crate)`, with their docs; `fault.rs` imports them. Do not change their code. Add 1 unit test in `settings.rs`: `lu` with `allow_lu` passes, without it gives the present error. Rules: `///` docs; clippy, fmt.

- [x] T025 [US1] [M] Add `fold_mesh_order`, the settings view `fold_keys`, the fold weights and the stubs of the 2 instruction functions (plan D5, OP2, OP5, OP9, OP14).
  - Files: `packages/loop_model_core/src/instructions/fold.rs`, `packages/loop_model_core/src/instructions/mod.rs`
  - Needs: T009, T024
  - Wave: 5
  - Done when: `cargo test --release --lib instructions::fold` passes in `packages/loop_model_core`; `cargo check --all-targets` passes.
  - Context: `pub(crate) fn fold_mesh_order(feature: &str, method: Option<InterpolatorType>) -> Result<(Order, Option<String>), ModelError>`: `DFI` gives P1, `P2Fold` gives P2, no warning; `FDI`, `PLI`, `P1`, `P2` and `None` give P1 and the Python warning text (`_model_feature_factory.py:270-275`); `FDI_CN`, `P1_CN` give `Instructions` naming the feature and the method (FR-004).
    `struct FoldKeys<'a> { method, shared: SharedSettings<'a> (allow_lu: true), regularisation: Vec<f64>, fold: FoldSettings, frame: Option<FrameOrthogonality> }` and `fn fold_keys(feature: &Feature) -> Option<FoldKeys>`: `FoldedFoliation` reads `FoldedFoliationSettings`; `Foliation` with `fold` reads `ScalarSettings` and `fold.settings`; `FoldFrame` reads `FrameSettings`; `FoldedFoldFrame` reads `FoldedFoldFrameSettings` (`invert_fold_norm` false).
    `fn fold_weights(feature, order, keys) -> Result<(FoldWeights, Vec<String>), ModelError>` (`FoldWeights` of `model/build.rs:202`): from `fold_weights` only; P1 defaults orientation 10, axis 10, regularisation `[0.1, 0.01, 0.01]`, normalisation 1, norm -1, alignment `Warn`; P2 no regularisation, `sample_rule` `Gauss4`; P2 with `fold_regularisation`: `Instructions` "the fold weight fold_regularisation is not supported by P2Fold"; P1 with `sample_rule`: `Instructions`; `norm` = `fold_norm * fold_normalisation` (P1) or `fold_norm` (P2); each top-level fold weight key set gives the warning "the setting {key} of {feature} has no effect; use fold_weights.{key}" (OP5).
    `fn normals_to_gradients(data: &mut Data)` (normalisation weight `Some(0.0)`). `frame_instructions` and `folded_instructions` with the signatures of plan D5 and `unimplemented!()` bodies; `mod.rs`: `pub(crate) use fold::{frame_instructions, folded_instructions};`. Unit tests for each rule above. Rules: `///` docs; clippy, fmt.

- [ ] T026 [US5] [M] Make the instructions of a fold frame on FDI, PLI and P2 (plan D5 `frame_instructions`, FR-001, FR-014, OP13, OP14).
  - Files: `packages/loop_model_core/src/instructions/fold.rs`, `packages/loop_model_core/src/instructions/support.rs`
  - Needs: T025
  - Wave: 6
  - Done when: `cargo test --release --lib instructions::fold` passes in `packages/loop_model_core` with new unit tests of the jobs of an FDI and a PLI fold frame (3 jobs, names `{frame}__{c}`, targets, buffer 0.1, orthogonal rows, coordinate 2 with no data).
  - Context: Port of `build_fold_frame` and `StructuralFrameBuilder.build`. (1) `check_shared` with `allow_lu: true`; buffer default `FOLD_BUFFER`; `orthogonal_sample_rule` with FDI is an error; `step` default 10 (`step < 1` error); `w1 = w2 = w3 = 1`; `regularisation` scalar or 3 values (default `[1, 1, 1]`). (2) `support_geometry(bbox, buffer, nelements, faults)` (`instructions/support.rs:131`). (3) `data_tables(frame, &coordinate_rows(&data, c), frame_transform)` (`rows.rs:74`) for each coordinate; a coordinate 1 or 2 with no data gets one value row 0 at the middle node (spec 019 difference 6). (4) `reference = |c| Reference::Feature(slots[c])`; FDI: `frame_pairs` (`frame.rs:48`) with `cell_centres(&grid, step)`, scale `min(model step) / 10` (as `fault_instructions`); PLI and P2: `mesh_frame(&grid, order, frame, has_data, &orthogonality, reference)` (`frame.rs:98`). (5) Jobs `"{frame}__{c}"`, `Target::Feature(slots[c])`, `feature: Some(FeatureShell { order, regions: vec![] })`, `data_restored: false`, `warm_start: false`, `inputs.ridge_factor = Some(1e-8)`, solver settings of `solve_settings`; mesh jobs `MeshJob::fold: None`, `cgw = regularisation[c]`. Return `(FoldInstructions { jobs, fold: None, warnings }, excluded)`.
    Support buffer (plan "Answers", OP14 addition): add to `instructions/support.rs` `pub(crate) fn fold_support_geometry(bbox: &BoundingBoxEntry, b1: f64, b2: f64, nelements: f64, restore: Option<(&FaultChain, &[usize])>) -> Result<StructuredGrid3D, ModelError>`: the base grid of the model box grown by `b1` (the arithmetic of `grow`, as Python `with_buffer`) with the buffer `b2`, then the domain growth of `support_geometry` on the original model box. Share the code with `support_geometry` (no copy); `support_geometry` gives the same results as before. Comment: "Python grows the box of a fold kind twice (factory, then interpolator factory)". Remove the temporary `#[allow(dead_code)]` on `FOLD_BUFFER` (T023) and on the functions that this task calls (T025), and the `#[allow(unused_imports)]` of the `fold` re-export in `instructions/mod.rs` once it is used. `FoldKeys` facts (T025 result): `regularisation` is empty when the recipe gives none (this task applies `[1, 1, 1]`); `frame.step` is 0 when the recipe step is below 1 (this task gives the error); `frame.scale` is a 1.0 placeholder and `shared.model_position_tolerance` is false (this task sets both). A fold frame uses `b1 = buffer.unwrap_or(FOLD_BUFFER)`, `b2 = 0.2`. Unit test: `fold_support_geometry` of a box with `b1 = 0.1`, `b2 = 0.2` against stated numbers, and `b1 = 0` gives `support_geometry`.
    Follow `fault_instructions` (`instructions/fault.rs:660`) for the order of the steps. Rules: `///` docs; clippy, fmt.

- [ ] T027 [US1] [M] Make the instructions of a folded foliation, a foliation with a `fold` block and a folded fold frame (plan D5 `folded_instructions` steps 1 to 11, FR-002 to FR-005, FR-012, FR-015).
  - Files: `packages/loop_model_core/src/instructions/fold.rs`
  - Needs: T021, T022, T026
  - Wave: 7
  - Done when: `cargo test --release --lib instructions::fold` passes in `packages/loop_model_core` with new unit tests of a folded foliation on a plane frame (axis sources, supplied profile, `fold_normalisation: 0`, a frame with no valid value).
  - Context: Steps of plan D5: (1) entry kinds; `Foliation` with `frame` gives `Blocked`; other kinds `UnsupportedEvents`. (2) `fold_mesh_order`; a folded fold frame: coordinate 0 only; coordinates 1 and 2 are FDI jobs as `frame_instructions` steps 3 to 5, orthogonal against `slots[0]` and `slots[2]`. (3) `fold_weights`. (4) `def.prepared_data(feature)`; `data_tables`; `normals_to_gradients` if normalisation is `Some(0.0)`; `restore_data(chain, &frame, &order, &order, &data, threads)`; `data_restored: true`. (5) `fold_support_geometry` (T026) with `b1 = buffer.unwrap_or(FOLD_BUFFER)`, `b2 = 0.2` (folded foliation, foliation with `fold`) or `b2 = buffer.unwrap_or(0.2)` (folded fold frame, coordinate 0 and the FDI coordinates 1 and 2) (plan "Answers", OP14 addition); `mesh_job(&support, order, frame, weights)` (`support.rs:366`) with `cgw: cgw.unwrap_or(0.0)`, `steepness: 0.01`, `quadrature_points: None`. (6) `frame_slots[0]` and `[1]` need a finite value at one data point or more; else `Instructions` "the fold frame {frame} coordinate {c} has no valid value at the data points". (7) `FoldSpec { frame: [Reference::Feature(frame_slots[0]), Reference::Feature(frame_slots[1])], scale: [s, s], axis, limb, invert_norm }`, `s = min(model step) / 10`. (8) Axis: `fold_axis` gives `Constant`; else `av_fold_axis.is_some()` (OP3) gives `Constant(mean_lineation(intersection_lineations(..)?))`; else `axis_profile` (no fit) or `axis_rotation_angles` + `fit_profile(axis_profile_type or Fourier, .., axis_wl, axis_calculate_wavelength.unwrap_or(true))`; `axis_profile` with `fold_axis` or `av_fold_axis` gives the warning "axis_profile of {feature} has no effect" (OP12). (9) Limb: `limb_rotation_angles` always (FR-009); then `limb_profile` or `fit_profile(.., limb_wl, limb_calculate_wavelength.unwrap_or(true))`. (10) Fit `Err`: `Instructions` naming the feature and "limb" or "axis"; `converged == false`: warning "the fit of the {limb|axis} profile of {feature} failed; the first guess is kept". (11) `MeshJob::fold: Some(FoldJob { geometry, weights })`, `Target::Feature(slots[0])`, name `feature` or `"{feature}__0"`, `warm_start: false`. Fill `FoldReport` (`AxisSource`, `ProfileReport` with source, angles, coordinate, svariogram).
    The angles and the fit use the raw `FoldData` (OP1); only the job rows are restored. Remove each temporary `#[allow(dead_code)]` of `instructions/fold.rs` that this task makes unused (T025). Rules: `///` docs; clippy, fmt.

- [x] T028 [P] [US1] [M] Test: fold kinds are not blocked; the fold placeholder is supported (FR-017, FR-019, edge cases).
  - Files: `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/history_relations.rs`, `packages/loop_model_core/tests/unconformity.rs`, `packages/loop_model_core/tests/update_foliation.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test instructions blocked` and `cargo test --release --test history_relations placeholders` in `packages/loop_model_core` FAIL before T029, then pass after T029; `cargo test --release --test unconformity --test update_foliation` passes after T029.
  - Context: `instructions.rs` blocked test (about lines 745 to 790): remove `"folded"` from the list of blocked names; `"framed"` stays blocked. Add: a `fold_frame` with `regions` blocks itself and the feature that it folds; a foliation folded by a blocked frame is blocked; a foliation with a `faults` name that is not a fault is blocked. `rules_methods_that_are_not_supported_give_an_error_with_the_name` (line 270) does not change (a plain foliation with `DFI` stays an error).
    `history_relations.rs` `relations_placeholders_are_events_and_not_built` (about line 375): `fold_1` (no frame) is no longer in `not_built_events`; `intrusion_1` stays.
    `unconformity.rs`: add a test: a cut by a fold frame is blocked (the frame coordinate is not a foliation); a folded foliation as a base is not blocked. `update_foliation.rs`: change an expectation only if it says that a fold kind is blocked; report each change.

- [ ] T029 [US1] [M] Change the blocked rule and the supported events for fold kinds (plan D5, FR-017, FR-019).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T023, T025, T028
  - Wave: 6
  - Done when: `cargo test --release --test instructions --test history_relations --test unconformity --test update_foliation` and `cargo test --release --lib instructions` pass in `packages/loop_model_core`.
  - Context: `blocked_features` (`instructions/mod.rs:126`): `FoldFrame`, `FoldedFoliation`, `FoldedFoldFrame` are blocked only if `regions` is not empty or a name of `faults` is not a fault. A `Foliation` is blocked for `regions`, a `frame` block or a bad `faults` name; a `fold` block is not a reason. `DomainFault` stays blocked. The valid cut sources (`foliations`) also have folded foliations and foliations with a `fold` block; not fold frames or folded fold frames. The propagation loop looks at all kinds except `DomainFault`, and also blocks a feature whose fold frame (`faults_and_frame().1`) is blocked. Update the doc comment.
    `make_job` (line 240): a foliation with a `fold` block gives `Instructions` "use fold_instructions".
    `api.rs` `foliations` (line 216) also lists `EventKind::FoldedFoliation`. `unsupported_events` (line 187): `FoldFrame`, `FoldedFoliation`, `FoldedFoldFrame` are supported when not blocked; a `Fold` placeholder is supported when it has no frame or its frame is not blocked; `Intrusion` stays unsupported with `placeholders`. Update its doc.
    Until T033, a recipe with a fold kind can fail in `update`; list such failing tests in the result. Rules: `///` docs; clippy, fmt.

## Phase 6: Stage S6, build, reports and queries (US1, US3, US4, US5, US6)

- [x] T030 [P] [US1] [M] Test: the build of fold frames and folded features with stated results (US1, US4, US5, edge cases; plan D9 `fold_build.rs`).
  - Files: `packages/loop_model_core/tests/fold_build.rs`
  - Needs: T009, T023
  - Wave: 4
  - Done when: `cargo test --release --test fold_build s5_` in `packages/loop_model_core` FAILS before T033 (stubs), then passes after T033. The present `geometry_*` and `build_*` tests keep passing.
  - Context: Add the base model `fold() -> String`: the geometry of `an_fold` (`tests/model_golden/analytic.py`) inline; fold frame `s1` (FDI), folded foliation `s0` (DFI), flat foliation `g` (FDI). Copy `options`, `engine`, `with_keys` of `tests/update_abutting_fault.rs`; `PanicFactory` of `tests/instructions_faulted_fault.rs`.
    Tests `s5_*` of plan D9: scenario 1 (frame within `1e-2 * range` of the analytic frame for c = 0, 1; `s1` before `s0` in `report.built`); scenario 2 (`fold_weights: {fold_orientation: 5}` gives 5) and 7 (no solve with `PanicFactory`); scenarios 3, 4 (`AxisSource::MeanLineation`, `Rotation`); scenario 5 (DFI, P2Fold `centroid` and `gauss4`; `FDI` gives the OP2 warning; `P1_CN` gives `Instructions` naming `s0` and `P1_CN`); scenario 6 (`evaluate_ids` at 10 stated points); scenario 8 (`fold` block gives the same `fold_instructions`; `frame` block is blocked); story 4 (built order `s2, s1, s0`; `s1__0` mesh job with a fold, `s1__1`, `s1__2` FDI; `s2` with `solver: lu` builds; a foliation with `lu` is an error); story 5 (`s1` PLI and P2; coordinate 2 with no data); the edge cases of D9.
    P2 rule: a P2 solve test that takes more than 60 s gets `#[ignore = "P2 mesh solves parked; see spec 030"]`; PLI and FDI tests stay.

- [x] T031 [P] [US3] [M] Test: the update after each fold edit and the faulted fold (SC-006 to SC-009, US3, US6; plan D9 `update_fold.rs`).
  - Files: `packages/loop_model_core/tests/update_fold.rs`
  - Needs: T009, T023
  - Wave: 4
  - Done when: `cargo test --release --test update_fold s6_` in `packages/loop_model_core` FAILS before T033 (stubs), then passes after T033.
  - Context: New file, base model `fold()` as `tests/fold_build.rs` (copy it). Tests `s6_*`: SC-006: edit of `s1` data gives `built == [s1, s0]`; a fold weight of `s0` gives `[s0]`; `g` data gives `[g]`. SC-007: one test for each edit of FR-011 (`fold_axis`, `av_fold_axis`, `limb_wl`, `limb_calculate_wavelength`, `limb_profile_type`, `axis_wl`, `axis_profile_type`, `fold_weights.*`, `invert_fold_norm`, `limb_profile`, `axis_profile`): `built == [s0]` and `fold_report("s0").limb.source` is `Fitted { .. }` (or `Supplied`). SC-008: `limb_profile` with `fold_axis`: `limb.source == Supplied`, `limb.svariogram == None`, and the job uses the supplied parameters. US3 scenario 4: change `fold_frame` of `s0` to a second frame `s3`: `s0` is solved again. Scenario 5: a fit `Err` (wavelength 0) after an edit gives `Instructions` naming `s0`; `fold_report("s0")` and the values are those before the edit.
    SC-009 stated part: a fault on `s1`: built order fault, `s1`, `s0`; a fault on `s0` only: the limb angles equal the angles of the raw data (OP1); a change of the fault displacement gives `built` with `s0`. Edits use `Edit::Data` and `set_key` (`src/edit.rs`).

- [ ] T032 [US1] [M] Add the fold maps to the model and the bodies of `fold_instructions`, `fold_report`, `evaluate_fold_frame` (plan D5, D6).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T027, T029
  - Wave: 8
  - Done when: `cargo check --all-targets` and `cargo test --release --lib` pass in `packages/loop_model_core`; `cargo check --all-targets` passes in `packages/loop_model_core_py`.
  - Context: `Model` (line 116) and `Committed` (line 102) get `frame_slots: HashMap<String, [usize; 3]>` and `folds: HashMap<String, Arc<FoldReport>>`; the constructors (about lines 411, 429), `commit` (line 965) and `undo` (line 983) handle them as `fault_indices`. The place that drops a removed feature from `indices` also drops it from both maps.
    `fold_instructions`: a fold frame calls `frame_instructions` with its slots; a folded feature calls `folded_instructions` with `view` = the snapshot and `frame_slots[frame]`; a frame that is not in `frame_slots` or is stale gives `Instructions` "fold frame {name} is not built; call update"; the fault closure as in `instructions` (line 696).
    `fold_report`: not a folded feature gives `UnsupportedEvents`; not built gives `Instructions` "call update"; else a clone of `folds[name]`. `evaluate_fold_frame`: `feature_values` of `frame_slots[frame][coordinate]`; a coordinate > 2 or a frame not built gives an error. Rules: `///` docs; clippy, fmt.

- [ ] T033 [US1] [M] Build fold frames, folded foliations and folded fold frames in `update` (plan D6).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T030, T031, T032
  - Wave: 9
  - Done when: `cargo test --release --test fold_build --test update_fold s6_` and `cargo test --release` pass in `packages/loop_model_core` (also with `--features parallel`), except the `s7_` tests (T036).
  - Context: `build_native` (line 1318): the filter is "fault, or foliation, or fold kind". New arms in `self.order`: (a) fold frame, and coordinates 1 and 2 of a folded fold frame: slots from `frame_slots` or 3 new slots at the end of `model.features`; skip if built, not stale and no fault of its closure was built; else `frame_instructions`, `self.solve(model, jobs, vec![], report)`, `indices[name] = slots[0]`, `frame_slots[name] = slots`, push the warnings. (b) folded foliation or foliation with a `fold` block: skip as a foliation, but rebuild when its fold frame is in `report.built`; else `folded_instructions` with `view = &model`, solve, `folds[name]`, then `interface_values` as a foliation. (c) folded fold frame: one `folded_instructions` call, 3 jobs in one `solve`; store `frame_slots`, `indices`, `folds[name]`.
    Each instruction error is named by `name_feature` (US3 scenario 5); a failed build undoes the maps (`undo`). Remove `#[allow(dead_code)]` of `fold_fit` and the 2 `#[allow(unused_imports)]` on its `pub use` lines (T014). No change of `impact.rs` (plan D6). Rules: `///` docs; clippy, fmt.

## Phase 7: Stage S7, save and load (US7)

- [x] T034 [US7] [M] Test: save and load of a folded model give 0 solves and 0 fits (SC-010, FR-016).
  - Files: `packages/loop_model_core/tests/update_fold.rs`
  - Needs: T031
  - Wave: 5
  - Done when: `cargo test --release --test update_fold s7_` in `packages/loop_model_core` FAILS before T036, then passes after T036.
  - Context: Use `fold()`. `s7_save_and_load_give_no_solve`: `update`, `save_with_fields`, load with `PanicFactory`: `stale()` empty, `fold_report("s0")` equal except `svariogram == None` and `source == Fitted { converged: true }`, `evaluate_ids` equal, values within `1e-8 * 1000`. `s7_the_folds_key_has_the_python_keys`: the `folds` metadata of the file has `s0` with `fold_axis`, `invert_norm`, `fold_axis_rotation`, `fold_limb_rotation`; each profile has `type` (`FourierSeriesFoldRotationAngleProfile`), `rotation_angle`, `fold_frame_coordinate`, `params` (`c0 c1 c2 w`), `evaluation_points` (300 values from min to max of the coordinate). `s7_no_folds_key_leaves_the_folded_feature_stale`: a fields file without `folds`: `s1` is loaded, `s0` is stale. A fold frame saves 3 fields `s1__0`, `s1__1`, `s1__2`.

- [ ] T035 [US7] [M] Add the fold state to the fields file (plan D7).
  - Files: `packages/loop_model_core/src/fields_file.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/examples/convert_recipe/main.rs`, `packages/loop_model_core/tests/fields_file.rs`, `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/engine_update.rs`, `packages/loop_model_core/tests/instructions_fault.rs`, `packages/loop_model_core/tests/recipe_digest.rs`, `packages/loop_model_core/tests/update_abutting_fault.rs`, `packages/loop_model_core/tests/update_faulted_fault.rs`, `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T033
  - Wave: 10
  - Done when: `cargo test --release --test fields_file --test solved_fields --test recipe_digest` and `cargo check --all-targets` pass in `packages/loop_model_core`.
  - Context: `fields_file.rs`: `pub struct SavedProfile { kind: String, rotation_angle, fold_frame_coordinate: Vec<f64>, params: Vec<(String, f64)>, evaluation_points: Vec<f64> }` and `pub struct SavedFold { fold_axis: Option<[f64; 3]>, invert_norm: bool, fold_axis_rotation, fold_limb_rotation: Option<SavedProfile> }` (docs of plan D7; the Python `_profile_state` and `_fold_state` of `core/_recipe_io.py:182-270`). `SolvedFields` (line 51) gets `pub folds: BTreeMap<String, SavedFold>`. `load_solved_fields` (line 319) reads `folds` (absent or `{}` gives an empty map; a bad entry gives the `bad(path, ..)` error). `write_solved_fields(path, digest, fields, folds: &BTreeMap<String, SavedFold>)` (line 273) writes the map in place of `"folds": {}`.
    `lib.rs`: re-export `SavedFold`, `SavedProfile`. Each caller passes the map: `api.rs:629` an empty map (T036 fills it), `examples/convert_recipe/main.rs:45` `&fields.folds`, the tests (lines about `engine_update.rs:350`, `instructions_fault.rs:1254`, `recipe_digest.rs:92`, `solved_fields.rs:441, 459`, `update_abutting_fault.rs:1504`, `update_faulted_fault.rs:1251`, `update_mesh_fault.rs:2090`) an empty map. `solved_fields.rs:484` still expects `{}` for no fold. Add a round-trip test of 1 `SavedFold` in `tests/fields_file.rs`. Rules: `///` docs; clippy, fmt.

- [ ] T036 [US7] [M] Save the fold fields and the fold state; load them with no solve and no fit (plan D7).
  - Files: `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/load.rs`
  - Needs: T034, T035
  - Wave: 11
  - Done when: `cargo test --release --test update_fold` and `cargo test --release` pass in `packages/loop_model_core` (also with `--features parallel`).
  - Context: `api.rs` `solved_fields` (line 642) returns the fields and the folds: a fold frame and a folded fold frame give 3 fields `"{name}__{c}"`; a folded foliation 1 field `name`. The fold key is `name` (folded foliation) or `"{name}__0"` (folded fold frame); `fold_axis` is the constant axis or `None`; `kind` is `FourierSeriesFoldRotationAngleProfile` or `TrigoFoldRotationAngleProfile`; `evaluation_points` = `linspace(min(coordinate), max(coordinate), 300)`. `save_with_fields` (line 612) checks the fold kinds as foliations (stale gives `PendingEdits`).
    `load.rs` `model_from_fields` (line 507): a fold frame loads `"{name}__0..2"` into 3 new slots (a missing third field is a zero field on the support of the first, as a fault); conditions as a foliation. A folded feature loads only if its fold frame is loaded and the `folds` entry exists; its `FoldReport` from the entry (`source: Fitted { converged: true }`, `svariogram: None`); else it stays stale. `Loaded` (line 209) gets `frame_slots` and `folds`; `Model::from_recipe_*` copies them into `Model` and `Committed`. Load gives 0 solves and 0 fits. Rules: `///` docs; clippy, fmt.

## Phase 8: Stage S8, Python references and golden tests (US1, US2, US4, US5, US6)

- [x] T037 [P] [US1] [M] Write `make_fold_fixtures.py` and the fold reference files (plan D8).
  - Files: `tests/native/make_fold_fixtures.py`, `packages/loop_model_core/tests/data/folds/`
  - Needs: T003, T009
  - Wave: 4
  - Done when: `python tests/native/make_fold_fixtures.py` writes the files of plan D8 for the 4 cases and `faulted_fold`; `ruff check tests/native/make_fold_fixtures.py` and `black --check tests/native/make_fold_fixtures.py` pass.
  - Context: Import `_plain`, `_support`, `_tables`, `_load` of `tests/native/make_instruction_fixtures.py`. Output `packages/loop_model_core/tests/data/folds/<case>/` for `an_fold`, `ex_fold_1_folded_foliation`, `ex_fold_2_refolded_folds`, `ex_fold_3_p2_fold`: `frames.fields.npz` (the Python-solved fold frames in the format of `save_solved_fields`, digest of the v3 recipe that `tests/common/v3.rs` makes; `ex_fold_2`: `s2__0..2` and `s1__0..2`; if the file exists, load it and do not solve); `<feature>.json` for each folded feature (`jobs` as `make_instruction_fixtures.py` writes them with the fold dict of `_fold_dict` (`core/_native_build.py:337`), `fold_points`, `fold_vectors` (OP1 raw rows), `axis` (`{"given"}`, `{"mean_lineation"}` or `{"rotation"}`), `limb` and the axis profile each with `type`, `params`, `rotation_angle`, `fold_frame_coordinate`, `lags`, `variogram`, `npairs`, `wavelengths`, `wavelength_guess`, `fitted_angle`, `converged`; `norm_target`; `solve_order`); `recipe_supplied.yaml` (the v3 recipe with the Python profiles in `limb_profile` and `axis_profile`).
    `faulted_fold`: `_build_recipe("faulted_fold", solve=True)` of `tests/fault_evaluation/models.py`, v2 recipe writer, then the converter (`cargo run --example convert_recipe`), into `folds/faulted_fold/{recipe.yaml, data.csv, reference.npz}`; `reference.npz` has `points` (20 x 20 x 10 grid in the box), `values::folded_unit`, `values::fold_frame__0`, `ids`, limb `rotation_angle`, `fitted_angle`. Rules: numpy docstrings, type hints, py39.

- [x] T038 [US1] [M] Test: the fold instructions, the angles, the fit, no Python and the history fold event against Python (SC-001, SC-002, SC-003, SC-011, SC-012).
  - Files: `packages/loop_model_core/tests/golden_fold.rs`
  - Needs: T023, T037
  - Wave: 5
  - Done when: `cargo test --release --test golden_fold` in `packages/loop_model_core` FAILS before T033 (stubs), then passes after T036. Tolerance rule: on a failure after T036, report the numbers; do not change a tolerance.
  - Context: New file. Copy helpers of `tests/golden_abutting_fault.rs` (`options`, `v3_recipe_of`, `case_dir`, `golden`, `npz_bytes`, `npz_names`, `reference`) and of `tests/instructions_faulted_fault.rs` (`PanicFactory`, `CaseFolder`, `engine_with_fields`, `reference_json`, `same_within`).
    SC-001 (4 cases): load `recipe_supplied.yaml` with `frames.fields.npz` (no solve); `fold_instructions(feature)` against `jobs`: data tables, support, weights, settings, `FoldJob` (axis, profile parameters, `invert_norm`, weights, `norm`, `sample_rule`), `fold_norm_target` against `norm_target`; integers equal, numbers within `1e-12` relative. A fresh `update`: `report.built` against `solve_order` (`ex_fold_3_p2_fold`: this part only gets the P2 ignore rule).
    Fixture facts (T037 result): `frames.fields.npz` has the digest of the plain v3 recipe. To load `recipe_supplied.yaml` with it, the test reads it with `load_solved_fields` and writes it again to a temporary folder with `write_solved_fields(path, &recipe_digest(supplied_text, false)?, ..)` (no fixture change). `faulted_fold` data is `model_data.csv` (the converter name). `<feature>.json`: `jobs` has 1 job (3 for the folded fold frame `s1` of `ex_fold_2`), the `make_instruction_fixtures` keys plus `orthogonal` and `fold`; `fold.frame` indices follow the native slots (a frame takes 3 slots; `ex_fold_2` `s0` frame `[3, 4]`, `s1` frame `[0, 1]`); `axis` is `{"given"}`, `{"mean_lineation"}` or `{"rotation"}` (no case has a rotation axis; `axis_profile` null); the S-variogram keys are null when `*_calculate_wavelength` is false (`an_fold`); the P2 job (`ex_fold_3`) has `cells` = the node counts of its bucket grid, plus `buckets`, `n_nodes`, `n_elements`.
    SC-002: the recipe without supplied profiles, the same load: `fold_instructions(feature)?.fold` angles within `1e-8` degrees of `rotation_angle`. SC-003: `wavelength_guess` within `1e-9` relative; the fitted profile at each data point within 0.1 degree of `fitted_angle`.
    SC-011: `an_fold` from the recipe to `evaluate_feature` with `StandardFactory` (no Python). SC-012: `an_fold` with `s0` a `foliation` (no fold keys) and the history event `{kind: fold, name: f1, frame: s1, settings: <the fold keys of s0>}` after the units of its group: after `update` of both models, `fold_instructions("s0")` equal to the explicit one ("equal" as SC-001) and values within `1e-8 *` the largest box side.

- [ ] T039 [US1] [M] Test: re-solve tier, unit ids and the faulted fold against Python (SC-004, SC-005, SC-009).
  - Files: `packages/loop_model_core/tests/golden_fold.rs`
  - Needs: T038
  - Wave: 6
  - Done when: `cargo test --release --test golden_fold -- gold_resolve gold_ids gold_faulted` in `packages/loop_model_core` FAILS before T033, then passes after T036. Tolerance rule as T038.
  - Context: SC-004: `golden(case)` re-solve tier of spec 008 with the engine fit for the 4 cases; `an_fold` also passes its analytic measure (the measure function of `tests/model_golden/analytic.py`, ported as in `tests/golden_pli.rs`). `ex_fold_3_p2_fold` re-solve: P2 rule, `#[ignore = "P2 mesh solves parked; see spec 030"]` if it takes more than 60 s.
    SC-005: `evaluate_ids` of `an_fold` and `ex_fold_2_refolded_folds` against the stored ids, leaving out points nearer than `1e-3 *` the largest box side to a unit boundary; at least 99.5 % agree.
    SC-009: `folds/faulted_fold`: it builds; the fault is before the fold frame in `report.built`; limb angles within `1e-8` degrees of `rotation_angle`; values within the re-solve tier of `values::folded_unit`; stated check: at 20 points on each side of the fault, the value of `folded_unit` equals the value at the point moved back by the fault displacement within `1e-3 * range`.
    Test names start with `gold_resolve_`, `gold_ids_`, `gold_faulted_`.

## Phase 9: Finish

- [ ] T040 [Finish] [S] Record the step 8 status in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T006, T007, T008, T012, T013, T036, T039, T042
  - Wave: 12
  - Done when: `git diff ROADMAP.md` shows only the change of the step 8 line and 1 new dated entry.
  - Context: Step 8 line (about line 328): "8. Fold: fold frames and folded features (`specs/025-native-fold`, draft). The rotation profile is supplied or fitted in Rust. This changes spec 011 C-004, which keeps the fit in Python." Replace it with "8. Fold (`specs/025-native-fold`). Built on branch `feat/025-native-fold`. Fold frames (FDI, PLI, P2), folded foliations and folded fold frames (DFI, P2Fold) build from the recipe. The engine fits the rotation profiles (S-variogram guess, MINPACK fit) or reads supplied profiles. A history fold event folds the older groups. The fold rows have the measure weight. This changes spec 011 C-004."
    Add 1 dated entry after the entry of spec 029 (about line 1197): "- **<build date>:** Spec 025 (`specs/025-native-fold`) on branch `feat/025-native-fold`. Decision: see "Measure weight of the fold rows (spec 025)"." Simplified Technical English. Change nothing else.

- [ ] T041 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/025-native-fold/verification.md`
  - Needs: T040
  - Wave: 13
  - Done when: `verification.md` lists each command with its result, each FR and SC with its test, the result of the "Not verified" items of the plan, and there is no new failure against `baseline.md`.
  - Context: In `packages/loop_model_core` and `packages/loop_interpolation_core`: `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` (`loop_model_core` also `--features parallel`); `cargo test --release` (`loop_model_core` also `--features parallel`). `cargo check --all-targets` in `packages/loop_model_core_py` and `packages/loop_interpolation_core_py`. From the root: `python3 packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`; `black --check` on the changed Python files; `pytest`.
    Copy from T007 the old and new largest difference of each fold reference (or "insensitive"), and from T042 the numbers of the 4 `loop_interpolation` fold goldens. List the ignored P2 tests with their reason, the tests that T011, T028 and T035 changed, the limits of the plan "Gaps and limits" (OP1, OP2, OP6, OP8, SC-008 without a fit counter, one faulted reference, no S-variogram after load) and the answers to OP1 to OP14. Pass rule: no new failed test and no new ruff error. Say what was not run. Change no code.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T009, T010, T014, T028 | 2 | 3 |
| 3 | T003, T011, T015, T016, T017, T018, T023 | 0 | 7 |
| 4 | T004, T007, T008, T012, T013, T019, T020, T021, T024, T030, T031, T037, T042 | 1 | 12 |
| 5 | T005, T022, T025, T034, T038 | 0 | 5 |
| 6 | T006, T026, T029, T039 | 0 | 4 |
| 7 | T027 | 0 | 1 |
| 8 | T032 | 0 | 1 |
| 9 | T033 | 0 | 1 |
| 10 | T035 | 0 | 1 |
| 11 | T036 | 0 | 1 |
| 12 | T040 | 1 | 0 |
| 13 | T041 | 0 | 1 |

## Critical path

T001 -> T014 -> T023 -> T024 -> T025 -> T026 -> T027 -> T032 -> T033 -> T035 -> T036 -> T040 -> T041

## Dependencies

- T001 first. No task waits for an open point or another spec.
- S2 (measure weight): T002 -> T003 -> T004 -> T005 -> T006; T003 -> T007
  (references), T008 (`ROADMAP.md` decision).
- S3 (recipe): T009 (keys), T010 (event settings) -> T011 (tests) -> T012
  (profile check), T013 (positional folds).
- S4 (fit): T014 (stubs) -> T015 to T018 (tests) -> T019 to T021 (ports);
  T018, T019, T020 -> T022 (fit).
- S5 (instructions): T014 -> T023 (types, stubs) -> T024 (`lu`, moved
  helpers) -> T025 (method, keys, weights) -> T026 (frame) -> T027 (folded;
  also needs T021, T022). T028 (tests) and T025 -> T029 (blocked rule).
- S6 (build): T023 -> T030, T031 (tests); T027, T029 -> T032 (maps,
  queries); T030, T031, T032 -> T033 (build arms).
- S7 (save, load): T031 -> T034 (tests); T033 -> T035 (fields file) ->
  T036 (save, load).
- S8 (references): T003, T009 -> T037 (fixtures) -> T038 -> T039 (golden
  tests; they pass after T036).
- Finish: T006, T007, T008, T012, T013, T036, T039 -> T040 -> T041.
