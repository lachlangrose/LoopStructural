# Separate direction and distance fields for structural frames

Status: exploration. No library code changed. Base: `master` at `e6e9825a`.
Scripts: `scripts/validation/direction_distance/`. Data: [`results/`](results).

## 1. Summary and recommendation

Today, coordinate 1 of a frame is one scalar field `f1`. Its gradient gives the direction and its
value gives the distance. One scalar field cannot do both on a fold or on a curved fault: if
`∇f1` stays in the layers, then `|∇f1|` must change along the layers.

The new model has two fields for each coordinate: a unit direction `t`, and a distance `T` with
`t·∇T = λ` and `T = 0` on a start surface `Σ`.

**The model works. I recommend that you implement it, with these choices:**

| Part | Recommendation | Reason |
|---|---|---|
| `t` | Calculate it on demand. Project a heading into the level set of `f0`. Make the heading from a **reference axis and a pitch**. Use a fitted vector field only if the pitch is not constant and there are many headings. | The angle to the level sets of the model `f0` is zero. With 4 noisy headings, axis and pitch is good, and a fitted vector is not. |
| `T` | **Option (a)**: least-squares rows `t·∇T = λ`, row weight 1. FDI is the cheapest. P2 with `gauss4` is the most accurate. | It gives `T` at all points, uses the current solvers and accepts value data. |
| Check of `T` | **Option (c)**: one upwind pass. | It costs 1.3 s for 185 000 nodes. It finds the points that do not connect to `Σ`. |
| `Σ`, fault | The plane normal to the slip through the fault centre. The current centre value and slip gradient already give almost the same result. | No new data are necessary. |
| `Σ`, fold | A plane at a **hinge**, not at a limb. | The error is 3 to 5 times smaller. |
| Coordinate 0 | Use a separate `T0` only if `f0` fits stratigraphic values. Otherwise `T0 = f0`. | With uneven layers, the variation of the rate decreases from 0.21 to 0.009. |

**Main result.** Each data point has a value and a heading with 5° of noise. Both models get the
same data. The variation of `dT/ds` along the layers (0 is perfect) with 12 points is:

| | Now | New, axis and pitch |
|---|---|---|
| Concentric fold | 0.65 | 0.027 |
| Similar fold | 0.40 | 0.037 |
| Curved fault | 0.17 | 0.007 |

**Limits that you must know:**

1. On the curved fault, the displacement error decreases from 0.72 to 0.31, not to zero (the true
   movement is 1.5 or less). With the true `f0`, the error is 0.004. Thus the remaining error comes
   from the shape of `f0` away from the fault, and this model does not repair it.
2. The gain on that fault comes from the better heading. The projection alone gives 0.68.
3. If streamlines are closed loops, option (a) without a cut gives a wrong result (`T ≈ 0`). You must
   find loops before the solve.
4. The truth cases are analytic, and their axis and pitch are constant. No real data set was tested.

### The statement to confirm first

**Confirmed, with a limit.** Without the orthogonality rows on `T1`, and with `t1·∇T1 = 1` and a
projected heading, the skill is good without the oracle. This is the similar fold of
`fold_frame_coordinate1.py` with the truth `s(x)`, mean of 3 seeds, weight 1:

| Constraints | Support | Skill, 4 / 12 / 40 values | Points with bad stretch |
|---|---|---|---|
| Orthogonal (now) | P1 | −17.3 / −7.8 / −3.6 | 67 / 43 / 22 % |
| Orthogonal (now) | P2 `gauss4` | −11.8 / −8.0 / −4.9 | 55 / 45 / 38 % |
| Orthogonal + distance | P2 `gauss4` | −11.2 / −4.2 / −1.7 | 6 / 5 / 4 % |
| **Direction** | P1 | −0.27 / 0.37 / 0.88 | 0 % |
| **Direction** | P1, fine mesh | 0.07 / 0.45 / 0.91 | 0 % |
| **Direction** | P2 `centroid` | 0.72 / 0.82 / 0.98 | 0 % |
| **Direction** | P2 `gauss4` | **0.80 / 0.87 / 0.98** | 0 % |

- The limit: P1 with 4 values is not better than the ramp `x`. The skill is a hard test here, because
  the ramp is already only 4 % (of the standard deviation) away from `s(x)`. The rate `dT/ds` is
  correct in all direction runs. Only the offset between streamlines is not well known.
