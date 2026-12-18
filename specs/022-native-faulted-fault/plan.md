# Implementation plan: Build faulted faults in the Rust engine

**Feature**: `022-native-faulted-fault` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

Specs 013 to 020 and 019 are built on the branch `feat/019-native-fault`. Spec
021 is planned and tasked, not built. This plan is made against the code of
`feat/019-native-fault` (worktree on `docs/021-028-specs`) and against the
Handover of the 021 plan. The build branch is
`feat/022-native-faulted-fault`, made from `feat/021-native-mesh-fault-frames`
after spec 021 is built.

These names come from spec 021 and are not in the code yet:
`SharedSettings`, `CheckedSettings`, `check_shared`, `solve_settings`
(`instructions/settings.rs`); `FrameOrthogonality`, `MeshFrame`, `mesh_frame`,
`frame_pairs`, `element_samples` (`instructions/frame.rs`);
`fault_support(.., order)`; `Fault::frame: [SupportField; 3]`;
`install_member`; `Model::evaluate_fault_frame`; `UpdateReport::build_seconds`.
This plan uses them with the recommended defaults of the 021 open points
(OP1 to OP4 of 021).

The spec has no open `[NEEDS CLARIFICATION]` item. The decisions of the spec
(Clarifications, 2026-12-10) are not open points here:

- A fault of the closure that an explicit list does not name restores the
  feature, with a warning (FR-022, FR-023). The `faults` list of a faulted
  fault gives no warning.
- FDI, PLI and P2 can build a faulted fault. The Python parity uses FDI
  (FR-008).
- An older fault that displaces a younger one is an error. Two faults of one
  level are accepted (FR-009). This spec builds the check (cascade decision:
  spec 020 is built and has a note only).
- The reference set: `cutting_faults` with a version 3 recipe from its Python
  build, and one new analytic case with 2 crossing faults and a foliation
  (SC-001).
- Spec 023 builds abutting faults, spec 024 splays. This spec keeps them
  blocked (FR-017).

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | FR-004 says "the support of a faulted fault MUST include the data after the restore, as in Python". A read of the Python code does not show this growth. The fault support comes from `FaultBuilder.update_geometry`, which takes the geometry points **before** the restore (`_fault_builder.py:522, 636, 691, 732`). `check_interpolation_geometry` grows a support with restored points only when the build has the keyword `domain`, and only `_model_feature_factory.py:122` (foliations) sets it. The spec Risks say: "No run has confirmed it." | Copy Python as a run shows it. T005 records the Python support of each faulted fault and compares it with the support of the same fault with no `faults` list. If the 2 supports are equal (expected), the engine uses the support of spec 019 and spec 021 with no change: the geometry points before the restore. A restored data row outside the support is then handled as for any row outside a support (the rule of spec 017). If Python grows the support, T005 records the rule, and T010 adds it in `fault_instructions` (the `faults` parameter of D4 gives the chain for this). Record the result in "Answers". | T010 (the default applies; no task waits) |
| OP2 | The closure (D2) adds faults that the list does not name. Spec 020 FR-016 says "the stated relations, then the order of the history". The list of a free feature has its own order (spec 019: "the order of its `faults` list"), and Python appends the added faults in the order that it finds them (`with_cutters`, a breadth-first search), then puts each displacing fault before the faults that it displaces (`cutters_first`). Which tie-break applies among faults with no relation between them? | A stable topological sort. The faults of the list keep their list order. The added faults come after them, the larger history position first (the spec 020 rule). Then each fault moves before each fault that it displaces, abuts or splays from. For a group function the list is already in the spec 020 order, so the result is the spec 020 order. For a free feature with no added fault, the result is its list order (no change from spec 019). The order differs from Python only for 2 added faults with no relation between them. No case of the reference set has this. Record it in the limits. | T008 (the default applies) |
| OP3 | A displacing fault with displacement 0 is not in the restore order of a feature (spec 019 D8, Python `INACTIVEFAULT`). Is a fault that displaces it still in the closure? Example: C displaces B, B displaces A, B has displacement 0. | Yes. The closure goes through each fault of the chain. Then the caller removes each fault with displacement 0 from the order. So C restores the data of A, and B moves nothing (spec edge case "a displacing fault with zero displacement"). T005 records what Python does for this case on the analytic case (B displacement 0). If Python differs, record it in "Answers" and change T008 before it starts. | T008 (the default applies) |

## Answers

<!-- The maintainer writes the answers to OP1 to OP3 here. -->

Recorded by the orchestrator on 2026-12-15 from the T005 result. All 3 defaults
apply. No task changes.

- OP1: the default applies. Python does not grow the support of a faulted fault.
  `support` equals `support_unfaulted` for `fault_1` (`cutting_faults`) and
  `fault_a` (`an_crossing_faults`). The numbers come from the model loaded again
  from its version 2 recipe (`reload_model`): `build_model("cutting_faults")`
  gives a different support than its reloaded recipe, for a reason that is not
  the `faults` list (a control reload with the list kept gives the reloaded
  support).
- OP2: the default applies (no Python fact needed). No case of the reference
  set has 2 added faults with no relation.
- OP3: the default applies. With `fault_b` displacement 0 (`zero_b/`), Python
  `order` of `fault_a` is `[]`, and the restored rows equal the raw rows. The
  closure keeps `fault_b`, and the caller removes it from the chain indices, so
  the engine order is `[]` too. Limit: for a chain C, B, A with B displacement 0,
  Python drops B from the list of A when it makes A (T005 saw this for `zero_b`),
  so Python probably does not follow B to C (not run). The engine restores A
  through C. No reference case has this chain.
- SC-012 domain fault test (T009, decided by the orchestrator in wave 5 from the
  spec text): a recipe cannot name a domain fault in the `faults` list of a fault
  (the loader refuses it: "'d' is not a fault of the recipe"). So
  `s3_a_domain_fault_stays_blocked` puts the domain fault `d` in the crossing
  model as an extra feature, and shows that `d` stays blocked while the faulted
  fault A builds. The first version passed only because a helper overwrote the
  list of A and the old rule blocked A for its `faults` list.
