# Verification: spec 029

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Changed references

Task T009 made the first list of the new values. Task T020 (fold decision B, the mean face area
as reference area) made all of them again: the generators wrote the files of the repository
(HEAD `4e63474b`, after T019). The old values are the values of the files before spec 029
(the commit before `9d95cdb0`). The bindings were built from `4e63474b`.

"tangent data change" marks a case with P1 tangent data (OP3: those rows lose the factor
`element_size`). Only 2 cases have such data: `cube_split_p1` and `box_split_long_p1`. The
P2 tangent rows keep `w`. No golden of `packages/loop_interpolation/tests/golden/`, no model
golden case, and no mesh fault case has tangent data (the logs show 0 tangent constraints,
and the `tangent` tables of the mesh fault `.json` files are empty).

### Suite results

| Command | Result |
|---|---|
| `pytest tests/native/test_mesh_fixtures.py tests/native/test_mesh_fault_fixtures.py` | 13 passed |
| `pytest packages/loop_interpolation/tests` | 145 passed and 9 skipped in `golden/`; the other tests did not change |
| `cargo test --release --test mesh_pli_parity --test mesh_p2_parity --test mesh_fold --test mesh_overrides --test mesh_constraints --test mesh_measure_weights` in `packages/loop_interpolation_core` | all pass: `mesh_constraints` 30, `mesh_overrides` 10, `mesh_fold` 10, `mesh_measure_weights` 5, `mesh_pli_parity` 4, `mesh_p2_parity` 4 |
| `pytest tests/model_golden/test_example_cases.py -m golden_slow -k "ex_fold_1_foliation or ex_fold_1_folded_foliation"` | 2 passed (after fold decision C, see "ex_fold_1 goldens") |

### Mesh fixtures `packages/loop_interpolation_core/fixtures/mesh/*.json`

Generator: `make_mesh_fixtures.py` (`build(name)`, compared with the file). The data
(`observations`, nodes, elements, eval points) do not change. Only the solved values
change. "max diff" is the maximum absolute difference of `expected_nodes`.
Tolerance of the parity tests: about 6e-8.

| File | Mark | max diff `expected_nodes` | old range of nodes | new range of nodes | Rust parity test (old file) |
|---|---|---|---|---|---|
| `cube_split_p1.json` | tangent data change | 4.59e-2 | [0.006393, 6.266] | [0.005809, 6.262] | `cube_split_p1` passes |
| `box_split_long_p1.json` | tangent data change | 3.26e-2 | [-0.004431, 6.28] | [-0.002534, 6.278] | `box_split_long_p1` passes |
| `box_delaunay_p1.json` | | 0.433 | [0.09252, 6.379] | [0.4447, 6.553] | `box_delaunay_p1` passes |
| `fold_an_fold_p1.json` | | 7.84e-2 | [-276.8, 277] | [-276.9, 277] | `fold_misfit_p1` passes (Python misfit 0.093801 -> 0.093835) |
| `cube_split_p2.json` | | 1.67e-2 | [-0.03926, 6.265] | [-0.03185, 6.261] | `cube_split_p2` centroid passes |
| `box_split_long_p2.json` | | 1.55e-2 | [-0.02285, 6.302] | [-0.03187, 6.301] | `box_split_long_p2` centroid passes |
| `box_delaunay_p2.json` | | 0.237 | [0.08713, 6.363] | [0.2037, 6.368] | `box_delaunay_p2` centroid passes |
| `fold_an_fold_p2.json` | | 1.72e-3 | [-277, 276.8] | [-277, 276.8] | `fold_misfit_p2_centroid` passes |

Other values of the same files (old -> new):

| File | max diff values | max diff gradients | old gradient range | new gradient range | max diff `expected_d2` |
|---|---|---|---|---|---|
| `cube_split_p1` | 3.70e-2 | 6.88e-2 | [0.00063, 0.603] | [-0.00690, 0.605] | - |
| `box_split_long_p1` | 2.70e-2 | 3.17e-2 | [-0.0228, 0.960] | [-0.0207, 0.960] | - |
| `box_delaunay_p1` | 0.389 | 8.56 | [-14.17, 10.18] | [-6.217, 3.162] | - |
| `fold_an_fold_p1` | 6.49e-2 | 7.97e-4 | [-0.496, 0.987] | [-0.497, 0.987] | - |
| `cube_split_p2` | 7.65e-3 | 2.53e-2 | [-0.0518, 0.616] | [-0.0479, 0.608] | 5.17e-2 |
| `box_split_long_p2` | 6.79e-3 | 2.75e-2 | [-0.018, 0.976] | [-0.0177, 0.989] | 6.59e-2 |
| `box_delaunay_p2` | 0.212 | 4.24 | [-5.92, 5.58] | [-8.66, 2.60] | 906 (old [-117, 137], new [-268, 1015]) |
| `fold_an_fold_p2` | 1.60e-3 | 7.18e-5 | [-0.634, 1.025] | [-0.634, 1.025] | 1.4e-6 |

`fold_an_fold_p2` `misfit_python` (centroid) 0.0886140 -> 0.0860909 (gauss4 0.0235292 -> 0.0235310).
`fold_an_fold_p1` `misfit_python` 0.0938010 -> 0.0938349. The Rust tests `fold_misfit_p1` and
`fold_misfit_p2_centroid` pass with the new files. The fold fixtures have no tangent data (kinds:
`normal`, `value`).

The weights of the `observations` in the files do not change (max difference 0).

### Mesh fault references `packages/loop_model_core/tests/data/mesh_faults/*.npz`

Generator: `tests/native/make_mesh_fault_fixtures.py --force --npz` (Python solve, repository folder).
`scipy.sparse.linalg.cg` counts the iterations; the script stops with an error for a solve that
does not converge or needs more than `10 * nodes` iterations: it did not stop.
The file keys are the same. The `.npz` have no tangent data. Frame coordinate ranges are the ranges
of `frame::fault::c` (4000 or 2000 or 1440 finite points). Old PLI coordinate 1 is about 1e-13 (the
fault frame coordinate 1 had no data row weight: it was flat), the new one has a real range.

