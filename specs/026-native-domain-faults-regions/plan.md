# Implementation plan: Domain faults and `regions` entries in the Rust engine

**Feature**: `026-native-domain-faults-regions` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

The build branch is `feat/026-native-domain-faults-regions`. It holds specs 016 to
025 and 029: `feat/025-native-fold` (`7efcee25`) with `feat/024-native-splay-fault`
(`8abde140`) merged in. The cascade of this spec to specs 020, 024 and 025 is
committed (amendment notes only). Line numbers below are those of this branch after
the merge.

The spec has no open `[NEEDS CLARIFICATION]` item. The clarifications of
2026-12-17 and the cascade answer (row 11: each history fold event that is younger
than a domain fault event is a load error) are not open points here.

## Open points

The managing session said on 2026-12-17: take the recommended default of each
open point. So each point below has its answer in "Answers".

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | Can a domain fault event be a list item of a younger domain fault event (nested domains)? | Yes. A list item that is a domain fault event stands for that event and for all events of its two lists. Each event gets a **domain path**: the list of `(domain fault, side)` pairs from the outer event to the inner event (D2). The rules of FR-015 and FR-021 then have one form: an event E acts on an older event X only if the path of E is a prefix of the path of X. | none |
| OP2 | Reference case 1 (one domain fault, two cropped groups) comes from a version 2 recipe. Python separates the two groups only with the crops. The converter drops a group that has no unconformity to the group below (`convert.rs:796`), and a group function must not have `cut_by` (`check_group_function`). So the case does not convert. What changes? | (a) A group function and the feature of a fault event can have explicit `cut_by` entries whose source is a domain fault (a **domain crop**). Other explicit `cut_by` entries stay an error. A domain crop is added to the derived cuts. An explicit domain crop of a domain fault replaces the derived crop of the same domain fault (FR-005 item 2). (b) A unit with a group block that follows a unit of an open group starts a new group with no contact, if the function of the open group and the function of the new group have domain crops of one domain fault with opposite `keep`. In all other cases the error "the group has one already" stays. (c) The converter keeps a domain crop of a v2 group function: the function stays a declared feature with its settings and only its domain crops, and the group block names it. Two v2 groups with no unconformity between them stay two groups when (b) applies. (d) The converter keeps the domain crops of a v2 fault on the declared fault. | S1, S6 |
| OP3 | Can the domain fault of an event have its own `faults` and `cut_by` keys? | `faults`: yes. An explicit list wins over the position (spec 020 FR-025). With no list, the history derives the younger faults of the paths that contain the event (FR-021). `cut_by`: only domain crops (OP2 a); the history derives the truncations by younger erode unconformities. Another entry is a load error "the history gives this value", as for a fault event. | none |
| OP4 | An `acts_on` item of a fault event or a `truncates` item of an unconformity that names an event in the other list of a domain fault event. | A load error that names the item, the event and the domain fault, as for the stated relations across the lists (edge case). | none |
| OP5 | FR-007 difference 2: "the sign of the source value, extended outside its support". How is the value extended? | `SupportField::value_extended(p)`: the value at `p`; if that is NaN, the value at `p` clamped into the bounding box of the support nodes, shrunk by 1e-9 of its largest side. No other extension (D7). | none |
| OP6 | Where does a sign region source "have no value" (story 2 scenario 3), if the value is extended outside the support? | Where the extents of the source (its cuts, crops and regions) do not contain the point. There the side comes from d = (point - x) · vector (D7). | none |
| OP7 | FR-009: which data points, and which value and gradient? | The rows of `Definition::prepared_data(source)` in row order; for a fault source, only the rows of coordinate 0. The value is the source value at the row position with the faults of the source restored and no extent (`source.order`; for a fault, its cutters). A row with a NaN value is skipped. The vector is the field gradient at the restored point, with z set to 0, divided by its length. Length below 1e-12, or no row: `ModelError::Instructions` that names the feature and the entry index. A recipe `point` or `vector` is used as given; only the missing one is set. | none |
| OP8 | A fault with a sign region needs the point and vector before the features that it acts on are solved. How is the order made? | `Recipe::build_order` gets one more build edge: a fault needs the sources of its sign regions (D8). A foliation or domain fault with a sign region needs no new edge: the extents are applied after all solves. | none |
| OP9 | Which kinds can be a region source (FR-008), and which features can have a region entry? | Source: `Foliation` (also with a `fold` block), `FoldedFoliation`, `DomainFault`, `Fault`. A `FoldFrame` or `FoldedFoldFrame` source blocks the feature with the entry, with a reason that names the entry. Entry holder: `Foliation`, `DomainFault`, `Fault`. A region entry on a fold kind, or on a fault that is a main fault of a splay (it has `splays` or another fault names it in `splays`), stays blocked (edge case). | none |
| OP10 | FR-022: a point on the zero surface of the domain fault gets the positive side. Both crops keep value 0 (`Keep::Above` and `Keep::Below` include 0). How? | The unit lookup uses a lookup order (D5): the paths sorted with `+` before `-`, a shorter path (a younger event) first, then age (youngest first). So at value 0 the positive group is found first. No change of `CutEntry`. | none |
| OP11 | Which features of a list get the crop of FR-005 item 1? | The group functions of the groups in the list, the features of the fault events in the list, and the domain faults of the domain fault events in the list (nested). The fold frame of a fold event and an intrusion placeholder get no crop. | none |
| OP12 | FR-012: the file format of the point and vector. | A new optional top-level key `regions` in the metadata of the fields file: `{"<feature>": {"<entry index>": {"point": [x,y,z], "vector": [x,y,z]}}}`. `SolvedFields` gets `regions: BTreeMap<String, BTreeMap<usize, RegionFrame>>`. A file with no key loads with an empty map; a missing frame is then set from the loaded fields (OP7). `write_solved_fields` keeps its 4 arguments and writes no `regions` key; the new `write_solved_fields_full(path, digest, &SolvedFields)` writes all. | none |
| OP13 | FR-016: how is "each side holds at least 1 node" checked? | On the node values of the solved field of the domain fault (all nodes, P2 edge nodes too): at least 1 value > 0 and at least 1 value < 0. If not: `ModelError::Instructions { feature: <domain fault>, reason }` with the text "the zero surface of the domain fault '<name>' does not cross its support". | none |
| OP14 | `onlap_domain` (spec 003) has no recipe on disk. How is it a reference case of SC-001? | A new fixture script writes its v2 recipe (`to_recipe_dict`, `data.csv`) and a reference file (the 166 points, `model_ids`, the values of each feature) into `packages/loop_model_core/tests/data/onlap_domain/`. The Rust test converts the recipe (OP2) and compares the ids and the values with the margins of SC-002 and SC-003. If the conversion of its implicit crops fails for a reason outside this spec, the task is `[!]` and the case is recorded in `verification.md`. | S6 |
| OP15 | SC-001 asks for the instructions of the domain fault equal to Python. Which Python instructions? | `tests/native/make_instruction_fixtures.py` gets the 2 domain fault cases in `CASES` (`_native_build.make_job` accepts the plain builder of a domain fault). The test compares with `same_within` 1e-9, as `golden_splay_fault.rs`. | S6 |

