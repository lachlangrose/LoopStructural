# Verification: spec 029

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Changed references

Task T009. No code and no reference file was changed. The new values come from the
generators, run into a scratch folder. The old values are the values of the files in the
repository. The bindings were built again from this worktree (HEAD `e270f67c`, after T007
and T008) before the runs.

"tangent data change" marks a case with P1 tangent data (OP3: those rows lose the factor
`element_size`). Only 2 cases have such data: `cube_split_p1` and `box_split_long_p1`. The
P2 tangent rows keep `w`. No golden of `packages/loop_interpolation/tests/golden/`, no model
golden case, and no mesh fault case has tangent data (the logs show 0 tangent constraints,
and the `tangent` tables of the mesh fault `.json` files are empty).

### Suite results

| Command | Result |
|---|---|
| `pytest tests/native/test_mesh_fixtures.py` | 8 failed (all 8 fixtures), 0 other |
| `pytest tests/native/test_mesh_fault_fixtures.py` | 1 failed (`test_a_new_build_gives_the_same_numbers`), 3 passed. Cause: the script `make_mesh_fault_fixtures.py` wraps `add_gradient_orthogonal_constraints` with a function that has no argument `element_weighted`: `TypeError ... unexpected keyword argument 'element_weighted'` (T010 changes this script). Not a reference change. |
| `pytest packages/loop_interpolation/tests` | 31 failed, 711 passed, 34 skipped. All 31 are in `golden/test_golden.py` (see "Python goldens"). `test_gradient_and_weight_columns.py` and `test_native_interpolator.py` pass: no change. |
| `pytest -m golden_slow` | 9 failed, 56 passed, 24 skipped, 6 xfailed, 3 xpassed. Baseline: 8 failed, 57 passed, 7 xfailed, 2 xpassed. New failure: `ex_fold_1_foliation`. The 8 other failures are the 8 baseline names. The xfail/xpass count moved by 1: the xfail marks of `test_example_cases.py` are `strict=False` (batch-dependent NaN gradient), so this is not a spec 029 change. |
| `cargo test --release --test mesh_pli_parity --test mesh_p2_parity --test mesh_fold --test mesh_overrides --test mesh_constraints` in `packages/loop_interpolation_core` | `mesh_constraints` 30 passed, `mesh_overrides` 10 passed. Failed: `mesh_pli_parity` 3 of 4, `mesh_p2_parity` 3 of 4, `mesh_fold` 1 of 10 (numbers below). Rust gives the new Python values: each Rust error equals the old-new difference of the fixture. |
| `cargo test --release --test golden_pli` in `packages/loop_model_core` | 1 passed. The test compares the FDI and the PLI run of `an_flat_layers`. It has no stored values: no change. |

### Mesh fixtures `packages/loop_interpolation_core/fixtures/mesh/*.json`

Generator: `make_mesh_fixtures.py` (`build(name)`, compared with the file). The data
(`observations`, nodes, elements, eval points) do not change. Only the solved values
change. "max diff" is the maximum absolute difference of `expected_nodes`.
Tolerance of the parity tests: about 6e-8.

| File | Mark | max diff `expected_nodes` | old range of nodes | new range of nodes | Rust parity test (old file) |
|---|---|---|---|---|---|
| `cube_split_p1.json` | tangent data change | 3.044e-2 | [0.006393, 6.266] | [-0.004669, 6.266] | `cube_split_p1`: error 3.044e-2 > 5.94e-8 |
| `box_split_long_p1.json` | tangent data change | 4.913e-2 | [-0.004431, 6.28] | [-0.004001, 6.277] | `box_split_long_p1`: error 4.913e-2 > 5.95e-8 |
| `box_delaunay_p1.json` | | 0.4773 | [0.09252, 6.379] | [0.3353, 6.597] | `box_delaunay_p1`: error 0.4773 > 6.01e-8 |
| `fold_an_fold_p1.json` | | 0.1371 | [-276.8, 277] | [-276.7, 276.9] | `mesh_fold` `fold_misfit_p1` passes (Python misfit 0.093801 -> 0.093830) |
| `cube_split_p2.json` | | 8.31e-3 | [-0.03926, 6.265] | [-0.03164, 6.265] | `cube_split_p2` centroid: largest error 8.31e-3 > 6.30e-8 |
| `box_split_long_p2.json` | | 1.219e-2 | [-0.02285, 6.302] | [-0.02556, 6.29] | `box_split_long_p2` centroid: 1.219e-2 > 6.32e-8 |
| `box_delaunay_p2.json` | | 0.1663 | [0.08713, 6.363] | [0.175, 6.341] | `box_delaunay_p2` centroid: 0.1663 > 6.28e-8 |
| `fold_an_fold_p2.json` | | 3.87e-3 | [-277, 276.8] | [-277, 276.8] | `fold_misfit_p2_centroid` fails (see below) |