| File | c0 old range | c0 new range | c1 old range | c1 new range | c2 old range | c2 new range |
|---|---|---|---|---|---|---|
| `an_fault_throw__PLI` | [-2.2684, 2.2908] | [-2.2684, 2.2908] (diff 6e-7) | [-5.855e-13, 5.862e-13] | [-0.52646, 0.51678] | [-1.591e-4, 1.626e-4] | [-0.46553, 0.46553] |
| `an_fault_throw__P2` | [-1.5582, 1.558] | [-1.5578, 1.5582] | [-0.34116, 0.34292] | [-0.34275, 0.34236] | [-0.33219, 0.33383] | [-0.33202, 0.33432] |
| `an_fault_tip__PLI` | [-2.2684, 2.2908] | same (diff 5.5e-6) | [-5.870e-13, 3.586e-13] | [-0.52697, 0.51726] | [-2.4028, 2.5628] | [-2.4073, 2.5672] |
| `an_fault_tip__P2` | [-1.5582, 1.558] | [-1.5578, 1.5582] | [-0.34084, 0.34118] | [-0.34196, 0.34084] | [-2.211, 2.2255] | [-2.2145, 2.2228] |
| `ex_fault_1_fault_only__PLI` | [-4.2872, 8.1974] | same (diff 6.8e-6) | [-4.1216, 4.1317] | [-4.9378, 10.491] | [0, 0] | [-0.19991, 0.92947] |
| `ex_fault_1_fault_only__P2` | [-8.5028, 10.348] | [-8.4681, 10.315] | [-275.36, 3.7625] | [-233.61, 13.702] | [-1.0509, 30.277] | [-1.0372, 27.028] |
| `ex_basic_7_fault_parameters_a__PLI` | [-5.0456, 3.9837] | [-5.0452, 3.9832] | [-1.711e-5, 8.636e-6] | [-0.88779, 0.18092] | [-1.3338, 1.3269] | [-1.327, 1.3343] |
| `ex_basic_7_fault_parameters_a__P2` | [-4.4338, 4.4335] | [-4.4339, 4.4336] | [-0.57226, 0.24211] | [-0.57671, 0.24804] | [-1.3295, 1.333] | [-1.3312, 1.3328] |

Max abs difference of the frame (c0, c1, c2) and of the displacement, old -> new, and the ids:

| File | max diff c0 | max diff c1 | max diff c2 | max diff displacement (old range -> new range) | ids that differ |
|---|---|---|---|---|---|
| `an_fault_throw__PLI` | 6e-7 | 0.526 | 0.466 | 0 ([0,100]) | 0 of 4000 |
| `an_fault_throw__P2` | 7.05e-4 | 2.19e-3 | 5.4e-4 | 0 ([0,100]) | 0 of 4000 |
| `an_fault_tip__PLI` | 5.5e-6 | 0.527 | 4.5e-3 | 0.281 ([0,98.619] -> [0,98.678]) | 0 of 4000 |
| `an_fault_tip__P2` | 7.05e-4 | 1.85e-3 | 4.9e-3 | 0.177 ([0,98.647] -> [0,98.686]) | 0 of 4000 |
| `ex_fault_1_fault_only__PLI` | 6.8e-6 | 10.3 | 0.929 | 248 ([-248.48,249.5] -> [-248.44,249.32]) | no ids key |
| `ex_fault_1_fault_only__P2` | 5.16e-2 | 42.2 | 3.26 | 48.2 ([-216.31,247.79] -> [-215.45,247.9]) | no ids key |
| `ex_basic_7_fault_parameters_a__PLI` | 5.1e-4 | 0.888 | 8.3e-3 | 0.0679 ([-23.095,22.972] -> [-23.094,22.973]) | 5 of 4000 |
| `ex_basic_7_fault_parameters_a__P2` | 5.1e-4 | 6.0e-3 | 1.8e-3 | 1.46e-2 ([-23.027,23.041] -> [-23.027,23.043]) | 0 of 4000 |

Python solve (scipy `cg`, rtol 1e-8, atol 1e-7 or 1e-6, `maxiter` default = 10 times the unknowns).
Each solve of a fault converged. `iterations` per coordinate (c0, c1, c2) and the limit
`10 * nodes`:

| Case | nodes | iterations c0, c1, c2 | limit 10 * nodes | largest ratio |
|---|---|---|---|---|
| `an_fault_throw` PLI | 56448 | 7052, 2877, 1342 | 564480 | 0.012 |
| `an_fault_throw` P2 | 80410 | 78943, 32313, 6405 | 804100 | 0.098 |
| `an_fault_tip` PLI | 55080 | 6694, 3315, 1378 | 550800 | 0.012 |
| `an_fault_tip` P2 | 80410 | 78943, 42818, 6380 | 804100 | 0.098 |
| `ex_fault_1_fault_only` PLI | 55080 | 7640, 3208, 1340 | 550800 | 0.014 |
| `ex_fault_1_fault_only` P2 | 80410 | 119201, 76021, 6770 | 804100 | 0.148 |
| `ex_basic_7_fault_parameters_a` PLI | 57040 | 7289, 2797, 1239 | 570400 | 0.013 |
| `ex_basic_7_fault_parameters_a` P2 | 83054 | 142470, 34195, 6188 | 830540 | 0.172 (largest of all 8 cases) |

No blocker: no solve reaches `10 * nodes`. The Python stop rule is the scipy rule: `max(rtol * |b|, atol)`.

The 10 JSON instruction files of the same folder (8 and 2 `gauss4`) were written again: none
changed against HEAD, so the question of T010 about `ex_fault_1_fault_only__fault__PLI.json`
(44 rows or 25410 rows of `jobs[1].orthogonal[1].points`) does not come back: the file is the
file of HEAD.

