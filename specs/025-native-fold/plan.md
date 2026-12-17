# Implementation plan: Build folds in the Rust engine

**Feature**: `025-native-fold` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

Spec 029 is built on `feat/029-pli-orthogonal-weight` (final commit `40fdb604`). This
plan is made against that code (read-only worktree `LoopStructural-rs-029`). The build
branch is `feat/025-native-fold`, made from `feat/029-pli-orthogonal-weight`. Spec 024
is built beside this spec, also from 029. Line numbers below are those of the 029
branch.

Spec 024 touches the same files: `instructions/mod.rs` (blocked rule), `impact.rs`
(`propagate` gets a third argument), `model/build.rs` (`build_mesh_job`), `api.rs` and
`load.rs`. This spec changes other parts of these files. The second branch to merge
does a text merge only (see "Cascade").

Spec 029 Handover: a PLI or P2 element or face row has the weight
`w * measure / reference measure`. `MeshView::volume_factor(e)` and
`MeshView::area_factor(k)` give the factors in Rust; `_measure.element_volume_factors`
and `_measure.face_area_factors` give them in Python. The 029 end review (commit
`6a412ca9`) removed the factor from the Rust `GradientOrthogonal` and `GradientNorm`
rows again, and left the decision to this spec (FR-021).

The spec has no open `[NEEDS CLARIFICATION]` item. The clarifications C-1 to C-6 and
the decisions of 2026-12-17 are not open points here.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | FR-015 and story 6 scenario 2 say the rotation angles use the **restored** data, "as in Python". Python does not do this. `FoldFrame.calculate_fold_limb_rotation`, `calculate_fold_axis_rotation` and `calculate_intersection_lineation` read `feature_builder.get_gradient_constraints()` and `get_norm_constraints()`. These read `builder.data` (`_geological_feature_builder.py:460-505`): the raw world table. `add_data_to_interpolator` restores a copy (`data = self.data.copy()`, line 229). Which data? | Copy Python (FR-003): the angles and the fit use the raw world rows (gradient rows, then normal rows) of the folded feature, not restored, with no normal-to-gradient change. The frame features are read at these points with their own faults (as `feature_values`). The job rows are restored (D5). The maintainer corrects FR-015 and story 6 scenario 2 in a later spec edit. This plan does not change spec.md. | S4, S5 (the default applies) |
| OP2 | FR-004 asks for an error for a method that the engine cannot build. Python changes each method that is not `DFI` or `P2Fold` to `DFI`, with a warning (`_model_feature_factory.py:270-275` for a folded foliation, `376-380` for coordinate 0 of a folded fold frame). `ex_fold_2_refolded_folds` needs this: its folded fold frame has `interpolatortype: FDI`. | `FDI`, `PLI`, `P1`, `P2` and no type give `DFI` with the Python warning text (D5 `fold_mesh_order`). `FDI_CN` and `P1_CN` (constant norm, out of scope) give `Instructions` with the feature and the method name (FR-004). Coordinates 1 and 2 of a folded fold frame always use FDI, as Python. | S5 |
| OP3 | Python reads `av_fold_axis` by presence (`"av_fold_axis" in kwargs`, `_folded_feature_builder.py:127`). So `av_fold_axis: false` also uses the mean lineation. | Copy Python: `av_fold_axis.is_some()` uses the mean lineation (FR-003). The doc comment of the key says this. | S5 |
| OP4 | FR-013 accepts `solver: lu` "for fold frames and folded features". Python treats `lu` as `cg` for each feature. | Accept `lu` only for fold frames and folded features, as FR-013 says: `SharedSettings::allow_lu` (D5). A foliation or a fault with `lu` keeps the spec 017 error. The job uses the engine CG solver, the ridge factor `1e-8` and `warm_start: false` (Python sets no warm start for `lu`). | S5 |
| OP5 | The settings `svario`, and the top-level keys `fold_orientation`, `fold_axis_w`, `fold_normalisation`, `fold_norm`, `fold_regularisation` of a folded feature. Python stores `svario` and does not read it (`_folded_feature_builder.py:82`). The Python native path reads the fold weights only from `fold_weights` (`loop_interpolation/_native.py:341-351`). | Copy Python: `svario` has no effect. The top-level fold weight keys have no effect. Each top-level fold weight key that is set gives one warning in the update report: "the setting {key} of {feature} has no effect; use fold_weights.{key}". The S-variogram is computed when the wavelength switch is on (D4). | S5 |
| OP6 | The Python trigonometric fit cannot succeed: `TrigoFoldRotationAngleProfile.initial_guess` returns 3 values for a function of 4 parameters (`_trigo_fold_rotation_angle.py`). `curve_fit` raises `TypeError` (caught), then `update_params` sets `origin`, `wavelength` and `inflectionpointangle_min` and raises `IndexError` on `params[3]` (caught). The result is origin = mean coordinate, wavelength = guess, min = max of `arctan(deg2rad(angle))`, max = 0. | Copy Python (FR-003, SC-003): the engine gives the same partial profile and a warning "the fit of the {limb or axis} profile of {feature} failed; the first guess is kept" (story 2 scenario 5). No golden case uses this profile type. Record it as a limit. | S4 |
| OP7 | Which nonlinear solver gives the same local fit as `scipy.optimize.curve_fit` (spec risk 1)? `curve_fit` with no bounds is MINPACK `lmdif` through `leastsq`: forward-difference Jacobian, `ftol = xtol = 1.49012e-8`, `gtol = 0`, `maxfev = 200 * (n + 1)`, `epsfcn` = machine epsilon, `factor = 100`, `mode = 1`. It fails (raises) for `ier` not in 1 to 4, and raises `TypeError` for fewer data points than parameters. | Port MINPACK `lmdif` (with `qrfac`, `qrsolv`, `lmpar`, `enorm`, `fdjac2`) to `fold_fit/lm.rs` with these defaults. No new dependency. `info` 1 to 4 is a success. `m < n` is a failure with no call. | S4 |
| OP8 | FR-021 for the fold regularisation rows. After spec 029, these rows already have the area factor in both engines: Python `minimise_edge_jumps` (`_p1interpolator.py`, `w * face_area_factors`) is the function of `_add_directional_regularisation`; Rust `directional_rows` calls `edge_jumps_p1`/`edge_jumps_p2`, which multiply by `v.area_factor(k)`. The frame orthogonal rows of a fold frame also have the factor in both engines (`_geological_feature_builder.py:412` `element_weighted=True`; `build.rs` `element_weighted: true`). The spec text says the regularisation rows "use no volume" and the frame rows "carry no factor". | No code change for these rows. The S2 tests (SC-013) check them. The code changes of FR-021 are the orientation, axis and normalisation rows: Python DFI, Python P2Fold and the Rust `gradient_rows` (D2). | S2 (the default applies) |
| OP9 | Python DFI multiplies `A` and `B` of the orientation, axis and normalisation rows by the raw element volume. `add_constraints_to_least_squares` makes each row of `A` unit length and divides `B` by the same length (`_discrete_interpolator.py:444-447`). So the raw volume has no effect today, except the rounding. If FR-021 puts the factor on `A`, it has no effect too. | Put the factor on the row weight, not on `A`: `w = weight * fold_x * element_volume_factors(support)`. Remove `A *= vol` and `B *= vol`. Keep `B *= fold_normalisation` (the DFI target quirk: the target is `fold_norm * fold_normalisation`). Rust: `GradientNorm` target for P1 is `fold_norm * fold_normalisation`, for P2 `fold_norm` (D5). | S2 |
| OP10 | A history fold event with no `frame` key, and a group older than 2 fold events whose function names its own fold frame. | A fold event with no `frame` folds no group by position. Its defaults apply to no feature. No error (the event stays a placeholder of spec 020). A group older than 2 fold events gives the load error only if its function has no fold frame of its own (no `fold_frame` key, no `fold` block). The text asks for an explicit `fold_frame` key, so a key removes the error. | S3 |
| OP11 | Can a history fold event carry the supplied profile keys of FR-007? FR-022 lists the fold settings without them. | The event uses the same type as the `fold` block (`FoldSettings`), so it can carry `limb_profile` and `axis_profile`. No extra code. | none |
| OP12 | `axis_profile` together with `fold_axis` or `av_fold_axis`. | Python order: `fold_axis` gives a constant axis; `av_fold_axis` gives the mean lineation; only with neither does the axis profile apply (supplied or fitted). A supplied `axis_profile` with `fold_axis` or `av_fold_axis` gives a warning "axis_profile of {feature} has no effect" and no error. | S5 |
| OP13 | How does a fold frame hold its 3 coordinates in the model? The fold geometry (`FoldSpec::frame`) reads model features (`Reference::Feature`). A fault frame lives in `ModelSnapshot::chain`. | A fold frame and a folded fold frame take 3 slots of `ModelSnapshot::features`, one for each coordinate. `Model::indices[name]` is the slot of coordinate 0 (so `evaluate_feature(name)` is coordinate 0, as a fault). The new map `Model::frame_slots: HashMap<String, [usize; 3]>` holds the 3 slots. A coordinate 2 with no data follows the fault rule of spec 019 (difference 6): one value row 0 at the middle node. | S5, S6 |
| OP14 | Default `cgw` and `buffer` of fold features. Python sets `kwargs.setdefault("cgw", 0.0)` for a folded feature (`_folded_feature_builder.py:215`) and the default buffer is 0.1 for a fold frame, a folded foliation and a folded fold frame (`_model_feature_factory.py:140, 217, 379`). The foliation default of the engine is 0.2 (`settings.rs:116`). | Folded features: `cgw = settings.cgw.unwrap_or(0.0)` (not the regularisation). All fold kinds: `buffer = settings.buffer.unwrap_or(FOLD_BUFFER)` with `FOLD_BUFFER = 0.1`. SC-001 checks it. | S5 |

## Answers

<!-- The maintainer writes the answers to OP1 to OP14 here. -->

- OP1 to OP14 (managing session, 2026-12-17): the defaults apply. For OP1 and
  OP8 the spec text is corrected: FR-015 and story 6 scenario 2 (angles from
  the data rows as given), FR-021 (only the raw volume of the discrete fold
  rows changes).
- OP14 addition (managing session, 2026-12-17, after T001): Python grows the
  support box of a fold kind twice. The factory gives the builder
  `model.bounding_box.with_buffer(buffer)` (`_model_feature_factory.py:179`, `278`,
  `383`), then the interpolator factory of the builder grows it again with
  `kwargs.get("buffer", 0.2)` (`_geological_feature_builder.py:85`). The named
  `buffer` of `create_and_add_fold_frame` and `create_and_add_folded_foliation` is
  not in `kwargs`; the folded fold frame keeps `buffer` in `kwargs`. Rule: a fold kind
  makes its support from the model box grown by `b1`, with the support buffer `b2`.
  `b1 = settings.buffer.unwrap_or(FOLD_BUFFER)` (0.1). `b2 = 0.2` for a fold frame and
  a folded foliation (also a foliation with a `fold` block); `b2 =
  settings.buffer.unwrap_or(0.2)` for a folded fold frame. The domain growth
  (`DOMAIN_BUFFER` of `check_interpolation_geometry`) uses the original model box.
  A one-line code comment says that this copies the double buffer of Python. SC-001
  checks the support. Example: `an_fold` s0 support origin -340, not -100.
