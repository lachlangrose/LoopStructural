# Verification: spec 031 python recipe builder

This file is written in ASD-STE100 Simplified Technical English.

## Pull request body

Golden-reference-reason: new analytic case an_onlap_unconformity for the spec 031 onlap scenario (onlap on the older group)

## T013 golden reference

Write command (from the repository root):

`.venv/bin/python -m tests.model_golden.regenerate --write --case an_onlap_unconformity --reason "new analytic case an_onlap_unconformity for the spec 031 onlap scenario"`

Check-mode result: `.venv/bin/python -m tests.model_golden.regenerate --case an_onlap_unconformity` prints "1 cases valid" and exits with code 0.

Files written in `tests/model_golden/cases/an_onlap_unconformity/`:

- `recipe.yaml`
- `data.csv`
- `reference.json`
- `reference.npz`

The command did not write `surfaces.npz`. No other case changed.

Run time of the write command: about 6 seconds.

## Final checks

Measured at commit `a580cc18` on macOS arm64, in the worktree venv (`.venv`, uv sync with
the extras native, tests, dev, export and inequalities; the engine package is built with
`maturin develop --release`). The commit after it changes only this file, `tasks.md` and `run-state.json`.

| Command | Result |
|---|---|
| `.venv/bin/python -m pytest` (default run) | 30 failed, 4001 passed, 125 skipped, 160 deselected, 1 xfailed, 1597 s. The 30 failures are the known failures of 028 (below); no new failure. `tests/unit/test_public_api_contract.py` passes |
| `pytest -m golden_slow tests/native/test_recipe_builder_build.py tests/native/test_builder_examples_golden.py` | 22 passed, 2 xfailed (strict), 265 s |
| `pytest -m example_gallery tests/examples` (v1 and v2) | 37 passed (20 v1, 17 v2), 897 s (with `packages/loopstructural_visualisation` installed; see note 1) |
| `cargo test -p loop-model-core --release` (at `c3d83555`; the later commits change no Rust file and no file that the Rust tests read) | 1432 passed, 1 failed (the known `update_fault::gold_uncut_advanced_1_gives_the_reference_unit_ids`), 23 ignored; cargo stops after the failing binary, so the last 5 test binaries and the doc tests ran in a second command (all pass) |
| `ruff check LoopStructural packages` | 50 errors, the same 50 as at the base commit `81712f6a`; none in the files of this spec |
| `black --check` of the new and changed Python files | the 25 new files pass; 4 changed files (`tests/examples/test_example_gallery.py`, `tests/model_golden/test_analytic.py`, `tests/model_golden/cases.py`, `benchmarks/native_build/timing.py`) were not black clean at the base commit either; `docs/source/conf.py` is formatted in this wave |
| `make -C docs html`, then `pytest -m docs_built tests/examples/test_gallery_pairs.py` | not run here: sphinx is not installed in the venv. This runs in the documentation CI job (`.github/workflows/documentation.yml`) |

Notes:

1. The venv did not have the workspace package `loopstructuralvisualisation`. The first
   gallery run failed 13 v1 examples with `ModuleNotFoundError: No module named
   'loopstructuralvisualisation'`. After `uv pip install --no-deps -e
   packages/loopstructural_visualisation`, all 20 v1 examples pass.
2. The default run at `3e2023cd` had 2 new failures: `tests/native/test_recipe_model_fixtures.py`
   needs a fixture file for each golden case, and the new case `an_onlap_unconformity` had
   none. Wave 8 adds `packages/loop_model_core/tests/data/recipe_model/an_onlap_unconformity.json`
   from `tests/native/make_recipe_model_fixtures.py` (only this file; the other files were
   not rewritten). The Rust tests that read this folder pass.

### Known failures that are not from this spec

The default run has the 30 failures that are also on `feat/028-engine-python-object-cli`:
26 in `tests/fault_evaluation` (they need the removed `NativeModel`),
`tests/native/test_instruction_fixtures.py::test_there_is_one_file_for_each_name`,
`tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged`,
`tests/unit/modelling/test_diagnostics_frames.py::test_native_built_faulted_feature_has_no_assembled_residuals`
and `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`.
The Rust failure `update_fault::gold_uncut_advanced_1_gives_the_reference_unit_ids` is also
on 028. This spec did not change them.

