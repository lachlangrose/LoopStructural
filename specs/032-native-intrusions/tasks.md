# Tasks: Intrusions in the Rust engine

**Input**: `specs/032-native-intrusions/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 016 to 028 built (branch `feat/032-native-intrusions` from `feat/028-engine-python-object-cli`); spec 031 built for T017 and T018

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 11. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/032-native-intrusions` in the worktree
  `/Users/lgrose/dev/LoopStructural-rs-032`.
- Build commands: in `packages/loop_model_core`: `cargo check --all-targets`,
  `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
  From the repository root: `pytest`, `ruff check LoopStructural packages`.
- The rule is "no new failure" against the base that T001 records.
- Open points OP1 to OP7 use the defaults of `plan.md`. T017 and T018 wait
  for spec 031 (OP6). T021 needs them, so the spec closes after spec 031 is
  built. Waves 1 to 8 can run now.

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/032-native-intrusions/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` lists the pass and fail count of `cargo test --release` in `packages/loop_model_core` and of `pytest`, with the names of the failing tests and the commit.
  - Context: run in `/Users/lgrose/dev/LoopStructural-rs-032`. One cargo command at a time. Record, do not fix. The later rule is "no new failure" against this file.

## Phase 2: Foundation

- [x] T002 [Found] [M] Add the recipe types of plan D1 and an arm for them in each match, with no new behaviour.
  - Files: `packages/loop_model_core/src/history/mod.rs`, `packages/loop_model_core/src/recipe.rs`, `packages/loop_model_core/src/history/resolve.rs`, `packages/loop_model_core/src/history_edit.rs`, `packages/loop_model_core/src/relations.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/observations.rs`, `packages/loop_model_core/tests/history_edit.rs`, `packages/loop_model_core/tests/history_read.rs`, `packages/loop_model_core/tests/history_relations.rs`, `packages/loop_model_core/tests/relations.rs`, `packages/loop_model_core/tests/observations.rs`, `packages/loop_model_core/src/convert.rs`, `packages/loop_model_core/src/definition.rs`, `packages/loop_model_core/src/edit.rs`, `packages/loop_model_core/src/impact.rs`, `packages/loop_model_core/src/instructions/fold.rs` (the last five added 2026-12-20 by the orchestrator: each has a `match` on `Feature`)
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release` in `packages/loop_model_core` gives no new failure against `baseline.md`, and a recipe `{kind: intrusion, name: x}` still loads as a placeholder.
  - Context: rename `IntrusionPlaceholder { name }` (`history/mod.rs:255`) to `IntrusionEvent { name: String, feature: Option<String>, id: Option<i64>, colour: Option<Colour>, data_source: Option<DataSource>, truncates: Option<Vec<String>> }`, serde `deny_unknown_fields`, each `Option` with `skip_serializing_if = "Option::is_none"`. `HistoryEvent::Intrusion(IntrusionEvent)`. Add `UnitDataKind::Contact` and `UnitDataKind::Outside`; `parse_kind` and `kind_name` in `observations.rs` map `"contact"` and `"outside"`. In `recipe.rs` add `Feature::Intrusion(Box<IntrusionEntry>)` with `IntrusionEntry { name, host: String, direction: [f64; 3], shape: IntrusionShape, faults: Option<Vec<String>>, cut_by: Option<Vec<CutEntry>>, screening: Option<f64>, anisotropy: Option<[f64; 3]>, settings: Option<ScalarSettings> }` and `IntrusionShape` (`#[serde(tag = "type", rename_all = "snake_case")]`): `Tabular { centre: [f64; 3], length: f64, width: f64, thickness: f64 }`, `Ellipsoid { centre: [f64; 3], radii: [f64; 3] }`. `Feature::name` returns `name`. In each `match` on `Feature`, an intrusion acts as not buildable for now (treat it as the blocked or unsupported case that exists). Doc comments on each item (`///`).