- The `LoopStructural` and `loop_interpolation` copies of `_svariogram.py` and
  `fold_function/` differ (`baseline.md` (c)). The port reference is the
  `LoopStructural` copy (the builder imports it). Neither copy changes.
- Plan gap (managing session, 2026-12-17, after T003): the `loop_interpolation`
  golden files of `fold_sparse` and `refolded_sparse` (`DFI`, `P2Fold`) in
  `packages/loop_interpolation/tests/golden/golden_files/` hold the old fold row
  weights. New task T042 (wave 4, needs T003) makes them again with
  `--update-golden -k "fold_sparse or refolded_sparse"` and the reason of FR-021, and
  checks that the weights change only by the measure factor.
- Tolerance decision (managing session, 2026-12-17, after T020): the 2 `lmdif`
  tests of T016 asserted 1e-10, which scipy `leastsq` also misses (the
  forward-difference Jacobian limits the accuracy to about 3e-8). New tolerances:
  MINPACK problem 1 `|x + 1| <= 1e-7` and the final norm within 1e-7 relative; the
  Fourier fit `nfev == 41` and `info == 1` exactly, `x` within
  `|x_i - x_scipy_i| <= 1e-6 * max_j |x_scipy_j|` (norm-relative, as the `ftol` stop;
  the small `c0` differs by 9e-8 absolute, 2.55e-6 relative). FR-008
  does not change (wavelength guess 1e-9, angle 0.1 degree).
- Tolerance decision (managing session, 2026-12-17, T033 triage):
  `gold_faulted_limb_angles_are_the_reference` uses 1e-4 degrees (was 1e-8). The
  frame is solved by Rust, not loaded; the measured max difference is 2.17e-5
  degrees (median 3.1e-7), solve noise of the frame. FR-008 allows 0.1 degree.
  `gold_faulted_values_are_the_reference` keeps its tolerance until one bounded
  investigation compares the fold rows near the fault (which points, restore across
  the fault, row weights). The Python fault moves the fold result by about 4%, the
  Rust fault by 0.05%.
  Finding (2026-12-17): no fault bug. The fixture had `limb_wl: 1.0` with
  `limb_calculate_wavelength: false` on a coordinate of about ±4500, so the Fourier
  fit aliases: Python (c1 -1.1397, c2 0.2946, w 1.000095) and Rust (c1 0.2792,
  c2 -1.1436, w 0.999905) fit the data equally well but differ off the data. With
  Python's profile given to Rust as a supplied `limb_profile`, the values agree to
  median 0.095, max 2.97 (distance median 2.0, max 156). Decision (managing
  session): option C, regenerate the `faulted_fold` fixture and its Python reference
  with a well-posed limb wavelength (`limb_calculate_wavelength: true` preferred),
  with a Golden-reference-reason; keep the tolerances (distance 10, angles 1e-4).
  Done: the S-variogram guess is too slow on this data in Python (about 4e9 lag
  steps), so the fixture uses a fixed `limb_wl: 4500.0` (half the coordinate range).
  The Python fit: c0 -0.07854, c1 0.24699, c2 0.11158, w 4055.25.
- Decision (managing session, T033 triage): `gold_resolve_ex_fold_3_p2_fold` uses
  the supplied-profile recipe. The case has `limb_wl: 1` on a frame coordinate of
  about ±6850, so the limb fit aliases (Python c1 -1.0818, c2 -1.3858, w 1.000062;
  Rust c1 0.9381, c2 1.4866, w 0.999938; equal at the data to 0.005 degrees). The P2
  fold matrices agree; with Python's profile Rust s0 equals Python s0 to max 0.0039.
  The shared golden in `tests/model_golden` does not change. verification.md lists
  the aliasing of an ill-posed fixed limb wavelength as a limit.
- Fix (T033 triage): `evaluate_gradients` uses the Python `element_scale_parameter`
  (the smallest box step, side / nsteps, divided by 10) as the start tetra size of
  the fault gradient. The largest box side gave NaN gradients far from a fault.
- Plan gap (T033 triage): the fold frame coordinates keep the gradient rows as
  gradient rows when the coordinate has a normal row or 2 different values, as
  Python `add_data_to_interpolator`; else they become normal rows (ex_fold_2 `s2`).
- Test errors found in T033 triage (the code is right): coordinate 2 with no data
  is the zero field (spec 019 difference 6); the `correct` alignment warning is in
  the `UpdateReport`, not in `FoldInstructions`; the SC-012 event recipe needs unit
  rows for group `s0`.
- Difference from Python (T033 triage): when the S-variogram step guess gives more
  than 100000 lags (data points almost equal, for example 1e-6 apart on a range of
  800), Rust skips the variogram and uses the 2x range rule. Python makes all the
  lags (about 4.5e8) and does not end in a useful time.
- Decision (managing session, T036): the members of a fold frame may have
  different supports when they load (`ex_fold_2`: `s1__0` a TetMesh, `s1__1` and
  `s1__2` grids). Fault frames keep the rule of one support kind. A folded fold frame
  saved with no fold state stays stale on load (no values with no fold applied).

## Summary

Stage S1 records the baseline and the Python facts that the port copies. Stage S2 puts
the spec 029 measure weight on the fold orientation, axis and normalisation rows in
Python and Rust (FR-021), checks the row weights against Python on a split grid
(SC-013), regenerates the fold references and writes the `ROADMAP.md` decision
(FR-023). Stage S3 adds the optional recipe keys: supplied profiles (FR-007) and the
defaults of a history fold event, and the resolve of positional folds and of the
`fold` block into the resolved recipe (FR-018, FR-019, FR-022). Stage S4 adds the
pure fit module: rotation angles, mean intersection lineation, S-variogram, MINPACK
`lmdif` and the two profile fits (FR-005, FR-006, FR-008). Stage S5 makes the fold
instructions: fold frames on FDI, PLI and P2, folded foliations and folded fold
frames on DFI and P2Fold, the fold weights, `lu`, and the new blocked rule (FR-001 to
FR-004, FR-012 to FR-015, FR-017). Stage S6 builds folds in `update`, keeps the fold
reports, and adds the queries (FR-009, FR-010, FR-011). Stage S7 saves and loads the
fold state (FR-016). Stage S8 makes the Python references and the golden tests
(SC-001 to SC-005, SC-009, SC-011, SC-012). Stage S9 writes `verification.md` and the
`ROADMAP.md` step line.

New numerical code: the rotation angles, the S-variogram, the wavelength guess, the
MINPACK Levenberg-Marquardt fit and the profile updates. The fold constraints, the
fold geometry (`deformed_orientation`, `fold_norm_target`), the mesh methods and the
solvers exist (spec 011).

## Facts confirmed in the code

Rust paths without a prefix are under `packages/loop_model_core/src/`. Python model
paths are under `LoopStructural/modelling/`. Python interpolation paths are under
`packages/loop_interpolation/src/loop_interpolation/`.

Engine today:

- `model/fold.rs`: `RotationProfile { Fourier { c0, c1, c2, w }, Trigonometric {
  origin, wavelength, min, max } }` with `angle(s)`; `FoldAxis { Constant, Rotation }`;
  `FoldSpec { frame: [Reference; 2], scale: [f64; 2], axis, limb, invert_norm }`;
  `deformed_orientation`; `FoldEvaluator`; `fold_norm_target` (median dot < -0.2 gives
  the warning; `Correct` inverts the target).
- `model/build.rs:202-221`: `FoldWeights { orientation, axis, normalisation:
  Option<f64>, norm: f64, regularisation: Option<[f64; 3]>, alignment, sample_rule }`,
  `FoldJob { geometry: FoldSpec, weights }`, `MeshJob::fold: Option<FoldJob>`,
  `Job::data_restored`. `dependencies` (line 516) waits for the frame features of a
  fold job. `build_mesh_job` (line 724) calls `fold_constraints` and maps the dropped
  counts to "fold orientation and axis", "fold normalisation", "fold regularisation".
  `solve_mesh` sets `sample_rule` for a P2 fold job.
- `model/constraints.rs:296` `fold_constraints`: `GradientOrthogonal` for orientation
  and axis, `GradientNorm` with `DipIsogon { target }` for the normalisation,
  `DirectionalRegularisation` (P1 only) for the 3 regularisation weights. A weight
  that is `None` or `<= 0` gives no constraint.
- Nothing makes a `FoldJob` from a recipe. `instructions/settings.rs:42` `mesh_order`
  gives an error for `DFI` and `P2Fold`. `check_shared` (line 79) rejects each solver
  except `cg` and `native`.
- `instructions/mod.rs:132` `blocked_features`: each kind except foliation and fault
  is blocked (`_ => true`); a foliation with `fold` or `frame` is blocked; the
  propagation loop looks only at foliations and faults.
- `api.rs:187` `unsupported_events`: with `placeholders`, a fold placeholder is
  unsupported; `save_with_fields` (line 612) then refuses the save.
  `api.rs:216` `foliations` lists only `EventKind::Foliation`. `build_native`
  (line 1318) builds faults and foliations in `self.order`.
- `recipe.rs`: `FoldBlock { fold_frame, settings: Option<FoldSettings> }`;
  `FoldSettings` (line 551), `FoldedFoliationSettings` (line 787) and
  `FoldedFoldFrameSettings` (line 657) have the fold keys; `FoldWeights` (line 605);
  `FrameSettings` (line 930) has no `cgw`; `ProfileType { FourierSeries, Trigonometric }`;
  `InterpolatorType::{DFI, P2Fold}`. All have `deny_unknown_fields`.
- `history/mod.rs:227` `FoldPlaceholder { name, frame: Option<String> }`
  (`deny_unknown_fields`). `history/resolve.rs:1160` `derive_relations` gives the
  positional fault lists (`*i > last` with `last` the last event of the group span);
  `resolve_history_keeping` (line 1310) writes them with `set_relations`.
- `impact.rs:35` `propagate`: `Relationship::Folds` gives the target `NewSolve` for
  any effect on the frame. `history_effects` compares resolved features.
- `edit.rs:585` `SettingsBlock::Fold` edits the `fold` block of a foliation;
  `set_key` is a generic key edit, so new keys are editable with no new code.
  `HistoryEdit::Replace` replaces a fold event.
- `fields_file.rs:287` writes `"folds": {}`. The Python fields file holds the fold state
  there (`_recipe_io.py:182-270`): `{fold_axis, invert_norm, fold_axis_rotation,
  fold_limb_rotation}`, each profile `{type (class name), rotation_angle,
  fold_frame_coordinate, params, evaluation_points}`, keyed by the builder name
  (`s0`, or `s1__0` for a folded fold frame).
