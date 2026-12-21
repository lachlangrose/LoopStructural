# Verification: spec 033 vector type column

This file is written in ASD-STE100 Simplified Technical English.

## Base of the numbers

All numbers come from commit `4ed52857` (branch `feat/033-vector-type-column`), plus only the
document changes of T026 (`ROADMAP.md`, `specs/README.md`, this file). The base commit of the
spec is `38964e80`. Machine: macOS (Darwin 24.6.0), arm64. Worktree venv: `.venv`. The three
engine Python packages were rebuilt before the Python checks (check 5).

## Success criteria

| SC | Value | Result |
|---|---|---|
| SC-001 | `vector_columns.rs` `sc001_prepared_data_is_unchanged`: ok. The prepared data of each feature of each golden case has the same digest as on `38964e80` (difference 0; NaN equals NaN, -0.0 equals 0.0; see "Run decisions"). `convert_v2.rs` `sc001_converted_golden_cases_have_the_prepared_data_of_python`: ok. The cases with a split row stay inside the golden tolerance of spec 008 (the present golden tests pass). | pass |
| SC-002 | Each error case of story 2 and story 4 (scenario 4) has a test that checks the text of the error (rows, call, column): `data.rs` and `orientation.rs` unit tests, `convert_v2.rs`, `loop-model-cli` tests, and `tests/native/test_vector_columns.py` (97 passed). No failure in the run. | pass |
| SC-003 | 0.224 (new 1.735719625 s, baseline 7.742539084 s, 1 000 000 rows; limit 1.10). From `measurements.md`. First run 9.147 s (ratio 1.181) failed and was fixed; see "Run decisions". | pass |
| SC-004 | Rust `sc004_version_3_files_have_no_old_columns`: ok (version 3 files and the output tables of the engine have 0 uses). The grep of `examples/v2` has 31 hits at the T026 run; after the rewording of 3 comment lines (see check 11) every hit is accepted. | pass |
| SC-005 | `tests/native/test_vector_columns.py::test_sc005_setters_equal_table`: passes for each golden case (0 differences). | pass |
| SC-006 | `orientation.rs` `sc006_import_export_round_trip`: ok (10 000 random orientations, each angle within 1e-9 degrees). | pass |

FR coverage (from the plan table "Requirement coverage"): FR-001 to FR-015 by the `data.rs`,
`orientation.rs`, `convert_v2.rs`, command line and Python tests of tasks T003 to T024; FR-016
by check 12; FR-017 to FR-020 by `orientation.rs`, `convert_v2.rs`, command line and
`tests/native/test_vector_columns.py`; FR-021 by the `ROADMAP.md` subsection and the status log
line of T026.

## Checks

| # | Command | Result | Counts |
|---|---|---|---|
| 1 | `cargo test --workspace --release --no-fail-fast` | pass (exit 0) | 122 test binaries: 1934 passed, 0 failed, 38 ignored. The known failure `update_fault gold_uncut_advanced_1_gives_the_reference_unit_ids` is ignored in the code (`known failure OP8 (spec 019)`), so it does not run. |
| 2 | `cargo clippy --workspace --all-targets -- -D warnings` | pass (exit 0) | 0 warnings |
| 3 | `cargo clippy --workspace --all-targets --features parallel -- -D warnings` | pass (exit 0). The flag is accepted at workspace level. | 0 warnings |
| 4 | `cargo fmt --all --check` | pass (exit 0) | No difference. `git diff 38964e80 -- packages/loop_model_core/tests/common/mod.rs` is empty. |
| 5 | `maturin develop --release` in `loop_common_core_py`, `loop_interpolation_core_py`, `loop_model_core_py` (`CARGO_TARGET_DIR=$PWD/../../target/py`, `VIRTUAL_ENV=$PWD/../../.venv`) | pass (3 of 3, exit 0) | The first try failed with "Both VIRTUAL_ENV and CONDA_PREFIX are set". The run used `env -u CONDA_PREFIX`. |
| 6 | `.venv/bin/python -m pytest` (default run) | fail, 2 known failures | 2 failed, 4098 passed, 154 skipped, 160 deselected, 1 xfailed (1565 s). |
| 7 | `.venv/bin/python -m pytest -m golden_slow` | fail, 4 known failures | 4 failed, 80 passed, 23 skipped, 11 xfailed, 4 xpassed (2621 s). |
| 8 | `.venv/bin/python -m pytest -m example_gallery tests/examples` | pass | 37 passed, 5 deselected (861 s). |
| 9 | `.venv/bin/ruff check LoopStructural packages` | fail, 50 errors, not of this spec | 50 errors (8 fixable). |
| 10 | `.venv/bin/black --check` on the 26 Python files of `git diff --name-only 38964e80 -- '*.py'` | pass | 26 files would be left unchanged. |
| 11 | SC-004 grep of `examples/v2` | see below | 31 hits |
| 12 | `git diff 38964e80 -- LoopStructural examples/v1 tests/model_golden/cases` | pass | Empty (FR-016). |
| 13 | `cargo test --release -p loop-model-core --test vector_columns` (part of check 1) | pass | 2 passed: `sc001_prepared_data_is_unchanged`, `sc004_version_3_files_have_no_old_columns`. |