## Answers

- OP7 change (orchestrator, 2026-12-18): a solved flat field has a small horizontal gradient (about 2e-7). The horizontal length is 0 when it is below 1e-12 or below 1e-5 times the full gradient length.

- D5 change (orchestrator, 2026-12-18): `ModelSnapshot` gets no `lookup` field, because many struct literals would change. `Group` gets `path: Vec<DomainSide>`; `lookup_units` computes the lookup order and the bottom flag from the paths for each call. The result is the same as D5.

- OP1 to OP15 (managing session, 2026-12-17): the recommended defaults apply.
- OP14 condition (managing session, 2026-12-17): before the `onlap_domain` test
  is ignored or a task is `[!]`, send the exact conversion error to the managing
  session. If the fix is small and in the domain fault handling of the converter
  (which OP2 extends), make it in this spec.
- Python region bugs (managing session, 2026-12-18, found by T017): fix in this
  spec, in the last code wave, as a `fix(...)` commit with no API change: `_region`
  in `LoopStructural/modelling/core/_recipe_loader.py` converts `point` and
  `vector` with `np.asarray(..., dtype=float)`; `RegionEverywhere`
  (`LoopStructural/utils/regions.py`) gets a `feature=None` default. One unit test
  each. Then regenerate `an_regions` with no patch and with an `everywhere` entry.
  `verification.md` notes both fixes.

## Summary

Stage S1 adds the domain fault event to the version 3 history: the type, the load
checks (FR-017, FR-019, FR-020, FR-021, the stated relations across the lists), the
domain path of each event, the derived relations by path, the crops, the domain
crops of OP2 and the fold events by path. Stage S2 builds a domain fault: the
blocked rule, the jobs (a domain fault is built as a foliation), the crossing
check and the supported event kind. Stage S3 changes the unit lookup to one column
for each side. Stage S4 adds the region entries: the new region kind, the point and
vector, the fault regions and the block reasons. Stage S5 saves and loads the
domain faults and the region frames, and tests the impact of the edits. Stage S6
makes the Python references and the golden tests, and the converter rules. Stage
S7 has the analytic tests, the decision entry in `ROADMAP.md` and the final checks.

Most parts exist. A crop is a `cut_by` entry (spec 018); the region relations, the
edits and the impact exist (spec 016); a fault region limits the displacement and
the restore (`frame_value_at`). The new code is the history event, the domain path,
the build of a domain fault, the sign region of a feature, the point and vector,
and the column of each side.

## Facts confirmed in the code

Paths are under `packages/loop_model_core/src/` unless the path has a package name.