Other values of the same files (old -> new):

| File | max diff values | max diff gradients | old gradient range | new gradient range | max diff `expected_d2` |
|---|---|---|---|---|---|
| `cube_split_p1` | 2.29e-2 | 4.36e-2 | [0.00063, 0.603] | [-0.00141, 0.583] | - |
| `box_split_long_p1` | 4.08e-2 | 5.18e-2 | [-0.0228, 0.960] | [-0.0051, 0.958] | - |
| `box_delaunay_p1` | 0.4454 | 10.83 | [-14.17, 10.18] | [-3.342, 1.887] | - |
| `fold_an_fold_p1` | 0.1208 | 1.99e-3 | [-0.496, 0.987] | [-0.494, 0.987] | - |
| `cube_split_p2` | 7.85e-3 | 1.20e-2 | [-0.0518, 0.616] | [-0.0484, 0.609] | 2.28e-2 |
| `box_split_long_p2` | 4.70e-3 | 1.22e-2 | [-0.018, 0.976] | [-0.0175, 0.967] | 5.02e-2 |
| `box_delaunay_p2` | 0.1732 | 4.432 | [-5.92, 5.58] | [-4.12, 1.80] | 572.6 (old [-117, 137], new [-192, 681]) |
| `fold_an_fold_p2` | 3.25e-3 | 2.08e-4 | [-0.634, 1.025] | [-0.634, 1.025] | 3.9e-6 |

`fold_an_fold_p2` `mesh_fold` test `fold_misfit_p2_centroid`: Rust misfit 0.0775932; `misfit_python`
of the old file 0.0886140 (the lower limit `0.9 * python` = 0.0797526 fails); `misfit_python` of the new Python
run 0.0720592 (centroid) and 0.0235207 (gauss4; old 0.0235292). With the new value the test limits
(0.9 to 1.1 times: 0.0649 to 0.0793) hold for Rust. `fold_an_fold_p1` `misfit_python`
0.0938010 -> 0.0938300. The fold fixtures have no tangent data (kinds: `normal`, `value`).

The weights of the `observations` in the files do not change (max difference 0).

### Mesh fault references `packages/loop_model_core/tests/data/mesh_faults/*.npz`

Generator: `tests/native/make_mesh_fault_fixtures.py --npz --force` (Python solve, scratch folder). I ran
its function `_run_npz` with a wrapper in the scratch copy only, because the script itself fails
with the `element_weighted` error above. In the scratch run `scipy.sparse.linalg.cg` counts the iterations.
The file keys are the same. The `.npz` have no tangent data. Frame coordinate 1 and 2 ranges are the
ranges of `frame::fault::c` (4000 or 2000 or 1440 finite points). Old PLI coordinate 1 is about 1e-13 (the
fault frame coordinate 1 had no data row weight: it was flat), the new one has a real range.