- `instructions/frame.rs`: `FrameOrthogonality`, `frame_pairs`, `element_samples`,
  `mesh_frame(grid, order, frame, has_data, settings, reference)` (spec 021) take any
  `Reference`. `instructions/fault.rs:609` `coordinate_rows` and `:624`
  `cell_centres` are private to `fault.rs`.
- `loop_interpolation_core/src/mesh_method/support.rs:126` `gradient_rows`: weight
  `weight * factor`, no volume factor (commit `6a412ca9`).
  `regularise.rs:46, 72`: the jump rows have `v.area_factor(k)`.
- `loop_interpolation_core/tests/mesh_measure_weights.rs:370`
  `p1_gradient_orthogonal_rows_have_no_volume_factor` checks the 029 state.

Python (the behaviour to copy):

- `features/builders/_folded_feature_builder.py`: `set_fold_axis` (line 118): given
  `fold_axis`; then `av_fold_axis` by presence (OP3); else, if frame coordinate 1 is not
  valid, `InterpolatorError`; else the axis rotation profile, fitted with
  `axis_wl` and `axis_calculate_wavelength` (default `True`). `set_fold_limb_rotation`
  (line 148): the limb angles with `fold.get_fold_axis_orientation`, then the fit with
  `limb_wl` and `limb_calculate_wavelength` (default `True`). `_normalisation_constrained`:
  `fold_weights.fold_normalisation == 0` turns the normal data into gradient data.
  `build` sets `cgw = 0.0` by default.
- `features/fold/_foldframe.py`: `calculate_fold_axis_rotation` (projections on the
  plane of coordinate 0, `far = arccos - 90`, wrapped to [-90, 90]; coordinate =
  frame coordinate 1); `calculate_fold_limb_rotation` (projections on the plane normal
  to the axis, `flr = arcsin`; coordinate = frame coordinate 0; no points gives `[0], [0]`
  and a log error); `calculate_intersection_lineation` (coordinate 0 with
  `faults_enabled = False`; no points raises `ValueError`).
- `features/fold/_svariogram.py`: `SVariogram` (NaN pairs removed; `initialise_lags`
  with the step `4 * nanmean(nanmin(dist))`; the `nsteps > 200` branch sets `step` and
  the unused name `nstep`; `calc_semivariogram` with `tol = lags[1] - lags[0]`;
  `find_wavelengths` with the thresholds `py > 10`, `0.7`, `0.90`, `2 * wl1`, and the
  returns `[2 * range, 0]`, `[wl2]` (not doubled) or `[2 * wl1, 2 * wl2]`);
  `find_peaks_and_troughs` (NumPy `sign`, NaN compares as not equal).
- `features/fold/fold_function/_base_fold_rotation_angle.py` `fit`: guess outside the
  `try` (an error there is a build error); `curve_fit` of `tan(deg2rad(angle))` on the
  finite points; on `RuntimeError`, `ValueError` or `TypeError` keep the guess;
  `update_params` in a second `try` (a failure returns `False` after a partial update).
  Fourier: start `[c0, c1, c2, w] = [0, 0, 0, guess]`; `w <= 0` raises in the setter.
  Trigonometric: OP6.
- `loop_interpolation/_discrete_fold_interpolator.py:115-205` (raw volume, OP9) and
  `_p2_fold_interpolator.py:116-160` (`w * sqrt(q)`, no volume). Default fold weights:
  DFI `orientation 10, axis 10, regularisation (0.1, 0.01, 0.01), normalisation 1,
  norm -1, alignment warn`; P2Fold the same with no regularisation and
  `sample_rule = "gauss4"`.
- `core/_model_feature_factory.py:131-410`: fold frame and folded fold frame are
  `StructuralFrameBuilder`s (coordinate 0 of a folded fold frame is a
  `FoldedFeatureBuilder`); buffer default 0.1 (OP14); method rules of OP2.
- `features/builders/_structural_frame_builder.py:211-285`: `step` default 10,
  `w1 = w2 = w3 = 1`, `regularisation` default `[1, 1, 1]`, coordinate 2 with no data
  is a cross product feature.
- `core/_native_build.py:337-357` `_fold_dict`: `scale = min(model step vector) / 10`
  for each of the 2 frame coordinates.

## Technical context

- Rust 2021, crates `loop_model_core` (most of the work), `loop_interpolation_core`
  (one row weight), `loop_model_core_py` (`cargo check` only). Python 3.9 lint target,
  NumPy, for the 2 fold interpolators and the fixture scripts.
- No new dependency. The recipe stays version 3 (FR-022). The fields file format is
  the Python format; this spec fills its `folds` key.
- Run the commands of `.dev-tools/project.json` in the package folder, one cargo
  command at a time. A long Python run on the build machine can slow the tests.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. Python fold tests change (D2); new fixtures; regenerated fold references with a reason (FR-021). |
| Format: `black .` | Met for the changed Python files and the new script. |
| Lint: `ruff check LoopStructural packages` | Met. Changed Python functions keep numpy docstrings and type hints. |
| Merge gate | Met: `pytest` and `ruff` before merge; cargo commands of each changed crate. |
| Numpy docstrings, type hints, py39 | Met in `make_fold_fixtures.py` and the changed methods. |
| `ROADMAP.md` is the source of truth | New decision "Measure weight of the fold rows (spec 025)" (S2, FR-023); step 8 line updated (S9). |
| Independent, reversible stages | Met: S2 stands alone (revert its commits and references). S3 to S8 add code paths that a revert removes. |
| `GeologicalModel` API boundary | Met: no API change. Python fold results on a mesh change (FR-021): minor change, no major-version note (FR-023). |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | Scopes `loop_interpolation` (the FR-021 commit is `feat(loop_interpolation)`), `loop_interpolation_core`, `loop_model_core`. |
| Amendments by pull request | No amendment. |

## Design decisions

### Stage order

S1 first. S2 can run in parallel with S3 and S4 (other files). S5 needs S3 and S4.
S6 needs S5. S7 needs S6. S8 needs S2 (references) and S6 (S7 for SC-010). S9 last.

### D1. Baseline (S1)

`specs/025-native-fold/baseline.md` records, with no code change:

1. The present Rust test result of `loop_model_core` and `loop_interpolation_core`
   (count of passed, failed, ignored).
2. The present fold golden results of `tests/model_golden` for the 4 fold cases.
3. Facts that the port copies, each checked by reading or by a short Python run on the
   golden recipes, with the result: (a) OP1: the angle points are `builder.data`, not
   restored (print the first rows of both for `faulted_fold`); (b) OP14: `cgw` and the
   buffer of each fold job of the 4 cases; (c) the `LoopStructural` and the
   `loop_interpolation` copies of `_svariogram.py` and `fold_function/` are equal, or
   the list of differences (the builder imports the `LoopStructural` copy); (d) the
   data table conversion of a folded feature (`data_tables` gradient to normal) agrees
   with the Python interpolator tables of `an_fold` (row counts of each family).

If a fact differs from this plan, the build stops and reports it.

### D2. Measure weight of the fold rows (FR-021, FR-023; S2; OP8, OP9)

Python `_discrete_fold_interpolator.py` `add_fold_constraints`:

- Remove the `vol` computation and `A *= vol[:, None]` (3 times) and `B *= vol`.
- After the `weight` array is made (and masked): `factor =
  element_volume_factors(self.support)` (import from `._measure`). Each of the 3
  families uses `w=weight * factor * fold_x`. `B *= fold_normalisation` stays.
- The regularisation call does not change (OP8).

Python `_p2_fold_interpolator.py` `add_fold_constraints`: after `sq` is made (and
masked), `sq = sq * element_volume_factors(support, tet_idx)`. The comment "no volume
factor: row normalisation would cancel it" becomes "the measure factor of spec 025 is
on the weight; row normalisation does not cancel it".

Rust `loop_interpolation_core/src/mesh_method/support.rs`:

- `gradient_rows` row weight: `weight * factor * v.volume_factor(e)`, for both
  `GradientOrthogonal` and `GradientNorm`, both orders. Remove the comment "Fold rows
  carry no measure factor ... spec 025 decides". Doc: "Each row has the volume factor of
  its element (spec 025 FR-021)."
- No other Rust change: `fold_constraints` makes these constraints only for folds.

Tests (S2):

- `loop_interpolation_core/fixtures/make_mesh_fixtures.py`: new function
  `build_fold_row_weights(name)` writes `fixtures/mesh/row_weights_fold_split_p1.json`
  and `row_weights_fold_split_p2.json`. The support is the split grid of
  `fold_an_fold_p1` / `_p2` (`_support`), the fold is `_AnalyticFold`, the data are
  `_fold_observations()`. For P1: a `DiscreteFoldInterpolator` with fold weights
  `fold_orientation 2.5, fold_axis_w 1.5, fold_normalisation 0.5, fold_norm -1,
  fold_regularisation (0.1, 0.02, 0.03)`, set up and not solved. For P2:
  `P2FoldInterpolator` with the same weights (no regularisation), once for
  `sample_rule` `centroid` and once for `gauss4`. The file has, for each constraint
  block, the `w` array and the element of each row, as the 029 row-weight files.
  It also has a P1 frame: a `StructuralFrameBuilder` on the same support with one
  value row on coordinates 0 and 1, and the `w` of the orthogonal block of coordinate 1
  (OP8 check of the frame rows).
- `make_mesh_fixtures.py` regenerates `fold_an_fold_p1.json` and `fold_an_fold_p2.json`
  (they change with FR-021).
- `loop_interpolation_core/tests/mesh_measure_weights.rs`: remove
  `p1_gradient_orthogonal_rows_have_no_volume_factor`. Add
  `fold_rows_have_the_measure_weight_p1` and `fold_rows_have_the_measure_weight_p2`
  (SC-013): the same mesh and the same fold fields (an evaluator of the analytic fold
  of `mesh_fold.rs`) in a `MeshMethod`, `row_weights()` of the blocks
  `gradient_orthogonal` (orientation, then axis), `gradient_norm` and
  `directional regularisation` against the fixture blocks `fold orientation`,
  `fold axis`, `fold normalisation`, `fold regularisation 1..3`, within `1e-12`
  relative, row by row in element order. Add `fold_frame_orthogonal_rows_have_the_measure_weight`
  (the frame block of the fixture against an `Observation::Tangent {
  element_weighted: true }`).
- Python: `packages/loop_interpolation/tests/test_discrete_fold_interpolator.py`
  (class at line 276): the test now checks `w == weight * fold_x *
  element_volume_factors(support)` and that `A` rows are unit length.
  `test_p2_fold_interpolator.py` lines 47, 50-78, 94, 158, 172: the expected `w`
  gets `* element_volume_factors(support, tet_idx)`; `test_rows_have_no_volume_scaling`
  becomes `test_rows_have_the_measure_weight`.

References (FR-021, S2): run `tests/model_golden/regenerate.py` for `an_fold`,
`ex_fold_1_folded_foliation`, `ex_fold_2_refolded_folds`, `ex_fold_3_p2_fold` with the
reason "spec 025 FR-021: fold rows have the measure weight" (`reference_reason.py`).
`verification.md` lists for each case the old and the new largest difference. A case
that does not change is listed as "insensitive" with the measured difference
(`ex_fold_1_folded_foliation` was insensitive to spec 029).

