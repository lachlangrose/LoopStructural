# Verification (T018)

Record only. No code was changed.

- Date: 2026-12-20
- Machine: Apple M2 Pro, arm64, Darwin 24.6.0
- Commit: `c7071d5b46d43f7e9fc76afe21b50ca5d075c786` (branch `feat/032-native-intrusions`)
- Baseline: `baseline.md` (commit `85d6c8be`)

## Commands

| Command | Directory | Result |
| --- | --- | --- |
| `cargo test --release --no-fail-fast` (run at `11a27626`, end of wave 6) | `packages/loop_model_core` | 68 test binaries, 1484 passed, 1 failed, 24 ignored. The one failure is in the baseline. |
| `cargo test --release --no-fail-fast --test intrusion_story2 --test intrusion_weights --test intrusion --test intrusion_cut --test intrusion_load` (run at HEAD) | `packages/loop_model_core` | `intrusion` 7 passed, 1 ignored. `intrusion_cut` 13 passed. `intrusion_load` 20 passed. `intrusion_story2` 9 passed. `intrusion_weights` 0 passed, 1 ignored. 0 failed. |
| `cargo clippy --all-targets -- -D warnings` | `packages/loop_model_core` | Pass, no warning. |
| `cargo fmt --check` | `packages/loop_model_core` | Pass, no difference. |
| `maturin develop --release` | `packages/loop_model_core_py` | Pass. The Python extension is built from HEAD. |
| `.venv/bin/python -m pytest -q -rfE -p no:cacheprovider` | repository root | 3850 passed, 30 failed, 130 skipped, 117 deselected (27 min 22 s). |
| `.venv/bin/python -m pytest -q tests/unit/modelling/intrusions/` | repository root | 9 passed, 0 failed. |

Between `11a27626` and HEAD only these changed: the new test files `tests/intrusion_story2.rs` and `tests/intrusion_weights.rs`, two doc-comment lines in `src/instructions/mod.rs`, and documents. The intrusion test binaries were run again at HEAD.

## Comparison with baseline.md

### Cargo

| Item | Baseline | Now |
| --- | --- | --- |
| Test binaries | 65 | 68 |
| Passed | 1432 | 1484 |
| Failed | 1 | 1 |
| Ignored | 23 | 24 |

The one failure is `gold_uncut_advanced_1_gives_the_reference_unit_ids` in `tests/update_fault.rs`. It is also in the baseline. The passed count is 52 higher and the ignored count is 1 higher, because of the new intrusion tests.

### Pytest

| Item | Baseline | Now |
| --- | --- | --- |
| Passed | 3850 | 3850 |
| Failed | 30 | 30 |
| Skipped | 130 | 130 |
| Deselected | 117 | 117 |

The 30 names of the failing tests are the same as the 30 names in `baseline.md`. A script compared the two lists. It found no name that is only in the new run.

## New failures

None.

## Results

- SC-003 (no new failure on the full suite): met. Cargo and pytest show the same failures as `baseline.md` and no other.
- FR-017 (the Python intrusion path does not change): met. The 9 tests in `tests/unit/modelling/intrusions/` pass.

## SC-006: sill build time

The command `cargo test --release --test intrusion us1_the_sill_is_built -- --nocapture` ran the test `us1_the_sill_is_built_and_is_not_an_event_that_is_not_built`. It passed in 6.17 s on the machine above. The test does not print a separate build time. The 6.17 s covers the build of the sill and the checks of the test, so the build time is below 6.17 s.