### Known failures (not of this spec)

Check 1: none fail. `gold_uncut_advanced_1_gives_the_reference_unit_ids` is ignored (390 of
464829 ids differ; known from spec 019).

Check 6 (default run): 2 failures.

- `tests/unit/modelling/test_diagnostics_frames.py::test_native_built_faulted_feature_has_no_assembled_residuals`
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`

Both names are in group 5 of `specs/029-pli-orthogonal-weight/baseline.md` (failures before spec
029). The first error is a residual list that is not empty; the second error is a tolerance
(`9.37e-4 <= 6.25e-4` of the native fault frame against the CG frame). Neither error names a
vector column, `strike`, `dip` or `polarity`. Neither test file changed in this spec, and
`git diff 38964e80 -- LoopStructural` is empty. The 30 failures of the 028 baseline are now 2;
28 of them do not fail in this run. I did not build a base worktree: the name match with the
recorded baselines and the error text were enough.

Check 7 (`golden_slow`): 4 failures, all in `tests/model_golden/test_example_cases.py::test_example_case_matches_reference[...]`:

- `ex_basic_6_unconformities_and_faults`
- `ex_basic_7_fault_parameters_a`
- `ex_basic_7_fault_parameters_b`
- `ex_basic_7_fault_parameters_c`

These 4 names are in the list "Failed tests of `pytest -m golden_slow` (8)" of
`specs/029-pli-orthogonal-weight/baseline.md` (same names as spec 023). The errors are unit id
agreement (0.034 > 0.005) and `nan` misfits of `strati2`: a Python (version 1) re-solve
problem with no vector column in it. `git diff 38964e80 -- tests/model_golden` is empty.
The other 4 names of that baseline list (`ex_basic_7_fault_parameters_d`,
`ex_fold_1_folded_foliation`, `ex_fold_3_p2_fold`, `fold_3_p2_fold` round trip) are marked as
known xfails and do not fail. The strict xfails `ex_advanced_1_map_with_faults` and
`an_abutting_fault` did not fail. No new failure name.

Check 9 (`ruff`): 50 errors, the same count as the base of spec 031 (`81712f6a`) and the
baseline of spec 029. The errors are in these files; none of them is changed by this spec
(`git diff --name-only 38964e80` has none of them):
`packages/loop_common_core/tools/{export_mesh_reference,measure_lookup_baseline,convert_text_mesh_to_tetgen}.py`,
`packages/loop_interpolation/tests/{test_cg_tolerances,test_cg_position_tolerance}.py`,
`packages/loop_link/src/loop_link/{objects,viewer,tool,selection,testing/fake_viewer}.py`,
`packages/loop_link/tests/{test_tool,test_selection,test_objects}.py`,
`LoopStructural/utils/_fault_block.py`,
`LoopStructural/modelling/core/{_native_build,_model_relationships}.py`.
Note: `git diff 38964e80 -- LoopStructural` is empty, so the 3 `LoopStructural` files are not
changed by this spec. The task text said 34 errors in 3 other packages; the run gives 50.
The extra 16 are in `LoopStructural/` and `loop_link/` files that this spec does not change.

### Check 11: SC-004 grep of `examples/v2`

Command: `git grep -n -w -E 'nx|ny|nz|gx|gy|gz|tx|ty|tz|strike|dip|polarity' -- examples/v2`.
31 hits. Output saved by the run; each hit and the reason:

| File and lines | Reason | Accepted |
|---|---|---|
| `1_basic/plot_1_data_preparation.py:92,93` (were 93,94) | Text about the import (`import_orientations` makes `vx vy vz` from strike and dip or `nx ny nz`). | yes |
| `1_basic/plot_1_data_preparation.py:89,90` | Were comment lines that described `tx ty tz` and `gx gy gz` as data frame headers. Removed after T026; the `vx vy vz` bullet now says what a tangent and a gradient are. | removed |
| `1_basic/plot_2_surface_modelling.py:67,69` | Text about the import of a version 1 table. | yes |
| `1_basic/plot_8_exporting.py:27` | Text: the table has version 1 columns; the example imports it. | yes |
| `2_fold/plot_1_adding_folds_to_surfaces.py:102` | Same: text about the import (strike and dip). | yes |
| `2_fold/plot_2_refolded_folds.py:75` | Same (`gx gy gz`). | yes |
| `2_fold/plot_3_p2_fold.py:31` | Same (strike and dip). | yes |
| `3_fault/plot_1_faulted_intrusion.py:22` | Same (`nx ny nz`). | yes |
| `3_fault/plot_2_fault_network.py:56-58` | Words "dip" and "strike" in the text about the geometry of a fault trace, not a column. | yes |
| `3_fault/plot_2_fault_network.py:70` | Column names of the version 1 `fault_orientations` frame given to the map processor; line 105 to 108 import the processor table. It is input of `processor`, not a model table. | yes |
| `3_fault/plot_2_fault_network.py:105` | Text about the import. | yes |
| `3_fault/plot_3_define_fault_displacement.py:104,109,111,112,139,149,165,166` | Keys of the fault displacement profile (`gx gy gz`) and the words "strike direction". These are the accepted displacement profile keys. | yes |
| `4_advanced/plot_1_model_from_geological_map.py:153,154,157,255` | Text about dropping `polarity` before the import, and the import call. | yes |
| `4_advanced/plot_1_model_from_geological_map.py:84` | Reworded after T026: the comment now says it is the version 1 input of the map processor and that the import makes `vx vy vz`. It keeps "strike" and "dip" as input text, as at `3_fault/plot_2_fault_network.py:70`. | yes |
| `4_advanced/plot_3_local_weights.py:45` | Text about the import (`nx ny nz`). | yes |

T026 flagged 4 comment lines. The orchestrator reworded them in the wave 9 commit (comment-only
change; black passes). No code line of `examples/v2` uses an old column in a model table.

## Run decisions

These decisions come from the "Answers" section of `plan.md`.

1. T008 also changes `src/test_v3.rs`. It imports the old columns of the version 2 golden
   cases and of the inline fixtures of `tests/data/instructions` with the `orientation`
   module, because those files do not change (FR-016).
2. SC-001 digest and the FAMILIES comparison of `convert_v2.rs` leave out the prepared
   `polarity` column. Reason: since this spec the import puts the sign into the vector and
   the prepared `polarity` is always 1.0; no engine code reads it as a value; the 6 golden rows
   with `polarity` 0 (`ex_advanced_1_map_*`) have zero vectors. The base digests were computed
   again on `38964e80` with this rule. The sign stays tested by the import tests.
3. The digest also leaves out the prepared rows with no observation (no number in `nx..gz`,
   `val`, `interface`, `l`, `u`, `pair_id`). Reason: the converter before this spec counted the
   `polarity` cell of a value row of a group as a vector cell and wrote an empty row next to
   the value row (75 rows in each of `an_domain_fault/older` and `/younger`). The new converter
   does not write them.
4. `prepared_data_equals_python` (`tests/data_prepare.rs`) also leaves out `polarity` and
   writes -0.0 as 0.0 before it compares the text of a value. Reason: the import flips the zero
   vectors of the `polarity` -1/0 rows of `ex_advanced_1_map_*`; only the sign of a zero
   component changes, and a zero vector has no direction. (The -0.0 comparison.)
5. New task T027 (wave 7) changes the 6 v2 examples that load a version 1 dataset
   (`1_basic/plot_8`, `2_fold/plot_1..3`, `3_fault/plot_1`, `4_advanced/plot_3`). They import
   the loaded table with `RecipeBuilder.import_orientations(...)`, and drop `polarity` first
   when version 1 applied it.
6. T018 also changes `tests/golden_fold.rs`: `sc012_history_fold_event_equals_the_explicit_fold`
   rewrites the copied `an_fold/data.csv` by fixed column positions of the old layout, and T016
   changed the columns of that file.
7. SC-003 failed first (9.147 s, ratio 1.181). Cause: the `#[serde(untagged)]` reader of
   `CellValue` builds a serde error for each failed variant of each text cell, and the new
   `vector_type` column is text. A visitor with the same mapping replaces it in `data.rs`
   (the CSV reader does not change). The test `cell_equivalence` compares it with a copy of the
   old reader on all JSON and YAML fixtures and edge cases. After the fix: 1.736 s (ratio
   0.224), so 9.147 s -> 1.736 s. The old layout shares the reader, so it also gets faster;
   the ratio uses the recorded base baseline (7.742539084 s).
