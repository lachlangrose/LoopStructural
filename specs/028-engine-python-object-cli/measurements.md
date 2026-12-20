# Measurements of spec 028 (T020)

| Item | Value |
| --- | --- |
| Machine | Apple M2 Pro, 10 cores, 16 GiB, macOS 15.6.1 |
| Python | 3.13.2 (`.venv`), extension from `maturin develop --release` |
| Commit | 8316f16104befd9d04fd2a39c3ec6e0ea9a97f64 |
| Date | 2026-12-18 11:15 ACDT |
| Command | `LOOP_TIMING=1 .venv/bin/python -m pytest -s -v tests/native/test_engine_timing.py` |
| Runs | 1 run (each test takes the best of 5 internally) |
| Load | No other build or test ran. The managing session reports zoom and Spotlight indexing at low load (each under about 20% of one core; 1-minute load average 2.8 and falling). |

## SC-004: evaluate time, Python object against the Rust engine

Feature `strati` of `an_fault_throw`, 1,000,000 points (cell centres, x slowest).

| Side | Best time |
| --- | --- |
| Rust (`examples/evaluate_timing`) | 0.9236 s |
| Python (`Model.evaluate`) | 0.9324 s |
| Bound `1.10 x rust + 5 ms` | 1.0210 s |
| Ratio python / rust | 1.0095 |
| Result | **pass** |

## Pandas measure (1,000,000 rows, `edit("data", add=...)` to the model table)

| Rows given as | Time | Python allocation peak | Process high-water growth |
| --- | --- | --- | --- |
| dict of numpy arrays | 1.569 s | 8.0 MB | 555.4 MB |
| pandas DataFrame | 1.568 s | 8.0 MB | 213.4 MB |

The Python allocation peak (`tracemalloc`) does not include the Rust copy of the rows.
The process high-water growth (`ru_maxrss`) includes it, but it is a high-water mark:
the second edit runs after the first one raised the mark, so its growth is smaller. The
two inputs take the same time.