- The angle between `∇T1` and `∇f0` is approximately 60° (median). This is correct. It also shows that
  **no code may use `∇T` as the direction**.

## 2. Comparison of the options

Definitions for all tables:

- **nrmse**: rmse of `kT` against the true distance, divided by the standard deviation of the truth. `k`
  is the one fitted constant.
- **rate CV**: coefficient of variation of `dT/ds` along the streamlines.
- **p95**: 95th percentile.

### 2.1 Direction `t`

Error of `t` in degrees (p95). `f0` is fitted from 300 values. There are 20 headings with 5° of noise.

| Option | Similar | Concentric | Full ring | Curved fault | Angle to own `f0` | Size of change |
|---|---|---|---|---|---|---|
| `∇f1` (now) | 74 | 96 | 160 | 25 | not zero | none |
| `∇f1`, projected | 71 | 97 | 164 | 24 | 0 | small |
| Constant heading, projected | 7 | 45 | 172 | 11 | 0 | small |
| Fitted vector, not projected | 37 | 16 | 27 | 12 | up to 84° | medium |
| Fitted vector, projected | 11 | 10 | 10 | 9 | 0 | medium |
| **Axis and pitch** | **6** | **4** | **2** | **2** | **0** | small |

![Error of t](figures/directions.png)

- Projection makes the angle to the level sets zero (less than 1e-11°). It does **not** repair a wrong
  heading. The two `∇f1` rows show this.
- A constant heading reverses where it passes `n0`. On the full ring, 50 % of the directions are reversed.
- "Axis and pitch" is `cos(p)·(s × n0) + sin(p)·s`, where `s` is the axis projected into the level set.
  It is singular only where the axis is parallel to `n0`. Its error here is only the error of `f0`,
  because the test gives it the true axis and pitch. Section 3.1 has the result with a pitch that is
  fitted from noisy headings.
- `ProjectedVectorFeature` and `CrossProductGeologicalFeature` are a good base. Their
  `evaluate_gradient` is already not the gradient of their value, and both have a `value_feature` slot.
  `ProjectedVectorFeature` accepts only one constant vector, so it needs a heading function.

**Where `t` is not defined.** Where `∇f0 ≈ 0` or the heading is almost parallel to `n0`, `t` must be
NaN, and option (a) must get no row there. The regularisation fills the gap. Results near the core of
the concentric fold (cell 0.25, `f0` fitted):

| Radius / cell | Median `\|∇f0\|` (truth 1) | Error of `t`, p95 | `T` error p95, (a) | (a), no rows if `\|∇f0\| < 0.5` | (c) |
|---|---|---|---|---|---|
| 0–1 | 0.27 | 57° | 0.29 | 0.12 | 0.05 |
| 1–2 | 0.48 | 26° | 0.39 | 0.24 | 0.09 |
| 2–4 | 0.79 | 13° | 0.40 | 0.36 | 0.08 |
| 4–8 | 0.99 | 5° | 0.26 | 0.26 | 0.10 |
| 8–22 | 1.00 | 2° | 0.11 | 0.11 | 0.12 |

The zone with a bad `t` has a radius of approximately 2 cells. A gate on `|∇f0|` (relative to its
median) is a good detector. The error of (a) at 2 to 8 cells probably includes the effect of the
cut that this closed fold needs, because (c) does not have it.

### 2.2 Distance `T`

`Σ` has 200 points, finest mesh (5 000 to 9 000 unknowns), `t` from a fitted `f0`. "No `T`" is the part
of the points that connect to `Σ` but get no value.

| Option | nrmse: concentric / similar / curved | Rate CV | No `T` | Time, 185 000 nodes | Size of change |
|---|---|---|---|---|---|
| (b) Trace each point | 0.0027 / 0.0042 / 0.0018 | 0.052 / 0.077 / 0.032 | 0–0.1 % | – | medium, slow evaluation |
| (b) Trace grid nodes | 0.0027 / 0.0042 / 0.0018 | 0.046 / 0.028 / 0.010 | 0.4–1.8 % | 50 s | medium |
| (c) Upwind | 0.0086 / 0.0122 / 0.0069 | 0.046 / 0.048 / 0.013 | 0.1–5.4 % | **1.3 s** | medium |
| **(a) FDI** | 0.0027 / 0.0044 / 0.0024 | 0.045 / 0.021 / 0.010 | **0** | 17 s | **small** |
| (a) P1 `centroid` | 0.0027 / 0.0033 / 0.0020 | 0.045 / 0.020 / 0.011 | 0 | 40 s | small |
| (a) P1 `gauss4` | 0.0027 / 0.0033 / 0.0020 | 0.045 / 0.020 / 0.011 | 0 | 57 s | small |
| (a) P2 `centroid` | 0.0064 / 0.0054 / 0.0024 | 0.054 / 0.041 / 0.013 | 0 | – | small |
| **(a) P2 `gauss4`** | 0.0027 / 0.0037 / 0.0018 | 0.045 / 0.019 / 0.009 | 0 | 154 s | small |

