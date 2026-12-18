# Verification of spec 030

Spec: `specs/030-p2-frame-solve-speed/`. Branch: `feat/030-p2-frame-solve-speed`.

## Measurements (T006, FR-001)

### Run conditions

- Study script: commit `6f6517fa` (T002).
- Dates: 2026-12-17 and 2026-12-18.
- Machine: Intel Core i7-12700H (14 cores, 20 threads), 15 GiB RAM, WSL2, Ubuntu 24.04.1 LTS on WSL2.
- The 4 PLI runs ran one at a time. The 4 P2 runs ran at the same time.
- Other heavy jobs ran on the machine (load average 30 to 120). The run seconds are not timing results and are not given here.
- Peak memory of one run: 1.06 to 1.13 GB (PLI), 1.43 to 1.46 GB (P2).
- Command for each case and method:
  `python tests/native/study_p2_frame_solve.py measure --case CASE --method {PLI,P2} --out specs/030-p2-frame-solve-speed/study`
- Cases: `an_fault_throw`, `an_fault_tip`, `ex_fault_1_fault_only`, `ex_basic_7_fault_parameters_a`.
- Output: 8 files `study/measure__CASE__METHOD.json`. Each solve converged.

### Self-check

All 8 runs ended with exit code 0. No self-check failed.

- `an_fault_throw` PLI: the counts are the same as the spec 029 Python counts (7052, 1342, 2877 for c0, c1, c2).
- `an_fault_throw` P2: 78907 against 78943 (c0), 6426 against 6405 (c1, 0.3 %), 32329 against 32313 (c2).
- The script has no reference counts for the other 3 cases. They were compared with the table "Python solve" in `specs/029-pli-orthogonal-weight/verification.md` (in solve order c0, c2, c1):
  - `an_fault_tip` PLI: same counts (6694, 1378, 3315). P2: 78907, 6386, 42715 against 78943, 6380, 42818.
  - `ex_fault_1_fault_only` PLI: 7640, 1340, 3207 against 7640, 1340, 3208. P2: 119258, 6768, 76237 against 119201, 6770, 76021.
  - `ex_basic_7_fault_parameters_a` PLI: same counts (7289, 1239, 2797). P2: 142494, 6187, 34201 against 142470, 6188, 34195.

The tables use these columns: nodes (dof), Jacobi iterations, `lambda_min`, `lambda_max`, `kappa` (`lambda_max / lambda_min`),
diagonal max/min, and the row-norm max/min of each family. A cell "-" means the family is not in that system.
No system has gradient or other rows. Orthogonal rows exist for c1 and c2 only.
`ex_basic_7_fault_parameters_a` c0 has no value rows.

### PLI

| Case | c | nodes (dof) | Jacobi iterations | lambda_min | lambda_max | kappa | diagonal max/min | row regularisation max/min | row value max/min | row gradient max/min | row orthogonal max/min | row norm max/min | row other max/min |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `an_fault_throw` | c0 | 56448 | 7052 | 2.837e-08 | 2.291 | 8.078e+07 | 16.61 | 1.549 | 1 | - | - | 1 | - |
| `an_fault_throw` | c1 | 56448 | 1342 | 1.112e-08 | 2.153 | 1.937e+08 | 18.06 | 1.549 | 1 | - | 1 | 1 | - |
| `an_fault_throw` | c2 | 56448 | 2877 | 7.949e-09 | 2.147 | 2.702e+08 | 15.05 | 1.549 | 1 | - | 1 | 1 | - |
| `an_fault_tip` | c0 | 55080 | 6694 | 2.897e-08 | 2.291 | 7.909e+07 | 16.99 | 1.555 | 1 | - | - | 1 | - |
| `an_fault_tip` | c1 | 55080 | 1378 | 5.02e-09 | 2.163 | 4.309e+08 | 18.72 | 1.555 | 1 | - | 1 | 1 | - |
| `an_fault_tip` | c2 | 55080 | 3315 | 4.322e-07 | 2.217 | 5.13e+06 | 16.14 | 1.555 | 1 | - | 1 | 1 | - |
| `ex_fault_1_fault_only` | c0 | 55080 | 7640 | 6.504e-08 | 2.291 | 3.523e+07 | 17.54 | 1.56 | 1 | - | - | 1 | - |
| `ex_fault_1_fault_only` | c1 | 55080 | 1340 | 3.744e-06 | 2.164 | 5.778e+05 | 21.22 | 1.56 | 1 | - | 1 | 1 | - |
| `ex_fault_1_fault_only` | c2 | 55080 | 3207 | 3.453e-07 | 2.173 | 6.294e+06 | 16.16 | 1.56 | 1 | - | 1 | 1 | - |
| `ex_basic_7_fault_parameters_a` | c0 | 57040 | 7289 | 6.854e-09 | 2.291 | 3.343e+08 | 14.67 | 1.564 | - | - | - | 1 | - |
| `ex_basic_7_fault_parameters_a` | c1 | 57040 | 1239 | 6.347e-09 | 2.02 | 3.182e+08 | 17.9 | 1.564 | 1 | - | 1 | 1 | - |
| `ex_basic_7_fault_parameters_a` | c2 | 57040 | 2797 | 1.022e-06 | 2.263 | 2.215e+06 | 16.55 | 1.564 | 1 | - | 1 | 1 | - |

### P2