### Python goldens `packages/loop_interpolation/tests/golden/golden_files/`

Generator: `harness.compute` and `harness.save_golden` (the script of `README.md`: `--update-golden`), run
with the output folder in scratch. 27 pairs. Test limits: field `atol` 1e-5 (value) and 1e-4 (gradient);
constraints with `_compare_family`. "dv" and "dg" are the max abs difference of value and gradient on the 15^3 probe
grid. No golden case has tangent data.

No change (field and constraints within the limits): all `FD` and `FDFold` pairs (dv at most 2e-10).
Failed tests and values:

| Pair | field test | dv | dg | constraint families that change | metrics old -> new |
|---|---|---|---|---|---|
| `planar_dip-P1` | pass | 2.1e-8 | 8.0e-8 | edge jump (`w_min`, `w_max`, `WA_fro`) | no change over 1e-3 relative |
| `planar_dip-P2` | pass | 1.7e-6 | 5.5e-5 | 9 families (shared element jump cp0-cp2, gradsteepness_0-5; weights) | `angle_median` 7e-5 -> 1e-5 |
| `planar_extrapolation-P1` | pass | 5.3e-9 | 3.4e-8 | edge jump | no change over 1e-3 relative |
| `planar_extrapolation-P2` | pass | 6.1e-7 | 1.8e-5 | 9 families | `angle_median` 2e-5 -> 1e-5 |
| `planar_noisy-P1` | fail | 5.3e-3 | 2.56e-2 | edge jump | `value_rms` 0.01952 -> 0.01866; `angle_median` 1.564 -> 1.519 |
| `planar_noisy-P2` | fail | 4.17e-3 | 0.109 | 9 families | `value_rms` 0.01819 -> 0.01795; `angle_median` 1.453 -> 1.435 |
| `dome-P1` | fail | 2.79e-2 | 0.130 | edge jump | `value_rms` 0.0425 -> 0.03881; `angle_median` 9.13 -> 9.22 |
| `dome-P2` | fail | 1.47e-2 | 0.484 | 9 families | `value_rms` 0.02638 -> 0.02745; `angle_median` 6.27 -> 6.94 |
| `fold_section-P1` | fail | 4.76e-2 | 0.218 | edge jump | `value_rms` 0.0802 -> 0.0703; `angle_median` 24.57 -> 20.05 |
| `fold_section-P2` | fail | 2.47e-2 | 0.689 | 9 families | `value_rms` 0.0707 -> 0.0695; `angle_median` 20.7 -> 19.59 |
| `fold_sparse-P1` | fail | 1.67e-2 | 3.95e-2 | edge jump | `value_rms` 0.1492 -> 0.1517; `angle_median` 39.9 -> 39.98 |
| `fold_sparse-P2` | fail | 3.00e-2 | 0.912 | 9 families | `value_rms` 0.1488 -> 0.1539; `angle_median` 39.41 -> 40.10 |
| `fold_sparse-DFI` | fail | 2.55e-5 | 6.08e-5 | 4 families (edge jump, fold regularisation 1-3) | no change over 1e-3 relative |
| `fold_sparse-P2Fold` | pass | 5.6e-6 | 3.5e-5 | 9 families | no change over 1e-3 relative |
| `refolded_sparse-P1` | fail | 4.08e-2 | 0.137 | edge jump | `value_rms` 0.0874 -> 0.0853; `angle_median` 40.03 -> 36.34 |
| `refolded_sparse-P2` | fail | 3.54e-2 | 1.17 | 9 families | `value_rms` 0.08904 -> 0.08651; `angle_median` 33.16 -> 32.24 |
| `refolded_sparse-DFI` | fail | 2.56e-5 | 6.51e-5 | 4 families | no change over 1e-3 relative |
| `refolded_sparse-P2Fold` | pass | 6.5e-6 | 3.7e-5 | 9 families | no change over 1e-3 relative |

The 31 failed tests are: `test_matches_golden_field` for the 12 pairs marked "fail" (`planar_noisy`,
`dome`, `fold_section` P1 and P2; `fold_sparse` and `refolded_sparse` P1, P2 and DFI),
`test_matches_golden_constraints` for 18 pairs (all P1, P2, DFI and P2Fold pairs, `planar_dip` to
`refolded_sparse`), and `test_p2_normal_weight_has_effect` (see below): 12 + 18 + 1 = 31.

`test_p2_normal_weight_has_effect` (`test_golden.py`, `planar_noisy` P2, `npw` 1 against 100): the
maximum difference is 3.20e-4 with the mean face area, above 1e-4. The limit is 1e-4 again (the
value before spec 029); the comment of T012 is removed.

### Model golden cases `tests/model_golden/cases/`

Only 3 cases use PLI or P2 (`recipe.yaml`). Numbers come from `compare_engines("reference", "python", tier="re-solve")`.
The old numbers come from the base commit `5a211934` (copy of the Python sources in scratch). The 3 cases have
no tangent data (0 tangent constraints in the log).

| Case | Value | Old (base) | New |
|---|---|---|---|
| `ex_fold_1_foliation` (P1, 20 normals) | status | pass | pass after fold decision C (see "ex_fold_1 goldens") |
| | `surface_distance` s0@-666.1, 606.2, 1900.3 | 7.7e-7, 8.6e-7, 9.6e-7 | 228.52, 220.22, 231.97 before the regeneration; 5.9e-13, 5.4e-13, 8.6e-13 after |
| | `orientation_misfit` s0 | 0.7845514 | 0.8146891 (limit 0.86301 before, 0.89616 after) |
| `ex_fold_1_folded_foliation` (baseline failure) | `surface_distance` s1__1@0.0 | inf (limit 10.0) | 3394.77 before the regeneration; 9.1e-13 at -1732.5, -0.05, 1732.5 after |
| `ex_fold_3_p2_fold` (baseline failure) | `surface_distance` s0@-329.7, -81.4, 185.1 | 21789.17, 6437.61, 15542.11 | the same 3 numbers: no change (P2 fold) |