- [x] T003 [P] [Found] [M] Write the module `intrusion.rs` (plan D4, D5) with its unit tests.
  - Files: `packages/loop_model_core/src/intrusion.rs`, `packages/loop_model_core/src/lib.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release intrusion::` in `packages/loop_model_core` passes, with the tests written and failing before the bodies.
  - Context: `pub(crate) mod intrusion;` in `lib.rs`. Types: `NodeFrame { e: [Vec<[f64; 3]>; 3], filled: usize }`, `CentreFrame { centre: [f64; 3], e: [[f64; 3]; 3], host_value: f64, host_norm: f64 }`. Functions: `node_frame(grads: &[[f64; 3]], nodes: &[[f64; 3]], direction: [f64; 3]) -> Result<NodeFrame, String>`; `centre_frame(value: f64, grad: [f64; 3], centre: [f64; 3], direction: [f64; 3]) -> Result<CentreFrame, String>`; `coords(cf: &CentreFrame, p: [f64; 3], host_value: f64) -> [f64; 3]`; `shape_value(shape: &crate::recipe::IntrusionShape, c: [f64; 3]) -> f64`; `shape_gradient(shape, cf, p, host_value_at: impl Fn([f64;3]) -> f64, step: f64) -> [f64; 3]` (central difference). Frame: `e0 = g/|g|`, `e1 = d - (d.e0)e0` normalised, `e2 = e0 x e1`. Bad node: `g` not finite, `|g| < 1e-12`, or `|e1| < 1e-6 |d|` before normalisation; it takes the frame of the nearest good node (Euclidean, brute force); all bad: `Err`. `coords`: `c0 = (h - host_value)/host_norm`, `c1 = (p - centre).e1`, `c2 = (p - centre).e2`; add the comment `// shortcut: coordinates 1 and 2 are straight at the centre, upgrade when sills in folded hosts need it`. Tabular with `L = length/2, W = width/2, T = thickness/2, rho = sqrt((c1/L)^2 + (c2/W)^2)`: `max(|c0| - T, (rho - 1) * min(L, W))`. Ellipsoid radii `a, b, c`: `(sqrt((c0/a)^2 + (c1/b)^2 + (c2/c)^2) - 1) * min(a, b, c)`. Tests: sign at the centre and just outside each face; `|value| <= 1e-9` on the margin; one filled node; all nodes bad gives `Err`. `IntrusionShape` is the recipe type of T002 (`crate::recipe::IntrusionShape`).

## Phase 3: User story 1 — a tabular intrusion from contact points (P1)

- [x] T004 [P] [US1] [M] Test: load checks and rows of an intrusion (FR-005, FR-009, FR-018, plan D2, D3, edge cases).
  - Files: `packages/loop_model_core/tests/intrusion_load.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release --test intrusion_load` compiles and fails before T005 and T006.
  - Context: build recipes as JSON text (see `tests/history_relations.rs` for the pattern). Cases, each an error that names the intrusion and the item: event `feature` not declared; host younger than the event; host unknown; `direction` `[0,0,0]`; `thickness` `0`; `radii` with `-1`; `interpolatortype: PLI` (the existing unsupported-method error, names `PLI`); `screening: -1`; a `contact` row on a unit that is not an intrusion unit (names the row and the unit); no `contact` row. Rows: `contact` gives a value row `v = 0`; `inside` an inequality row `[-D, 0]`; `outside` `[0, D]` (`D` = box diagonal); `orientation` a normal row; a table with column `intrusion_side` gives one warning that names the column. A recipe with only `{kind: intrusion, name: x}` still gives `not_built_events` with `x`.

- [x] T005 [US1] [M] Load checks of plan D2.
  - Files: `packages/loop_model_core/src/history/resolve.rs`, `packages/loop_model_core/src/instructions/settings.rs`
  - Needs: T004
  - Wave: 4
  - Done when: the check cases of `cargo test --release --test intrusion_load` pass.
  - Context: host rule: a group function whose units are all before the event in the history, or a fault event before it. FDI only: `settings.interpolatortype` is `None` or `FDI`, else the existing unsupported-method error of the settings check, with the intrusion name and the method. Values finite and above 0 for shape sizes; `screening >= 0`; `anisotropy` each `>= 0`; `|direction| > 1e-12`.