| Case | c | nodes (dof) | Jacobi iterations | lambda_min | lambda_max | kappa | diagonal max/min | row regularisation max/min | row value max/min | row gradient max/min | row orthogonal max/min | row norm max/min | row other max/min |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `an_fault_throw` | c0 | 80410 | 78907 | 2.948e-09 | 4.633 | 1.572e+09 | 239.4 | 29.19 | 1 | - | - | 1 | - |
| `an_fault_throw` | c1 | 80410 | 6426 | 4.97e-09 | 3.948 | 7.943e+08 | 235 | 29.19 | 1 | - | 1 | 1 | - |
| `an_fault_throw` | c2 | 80410 | 32329 | 1.536e-09 | 4.011 | 2.612e+09 | 182.1 | 29.19 | 1 | - | 1 | 1 | - |
| `an_fault_tip` | c0 | 80410 | 78907 | 2.948e-09 | 4.633 | 1.572e+09 | 239.4 | 29.19 | 1 | - | - | 1 | - |
| `an_fault_tip` | c1 | 80410 | 6386 | 4.971e-09 | 3.948 | 7.942e+08 | 235 | 29.19 | 1 | - | 1 | 1 | - |
| `an_fault_tip` | c2 | 80410 | 42715 | 3.258e-09 | 4.011 | 1.231e+09 | 182.1 | 29.19 | 1 | - | 1 | 1 | - |
| `ex_fault_1_fault_only` | c0 | 80410 | 119258 | 1.397e-09 | 4.233 | 3.03e+09 | 272.3 | 29.19 | 1 | - | - | 1 | - |
| `ex_fault_1_fault_only` | c1 | 80410 | 6768 | 5.254e-07 | 3.956 | 7.529e+06 | 410.2 | 29.19 | 1 | - | 1 | 1 | - |
| `ex_fault_1_fault_only` | c2 | 80410 | 76237 | 5.058e-10 | 4.08 | 8.066e+09 | 161.6 | 29.19 | 1 | - | 1 | 1 | - |
| `ex_basic_7_fault_parameters_a` | c0 | 83054 | 142494 | 4.666e-10 | 4.121 | 8.832e+09 | 88.43 | 29.18 | - | - | - | 1 | - |
| `ex_basic_7_fault_parameters_a` | c1 | 83054 | 6187 | 5.634e-09 | 3.823 | 6.785e+08 | 284.6 | 29.18 | 1 | - | 1 | 1 | - |
| `ex_basic_7_fault_parameters_a` | c2 | 83054 | 34201 | 3.439e-09 | 3.963 | 1.153e+09 | 252.9 | 29.18 | 1 | - | 1 | 1 | - |

### Frame sums

| Case | PLI sum iterations | P2 sum iterations | P2/PLI iterations | P2/PLI kappa (c0) | P2/PLI nodes |
|---|---|---|---|---|---|
| `an_fault_throw` | 11271 | 117662 | 10.44 | 19.45 | 1.424 |
| `an_fault_tip` | 11387 | 128008 | 11.24 | 19.87 | 1.46 |
| `ex_fault_1_fault_only` | 12187 | 202263 | 16.6 | 86.01 | 1.46 |
| `ex_basic_7_fault_parameters_a` | 11325 | 182882 | 16.15 | 26.42 | 1.456 |

### Observations

1. The P2 iterations are 10.4 to 16.6 times the PLI iterations (sum of the 3 coordinates). The P2 node count is only 1.42 to 1.46 times the PLI node count.
2. `kappa` of c0 is 19 to 86 times larger for P2 than for PLI. It is 3.5e7 to 3.3e8 for PLI and 1.6e9 to 8.8e9 for P2.
3. `lambda_max` is almost constant for PLI: 2.291 for c0 in all 4 cases, 2.02 to 2.26 for c1 and c2. For P2 it is 3.82 to 4.63. `lambda_max` is about 1.8 to 2.0 times larger for P2.
4. `lambda_min` is between 4.7e-10 and 5.3e-7 for P2 and between 5.0e-9 and 3.7e-6 for PLI. All values are small. The `kappa` values are decided mostly by `lambda_min`, which varies by a factor of about 1e4 between systems while `lambda_max` varies by a factor of about 2.
5. The diagonal spread (max/min) is 14.7 to 21.2 for PLI and 88.4 to 410.2 for P2. For the same case and coordinate, the P2 spread is 6 to 19 times the PLI spread.
6. The regularisation row-norm spread is 1.55 to 1.56 for PLI and 29.2 for P2 (about 19 times larger). All other families (value, orthogonal, norm) have a spread of 1 (within 3e-14) in all systems that have them.
7. The regularisation rows are 499906 to 517950 for PLI and 594834 to 609810 for P2. The number of data rows is small: value 1 to 25, norm 3 to 30, and orthogonal (c1, c2) 5313 to 52650.
8. The P2 regularisation row-norm spread is the same in all 4 cases (29.18 to 29.19). The P2 diagonal spread and the P2 c0 iterations differ between cases (88.4 to 272.3 for c0; 78907 to 142494 iterations).
9. In all 8 runs, c1 has the smallest iteration count and c0 has the largest. The P2 c0 count is 12.3 to 23.0 times the P2 c1 count. The PLI c0 count is 4.9 to 5.9 times the PLI c1 count.
10. The order of `kappa` does not match the order of iterations. Example: `an_fault_throw` P2 c1 has kappa 7.9e8 and 6426 iterations; `ex_fault_1_fault_only` P2 c1 has kappa 7.5e6 and 6768 iterations.
11. `an_fault_throw` and `an_fault_tip` have the same P2 c0 system numbers (iterations 78907, kappa 1.572e9, diagonal spread 239.4) and the same P2 c1 `lambda_max` (3.948) and diagonal spread (235).

