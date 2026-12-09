# Cascade impact of 020-geological-history

Source: `specs/020-geological-history/spec.md` (new, uncommitted, on
`feat/017-native-foliation-build`). Base: `HEAD` (the whole spec is new).
Targets read from `origin/feat/018-native-unconformity` at `327f26a1`.

Change list of the source:

- C1: relations between faults and units, and between unconformities and
  faults, come from the position in the history; an explicit list wins.
  Relations between faults stay explicit. This changes the rule "no relation
  from order or age" of specs 016, 018 and 019.
- C2: recipe version 3 with one history replaces `stratigraphic_column`,
  `group_mapping` and the stratigraphic `unconformities` list. The model reads
  and saves version 3 only. A converter converts version 2. The test recipes
  of specs 016 to 019 are converted (020 FR-023).
- C3: the criteria "Python 1.x loads the saved model" go away.
- C4: a column marker and the unconformity list cannot disagree in version 3.
  The unconformity surfaces follow 020 FR-027.
- C5: the unit lookup: the top unit is open above, the basement is below, a
  contact gets the unit above. Reference ids near a boundary can change.

| # | Target | File | Place | Change | Source of the change | Type |
|---|---|---|---|---|---|---|
| 1 | 016 | spec.md | FR-002, Decisions | Add a note "Changed by spec 020": the position in the history gives fault/unit and unconformity/fault relations; fault/fault relations stay explicit | C1 | mechanical |
| 2 | 016 | spec.md | Story 4 scenario 2, SC-002 (Python loads 100 % of saved cases) | Add a note: superseded by spec 020; the model saves version 3 only | C2, C3 | mechanical |
| 3 | 016 | spec.md | Column and `group_mapping` rules (FR-005, edits of the column) | Add a note: in version 3 the history replaces the column and `group_mapping` (spec 020) | C2 | mechanical |
| 4 | 017 | spec.md | SC-005 ("Python loads the saved FDI and PLI models"), FR-010 | Add a note: superseded by spec 020; save in version 3 only | C2, C3 | mechanical |
| 5 | 017 | spec.md | FR-005, edge cases and clarification "group loses its foliation: ids -1" | Add a note: spec 020 changes the unit lookup (open top, basement, contact rule) | C5 | mechanical |
| 6 | 018 | spec.md | Decisions ("derives no cut from the order or the age") | Add a note "Changed by spec 020" (as row 1) | C1 | mechanical |
| 7 | 018 | spec.md | FR-006, story 1 scenario 7, SC-004 (column disagreement) | Add a note: no disagreement can exist in version 3; spec 020 removes the report | C4 | mechanical |
| 8 | 018 | spec.md | SC-005 ("Python loads the saved FDI and PLI models") | Add a note: superseded by spec 020 | C3 | mechanical |
| 9 | 019 | spec.md | Context ("independent faults"), Decisions ("A relationship comes only from an explicit statement", "A fault acts on a feature only when the recipe or an edit says so") | Change: a fault acts on each older group by its position in the history, and an explicit list wins (020 FR-025); relations between faults stay explicit (020 FR-014) | C1 | mechanical |
| 10 | 019 | spec.md | Story 2 scenario ("faults apply in the order of the fault list of the foliation") | Change: the restore order follows the stated relations between faults, then the order of the history (020 FR-016) | C1 | mechanical |
| 11 | 019 | spec.md, tasks.md | SC-005 ("Python loads the saved model"), T036 | Remove the Python load part of SC-005. Mark T036 as removed (id not reused) | C3 | mechanical |
| 12 | 019 | spec.md, plan.md, tasks.md | Build order and test recipes | Is 019 built after 020 on version 3 recipes, or before 020 on version 2? | C2 | decision |
| 13 | 016, 017, 018 | spec.md, tasks.md | All three are built | Where does the code rework (version 3 reader, no version 2 read, no disagreement report, new lookup) live: in the plan of 020, or as new tasks of each spec? | C2, C4, C5 | decision |
| 14 | 019 | tasks.md | Context that names `UpdateReport::disagreements` | If row 12 is "after 020": remove the reference, because 020 removes the field | C4 | mechanical |

## Status of each target

- 016-rust-recipe-model: built (26 of 26 tasks done). No `Blocked by` changes.
- 017-native-foliation-build: built (25 of 25 tasks done). No `Blocked by`
  changes.
- 018-native-unconformity: built except T020 (final checks). No `Blocked by`
  changes.
- 019-native-fault: tasked, not built (0 of 38 tasks done). If row 12 is
  "after 020", its first tasks get `Blocked by: spec 020`.

## Where the targets are

Specs 018 and 019 exist only on `feat/018-native-unconformity`. This checkout
(`feat/017-native-foliation-build`) has older copies of 016 and 017. The
worktree rules do not let a document skill make a worktree or switch the
branch of the main checkout. The user must choose where to apply.

## Answers (2026-12-09, maintainer)

- Where: a new worktree `../LoopStructural.rs-018` on
  `feat/018-native-unconformity`. Spec 020 moves there.
- Mechanical rows 1 to 11 and 14: apply all.
- Row 12: 019 is built after 020, on version 3 recipes.
- Row 13: the rework lives in the plan of 020. Built specs get notes only.