![Options for T](figures/methods.png)

- **The error of `t` controls the result.** With a fitted `f0`, all options except (c) and P2 `centroid`
  are almost equal. With the exact `t`, P2 `gauss4` is the best grid option (nrmse 0.0001 to 0.0002),
  FDI has 0.0007 to 0.0024, and upwind has 0.006 to 0.010 (it is a first-order method).
- **`centroid` or `gauss4`.** For P1 there is no benefit from `gauss4`, because the gradient is constant
  in an element. For P2, use `gauss4`. With `centroid`, the error on the concentric fold is 2.4 times
  larger.
- **Time** uses the `cg` solver of the library (relative tolerance 1e-6) on one machine. Times changed
  by up to 1.6 times between runs. P2 needed more than 5 000 iterations at this size.
- **Value data.** (a) accepts values at any position. (b) and (c) accept only `Σ`. They need a second
  step to use other values.
- **Points that do not connect to `Σ`** (15 % concentric, 22 % similar). (a) extrapolates there. The
  nrmse at these points is 0.002 to 0.05 for FDI, P1 and P2 `gauss4`, but up to 0.11 for P2 `centroid`.
- **Continuity.** `t` from FDI jumps at cell faces. A trace for each point then gives a `T` with jumps of
  up to 0.05 between points that are 0.001 apart. `T` on nodes has no such jumps.
- **Weight.** 1 is good in all cases. FDI with 0.1 or less is too weak (rate CV 0.03 to 0.15). P1 and P2
  with 100 can fail: the solver then follows the rows and not the values (P1 nrmse 0.83, curved fault).

### 2.3 Start surface `Σ`

rms error of the offset in model units. Each streamline has only a shift, so `dT/ds` does not change.

| Case (range of `T`) | Option | Offset rms | Not reached |
|---|---|---|---|
| Curved fault (25.7) | **Plane normal to the slip at the centre** | 0.80 | 0.4 % |
| | One point, `T = 0` and `∇T = t` (data that the fault builder has now) | 0.85–0.99 | – |
| | One point, `T = 0` only | 7.4 (fails) | – |
| | Surface made of `n0` lines through a `t2` line | 0.000 | 0.7 % |
| Similar fold (13.6) | Plane at a limb | 1.0–1.9 | 19 % |
| | **Plane at a hinge** | 0.33–0.38 | 21 % |
| | One point, `T = 0` only | 0.41–0.52 | – |
| Concentric fold (16.6) | **Radial plane (this is the hinge surface)** | 0.00–0.08, (c) 0.26 | 7 % |
| | One point, `T = 0` only | 1.42 | – |

- **Fault.** The plane through the centre is sufficient: the rms is 4 % of the axis length of 20. The
  maximum is 3.3. `BaseFault`, the default profile, does not use `T1`.
  `BaseFault3D` uses it. For an exact result, make `Σ` from `n0` lines through a `t2` line.
- **Fold.** Any surface is permitted if the fold-axis rotation is constant on it. The hinge surface is
  the natural choice. A constant shift of `T1` only changes the phase of the rotation profile. A shift
  that changes between layers is an error.
- **One point without a direction can fail.** On the curved fault, a linear field satisfies all rows
  and has no curvature, so the solver selects it. Use a surface, or a point with a gradient.
- **Streamlines that miss `Σ`.** In the test cases they always leave the box. Option (c) finds them.

**Loops (full ring, all radii):**

| Option | Wrong points | Wrong points that `\|dT/ds − 1\| > 0.2` finds |
|---|---|---|
| (a) FDI, no cut | 83 % | 93 % |
| (a) FDI, no rows in ±30° at a cut | 10.6 %, all within 60° of the cut | 100 % |
| (b) or (c) | 1.5 %, all at the cut | 100 % |

![Loops](figures/loops.png)