8. Orchestrator and managing session answered OP1 to OP10 with the recommended defaults
   (D1 to D11 of `plan.md` as written).

## Pull request text

Title: `feat(engine): one vx vy vz column set and vector_type in version 3 tables`

Summary

- A version 3 table gives each orientation as `vx vy vz` and a text column `vector_type`
  (`normal`, `gradient` or `tangent`; any letter case; an empty cell is `normal`). The model
  never stores `strike`, `dip` or `polarity`.
- The engine load rejects `nx ny nz`, `gx gy gz`, `tx ty tz`, `strike`, `dip` and `polarity`
  with an error that names the row or the column. `prepare_data` is the one translation point:
  the internal prepared columns of the solve keep their names, so the solved values do not
  change (SC-001, difference 0).
- Explicit import and export: `Model.import_orientations`, `Model.export_orientations`,
  `RecipeBuilder.import_orientations` and `loop-model convert --orientations import|export`
  (with `--vector-type normal|gradient|tangent` for the import). The import reads the old
  vector columns and strike and dip, applies `polarity`, and splits a row with two vector sets.
  The export adds strike and dip (a tangent row count above 0 gives one warning).
- Converter path: the version 2 converter (`loop-model convert`) writes the new columns with
  the same import rule. A version 2 row with a vector and also a strike and a dip fails with
  an error that names the row.