- [x] T006 [P] [US1] [M] Rows of plan D3.
  - Files: `packages/loop_model_core/src/observations.rs`, `packages/loop_model_core/src/definition.rs` (added 2026-12-20: the load path calls the row check and reads the table of an intrusion event)
  - Needs: T004
  - Wave: 4
  - Done when: the row cases of `cargo test --release --test intrusion_load` pass.
  - Context: table of plan D3: `contact` → value `x y z 0 w`; `inside` → inequality `x y z -D 0`; `outside` → inequality `x y z 0 D`; `orientation` → normal `x y z nx ny nz w`; other kinds excluded with reason "not a kind of an intrusion unit". `D` = diagonal of the bounding box (no infinite bound: spec 017 D3 rejects it). One warning for the columns `intrusion_contact_type`, `intrusion_side`, `intrusion_anisotropy`. The unit of the rows is the intrusion event `name`. Note (orchestrator, 2026-12-20): the row tests of `tests/intrusion_load.rs` read the rows through `Model::instructions(<feature>).data`, which works only after T008 makes the intrusion job; so in wave 4 the row tests can still fail with `UnsupportedEvents`, and the orchestrator checks them again after T008. The `intrusion_side` warning test must pass in wave 4.

- [x] T007 [P] [US1] [M] Test: build of a tabular sill (scenarios 1, 3, 4, 9, 10, 12; SC-001, SC-002, SC-004).
  - Files: `packages/loop_model_core/tests/intrusion.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release --test intrusion` compiles and fails before T008.
  - Context: box `[0,1000]^3`, `nsteps [40,40,40]` (cell 25 m), flat foliation with normal `+z`. Sill: `tabular`, centre `(500,500,500)`, length 600, width 400, thickness 50, direction `(1,0,0)`, host = the foliation; 200 `contact` rows on the margin (`shape_value = 0`), 20 `inside`, 20 `outside`. Checks: mean `|f|` at contacts `<= 2.5` (SC-001); the 0 isosurface from the spec 027 surface code has 0 boundary edges farther than 25 m from the box faces (SC-002); gradient finite at 10 000 random points (SC-004); inside `< 0`, outside `> 0`; report `largest_contact_misfit` equals the largest `|f|` at contacts; the intrusion is not in `not_built_events`; thickness along `z` at the centre `50 +- 2.5`. A case with 1,000,000 contact rows is `#[ignore]` and checks the row count of the job.

- [x] T008 [US1] [M] Build of an intrusion job (plan D6).
  - Files: `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/report_json.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/observations.rs` (added 2026-12-20: remove the `#[allow(dead_code)]` of `intrusion_rows` and `IntrusionRows` when they get a caller), `packages/loop_model_core/src/intrusion.rs` (only if a signature must change), `packages/loop_model_core/src/recipe.rs` (`build_needs`), `packages/loop_model_core/src/instructions/fold.rs`, `packages/loop_model_core/src/instructions/fault.rs` and the `Job` literals in `packages/loop_model_core/tests/common/mod.rs`, `packages/loop_model_core/tests/fold_build.rs`, `packages/loop_model_core/tests/golden_pli.rs`, `packages/loop_model_core/tests/model_build.rs`, `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/test_interpolator.rs` (`intrusion: None`), and the `nelements` of the intrusion in `packages/loop_model_core/tests/intrusion.rs`, `packages/loop_model_core/tests/intrusion_cut.rs`, `packages/loop_model_core/tests/intrusion_load.rs` (all added 2026-12-20 by the orchestrator)
  - Needs: T003, T005, T006, T007
  - Wave: 5
  - Done when: `cargo test --release --test intrusion` passes, except the cut and unit checks that T010 covers, and no new failure against `baseline.md`.
  - Context: add `pub intrusion: Option<IntrusionJob>` to `Job`, `IntrusionJob { host: usize, direction: [f64; 3], shape: IntrusionShape, anisotropy: [f64; 3] }`. One FDI grid job as a foliation; `inputs.ridge_factor = Some(screening)`; start defaults `screening = 0.05`, `anisotropy = [0.1, 1.0, 1.0]` as `const INTRUSION_SCREENING` and `const INTRUSION_ANISOTROPY` in `instructions/mod.rs`. Before the solve: host value and gradient at grid nodes and centre → `node_frame`, `centre_frame`; for each row `s = shape_value(coords(p))`: value `v -= s`, inequality bounds `-= s`, normal `n := |grad s| n_unit - grad s`; push `(e_k local, anisotropy[k])` to `inputs.directional`, k = 0..2. After the solve: node value `+= shape_value(coords(node))`. Add `contact_misfit: Option<f64>` to `BuildReport` and `"largest_contact_misfit"` to the report JSON; warning with the count when `filled > 0`. An event with `feature` is not in `not_built_events`.