On a closed loop, the sum of `dT` is zero for a field with one value at each point. But the rows ask for
the length of the loop. Least squares cannot obey both, and the result is almost zero. Thus, run (c)
first. The cells where `|dT/ds − 1| > 0.2` show where the loops close. Put a cut there, and remove the rows
near it. In the test, I gave the position of the cut. The automatic selection of a cut was not tested.

### 2.4 Value data for `T` (conflict between data and `t`)

Two values on one streamline fix `T` two times. Test: similar fold, 12 values, one is wrong by 0.5 to 2,
20 seeds. The table gives how often the indicator puts the wrong value first.

| Indicator | `Σ` known | `Σ` oblique and not known |
|---|---|---|
| **Path length from each datum to a reference plane** | **100 %** | **100 %** |
| Leave one out | 80–90 % | 95–100 % |
| Residual of the value | 85 % | 85–95 % |
| Rate `dT/ds` at the datum | 45–60 % | 45–60 % |

- The path length also gives the **size** of the error. Good data have 0.0004 or less. For the oblique
  case, the test fits an offset that is linear in `f0`, and the truth is also linear in `f0`. A real case
  is thus less favourable.
- Option (a) does not stop on a conflict. It spreads the error, so a report is necessary.
- Report for each datum: the value, the value from the path, the difference and the streamline partner.
- **Unknown `λ`.** Two solves give `λ` in closed form. With 12 values: 0.99 to 1.01 of the truth without
  noise, and 0.94 to 1.11 with 5 % noise. With 4 values it can be 35 % too small. Estimate `λ` only with
  approximately 12 values or more.

### 2.5 Coordinate 0

| Case | Rate CV, `f0` | Rate CV, `T0` | nrmse, `f0` | nrmse, `T0` | Angle `∇T0` to `n0`, p95 |
|---|---|---|---|---|---|
| Concentric | 0.018 | 0.009 | 0.005 | 0.007 | 5° |
| **Concentric, uneven layers** | **0.211** | **0.009** | **0.133** | **0.007** | 5° |
| Similar | 0.151 | 0.053 | 0.128 | 0.100 | 23° |
| Curved fault | 0.014 | 0.007 | 0.005 | 0.023 | 10° |

- **Yes, `T0` must be separate if `f0` fits stratigraphic values.** Layers of different thickness make
  `f0` a label and not a distance.
- If `f0` is a frame coordinate (a fault surface, an axial surface), `T0 = f0` is sufficient near `Σ0`.
- Do not replace `f0` with `T0`. `f0` gives the layers, the sign (side of the fault) and `Σ0 = {f0 = 0}`.
  The surfaces of `T0` are not layers away from `Σ0`.

## 3. Results for each test case

### 3.1 Same data for both models

![Now and new with the same data](figures/same_data.png)

All use the true `f0` and FDI. The data are the same values and the same noisy headings. The frame of
today gets the headings as `nx, ny, nz`, as in the fault builder.

nrmse with 4 / 12 / 40 points:

| Case | Now | New, fitted vector | New, axis and pitch |
|---|---|---|---|
| Concentric fold | 0.48 / 0.23 / 0.14 | 0.17 / 0.0045 / 0.0032 | 0.0070 / 0.0025 / 0.0021 |
| Similar fold | 0.50 / 0.14 / 0.074 | **0.39** / 0.035 / 0.0038 | 0.040 / 0.0084 / 0.0035 |
| Curved fault | 0.44 / 0.18 / 0.093 | 0.31 / 0.092 / 0.027 | 0.20 / 0.090 / 0.025 |

- Headings help the frame of today only a little: the orthogonality rows and the values disagree.
- With 4 headings, the fitted vector is not reliable on the similar fold (rate CV 1.0, worse than now).
- "Axis and pitch" knows the axis (exact) and fits one pitch to the noisy headings. This is extra
  information. It is usually available: the fold axis, or the strike of the fault.
- On the curved fault, `Σ` is oblique and the values must find it. Thus few values leave an offset error.

The same comparison with the exact `t` and other supports is in [`baseline.csv`](results/baseline.csv).

### 3.2 Concentric fold and similar fold

![Sections](figures/sections.png)

12 values in each case. The new model has the exact `t` here. White and grey lines are the layers. Today,
`dT/ds` changes between 0 and more than 2. The new rate is 1 except at the core of the concentric fold.

### 3.3 Planar fault (R2)