`golden_pli.rs` (`an_flat_layers`): passes with no change.
`tests/integration/test_recipe_examples.py::test_example_round_trip[fold_3_p2_fold]` is a baseline failure
(`DID NOT RAISE RecipeError`): no change.

### Summary table

| File or case | Owner spec | Old | New |
|---|---|---|---|
| `fixtures/mesh/cube_split_p1.json` (tangent data change) | 015 | (the file) | max diff nodes 4.59e-2 |
| `fixtures/mesh/box_split_long_p1.json` (tangent data change) | 015 | | 3.26e-2 |
| `fixtures/mesh/box_delaunay_p1.json` | 015 | | 0.433 |
| `fixtures/mesh/fold_an_fold_p1.json` | 015 | | 7.84e-2 |
| `fixtures/mesh/*_p2.json` (4 files) | 015 | | 1.67e-2, 1.55e-2, 0.237, 1.72e-3 |
| `tests/data/mesh_faults/*.npz` (8 files) | 021 | PLI c1 range about 1e-13 | PLI c1 range 0.5 to 10; converged, at most 0.172 of `10 * nodes` |
| `golden_files/` (18 pairs) | none (before the numbered specs) | | see "Python goldens" |
| `model_golden/cases/ex_fold_1_foliation` | 008 | `orientation_misfit` 0.7845514 | 0.8146891 |
| `model_golden/cases/ex_fold_1_folded_foliation` | 008 | inf | passes after regeneration |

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
| planar_dip P1 / P2 | 2.12e-8 / 1.7e-6 | 8.0e-8 / 5.5e-5 |
| planar_extrapolation P1 / P2 | 5.3e-9 / 6.1e-7 | 3.4e-8 / 1.8e-5 |
| planar_noisy P1 / P2 | 5.3e-3 / 4.17e-3 | 2.56e-2 / 0.109 |
| dome P1 / P2 | 2.79e-2 / 1.47e-2 | 0.130 / 0.484 |
| fold_section P1 / P2 | 4.76e-2 / 2.47e-2 | 0.218 / 0.689 |
| fold_sparse P1 / P2 / DFI / P2Fold | 1.67e-2 / 3.00e-2 / 2.55e-5 / 5.6e-6 | 3.95e-2 / 0.912 / 6.1e-5 / 3.5e-5 |
| refolded_sparse P1 / P2 / DFI / P2Fold | 4.08e-2 / 3.54e-2 / 2.56e-5 / 6.5e-6 | 0.137 / 1.17 / 6.5e-5 / 3.7e-5 |

Answer (c): `test_golden.py::test_p2_normal_weight_has_effect` has the limit 1e-4 again: the npw
effect on `planar_noisy` P2 is 3.20e-4 with the mean face area.

Answer (b): see the next section.

### ex_fold_1 goldens (fold decision C)

Reason: the dataset `s0` of `ex_fold_1_foliation` has 20 normals and no value data. The scale and the
offset of its field come from the regularisation only. A uniform change of -24% of the edge jump
weight moves the surfaces by about 50, while the orientation misfit stays within its limit. The
distance check measures the field scale, not its geometry. Both cases were made again with
`python -m tests.model_golden.regenerate --case ex_fold_1_foliation ex_fold_1_folded_foliation --write --reason "..."`.
No other case changed. The tool also wrote the files `data.csv` and `recipe.yaml` of both cases
(the random data columns and the uuids of the stratigraphic column are new).

| Case | Value | Before (reference of spec 008) | HEAD, before the regeneration | After the regeneration |
|---|---|---|---|---|
| `ex_fold_1_foliation` | `orientation_misfit` s0 | 0.7845514 | 0.8146891 (limit 0.86301) | 0.8146891 (limit 0.89616) |
| | `surface_distance` s0 (3 levels) | 7.7e-7, 8.6e-7, 9.6e-7 | 228.52, 220.22, 231.97 | 5.9e-13, 5.4e-13, 8.6e-13 |
| `ex_fold_1_folded_foliation` | `orientation_misfit` s1__0, s1__1, s0 | 0.0, 54.2189, 5.27353 | 0.0, 0.0, 5.27352 | 0.0, 0.0, 5.27352 |
| | `surface_distance` s1__0 (3 levels) | 1.1e-3 | 1.1e-3 | 1.4e-12 |
| | `surface_distance` s1__1 (0.0 before; 3 levels after) | inf | 3394.77 | 9.1e-13 |
| | `surface_distance` s0 (3 levels) | 1.9e-3 to 3.1e-3 | 1.9e-3 to 3.1e-3 | 7.6e-13 |

The "Before" column of the second case holds the values of the check at the base commit as far as
they are known (see "Model golden cases"); the reference of spec 008 had `s1__1@0.0` distance inf.

Diagnosis of `s0` of `ex_fold_1_foliation` (distances at s0 -666.12 / 606.24 / 1900.32; misfit):

| Run | Distances | Misfit |
|---|---|---|
| HEAD, all factors | 228.52 / 220.22 / 231.97 | 0.8147 |
| area = volume = 1 | 7.7e-7 / 8.6e-7 / 9.6e-7 | 0.7846 |
| area factor only | 228.52 / 220.22 / 231.97 | 0.8147 |
| volume factor only | 7.7e-7 / 8.6e-7 / 9.6e-7 | 0.7846 |
| all edge jumps x 0.7555 | 56.88 / 47.99 / 54.30 | 0.4595 |
| all edge jumps x 1.3291 | 54.66 / 46.29 / 53.34 | 1.3303 |