`ROADMAP.md` (FR-023): new section after "Measure weight of PLI and P2 mesh terms
(spec 029)":

```
### Measure weight of the fold rows (spec 025)
Decision date: <build date> (spec 025).

- The fold orientation, fold axis and fold normalisation rows of DFI and P2Fold
  have the weight `w * element volume / reference volume`, in Python and Rust.
- Python DFI no longer multiplies these rows by the raw element volume. Row
  normalisation cancelled that factor, so the weight now carries it.
- The fold regularisation rows and the fold frame orthogonal rows have had the
  factor since spec 029.
- This is a minor change. It needs no major-version note. The fold references
  are regenerated.
```

The commit of the Python change is `feat(loop_interpolation): ...` with the body
"Fold rows on a mesh change: orientation, axis and normalisation rows have the weight
w * measure / reference measure" (the release note, as spec 029 OP9).

### D3. Recipe keys and positional folds (FR-007, FR-018, FR-019, FR-022; S3; OP10, OP11)

`recipe.rs`:

```rust
/// A rotation profile that the recipe gives (FR-007). The engine does not fit it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SuppliedProfile {
    /// `c0 + c1 cos(2 pi s / w) + c2 sin(2 pi s / w)` is the tangent of the angle.
    #[serde(rename = "FOURIER_SERIES")]
    FourierSeries(FourierParams),
    /// The trigonometric profile of Laurent 2016. The angles are in radians.
    #[serde(rename = "TRIGONOMETRIC")]
    Trigonometric(TrigonometricParams),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FourierParams { pub c0: f64, pub c1: f64, pub c2: f64, pub w: f64 }

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrigonometricParams {
    pub origin: f64,
    pub wavelength: f64,
    pub inflectionpointangle_min: f64,
    pub inflectionpointangle_max: f64,
}
```

The key names and the parameter names are those of the Python `profile.params` and of
`_native_build._profile` (`{"type": ..., **params}`).

`FoldSettings`, `FoldedFoliationSettings` and `FoldedFoldFrameSettings` get 2 keys, in
alphabetical place, with `#[serde(skip_serializing_if = "Option::is_none")]`:

```rust
/// The `axis_profile` key: a supplied fold axis rotation profile (FR-007).
pub axis_profile: Option<SuppliedProfile>,
/// The `limb_profile` key: a supplied fold limb rotation profile (FR-007).
pub limb_profile: Option<SuppliedProfile>,
```

Each struct literal of these 3 types in the crate, its tests and the converter
(`examples/convert_recipe/convert.rs`) gets `axis_profile: None, limb_profile: None`.
The load check of a supplied profile (in `Definition::load`, after the resolve):
each value is finite, a Fourier `w > 0`, a trigonometric `wavelength != 0`;
else `ModelError::Recipe { path: "<feature>.settings.limb_profile", reason }`.

`history/mod.rs` `FoldPlaceholder` gets one key (OP11):

```rust
/// The default fold settings of the features that the event folds (FR-018, FR-022).
#[serde(skip_serializing_if = "Option::is_none")]
pub settings: Option<FoldSettings>,
```

The doc of `HistoryEvent::Fold` becomes "A fold. The engine builds no fold for it. It
folds the foliation of each older group (FR-018)."

`history/resolve.rs`: new function, called in `resolve_history_keeping` after the
`set_relations` loop and before `recipe.build_order()`:

```rust
/// Fold the function of each group that is older than a fold event (FR-018).
///
/// `history` is the event list, `groups` and `spans` as in `derive_relations`. A fold
/// event with a frame folds the function of each group whose span ends before the
/// event. The feature keys win over the defaults of the event.
fn apply_fold_events(
    history: &[HistoryEvent],
    groups: &[HistoryGroup],
    spans: &[(usize, usize)],
    features: &mut [Feature],
) -> Result<(), ModelError>
```

Rules, in order, for each group `g` (span end `last`):

1. `events`: the fold events at index `i > last` that have `frame: Some(_)` (OP10).
2. The function feature `f` of `g` (by name). If `f` has its own fold frame (a
   `FoldedFoliation`, or a `Foliation` with a `fold` block), its frame key wins. Else,
   if `events.len() >= 2`, error `ModelError::Recipe { path: "model.history[<i>]",
   reason: "the group {g} is older than the fold events {a} and {b}; give its feature
   an explicit fold_frame key" }` with the first 2 events. Refolding by position is
   out of scope.
3. With one event `e` (or the first event when `f` has its own frame and there are
   more): if `f` is a `Foliation` with no `fold` block and no `frame` block, set
   `f.fold = Some(FoldBlock { fold_frame: e.frame, settings: e.settings.clone() })`.
   A `Foliation` with a `frame` block is not changed (it stays blocked, FR-019).
4. Merge the defaults of `e` into the own fold settings of `f`: each key of
   `e.settings` that `f` does not set is copied (`merge_fold_settings`). For a
   `FoldedFoliation` the target is its `FoldedFoliationSettings`; for a `Foliation`
   with a `fold` block it is `fold.settings`.
5. The frame named by a fold event must be a declared `fold_frame` or
   `folded_fold_frame`; else `ModelError::Recipe { path: "model.history[<i>].frame",
   reason: "the fold frame {name} is not a declared fold frame" }`.

Faults and fold frames are never folded by position (FR-018): only group functions.

```rust
/// Copy each key of `defaults` that `own` does not set (FR-018).
fn merge_fold_settings(own: &mut FoldSettings, defaults: &FoldSettings)
/// The same for the settings of a declared folded foliation.
fn merge_into_folded(own: &mut FoldedFoliationSettings, defaults: &FoldSettings)
```

The resolved recipe is never saved, so the merged keys stay out of the file. A
`HistoryEdit::Replace` of a fold event changes the resolved features; `history_effects`
then gives them `NewSolve` (FR-010).

### D4. The fit module (FR-005, FR-006, FR-008, FR-009; S4; OP6, OP7)

New module `src/fold_fit/` (`pub(crate) mod fold_fit;` in `lib.rs`, feature `recipe`
not needed). It reads only `ModelSnapshot`, `FoldSpec` and numbers.

`fold_fit/mod.rs`:

```rust
/// The data of a folded feature for the angles: world points and vectors, the gradient
/// rows first, then the normal rows (OP1: raw, not restored).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoldData {
    pub points: Vec<[f64; 3]>,
    pub vectors: Vec<[f64; 3]>,
}

/// Return the rows of the prepared data with a finite `gx gy gz`, then those with a
/// finite `nx ny nz` (the order of `get_gradient_constraints` and `get_norm_constraints`).
pub(crate) fn fold_data(data: &PreparedData) -> FoldData;

/// Port of `calculate_intersection_lineation`. Coordinate 0 is read with no fault (its
/// field only, `faults_enabled = False`). An empty `data` is an error.
pub(crate) fn intersection_lineations(
    view: &ModelSnapshot, frame0: usize, data: &FoldData,
) -> Result<Vec<[f64; 3]>, String>;

/// The mean of the rows, as `np.mean(axis=0)` (NaN gives NaN).
pub(crate) fn mean_lineation(lineations: &[[f64; 3]]) -> [f64; 3];

/// Port of `calculate_fold_axis_rotation`: (angles in degrees, frame coordinate 1).
pub(crate) fn axis_rotation_angles(
    view: &ModelSnapshot, frame: [usize; 2], scale: [f64; 2], data: &FoldData, threads: usize,
) -> (Vec<f64>, Vec<f64>);

/// Port of `calculate_fold_limb_rotation` with an axis: (angles in degrees, frame
/// coordinate 0). `fold.limb` is not read. No data gives `([0.0], [0.0])`.
pub(crate) fn limb_rotation_angles(
    view: &ModelSnapshot, fold: &FoldSpec, data: &FoldData, threads: usize,
) -> (Vec<f64>, Vec<f64>);
```

The frame values and gradients use `ModelSnapshot::feature_values` and
`feature_gradients(i, p, scale, threads)` (with the frame faults, as Python). The axis
of the limb angles is `deformed_orientation(view, fold, points, threads).1` (the
constant axis is not made unit length, as `np.tile`). Each vector is divided by its
length in the Python order. `arccos` input is clipped to [-1, 1]; `arcsin` is not.

`fold_fit/svariogram.rs`:

```rust
/// The experimental semivariogram of a rotation profile and its wavelength guesses.
#[derive(Debug, Clone, PartialEq)]
pub struct Semivariogram {
    pub lags: Vec<f64>,
    pub variogram: Vec<f64>,
    pub npairs: Vec<f64>,
    /// The result of `find_wavelengths`; the guess is the first value.
    pub wavelengths: Vec<f64>,
}

/// Port of `find_peaks_and_troughs` (NumPy `sign`: 0 for 0; NaN is not equal to anything).
pub(crate) fn peaks_and_troughs(x: &[f64], y: &[f64]) -> (Vec<f64>, Vec<f64>);

/// Port of `SVariogram(coordinate, angle).find_wavelengths()` with no step, no nsteps
/// and no lags. An error is a case where Python raises (fewer than 2 lags, a step that
/// is not finite).
pub(crate) fn semivariogram(coordinate: &[f64], angle: &[f64]) -> Result<Semivariogram, String>;
```

Port rules: `np.arange(start, stop, step)` has `ceil((stop - start) / step)` values
`start + k * step`; `nanmin` and `nanmean` skip NaN; the pair test is
`dist > lag - tol / 2 && dist < lag + tol / 2` over all ordered pairs `(i, j)`, `i == j`
included; the order of the sums is the NumPy order for the means (use the
`pairwise_sum` of `instructions/fault.rs`, moved to `fold_fit/mod.rs` as
`pub(crate)` if both need it). The 200-lag branch keeps the Python quirk (the step
changes, the lag count does not).

`fold_fit/lm.rs` (OP7):

```rust
/// The result of a MINPACK `lmdif` run.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LmResult {
    pub x: Vec<f64>,
    /// The MINPACK `info` value. 1 to 4 is a success.
    pub info: i32,
    pub nfev: usize,
}

/// Minimise the sum of squares of `f(x)` (m residuals) from `x0` with the defaults of
/// `scipy.optimize.leastsq`. `m < x0.len()` gives `info = 0` and no call.
pub(crate) fn lmdif(f: &dyn Fn(&[f64], &mut [f64]), m: usize, x0: &[f64]) -> LmResult;
```

The port follows MINPACK (`lmdif.f`, `lmpar.f`, `qrfac.f`, `qrsolv.f`, `enorm.f`,
`fdjac2.f`) line by line, including the `enorm` constants, the forward-difference step
`sqrt(max(epsfcn, epsmch)) * |x_j|` (`h = eps` when `x_j == 0`) and column pivoting.

`fold_fit/profile.rs`:

```rust
/// How a profile was made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProfileSource { Supplied, Fitted { converged: bool } }

/// The result of the fit of one rotation profile.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileFit {
    pub profile: RotationProfile,
    pub converged: bool,
    pub svariogram: Option<Semivariogram>,
    /// The first guess of the wavelength (from the S-variogram or the recipe).
    pub wavelength_guess: f64,
}

/// Port of `BaseFoldRotationAngleProfile.fit` for a new profile of `kind`.
///
/// `Err` is a Python build error (the guess fails). `converged == false` is a caught
/// failure (the guess, or a partial update, is kept).
pub(crate) fn fit_profile(
    kind: ProfileType, coordinate: &[f64], angle: &[f64],
    wavelength: Option<f64>, calculate_wavelength: bool,
) -> Result<ProfileFit, String>;
```

Steps of `fit_profile`:

1. Guess (Python `initial_guess`, outside the `try`): Fourier starts at
   `[0, 0, 0, 1]`; trigonometric at origin 0, wavelength 0. If `calculate_wavelength`,
   `semivariogram(coordinate, angle)?` gives `wavelengths[0]` as the wavelength; then a
   given `wavelength` replaces it. A Fourier wavelength `<= 0` (or not finite) is
   `Err("the wavelength guess is {w}; give the wavelength")` (the Python setter raises).
   Fourier guess `[0, 0, 0, w]`. Trigonometric guess `[mean(coordinate), w,
   max(arctan(deg2rad(angle)))]` (3 values, OP6).
2. Finite points: the indices where coordinate and angle are both finite.
3. Fourier: `lmdif` of `tan(deg2rad(angle)) - f(s; p)` on the finite points. Success:
   `info` 1 to 4. Trigonometric: the fit always fails (`TypeError` in Python).
4. Update (Python `update_params`): set the parameters in order. Fourier: `c0, c1, c2`,
   then `w`; a `w <= 0` stops the update there (`converged = false`). Trigonometric:
   `origin`, `wavelength`, `min` from the 3 guess values, then stop (OP6); `max` stays 0.
   A trigonometric `min` outside `[-pi/2, pi/2]` also stops (the Python setter check).
5. `converged` is true only if steps 3 and 4 both succeed.

Unit tests (in each file): the S-variogram against values from a Python run that the
S4 task makes and pastes as constants (a sine profile of 50 points, a profile with NaN,
a profile with no peak, a profile with more than 200 lags); `lmdif` on the MINPACK test
problems "linear function full rank" and "Rosenbrock" with the published results;
`fit_profile` on a sine profile (converged), 3 points (`m < n`, not converged, guess
kept), a wavelength guess of 0 (`Err`), a trigonometric profile (OP6 result).

### D5. Fold instructions (FR-001 to FR-004, FR-012 to FR-015, FR-017; S5; OP2 to OP5, OP12 to OP14)

New file `src/instructions/fold.rs` (`mod fold;` in `instructions/mod.rs`,
`pub use fold::FoldInstructions;`, `pub(crate) use fold::{frame_instructions,
folded_instructions};`).

```rust
/// The default buffer of a fold frame, a folded foliation and a folded fold frame (OP14).
pub(crate) const FOLD_BUFFER: f64 = 0.1;

/// The instructions of a fold frame or a folded feature. They solve nothing.
#[derive(Debug, Clone)]
pub struct FoldInstructions {
    /// 3 jobs for a frame (coordinates 0, 1, 2), 1 job for a folded foliation.
    pub jobs: Vec<Job>,
    /// The fold of a folded feature. `None` for a fold frame.
    pub fold: Option<FoldReport>,
    /// The warnings (method change, fit failure, settings with no effect).
    pub warnings: Vec<String>,
}

/// Return the order of the mesh of a folded feature and the warning of a method change
/// (OP2). `FDI_CN` and `P1_CN` give `Instructions`.
pub(crate) fn fold_mesh_order(
    feature: &str, method: Option<InterpolatorType>,
) -> Result<(Order, Option<String>), ModelError>;

/// The instructions of a fold frame: 3 jobs with targets `Target::Feature(slots[c])`.
pub(crate) fn frame_instructions(
    def: &Definition, frame: &str, slots: [usize; 3],
    faults: Option<(&FaultChain, &[usize])>,
) -> Result<(FoldInstructions, usize), ModelError>;

/// The instructions of a folded foliation (1 slot), of a foliation with a `fold` block
/// (1 slot), or of a folded fold frame (3 slots). `view` holds the solved fold frame;
/// `frame_slots` are its 3 slots in `view`.
pub(crate) fn folded_instructions(
    def: &Definition, feature: &str, slots: &[usize], view: &ModelSnapshot,
    frame_slots: [usize; 3], faults: Option<(&FaultChain, &[usize])>, threads: usize,
) -> Result<(FoldInstructions, usize), ModelError>;
```

The `usize` of each result is the count of excluded data rows. `FoldReport` is in
D6.

Settings view. A private function reads the keys of each kind into one form:

```rust
/// The settings of a fold feature in one form.
struct FoldKeys<'a> {
    method: Option<InterpolatorType>,
    shared: SharedSettings<'a>,  // `allow_lu: true`
    regularisation: Vec<f64>,
    fold: FoldSettings,          // the fold keys (for a frame: all None)
    frame: Option<FrameOrthogonality>,  // w1, w2, w3, step, sample rule (frames only)
}
fn fold_keys<'a>(feature: &'a Feature) -> Option<FoldKeys<'a>>
```

`FoldedFoliation` reads `FoldedFoliationSettings`; a `Foliation` with a `fold` block
reads `ScalarSettings` and `fold.settings`; `FoldFrame` reads `FrameSettings`;
`FoldedFoldFrame` reads `FoldedFoldFrameSettings`. `invert_fold_norm` is `false` for a
folded fold frame (Python makes its `FoldEvent` with no `invert_norm`).

`settings.rs` changes:

- `SharedSettings` gets `pub allow_lu: bool`. Each present caller sets `false`.
  `check_shared` accepts `solver = "lu"` when `allow_lu` (OP4).
- `mesh_order` does not change (a plain foliation with `DFI` or `P2Fold` stays an error).

`frame.rs` gets `cell_centres` and `coordinate_rows` (moved from `fault.rs`, now
`pub(crate)`; `fault.rs` imports them).

`frame_instructions` steps (FR-001, FR-014; port of `build_fold_frame` and
`StructuralFrameBuilder.build`):

1. Entry: a `FoldFrame`. Settings check with `check_shared` (`allow_lu: true`,
   buffer default `FOLD_BUFFER`). `orthogonal_sample_rule` with FDI is an error (as a
   fault). `step` default 10 (`step < 1` error), `w1 = w2 = w3 = 1` default,
   `regularisation` scalar or 3 values (default `[1, 1, 1]`).
2. Support: `support_geometry(bbox, buffer, nelements, faults)` (as a foliation; the
   fold frame grows through its faults).
3. Tables: `data_tables(frame, &coordinate_rows(&data, c), frame_transform)` for each
   coordinate (gradient rows become normal rows, as a foliation). A coordinate 1 or 2
   with no data gets one value row 0 at the middle node (the fault rule, spec 019
   difference 6; OP13).
4. Orthogonal rows: `reference = |c| Reference::Feature(slots[c])`. FDI:
   `frame_pairs` with points `cell_centres(&grid, step)`, scale `min(model step) / 10`
   (as `fault_instructions`). PLI and P2: `mesh_frame(&grid, order, frame, has_data,
   &orthogonality, reference)` (spec 021). The mesh frame rows are built with
   `element_weighted: true` by `build_mesh_job` (spec 029).
5. Jobs: names `"{frame}__{c}"`, targets `Target::Feature(slots[c])`, `feature:
   Some(FeatureShell { order: chain order, regions: vec![] })`, `order` and
   `vector_order` the chain order, `data_restored: false`, `warm_start: false`,
   `inputs.ridge_factor = Some(1e-8)`, solver settings of `solve_settings`. Mesh jobs
   have `MeshJob::fold: None` and `cgw = regularisation[c]`.

`folded_instructions` steps (FR-002 to FR-005, FR-012, FR-015):

1. Entry: `FoldedFoliation`, `Foliation` with `fold` (FR-019), or `FoldedFoldFrame`.
   A `Foliation` with a `frame` block gives `Blocked` (FR-019). Other kinds give
   `UnsupportedEvents`.
2. Method: `fold_mesh_order(feature, keys.method)` (OP2). The warning goes to
   `warnings`. For a folded fold frame this is coordinate 0 only; coordinates 1 and 2
   are FDI jobs made as in `frame_instructions` steps 3 to 5, with their orthogonal
   rows against `Reference::Feature(slots[0])` and `slots[2]`.
