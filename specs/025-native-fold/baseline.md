# Baseline: test results of the base and facts of the plan (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `f2eb962dbb94a70bdaaccd6d3a14eff1e450a7ea` (branch `feat/025-native-fold`, spec,
  plan and tasks of spec 025 added). No code was changed for this file. Date: 2026-12-17.
- Python 3.13 from a `.venv` of this worktree, made with (repository root):
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`.
  The binding packages `loop-common-core`, `loop-interpolation-core` and `loop-model-core`
  are built from this worktree. `uv sync` changed `uv.lock`; the change was undone with
  `git checkout uv.lock`. `uv.lock` is unchanged now.
- `.venv/bin/python -c "import loop_model_core, loop_interpolation_core, loop_common_core"`
  works.
- Command to rebuild the bindings after a Rust change (it was run and it works):

```text
uv sync --extra native --extra tests --extra dev --extra export --extra inequalities \
  --reinstall-package loop-model-core --reinstall-package loop-interpolation-core \
  --reinstall-package loop-common-core --refresh-package loop-model-core \
  --refresh-package loop-interpolation-core --refresh-package loop-common-core
git checkout uv.lock
```

  The `--refresh-package` options are there because the packages have no `cache-keys`:
  without them, `uv` can use a cached build that does not contain the new Rust code.
  Run the `pytest` commands as `.venv/bin/python -m pytest`.
- The bindings of this commit have `NATIVE_MODEL_VERSION < 3`: the native model has no fold
  build yet. A folded feature is built in Python (the profile fit and the solve).

## Results

| Command | Result |
|---|---|
| `cargo test --release --no-fail-fast` in `packages/loop_interpolation_core` | 304 passed, 0 failed, 14 ignored (30 test targets) |
| `cargo test --release --no-fail-fast` in `packages/loop_model_core` | 1004 passed, 1 failed, 14 ignored (46 test targets) |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 |
| `ruff check LoopStructural packages` | 50 errors (8 fixable) |
| `pytest tests/model_golden -k "an_fold or ex_fold" -m "golden_slow or not golden_slow"` | 1 failed, 5 passed, 2 xfailed, 108 deselected (96 s) |

The numbers of passed tests are the sums of the lines `test result` of all test targets
of the package (unit tests, integration tests and doc tests). Both `cargo` runs ran to the
end. The `update_mesh_fault` target of `loop_model_core` has 36 passed, 0 failed, 7 ignored
(701 s).

### Failed Rust test (1)

`update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids` (OP8, known):
`changed reference ids: below=304520 above=2150`. It is the same failure as in the baseline
of spec 029. The 14 `update_mesh_fault` tests that failed at the base of spec 029 pass now.

### Fold golden results

The default options of `pyproject.toml` have `-m "not golden_slow and not example_gallery"`.
With them, the command `pytest tests/model_golden -k "an_fold or ex_fold"` deselects all 116
tests. The option `-m "golden_slow or not golden_slow"` selects them. The result of that run:

| Case | Test | Result |
|---|---|---|
| `ex_fold_1_folded_foliation` | `test_example_case_matches_reference` | passed |
| `ex_fold_1_foliation` (not a fold job) | `test_example_case_matches_reference` | passed |
| `ex_fold_2_refolded_folds` | `test_example_case_matches_reference` | passed |
| `ex_fold_3_p2_fold` | `test_example_case_matches_reference` | **failed**: `surface_distance s0@-329.74: 21789.17 > 10.0` (and 2 more values, 6437.6 and 15542.1) |
| `ex_fold_1_folded_foliation` | `test_regularisation_x10_fails` | xfailed (OP10: max surface distance 0.077, tolerance 10) |
| `ex_fold_1_foliation` | `test_regularisation_x10_fails` | xfailed (OP10: max surface distance 0.70, tolerance 10) |
| `ex_fold_2_refolded_folds` | `test_regularisation_x10_fails` | passed |
| `ex_fold_3_p2_fold` | `test_regularisation_x10_fails` | passed |

- `ex_fold_3_p2_fold` fails at the base (engine `python`, tier `re-solve`). It failed also in
  the baseline of spec 029 (`pytest -m golden_slow`). The case `ex_fold_1_folded_foliation`
  failed there and passes now (spec 029, end review).
- No test of `tests/model_golden` has `an_fold` in its name (`an_fold` is in `ANALYTIC_IDS` of
  `test_cases.py` only). The `an_fold` analytic checks of `tests/native_folds/test_golden_011.py`
  are skipped (2 skipped: `NATIVE_MODEL_VERSION < 3`). The `an_fold` result of the base is thus
  "no test that runs". The Python engine builds `an_fold` in 4 s (fit converges, see D1).

## Facts of plan D1

The facts were checked with short Python runs on the golden recipes
(`tests/model_golden/cases/<case>/recipe.yaml`, loaded with `GeologicalModel.load_recipe`,
built with the Python engine, with the functions `GeologicalFeatureBuilder.build`,
`BaseFoldRotationAngleProfile.fit` and `BoundingBox.with_buffer` wrapped to record their
arguments). The scripts are not kept.

### (a) OP1: the angle points are `builder.data`, not restored: agrees

`FoldFrame.calculate_fold_limb_rotation`, `calculate_fold_axis_rotation` and
`calculate_intersection_lineation` read `feature_builder.get_gradient_constraints()` and
`get_norm_constraints()` (`_foldframe.py` lines 55-56, 122-123, 195-196). Both read
`builder.data`. Model `faulted_fold` of `tests/fault_evaluation/models.py`, feature
`folded_unit` (faults: `fault_0`). Columns: X, Y, Z, gx/gy/gz or nx/ny/nz, weight.

```text
raw (builder.data)                     gradient rows 2223, normal rows 0
  500  500  5500   0.7284  -0.59336  0.34259  1
  500  500  6000   0.7284  -0.59336  0.34259  1
  500  500  6500   0.7284  -0.59336  0.34259  1