## Success criteria

| SC | Value | Result |
|---|---|---|
| SC-001 | 23 golden example cases with a v2 twin: 21 agree with the reference; 2 are strict xfails. The 6 cases of `_NO_IDS` do not compare the unit ids. `compare_to_reference` does not compare the surfaces of the frame components (`fault__0` to `fault__2`, `s1__0`, `s1__1`), because the engine has no feature with these names (D14 permits this skip); so `ex_fault_1_fault_only` and `ex_fault_2_fault_network` compare only the ids and the fault displacement | pass, with 2 known exceptions (below) |
| SC-002 | 17 of 17 v2 examples run with no error (`-m example_gallery`) | pass |
| SC-003 | 20 v1 examples: 17 have a v2 twin, 3 are in the list "Examples with no v2 twin" of `examples/v2/README.rst`, each with a reason | pass |
| SC-004 | The recipe mapping of the builder loads into a model with values equal to the builder model (difference 0), in `tests/native/test_recipe_builder_build.py`; also for 1,000,000 rows (`test_sc004_one_million_rows`, golden_slow, 23 s) | pass |
| SC-005 | `git diff -M --name-status 4e58257b HEAD -- examples examples/v1`: 25 `R100` renames and 22 added files in `examples/v2` (17 twins, 5 README files); `git diff 4e58257b HEAD -- LoopStructural` is empty; `tests/unit/test_public_api_contract.py` passes in the default run | pass |
| SC-006 | The twin workers counted the drawn outputs of each twin and its v1 example: equal for all 17. The check of the built gallery is `pytest -m docs_built tests/examples/test_gallery_pairs.py` | checked in CI only (documentation job) |
| SC-007 | The v1 pages stay in `_auto_examples`; `test_gallery_pairs.py` checks the old page addresses after `make -C docs html` | checked in CI only (documentation job) |

SC-001 exceptions (engine gaps; the converted v3 recipe, loaded directly into the engine,
fails the same compare, so the cause is not the builder):

- `ex_fold_3_p2_fold`: surface distances of `s0` are 2108 to 4908.
- `ex_advanced_1_map_with_faults`: unit id mismatch 0.0064, surface distances 33 to 41
  (limit 32.4), displacements 35.7 and 37.6 (limit 32.4).

Id decisions (`_NO_IDS`): `ex_basic_6_unconformities_and_faults` and
`ex_basic_7_fault_parameters_a` to `_d` by OP6 (the twin gives `nconf` one unit);
`ex_basic_5_using_stratigraphic_column` because its reference ids are -1 in all cells and
the converted v3 recipe gives the same id disagreement.

Story 2 solve tests (T017): `an_fold`, `an_fault_splay` and `an_domain_fault` agree with
the reference. `an_abutting_fault` is a strict xfail: the probable cause is that the engine
and Python use different plane signs in the cells where one fault cuts the other (spec 023
FR-004); `golden_abutting_fault.rs` leaves these cells out and `compare_to_reference` does
not. The converted v3 recipe gives the same result as the builder.

## Checked in CI only

- SC-006 (figure count of each twin against its v1 example in the built docs) and SC-007
  (old gallery page addresses): the documentation job runs `make -C docs html`, then
  `pytest -m docs_built tests/examples/test_gallery_pairs.py`.
- The golden-slow builder tests: shard 6 of `.github/workflows/model-golden.yml` runs
  `tests/native/test_recipe_builder_build.py` and `tests/native/test_builder_examples_golden.py`.
  They also passed here (see "Final checks").
- The release gap OP12 is recorded in `ROADMAP.md` as a follow-up.

## Reviews

- Wave reviews (sonnet): waves 1 to 7 pass. Their minor findings are in `run-state.json` (`open_minor`).
- End review (opus, Focus: all, range `81712f6a..c3d83555`): changes needed, 3 major and 7 minor.
  Commit `a580cc18` fixes the 3 major findings, each with a regression test: unit and kind
  cells of the model table are kept when the builder has a group; `add_folded_foliation`
  checks the table before it claims the unit names; scenario 3 checks that the new model
  has the change. The 7 minor findings stay open (`open_minor`).
