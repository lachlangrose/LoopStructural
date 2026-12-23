# Cascade impact of 035 (and 036)

Source: `specs/035-native-frame-direction-distance/spec.md` and
`specs/036-fdi-gradient-rate-rows/spec.md` (new, not committed; the whole
spec is the change). Date: 2026-12-21.

Change list:

- 035 FR-001: the new frame model (direction `t` and distance `T`) is the
  engine default.
- 035 FR-015: one model setting selects the old model.
- 035 FR-017: the Python parity rules of 019, 021 and 025 apply with the
  old-model setting.
- 035 FR-014: two new optional recipe keys (the old-model setting, the fold
  `Σ`). No recipe version change.
- 035 FR-009: a direction query; the gradient query stays the gradient of `T`.
- 036 FR-002: the FDI rate row `∇f·t/|t| = |t|`. It replaces spec 004 for
  this row.

| # | Target | File | Place | Change | Source of the change | Type |
|---|---|---|---|---|---|---|
| 1 | 019 | spec.md | FR-002, Clarifications | Add: since spec 035, the Python agreement of the fault frame applies with the old-model setting of spec 035 FR-015. With the default, coordinates 1 and 2 differ from Python by design. Add a dated cascade note. | 035 FR-001, FR-017 | mechanical |
| 2 | 021 | spec.md | FR-004, SC-011, Clarifications | Same note as row 1 for mesh fault frames and the fault golden results. | 035 FR-001, FR-017 | mechanical |
| 3 | 025 | spec.md | FR-003, FR-008, SC-001 to SC-003, Clarifications | Same note as row 1 for fold frames, the fold axis, the rotation angles and the profile fit. | 035 FR-001, FR-010, FR-017 | mechanical |
| 4 | 020 | spec.md | Clarifications | Add: spec 035 adds two optional recipe keys (the old-model setting in the model settings, and the `Σ` of a fold frame). The recipe version stays 3. A recipe with a new key fails in an older engine. | 035 FR-014 | mechanical |
| 5 | 028 | spec.md | FR-004 | The Python object evaluates the gradients of a feature. Spec 035 adds a direction query to the engine. Does the object expose it? | 035 FR-009 | decision |
| 6 | 004 | spec.md, plan.md, tasks.md | FR-003, FR-011, FR-012 | Spec 004 gives a row with a target the meaning `v·∇f = b` (the rate depends on `|v|`). Spec 036 gives `∇f·t/|t| = |t|`. Two meanings of one row are the defect that the investigation found. | 036 FR-002 | decision |

## Target status

- 019, 020, 021, 025, 028: built (each has `verification.md`). Rows 1 to 4
  add notes only. The work (the old-model setting and the parity runs with
  it) is in the tasks of spec 035. No new task in the targets. No `Blocked
  by` line changes.
- 004: Draft, not built. Row 6 can change its plan and tasks.

## Answers

- 2026-12-21: rows 1 to 4: apply all. Applied (notes at the end of each spec).
- 2026-12-21: row 5: not now. Applied as a note in 028; FR-004 does not change.
- 2026-12-21: row 6: align spec 004 to one meaning. Applied: 004 FR-003, a
  cascade section in 004 spec.md, and plan D2. The 004 tasks do not change
  (they test "a targeted family", and the meaning comes from FR-003).
- Second-order round: no outward change. The fold rows of 004 use a unit
  `dgz`, so the 004 fold results and its golden checks do not change.