All options for `T` are exact: nrmse 1e-7 or less, no lost points. For the displacement, all frames
(now and new) have an error of 1e-10 or less with `BaseFault`. With `BaseFault3D` all have 0.0012, and
the exact frame has the same error. This comes from the 20 steps of the movement.

### 3.4 Curved fault with oblique slip

A cylinder of radius 15 with a pitch of 35°. Displacement 3, 20 steps, true movement 1.5 or less. The
fault is made with the library from points on the surface, a centre, a normal and a slip vector.

| Frame | `BaseFault`, rms | `BaseFault3D`, rms | Movement across own `f0`, rms |
|---|---|---|---|
| Exact frame | 0.0017 | 0.0018 | 0.0018 |
| **Now** | **0.72** | **0.72** | **0.014** |
| New, heading `∇f1` | 0.68 | 0.57 | 0.0004 |
| New, constant slip | 0.31 | 0.26 | 0.0002 |
| **New, strike and pitch** | **0.31** | **0.26** | **0.0002** |
| New, strike and pitch, true `f0` | 0.0038 | 0.023 | 0.0018 |

![Displacement error](figures/faults.png)

Movement across the **true** `f0` is 0.35 now and 0.20 with the new model. This confirms limit 1: away
from the fault surface, `f0` of the builder is not the true cylinder. The prototype needs 0.4 to 0.7 s to apply the fault, and the
library needs 0.2 s. The prototype uses the slow path (section 4).

## 4. Users of the frame that must change

`t` = needs the direction. `T` = needs the value. `∇T` = needs the true gradient of the value.

### Python, this branch

| Location | Needs | Change |
|---|---|---|
| `fault/_fault_segment.py:439` `_evaluate_frame`, fast path | `t` | It takes `∇` from `interpolators[1]`. Calculate `t` from `interpolators[0]` and the heading. |
| `_fault_segment.py:308–330` `_shared_frame_members` | – | It must accept the new member type, or the fault uses the slow path. |
| `_fault_segment.py:461` `_evaluate_frame_legacy` | `t` | No change if `evaluate_gradient` gives `t`. |
| `_fault_segment.py:722` in `apply_to_points` | `t` | The fallback for #421 calls `interpolator.evaluate_gradient` directly. It must use `t`. |
| `_fault_segment.py:279` `evaluate_gradient` | `t` | No change if the member gives `t`. |
| `_fault_segment.py:602` tip gradient | `∇T` | **Must not get `t`.** The chain rule needs the true gradient. |
| `fold/_fold.py:54–64` `get_fold_axis_orientation` | `t1`, `T1` | Use `t1` and not `∇f1`. This is the important change for folds. |
| `fold/_foldframe.py:71–77` `calculate_fold_axis_rotation` | `t1`, `T1` | It projects `∇f1` now. It can use `t1` directly. |
| `fold/_foldframe.py:142, 206`, `fold/_fold.py:96` | `n0`, `T0` | Only if coordinate 0 gets a separate `T0`: direction from `f0`, value from `T0`. |
| `loop_interpolation/_fold_event.py:73–82, 119` | `t1`, `T1` | This is a copy of `_fold.py`. Make the same change. |
| `_structural_frame.py:157–158` `evaluate_gradient` | `t` | It uses `features[i].interpolator`. A direction feature has no interpolator, so this fails. Call the feature. |
| `_cross_product_geological_feature.py:46` | `t2` | Normalise the inputs and the result. The value is 0 if `value_feature` is not set. |
| `_projected_vector_feature.py` | `t` | Accept a heading function. Give NaN for a weak heading. |
| `builders/_structural_frame_builder.py:258–283` | – | Make `t`, add the distance rows, remove the orthogonality rows for `T1` and `T2`. Solve `T2` also (today the value is 0 without data). |
| `builders/_fault_builder.py:376` (pitch), `:744` `add_splay` | `t` | Use `fault_pitch` as the heading. Splay rows at lines 800 and 832 use the frame as a constraint. |
| `core/geological_model.py:1335, 1460, 1530` | decision | Public gradient output. See question 1 in section 5. |
| `fault/_fault_function_feature.py:87–107`, intrusions | `T` | Values only. The code does not change, but the numbers change. |

Also: `loopstructural-visualisation/_rotation_angle.py:84` uses `foldframe[1].min()` and `max()`, so the
new feature must have these methods.

### Native, branch `lachlan/feat/020-geological-history` (`8f6c0164`)