| File | c0 old range | c0 new range | c1 old range | c1 new range | c2 old range | c2 new range |
|---|---|---|---|---|---|---|
| `an_fault_throw__PLI` | [-2.2684, 2.2908] | [-2.2684, 2.2908] (diff 5.7e-7) | [-5.855e-13, 5.862e-13] | [-0.52644, 0.51676] | [-1.591e-4, 1.626e-4] | [-0.46551, 0.46551] |
| `an_fault_throw__P2` | [-1.5582, 1.558] | [-1.5578, 1.558] | [-0.34116, 0.34292] | [-0.3375, 0.33902] | [-0.33219, 0.33383] | [-0.33243, 0.33296] |
| `an_fault_tip__PLI` | [-2.2684, 2.2908] | same (diff 5.4e-6) | [-5.870e-13, 3.586e-13] | [-0.52688, 0.51717] | [-2.4028, 2.5628] | [-2.4067, 2.5666] |
| `an_fault_tip__P2` | [-1.5582, 1.558] | [-1.5578, 1.558] | [-0.34084, 0.34118] | [-0.33725, 0.33789] | [-2.211, 2.2255] | [-2.2118, 2.2241] |
| `ex_fault_1_fault_only__PLI` | [-4.2872, 8.1974] | same (diff 6.0e-6) | [-4.1216, 4.1317] | [-31.04, 79.899] | [0, 0] | [-0.26031, 0.5771] |
| `ex_fault_1_fault_only__P2` | [-8.5028, 10.348] | [-8.4936, 10.377] | [-275.36, 3.7625] | [-178.29, 62.074] | [-1.0509, 30.277] | [-1.0085, 37.934] |
| `ex_basic_7_fault_parameters_a__PLI` | [-5.0456, 3.9837] | [-5.0459, 3.983] | [-1.711e-5, 8.636e-6] | [-0.88846, 0.18184] | [-1.3338, 1.3269] | [-1.327, 1.3343] |
| `ex_basic_7_fault_parameters_a__P2` | [-4.4338, 4.4335] | [-4.4344, 4.4401] | [-0.57226, 0.24211] | [-0.51424, 0.21515] | [-1.3295, 1.333] | [-1.332, 1.332] |

Max abs difference of the frame (c0, c1, c2) and of the displacement, old -> new, and the ids:

| File | max diff c0 | max diff c1 | max diff c2 | max diff displacement (old range -> new range) | ids that differ |
|---|---|---|---|---|---|
| `an_fault_throw__PLI` | 5.7e-7 | 0.5264 | 0.4655 | 0 ([0,100]) | 0 of 4000 |
| `an_fault_throw__P2` | 6.3e-4 | 6.1e-3 | 1.2e-3 | 0 ([0,100]) | 0 of 4000 |
| `an_fault_tip__PLI` | 5.4e-6 | 0.5269 | 3.9e-3 | 0.2416 ([0,98.619] -> [0,98.67]) | 0 of 4000 |
| `an_fault_tip__P2` | 6.3e-4 | 4.0e-3 | 2.0e-3 | 0.1781 ([0,98.647] -> [0,98.622]) | 0 of 4000 |
| `ex_fault_1_fault_only__PLI` | 6.0e-6 | 79.31 | 0.5771 | 145.3 ([-248.48,249.5] -> [-248.36,249.5]) | no ids key |
| `ex_fault_1_fault_only__P2` | 3.2e-2 | 189.6 | 7.955 | 54.4 ([-216.31,247.79] -> [-226.02,247.55]) | no ids key |
| `ex_basic_7_fault_parameters_a__PLI` | 1.4e-3 | 0.8885 | 8.3e-3 | 0.06753 ([-23.095,22.972] -> [-23.093,22.976]) | 5 of 4000 |
| `ex_basic_7_fault_parameters_a__P2` | 1.0e-2 | 6.6e-2 | 3.0e-3 | 0.05501 ([-23.027,23.041] -> [-23.049,23.041]) | 0 of 4000 |

Python solve (scipy `cg`, rtol 1e-8, atol 1e-7 or 1e-6, `maxiter` default = 10 times the unknowns).
Each solve of a fault converged (`info = 0`). `iterations` per coordinate (c0, c1, c2), the limit
`10 * nodes` and the relative residual `|A x - b| / |b|` of each coordinate:

| Case | nodes | iterations c0, c1, c2 | limit 10 * nodes | largest ratio | relative residual c0, c1, c2 |
|---|---|---|---|---|---|
| `an_fault_throw` PLI | 56448 | 7191, 3104, 1830 | 564480 | 0.013 | 3.9e-6, 2.8e-5, 2.9e-5 |
| `an_fault_throw` P2 | 80410 | 132119, 36297, 5883 | 804100 | 0.164 | 1.3e-6, 5.4e-6, 6.9e-6 |
| `an_fault_tip` PLI | 55080 | 6871, 3498, 1894 | 550800 | 0.012 | 3.7e-6, 5.8e-7, 3.9e-5 |
| `an_fault_tip` P2 | 80410 | 132119, 40970, 5869 | 804100 | 0.164 | 1.3e-6, 1.1e-7, 7.0e-6 |
| `ex_fault_1_fault_only` PLI | 55080 | 7818, 3571, 2080 | 550800 | 0.014 | 6.0e-6, 3.3e-6, 1.9e-8 |
| `ex_fault_1_fault_only` P2 | 80410 | 193642, 94621, 5357 | 804100 | 0.241 | 8.8e-7, 4.9e-7, 1.0e-8 |
| `ex_basic_7_fault_parameters_a` PLI | 57040 | 6315, 3261, 1859 | 570400 | 0.024 (largest of all 7 solves: 13496) | 2.7e-6, 6.6e-7, 8.7e-6 |
| `ex_basic_7_fault_parameters_a` P2 | 83054 | 220993, 34486, 6107 | 830540 | 0.266 | 5.6e-7, 9.3e-8, 1.3e-6 |

No blocker: no solve reaches `10 * nodes`. The Python stop rule is the scipy rule: `max(rtol * |b|, atol)`.

The 8 JSON instruction files of the same folder: 7 are the same as the new scratch run. One
is not (see the finding below).

Finding for T010: `ex_fault_1_fault_only__fault__PLI.json`, `jobs[1].orthogonal[1].points` has 44 rows
in the file and 25410 rows in the scratch run (the rest is equal). The Python code of the base
commit `5a211934` gives 44 (checked with a copy of the base sources in the scratch folder), so
the Python code of this spec changed the recorded call. T010 expects "no `.json` change": this file
needs a decision (which of the 2 is right: 44 points before, 25410 now).

### Python goldens `packages/loop_interpolation/tests/golden/golden_files/`

Generator: `harness.compute` and `harness.save_golden` (the script of `README.md`: `--update-golden`), run
with the output folder in scratch. 27 pairs. Test limits: field `atol` 1e-5 (value) and 1e-4 (gradient);
constraints with `_compare_family`. "dv" and "dg" are the max abs difference of value and gradient on the 15^3 probe
grid. No golden case has tangent data.

No change (field and constraints within the limits): all `FD` and `FDFold` pairs (dv at most 2e-10).
Failed tests and values:

| Pair | field test | dv | dg | constraint families that change | metrics old -> new |
|---|---|---|---|---|---|
| `planar_dip-P1` | pass | 9.0e-9 | 5.9e-8 | edge jump (`w_min`, `w_max`, `WA_fro`) | `value_rms` 1.60e-9 -> 4.72e-10 |
| `planar_dip-P2` | pass | 1.5e-6 | 4.4e-5 | 9 families (shared element jump cp0-cp2, gradsteepness_0-5; weights) | `value_rms` 1.89e-7 -> 2.50e-8 |
| `planar_extrapolation-P1` | pass | 3.9e-9 | 2.7e-8 | edge jump | no change over 1e-3 relative, except `data_normal_angle_max` 0 -> 1.2e-6 |
| `planar_extrapolation-P2` | pass | 7.9e-7 | 2.3e-5 | 9 families | `value_rms` 6.65e-8 -> 5.08e-8 |
| `planar_noisy-P1` | fail | 4.44e-3 | 2.29e-2 | edge jump | `value_rms` 0.01952 -> 0.01893; `angle_median` 1.564 -> 1.502 |
| `planar_noisy-P2` | fail | 2.64e-3 | 5.79e-2 | 9 families | `value_rms` 0.01819 -> 0.01816; `angle_median` 1.453 -> 1.537 |
| `dome-P1` | fail | 2.94e-2 | 0.130 | edge jump | `value_rms` 0.0425 -> 0.04165; `angle_median` 9.13 -> 9.70 |
| `dome-P2` | fail | 1.99e-2 | 0.551 | 9 families | `value_rms` 0.02638 -> 0.02288; `angle_median` 6.27 -> 6.04 |
| `fold_section-P1` | fail | 4.93e-2 | 0.217 | edge jump | `value_rms` 0.0802 -> 0.0706; `angle_median` 24.57 -> 20.21 |
| `fold_section-P2` | fail | 1.99e-2 | 0.298 | 9 families | `value_rms` 0.0707 -> 0.0671; `angle_median` 20.7 -> 18.79 |
| `fold_sparse-P1` | fail | 5.14e-3 | 6.24e-2 | edge jump | `value_rms` 0.1492 -> 0.1494; `angle_median` 39.9 -> 40.1 |
| `fold_sparse-P2` | fail | 1.79e-2 | 0.541 | 9 families | `value_rms` 0.1488 -> 0.152; `angle_median` 39.41 -> 39.63 |
| `fold_sparse-DFI` | fail | 1.23e-4 | 2.63e-4 | 4 families (edge jump, fold regularisation 1-3) | `data_value_rms` 1.226e-5 -> 1.233e-5 |
| `fold_sparse-P2Fold` | pass | 6.2e-6 | 3.6e-5 | 9 families | no change over 1e-3 relative |
| `refolded_sparse-P1` | fail | 4.18e-2 | 0.143 | edge jump | `value_rms` 0.0874 -> 0.0856; `angle_median` 40.03 -> 37.34 |
| `refolded_sparse-P2` | fail | 3.18e-2 | 0.758 | 9 families | `value_rms` 0.08904 -> 0.0898; `angle_median` 33.16 -> 31.96 |
| `refolded_sparse-DFI` | fail | 1.28e-4 | 3.39e-4 | 4 families | `data_value_rms` 1.122e-3 -> 1.121e-3 |
| `refolded_sparse-P2Fold` | pass | 8.4e-6 | 4.8e-5 | 9 families | no change over 1e-3 relative |