restored (add_data_to_interpolator)    gradient rows 0, normal rows 2223
  500  499.9999  5499.87659  0.72862  -0.59332  0.34259  1
  500  499.9999  5999.87663  0.72862  -0.59332  0.34259  1
  500  499.9999  6499.87666  0.72862  -0.59332  0.34259  1
```

The restored table is a copy (`data = self.data.copy()`); it has moved points, rotated
vectors and gradient rows changed to normal rows. The angle code reads the raw table.

### (b) OP14: `cgw` and buffer of each fold job: `cgw` agrees, buffer differs

`cgw` is 0.0 in every fold job (the recipes do not set `cgw`; `FoldedFeatureBuilder.build`
sets it with `kwargs["cgw"] = 0.0`). The recipe key `regularisation: 1.0` does not change it.
The buffer of the recipe is the first growth of the box. Python then grows the box a second
time, by the buffer of the interpolator factory (`create_support_from_bbox`). The support
is thus larger than one growth by the buffer.

| Case | Feature (job) | `cgw` | Buffer of the recipe (first growth) | Second growth | Support origin of the job (model box origin 0) |
|---|---|---|---|---|---|
| `an_fold` | `s1` fold frame (`s1__0` to `s1__2`) | not a fold job | 0.1 | 0.2 | -340 |
| `an_fold` | `s0` folded foliation | 0.0 | 0.1 | 0.2 | -340 |
| `ex_fold_1_folded_foliation` | `s1` fold frame | not a fold job | 0.5 | 0.2 | -9000 |
| `ex_fold_1_folded_foliation` | `s0` folded foliation | 0.0 | 0.5 | 0.2 | -9000 |
| `ex_fold_2_refolded_folds` | `s2` fold frame | not a fold job | 0.5 | 0.2 | -9000 |
| `ex_fold_2_refolded_folds` | `s1__0` folded fold frame | 0.0 | 0.3 | 0.3 | -7800 |
| `ex_fold_2_refolded_folds` | `s0` folded foliation | 0.0 | 0.2 | 0.2 | -4800 |
| `ex_fold_3_p2_fold` | `s1` fold frame | not a fold job | 0.2 | 0.2 | -4800 |
| `ex_fold_3_p2_fold` | `s0` folded foliation (P2Fold) | 0.0 | 0.0 | 0.2 | -2000 |

- The recipes of the 4 cases always set the buffer, so the default 0.1 of the plan (OP14)
  is not tested by them. The default 0.1 of `build_fold_frame` and `build_folded_foliation`
  is the first growth only.
- Example: `an_fold` `s0` has the box (0, 0, 0) to (1000, 1000, 500). The first growth by
  0.1 gives -100 to 1100 (the longest side is then 1200). The second growth by 0.2 gives
  -340 to 1340 (z: 840). One growth by 0.1 would give -100 to 1100.
- The second growth is the value `kwargs.get("buffer", 0.2)` of
  `GeologicalFeatureBuilder.__init__` (`_geological_feature_builder.py` line 85). The kind
  `folded_fold_frame` gives its `buffer` to the factory (second growth 0.3 in `ex_fold_2`);
  the kinds `fold_frame` and `folded_foliation` do not (second growth 0.2).
- `support_geometry(bbox, buffer, ...)` of `packages/loop_model_core/src/instructions/support.rs`
  grows the box once. The plan says "buffer = settings.buffer.unwrap_or(FOLD_BUFFER)" for the
  support. This gives a smaller support than Python for all 4 cases. This differs from the plan.
  The plan must say how the support of a fold job gets the two growths.

### (c) `_svariogram.py` and `fold_function/`: the copies are not equal

The builder imports the `LoopStructural` copy
(`from ....modelling.features.fold.fold_function import ...` in `_folded_feature_builder.py`).

| File | Result |
|---|---|
| `fold_function/_trigo_fold_rotation_angle.py` | only in the `LoopStructural` copy (the `loop_interpolation` copy has no `TRIGONOMETRIC` type) |
| `fold_function/__init__.py` | different: `__all__` and a type hint in the `loop_interpolation` copy; the `TRIGONOMETRIC` entry only in the `LoopStructural` copy |
| `fold_function/_base_fold_rotation_angle.py` | different code outside the comments: `bump_revision` (revision counter) only in the `LoopStructural` copy; the `svario` setter raises `TypeError` in both, but the `LoopStructural` copy also logs; `estimate_wavelength` has the same result; `fit`: see below |
| `fold_function/_fourier_series_fold_rotation_angle.py` | **`initial_guess` differs**: `LoopStructural` has `c0 = mean(arctan(deg2rad(angle)))`, `c2 = max(arctan(deg2rad(angle)))`; `loop_interpolation` has `c0 = nanmean(tan(deg2rad(clip(angle, -89, 89))))`, `c2 = nanmax(...)` of the same tan values. `params` setter: `LoopStructural` sets by `setattr` then the 4 values; `loop_interpolation` sets the 4 values and notifies once. `_function` is the same value |
| `fold_function/_lambda_fold_rotation_angle.py` | different: the `loop_interpolation` copy overrides `__call__` (the function returns degrees) and has `_fn`; `LoopStructural` has `_function = fn` |
| `_svariogram.py` | **different code**: `find_peaks_and_troughs` (`LoopStructural` is vectorised and keeps the first and last point even if y is NaN; `loop_interpolation` uses a loop, skips NaN points); `find_wavelengths`: the `loop_interpolation` copy writes `wavelength_guesses` and returns `[2 * wl2]` for the case with 1 value, the `LoopStructural` copy writes `wavelength_guess` and returns `[wl2]` (not doubled) |

The differences in the fit code change the initial guess of `curve_fit` and the wavelength
guess. The plan (D4) ports the `LoopStructural` copy (the `_svariogram.py` line of the plan
that says `[wl2]` is not doubled). This agrees with the port target, but the fact "the copies are
equal" is false. A later spec edit must not assume that the `loop_interpolation` copy is the same.

### (d) Data tables of a folded feature: agrees

Rows of `an_fold` `s0`: the data file has 180 rows. Count of each family:

| Family | Raw table (`builder.data`) | Python interpolator tables (`interpolator.data` after `add_data_to_interpolator`) | Expected from `data_tables` (gradient rows to normal rows) |
|---|---|---|---|
| value | 135 | 135 | 135 |
| gradient | 0 | 0 | 0 |
| normal | 45 | 45 | 45 (= 45 normal + 0 gradient) |
| tangent | 0 | 0 | 0 |
| interface | 0 | 0 | 0 |

The `an_fold` data file has only normal rows, so the gradient-to-normal change is not tested
by this case. The other cases test it (raw gradient rows to Python normal rows, same count):
`ex_fold_1_folded_foliation` `s0` 20 to 20, `ex_fold_2_refolded_folds` `s0` 89 to 89 and
`s1__0` 104 gradient + 1 value to 104 normal + 1 value, `ex_fold_3_p2_fold` `s0` 100 to 100.
The code of `data_tables` (`instructions/rows.rs`, "all gradient rows become normal rows")
gives the same counts. A direct run of `data_tables` is not possible without a code change
(it is `pub(crate)`); the first test of the port (S4) must check it.

### Does the Python Fourier fit converge: yes for each feature

`BaseFoldRotationAngleProfile.fit` returned `True` (`curve_fit` converged) for all fits
of the 4 cases, in the Python build and in the build with the native model switched on:

| Case | Feature | Points | Wavelength setting | Fit | Fitted `w` |
|---|---|---|---|---|---|
| `an_fold` | `s0` limb | 45 | 500, no guess from the S-variogram | converged | 499.99999742 |
| `ex_fold_1_folded_foliation` | `s0` limb | 20 | 12000, S-variogram on | converged | 10692.12 |
| `ex_fold_2_refolded_folds` | `s1__0` limb | 104 | 4, S-variogram on | converged | 3.2985 |
| `ex_fold_2_refolded_folds` | `s0` limb | 89 | none, S-variogram on | converged | 6044.32 |
| `ex_fold_3_p2_fold` | `s0` limb | 100 | 1, S-variogram on | converged | 1.00006 |

No axis fit runs in the 4 cases (`fold_axis` is set, or `av_fold_axis` is on).

## Other checks

- `packages/loop_interpolation_core/src/mesh_method/support.rs` line 41 has the comment
  "Fold rows carry no measure factor, as in Python; spec 025 decides if they should." It is in
  the match arm `SupportConstraint::GradientOrthogonal`, just before the call of
  `gradient_rows` (not inside the function `gradient_rows`). Agrees.
- `packages/loop_model_core/src/fields_file.rs` line 287 writes `"folds": {}`. Agrees.

## "Not verified" items of the plan (section "Not verified", S1, D1)

| Item | Result |
|---|---|
| The `LoopStructural` and `loop_interpolation` copies of the fit code are equal | **Differs.** See (c). |
| `data_tables` (gradient rows to normal rows) gives the Python interpolator tables | Agrees by the counts of (d); direct run not possible without code change. |
| The default `cgw` of a fold job is 0 and the buffer is 0.1 (OP14) | `cgw` 0.0 agrees. Buffer: the default 0.1 is only the first growth; Python grows the box a second time. **Differs.** See (b). |
| A Fourier fit of the 4 golden cases converges in Python | Agrees: all 5 fits converge. |

## Pass rule of this spec

No new failed test and no new ruff error against this file. The known failures are: OP8
(1 Rust test), `ex_fold_3_p2_fold` in `test_example_case_matches_reference`, and the 50 ruff
errors.