- `recipe.rs:397` `DomainFaultEntry { cut_by, faults, name, regions, settings:
  Option<ScalarSettings> }`, no data source. `recipe.rs:1113` `RegionEntry {
  feature: Option<String>, kind: RegionKind, point: Option<[f64;3]>, vector:
  Option<[f64;3]> }`; `RegionKind` (`:251`) `Everywhere | Positive | Negative`.
  `CutEntry { feature, keep: Keep, value }` (`:371`).
- `recipe.rs:1277` `build_needs` (faults, frame, abuts, splays); `:1323`
  `region_needs` (cut and region sources); `:1414` `Recipe::build_order` (Kahn on the
  build edges, cycle check on all edges).
- `history/mod.rs:52` `enum HistoryEvent` (`serde(tag = "kind", rename_all =
  "snake_case")`): `Basement`, `Unit`, `Unconformity`, `Fault(FaultEvent { feature,
  acts_on })`, `Fold(FoldPlaceholder)`, `Intrusion`. `UnitEvent.group:
  Option<GroupBlock>` ("It starts a new group"); a second block in one run is the
  error "the group has one already" (`resolve.rs`, `plan_groups`).
- Exhaustive matches on `HistoryEvent`: `resolve.rs` `event_label` (:127),
  `check_events` (:248), `split_groups` (:374), `find_levels` (:921);
  `history_edit.rs` `event_name` (:109); `relations.rs` `events()` (:86); `edit.rs`
  (:248, 553, 635, 776); `api.rs` `fold_frame_ok` (:240).