The 31 failed tests are: `test_matches_golden_field` for the 12 pairs marked "fail" (`planar_noisy`,
`dome`, `fold_section` P1 and P2; `fold_sparse` and `refolded_sparse` P1, P2 and DFI),
`test_matches_golden_constraints` for 18 pairs (all P1, P2, DFI and P2Fold pairs, `planar_dip` to
`refolded_sparse`), and `test_p2_normal_weight_has_effect` (see below): 12 + 18 + 1 = 31.

`test_p2_normal_weight_has_effect` (`test_golden.py`, `planar_noisy` P2, `npw` 1 against 100): the
maximum difference is 7.98e-5 now; the test needs more than 1e-4. This is a test limit and not a
reference. `test_golden.py` is not in the file list of T012. The old value was above 1e-4 (the test passed in the
baseline). Needs a decision of the orchestrator.

### Model golden cases `tests/model_golden/cases/`

Only 3 cases use PLI or P2 (`recipe.yaml`). Numbers come from `compare_engines("reference", "python", tier="re-solve")`.
The old numbers come from the base commit `5a211934` (copy of the Python sources in scratch). The 3 cases have
no tangent data (0 tangent constraints in the log).

| Case | Value | Old (base) | New |
|---|---|---|---|
| `ex_fold_1_foliation` (P1, 20 normals) | status | pass: new failure | fail |
| | `surface_distance` s0@-666.1 | 7.7e-7 | 191.02 (limit 10.0) |
| | `surface_distance` s0@606.2 | 8.6e-7 | 106.11 |
| | `surface_distance` s0@1900.3 | 9.6e-7 | 126.23 |
| | `orientation_misfit` s0 (reference 0.78455) | 0.7845514 | 2.59754 (limit 0.86301) |
| `ex_fold_1_folded_foliation` (baseline failure) | `surface_distance` s1__1@0.0 | inf (limit 10.0) | 3394.80: the number changes |
| `ex_fold_3_p2_fold` (baseline failure) | `surface_distance` s0@-329.7, -81.4, 185.1 | 21789.17, 6437.61, 15542.11 | the same 3 numbers: no change (P2 fold) |

`golden_pli.rs` (`an_flat_layers`): passes with no change.
`tests/integration/test_recipe_examples.py::test_example_round_trip[fold_3_p2_fold]` is a baseline failure
(`DID NOT RAISE RecipeError`): no change.

### Summary table