| Location in `packages/loop_model_core/src/` | Change |
|---|---|
| `fault/restore.rs:47, 53` `FaultChain::apply` | `f.frame[1].gradient(q)` must be `t(q)`: the normalised gradient of `frame[0]` and the heading. |
| `fault/gradient.rs` | Tip gradient: keep the true `∇T`. |
| `model/fold.rs:132–146` `deformed_orientation` | Use `t1` and not the gradient of `f1`. |
| `model/constraints.rs:30–66` `orthogonal_rows` | Add distance rows with a right side that is not zero. |
| `load.rs`, `save.rs`, `_frame_persistence.py`, `_native_faults.py` | Store the heading. This changes the file format. |

I read the native code. I did not build or run it.

The current work on slip integration recommends steps that stop at cell faces. This is also correct for
`t`, because `t` from an FDI `f0` jumps at cell faces.

### Defects found in the library (not corrected)

1. **The target `B` has three meanings.** `add_gradient_orthogonal_constraints` with `B = 1` and a
   vector of length 2 gives `dT/dz` of 2.0 (FDI), 1.0 (P1) and 0.5 (P2). With unit vectors all agree.
2. FDI and P1 normalise the `vectors` argument **in place**, so the array of the caller changes.
3. The row weight of P1 includes the element volume, so it changes with the length unit: 0.39 at scale 1
   and 3.9e8 at scale 1000.
4. From a code reading: `solver="native"` refuses rows with `B ≠ 0`. Distance rows need an extension.

Items 1 and 4 are necessary before a production version. The scripts use unit vectors and their own row
scale, so these defects do not change the results.

## 5. Questions that need your decision

1. **Interface.** Does `evaluate_gradient` of coordinate 1 give `t`, or do you want a new
   `evaluate_direction`? I recommend `evaluate_direction`, with `evaluate_gradient` as the true `∇T`.
   More lines change, but the tip gradient and the users of the public API stay correct.
2. **Fault heading.** Is one constant pitch on each fault sufficient, or must the pitch change on the
   fault? I recommend a constant pitch first.
3. **Fold `Σ`.** Who selects the hinge surface: the user, or the code from the data? Automatic selection
   was not tested.
4. **`λ`.** Is it always 1 (model units), or is it estimated? I recommend 1 for new data, and an estimate
   only for old data sets with arbitrary values.
5. **Conflicts.** If data and path length disagree: give a warning, or stop? I recommend a warning with a
   table. Then the user can move `Σ`, change `λ` or remove the datum.
6. **No connection to `Σ`.** Must `T` be NaN, or extrapolated with a flag? I recommend extrapolated with a
   flag, because a NaN in a fault frame stops the movement of the point.
7. **Coordinate 0.** Which frames get a separate `T0`? I recommend fold frames only, and only if `f0` fits
   stratigraphic values.
8. **Shape of `f0` for curved faults.** This is the largest remaining error. Do you want a separate task
   for it?

## 6. Commands

Run from the root of the worktree, with `loop_interpolation` and `loop_common` of this branch on the path:

```powershell
$env:PYTHONPATH = "$PWD;$PWD/packages/loop_interpolation/src;$PWD/packages/loop_common/src"
```

```powershell
python -m scripts.validation.direction_distance all
```

```powershell
python -m scripts.validation.direction_distance.prediction
```

```powershell
python -m scripts.validation.direction_distance.figures
```

To run one experiment, replace `all` with its name:

| Name | Section | Name | Section |
|---|---|---|---|
| `directions`, `core` | 2.1 | `coordinate0` | 2.5 |
| `methods`, `weights`, `jumps`, `cost` | 2.2 | `same_data`, `baseline` | 3.1 |
| `starts`, `loops` | 2.3 | `faults` | 3.3, 3.4 |
| `conflicts`, `scale` | 2.4 | `prediction` (own command) | 1 |

`prediction` takes approximately 10 minutes and `cost` 7 minutes. Each result is in
`results/<name>.csv`. Except in `cost`, the prototype solves with a sparse LU, so there is no solver error
in the results. `same_data`, `baseline` and `faults` use the standard `cg` solver for the frame of today.

### Scope of the test cases

- All cases are analytic, in boxes of 12 to 20 units. The rows use world points and unit vectors, as
  spec 005 requires.
- Not tested: a full folded model (with a fitted rotation profile), splays, faulted frames, real data and
  the native solver.