## Variants (T008, FR-002, FR-003)

### Run conditions

- Study script: commit `ef21623f`. Date: 2026-12-18, 09:17 to 09:47 ACDT.
- Machine: Intel Core i7-12700H (14 cores, 20 threads), 15 GiB RAM, WSL2, Ubuntu 24.04.1 LTS on WSL2.
- Cases (answer A1): `an_fault_throw` and `ex_basic_7_fault_parameters_a`. The other 2 cases have only the `measure` results (T006).
- The system cache of each case was built with `variants --save-systems` (2 Python builds: base and measure factor 1). The build took 1319 s (`an_fault_throw`) and 1908 s (`ex_basic_7_fault_parameters_a`).
- Each direct reference solve took about 50 s and 2.7 to 3.4 GB. Its scaled residual is 2e-14 to 5e-13.
- Each variant ran in its own process with `OPENBLAS_NUM_THREADS=1`, 6 processes at a time, from the cache:
  `python tests/native/study_p2_frame_solve.py variants --case CASE --load-systems DIR --only V --maxiter 20000 --out specs/030-p2-frame-solve-speed/study`
- `jacobi` ran once with no cap. It measures the error of today's solution (section "Error of today's P2 solution").
- Output: `study/variants__an_fault_throw.json` and `study/variants__ex_basic_7_fault_parameters_a.json`.
- The seconds in the JSON files come from a shared machine (6 processes). They are not timing results and are not given in the tables. As a rough cost of one iteration: Jacobi and the system variants 4 to 7 ms, SSOR and IC(0) about 20 ms (about 3 times Jacobi).
- `ilu_bound` was not run (answer A2). No AMG variant and no multigrid variant was run (FR-003, OP1).

### Reading the tables

- A mark `*` is a capped run: it stopped at 20,000 iterations with `converged = false`. That variant needs more than 20,000 iterations for that coordinate. A sum with a capped run is a lower bound and is given as "> N". SC-001 is 10,000 for the sum of the 3 coordinates.
- `frame_change` and `ref_error` are the same number in the data: max|x - x_ref| / (max x_ref - min x_ref). `x_ref` is the sparse direct solve of the base system N.
- For the variants that keep the system (`jacobi`, `ssor_*`, `ic0`), `ref_error` is the solver error.
- For the variants that change the system (`equilibrate`, `reg_*`, `steep_*`, `no_measure`), `ref_error` mixes the solver error and the change of the system. Only `no_measure` has `ref_error_own` (against its own direct solve).
- `reg_x*` scales all regularisation blocks, including the `gradsteepness_*` blocks. `steep_x*` scales only the `gradsteepness_*` blocks. The two factors are not independent.
- `kappa` is the value that the study script computes from the CG (Lanczos) coefficients of the run, for the operator that the run used. For a capped run the estimate comes from the Krylov space that was reached. The smallest eigenvalue can be too large there, so `kappa` of a capped run can be too small. Use `kappa` of a capped run with care.

### Iterations

`an_fault_throw`

| Variant | c0 | c1 | c2 | sum |
|---|---|---|---|---|
| `jacobi` | 78886 | 6427 | 32320 | 117633 |
| `ssor_1.0` | 20000 * | 2326 | 10132 | > 32458 |
| `ssor_1.5` | 20000 * | 2698 | 13292 | > 35990 |
| `ic0` | 18231 | 1360 | 7027 | 26618 |
| `equilibrate` | 20000 * | 6346 | 20000 * | > 46346 |
| `reg_x0.1` | 20000 * | 20000 * | 20000 * | > 60000 |
| `reg_x10` | 20000 * | 5991 | 20000 * | > 45991 |
| `steep_x0.1` | 20000 * | 10045 | 20000 * | > 50045 |
| `steep_x10` | 14789 | 3051 | 9561 | 27401 |
| `no_measure` | 20000 * | 5384 | 20000 * | > 45384 |

`ex_basic_7_fault_parameters_a`

| Variant | c0 | c1 | c2 | sum |
|---|---|---|---|---|
| `jacobi` | 142477 | 6185 | 34236 | 182898 |
| `ssor_1.0` | 20000 * | 2160 | 12386 | > 34546 |
| `ssor_1.5` | 20000 * | 2716 | 15547 | > 38263 |
| `ic0` | 20000 * | 1205 | 7019 | > 28224 |
| `equilibrate` | 20000 * | 5998 | 20000 * | > 45998 |
| `reg_x0.1` | 20000 * | 20000 * | 20000 * | > 60000 |
| `reg_x10` | 20000 * | 5701 | 20000 * | > 45701 |
| `steep_x0.1` | 20000 * | 18399 | 20000 * | > 58399 |
| `steep_x10` | 20000 * | 2719 | 9013 | > 31732 |
| `no_measure` | 20000 * | 5584 | 20000 * | > 45584 |

`*` = capped at 20,000 iterations (`converged = false`).

Counts of the `jacobi` runs are the same as the T006 counts within 0.3 % (for example 78886 against 78907 for c0 of `an_fault_throw`).

### Kappa and error against the direct solve

`an_fault_throw`