3. Fold weights (OP5, OP9): from `keys.fold.fold_weights` only, with the defaults of
   the method (P1: orientation 10, axis 10, regularisation `[0.1, 0.01, 0.01]`,
   normalisation 1, norm -1, alignment `Warn`; P2: no regularisation, sample rule
   `Gauss4`). P2 with `fold_regularisation` gives `Instructions` ("the fold weight
   fold_regularisation is not supported by P2Fold"). P1 with `sample_rule` gives
   `Instructions` (Python has no such parameter). `FoldWeights::norm` is
   `fold_norm * fold_normalisation` for P1 and `fold_norm` for P2. A top-level fold
   weight key gives the OP5 warning.
4. Data: `def.prepared_data(feature)` (coordinate 0 rows for a folded fold frame).
   Tables with `data_tables`. If the normalisation weight is `Some(0.0)`, the normal
   rows move to the gradient table (`normals_to_gradients(&mut Data)`, new private
   function; Python `_normalisation_constrained`). Restore the tables now:
   `restore_data(chain, &frame, &order, &order, &data, threads)`; the job has
   `data_restored: true` (as spec 011). The excluded count is that of `data_tables`.
5. Support and mesh: buffer default `FOLD_BUFFER`; `support_geometry`, then
   `mesh_job(&support, order, frame, weights)` with `MeshWeights { cgw:
   cgw.unwrap_or(0.0) (OP14), cpw, npw, gpw, tpw, steepness: 0.01, quadrature_points:
   None }`. Solver settings and ridge as `make_job`.
6. Frame check: `frame_slots[0]` and `frame_slots[1]` must hold a feature in `view`
   with a finite value at one data point or more; else `Instructions` with the text
   "the fold frame {frame} coordinate {c} has no valid value at the data points"
   (edge case).
7. `FoldSpec { frame: [Reference::Feature(frame_slots[0]), Reference::Feature(frame_slots[1])],
   scale: [s, s], axis, limb, invert_norm }` with `s = min(model step) / 10`.
8. Axis (Python order, OP3, OP12): `fold_axis` given: `FoldAxis::Constant(axis)`.
   Else `av_fold_axis.is_some()`: `FoldAxis::Constant(mean_lineation(
   intersection_lineations(view, frame_slots[0], &fold_data)?))`. Else: an
   `axis_profile` gives `FoldAxis::Rotation(profile)` with no fit; else
   `axis_rotation_angles` and `fit_profile(axis_profile_type (default Fourier),
   coordinate, angle, axis_wl, axis_calculate_wavelength.unwrap_or(true))`.
9. Limb: `limb_rotation_angles(view, &spec_with_axis, &fold_data, threads)` (the
   angles are also computed for a supplied profile, for FR-009; no fit, no
   S-variogram). Then a `limb_profile` gives the profile; else `fit_profile(
   limb_profile_type (default Fourier), ..., limb_wl,
   limb_calculate_wavelength.unwrap_or(true))`.
10. A fit `Err` gives `Instructions` with the feature name, the profile ("limb" or
    "axis") and the text (edge case: "give limb_wl"). A fit with `converged == false`
    gives the warning "the fit of the {limb|axis} profile of {feature} failed; the first
    guess is kept" (story 2 scenario 5).
11. Job: `MeshJob::fold: Some(FoldJob { geometry, weights })`, target
    `Target::Feature(slots[0])`, name `feature` (or `"{feature}__0"` for a folded fold
    frame), `warm_start: false`.

A profile type that is not built in cannot reach the engine: the recipe has only the 2
built-in types (`ProfileType`), so serde rejects another value at load with the key
path. This is the edge case "a profile type that is not built in".

`instructions/mod.rs` changes (FR-017, FR-019):

- `blocked_features`: the own rule of `FoldFrame`, `FoldedFoliation`,
  `FoldedFoldFrame`: blocked if `regions` is not empty or a name in `faults` is not a
  fault. A `Foliation` is blocked if it has `regions`, a `frame` block or a bad
  `faults` name; a `fold` block is not a reason. `DomainFault` stays blocked.
- `foliations` in `blocked_features` (the valid cut sources) also has folded
  foliations and foliations with a `fold` block (they are foliations). A fold frame or
  a folded fold frame is not a valid cut source (edge case).
- The propagation loop looks at all kinds except `DomainFault`, and also blocks a
  feature whose fold frame (`faults_and_frame().1`) is blocked.
- `make_job` (foliation instructions) gives `Instructions` ("use fold_instructions")
  for a foliation with a `fold` block.
- Doc comments of `blocked_features` follow these rules.

`api.rs` changes in this stage:

- `foliations(def)` also lists `EventKind::FoldedFoliation` (it is a foliation for
  groups, cuts and saves).
- `unsupported_events`: `FoldFrame`, `FoldedFoliation`, `FoldedFoldFrame` are
  supported when not blocked. A `Fold` placeholder is supported when it has no frame,
  or when its frame is not blocked (FR-017). `Intrusion` stays unsupported with
  `placeholders`.
- New method:

```rust
/// Return the instructions of a fold frame or a folded feature. It solves nothing; a
/// folded feature fits its profiles (no solve). The fold frame must be built.
pub fn fold_instructions(&self, feature: &str) -> Result<FoldInstructions, ModelError>
```

It uses the slots of `frame_slots` (a frame not built gives `Instructions` "fold frame
{name} is not built; call update") and the fault closure as `instructions`.

### D6. Build, reports and queries (FR-009, FR-010, FR-011, FR-012; S6)

`model/fold.rs` new types (public, re-exported from `lib.rs` as the other model types):

```rust
/// How the fold axis was found.
#[derive(Debug, Clone, PartialEq)]
pub enum AxisSource {
    /// The `fold_axis` key.
    Given([f64; 3]),
    /// The mean of the intersection lineations (`av_fold_axis`).
    MeanLineation([f64; 3]),
    /// An axis rotation profile against frame coordinate 1.
    Rotation(ProfileReport),
}

/// One rotation profile and its data.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileReport {
    pub source: ProfileSource,
    pub profile: RotationProfile,
    /// The rotation angles at the data points, in degrees.
    pub angles: Vec<f64>,
    /// The frame coordinate at the data points.
    pub coordinate: Vec<f64>,
    /// None for a supplied profile or a loaded model.
    pub svariogram: Option<Semivariogram>,
}

/// The fold of one folded feature after a build or a load (FR-009).
#[derive(Debug, Clone, PartialEq)]
pub struct FoldReport {
    pub feature: String,
    pub frame: String,
    pub axis: AxisSource,
    pub limb: ProfileReport,
    pub invert_norm: bool,
}
```

`ProfileSource` and `Semivariogram` are re-exported from `fold_fit`.

`api.rs`:

- `Model` and `Committed` get `frame_slots: HashMap<String, [usize; 3]>` and
  `folds: HashMap<String, Arc<FoldReport>>`. `commit` and `undo` copy them as the other
  maps (a failed build undoes the fits too, story 3 scenario 5).
- `build_native` loop: the filter is "fault, or foliation, or fold kind". New arms:
  - Fold frame (and coordinates 1, 2 of a folded fold frame): slots from
    `frame_slots` or 3 new slots at the end of `model.features`; skip if built, not
    stale and no fault of its closure was built (as a foliation). Else
    `frame_instructions`, `self.solve(model, jobs, vec![], report)`, set `indices[name] =
    slots[0]`, `frame_slots[name] = slots`, push the warnings.
  - Folded foliation or foliation with a `fold` block: skip as a foliation, and also
    rebuild when its fold frame is in `report.built`. Else `folded_instructions` with
    `view = &model` (the frame solved in this update), solve the job, store
    `folds[name]`, then `interface_values` as a foliation.
  - Folded fold frame: one `folded_instructions` call gives the 3 jobs; solve them in
    one `solve` call; store `frame_slots`, `indices` and `folds[name]`.
  - Each instruction error is named by `name_feature` (story 3 scenario 5).
- The order of `self.order` (build order of spec 016) puts each fold frame before each
  feature it folds (FR-012, story 4 scenario 2).
- Removed features: a fold frame or folded feature that leaves the recipe loses its
  `frame_slots` and `folds` entries in the same place that `indices` drops it.
- New methods:

```rust
/// Return the fold of a built or loaded folded feature (FR-009).
pub fn fold_report(&self, feature: &str) -> Result<FoldReport, ModelError>
/// Values of one coordinate (0, 1 or 2) of a built fold frame at world points.
pub fn evaluate_fold_frame(
    &self, frame: &str, coordinate: usize, points: &[f64],
) -> Result<Vec<f64>, ModelError>
```

`fold_report` of a name that is not a folded feature gives `UnsupportedEvents`; of a
folded feature not built gives `Instructions` ("call update"). `evaluate_fold_frame`
uses `feature_values` of `frame_slots[frame][coordinate]`.

Impact (FR-010, FR-011): no code change. The fit runs at each build of a folded
feature, so a profile is fitted again exactly when the feature gets `NewSolve`: an
edit of its data, its fold frame (`Relationship::Folds`), its faults
(`Relationship::FaultActs`) or its settings. A settings edit of a folded feature gives
`NewSolve` to that feature only; the frame is the source of `Folds`, so it is not
solved. The fitted parameters stay in `folds` and never go to the recipe. S6 adds the
tests.

### D7. Save and load (FR-016; S7)

`fields_file.rs`:

```rust
/// One rotation profile in the `folds` metadata (the Python `_profile_state`).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedProfile {
    /// `FourierSeriesFoldRotationAngleProfile` or `TrigoFoldRotationAngleProfile`.
    pub kind: String,
    pub rotation_angle: Vec<f64>,
    pub fold_frame_coordinate: Vec<f64>,
    /// The parameters in the Python order (`c0 c1 c2 w`, or `origin wavelength
    /// inflectionpointangle_min inflectionpointangle_max`).
    pub params: Vec<(String, f64)>,
    pub evaluation_points: Vec<f64>,
}

/// The fold state of one feature (the Python `_fold_state`).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedFold {
    pub fold_axis: Option<[f64; 3]>,
    pub invert_norm: bool,
    pub fold_axis_rotation: Option<SavedProfile>,
    pub fold_limb_rotation: Option<SavedProfile>,
}
```

- `SolvedFields` gets `pub folds: BTreeMap<String, SavedFold>`. `load_solved_fields`
  reads the `folds` key (absent or `{}` gives an empty map; a bad entry gives the
  `bad(path, ..)` error).
- `write_solved_fields(path, digest, fields, folds: &BTreeMap<String, SavedFold>)`.
  Each caller passes the map (an empty map where there is no fold).
- `evaluation_points` is `linspace(min(coordinate), max(coordinate), 300)` (Python
  default) at save.

`api.rs`:

- `solved_fields` returns the fields and the folds. A fold frame and a folded fold
  frame give 3 fields `"{name}__{c}"`; a folded foliation gives one field `name`. The
  fold key is `name` for a folded foliation and `"{name}__0"` for a folded fold frame
  (the Python builder names). `fold_axis` is the constant axis or `None`.
- The checks of `save_with_fields` include the fold kinds as foliations (stale gives
  `PendingEdits`).

`load.rs` `model_from_fields`:

- A fold frame: load `"{name}__0"`, `"{name}__1"` and `"{name}__2"` into 3 new slots
  (a missing third field is a zero field on the support of the first, as a fault).
  Conditions as a foliation (not blocked, closure loaded).
- A folded feature: load its field(s) only if its fold frame is loaded and the
  `folds` entry exists; build its `FoldReport` from the entry (`source:
  Fitted { converged: true }`, `svariogram: None`) and its `FoldSpec` is not needed.
  Else it stays stale; the next update fits and solves it.
- `Loaded` gets `frame_slots` and `folds`; `Model::from_recipe_*` copies them into
  `Model` and `Committed`.

Load gives 0 solves and 0 fits (SC-010).

### D8. Python references (SC-001 to SC-005, SC-009, SC-011, SC-012; S8)

New script `tests/native/make_fold_fixtures.py` (it imports the helpers `_plain`,
`_support`, `_tables` and `_load` of `make_instruction_fixtures.py`). Output folder
`packages/loop_model_core/tests/data/folds/<case>/`. For each of `an_fold`,
`ex_fold_1_folded_foliation`, `ex_fold_2_refolded_folds`, `ex_fold_3_p2_fold`:

- `frames.fields.npz`: the Python-solved fold frames (the format of
  `save_solved_fields`, with the digest of the v3 recipe that `tests/common/v3.rs`
  makes). For `ex_fold_2_refolded_folds` it holds `s2__0..2` and the solved `s1__0..2`.
  If the file exists, the script loads it and does not solve.
- `<feature>.json` for each folded feature: `jobs` (the job dicts of the Python native
  path, as `make_instruction_fixtures.py` writes them, with the fold dict of
  `_fold_dict`), `fold_points` and `fold_vectors` (the rows of OP1), `axis`
  (`{"given": [..]}`, `{"mean_lineation": [..]}` or `{"rotation": {...}}`), `limb`
  and the axis profile, each with `type`, `params`, `rotation_angle`,
  `fold_frame_coordinate`, `lags`, `variogram`, `npairs`, `wavelengths`,
  `wavelength_guess`, `fitted_angle` (the profile at each data point), `converged`;
  `norm_target`; `solve_order` (the job names in Python build order).
- `recipe_supplied.yaml`: the v3 recipe with the Python fitted profiles in
  `limb_profile` and `axis_profile` (for SC-001).

The `faulted_fold` case (story 6, SC-009): the script builds the model of
`tests/fault_evaluation/models.py` (`_build_recipe("faulted_fold", solve=True)`),
writes its v2 recipe with the recipe writer, converts it to v3 with the converter, and
writes `folds/faulted_fold/{recipe.yaml, data.csv, reference.npz}`. `reference.npz`
holds `points` (a 20 x 20 x 10 grid in the box), `values::folded_unit`,
`values::fold_frame__0`, `ids`, and the limb `rotation_angle` and `fitted_angle`.

Rust tests `tests/golden_fold.rs` (helpers copied from `tests/golden_abutting_fault.rs`
and `tests/instructions_fault.rs`: `CaseFolder`, `golden`, the v3 conversion):

- SC-001: load `recipe_supplied.yaml` with `frames.fields.npz` (no solve), then
  `fold_instructions(feature)` against `jobs`: the data tables, the support, the
  weights, the settings, `FoldJob` (axis, profile parameters, `invert_norm`, the
  weights, `norm`, `sample_rule`), the norm target (`fold_norm_target` on the job),
  and the solve order of a fresh `update` (`report.built`) against `solve_order`.
  Rule: "equal" as SC-001 of spec 017 (integers equal, numbers within `1e-12`
  relative).
- SC-002: `fold_report(feature)` after the same load and a fit (recipe without
  supplied profiles): `angles` within `1e-8` degrees of `rotation_angle`.
- SC-003: `wavelength_guess` within `1e-9` relative; the fitted profile at each data
  point within 0.1 degree of `fitted_angle`.
- SC-004: `golden(case)` re-solve tier of spec 008 with the engine fit; `an_fold` also
  passes its analytic measure (the measure function of `tests/model_golden/analytic.py`
  ported in the test as `golden_pli.rs` does).
- SC-005: `evaluate_ids` of `an_fold` and `ex_fold_2_refolded_folds` against the stored
  ids, leaving out points nearer than `1e-3 *` the largest box side to a unit boundary;
  at least 99.5 % agree.
- SC-009 (faulted): `faulted_fold` builds; the fault is built before the fold frame
  (`report.built` order); the limb `angles` against `rotation_angle` within `1e-8`
  degrees; values within the re-solve tier; a stated check: 20 points on each side of
  the fault, the value of `folded_unit` at a point equals the value at the point moved
  back by the fault displacement within `1e-3 * range`.
- SC-011: `an_fold` from the recipe to `evaluate_feature` with a factory of the crate
  and no Python (the test runs in `cargo test`).
- SC-012: `an_fold` as a v3 recipe with `s0` a `foliation` (no fold keys) and a
  history fold event `{kind: fold, name: f1, frame: s1, settings: <the fold keys of
  s0>}` after the units of its group: `fold_instructions("s0")` equal to the explicit
  `an_fold` ("equal" as SC-001), and the values within `1e-8 *` the largest box side.

A failed comparison: keep the tolerance, measure, record in `verification.md`, ask the
maintainer (spec risk 1).

## Components and files

Rust paths without a prefix are under `packages/loop_model_core/`.

| File | Change | Stage |
|---|---|---|
| `specs/025-native-fold/{baseline.md, verification.md}` | D1 record; results | S1, S9 |
| `packages/loop_interpolation/src/loop_interpolation/_discrete_fold_interpolator.py` | D2 | S2 |
| `packages/loop_interpolation/src/loop_interpolation/_p2_fold_interpolator.py` | D2 | S2 |
| `packages/loop_interpolation/tests/test_discrete_fold_interpolator.py` | D2 tests | S2 |
| `packages/loop_interpolation/tests/test_p2_fold_interpolator.py` | D2 tests | S2 |
| `packages/loop_interpolation_core/src/mesh_method/support.rs` | D2 (`gradient_rows`, unit tests) | S2 |
| `packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py` | D2 (`build_fold_row_weights`, regenerate fold fixtures) | S2 |
| `packages/loop_interpolation_core/fixtures/mesh/{row_weights_fold_split_p1, row_weights_fold_split_p2, fold_an_fold_p1, fold_an_fold_p2}.json` | new / regenerated | S2 |
| `packages/loop_interpolation_core/tests/mesh_measure_weights.rs` | D2 tests (SC-013) | S2 |
| `packages/loop_interpolation_core/tests/mesh_fold.rs` | only if a fixture value changes a stated number | S2 |
| `tests/model_golden/cases/{an_fold, ex_fold_1_folded_foliation, ex_fold_2_refolded_folds, ex_fold_3_p2_fold}/reference.{json,npz}` | regenerated with reason | S2 |
| `ROADMAP.md` | D2 decision; step 8 line | S2, S9 |
| `src/recipe.rs` | D3 (`SuppliedProfile`, params, 2 keys in 3 structs) | S3 |
| `src/history/mod.rs` | D3 (`FoldPlaceholder::settings`) | S3 |
| `src/history/resolve.rs` | D3 (`apply_fold_events`, merge functions, unit tests) | S3 |
| `src/definition.rs` | D3 (supplied profile check) | S3 |
| `examples/convert_recipe/convert.rs` | D3 (new fields in literals) | S3 |
| `src/lib.rs` | `mod fold_fit`; re-exports | S4, S6 |
| `src/fold_fit/{mod.rs, svariogram.rs, lm.rs, profile.rs}` (new) | D4 | S4 |
| `src/instructions/fold.rs` (new) | D5 | S5 |
| `src/instructions/mod.rs` | D5 (blocked rule, `make_job`, module) | S5 |
| `src/instructions/settings.rs` | D5 (`allow_lu`) | S5 |
| `src/instructions/frame.rs` | D5 (moved `cell_centres`, `coordinate_rows`) | S5 |
| `src/instructions/fault.rs` | D5 (imports; `allow_lu: false`) | S5 |
| `src/model/fold.rs` | D6 types | S6 |
| `src/api.rs` | D5 (`foliations`, `unsupported_events`, `fold_instructions`), D6 (maps, build arms, queries), D7 (save) | S5, S6, S7 |
| `src/fields_file.rs` | D7 | S7 |
| `src/load.rs` | D7 | S7 |
| `tests/fold_build.rs` | S5, S6 stated cases (D9) | S5, S6 |
| `tests/fold_history.rs` (new) | S3 cases | S3 |
| `tests/fold_fit.rs` (new) | S4 cases with Python numbers | S4 |
| `tests/update_fold.rs` (new) | S6 and S7 cases (D9) | S6, S7 |
| `tests/golden_fold.rs` (new) | D8 | S8 |
| `tests/{instructions, update_foliation, unconformity, recipe_read, fields_file, history_read}.rs` | changed expectations: fold kinds not blocked, fold placeholder supported, `write_solved_fields` argument | S3, S5, S7 |
| `tests/native/make_fold_fixtures.py` (new) | D8 | S8 |
| `tests/data/folds/<case>/...` (new) | D8 | S8 |
| `packages/loop_model_core_py/` | `cargo check` only (new `SharedSettings` field if it builds one) | S5 |

### Extra code files read for this plan

The skill allows 10 code files. The manager approved more. The extra files and the
reason:

- `LoopStructural/modelling/features/builders/_folded_feature_builder.py`,
  `features/fold/_foldframe.py`, `features/fold/_svariogram.py`,
  `features/fold/fold_function/{_base_fold_rotation_angle, _fourier_series_fold_rotation_angle,
  _trigo_fold_rotation_angle, __init__}.py`: the Python behaviour that FR-005 and FR-006
  port (OP1, OP3, OP6).
- `LoopStructural/modelling/features/builders/_geological_feature_builder.py`
  (lines 200-330, 355-505): the data copy and restore (OP1), the frame orthogonal rows
  (OP8).
- `LoopStructural/modelling/features/builders/_structural_frame_builder.py`,
  `core/_model_feature_factory.py` (lines 130-410): frame defaults, method rules
  (OP2, OP14).
- `core/_native_build.py` (lines 225-530, 696-830), `core/_recipe_io.py` (lines
  160-380), `loop_interpolation/_native.py` (lines 270-365),
  `loop_interpolation/_fold_setup.py`, `_p2_fold_interpolator.py`, `_p1interpolator.py`
  (lines 95-250), `_discrete_interpolator.py` (lines 395-560): the fold job, the fold
  weights, the fold state of the fields file, the row normalisation (OP9) and the
  measure factors (OP8).
- Rust: `src/model/{fold.rs, build.rs, constraints.rs, eval.rs, restore_data.rs, mod.rs}`,
  `src/instructions/{mod.rs, settings.rs, frame.rs, fault.rs (600-1000), rows.rs (60-215)}`,
  `src/recipe.rs` (100-200, 505-990), `src/history/{mod.rs, resolve.rs (1051-1420)}`,
  `src/impact.rs`, `src/edit.rs` (60-130, 520-600), `src/history_edit.rs` (1-80),
  `src/api.rs` (1-230, 593-830, 1034-1500), `src/fields_file.rs` (1-80, 260-320),
  `src/load.rs` (507-590), `loop_interpolation_core/src/mesh_method/{support.rs,
  regularise.rs (30-100)}`, `loop_interpolation_core/tests/mesh_measure_weights.rs`:
  the code that changes.
- `tests/fault_evaluation/models.py` (lines 100-240): the `faulted_fold` model (D8).

## Test strategy

### D9. Stated cases

`tests/fold_history.rs` (S3): (1) a supplied Fourier and a trigonometric profile load
and round-trip with `save`; a bad profile (`w: 0`, NaN, unknown key) gives `Recipe`
with the key path. (2) a recipe with no new key loads and builds as before (FR-022).
(3) one fold event with frame `s1` after the group of `s0` (a foliation): the
resolved `s0` has `fold.fold_frame == "s1"` and the settings of the event. (4) `s0` a
folded foliation with `fold_frame: s2` and `limb_wl: 100`, event frame `s1` with
`limb_wl: 500, svario: true`: the resolved frame is `s2`, `limb_wl` 100, `svario`
true (FR-018, story 1 scenario 9). (5) 2 fold events younger than a group with no own
frame: `Recipe` error naming the group and both events (story 1 scenario 10); the same
with an own `fold_frame`: no error (OP10). (6) a fault and a fold frame older than a
fold event are not folded. (7) an event frame that is not a fold frame: `Recipe`
error. (8) an event with no frame: no feature changes (OP10). (9) `HistoryEdit::Replace`
of the event with a new `limb_wl`: the impact is `NewSolve` of `s0` only.

`tests/fold_fit.rs` (S4): Python numbers pasted from the S4 run (D4 unit tests at the
crate level): the angles of a plane frame with a known fold, the S-variogram, the
guesses, the fit; `m < n`; the trigonometric result of OP6.

`tests/fold_build.rs` (S5, S6), base model `fold()`: the geometry of `an_fold`
(`tests/model_golden/analytic.py`) inline, a fold frame `s1` (FDI), a folded foliation
`s0` (DFI) and a flat foliation `g` (FDI):

- Story 1 scenario 1, FR-001: `update`; `evaluate_fold_frame("s1", c, ..)` at 10
  points equals the analytic frame within `1e-2 * range` for `c` = 0 and 1;
  `report.built` has `s1` before `s0`.
- Scenario 2: `fold_instructions("s0")` has the weights of the recipe
  (`fold_weights: {fold_orientation: 5}` gives 5); no solve runs (a factory that
  panics after the update, scenario 7).
- Scenarios 3 and 4: `av_fold_axis: true` gives `AxisSource::MeanLineation` equal to
  the mean of the lineations computed in the test; no axis gives
  `AxisSource::Rotation` with a fitted profile.
- Scenario 5, FR-004: `s0` with DFI, P2Fold `centroid` and `gauss4` builds; `FDI` gives
  the OP2 warning and builds as DFI; `P1_CN` gives `Instructions` naming `s0` and
  `P1_CN`.
- Scenario 6: `s0` as the function of a group with 2 units: `evaluate_ids` at 10 stated
  points gives the stated ids.
- Scenario 8, FR-019: `s0` as a `foliation` with a `fold` block gives the same
  `fold_instructions` as the folded foliation; with a `frame` block it is blocked.
- Story 4: a folded fold frame `s1` folded by `s2`, and `s0` folded by `s1`: built
  order `s2, s1, s0`; `s1__0` is a mesh job with a fold, `s1__1` and `s1__2` FDI jobs;
  `s2` with `solver: lu` builds (OP4), a foliation with `lu` stays an error.
- Story 5: `s1` with PLI and P2: the frame builds; `evaluate_fold_frame` within
  `1e-2 * range` of the analytic frame; `s1` with no coordinate 2 data builds and
  coordinate 2 is the zero field (spec 019 difference 6).
- Edge cases: no data for the fit with a wavelength (warning, guess kept); no clear
  S-variogram peak with no wavelength (`Instructions` asks for a wavelength); frame
  coordinate 0 with no value at the data (`Instructions` naming the frame and the
  coordinate); `fold_normalisation: 0` (normal rows in the gradient table);
  `dgz_alignment: correct` with inverted normals (warning, target inverted); a `regions`
  entry on `s1` blocks `s1` and `s0`; a cut by `s1` is blocked; a fold cycle is a
  load error; a point outside the mesh of `s0` gives NaN.

`tests/update_fold.rs` (S6, S7), same base model:

- SC-006: edit of `s1` data: `built == [s1, s0]`; edit of a fold weight of `s0`:
  `built == [s0]`; edit of `g` data: `built == [g]`.
- SC-007: each edit of FR-011 (`fold_axis`, `av_fold_axis`, `limb_wl`,
  `limb_calculate_wavelength`, `limb_profile_type`, `axis_wl`, `axis_profile_type`,
  `fold_weights.*`, `invert_fold_norm`, `limb_profile`, `axis_profile`): one test each,
  the built list is `[s0]`, and `fold_report("s0").limb.source` is `Fitted` (or
  `Supplied` for a supplied profile).
- SC-008: `s0` with `limb_profile` and `fold_axis`: a counting fit hook is not
  available, so the test checks `limb.source == Supplied` and `limb.svariogram ==
  None` (0 fits), and the instructions use the supplied parameters.
- Story 3 scenario 4: change `fold_frame` of `s0` to a second frame `s3`: `s0` is
  solved again.
- Story 3 scenario 5: a fit `Err` (wavelength 0) after an edit: `update` gives
  `Instructions` naming `s0`, and `fold_report("s0")` and the values are those before
  the edit.
- SC-009 stated part: a fault acting on `s1` (story 6 scenario 1): built order fault,
  `s1`, `s0`; a fault acting on `s0` only (scenario 2): the angles of `fold_report`
  equal the angles of the raw data (OP1); a change of the fault displacement gives
  `built` with `s0` (scenario 3).
- SC-010, FR-016: `update`, `save_with_fields`, load with a factory that panics: 0
  solves, `stale()` empty, `fold_report` equal (no S-variogram), `evaluate_ids` equal,
  values within `1e-8 * 1000`. The `folds` key of the file has `s0` with the Python
  keys. A fields file without `folds`: `s0` stays stale, `s1` is loaded.

### Commands

In `packages/loop_model_core`: `cargo test --release` (also `--features parallel`),
`cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`. In
`packages/loop_interpolation_core`: the same. `cargo check --all-targets` in
`packages/loop_model_core_py` and `packages/loop_interpolation_core_py`. From the
root: `python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
`ruff check LoopStructural packages`, `black --check` on the changed Python files.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D5 `frame_instructions`, D6 build arm | `fold_build.rs` story 1 scenario 1; SC-001 |
| FR-002 | D5 `folded_instructions` | SC-001; `fold_build.rs` scenarios 2 to 4 |
| FR-003 | D1 facts, D4 ports, D5 (OP1 to OP6, OP9, OP14) | SC-001, SC-002, SC-003 |
| FR-004 | D5 `fold_mesh_order` (OP2) | `fold_build.rs` scenario 5 |
| FR-005 | D4 angles | SC-002; `fold_fit.rs` |
| FR-006 | D4 S-variogram, `lmdif`, `fit_profile` | SC-003; `fold_fit.rs`; SC-011 |
| FR-007 | D3 keys, D5 steps 8 and 9 | `fold_history.rs` (1); SC-008; SC-001 |
| FR-008 | D4 (OP7) | SC-003 |
| FR-009 | D6 `fold_report`, `FoldReport` | `update_fold.rs`; SC-002, SC-003 |
| FR-010 | D6 (fit at each build; no recipe write) | SC-006, SC-007; story 3 tests |
| FR-011 | D3 keys and existing `set_key` | SC-007 |
| FR-012 | D5 folded fold frame, D6 arm, build order | story 4 tests; SC-001 `ex_fold_2` |
| FR-013 | D5 `allow_lu` (OP4) | story 4 test; SC-004 `ex_fold_2` |
| FR-014 | D5 `frame_instructions` with `mesh_frame` | story 5 tests; SC-001 `ex_fold_1` |
| FR-015 | D5 step 4 (job rows restored), OP1 (angles raw) | SC-009 |
| FR-016 | D7 | SC-010 |
| FR-017 | D5 blocked rule, `unsupported_events`, `foliations` | `fold_build.rs` scenario 6; changed tests |
| FR-018 | D3 `apply_fold_events` (OP10) | `fold_history.rs` (3) to (9); SC-012 |
| FR-019 | D3, D5 step 1 | `fold_build.rs` scenario 8 |
| FR-020 | all (no Python in the Rust path) | SC-011; the Rust tests run with no Python |
| FR-021 | D2 (OP8, OP9) | SC-013; Python D2 tests; regenerated references |
| FR-022 | D3 (optional keys, version 3) | `fold_history.rs` (2) |
| FR-023 | D2 `ROADMAP.md` and release note | review of `ROADMAP.md` (S9) |
| SC-001 | D8 | `golden_fold.rs` |
| SC-002 | D4, D8 | `golden_fold.rs` |
| SC-003 | D4, D8 | `golden_fold.rs` |
| SC-004 | D2 references, D8 | `golden_fold.rs` |
| SC-005 | D8 | `golden_fold.rs` |
| SC-006 | D6 | `update_fold.rs` |
| SC-007 | D6 | `update_fold.rs` |
| SC-008 | D5 steps 8 and 9 | `update_fold.rs` |
| SC-009 | D8 `faulted_fold`, D9 stated cases | `golden_fold.rs`, `update_fold.rs` |
| SC-010 | D7 | `update_fold.rs` |
| SC-011 | all | `golden_fold.rs` |
| SC-012 | D3, D8 | `golden_fold.rs` |
| SC-013 | D2 | `mesh_measure_weights.rs` |

