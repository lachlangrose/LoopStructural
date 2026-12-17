# Measurements of spec 030

<!-- Written in ASD-STE100 Simplified Technical English. -->

## T005: cost of one P2 iteration, implicit and assembled normal matrix

| Item | Value |
|---|---|
| Machine | Intel Core i7-12700H (14 cores, 20 threads), 15 GiB RAM visible to WSL2, Ubuntu 24.04.1 LTS on WSL2 (kernel 6.6.87.2-microsoft-standard-WSL2) |
| Date | 2026-12-18, 08:00 to 08:40 (ACDT) |
| Before | commit `c2bd194f` (P2 solves on the implicit `NormalOperator`), throw-away worktree |
| After | commit `6f6517fa` (T005: P2 with no bounds solves on the assembled normal matrix) |
| Program | `target/release/examples/fault_frame_times tests/model_golden/cases/an_fault_throw/recipe.yaml P2` (release, `LoadOptions { threads: 1 }`) |
| Runs | 1 run of each (a run takes more than 60 s). The 2 runs ran one after the other. No other build, test or study ran on the machine (load average 1.9 at the start, 1.0 between the runs). |

The program prints the seconds of each job (`UpdateReport::build_seconds`). It
does not print the iterations. The iterations are from the `update_mesh_fault`
runs of the same code: before, the T001 baseline (implicit); after, the T004
run (assembled). Those runs used the default thread count, not 1 thread, so
the counts can differ a little from the counts of these runs. The effect on
the seconds of one iteration is small (the counts of the two paths differ by
less than 7 % for each coordinate, 0.3 % for the frame).

| Job | Before: seconds | Before: iterations | Before: ms / iteration | After: seconds | After: iterations | After: ms / iteration |
|---|---|---|---|---|---|---|
| `fault__0` | 1129.5 | 92185 | 12.25 | 362.7 | 92201 | 3.934 |
| `fault__1` | 80.1 | 6654 | 12.04 | 23.9 | 6211 | 3.849 |
| `fault__2` | 628.8 | 52886 | 11.89 | 209.9 | 52907 | 3.967 |
| Frame (sum) | 1838.4 | 151725 | 12.12 | 596.5 | 151319 | 3.942 |

Wall time of the program: before 1774 s, after 576 s. Peak memory: before
0.47 GiB, after 0.56 GiB.

Result: the assembled normal matrix makes one P2 iteration 3.07 times
faster (12.12 ms to 3.94 ms). The `an_fault_throw` P2 frame takes 596 s (9.9
min) on this machine. SC-002 needs 120 s or less, so the iterations must
also go down by about 5 times (with the same cost of one iteration).

Note: on the 80k P2 system the two paths do not give exactly the same
iterations (sum 151725 implicit, 151319 assembled). The order of the
additions is different, and the system is badly conditioned (`kappa` about
1.6e9). The `check_frame` parity checks pass on both paths. The small unit
test of T005 gives the same iterations on both paths.