- Builder: setters for each vector type (`RecipeBuilder`), and the v2 gallery examples import
  their version 1 data with `import_orientations`.
- SC-003: loading 1 000 000 vector rows takes 1.736 s, against the base 7.743 s (ratio 0.224;
  limit 1.10). A reader fix in `data.rs` (a visitor instead of `serde(untagged)`) makes the
  shared reader faster.
- Release: minor release of the engine package. Version 3 is not released, so this is not a
  break of a released format. The commits use `feat(engine): ...` (no `!`). No change to
  `.release-please-config.json`. `GeologicalModel` and the version 2 format do not change
  (FR-016).

Test plan

- [x] `cargo test --workspace --release --no-fail-fast`: 1934 passed, 0 failed, 38 ignored
- [x] `cargo clippy --workspace --all-targets -- -D warnings` (also with `--features parallel`)
- [x] `cargo fmt --all --check`
- [x] `pytest` (default run): 2 failed (known, in the baseline of spec 029), 4098 passed
- [x] `pytest -m golden_slow`: 4 failed (known, in the baseline of spec 023 and 029), 80 passed
- [x] `pytest -m example_gallery tests/examples`: 37 passed
- [x] `ruff check LoopStructural packages`: 50 errors, none in a file of this spec
- [x] `black --check` of the 26 changed Python files

🤖 Generated with [Claude Code](https://claude.com/claude-code)