- `resolve.rs:1519` `resolve_history_keeping`: `check_events`, `split_groups`,
  `plan_groups` (`check_group_function` :488 rejects a function that is not a
  foliation or has `data_source`, `faults` or `cut_by`), `derive_group`,
  `group_spans` (:906), `derive_relations` (:1167), `set_relations` (:1485; a
  `DomainFault` is not changed), `apply_fold_events` (:1391; the error "older than
  the fold events" at :1430), `build_order`.
- `derive_relations`: a fault event acts on a group by `acts_on` or by position
  (:1219); group cuts by erode and onlap (:1229); an erode truncates an older fault
  (:1250); `CutBuilder` (:1088). `check_levels` (:1004) checks the stated relations
  of faults against the levels.
- `instructions/mod.rs:139` `blocked_features`: `DomainFault => true`; `bad_cut`
  for a cut source that is not a foliation; a fault named by a fault region is
  blocked; the propagation loop skips `DomainFault`. `:219` `buildable_foliation`;
  `:256` `make_job(def, feature, slot, faults)`.
- `api.rs:207` `unsupported_events`: `EventKind::DomainFault => false` (:230).
  `api.rs:1617` `build_native` skips a feature that is not a fault, a fold kind or
  in `foliations(def)` (:251). `api.rs:861` `is_blocked_fault`.
- `fault/region.rs:10` `enum Region { Sign { positive, fault, vector, point },
  Unconformity { field, faults, value, sign }, Abut { .. } }`. `Region::Sign` reads
  coordinate 0 with no fault restored and is made only in tests.
- `model/eval.rs:9` `feature_value` (NaN outside the regions); `:122`
  `lookup_units` (groups oldest first, looked up youngest first; `unit_of(group,
  index == 0, v)` gives the basement only for the oldest group).
- `extents.rs:34` `extents_of` (unconformity list, then `cut_by`; `regions` not
  read); `:60` `regions_of`; `:102` `apply_extents` (only `Foliation` and `Fault`);
  `:297` `refresh_faults` (fault regions `[cuts + abuts, cuts, cuts]`); `:432`
  `link_faults`.
- `impact.rs:41` `propagate`: a fault with `ExtentOnly` gives `NewSolve` to the
  features it acts on; a `Cut` or `Region` relation gives `ExtentOnly` to its target
  when the source has `NewSolve`. `edit.rs:857`/`:943`: a cut or region add or
  remove gives `ExtentOnly`. `split` puts `cut_by` and `regions` in the extent part
  for each kind.
- `load.rs:748` `model_from_fields`: a fault loads only with `none(&e.regions)`
  (:792); no `DomainFault` branch.
- `fields_file.rs:82` `SolvedFields { fields, folds }`; `:500`
  `write_solved_fields(path, digest, fields, folds)`; `:562` `load_solved_fields`.
- `definition.rs:409` `prepared_data(feature)` gives a domain fault the rows of the
  model table with its name.
- `examples/convert_recipe/convert.rs`: a domain fault stays a declared free feature
  with its keys; a v2 group function is dropped from `features` (:175); a group with
  no unconformity to the group below becomes a free feature (:796).
- Python: `LoopStructural/utils/regions.py` (sign regions, lazy point and vector);
  `_recipe_loader.py:176` `_cut`, `:193` `_region`; `_model_feature_factory.py:586`
  `build_domain_fault`; `_recipe_writer.py:168` `_regions` (a domain crop is written
  as `cut_by`). `_native_build.py:243` rejects each region that is not an
  unconformity. Golden suite: `tests/model_golden/{analytic.py, cases.py,
  regenerate.py, stages/010.yaml, stages/011.yaml}`; a case with a `regions` entry
  has the tag `region` and is not in the stage files.
- `tests/fault_evaluation/models.py:26` `onlap_domain`: built in code, no recipe on
  disk, reference `tests/fault_evaluation/data/onlap_domain.npz` (166 points).

## Technical context

- Rust 2021. Crate `loop_model_core` (feature `recipe`). The converter is the
  example `examples/convert_recipe`. Python test helpers in `tests/native/` and
  `tests/model_golden/`.
- No new dependency. No change in `loop_interpolation_core`,
  `loop_common_core` or the Python production code.
- The recipe version stays 3. The new event kind is optional (FR-017).
- Run the commands of `.dev-tools/project.json`, one cargo command at a time.
- No timing task: the spec has no time criterion.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. New golden cases are made by `regenerate.py`; the stage files of 010 and 011 get the domain fault case (it has no `region` tag). |
| Format: `black .` | Met for the changed Python test files. |
| Lint: `ruff check LoopStructural packages` | Met. No production Python changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the new Python test functions. |
| `ROADMAP.md` is the source of truth | FR-018: decision entry for the domain fault event and the FR-007 differences (S7). |
| Independent, reversible stages | Met: S1 to S7. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | 1 Rust package (`loop_model_core`). |
| Amendments by pull request | No amendment. |
| VII smallest change | Met: a domain fault reuses the foliation job; a crop is a `cut_by` entry; the impact rules exist. New: 1 event kind, 1 region kind, 1 frame type. |

## Design decisions

### Stage order

| Stage | Content | Test on its own | Needs |
|---|---|---|---|
| S1 | History event, checks, domain paths, relations by path, crops, domain crops, fold events (D1 to D4) | resolve unit tests; load errors | none |
| S2 | Build of a domain fault (D6) | US1 scenarios 1, 2, 5, 6; FR-016 | S1 |
| S3 | Unit lookup by side (D5) | SC-009 (stated), FR-022 | S1, S2 |
| S4 | Region entries (D7, D8, D9) | US2; SC-005; SC-006 | S2 |
| S5 | Load and save (D10); impact tests (D11) | US3; US4; SC-004; SC-007 | S3, S4 |
| S6 | Converter, Python references, golden tests (D12, D13) | SC-001, SC-002, SC-003, SC-008 | S3, S4 |
| S7 | Analytic tests, `ROADMAP.md`, checks (D14) | SC-009, SC-010, SC-011 | S5, S6 |

### D1. The event type (FR-017, FR-019; S1)

`history/mod.rs`:

```rust
/// A domain fault event (spec 026). It splits the older events into two sides.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainFaultEvent {
    /// The name of the declared domain fault.
    pub feature: String,
    /// The older events on the side where the domain fault value is at least 0.
    pub positive: Vec<String>,
    /// The older events on the side where the domain fault value is at most 0.
    pub negative: Vec<String>,
}
```

`HistoryEvent::DomainFault(DomainFaultEvent)` (kind `domain_fault`). Add an arm to
each match of the facts list. `event_label`: `"domain fault event '<feature>'"`.
`relations.rs` `events()`: `EventKind::DomainFault` with the name `feature`.
`history_edit.rs` `event_name`: `feature`. `edit.rs`: the arms treat it as a
`Fault` event (a history edit; the derived lists give the effects). `api.rs`
`fold_frame_ok`: `true`.

A list item names: a group (by the group name), a unit (by its name), a fault (by
its feature name), an unconformity (by its name), a fold or intrusion (by its name)
or a domain fault event (by its feature name, OP1). `check_events` gets these
checks, each a `history_error(index, reason)`:

1. `feature` names a declared `DomainFault`; one event for each domain fault.
2. Each list item names an event that is older than this event (index lower).
   Otherwise: "the item '<item>' of the domain fault event '<df>' is not an older
   event".
3. Each older event, except the basement, is in exactly one list (a group item
   covers its units; a domain fault item covers its lists, OP1). An event that is
   covered by an older domain fault event is not checked again. An event in no
   list or in both lists: "the event '<name>' is older than the domain fault event
   '<df>' but is in no list" / "... is in both lists".
4. The events of each list are consecutive in the history (FR-020): "the list
   '<positive|negative>' of the domain fault event '<df>' is not consecutive".
5. A fold event that is younger than a domain fault event: "the fold event
   '<fold>' is younger than the domain fault event '<df>'; the engine cannot fold
   a domain fault" (FR-021, cascade row 11). An explicit `fold_frame` key of a
   feature is not an event and is not checked.

`check_names` also checks that the `acts_on` items of a fault event and the
`truncates` items of an unconformity are on a path that the event can act on
(OP4): "the item '<item>' of '<event>' is on the other side of the domain fault
'<df>'".

### D2. The domain path (FR-015, FR-021; S1; OP1)

`history/resolve.rs`:

```rust
/// One step of a domain path: a domain fault and the side of its list.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DomainSide {
    /// The name of the domain fault.
    pub fault: String,
    /// True for the positive list.
    pub positive: bool,
}

/// The domain path of each event, by history index. Outer event first.
fn domain_paths(history: &[HistoryEvent]) -> Vec<Vec<DomainSide>>
```

An event in no list has the empty path. An event in a list of event D gets the path
of D plus `(D, side)`. `fn acts_on_path(e: &[DomainSide], x: &[DomainSide]) ->
bool`: true if `e` is a prefix of `x`.

`HistoryGroup` gets `pub path: Vec<DomainSide>` (the path of its units).
`History` gets `pub domains: BTreeMap<String, Vec<DomainSide>>` (the path of each
domain fault event; for the crop rules and the load).

### D3. Relations and crops by path (FR-005, FR-015, FR-020, FR-021; S1; OP2, OP3, OP11)

`split_groups`: the end of a list ends a group: a unit whose path differs from the
path of the open group starts a new group with `below: None`. A domain fault event
between two units of one group (same path on both sides) is the error of spec 020
FR-017 (the `pending` rule already does this when the event is in the arm of
`Fault`). OP2 (b): a unit with a group block that follows a unit of an open group
starts a new group with no contact if the two group functions have domain crops of
one domain fault with opposite `keep` (the declared features are read from
`source.model.features`); else the error stays.

`derive_relations` changes, each by `acts_on_path`:

- A fault event acts on an older group only if its path is a prefix of the path of
  the group. An `acts_on` list still wins (D1 checks it).
- An erode truncates an older fault only if its path is a prefix of the path of the
  fault. An erode or onlap cuts an older group only on such a path.
- Younger faults act on a domain fault of an event: a fault event that is younger
  than the event and whose path is a prefix of the path of the event gives the
  domain fault a derived `faults` list (in `restore_order`), unless the domain
  fault has its own `faults` key (OP3). A younger erode on such a path truncates
  the domain fault: cut `(above, 0) Keep::Below`, as for a fault.
- The crop (FR-005 item 1, OP11): each group function, fault event feature and
  nested domain fault whose path contains `(D, side)` gets `CutEntry { feature: D,
  value: 0.0, keep: if side { Keep::Above } else { Keep::Below } }`, outer domain
  fault first, after the other derived cuts.
- A domain crop (OP2 a) of the feature itself replaces the derived crop of the same
  domain fault (FR-005 item 2), or is added if there is none.

`check_group_function` and the fault-event check of `check_events`: an explicit
`cut_by` entry whose source is a declared `DomainFault` is permitted; another entry
stays an error. `set_relations` sets `faults` and `cut_by` of a `DomainFault` (the
derived lists of D3).

`check_levels`: a stated relation (a fault `faults` item that is a fault, `abuts`,
`splays`) between two faults whose paths are not prefix-related: "the faults '<a>'
and '<b>' are on the two sides of the domain fault '<df>'" (edge case).

### D4. Fold events by path (FR-015, spec 025 FR-018 amended; S1)

`apply_fold_events`: a fold event folds an older group only if its path is a prefix
of the path of the group. The count for the error "older than the fold events"
uses only these events. A fold event younger than a domain fault event is already a
load error (D1 item 5).

### D5. Unit lookup by side (FR-006, FR-011, FR-020, FR-022; S3; OP10)

`model/mod.rs` `Group` gets:

```rust
    /// True if no older group is on the same side (spec 026): a value below the base
    /// gives the basement.
    pub bottom: bool,
```

`ModelSnapshot` gets `pub lookup: Vec<usize>`: the group indices in lookup order.
`groups.rs` `snapshot_groups` sets both from `HistoryGroup::path`:

- `bottom` of group g: no older group h where the path of g is a prefix of the path
  of h.
- `lookup`: sort by the path compared step by step (`+` before `-`), a shorter path
  first (younger), then youngest first for equal paths.

`lookup_units` walks `lookup` and calls `unit_of(group, group.bottom, v)`. With no
domain fault event all paths are empty: `lookup` is youngest first and `bottom` is
the oldest group, as today. One shared basement (FR-022). Unit names and ids are
already unique for the whole history (spec 020). A domain fault is not a group
function, so it never gives a unit (FR-006).

### D6. Build of a domain fault (FR-001 to FR-004, FR-013, FR-014, FR-016; S2; OP13)

`instructions/mod.rs`:

- `blocked_features`: `Feature::DomainFault(_) => !regions_ok || bad_faults()`,
  where the region rule is D9. The valid cut sources (`foliations`) also hold each
  `DomainFault`. The propagation loop does not skip a domain fault. The "both ends"
  rule for a fault region is removed (D9).
- New:

```rust
/// The parts of a scalar feature that `make_job` reads: a foliation or a domain fault.
pub(crate) struct ScalarView<'a> {
    pub name: &'a str,
    pub settings: Option<&'a ScalarSettings>,
    pub fold: Option<&'a FoldBlock>,
}
/// As `buildable_foliation`, but also for a domain fault.
pub(crate) fn buildable_scalar<'a>(def: &'a Definition, feature: &str)
    -> Result<ScalarView<'a>, ModelError>
```

  `make_job` uses `buildable_scalar`. `buildable_foliation` stays for its other
  callers.
- `api.rs` `unsupported_events`: `EventKind::DomainFault => true`. `foliations(def)`
  also holds each `DomainFault`, so `build_native` builds it in the foliation branch
  (closure of its `faults`, `refresh_faults`, `make_job`, solve). No
  `interface_values` for a domain fault (it is not a group function).
- After the solve of a domain fault that has an event (`History::domains`), check
  OP13 on the node values of the new field. `SupportField` gets `pub fn
  node_values(&self) -> &[f64]` if it has no such accessor.
- `extents.rs` `apply_extents` also handles `Feature::DomainFault`.
- `api.rs` `is_blocked_fault`: a domain fault is not a fault here (it has no frame).
- `Model::instructions(feature)` works for a domain fault (FR-002).

### D7. The sign region of a feature (FR-007, FR-008; S4; OP5, OP6)

`fault/region.rs`, new variant:

```rust
    /// The positive or negative side of a foliation or a domain fault (spec 026).
    /// The value is the field of the source with its faults restored, extended outside
    /// its support. Where the extents of the source do not contain the point, the
    /// side comes from d = (point - x) . vector.
    FeatureSign {
        positive: bool,
        /// The source field.
        field: Arc<SupportField>,
        /// The fault indices that restore the point for the source, in restore order.
        faults: Vec<usize>,
        /// The extents of the source (its cuts, crops and regions).
        extents: Vec<Region>,
        point: [f64; 3],
        vector: [f64; 3],
    },
```

`contains`: if all `extents` contain p, v = `field.value_extended(restore(faults,
p))`, and the result is `v > 0` (positive) or `v < 0` (negative). Else the
distance rule, as `Sign`. A point with v = 0 is outside for both signs.

`Region::Sign` (a fault source) changes: the value of coordinate 0 is read with the
cutters of the fault restored (FR-009, last sentence), and extended (OP5). Its
fields `vector` and `point` stay `Option` (the tests use them).

`mesh/field.rs`: `pub fn value_extended(&self, p: [f64; 3]) -> f64` on
`SupportField` (OP5).

`extents.rs`: `apply_extents` makes the regions of a feature from its extents and
then its `regions` entries: `everywhere` gives no region; `positive` and `negative`
give `FeatureSign` (foliation or domain fault source) or `Sign` (fault source), with
the frame of D8. The sources are handled before the features that name them: the
loop goes in the order of `Recipe::build_order` (each source comes before its
target by the region edges). The `extents` of a `FeatureSign` are the new regions of
the source.

### D8. Point and vector (FR-009, FR-012; S4; OP7, OP8)

New module `src/region_frame.rs`:

```rust
/// The point and the unit vector of a sign region entry (spec 026 FR-009).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegionFrame {
    pub point: [f64; 3],
    pub vector: [f64; 3],
}

/// Set the missing point and vector of entry `index` of `feature` from the solved
/// source (OP7). Error: `ModelError::Instructions`.
pub(crate) fn region_frame(def: &Definition, model: &ModelSnapshot,
    indices: &HashMap<String, usize>, fault_indices: &HashMap<String, usize>,
    feature: &str, index: usize, entry: &RegionEntry) -> Result<RegionFrame, ModelError>
```

`Model` gets `region_frames: BTreeMap<String, BTreeMap<usize, RegionFrame>>`
(committed and undone with the other state, spec 017). A frame is set again after
each new solve of its source, and when the entry changes. A fault with a sign
region gets its frames before `refresh_faults` in `build_native`. A foliation or
domain fault gets them before `apply_extents`.

`Recipe::build_order` (OP8): a `Fault` also needs the sources of its `positive` and
`negative` region entries (one new build edge in `build_needs`).

### D9. Region rules of the blocked rule and the fault (FR-008, FR-010, FR-013; S4; OP9)

`blocked_features`:

- A `regions` entry is not a reason by itself on a `Foliation`, `DomainFault` or
  `Fault`. A fault that a region of a fault names is not blocked.
- A region source that is a `FoldFrame` or `FoldedFoldFrame`, or is not declared,
  blocks the holder. A blocked source blocks the holder (propagation loop).
- A region entry on a fold kind, or on a fault that has `splays` or that another
  fault names in `splays`, blocks the holder.
- `region_block_reasons(recipe) -> Vec<String>` (as `abut_block_reasons`): one text
  for each entry that blocks, with the holder, the entry index and the reason. The
  update report gives them as `abut_block_reasons` does.

`extents.rs` `refresh_faults`: the regions of each coordinate of a fault are
`[cuts + abuts + regions, cuts + regions, cuts + regions]` (Python shares one list
for the 3 members). So the displacement query and the restore of the acted-on
features use them (FR-010).

### D10. Save and load (FR-012; S5; OP12)

`fields_file.rs`: `SolvedFields` gets `pub regions: BTreeMap<String,
BTreeMap<usize, RegionFrame>>`; `write_solved_fields_full`; `load_solved_fields`
reads the optional `regions` key (finite numbers only, as `fold_info`).
`api.rs` `save_with_fields` writes `region_frames` with `write_solved_fields_full`.

`load.rs` `model_from_fields`:

- A `DomainFault` loads as a foliation: not blocked, the faults of its list loaded,
  a saved field.
- A fault with `regions` loads if its region sources are loaded.
- The frames come from the file; a missing frame is set by `region_frame` from the
  loaded fields.

### D11. Impact (FR-011; S5)

No change of `impact.rs` or `edit.rs` is planned. The tests of US3 and SC-004 check:
a data edit of the domain fault gives 1 solve (the cropped features get
`ExtentOnly` by the `Cut` relation); a crop or region edit of a foliation gives 0
solves; a region edit of a fault gives 1 solve for each feature that it acts on and
none of the frame; a new solve of the domain fault that crops a fault solves the
features that the fault acts on. If a test fails, the fix is in `propagate` and the
task reports it.

### D12. Converter (FR-023; S6; OP2)

`examples/convert_recipe/convert.rs`: the rules (c) and (d) of OP2. A v2 domain
fault stays a free declared feature with its own keys; no domain fault event. Each
kept or dropped item is in the notes, as today.

### D13. Python references and golden tests (FR-002, SC-001 to SC-003, SC-008; S6; OP14, OP15)

- `tests/model_golden/analytic.py`: `_domain_fault()` (a domain fault plane, a group
  on each side, each group a flat foliation, built in the Python order so that the
  older group is cropped to `>= 0` and the younger to `<= 0`) and `_regions()` (one
  foliation with a `positive` region and one fault with a `negative` region, each
  with a stated point and vector, and a second foliation region with no point and no
  vector). Register `domain_fault` and `regions` in `MODELS`, `_CHECKS`,
  `cases.py` `ANALYTIC_CASES`. Run `regenerate.py --write --reason "spec 026"` for
  `an_domain_fault` and `an_regions`. Add `an_domain_fault` to `stages/010.yaml` and
  `stages/011.yaml` if `case_tags` gives it no excluded tag.
- `tests/native/make_instruction_fixtures.py`: the domain fault of
  `an_domain_fault` and of `onlap_domain` in `CASES` (OP15).
- New fixture script `tests/native/make_onlap_domain.py` (OP14).
- New Rust test files: `tests/golden_domain_fault.rs` (`an_domain_fault`,
  `onlap_domain`: instructions, ids, values, 0 Python calls) and
  `tests/golden_regions.rs` (`an_regions`: values and ids inside the support of
  each region source, FR-007 difference 2), in the pattern of
  `golden_splay_fault.rs`.

### D14. Analytic tests and closing (SC-009 to SC-011, FR-018; S7)

- `tests/domain_fault.rs`: SC-009 (a v3 recipe with a domain fault event at x = 0,
  2 groups in the positive list, 1 in the negative list, basement on, a 20 × 20 × 20
  grid); SC-010 (the displacement of an older fault in the positive list is 0 on
  the negative side; the FR-016 error); SC-011 (PLI and P2 domain faults, each with
  a crop of 1 group); the load errors of D1 and D3.
- `ROADMAP.md`: decision entry for the domain fault event and the FR-007
  differences (FR-018), and the new step row.
- `specs/README.md`; `verification.md` from the final commit.

## Files

| Component | Files |
|---|---|
| History | `src/history/mod.rs`, `src/history/resolve.rs`, `src/history_edit.rs`, `src/relations.rs`, `src/edit.rs` |
| Build | `src/instructions/mod.rs`, `src/api.rs`, `src/extents.rs`, `src/recipe.rs`, `src/mesh/field.rs` |
| Lookup | `src/model/mod.rs`, `src/model/eval.rs`, `src/groups.rs` |
| Regions | `src/fault/region.rs`, `src/region_frame.rs` (new), `src/lib.rs` |
| Save and load | `src/fields_file.rs`, `src/load.rs`, `src/impact.rs` (only if a D11 test fails) |
| Converter | `examples/convert_recipe/convert.rs`, `tests/convert_v2.rs` |
| Python references | `tests/model_golden/analytic.py`, `tests/model_golden/cases.py`, `tests/model_golden/stages/010.yaml`, `tests/model_golden/stages/011.yaml`, `tests/model_golden/cases/an_domain_fault/*`, `tests/model_golden/cases/an_regions/*`, `tests/native/make_instruction_fixtures.py`, `tests/native/make_onlap_domain.py` (new), `packages/loop_model_core/tests/data/instructions/*`, `packages/loop_model_core/tests/data/onlap_domain/*` (new) |
| Rust tests | `tests/history_domain.rs` (new), `tests/domain_fault.rs` (new), `tests/regions.rs` (new), `tests/update_domain_fault.rs` (new), `tests/golden_domain_fault.rs` (new), `tests/golden_regions.rs` (new); changed: the tests that use a domain fault or a `regions` entry to get a blocked feature (`tests/instructions.rs`, `tests/update_fault.rs`, `tests/solved_fields.rs`, `tests/unconformity.rs`, `tests/update_abutting_fault.rs`, `tests/update_faulted_fault.rs`, `tests/update_splay_fault.rs`, unit tests in `src/instructions/mod.rs`) |
| Python bug fixes | `LoopStructural/modelling/core/_recipe_loader.py`, `LoopStructural/utils/regions.py`, `tests/unit/modelling/test_region_loader_026.py` (new) |
| Docs | `ROADMAP.md`, `specs/README.md`, `specs/026-native-domain-faults-regions/baseline.md` (new), `specs/026-native-domain-faults-regions/verification.md` (new) |

Test paths without a package name are under `packages/loop_model_core/`.

## Tests that change

A test that uses a domain fault or a `regions` entry only to get a blocked feature
changes to a reason that stays: a region source that is a fold frame (D9), or a
region entry on a fold kind. If no reason fits, the test asserts the new
behaviour and the task reports it.

## Requirement coverage

| Req | Plan part | Test |
|---|---|---|
| FR-001 | D6 (`prepared_data`) | `domain_fault.rs`, golden |
| FR-002 | D13, OP15 | `golden_domain_fault.rs` |
| FR-003 | D6 (methods, `faults`, `cut_by`) | `domain_fault.rs` (SC-011) |
| FR-004 | D6 (valid cut source) | `domain_fault.rs` |
| FR-005 | D3 (crops, domain crops) | `history_domain.rs` |
| FR-006 | D5, D6 | `domain_fault.rs` (SC-009) |
| FR-007 | D7, D9; OP5, OP6 | `regions.rs`, `golden_regions.rs` |
| FR-008 | D7, D9; OP9 | `regions.rs` |
| FR-009 | D8; OP7 | `regions.rs` (SC-006) |
| FR-010 | D9 (`refresh_faults`) | `regions.rs` |
| FR-011 | D11 | `update_domain_fault.rs` (SC-004) |
| FR-012 | D10; OP12 | `update_domain_fault.rs` (SC-007) |
| FR-013 | D6, D9 | `regions.rs`, changed tests |
| FR-014 | D13 | `golden_domain_fault.rs` (SC-008) |
| FR-015 | D2, D3, D4 | `history_domain.rs`, `domain_fault.rs` (SC-010) |
| FR-016 | D6; OP13 | `domain_fault.rs` (SC-010) |
| FR-017 | D1 | `history_domain.rs` (a recipe without the event) |
| FR-018 | D14 | review |
| FR-019 | D1 | `history_domain.rs` |
| FR-020 | D3 (`split_groups`) | `history_domain.rs` |
| FR-021 | D1 item 5, D3 | `history_domain.rs` |
| FR-022 | D5; OP10 | `domain_fault.rs` (SC-009) |
| FR-023 | D12 | converter test, golden |
| SC-001 | D13 | `golden_domain_fault.rs`, `golden_regions.rs` |
| SC-002 | D13 | same |
| SC-003 | D13 | `golden_regions.rs`, `golden_domain_fault.rs` |
| SC-004 | D11 | `update_domain_fault.rs` |
| SC-005 | D7, D9 | `regions.rs` |
| SC-006 | D8 | `regions.rs` |
| SC-007 | D10 | `update_domain_fault.rs` |
| SC-008 | D13 | `golden_domain_fault.rs` (`PanicFactory` not used; no Python process) |
| SC-009 | D14 | `domain_fault.rs` |
| SC-010 | D14 | `domain_fault.rs` |
| SC-011 | D14 | `domain_fault.rs` |

No gap.

## Limits

- A region entry on a fold kind or a splay host stays blocked (spec "Out of scope").
- The Python references of the regions come from the pure Python path (spec risk).
- OP2 (b) and the domain crops are an extension of spec 020 FR-003 and of the
  history rule "the history gives this value". `ROADMAP.md` records them with
  FR-018.

## Handover

For spec 028 and later specs:

- **Event.** `HistoryEvent::DomainFault(DomainFaultEvent { feature, positive,
  negative })`; `DomainSide { fault, positive }`; `HistoryGroup::path`;
  `History::domains`.
- **Lookup.** `Group::bottom`; `ModelSnapshot::lookup`.
- **Build.** `buildable_scalar`, `ScalarView`; a domain fault is built in the
  foliation branch of `build_native`.
- **Regions.** `Region::FeatureSign`; `SupportField::value_extended`;
  `RegionFrame`, `region_frame`; `Model::region_frames`; `region_block_reasons`.
- **Fields file.** The optional `regions` key; `write_solved_fields_full`.
