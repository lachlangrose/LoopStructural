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

## Variants (T008)

(T008 adds this section.)