| File or case | Owner spec | Old | New |
|---|---|---|---|
| `fixtures/mesh/cube_split_p1.json` (tangent data change) | 015 | (the file) | max diff nodes 3.044e-2 |
| `fixtures/mesh/box_split_long_p1.json` (tangent data change) | 015 | | 4.913e-2 |
| `fixtures/mesh/box_delaunay_p1.json` | 015 | | 0.4773 |
| `fixtures/mesh/fold_an_fold_p1.json` | 015 | | 0.1371 |
| `fixtures/mesh/*_p2.json` (4 files) | 015 | | 8.31e-3, 1.219e-2, 0.1663, 3.87e-3 |
| `tests/data/mesh_faults/*.npz` (8 files) | 021 | PLI c1 range about 1e-13 | PLI c1 range 0.5 to 80; converged, at most 0.27 of `10 * nodes` |
| `golden_files/` (18 pairs) | none (before the numbered specs) | | see "Python goldens" |
| `model_golden/cases/ex_fold_1_foliation` | 008 | `orientation_misfit` 0.7845514 | 2.59754 |
| `model_golden/cases/ex_fold_1_folded_foliation` | 008 | inf | 3394.8 |

### Other specs

These files have an owner that is not 015, 017, 021, 022 or 023:

- `packages/loop_interpolation/tests/golden/golden_files/` (the 18 pairs above): made before the numbered
  specs (commits `3f70cd9d`, `41946168` "(#345)", `b1ca2cd7`, none with a spec number). Specs 004 and 005 name
  the folder in their tasks.
- `tests/model_golden/cases/ex_fold_1_foliation/` and `ex_fold_1_folded_foliation/`
  (`reference.json`, `reference.npz`): spec 008 (commits `a7f20ce7`, `b6322c18`, `3e2c44ca`, "test(golden)",
  and the `reason` in `reference.json`: "spec 008 review"). `ex_fold_3_p2_fold` has no change.
- `packages/loop_interpolation/tests/golden/test_golden.py::test_p2_normal_weight_has_effect`: a test
  limit, same origin as the golden files.

The owner of the 8 mesh fixtures: the commits are `d6ac78b5` and `87ed4334` "feat(mesh-method)" (no spec number).
The folder `specs/015-native-pli-p2-methods` names the fixtures and the generator, and the commits are of the day
that spec 015 was added, so the owner is spec 015 (the fixtures are in the 015 list).

### Regenerated pre-spec goldens (T012)

Answer (a) of the managing session: the 18 PLI, P2, DFI and P2Fold pairs of
`packages/loop_interpolation/tests/golden/golden_files/` are regenerated with
`pytest packages/loop_interpolation/tests/golden/test_golden.py --update-golden -k "test_matches_golden_field and (P1 or P2 or DFI or P2Fold) and not FD"`.
The FD and FDFold pairs do not change. Old and new max absolute difference on the 15^3 probe
grid (dv = value, dg = gradient):

| Pair | dv | dg |
|---|---|---|
| planar_dip P1 / P2 | 8.96e-9 / 1.52e-6 | 5.85e-8 / 4.43e-5 |
| planar_extrapolation P1 / P2 | 3.87e-9 / 7.91e-7 | 2.74e-8 / 2.34e-5 |
| planar_noisy P1 / P2 | 4.44e-3 / 2.64e-3 | 2.29e-2 / 5.78e-2 |
| dome P1 / P2 | 2.94e-2 / 1.99e-2 | 0.130 / 0.551 |
| fold_section P1 / P2 | 4.93e-2 / 1.99e-2 | 0.217 / 0.298 |
| fold_sparse P1 / P2 / DFI / P2Fold | 5.14e-3 / 1.79e-2 / 1.23e-4 / 6.15e-6 | 6.24e-2 / 0.540 / 2.63e-4 / 3.65e-5 |
| refolded_sparse P1 / P2 / DFI / P2Fold | 4.18e-2 / 3.18e-2 / 1.27e-4 / 8.43e-6 | 0.143 / 0.758 / 3.39e-4 / 4.78e-5 |

Answer (c): `test_golden.py::test_p2_normal_weight_has_effect` has the limit 5e-5 (was 1e-4).
The npw effect on `planar_noisy` P2 is 7.98e-5 with the measure weight; the test checks only
that npw has an effect.

Answer (b): `ex_fold_1_foliation` and `ex_fold_1_folded_foliation` are not regenerated. The
diagnosis (mean area factor 1.9 on a 5-tet split grid; frame orthogonal rows lose the absolute
element size) is with the maintainer.
