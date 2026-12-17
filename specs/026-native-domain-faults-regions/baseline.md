# Baseline test results (T001)

Commit: 97408bd39bd6848784c6455205bbe04b4411d991 (HEAD, docs-only descendant of merge commit 3507e9d0).
`git diff --stat 3507e9d0 HEAD -- packages` is empty. The cargo and loop_interpolation pytest runs were made on 3507e9d0.

## Cargo (release, `--no-fail-fast`)

| Package and command | Passed | Failed | Ignored | Targets |
| --- | --- | --- | --- | --- |
| loop_interpolation_core: `cargo test --release --no-fail-fast` | 306 | 0 | 14 | 30 |
| loop_model_core: `cargo test --release --no-fail-fast` | 1203 | 1 | 18 | 51 |
| loop_model_core: `cargo test --release --features parallel --no-fail-fast` | 1203 | 1 | 18 | 51 |

Failed test (both model core runs, in `tests/update_fault.rs`):
- `gold_uncut_advanced_1_gives_the_reference_unit_ids`

## Ruff

`ruff check LoopStructural packages` -> 50 errors (8 fixable with `--fix`).

## Pytest

- `pytest tests/model_golden -q -p no:cacheprovider`: 66 passed, 0 failed, 0 skipped, 50 deselected. Failed tests: none.
- `pytest packages/loop_interpolation/tests`: 744 passed, 0 failed, 34 skipped. Failed tests: none.

## Context for T013

Command: `git grep -n -e domain_fault -e '"regions"' packages/loop_model_core/tests packages/loop_model_core/src/instructions/mod.rs`
(JSON fixture lines are very long and are shown here as file names only.)

Rust hits (file:line):
- src/instructions/mod.rs:459 (`"regions"`)
- tests/edit.rs:611, 612, 639, 648, 1029 (`domain_fault`); 676 (`"regions"`)
- tests/engine_update.rs:75; tests/fold_build.rs:1815; tests/impact.rs:346; tests/recipe_read.rs:118; tests/solved_fields.rs:924; tests/update_foliation.rs:239; tests/update_splay_fault.rs:339 (`"regions"`)
- tests/instructions.rs:746, 753, 758, 822, 851 (`"regions"`)
- tests/relations.rs:209 (`domain_fault`); 238, 270, 482, 519, 613 (`"regions"`)
- tests/unconformity.rs:557, 652, 684 (`"regions"`)
- tests/update_abutting_fault.rs:330, 331 (`domain_fault`); 302 (`"regions"`)
- tests/update_fault.rs:693, 695 (`domain_fault`); 677, 2425 (`"regions"`)
- tests/update_faulted_fault.rs:360, 366 (`domain_fault`); 344, 353, 389 (`"regions"`)

JSON fixtures with a hit (tests/data/instructions/):
- an_fault_throw__anisotropy.json
- ex_fault_4_minor_axis_3__updates.json
- inline_fault_force_mesh.json
- inline_fault_points_pitch.json
- rotated_box.json

## Precondition checks

- `src/history/mod.rs:52` has `pub enum HistoryEvent`; it has no `DomainFault` variant.
- `src/fault/region.rs` has `Region::Sign` (line 12).
- `src/instructions/mod.rs:160` has `Feature::DomainFault(_) => true` in `blocked_features`.