- [x] T009 [P] [US1] [M] Test: cut, unit, faults, domain list and impact (scenarios 2, 7, 8, 11; FR-010, FR-011, FR-012, FR-021).
  - Files: `packages/loop_model_core/tests/intrusion_cut.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release --test intrusion_cut` compiles and fails before T010 and T011.
  - Context: same sill as `tests/intrusion.rs`. Checks: the foliation has no value at the centre; the unit id at the centre is the intrusion id; outside the intrusion the unit is the foliation unit; an older fault through `x = 500` has no value and no displacement inside; with `truncates: []` the fault keeps its value; a younger fault (100 m, through `x = 600`) moves the contacts on both sides within 2.5 m; a domain fault list that names the intrusion loads; an edit of a contact row solves only the intrusion (impact report), an edit of the host solves the host and the intrusion; the block model of spec 027 has the intrusion id at cell centres with `f < 0`.

- [x] T010 [US1] [M] Cut, unit and faults of plan D7.
  - Files: `packages/loop_model_core/src/history/resolve.rs`, `packages/loop_model_core/src/model/mod.rs`, `packages/loop_model_core/src/model/eval.rs` (the last two added 2026-12-20 for the OP5 answer), `packages/loop_model_core/src/groups.rs`, `packages/loop_model_core/tests/model_eval.rs`, `packages/loop_model_core/tests/unit_lookup.rs` (added 2026-12-20: literals of `Group` and `HistoryGroup` get `top_closed`), `packages/loop_model_core/src/recipe.rs` (build order: the cut of an intrusion on its host side is not a build need), `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/src/instructions/mod.rs` (an intrusion is a valid cut source), `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/intrusion.rs` (fix round for the younger-fault case), `packages/loop_model_core/src/extents.rs` (end review fix: the cuts of an intrusion become its regions) and one new test in `packages/loop_model_core/tests/intrusion_cut.rs` (the intrusion unit in the surfaces and the block model, FR-013) (added 2026-12-20)
  - Needs: T008, T009
  - Wave: 6
  - Done when: the cut, unit and fault cases of `cargo test --release --test intrusion_cut` pass.
  - Context: an intrusion event with `feature` at history position `pos` acts as an erode contact: each group whose last unit is before `pos` and on the path of `pos`, and each fault event before `pos` (or only the faults of `truncates`), gets `CutEntry { feature: <intrusion feature>, keep: Keep::Above, value: 0.0 }`. The feature gets the faults list of a feature at `pos`. New `Group { ids: [id], boundaries: [f64::NEG_INFINITY, 0.0], .. }` at `pos`; OP5 answer (plan "Answers"): the feature gets NO cut by itself; add `top_closed: bool` to `Group` (serde default false, so saved models and other groups do not change), and the unit lookup gives no unit of a closed group for `v >= boundaries[top]`; the intrusion group has `top_closed: true`. If `Group` is built or written in other files, report them. See the erode code at `history/resolve.rs:1660-1705`.

- [x] T011 [P] [US1] [M] Impact of plan D8.
  - Files: `packages/loop_model_core/src/impact.rs`, `packages/loop_model_core/src/edit.rs` (added 2026-12-20: a row edit of the intrusion unit gives a new solve of the intrusion feature), the impact assertions in `packages/loop_model_core/tests/intrusion_cut.rs` (added 2026-12-20: an older feature cut by the intrusion gets `ExtentOnly`, plan D8)
  - Needs: T008, T009
  - Wave: 6
  - Done when: the impact cases of `cargo test --release --test intrusion_cut` pass.
  - Context: an edit of the host solves the intrusion again. An edit of the intrusion rows, shape, direction or weights solves only the intrusion. The cut of the older features changes only their regions (no solve, spec 016). See `propagate` and `feature_effect` in `impact.rs`.