The area factor on the `s0` mesh is 0.7555 to 1.3291, mean 1. These numbers were measured before
the regeneration of T020. T020 does not change the solve of `s0`.

## Fault checks after the removal of `scaled_stop` (T014)

Rust mesh fault frames now stop on the default CG rule (relative residual of the
unscaled system). Python stops on the Jacobi-scaled residual. Both solves converge,
but they end at different points of the flat valley of the least squares problem.
Decisions: plan.md "Answers", T014 decisions (2026-12-17).

SC-002, iterations of each frame job (Rust, c0 / c1 / c2; limit `10 * nodes` = 550800 to 830540):

| Case | `scaled_stop` on (T013) | Default rule (T014) |
|---|---|---|
| an_fault_throw PLI | 7053 / 1342 / 2877 | 7437 / 1490 / 3788 |
| an_fault_tip PLI | 6694 / 1378 / 3863 | 7035 / 1519 / 3894 |
| ex_fault_1 PLI | 7640 / 1341 / 3208 | 7727 / 1155 / 3368 |
| ex_basic_7 PLI | 7289 / 1239 / 2797 | 8307 / 1331 / 3288 |
| an_fault_throw P2 | 78837 / 6427 / 32318 | 92185 / 6654 / 52886 |
| an_fault_tip P2 | 78837 / 6387 / 42816 | 92185 / 7577 / 31165 |
| ex_basic_7 P2 | 142263 / 6192 / 34251 | 145339 / 6412 / 32519 |
| ex_fault_1 P2 | 119218 / 6769 / 75565 | 95623 / 5732 / 75466 |

Widened tolerances (the 2 stop rules; the reason is also written at each constant
in `packages/loop_model_core/tests/update_mesh_fault.rs`):

| Check | Old limit | New limit | Worst value |
|---|---|---|---|
| `check_frame` PLI (SC-003) | 1e-3 of the range | `FRAME_TOLERANCE_PLI` = 1e-2 of the range | 3.4e-3 (ex_basic_7 c1) |
| `check_frame` P2 (SC-003) | 1e-3 of the range | `FRAME_TOLERANCE_P2` = 3e-2 of the range | 1.9e-2 (ex_fault_1 c1: 4.80 of 247) |
| `s5_the_displacement_...`, an_fault_tip PLI | 0.1 absolute | 1e-2 * max\|python\| = 0.987 | max diff 0.294 |
| `s5_the_displacement_...`, an_fault_tip P2 | 0.1 absolute | 1e-2 * max\|python\| = 0.987 | max diff 0.288 |

The an_fault_tip limit is "throw within 1%" applied to the throw (100). A per-point
relative limit of 1% failed near the tip, where the displacement goes to 0: 4.5% (PLI)
and 2.4% (P2) at a point with |python| = 2.4. The other cases keep 0.1.

Other test changes:

- `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list`: coordinate 1
  of fault "b" must have a range of more than `FRAME_FLAT_LIMIT` = 1e-3 (absolute, frame
  units) at the probes. Measured: 0.032. Before spec 029 it was about 1e-6 (flat).
- `s4_the_kept_orthogonal_rows_of_ex_fault_1_pli_are_the_python_points`: the fixture has
  25410 points (was 44, build answer d), and no orthogonal point is left out.

Known gap (stays `[!]`): `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace`,
P2 only: dot 0.1134 at [500, 350, 450], limit 0.05. PLI and FDI pass. The value is the same
with `scaled_stop` on, so the cause is the P2 measure weight, not the stop rule. No P2
default weight changed (FR-005). At baseline the test failed with NoConvergence.

Run time: `cargo test --release --test update_mesh_fault` takes about 1 h 50 min
(parallel run 6598 s). The 3 P2 frame cases now converge, at 20 to 40 min of CG each.
Before spec 029 they stopped early with NoConvergence. No limit changed for the time.

Of the 14 `[!]` tests of `update_mesh_fault` in baseline.md, 13 pass now; the trace
anisotropy P2 test is the one left. `update_faulted_fault` (32) and
`update_abutting_fault` (33) pass, serial and with `--features parallel`.

## P2 mesh solves parked (user decision, 2026-12-17)

One P2 mesh fault frame takes 20 to 40 min of CG after the removal of `scaled_stop`.
The user parked P2. A later spec studies P2 speed. Only test files change; no
production code changes after `9ecdd94c`. The parked tests run with `-- --ignored`.