- OP2 order (manager decision A, wave 6): keep D2 as T008 built it. Faults
  that a fault's list names keep their list order (Python parity); the position
  rule applies only to faults that the closure adds. The T012 test
  `s4_two_displacing_faults_of_one_level_put_the_later_event_first` changes to
  the added-fault case (A.faults=[C], C.faults=[B1,B2], B1 and B2 on one level),
  with the expected cutter order of A taken from a Python build of the same
  recipe. A second test asserts [B1, B2] for the named-list case.
- Closure order (manager decision on question 3, wave 6, approved file-scope
  exception): Python (`utils/_fault_block.py` `with_cutters`, `cutters_first`)
  gives [B1, B2, C] for A.faults=[C], C.faults=[B1,B2]. So `fault_closure`
  takes the faults that the closure adds in BFS discovery order (list order,
  then the list of each fault in its order), then the stable cutters-first sort.
  This replaces the position rule of D2 (and of the OP2 row above). The closure
  tests take each expected order from a Python build where possible. Open item
  for verification.md: spec 020 FR-016 ("the stated relations, then the order
  of the history") reads as a position tie-break, but the build follows the
  Python discovery order; the user decides a later alignment of the spec text.
- Spec 019 normal row (wave 6): `geometry_rows` writes the fallback coordinate
  0 normal row as `2/minor`; Python `_fault_builder.py` lines 610-612 writes
  `0.5/minor`. This is not a bug: it is difference 2 of spec 019 FR-002,
  accepted by the maintainer. A src change made 6 spec 019 goldens of
  `ex_advanced_1_map_with_faults` fail, so the src stays as it is (the change
  was reverted). The `cutting_faults` fixture has no normal data for fault_0
  and fault_1, so its Python references must follow the native-job convention:
  the fixture script multiplies the fallback normal row by 4 before it makes
  the jobs and the fields, as `tests/native/make_instruction_fixtures.py` does
  (`scaled_fallback_row`). Diagnosis: shared notes file
  `spec022_cutting_faults_diagnosis.md`.
- an_crossing_faults fixture (wave 6): the centre row of fault_a lay on the
  surface of fault_b, so solver noise chose the side and fault_a changed sign.
  The fixture moves the centre of fault_a off the plane of fault_b. Rule: no
  constraint row of a faulted fault lies within about 1 model unit of the
  surface of a fault in its restore order.
- SC-009 (wave 6): the crossing helpers of `tests/update_faulted_fault.rs` had
  the same centre-on-B error and reversed throw signs (the engine restore moves
  the positive side of a fault by +displacement along the slip). With both fixed,
  P2 is at most 0.249 from FDI (tolerance 0.8). The test is split: FDI and P2
  pass; the PLI test fails with NoConvergence on A__2 and is marked `[!]` for
  spec 029. Diagnosis: shared notes file `spec022_sc009_p2_diagnosis.md`.
- T005 also found: `_native_build.make_fault_jobs` accepts a faulted fault when
  `pending` holds the fault and its cutters (`jobs_from: native` in the 3 files);
  the converter puts the 2 faults of each case in one level; the Python restored
  rows come from the interpolator getters after `data_added = False` and
  `add_data_to_interpolator()`.
- Spec 021 test changed by spec 022 (manager decision, end of the build): the
  spec 021 test `s5_a_linked_mesh_fault_stays_blocked` (`tests/update_mesh_fault.rs`)
  asserted that a fault with a `faults` list stays blocked. FR-001 removes this
  rule. The test is now `s5_a_linked_mesh_fault_is_built_after_its_displacing_fault`:
  the 5 features build, `blocked` is empty, `fault_instructions("f")` is Ok, and
  the cutters of f include g. This is a file-scope exception; no src change.
- End review (major, fixed in `4c1fd193`): `Model::instructions` of a foliation
  now takes its order from the closure of the `faults` list, as `update` does
  (FR-005, FR-022). Test: `s4_the_instructions_of_a_foliation_use_the_closure`.

## Summary

Stage S1 adds the level check of FR-009 to the history check that runs at load
and at each edit. Stage S2 adds one function that gives the closure of a fault
list in the restore order. Stage S3 removes the blocked rule for a fault with a
`faults` list and gives the instructions of a faulted fault the chain order of
its closure. Stage S4 builds a faulted fault after its displacing faults, sets
the cutters of each fault and the restore order of each feature from the
closure, and gives the warning of FR-023. Stage S5 tests the edits and the
impact report. Stage S6 loads a faulted fault from the solved fields. Stage S7
makes the Python references and compares.

The fault kernel already restores a faulted fault (spec 007): it reads the frame
of a fault at the point restored through its `cutters`, and it moves a point
only by the displacement of that fault. So no new numerical code is necessary.
The new code is the closure (D2), the level check (D1), and the wiring of the
closure into the instructions, the build, the links and the load.

## Facts confirmed in the code

All paths are under `packages/loop_model_core/src/` unless the path has a
package name.

- `Fault::cutters` (`fault/mod.rs`) holds "the indices of the faults that cut
  this fault, in restore order". `FaultChain::frame_point` (`fault/restore.rs`)
  restores a point through the cutters that are not yet restored, and then
  reads the frame. `apply` moves a point only by the displacement of its own
  fault. `restore` skips a fault that is already restored and marks each fault
  done after it moves the point. A chain of more than 64 faults uses a heap copy
  of `restored`.
- `frame_point` restores only through `cutters`, not through the cutters of the
  cutters. So `Fault::cutters` must hold the whole closure in restore order, as
  Python `restore_through` does (`with_cutters`, then `cutters_first`).
- `FaultChain::displacement(fault, ..)` reads the frame with `restored` all
  false, so it already gives the displacement of A at the point restored
  through the cutters of A (FR-006, FR-024) when `cutters` is set.
- Each place that makes a `Fault` or a `FaultShell` sets `cutters: Vec::new()`:
  `instructions/fault.rs:916`, `load.rs:573`, `extents.rs:434` (test),
  `instructions/mod.rs:480` (test). `model/build.rs` copies the shell cutters
  into the `Fault`, and its orthogonality rows read the own member with the
  shell cutters.
- `blocked_features` (`instructions/mod.rs`) blocks a fault with a non-empty
  `faults` list, and each fault that a fault list names ("both ends of a link").
  It then blocks each feature whose list or cut source is blocked.
- `fault_instructions(def, fault, index)` (`instructions/fault.rs`) makes the
  geometry from `def.prepared_data(fault)` (the data before any restore), and
  gives 3 jobs with `order: Vec::new()` and `vector_order: Vec::new()`.
  `build_features` restores the job rows through `job.order` and rotates the
  vectors through `job.vector_order` (`model/build.rs`, `restore_data`), for a
  grid job and for a mesh job.
- `Model::build_native` (`api.rs`) keeps each fault that has a field, is not
  stale, not blocked and still in the recipe, in a new compacted chain. A fault
  that is not kept is built in the build order. A foliation gets the order of
  its `faults` list without the faults with displacement 0, and is built again
  if a fault of its list was built in this update.
- `link_faults` (`extents.rs`) sets `Feature::order` of each foliation from its
  list. It skips faults. It does not set `Fault::cutters`. The slot feature of a
  fault has `order: Vec::new()`.
- `Recipe::build_order` puts each fault of a `faults` list before the feature
  that has the list, also for a fault. A cycle gives `Recipe` "cycle of
  relations among ..." with the names of all features that the sort could not
  place.
- `resolve_history_keeping` (`history/resolve.rs`) runs at each load
  (`Definition::load`) and at each edit (`edit::apply`). `check_levels` refuses a
  fault that abuts or splays from a fault of a later level. It does not look at
  `faults`. `History::positions` maps each fault name to its index in
  `model.history`. `find_levels` gives the level of each structural event.
- `Model::edit` applies an edit to a copy of the definition. An error leaves the
  definition and the pending edits as they are (spec 016 FR-006).
  `Edit::AddRelationship(Relationship::FaultActs { target: <fault>, fault })`
  adds the name to the `faults` list of the fault in the source; the history
  resolve then runs.
- `impact::propagate` gives `NewSolve` to each target of a `FaultActs`
  relationship whose fault has any effect. So an edit of B (data, settings:
  `NewSolve`; displacement, profile, steps: `ExtentOnly`) gives A `NewSolve`,
  and then each user of A `NewSolve`. An edit of A gives B no effect.
- `model_from_fields` (`load.rs`) loads only a fault with no `regions`,
  `faults`, `abuts` and `splays`, then calls `link_faults` and `refresh_faults`.
- Python (`_geological_feature_builder.py`, `add_data_to_interpolator`)
  rotates the vectors fault by fault in the order
  `cutters_first(with_cutters(self.faults))`, and restores the points with
  `restore_fault_list`, each fault once. The fault frame builder gives the same
  fault list to its 3 builders (`_structural_frame_builder.py`, `add_fault`).
- `cutting_faults` (`tests/fault_evaluation/models.py`): 2 faults, 40 m
  displacement, `nelements` 3000, box `[0, 0, -1000]` to `[1000, 1000, 0]` with
  a local origin `[0, 0, 0]`; `fault_1` has `faults=[fault_0]`; 1 group
  `group_0`. Its manifest has no displacement references.
- Python `save_recipe` writes the `faults` list of each fault entry
  (`_recipe_writer.py:237`). The converter `examples/convert_recipe` makes a
  version 3 recipe from a version 2 recipe.

## Technical context

- Rust 2021. Crates `loop_model_core` (feature `recipe`),
  `loop_interpolation_core`, `loop_common_core`, `loop_model_core_py`.
- No new dependency. The recipe format, the history format and the
  `.fields.npz` format do not change. No Python production code changes.
- Layer rules (`packages/loop_common_core/tools/check_layers.py`) do not
  change.
- This repository has no cargo lock script. Run the commands of
  `.dev-tools/project.json` in the package folder, one cargo command at a time.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. The fixture script has a test in `tests/native/`. |
| Format: `black .` | Met for the new Python files. |
| Lint: `ruff check LoopStructural packages` | Met. No production Python changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the new Python scripts. |
| `ROADMAP.md` is the source of truth | Record the FR-009 decision, the FR-023 warning rule and the stage status (T018). |
| Independent, reversible stages | Met: S1 to S7 below. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | 1 Rust package changes (`loop_model_core`). Use one conventional commit scope. |
| Amendments by pull request | No amendment. |

## Design decisions

### Stage order

| Stage | Content | Test on its own | Needs |
|---|---|---|---|
| S1 | Level check of "displaces" (D1) | SC-008, SC-010, SC-015 | none |
| S2 | Closure of a fault list (D2) | closure table, SC-004 | none |
| S3 | Faulted fault not blocked; instructions with the closure order (D3, D4) | SC-012, FR-007, the changed spec 019 tests | S2 |
| S4 | Build and links (D5, D6) | US1, US2, SC-009, SC-013, SC-014 | S3 |
| S5 | Edits and impact (D7) | SC-005, SC-006 | S4 |
| S6 | Save and load (D8) | SC-007 | S4 |
| S7 | Python references (D9) | SC-001 to SC-003, SC-011 | S4 |

### D1. Level check of "displaces" (FR-009, FR-013; S1)

`history/resolve.rs`, `check_levels`. For each fault event at index `i` with
the declared fault `F`, and for each name `D` of `F.faults`:

- If `level_of[D] < level_of[F]` (D is in an earlier level, so D is older than
  F): `ModelError::Recipe { path: "model.history[i]", reason: "the fault 'D'
  displaces the fault 'F', which is in a later level" }`.
- Same level: no error. A name with no level (not a fault event): no error
  here; `Recipe::build_order` gives the spec 016 error for a name that is not a
  fault.

The order of the checks: the present abut and splay checks first, then the
displaces check, for each event in history order. The first error stops the
resolve. The doc comment of `check_levels` names the 3 relations.

Because `resolve_history_keeping` runs at each load and at each edit, the check
runs at both (FR-013). `Model::edit` works on a copy, so a refused edit changes
nothing. The cycle check of spec 020 does not change: a cycle of 3 stated
relations gives `Recipe` "cycle of relations among ..." from
`restore_order` (if the faults act on a group) or from `Recipe::build_order`.
Both texts name the 3 faults (SC-008).

### D2. Closure of a fault list (FR-005, FR-021, FR-022; S2; OP2, OP3)

New file `history/closure.rs`; `history/mod.rs` gets `pub(crate) mod closure;`.

```rust
/// The faults that restore a feature, in restore order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FaultClosure {
    /// The faults of the list and all faults of their chains, in restore order.
    /// Each fault is in the list one time.
    pub order: Vec<String>,
    /// The faults of `order` that the list does not name, in the order of `order`.
    pub added: Vec<String>,
}

/// Return the closure of `list` in restore order (spec 020 FR-016, plan OP2).
///
/// `positions` is `History::positions`. A name that is not a fault of `recipe` is
/// not followed. A cycle gives `ModelError::Recipe` with the path `model.features`
/// and the text "cycle of relations among <names>".
pub(crate) fn fault_closure(
    recipe: &Recipe,
    positions: &BTreeMap<String, usize>,
    list: &[String],
) -> Result<FaultClosure, ModelError>;
```

Steps:

1. `set` = the names of `list`, each one time, in list order.
2. Breadth-first: for each fault of `set` in order, append each name of its
   `FaultEntry::faults` that is a fault of the recipe and is not in `set`. So the
   closure goes through each fault, also through a fault with displacement 0
   (OP3).
3. Key of each fault: a list member at list index `k` has `(0, k)`; an added
   fault has `(1, usize::MAX - position)` (the larger history position first;
   no position: `(1, usize::MAX)`, then by name).
4. "a before b" if `a` is in `b.faults` (a displaces b), or `a` abuts `b`, or
   `a` splays from `b` (the edges of spec 020 `derive_relations`).
5. Stable topological sort: while faults are left, take the fault with the
   smallest key that has no left fault "before" it. If no fault can be taken:
   the cycle error with the left names, joined by ", ".
6. `added` = the faults of `order` that `list` does not name.

The function does not remove faults with displacement 0. Each caller removes
them from the chain indices, as spec 019 does (OP3).

Two facts follow from the rules. The tasks test both:

- The list of a group function is already in the spec 020 restore order, and the
  sort is stable, so the result is the derived list when `added` is empty.
- A group function with no `acts_on` gets each fault that is later in the
  history. A fault that displaces one of these faults is in the same level or a
  later level (D1), so it is later in the history too. So `added` is not empty
  only for an `acts_on` list, the list of a free feature, or the `faults` list of
  a fault. Thus the warning rule of FR-023 is "a foliation or a folded
  foliation with an added fault" (D6).

### D3. Blocked rule (FR-001, FR-017; S3)

`instructions/mod.rs`, `blocked_features`:

- A fault with a non-empty `faults` list is **not** blocked for this reason. The
  `own` condition of a fault is: `regions`, `abuts` or `splays` not empty.
- A fault that a `faults` list names is **not** blocked for this reason. The
  "both ends" rule keeps `abuts`, `splays` and `regions`.
- No change: domain faults, fold frames, other kinds, cuts whose source is not a
  foliation, and the propagation loop. So a fault whose list has a blocked fault
  is blocked, with each feature that depends on it (spec edge case "a displacing
  fault that is blocked"). A faulted fault that abuts or splays is blocked
  (FR-017).
- Change the doc comment: "A fault is blocked if it has `abuts`, `splays` or
  `regions`, ..."

Spec 019 tests that use a fault `faults` list to get a blocked fault change to
an `abuts` link (`{"abuts": [{"fault": "g", "side": 1}]}`) with the same
expectations. The test `s3_a_fault_with_a_link_is_blocked_...` removes the
`faults` row from its link list. Files: `tests/update_fault.rs`,
`tests/instructions.rs`, `tests/solved_fields.rs`, `tests/update_foliation.rs`,
`tests/unconformity.rs`. A test of these files that is about a faulted fault and
not about a blocked fault: invert its expectation, and say so in the task
result.

### D4. Instructions of a faulted fault (FR-003, FR-004, FR-007, FR-018, FR-019, FR-020; S3; OP1)

`instructions/fault.rs`:

```rust
/// `faults` is the chain and the chain indices of the closure of the `faults`
/// list of the fault, in restore order, without the faults with displacement 0.
/// With faults, the `order` and `vector_order` of each job and the `cutters` of
/// the shell are these indices. The geometry comes from the data before the
/// restore. The data rows stay raw: `build_features` restores them.
pub(crate) fn fault_instructions(
    def: &Definition,
    fault: &str,
    index: usize,
    faults: Option<(&FaultChain, &[usize])>,
) -> Result<(FaultInstructions, usize), ModelError>;
```

- Geometry (centre, normal, slip, strike, axes) and the added data rows: no
  change (FR-003). The added rows are in the job tables, so the build restores
  them too (FR-018), and rotates their vectors (FR-019).
- The 3 jobs (FDI and the mesh path of spec 021) get `order` and `vector_order`
  = the indices. `FaultShell::cutters` = the indices.
- The support: OP1 default, no change. The chain is not read. (If T005 shows a
  Python growth, T010 adds it here with the chain.)
- The `FaultInstructions` doc comment changes "the empty cutters" to "the
  cutters".

`api.rs`, `Model::fault_instructions(fault)`:

1. Blocked check (no change).
2. `list` = the `faults` list of the fault (`fault_list`).
3. `fault_closure(self.recipe(), &self.history().positions, &list)`.
4. For each name of `closure.order` whose recipe displacement is not 0: if the
   name is not in `self.fault_indices`, or is stale, give
   `ModelError::Instructions { feature: fault, reason: format!("fault {name} is
   not built; call update") }` (FR-007; the text of spec 019 OP4). Else collect
   its index.
5. `fault_instructions(&self.definition, fault, self.snapshot.chain.faults.len(),
   faults)` with `faults = Some((&self.snapshot.chain, &indices))` if the indices
   are not empty, else `None`.

### D5. Build of a faulted fault (FR-002, FR-006, FR-008, FR-024; S4)

`api.rs`, `build_native`:

1. **Kept chain.** A fault stays in the new chain only if it stays today (field,
   not stale, not blocked, in the recipe) **and** each fault of
   `fault_closure(recipe, positions, faults list).order` stays. The loop runs
   in `self.order`, where each displacing fault is before the fault that it
   displaces (build order), so the check reads `fault_indices` as it grows. A
   fault that does not stay is built again below (FR-002, FR-010).
2. `link_faults` (D6) runs after the kept chain, as today.
3. **Fault branch.** `closure = fault_closure(..)`, error named with
   `name_feature`. `refresh_faults(&recipe, &closure.order, ..)` (cuts, profile,
   displacement and steps of the displacing faults; `recipe` is
   `recipe_with(&boundaries)` as in the foliation branch). `order` = the chain
   indices of `closure.order` with displacement not 0. A name of the closure
   that is not in `fault_indices`: `ModelError::Instructions { feature: name,
   reason: "fault {d} is not built" }` (this cannot happen: a blocked displacing
   fault blocks the fault). Then `fault_instructions(def, name, index,
   faults)` with `faults = Some((&model.chain, &order))` if `order` is not empty.
4. **Foliation branch.** `list` is replaced by `closure.order` (FR-005,
   FR-022). `moved` checks the closure. The warnings of D6.
5. The slot feature of a built fault gets `order` = the shell cutters, so
   `evaluate_feature(<fault>)` reads the frame at the restored point (FR-006).

The frame query of spec 021 (`evaluate_fault_frame`), the displacement queries
(`evaluate_fault_displacement`, `evaluate_displacement`) and the restore of a
feature use `Fault::cutters` through the kernel. So they need no change (FR-006,
FR-024). Each fault counts once in the sum: the sum adds one term for each
fault.

PLI and P2 (FR-008): the mesh jobs of spec 021 restore their rows through
`job.order` (`build_mesh_job`) and read the own member with the shell cutters
(021 D6). So no new code.

### D6. Links and warnings (FR-005, FR-006, FR-023; S4)

`extents.rs`:

```rust
/// Set the restore order of each built feature and the cutters of each built fault.
///
/// The order of a foliation is the closure of its `faults` list. The cutters of a
/// fault, and the order of its slot feature, are the closure of the `faults` list of
/// the fault. Each order is in chain indices, without the faults with displacement 0.
/// A closure error (a cycle) is returned.
pub(crate) fn link_faults(
    recipe: &Recipe,
    positions: &BTreeMap<String, usize>,
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    model: &mut ModelSnapshot,
) -> Result<(), ModelError>;
```

- For each feature that is not a fault and has a slot: `Feature::order` as
  today, but from `fault_closure(..).order`.
- For each fault in `fault_indices`: `cutters` = the same rule on its own list.
  `Arc::make_mut` only if the value differs. The slot feature of the fault
  (`indices[name]`) gets `order` = the cutters.
- Callers: `api.rs` (2 places), `load.rs`, and the test in `extents.rs`. Each
  passes `&def.history().positions` and adds `?`.

**Warning (FR-023).** In the foliation branch of `build_native` (D5 step 4), for
each fault `d` of `closure.added` whose recipe displacement is not 0, push to
`UpdateReport::warnings`:

```text
feature {feature}: the fault {d} displaces a fault of the list and restores the feature too; the list does not name it
```

The fault branch gives no warning (the `faults` list of a faulted fault, FR-023).
By D2, `added` is empty for a group function with no `acts_on`, so the rule
gives a warning only for an explicit list.

### D7. Edits and impact (FR-010 to FR-014; S5)

No new code is expected. The rules of spec 016 and spec 019 D10 give the
result (see "Facts"):

| Edit (B displaces A; foliation F has A and B) | Impact | `built` |
|---|---|---|
| data or setting of B, or `GeometryUpdates` of B | B, A, F `NewSolve` | B, A, F (3) |
| `FaultDisplacement`, `FaultProfile`, `FaultSteps` of B | B `ExtentOnly`; A, F `NewSolve` | A, F (2) |
| data or setting of A | A, F `NewSolve` | A, F (2) |
| `AddRelationship(FaultActs { target: A, fault: B })` or the removal | A, F `NewSolve` | A, F (2) |
| a statement that makes a cycle, or an older fault that displaces a younger one | `Recipe` error; nothing changes | - |

The impact report names each feature with its effect (FR-014). A chain of 3
(C, B, A) gives the same rules through the propagation. If a test of S5 fails
because of code, the task stops and reports.

### D8. Save and load (FR-015; S6)

- `save`: no change. The solved fields of each fault are `<fault>__0..2`
  (spec 019, spec 021). The stated relations are in the history recipe.
- `load.rs`, `model_from_fields`: a fault with a `faults` list loads when each
  fault of the closure of its list is loaded (the pass repeats until no change,
  as today). `simple` keeps `regions`, `abuts` and `splays`. Then `link_faults`
  (D6) sets the cutters and the orders. The load does not solve.

### D9. References (SC-001 to SC-003; S7)

New script `tests/native/make_faulted_fault_fixtures.py`. It imports the helpers
of `make_instruction_fixtures.py` (same folder). Output folder:
`packages/loop_model_core/tests/data/faulted_faults/`. Case names:
`cutting_faults` and `an_crossing_faults`.

**`cutting_faults`.** Build the model of
`tests/fault_evaluation/models.py::build_model("cutting_faults")` with the
Python path (no native build), and `model.update()`. Write
`cutting_faults/recipe.yaml` (version 2, `model.save_recipe` with inline data).
Then convert it once with
`cargo run --release --example convert_recipe -- recipe.yaml recipe.v3.yaml` in
`packages/loop_model_core` (the task runs this command; the script does not run
cargo). Commit both files.

**`an_crossing_faults`.** Box `[0, 0, 0]` to `[1000, 1000, 1000]`,
`nelements` 10000.

- Fault `fault_b` (younger): vertical, strike east-west through `(500, 500,
  500)`, normal `[0, 1, 0]`, slip `[0, 0, 1]`, displacement 30. Data: value 0 rows
  at `x` in `{200, 500, 800}`, `y = 500`, `z = 500`; 1 normal row `[0, 1, 0]` at
  the centre.
- Fault `fault_a` (older; `faults: [fault_b]`): strike north-south, dip 60
  degrees to the east, through `(500, 500, 500)`; normal
  `[sin 60, 0, cos 60]`; slip down-dip; displacement 50. Data: value 0 rows on
  its plane at `y` in `{200, 350, 650, 800}` and `z = 500`, with the point moved
  by the displacement of `fault_b` for `y > 500` (`z + 30`, then back on the
  plane of `fault_a` at that `z`); 1 normal row at the centre.
- Foliation `strati` (the function of the one group, with value rows):
  flat layers with values 300, 500 and 700 at `z` = the value, 12 points
  for each value on a grid of `x` in `{100, 300, 700, 900}` and `y` in
  `{100, 300, 700, 900}` (the 12 points farthest from both faults), each `z`
  moved by the throw of its block (the sum of the slip of each fault whose
  hanging wall holds the point). Recipe history: the unit events of `strati`
  (one group, function `strati`), then `fault_a`, then `fault_b`, so both faults
  are in one level.
- Python build: `create_and_add_fault("fault_b", 30, ...)`, then
  `create_and_add_fault("fault_a", 50, faults=[model["fault_b"]], ...)`, then
  `create_and_add_foliation("strati", ...)`, with the stratigraphic column of the
  3 values. Write `an_crossing_faults/recipe.yaml` (version 2) and convert it as
  above.

**Files for each case** (in `<case>/`):

1. `<fault>.json` for each fault: `geometry`, `support` (`origin`, `step`,
   `nsteps`), the 3 jobs with raw rows (local frame) and the orthogonality
   entries, as the spec 019 fault files, plus `order` (the names of the
   closure, from `cutters_first(with_cutters(builder.faults))`) and
   `restored` (the 3 tables after `add_data_to_interpolator`, local frame).
   Use `_native_build.make_fault_jobs` if it accepts a faulted fault. Else
   (`_NotNative`) take the raw rows from `builder.builders[c].data` and record
   `"jobs_from": "builder"`.
2. `faults.fields.npz`: the fields of the solved Python faults, in the
   solved-field format with the recipe digest (as spec 019
   `<case>__faults.fields.npz`).
3. `reference.npz`: `model_points` = the cell centres of a (20, 20, 10) grid in
   the model box, x slowest; `ids` = `model.evaluate_model(model_points)`;
   `displacement::<fault>` = `model[fault].evaluate_displacement(model_points)`
   (model units, spec 019 OP1).
4. For `an_crossing_faults` only: the same files for a copy where `fault_b`
   has displacement 0 (`zero_b/`), to record OP3 (instruction files only).

The script writes nothing for a file that exists, unless `--force`.
`test_faulted_fault_fixtures.py` checks the keys and the sizes of each file,
that `order` of `fault_1` is `["fault_0"]` and of `fault_a` is `["fault_b"]`, and
that some `displacement::<fault>` values are not 0.

The OP1 record: for each faulted fault, the script also builds the same model
with an empty `faults` list for that fault and writes both supports into
`<fault>.json` as `support` and `support_unfaulted`.

## Components and files

Rust paths without a prefix are under `packages/loop_model_core/`.

| File | Change | Stage |
|---|---|---|
| `src/history/resolve.rs` | D1 | S1 |
| `src/history/closure.rs` (new) | D2 | S2 |
| `src/history/mod.rs` | `pub(crate) mod closure;` | S2 |
| `src/instructions/mod.rs` | D3 | S3 |
| `src/instructions/fault.rs` | D4 | S3 |
| `src/api.rs` | D4, D5, D6 (warning, callers) | S3, S4 |
| `src/extents.rs` | D6 | S4 |
| `src/load.rs` | D6 caller, D8 | S4, S6 |
| `tests/history_displaces.rs` (new) | SC-008, SC-010, SC-015 | S1 |
| `tests/update_faulted_fault.rs` (new) | stated cases of S3 to S6 | S3 to S6 |
| `tests/instructions_faulted_fault.rs` (new) | SC-001 to SC-003, SC-011 | S7 |
| `tests/{update_fault, instructions, solved_fields, update_foliation, unconformity}.rs` | D3 test changes | S3 |
| `tests/data/faulted_faults/` (new) | references | S7 |
| `tests/native/make_faulted_fault_fixtures.py` (new), `tests/native/test_faulted_fault_fixtures.py` (new) | references | S7 |
| `specs/022-native-faulted-fault/{baseline.md, verification.md}` | records | first, last |
| `ROADMAP.md` | step 5 line, FR-009 and FR-023 decisions | last |

## Test strategy

**Level check** (`tests/history_displaces.rs`, S1): recipes as text (version 3)
with `Model::from_recipe_str`.

- SC-010: (a) history `[units, fault_a, unit, fault_b]` where `fault_a` (level
  0) is in the `faults` list of `fault_b` (level 1): 1 `Recipe` error whose text
  has `'fault_a'` and `'fault_b'`; (b) the 2 faults in one level, either list
  order: accepted.
- SC-008: 3 faults of one level with `faults` lists that make a cycle (A has B,
  B has C, C has A): 1 `Recipe` error whose text has the 3 names.
- SC-015: a built model with 2 faults of 2 levels and a pending data edit;
  `Edit::AddRelationship(FaultActs { target: <younger>, fault: <older> })` gives
  `Recipe` (D1); an edit that makes a cycle gives `Recipe`. After each: the
  source text (`save` to a temporary folder) is equal to the text before, and
  `stale()` still has the pending edit.
- Also: a fault that names itself gives the cycle error (spec edge case).

**Closure** (`history/closure.rs`, unit tests, S2): a recipe with faults and
`faults` lists, and a `positions` map.

- Chain C displaces B displaces A: closure of `[A]` is `[C, B, A]`, `added`
  `[B, C]` in order `[C, B]`; closure of `[B]` (the list of A) is `[C, B]`,
  `added` `[C]`.
- A group function list in spec 020 order with no added fault: unchanged.
- A free list `[x, y]` with no relation: `[x, y]`; `[y, x]`: `[y, x]`.
- 2 added faults with no relation: the larger position first (OP2).
- A name that is not a fault is not followed. A cycle gives the error.
- 65 faults in one chain: 65 names, each one time.
- SC-004: a hand-made `FaultChain` of 3 planar faults on a grid with linear
  frame fields (as `planar_chain` in `instructions/mod.rs` tests), profiles of
  ones on the hanging wall (`Region::Sign`), `steps: 1`, cutters from
  `fault_closure` (C has none, B has `[C]`, A has `[C, B]`). Data points of A
  restored with `restore_batch(closure of [B] + [A] ..)`: each point within
  `1e-6 * 50` of the expected point, which the test computes by hand (each
  hanging wall moves by `-displacement * slip`).

**Stated cases** (`tests/update_faulted_fault.rs`; names start with the stage
`s3_`, `s4_`, `s5_`, `s6_`). Helpers copied from `tests/update_fault.rs`
(`engine`, `fault`, `plain`, `with_keys`, `recipe_text_raw`,
`with_fault_events`). The base model "crossing" is the analytic geometry of D9
(2 planar faults of one level, B displaces A, 1 foliation with both faults).

- S3: US1 scenario 6 / FR-007: `fault_instructions("A")` before `update` gives
  `Instructions` that names B; after `update`, the 3 jobs of A have `order` and
  `vector_order` `[index of B]` and the shell cutters the same; the geometry of
  A equals the geometry of A in a recipe with no `faults` list (FR-003).
  SC-012: 4 tests, A with `abuts`, `splays`, a domain fault, and `regions`
  stays blocked with B in its list.
- S4: US1 scenarios 1, 3, 4, 5; US2 scenarios 1 to 3; edges.
  - `built` has B before A (FR-002); `evaluate_feature("A", p)` equals the
    frame of A read at `p` restored through B (`snapshot().chain.restore`
    then the field); `evaluate_fault_displacement("A", p)` equals the
    displacement of A at `p` restored through B; `evaluate_displacement(p)`
    equals the sum of the 2 (FR-024).
  - A chain of 3 (C, B, A, one level): `built` order C, B, A; the snapshot
    cutters of A are `[C, B]` (closure, FR-021).
  - US2 scenario 3: A displaced by B1 and B2 of one level: the cutters of A
    follow D2 (the position rule).
  - Edges: B blocked (abuts) gives A blocked; B with displacement 0 moves no
    data of A (the restored rows of A equal the raw rows); data of A all
    outside the zone of B: A builds and its rows do not move; a cut of A by an
    erode applies to A (`extents("A")`).
  - SC-013: (a) a free foliation with the explicit list `faults: [A]` gives 1 warning that has `B`; (b) the chain
    C, B, A with `A.faults = [B]` gives 0 warnings of this kind.
  - SC-014: 65 planar faults in one chain (fault `k` displaces fault `k-1`),
    `nelements` 500, 1 foliation with the oldest fault: `update` passes and
    the cutters of the oldest fault have 64 entries.
  - SC-009: the crossing model with both faults PLI, then P2 (spec 021): `update`
    passes; at 8 stated points (2 in each block, 100 m from both faults) the
    foliation value differs from the FDI engine result by at most `1e-2 *` the
    sum of the throws, and the 2 sides of A differ by the throw of A within
    `1e-2 *` that throw.
- S5: SC-005 and SC-006, the table of D7: for each row, `edit` gives the
  stated `Impact` (names and effects in build order), and `update` gives the
  stated `built`. Also a chain of 3: an edit of C gives C, B, A and the foliation.
  US3 scenario 6: A with `solver_kwargs: {maxiter: 1}` and a tight `tol`: the
  error names `A__` and a coordinate; the definition, the values and the
  displacement are those before the edit.
- S6: SC-007: the crossing model; `save_with_fields`; load with a factory that
  panics; 0 solves; `stale()` empty; equal `evaluate_ids`; values and
  displacements within `1e-8 *` the largest box side. A fields file without
  B: A stays stale.

**Python references** (`tests/instructions_faulted_fault.rs`, S7):

- SC-001: for each faulted fault of the 2 cases, copy the version 3 recipe and
  `faults.fields.npz` to a temporary folder, load (the displacing faults load
  from the fields), and call `fault_instructions(<faulted fault>)`. Compare
  geometry, support, the raw rows and the orthogonality entries with
  `<fault>.json` as spec 019 SC-001 (within `1e-12 * max(1, |x|)`), and the
  job `order`: `[0]`, because the loaded displacing fault is the only fault of
  the chain. Then restore the rows with
  `loop_model_core::model::restore_data::restore_data(&snapshot().chain, ..)`
  and compare with `restored` within `1e-9 *` the largest box side. The
  differences of spec 019 FR-002 apply.
- SC-002: from the version 3 recipe to values (no Python, SC-011):
  `evaluate_ids(model_points)` against `ids`, with the filter of spec 019
  (`1e-3 *` the largest box side from a unit boundary, a cut or a fault
  surface).
- SC-003: `evaluate_fault_displacement(fault, model_points)` against
  `displacement::<fault>` within `1e-3 * |displacement|`, away from the fault
  surface. The test fails if it compares no point.
- A failed comparison: keep the tolerance, measure, report, ask the maintainer
  (spec Risks).

**Commands**: in `packages/loop_model_core`: `cargo test --release` (also
`--features parallel`), `cargo clippy --all-targets -- -D warnings`,
`cargo fmt --check`; `cargo check --all-targets` in
`packages/loop_model_core_py`; from the root:
`python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
`ruff check LoopStructural packages`.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D3, D5 | S4 build tests |
| FR-002 | D5 | S4 `built` order |
| FR-003 | D4 | S3 geometry test, SC-001 |
| FR-004 | D4 (OP1) | SC-001 support (`support`, `support_unfaulted`) |
| FR-005 | D2, D6 | closure tests, S4 chain of 3 |
| FR-006 | D5, D6 | S4 frame and feature tests |
| FR-007 | D4 | S3 not-built error |
| FR-008 | D5 (021) | SC-009 |
| FR-009 | D1 | SC-010, SC-015 |
| FR-010 | D7 | S5 row 1 |
| FR-011 | D7 | S5 row 2 |
| FR-012 | D7 | S5 row 3 |
| FR-013 | D1, D7 | S5 row 4, SC-015 |
| FR-014 | D7 | S5 impact checks |
| FR-015 | D8 | SC-007 |
| FR-016 | all | Rust tests run with no Python; SC-011 |
| FR-017 | D3 | SC-012 |
| FR-018 | D4 | SC-001 `restored` |
| FR-019 | D4 | SC-001 `restored` (vectors) |
| FR-020 | D4 | SC-001 |
| FR-021 | D2 | closure tests, SC-004 |
| FR-022 | D2, D5 | closure tests, SC-013 (a) |
| FR-023 | D6 | SC-013 |
| FR-024 | D5 | S4 displacement tests, SC-003 |
| SC-001 | D4, D9 | `instructions_faulted_fault.rs` |
| SC-002 | D5, D9 | reference ids |
| SC-003 | D5, D9 | reference displacements |
| SC-004 | D2 | closure unit test |
| SC-005 | D7 | S5 counts |
| SC-006 | D7 | S5 rows |
| SC-007 | D8 | S6 |
| SC-008 | D1 | `history_displaces.rs` |
| SC-009 | D5 | S4 PLI and P2 |
| SC-010 | D1 | `history_displaces.rs` |
| SC-011 | D9 | SC-002 test from the recipe |
| SC-012 | D3 | S3 4 tests |
| SC-013 | D6 | S4 2 tests |
| SC-014 | D2, D5 | S4 65 faults; closure unit test |
| SC-015 | D1 | `history_displaces.rs` |

Gaps and limits:

- OP1: if Python does not grow the support (expected), FR-004 is met as "the
  same support as Python", not as "a support that holds each restored row". A
  restored row outside the support follows the spec 017 rule. The record of T005
  gives the evidence.
- OP2: the order of 2 added faults with no relation can differ from Python.
- SC-009 compares PLI and P2 with the FDI engine result and the throws, not with
  Python.
- SC-004 uses a hand-made chain (exact linear fields), not solved frames.
- No criterion compares a frame gradient of a faulted fault with Python.
- The time of an update grows with the length of a chain (spec Risks). No time
  gate. SC-014 uses a small `nelements`.

Not verified, the build must check early:

- `_native_build.make_fault_jobs` accepts a faulted fault. If not, the script
  uses the builder rows (D9 file 1).
- `build_model("cutting_faults")` builds with the Python path and its
  `save_recipe` gives a version 2 recipe that the converter accepts, with the
  `faults` list of `fault_1` in the version 3 fault entry.
- The converter puts `fault_1` and `fault_0` in one level. If it puts them in 2
  levels in the wrong order, D1 refuses the recipe: stop and report.
- `model/eval.rs` restores a point through `Feature::order` before it reads the
  field (D5 step 5).
- Python gives the restored rows of a faulted fault through
  `builder.builders[c].interpolator` getters after `add_data_to_interpolator`.
- OP3: the Python result for a displacing fault with displacement 0.

## Cascade

- Spec 020 FR-015 and plan D4 already have a note (cascade of 2026-12-10). No
  task of spec 020 changes.
- Spec 019: D5 ("a fault with `faults` is blocked") and D11 (load of a fault
  with no `faults`) change by D3 and D8. The spec 019 tests change in T011.
- `ROADMAP.md`: record the FR-009 decision and the FR-023 warning rule, and
  step 5 as built (T018).

## Handover

For spec 023 (abutting faults, also an abutting fault that a younger fault
displaces), spec 024 (splays) and spec 026 (domain faults):

- **Closure.** `history::closure::{FaultClosure, fault_closure}`. Each place
  that needs the faults that restore a feature or a fault calls it with
  `History::positions`. Do not use a `faults` list directly as a restore order.
  The sort already has the abut and splay edges of spec 020.
- **Cutters.** `Fault::cutters` and `FaultShell::cutters` hold the closure of
  the `faults` list of the fault, in chain indices, without the faults with
  displacement 0. `link_faults(recipe, positions, indices, fault_indices,
  model)` sets them on each update and each load. An abutting fault of spec 023
  that a younger fault displaces gets its cutters from here.
- **Instructions.** `fault_instructions(def, fault, index, faults:
  Option<(&FaultChain, &[usize])>)`. `Model::fault_instructions` gives
  "fault X is not built; call update" for a displacing fault that is not built.
- **Build.** A fault stays in the kept chain only if each fault of its closure
  stays. A displacing fault is built first (build order).
- **Blocked rule.** `blocked_features` blocks a fault for `abuts`, `splays` and
  `regions` only. Spec 023 removes `abuts`, spec 024 `splays`.
- **Level check.** `check_levels` (`history/resolve.rs`) checks abut, splay and
  displaces against the levels, at load and at each edit. A new relation kind
  adds its row there.
- **Warning.** The FR-023 warning text of D6, in `UpdateReport::warnings`.
- **References.** `tests/native/make_faulted_fault_fixtures.py` and
  `tests/data/faulted_faults/` (version 3 recipes of `cutting_faults` and
  `an_crossing_faults`).