## Phase 4: User story 2 — pluton, dyke, faulted intrusion (P2)

- [x] T012 [US2] [M] Test and fix: ellipsoid, dyke on a fault, faulted intrusion (story 2 scenarios 1 to 3).
  - Files: `packages/loop_model_core/tests/intrusion_story2.rs`
  - Needs: T010, T011
  - Wave: 7
  - Done when: `cargo test --release --test intrusion_story2` passes.
  - Context: box and grid as `tests/intrusion.rs`. Ellipsoid centre `(500,500,500)`, radii `[150,300,200]`: SC-001 (`<= 2.5`) and SC-002. Dyke: host = a fault with normal `+x` through `x = 500`, tabular, thickness 30: the gradient of the intrusion at the centre is parallel to `x` within 5 degrees. Faulted: as the `tests/intrusion_cut.rs` younger fault case. If a case fails because of the engine code, report it; do not change files outside `Files`.

## Phase 5: Default weights

- [x] T013 [US1] [M] Measure the default weights (plan D10, OP4).
  - Files: `specs/032-native-intrusions/measurements.md`, `packages/loop_model_core/tests/intrusion_weights.rs`
  - Needs: T012
  - Wave: 8
  - Done when: `measurements.md` has the scan table and the chosen values, from `cargo test --release --test intrusion_weights -- --ignored --nocapture`.
  - Context: an `#[ignore]` test prints, for the sill, the ellipsoid and a sparse sill (20 contact rows): mean `|f|` at contacts and the count of open edges, for `screening` in `{0.005, 0.01, 0.02, 0.05, 0.1, 0.2}` and anisotropy across in `{0.01, 0.1, 1}` (along = 1). Choose the smallest screening that gives SC-001 and SC-002 in all three cases. Record the machine, commit and date.

- [x] T014 [US1] [S] Set the measured default weights.
  - Files: `packages/loop_model_core/src/instructions/mod.rs`
  - Needs: T013
  - Wave: 9
  - Done when: `cargo test --release --test intrusion` passes with the new values.
  - Context: change `const INTRUSION_SCREENING: f64` and `const INTRUSION_ANISOTROPY: [f64; 3]` to the values in `specs/032-native-intrusions/measurements.md` ("Chosen values"). Add a doc comment that names `measurements.md`.

## Phase 6: User story 3 — the recipe builder (P2)

- [ ] T015 [US3] [M] Test: `create_and_add_intrusion` on the spec 031 builder (story 3 scenarios 1 and 2; SC-005).
  - Files: `tests/unit/model_core/test_builder_intrusion.py`
  - Needs: T010
  - Wave: 7
  - Blocked by: spec 031
  - Done when: `pytest tests/unit/model_core/test_builder_intrusion.py` fails before T016.
  - Context: the builder model of the `tests/intrusion.rs` sill equals the model from the same recipe mapping (difference 0 at 1000 points). Each of `intrusion_frame_name`, `intrusion_frame_parameters`, `intrusion_lateral_extent_model`, `intrusion_vertical_extent_model`, `geometric_scaling_parameters` gives the spec 031 error that names the argument. Use the test folder that spec 031 uses, if it differs.

- [ ] T016 [US3] [M] The builder method `create_and_add_intrusion` (plan D11).
  - Files: `packages/loop_model_core_py/`
  - Needs: T015
  - Wave: 8
  - Blocked by: spec 031
  - Done when: `pytest tests/unit/model_core/test_builder_intrusion.py` passes.
  - Context: `create_and_add_intrusion(self, name, host, direction, shape, *, feature_name=None, colour=None, id=None, data=None, faults=None, truncates=None, screening=None, anisotropy=None, **settings)`. `shape` is a mapping in recipe form. Feature name default `name + "_feature"`. Adds the feature and the event in call order. Numpy docstring and type hints (constitution). Put it in the builder module of spec 031.