Gaps and limits:

- OP1: the spec says the angles use restored data, "as in Python". Python uses the raw
  data. The plan copies Python. FR-015 and story 6 scenario 2 need a text correction.
- OP2: no method gives the FR-004 error except the constant-norm methods; the other
  methods change to DFI with a warning, as Python.
- OP6: the trigonometric profile never fits (a Python defect, copied).
- OP8: FR-021 needs no code for the regularisation and frame orthogonal rows (spec 029
  did it); the spec text says otherwise.
- SC-008 cannot count fits directly (no fit hook); it checks the profile source and the
  absent S-variogram.
- SC-009 has one Python reference (`faulted_fold`); a faulted folded fold frame has
  stated checks only.
- FR-009 gives no S-variogram for a loaded model (the Python fields file does not hold
  one).

Not verified, the build must check early (S1, D1):

- The `LoopStructural` and `loop_interpolation` copies of the fit code are equal.
- `data_tables` (gradient rows to normal rows) gives the Python interpolator tables of
  a folded feature.
- The default `cgw` of a fold job is 0 and the buffer is 0.1 (OP14).
- A Fourier fit of the 4 golden cases converges in Python (else SC-003 compares the
  kept guess).

## Cascade

- Spec 011 C-004 and FR-006: the fit moves to the engine (the spec says so).
- Spec 017: `lu` is accepted for fold kinds (FR-013, OP4). The foliation rule does not
  change.