| Variant | kappa c0 | kappa c1 | kappa c2 | ref_error c0 | ref_error c1 | ref_error c2 |
|---|---|---|---|---|---|---|
| `jacobi` | 1.57e+09 | 7.94e+08 | 2.61e+09 | 0.274 | 0.259 | 0.262 |
| `ssor_1.0` | 1.49e+08 | 8.05e+07 | 2.33e+08 | 0.268 | 0.868 | 0.952 |
| `ssor_1.5` | 2.11e+08 | 1.07e+08 | 2.65e+08 | 0.319 | 1.08 | 1.16 |
| `ic0` | 2.47e+08 | 2.78e+07 | 8.92e+07 | 0.509 | 0.492 | 0.617 |
| `equilibrate` | 5.71e+08 | 7.45e+08 | 1.93e+09 | 0.325 | 0.259 | 0.203 |
| `reg_x0.1` | 7.02e+08 | 4.19e+09 | 2.99e+08 | 0.402 | 0.635 | 0.514 |
| `reg_x10` | 6.25e+08 | 5.94e+08 | 1.82e+09 | 0.323 | 0.26 | 0.261 |
| `steep_x0.1` | 2.14e+08 | 4.2e+09 | 2.02e+08 | 0.541 | 0.252 | 0.506 |
| `steep_x10` | 7.56e+07 | 1.65e+08 | 2.63e+08 | 0.274 | 0.26 | 0.261 |
| `no_measure` | 6.49e+08 | 5.72e+08 | 1.47e+09 | 0.385 | 0.262 | 0.305 |

`ex_basic_7_fault_parameters_a`

| Variant | kappa c0 | kappa c1 | kappa c2 | ref_error c0 | ref_error c1 | ref_error c2 |
|---|---|---|---|---|---|---|
| `jacobi` | 8.83e+09 | 6.79e+08 | 1.15e+09 | 0.274 | 0.362 | 0.271 |
| `ssor_1.0` | 5.46e+08 | 8.28e+07 | 1.36e+08 | 0.233 | 1.09 | 0.651 |
| `ssor_1.5` | 5.69e+08 | 1.3e+08 | 2.15e+08 | 0.411 | 1.35 | 0.757 |
| `ic0` | 1.29e+09 | 2.46e+07 | 4.8e+07 | 0.525 | 0.465 | 0.531 |
| `equilibrate` | 3.43e+08 | 6.1e+08 | 5.43e+08 | 0.544 | 0.362 | 0.344 |
| `reg_x0.1` | 3.95e+08 | 9.22e+08 | 3.05e+08 | 0.543 | 0.691 | 0.512 |
| `reg_x10` | 3.51e+08 | 5.26e+08 | 5.51e+08 | 0.534 | 0.362 | 0.271 |
| `steep_x0.1` | 2.13e+08 | 4.58e+10 | 1.5e+08 | 0.521 | 0.339 | 0.534 |
| `steep_x10` | 4.55e+08 | 1.14e+08 | 1.1e+08 | 0.274 | 0.361 | 0.274 |
| `no_measure` | 3.39e+08 | 5.2e+08 | 6.1e+08 | 0.573 | 0.357 | 0.385 |

`no_measure` against its own direct solve (`ref_error_own`): `an_fault_throw` 0.385, 0.253, 0.305; `ex_basic_7_fault_parameters_a` 0.576, 0.343, 0.385 (c0, c1, c2). These are the same as `ref_error` to within 0.02. So for this variant the `ref_error` value is nearly all solver error and not a change of the system.

### Stop limit

`stop_limit` is max(rtol * |S rhs|, atol). It is 1.00e-07 in all 60 runs (both cases, 10 variants, 3 coordinates). It is the base `atol`. No variant has a different stop limit, also not `equilibrate`. So the iteration counts compare the same residual limit. `residual` of the converged runs is 9.5e-08 to 1.00e-07.

## Error of today's P2 solution