- [ ] T017 [US3] [M] The v2 gallery example of a sill (FR-016).
  - Files: `examples/`
  - Needs: T016
  - Wave: 9
  - Blocked by: spec 031
  - Done when: the spec 031 test that runs each v2 example passes with the new example.
  - Context: one example in the v2 folder of spec 031: a layered model and a sill from `LoopStructural.datasets.load_tabular_intrusion` rows, with the roof and floor rows as `contact` rows. Show the intrusion surface and the block model.

## Phase 7: Finish

- [x] T018 [Finish] [M] No new failure on the full suite (SC-003, FR-017).
  - Files: `specs/032-native-intrusions/verification.md`
  - Needs: T014, T012
  - Wave: 10
  - Done when: `verification.md` shows `cargo test --release` and `pytest` with no new failure against `baseline.md`, and the Python intrusion tests in `tests/unit/modelling/intrusions/` pass.
  - Context: one cargo command at a time. Also run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` in `packages/loop_model_core`.

- [x] T019 [P] [Finish] [M] Documents: ROADMAP Stage 6, the spec text of FR-008, the index.
  - Files: `ROADMAP.md`, `specs/README.md`, `specs/032-native-intrusions/spec.md`
  - Needs: T014
  - Wave: 10
  - Done when: `ROADMAP.md` Stage 6 names spec 032, and `spec.md` FR-008 says "FDI MUST accept a screening weight; the default of the other features does not change".
  - Context: ROADMAP Stage 6 line: engine intrusions (spec 032) replace Phase D of `INTRUSIONS.md` on the engine path; the Python path does not change. FR-008 change follows plan OP1 (the screening weight is the existing FDI `ridge_factor`). Index row: status "built" with the branch.

- [x] T020 [P] [Finish] [S] Spec 020 note: the intrusion event is built, and two observation kinds.
  - Files: `specs/020-geological-history/spec.md`
  - Needs: T014
  - Wave: 10
  - Done when: spec 020 has an "[Amended by spec 032 ...]" note under FR-007 and FR-018, and under story 2 scenario 7.
  - Context: use the form of the spec 026 notes in that file: `[Amended by spec 032 (cascade), 2026-12-20: ...]`. FR-007: kinds `contact` and `outside` exist for intrusion units only. FR-018 and scenario 7: an intrusion event with a declared feature is built; a placeholder (no feature) is still not built.

- [ ] T021 [Finish] [M] Final checks.
  - Files: `specs/032-native-intrusions/verification.md`
  - Needs: T017, T018, T019, T020
  - Wave: 11
  - Done when: `verification.md` lists each FR and SC with its test or evidence, and `python -I ~/.claude/skills/_shared/scripts/tasks_lint.py check specs/032-native-intrusions/tasks.md` passes.
  - Context: one row for each of FR-001 to FR-021 and SC-001 to SC-006. SC-006: record the build time of the sill case.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002 | 0 | 1 |
| 3 | T003, T004, T007, T009 | 0 | 4 |
| 4 | T005, T006 | 0 | 2 |
| 5 | T008 | 0 | 1 |
| 6 | T010, T011 | 0 | 2 |
| 7 | T012, T015 | 0 | 2 |
| 8 | T013, T016 | 0 | 2 |
| 9 | T014, T017 | 1 | 1 |
| 10 | T018, T019, T020 | 1 | 2 |
| 11 | T021 | 0 | 1 |

## Critical path

T001 -> T002 -> T004 -> T005 -> T008 -> T010 -> T012 -> T013 -> T014 -> T018 -> T021

## Dependencies

- T001 (base) → T002 (recipe types) → the tests T004, T007, T009 and the
  module T003 run side by side.
- Story 1: T004 → T005, T006 → T008 (build) → T010 (cuts), T011 (impact).
- Story 2: T012 after story 1. Weights: T013 → T014.
- Story 3: T015 → T016 → T017, all blocked until spec 031 is built.
- Finish: T018, T019, T020 after T014; T021 after all, so the spec closes
  after story 3.