Slow only (reason "P2 mesh solves are parked by spec 029: too slow; a later spec
studies P2 speed"), in `update_mesh_fault.rs`:

- `s4_frame_an_fault_throw_p2_agrees_with_python`
- `s4_frame_an_fault_tip_p2_agrees_with_python`
- `s4_frame_ex_fault_1_p2_agrees_with_python`
- `s4_frame_ex_basic_7_p2_agrees_with_python`
- `s5_the_ids_of_a_model_with_a_mesh_fault_are_the_python_ids_p2`
- `s5_the_displacement_of_a_mesh_fault_is_the_python_displacement_p2`

These passed in the T014 runs before they were parked.

Known failures, parked with the slow P2 solves:

- `update_fault.rs` `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault_p2`:
  jump 99.98 against throw 100, limit 1e-2. New at spec 029; `baseline.md` does not
  list it. The cause is not checked. It may be the measure weight of spec 029.
- `update_mesh_fault.rs`
  `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace_p2`:
  dot 0.113 against 0.05 (the known P2 gap of T014).

The PLI parts of the 4 split tests keep their old names and are not ignored.

## T015: saved fields and the parallel feature

At the P2 parking change (on `9ecdd94c`), with `--features parallel`, release:

- `loop_model_core` `cargo test --release --no-fail-fast --features parallel`: every
  test binary passes except `update_fault`, where only
  `gold_uncut_advanced_1_gives_the_reference_unit_ids` fails (known, OP8 in baseline.md).
  `fields_file` and `solved_fields` (16) pass with no file change. `update_mesh_fault`:
  36 passed, 7 ignored (parked P2), 764 s.
- `loop_interpolation_core` `cargo test --release --no-fail-fast --features parallel`:
  30 of 30 test binaries pass.

No new failure against baseline.md.

## Final checks (T018)

<!-- Written in ASD-STE100 Simplified Technical English. -->

Final commit: `db094558` (HEAD, branch `feat/029-pli-orthogonal-weight`). Date: 2026-12-17.
Start commit of the spec: `5a211934`. The bindings were built again from this commit before
the Python runs. Result: no new failure, with one exception (see "New failure").

### Command results

| Command | Result | Against `baseline.md` |
|---|---|---|
| `cargo test --release` in `packages/loop_interpolation_core` | pass: 303 passed, 0 failed, 14 ignored (30 test binaries) | no new failure |
| `cargo clippy --all-targets -- -D warnings` in `packages/loop_interpolation_core` | pass | no new failure |
| `cargo fmt --check` in `packages/loop_interpolation_core` | pass | no new failure |
| `cargo test --release` in `packages/loop_model_core` | fail: 1004 passed, 1 failed, 14 ignored. The first run stopped at `update_fault`; the run was done again with `--no-fail-fast` to run all binaries. The one failure is `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids` (390 of 464829 ids differ): OP8, known | no new failure |
| `cargo clippy --all-targets -- -D warnings` in `packages/loop_model_core` | pass | no new failure |
| `cargo fmt --check` in `packages/loop_model_core` | pass | no new failure |
| `--features parallel`, both packages | not run again. Result copied from "T015" (done at this commit): `loop_model_core` every binary passes except OP8 (known), `update_mesh_fault` 36 passed and 7 ignored; `loop_interpolation_core` 30 of 30 binaries pass | no new failure |
| `cargo check --all-targets` in `packages/loop_common_core` | pass | no new failure |
| `cargo check --all-targets` in `packages/loop_interpolation_core_py` | pass | no new failure |
| `cargo check --all-targets` in `packages/loop_model_core_py` | pass | no new failure |
| `python3 packages/loop_common_core/tools/check_layers.py` (layer check, from `.dev-tools` and `baseline.md`) | pass: exit code 0 | no new failure |
| `.venv/bin/python -m pytest` | fail: 29 failed, 3786 passed, 127 skipped, 117 deselected (17 min 10 s) | the 29 failed names are the 29 names of groups 1 to 5 of `baseline.md` (6, 11, 9, 1, 2 in the same files; the 2 tests of group 6 pass after the merge of spec 023). No new failure |
| `.venv/bin/python -m pytest -m golden_slow` | fail: 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed (40 min 22 s) | 7 of the 8 names are baseline names. One name is new: see "New failure" |
| `.venv/bin/ruff check LoopStructural packages` | fail: 50 errors (8 fixable) | the same count as `baseline.md` (50, 8 fixable). No error is in a Python file that spec 029 changed |
| `uvx black --check` on the 12 Python files changed since `5a211934` | pass: 12 files would be left unchanged | no new failure |
| `git grep -n -w scaled_stop` | pass for code: 0 lines in code. 56 lines remain, all in documents: `ROADMAP.md` (1, the decision text of spec 029), `specs/021-native-mesh-fault-frames/` and `specs/029-pli-orthogonal-weight/` | the 15 code lines of `baseline.md` are removed |

The 14 ignored tests of `loop_model_core` are: 8 P2 tests parked by user decision (section
"P2 mesh solves parked": 6 in `update_mesh_fault.rs` with the slow reason, `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace_p2`
in `update_mesh_fault.rs`, and `update_fault.rs` `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault_p2`)
and 6 ignored tests that were ignored before this spec (timed or 1 000 000 row tests,
`golden_p2_builds_with_the_default_size`). `update_mesh_fault`: 36 passed, 7 ignored.
`update_faulted_fault`: 33 passed. `update_abutting_fault`: 32 passed.
`loop_interpolation_core` has 303 passed (297 at baseline; spec 029 added tests).

The files changed since `5a211934` in Python: `LoopStructural/modelling/features/builders/_geological_feature_builder.py`,
`packages/loop_interpolation/src/loop_interpolation/{_discrete_interpolator,_finite_difference_interpolator,_measure,_native,_p1interpolator,_p2interpolator}.py`,
`packages/loop_interpolation/tests/test_measure_weight.py`,
`packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py`,
`tests/native/make_mesh_fault_fixtures.py`, `tests/native/test_mesh_fault_fixtures.py`,
`tests/unit/validation/test_fold_frame_coordinate1.py`.

### New failure

One test failed that is not in `baseline.md`. It is now an OP10 `xfail` (see below).

- `tests/model_golden/test_regularisation_sensitivity.py::test_regularisation_x10_fails[ex_fold_1_folded_foliation]`
  (`pytest -m golden_slow`): `ex_fold_1_folded_foliation does not react to regularisation x10`.
  At baseline the reference of this case did not match the Python result (`surface_distance`
  s1__1 was inf), so the comparison with the x10 engine failed too and this test passed by
  chance. After fold decision C (the regeneration of the 2 `ex_fold_1` cases, section "ex_fold_1
  goldens") the case matches its reference, and the x10 comparison now also passes. This is
  the same kind of case as `ex_fold_1_foliation`, which is already in `INSENSITIVE`
  (OP10, `xfail`). Decision (managing session, 2026-12-17): `ex_fold_1_folded_foliation`
  is now in `INSENSITIVE` (OP10, `xfail`), with "max surface distance 0.077 (tolerance 10)"
  (measured at `db094558`: s1 distances 0.046 to 0.077, s0 6.6e-6). Only the test file
  changed. The test now gives `1 xfailed`.
- The baseline failure `test_example_case_matches_reference[ex_fold_1_folded_foliation]` passes now.
  `test_example_case_matches_reference[ex_fold_1_folded_foliation]` is thus not in the list of 8.

### The `[!]` PLI tests of specs 021 to 023

All 16 tests from `baseline.md` pass now (`cargo test --release`, release, no feature; the same
tests pass in the T015 parallel run).

| Test | Baseline | Now |
|---|---|---|
| `update_mesh_fault` `s4_frame_an_fault_throw_pli_agrees_with_python` | fail | pass |
| `s4_frame_ex_basic_7_pli_agrees_with_python` | fail | pass |
| `s4_frame_ex_fault_1_pli_agrees_with_python` | fail | pass |
| `s4_frame_an_fault_tip_pli_agrees_with_python` | fail (NoConvergence) | pass |
| `s5_the_displacement_of_a_mesh_fault_is_the_python_displacement` | fail | pass (limit changed, see below) |
| `s5_the_ids_of_a_model_with_a_mesh_fault_are_the_python_ids` | fail | pass |
| `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace` | fail | pass for FDI and PLI. The P2 part is the new test `..._trace_p2`: ignored (parked), dot 0.113, limit 0.05 |
| `s5_edit_the_data_of_a_mesh_fault_builds_the_fault_and_its_user` | fail | pass |
| `s5_a_mesh_fault_cut_by_an_unconformity_acts_only_where_the_cut_keeps_it` | fail | pass |
| `s5_the_9_pairs_of_fault_and_foliation_methods_differ_by_the_throw` | fail | pass |
| `s5_a_foliation_that_is_cut_by_a_foliation_with_a_mesh_fault_follows_the_fault` | fail | pass |
| `s5_edit_the_displacement_of_a_mesh_fault_builds_only_its_user_and_not_its_frame` | fail | pass |
| `s5_edit_the_steps_of_a_mesh_fault_builds_only_its_user` | fail | pass |
| `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list` | fail | pass (coordinate 1 limit, see below) |
| `update_faulted_fault` `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method` (spec 022 T013) | fail (NoConvergence) | pass |
| `update_abutting_fault` `s4_the_abut_works_with_a_pli_fault_a` (spec 023) | fail (NoConvergence) | pass |

The 4 P2 variants that were split from the PLI tests and the P2 frame tests are ignored
by user decision; see "P2 mesh solves parked". They are not a failure of this spec.

### SC-003 tolerances changed by T014

T014 widened the tolerance only for PLI and P2, because both solves converge and only the 2
stop rules differ (Rust stops on the default relative residual, Python on the Jacobi-scaled
residual). Details and worst values: section "Fault checks after the removal of `scaled_stop` (T014)".

- `check_frame` PLI: `FRAME_TOLERANCE_PLI` = 1e-2 of the range (was 1e-3). Worst value 3.4e-3.
- `check_frame` P2: `FRAME_TOLERANCE_P2` = 3e-2 of the range (was 1e-3). Worst value 1.9e-2. These
  P2 tests are ignored now (parked).
- Displacement of `an_fault_tip` (PLI and P2): 1e-2 * max|python displacement| = 0.987 (was
  0.1 absolute). This is "throw within 1 %" applied to the throw. The worst difference is 0.294.
  The other cases keep 0.1.
- Coordinate 1 of fault "b" in `s5_the_order_...`: the range must be more than `FRAME_FLAT_LIMIT`
  = 1e-3 (absolute). This is a new check, not a wider one (measured 0.032).

### FR and SC with evidence

| Item | Evidence |
|---|---|
| FR-001 (weight `w * measure / reference measure`, the reference measure, the factor of the optional PLI scale, P2 without own size factor) | Python: `packages/loop_interpolation/tests/test_measure_weight.py` (`test_graded_mesh_factors_follow_the_rule`, `test_split_grid_volume_factors_have_mean_one`, `test_the_mean_area_factor_is_1_on_a_delaunay_mesh_and_on_a_split_grid`, `test_p1_edge_jumps_have_the_weight_w_area_factor`, `test_p2_grad_steepness_rows_have_the_volume_factor`, `test_p2_edge_jumps_have_the_weight_w_quadrature_weight_area_factor`). Rust: `mesh_method::view` tests `measures_of_two_tetrahedra` and `a_split_grid_has_a_mean_volume_factor_and_a_mean_area_factor_of_1`; `mesh_measure_weights` `p1_row_weights_agree_with_python`, `p2_row_weights_agree_with_python` |
| FR-002 (point data rows have `w`) | `mesh_measure_weights` `p1_value_gradient_and_normal_rows_have_the_data_weight`, `p2_point_data_rows_have_the_data_weight`, `p1_tangent_data_rows_have_the_weight_w_in_both_engines`; Python `test_value_norm_and_gradient_rows_have_the_weight_w`, `test_p1_tangent_data_rows_have_the_weight_w` |
| FR-003 (same rule and same row weights in both engines) | `mesh_measure_weights` (all 5 tests pass in `cargo test --release` of `loop_interpolation_core`); the 8 mesh fixtures and 8 mesh fault references made again (section "Changed references") |
| FR-004 (fault frames, fold frames, foliations on a mesh) | Fault frames: `update_mesh_fault` `s4_frame_*_pli_agrees_with_python`. Foliations: `s5_` tests and the golden fixtures. Fold support rows: `mesh_fold` (10 tests) and Python `tests/unit/validation/test_fold_frame_coordinate1.py`. The Rust fold frame build is spec 025 (see "Limits") |
| FR-005 (a default weight changes only if SC-001 to SC-004 fail) | No default weight changed. The PLI checks of SC-001 to SC-004 pass with the current defaults (section "The `[!]` PLI tests"). The P2 gaps are parked (see "Limits") |
| FR-006 (only behaviour in Python, recorded in `ROADMAP.md`) | `ROADMAP.md`, "Measure weight of PLI and P2 mesh terms (spec 029)" (T016). The release notes are not part of this repository check |
| FR-007 (changed references made again, listed, solves converge in at most 10 times the node count) | This file, section "Changed references" (the first section: mesh fixtures, mesh fault `.npz`, Python goldens, model goldens, the table of iterations with the largest ratio 0.172) |
| FR-008 (changed foliation results listed with old and new value) | This file, section "Changed references", tables "Python goldens", "Model golden cases", "ex_fold_1 goldens" |
| FR-009 (a measure of 0 gives an error that names the element or the face) | Rust: `mesh_method::view` test `caller_faces_with_an_area_of_0_give_an_error`. Python: `test_a_bad_measure_gives_a_value_error_that_names_it` |
| FR-010 (`scaled_stop` removed) | `git grep -n -w scaled_stop` has no match in code (see "Command results"); section "Fault checks after the removal of `scaled_stop` (T014)" |
| SC-001 (PLI fault jump 99 to 101 at z = 300, 500, 650) | `update_mesh_fault` `s5_the_9_pairs_of_fault_and_foliation_methods_differ_by_the_throw` passes (it checks the 3 levels, limit 1 % of the throw) |
| SC-002 (iterations at most 10 times the node count, default stop rule) | `check_frame` asserts `iterations <= 10 * n_nodes` in `s4_frame_an_fault_throw_pli_agrees_with_python`, `s4_frame_an_fault_tip_pli_agrees_with_python`, `s4_frame_ex_fault_1_pli_agrees_with_python`, `s4_frame_ex_basic_7_pli_agrees_with_python`: all pass. The iterations of the 4 PLI and the 4 P2 cases are in the T014 table (largest P2 count 145339 of 830540). The P2 tests are ignored now. The Python solves: table "Python solve" of "Changed references" |
| SC-003 (SC-002 check of spec 021 passes with the new references) | The same 4 PLI tests pass. Tolerances: see "SC-003 tolerances changed by T014". The 4 P2 frame tests passed in the T014 runs and are ignored now (parked) |
| SC-004 (the `s5_` geometry tests pass, the order test included) | `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list` and the other PLI `s5_` tests pass. The P2 `s5_` variants (`..._python_ids_p2`, `..._python_displacement_p2`, `..._trace_p2`) are ignored (parked) |
| SC-005 (row weights equal within 1e-12 relative, matched by kind and index) | `mesh_measure_weights` `p1_row_weights_agree_with_python`, `p2_row_weights_agree_with_python` (fixtures `row_weights_box_delaunay_p1.json` and `_p2.json`) |
| SC-006 (build time of `an_fault_throw` PLI at most 2 times 15 s) | pass (T017, `measurements.md`): on one Intel i7-12700H machine, median sum 25.509 s new (`40fdb604`) against 26.546 s old (`07fe4fcf`, spec 021 code), ratio 0.961 <= 2.0. The absolute 30.01 s limit is not checked: it is from the spec 021 Apple M2 Pro |

### Changed references

The list is in the first section of this file, "Changed references" (with the "Summary table"
and the sections "Regenerated pre-spec goldens (T012)" and "ex_fold_1 goldens (fold decision C)").

### Limits (plan.md "Gaps and limits")

- FR-004, fold frames on a mesh: the Rust fold frame build is spec 025 (not built). This spec
  covers the fold support constraint rows (OP4) and the Python fold path. No fold frame
  criterion exists.
- OP11: the constant-norm polish and the fold rows keep the element size or no factor.
- OP3: tangent data rows keep `w`. P1 tangent data results change in both engines
  (`cube_split_p1` and `box_split_long_p1`). A caller outside this repository that wants the
  volume factor must pass `element_weighted=True`.
- P2 mesh solves are parked by user decision: 8 tests are ignored, and the P2 time (20 to 40 min
  of CG for one frame) is for a later spec. The P2 gaps: `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault_p2`
  (jump 99.98 against 100) and the P2 trace anisotropy test (dot 0.113 against 0.05).
- SC-006 passes by the ratio on one machine (T017, `measurements.md`): 0.961.

## End review fixes

The end review (opus, Focus: all, 5a211934..c87a0255) gave 2 major and 5 minor findings.

- Major, FR-009: `_measure.py` `element_volume_factors` named the position in a subset of
  elements, not the element id. The message now names the element id. New test
  `test_the_error_names_the_element_with_a_measure_of_0` (failed before the fix;
  `test_measure_weight.py`: 27 passed).
- Major, SC-002: `check_frame` in `update_mesh_fault.rs` could not fail for PLI, because CG
  stops at `10 * nodes`. It now also requires `converged`. The 4 PLI `s4_frame_` tests pass.
- Fold rows (OP4 and OP11, managing session decision): the Rust `SupportConstraint::GradientOrthogonal`
  rows (fold orientation and fold axis) carry no measure factor now, as the Python fold
  rows. `support.rs` is back to its form at 5a211934. Fold rows carry no measure factor in
  either engine; spec 025 (fold frames) decides if they should. New test
  `p1_gradient_orthogonal_rows_have_no_volume_factor` (`mesh_measure_weights.rs`): equal row
  weights on all elements of the box-Delaunay P1 mesh. It does not compare with Python
  values (gap: no Python fold-row fixture).
  Checks after the change: `loop_interpolation_core` `cargo test --release` passes;
  `loop_model_core` `fold_build` 14 passed; `pytest -m golden_slow -k ex_fold_1` 2 passed,
  2 xfailed; `packages/loop_interpolation/tests` 744 passed, 34 skipped; `tests/native` and
  `test_fold_frame_coordinate1.py` 167 passed.
- 3 minors stay open (run-state.json `open_minor`). The wrong SC number in the `check_frame`
  doc comment is fixed with the SC-002 change.

Production code changed after `9ecdd94c`: `_measure.py` (Python) and `support.rs` (Rust).