`jacobi` ref_error (error of today's solution against the direct solve of the same system), as a part of the range of the solution:

| Case | c0 | c1 | c2 |
|---|---|---|---|
| `an_fault_throw` | 0.274 | 0.259 | 0.262 |
| `ex_basic_7_fault_parameters_a` | 0.274 | 0.362 | 0.271 |

- CG stops when the residual is below the limit. The residual rule is far from the least-squares solution: the error is 0.26 to 0.36 of the range. The error can be as large as about kappa times the relative tolerance, and kappa is 1e8 to 1e10. So the bound does not limit the error here.
- Rust and Python parity still passes. Both engines follow the same Jacobi CG path (same system, same rule, same start), so they stop at the same point, and this point is far from the exact solution.
- `ic0` stops at other points, also far from `x_ref`: ref_error 0.465 to 0.617 (`an_fault_throw` 0.509, 0.492, 0.617; `ex_basic_7_fault_parameters_a` 0.525, 0.465, 0.531).
- `ssor` stops at other points that are as far or farther: 0.233 to 1.35 (c1 and c2 are 0.651 to 1.35 in all 8 runs; 4 of them are above 1, which is more than the whole range of `x_ref`). The `ssor_1.0` c0 runs of both cases are capped.
- The residual rule does not select a solution that is the same for all solvers. A preconditioner that gives fewer iterations also gives a different solution. A test that compares a new solver to today's solution at a tight limit will fail. This is a risk for FR-007 (see the gate, T009).

## Cause (FR-004)

**Cause that the numbers support: the P2 normal matrices have near-null modes that the rows constrain only weakly. The weight of the second-derivative (steepness) rows against the other rows decides how weak the modes are. It is the main factor that the study found.** The Jacobi scaling and the weights of the other row families are not the cause.

Measurements that support it:

1. The matrix has a small `lambda_min` and a normal `lambda_max`. P2 `lambda_min` is 4.7e-10 to 5.3e-7 (below 6e-9 in 11 of 12 systems; T006, observation 4). P2 `lambda_max` is 3.8 to 4.6 (observation 3). So `kappa` (3.0e9 for `ex_fault_1_fault_only` c0, 1.6e9 to 8.8e9 for c0 in the other cases) is decided by `lambda_min` (observation 4). `lambda_min` is about 1e9 times smaller than `lambda_max`.
2. The solution error is large when the residual is small. At the stop limit of 1e-7 the Jacobi solution is 0.26 to 0.36 of the range from the exact solution (section above). This is what near-null modes do: a large change of x gives a small change of the residual.
3. A stronger steepness weight removes much of it. `steep_x10`, `an_fault_throw`: iterations 78886 to 14789 (c0), 6427 to 3051 (c1), 32320 to 9561 (c2); kappa c0 1.57e9 to 7.56e7 (20.8 times lower), c1 7.94e8 to 1.65e8, c2 2.61e9 to 2.63e8. Sum 117633 to 27401 (4.3 times fewer). `ex_basic_7_fault_parameters_a`: c1 6185 to 2719, c2 34236 to 9013, c0 from 142477 to more than 20000 (capped; kappa 8.83e9 to 4.55e8, 19.4 times lower).
4. A weaker steepness weight makes it worse. `steep_x0.1`: c1 6427 to 10045 and 6185 to 18399; c0 and c2 are capped in both cases. kappa of c1 rises from 7.94e8 to 4.20e9 and from 6.79e8 to 4.58e10. (kappa of the capped c0 and c2 runs is lower than for jacobi, but see the note about kappa of capped runs.)
5. A change of the weight of all regularisation blocks does not do the same. `reg_x10` (which also scales the steepness blocks by 10): c0 and c2 are capped in both cases; c1 only 7 % (`an_fault_throw` 6427 to 5991) and 8 % (`ex_basic_7_fault_parameters_a` 6185 to 5701) fewer. `reg_x0.1` is capped for all 3 coordinates in `an_fault_throw` and `ex_basic_7_fault_parameters_a`. So it is the weight of the steepness rows against the other rows that helps, not the size of the whole regularisation weight against the value rows.
6. Row equilibration does not remove it. `equilibrate`: c0 and c2 are capped; c1 6427 to 6346 (`an_fault_throw`) and 6185 to 5998 (`ex_basic_7_fault_parameters_a`). The regularisation row-norm spread (29.2) and the diagonal spread (88 to 410) are therefore not the main cause. Equilibration changes the kappa estimate (for example c0 `an_fault_throw` 1.57e9 to 5.71e8) but not the iterations.
7. The measure weight is not the cause. `no_measure`: c0 and c2 are capped; c1 6427 to 5384 (16 % fewer) and 6185 to 5584 (10 % fewer).
8. Preconditioners cut the iterations 2.8 to 5.1 times but do not reach the target alone. `ic0`: `an_fault_throw` 78886 to 18231 (c0), 6427 to 1360 (c1), 32320 to 7027 (c2); sum 26618, which is more than 10,000. On `ex_basic_7_fault_parameters_a` c0 is capped (more than 20,000) and the sum is more than 28224. `ssor_1.0`: c1 and c2 are 2.8 to 3.2 times fewer, and c0 is capped in both cases. `ssor_1.5` is worse than `ssor_1.0` in all 4 comparisons (c1 and c2 of both cases). One `ic0` or `ssor` iteration costs about 3 times a Jacobi iteration (rough, shared machine). So the sum of the time is not better by the same factor.

Combined: only the factor `steep_x10` (and the preconditioners `ic0` and `ssor_1.0` with the factor 3 to 5) change the iterations by a large amount. No single factor tested brings the sum of the 3 coordinates below 10,000 in either case.

What is not proven:

- The study did not compute eigenvectors. It is not shown on which part of the mesh the near-null modes are (for example far from the data, near the fault, or at the boundary). The words "near-null modes" come from `lambda_min` and from the error at the stop point, not from the vectors.
- The study did not test the steepness weight at other values than 0.1 and 10. A steepness weight of x10 changes the solution (it is a different model): its `ref_error` against `x_ref` is 0.26 to 0.36, but that is also the Jacobi error, so the change of the system cannot be read from it. It is a modelling change that needs the maintainer to accept it and the P2 tests to pass.
- The reason why `reg_x10` does not help while `steep_x10` helps is not tested. It fits the reading that the other regularisation blocks keep the modes weak when they are scaled together with the steepness blocks. The other blocks were not scaled alone.
- `kappa` does not predict the iterations across variants. `steep_x0.1` has lower kappa for c0 and c2 than `jacobi` and still needs more than 20,000 iterations. The `kappa` of a capped run is an estimate that is too small (see "Reading the tables"). The spread of the eigenvalues (the clustering) also decides the count.
- The difference between cases (c0 78886 and 142477 iterations) is not explained by these variants.

## Trace anisotropy (US3, OP5)

The model of `check_trace_anisotropy_of_mesh_fault` has no Python recipe. So the Rust test `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace_p2` ran in a throw-away worktree from commit `ef21623f`. In that worktree `volume_factor` and `area_factor` of `mesh_method/view.rs` returned 1 (measure weight off). The change was not committed.

| Run | P2 dot at [500, 350, 450] | Limit |
|---|---|---|
| Measure factor 1 (`no_measure` model) | 0.0851 | 0.05 |
| No change (commit `ef21623f`; also the T001 baseline) | 0.113 | 0.05 |

Both dots are above the limit 0.05, so the test fails in both runs. The PLI and FDI cases of the test pass.

Answer to OP5:

- The measure weight is a part of the anisotropy failure: the dot goes from 0.113 to 0.0851 (25 % lower). It is not all of it: 0.0851 is still 1.7 times the limit.
- The test model is small and solves in a few seconds. So its failure is not the slow-solve case. The slow-solve cause above (near-null modes, steepness weight against the other rows) is not shown to be the cause of the anisotropy failure. The anisotropy failure has at least one other cause that the study did not find.
- The gate (T009) decides if US3 stays.

## Adaptive and boundary steepness (A3)

Asked by the maintainer before OP3 (plan.md A3). Files: `study/steepness__an_fault_throw.json`, `study/steepness__ex_basic_7_fault_parameters_a.json`.

### Run conditions

- Machine: Intel Core i7-12700H (14 cores, 20 threads), 15 GiB RAM visible to WSL2, Ubuntu 24.04.1 LTS on WSL2, kernel 6.6.87.2-microsoft-standard-WSL2.
- 2026-12-18 11:45 to 13:10 ACDT. One process per variant, 1 BLAS thread, 4 processes at a time. Python study script. `--maxiter 20000` per coordinate. Seconds are under load and are not timings.
- New caches with boundary steepness rows (`--save-systems`, 1806 s and 2787 s). an_fault_throw P2 c1: 5636 boundary rows per block (6 blocks), inner 47489.

### Variants

- `steep_boundary[_x<F>]`: steepness rows also on boundary elements (an element with a -1 neighbour). Same weight rule, scaling and wtfunc as the inner rows. With `_x<F>` all steepness rows are multiplied by F.
- `steep_adaptive_g<N>_d<D>`: the steepness weight of element e is multiplied by f_e = 1 + (N - 1) / (1 + d_e / D).
  - d_e = mean of D_data / mean of D_reg over the nodes of e. D_data and D_reg are the diagonals of the normal matrix from the data blocks (value, gradient, norm, orthogonal, other) and the regularisation blocks.
  - d_e is smoothed once over the elements that share a node.
  - D is an absolute constant. (The first form, D = median of d_e, gave about 5.5x on all elements and was not spatially selective. It is not used.)
- Density d_e on an_fault_throw (percentiles 0/50/95/100): c0 0 / 0 / 0.02 / 0.4; c1 2.40 / 2.41 / 2.74 / 3.63; c2 1.20 / 1.21 / 1.36 / 1.81. So c0 (about 40 data rows) has no data on most elements, and c1 and c2 (orthogonal rows) are dense everywhere.
- Factor f_e (median): D = 0.1: c0 10, c1 1.36, c2 1.69. D = 1: c0 10, c1 3.64, c2 5.08.

### Results

Frame sum of iterations (c0/c1/c2 solve order 0, 2, 1 as before). `+` = a coordinate stopped at 20000. own = error against the direct solve of the variant's own system, as a fraction of the value range (c0/c1/c2).

| Variant | an_fault_throw | own | ex_basic_7 | own |
|---|---|---|---|---|
| ic0 (reference) | 26618 | - | 28224+ | - |
| ic0+steep_x10 (option 5) | 5466 | 0.45/1.10/0.51 | 6152 | 0.45/0.80/0.47 |
| steep_adaptive_g10_d0.1 | 41680+ | 0.27/0.27/0.27 | 45414+ | 0.26/0.34/0.28 |
| steep_adaptive_g10_d1 | 34086 | 0.26/0.26/0.26 | 37344+ | 0.27/0.35/0.27 |
| ic0+steep_adaptive_g10_d0.1 | 10200 | 0.45/0.51/0.63 | 10872 | 0.44/0.44/0.54 |
| ic0+steep_adaptive_g10_d1 | 7368 | 0.45/0.49/0.59 | 7638 | 0.44/0.45/0.49 |
| steep_boundary | 46403+ | 0.33/0.00/0.26 | 46065+ | 0.54/0.00/0.37 |
| steep_boundary_x10 | 26971 | 0.00/0.00/0.00 | 31363+ | 0.01/0.00/0.00 |
| ic0+steep_boundary | 25987 | 0.00/0.00/0.01 | 28081+ | 0.04/0.00/0.00 |
| ic0+steep_boundary_x10 | 4839 | 0.00/0.00/0.00 | 6541 | 0.01/0.00/0.00 |
| steep_adaptive_boundary_g10_d0.1 | 41543+ | 0.00/0.00/0.01 | 45373+ | 0.01/0.00/0.01 |
| ic0+steep_adaptive_boundary_g10_d0.1 | 10350 | 0.00/0.00/0.00 | 10627 | 0.01/0.00/0.00 |
| ic0+steep_adaptive_boundary_g10_d1 | 7070 | 0.00/0.00/0.00 | 7381 | 0.01/0.00/0.00 |

(Values of own with a `+` sum are from coordinates that did not converge.)

### Observations

- Boundary rows make the system well posed. With boundary steepness rows, a converged CG solution is the exact least-squares solution of its system (own error 0.00 to 0.01). Without them, a converged CG solution is 0.26 to 1.1 of the range from it, with any preconditioner and weight. So the weakly constrained modes are in the boundary elements, which have no steepness rows today (spec 029 puts them on inner elements only). This adds to the cause (FR-004).
- Boundary rows alone do not make the solve faster (ic0+steep_boundary 25987, ic0 26618). The speed comes from the larger weight with IC(0).
- All boundary variants move the solution by 0.73 to 0.95 of the range from the direct solve of today's system. Today's system is badly posed, so its direct solve is not a good reference. The distance from today's Jacobi CG result was not measured.
- An adaptive weight cuts iterations less than a uniform x10, because c1 and c2 (dense) get a smaller weight. ic0+steep_adaptive_boundary_g10_d1: 7070 and 7381, under 10000. With D = 0.1: 10350 and 10627, above 10000.
- The fastest option is ic0+steep_boundary_x10: 4839 and 6541.
- Not measured: a P2Fold system, and the trace anisotropy test (US3) with boundary rows. Weak modes in boundary elements can be a cause of the trace anisotropy failure; this is not tested.

## Gate report (T009, FR-005)

Source data: `study/variants__*.json` (T008) and `study/combined__*.json` (T009 run). Machine for all study times: Intel Core i7-12700H (14 cores, 20 threads), 15 GiB RAM, WSL2, Ubuntu 24.04.1 LTS; 4 processes at a time, 1 BLAS thread each. Cases: `an_fault_throw` (A) and `ex_basic_7_fault_parameters_a` (B). Coordinates 0, 1, 2 are the three frame coordinates. All runs stop on the same residual rule (limit 1e-7) and the same cap (20,000 iterations).

### Options

"Sum" is the frame sum of the iterations of the 3 coordinates. A "(cap)" mark shows that one or more coordinates stopped at the cap of 20,000 without convergence; the sum is then a lower bound. "Est. Rust s" is the sum times the cost of one iteration. The cost of one Jacobi iteration is 3.94 ms (T005, Rust, assembled matrix). Rust has no IC(0) or SSOR yet. For IC(0) and SSOR the cost is estimated as 2.9 times Jacobi (Python ratio, about 14 to 15 ms against about 5.0 ms), that is 11.4 ms. Confirm this value in T014. The estimate does not include the setup of the preconditioner. "ref_error" and "ref_error_own" are the maximum of the 3 coordinates, as a fraction of the value range. For options 1 to 3 the system does not change, so ref_error_own is the same as ref_error.

| # | Option | Iterations A (c0 / c1 / c2) | Sum A | Iterations B (c0 / c1 / c2) | Sum B | Meets SC-001 (sum <= 10,000) | Est. Rust s (A / B) | ref_error (A / B) | ref_error_own (A / B) | What it changes |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | Jacobi, assembled matrix (today, after T005) | 78886 / 6427 / 32320 | 117633 | 142477 / 6185 / 34236 | 182898 | No | 463 / 721 | 0.274 / 0.362 | 0.274 / 0.362 | Nothing |
| 2 | IC(0) only | 18231 / 1360 / 7027 | 26618 | 20000 / 1205 / 7019 | more than 28224 (cap) | No | 303 / more than 322 | 0.617 / 0.531 | 0.617 / 0.531 | Iterate path only |
| 3 | SSOR 1.0 only | 20000 / 2326 / 10132 | more than 32458 (cap) | 20000 / 2160 / 12386 | more than 34546 (cap) | No | more than 370 / more than 394 | 0.952 / 1.09 | 0.952 / 1.09 | Iterate path only |
| 4 | Steepness x10 only | 14789 / 3051 / 9561 | 27401 | 20000 / 2719 / 9013 | more than 31732 (cap) | No | 108 / more than 125 | 0.274 / 0.361 | 0.263 / 0.349 | The system |
| 5 | IC(0) + steepness x10 | 2864 / 477 / 2125 | 5466 | 4066 / 338 / 1748 | 6152 | Yes (both) | 62.3 / 70.1 | 1.11 / 0.812 | 1.10 / 0.800 | The system and the iterate path |
| 6 | IC(0) + steepness x100 | 4653 / 733 / 3147 | 8533 | 6281 / 571 / 2882 | 9734 | Yes (both, small margin) | 97.3 / 111 | 0.815 / 1.03 | 0.819 / 1.03 | The system and the iterate path |
| 7 | SSOR 1.0 + steepness x10 | 5135 / 1022 / 3560 | 9717 | 7572 / 977 / 3248 | 11797 | No (B fails; A has a small margin) | 111 / 134 | 0.917 / 1.06 | 0.921 / 1.07 | The system and the iterate path |

Notes on the table:

- Option 1 is the converged Python Jacobi count. The Rust time of the T005 measurement for A, P2 frame, is 596 s. The estimate 463 s is lower, because the Python count and the Rust count are not the same.
- ref_error is the error against the direct solve of the base system. Option 5 has ref_error 1.11 (A) and 0.812 (B): the P2 solution moves by about the size of the value range. ref_error_own is the error against the direct solve of the variant's own system. It is almost equal to ref_error for options 5 to 7. So the change of the solution comes from the system and not from the iterations.
- Jacobi on the base system is 0.274 to 0.362 from the direct solve today. The solution is not at the direct solution with any option (see "Risk: accuracy").

Other measured variants (T008 and the combined run). None helps more than option 5:

| Variant | Sum A | Sum B | Remark |
|---|---|---|---|
| `equilibrate` | more than 46346 (cap) | more than 45998 (cap) | Two coordinates capped |
| `reg_x10` | more than 45991 (cap) | more than 45701 (cap) | Two coordinates capped |
| `reg_x0.1` | 60000 (cap, all 3) | 60000 (cap, all 3) | Worse |
| `no_measure` | more than 45384 (cap) | more than 45584 (cap) | Two coordinates capped |
| `steep_x0.1` | more than 50045 (cap) | more than 58399 (cap) | Worse |
| `steep_x100` alone | more than 36189 (cap) | more than 36338 (cap) | Coordinate 0 capped |
| `steep_x1000` alone | more than 50089 (cap) | more than 48222 (cap) | Two coordinates capped |
| `ic0+steep_x1000` | 37335 | 30667 | Converges, but too many iterations |
| `ssor_1.5` | more than 35990 (cap) | more than 38263 (cap) | Coordinate 0 capped |

Not tried: the two-level P1 correction (plan OP1). It is out of scope: the spec puts multigrid out of scope. AMG is not proposed (FR-003).

### Recommendation

Use option 5: IC(0) preconditioner and steepness weight 0.01 -> 0.1 (x10), in both engines, for all P2 solves.

Reasons:

- It is the only measured option with both sums under 10,000: 5466 (A) and 6152 (B). The margin is 1.6 to 1.8 times.
- The estimated Rust frame is 62.3 s (A) and 70.1 s (B), against 463 s and 721 s for option 1 (an estimated gain of 7 to 10 times).
- Steepness x10 alone, and IC(0) alone, do not reach the target. The two together do. The IC(0) cut of the condition number is large (kappa for A coordinate 0: 7.56e7 for steepness x10 alone, 2.70e6 with IC(0)).
- Option 6 is under the limit but with a small margin (8533, 9734). Option 7 fails on B.

Risks:

- It changes the system (the steepness weight). The P2 results change by about the value range (ref_error 0.812 to 1.11). The references must be made again (T013) and the P2 goldens change (SC-006).
- The version effect of a system change must be decided by the maintainer (minor or major).
- IC(0) setup time per solve: 7.6 to 16.5 s per coordinate in Python on this machine (about 10 s typical). It is not in the estimate of Rust seconds. A frame has 3 solves.
- The IC(0) shift rule and the pattern must be the same in Python and Rust (same factor). Rust IC(0) does not exist yet. The Rust cost of 11.4 ms per iteration is an estimate to confirm in T014.
- Only 2 of 4 cases were measured (A and B). The other two cases are not measured with option 5.
- Parity: today Rust and Python pass FRAME_TOLERANCE_P2 (3e-2) because both run Jacobi CG on the same system and stop on the same rule. With the same algorithm in both engines (FR-007, plan D4, D5) parity is expected, but it is not measured. All options that reach the target move the P2 solution far from today's references, so the references are made again (T013).
- CG with `--features parallel` differs by about 1e-9 between thread counts. Do not assert bit-equality across thread counts on solved values.

Risk: accuracy. All options stop on the same residual rule. With any option, the solution is 0.26 to 1.1 of the range from the direct least-squares solution. This is true today also (Jacobi: 0.26 to 0.36). The spec does not ask to change the stop rule. This is a risk for the maintainer. It is not an option in this report.

### OP4: iteration limit

The rule: if one iteration costs more than 1.5 times a Jacobi iteration, propose `limit = 120 s / seconds per iteration`, rounded down to 1,000.

- Cost of one IC(0) iteration (estimate): 2.9 x 3.94 ms = 11.4 ms.
- 1.5 x 3.94 ms = 5.91 ms. 11.4 ms is more than 5.91 ms, so the rule applies.
- limit = 120 s / 0.0114 s = 10,526 iterations.
- Rounded down to 1,000: 10,000.

Proposed limit: `P2_FRAME_ITERATION_LIMIT = 10_000`. Option 5 has sums of 5466 and 6152, under this limit. The cost of one iteration is an estimate; confirm it in T014 and calculate the limit again if the measured value is different.

### Open decisions for the maintainer

1. OP3: which option to build. Recommended before A3: option 5. After A3: IC(0) with boundary steepness rows; uniform x10 (ic0+steep_boundary_x10) or adaptive with D = 1 (ic0+steep_adaptive_boundary_g10_d1). See "Adaptive and boundary steepness (A3)".
2. OP4: the SC-001 limit. Proposed: 10,000 iterations.
3. OP5: US3 (trace anisotropy) stays or leaves. No measured option fixes it. The P2 dot is 0.11345 today, 0.08505 with measure factor 1, and 0.1134467441912558 (unchanged to 16 digits) with the Rust default `steepness_weight` 0.01 -> 0.1 (throw-away worktree, not committed). The unchanged value suggests that this small test model does not use the default steepness weight, or has no rows that it changes; this was not checked.
4. The version effect of a system change (minor or major).
5. The timing machine for SC-002. The spec says the development Mac. This build machine is the i7-12700H above. Say which machine is to be used.

The build stops here until the maintainer answers (FR-005). OP3, OP4 and OP5 wait for the maintainer.