- Spec 020: the fold placeholder gets `settings` and folds older groups (FR-018). Its
  `unsupported_events` rule changes (FR-017).
- Spec 029: the Rust fold rows get the factor that 029 removed at its end review;
  `ROADMAP.md` gets a second decision.
- Spec 024 (beside this spec, also from 029): both change `blocked_features`,
  `api.rs`, `load.rs`; 024 changes `propagate` (this spec does not). A text merge.
- Spec 026 (regions): a `regions` entry on a fold kind stays a block reason here.
- Spec 027 (surfaces): `evaluate_fold_frame` and `frame_slots` are available.
- Spec 028 (Python object): the `folds` key of the fields file is filled.

## Handover

For specs 026 to 028:

- **Fold frames in the snapshot.** 3 feature slots: `Model::frame_slots[name]`;
  `indices[name]` is coordinate 0. `evaluate_fold_frame(frame, coordinate, points)`.
- **Instructions.** `Model::fold_instructions(name) -> FoldInstructions { jobs, fold,
  warnings }`; `frame_instructions` and `folded_instructions` in
  `instructions/fold.rs`; `FOLD_BUFFER = 0.1`.
- **Reports.** `Model::fold_report(name) -> FoldReport { feature, frame, axis:
  AxisSource, limb: ProfileReport, invert_norm }`.
- **Fit.** `fold_fit::{fit_profile, semivariogram, lmdif, limb_rotation_angles,
  axis_rotation_angles, intersection_lineations}`.
- **Recipe.** `SuppliedProfile` in `limb_profile` and `axis_profile`;
  `FoldPlaceholder::settings`; positional folds in `apply_fold_events`.
- **Blocked rule.** A fold kind is blocked only for `regions`, a bad `faults` name or a
  blocked fold frame; a `frame` block on a foliation stays blocked.
- **Fields file.** `SolvedFields::folds` and `write_solved_fields(.., folds)`.
- **Weights.** Fold orientation, axis and normalisation rows have
  `w * volume_factor(e)` in both engines.
