"""Time the refolded-fold model and its feature evaluation (spec 011, FR-012).

Usage::

    python -m benchmarks.native_folds.timing --baseline --write specs/011-native-folds-and-meshes/measurements.md

``--baseline`` checks the start condition and lists the support class of each fault
frame member. It builds the model part of ``examples/2_fold/plot_2_refolded_folds.py``
(median of 3). It then evaluates the value of ``s2[0..2]``, ``s1[0..2]`` and ``s0`` at
500 000 points (median of 3). It writes the sections "Start", "Fault supports",
"Baselines" and "Targets". SC-002 is 0.25 x the build time. SC-003 is 0.15 x the
evaluation time of each feature.

``--measure`` is a stub until task T026.
"""

# ruff: noqa: ANN001, ANN201, ANN202, D103  (a measurement script)

from __future__ import annotations

import argparse
import importlib
import inspect
import os
import statistics
import subprocess
import time
from pathlib import Path

import numpy as np
import pandas as pd

RUNS = 3
N_POINTS = 500_000
SC002_FACTOR = 0.25
SC003_FACTOR = 0.15
NAMES = ("s2[0]", "s2[1]", "s2[2]", "s1[0]", "s1[1]", "s1[2]", "s0")


def _start_check():
    """Return the rows of the start check as (name, found)."""
    rows = []
    try:
        import loop_model_core as lmc

        rows.append(
            (
                "loop_model_core.NativeModel.build_features",
                hasattr(lmc.NativeModel, "build_features"),
            )
        )
        rows.append(
            (
                "loop_model_core.NATIVE_MODEL_VERSION == 2",
                getattr(lmc, "NATIVE_MODEL_VERSION", 0) == 2,
            )
        )
    except ImportError:
        rows += [("loop_model_core.NativeModel.build_features", False)]
    nb = "LoopStructural.modelling.core._native_build"
    try:
        mod = importlib.import_module(nb)
        rows += [(f"{nb}.{n}", hasattr(mod, n)) for n in ("make_job", "write_back")]
    except ImportError:
        rows.append((nb, False))
    gfb = "LoopStructural.modelling.features.builders._geological_feature_builder"
    try:
        cls = importlib.import_module(gfb).GeologicalFeatureBuilder
        rows.append((f"{gfb}.prepare_native_job", hasattr(cls, "prepare_native_job")))
    except ImportError:
        rows.append((gfb, False))
    try:
        from tests.model_golden import engines

        src = inspect.getsource(engines)
        rows.append(('tests.model_golden.engines "python-build" engine', '"python-build"' in src))
    except ImportError:
        rows.append(("tests.model_golden.engines", False))
    return rows


def _fault_supports():
    """Return rows (case, fault, supports) and the rows whose support is not a structured grid."""
    from LoopStructural import GeologicalModel
    from LoopStructural.modelling.core._recipe_io import read_recipe_file
    from LoopStructural.modelling.features.fault import FaultSegment
    from tests.model_golden.cases import CASES_DIR, cases_without_tags

    rows = []
    for case in cases_without_tags(["region", "inequality"]):
        path = CASES_DIR / case / "recipe.yaml"
        features = read_recipe_file(path)["model"]["features"]
        if not any(e.get("kind") in ("fault", "domain_fault") for e in features):
            continue
        model = GeologicalModel.load_recipe(path, solved_fields=False)
        model.update()
        for f in model.features:
            if isinstance(f, FaultSegment):
                names = [type(m.interpolator.support).__name__ for m in (f[0], f[1], f[2])]
                rows.append((case, f.name, names))
    bad = [r for r in rows if any("StructuredGrid" not in n for n in r[2])]
    return rows, bad


def _build():
    """Build the model part of ``plot_2_refolded_folds.py`` (no viewer)."""
    from LoopStructural import GeologicalModel
    from LoopStructural.datasets import load_laurent2016

    data, bb = load_laurent2016()
    extra = pd.DataFrame(
        [[5923.504395, 4748.135254, 3588.621094, "s2", 1.0]],
        columns=["X", "Y", "Z", "feature_name", "val"],
    )
    data = pd.concat([data, extra], sort=False)
    model = GeologicalModel(bb[0, :], bb[1, :])
    model.data = data
    s2 = model.create_and_add_fold_frame("s2", nelements=10000, buffer=0.5, solver="lu", damp=True)
    s1 = model.create_and_add_folded_fold_frame(
        "s1", fold_frame=s2, av_fold_axis=True, nelements=50000, buffer=0.3, limb_wl=4
    )
    s0 = model.create_and_add_folded_foliation(
        "s0", fold_frame=s1, av_fold_axis=True, nelements=50000, buffer=0.2
    )
    return model, bb, (s2, s1, s0)


def _median(fn):
    times = []
    for _ in range(RUNS):
        start = time.perf_counter()
        fn()
        times.append(time.perf_counter() - start)
    return statistics.median(times)


def _cpu():
    for line in Path("/proc/cpuinfo").read_text().splitlines():
        if line.startswith("model name"):
            return line.split(":", 1)[1].strip()
    return "unknown"


def baseline(path):
    rows = _start_check()
    lines = ["# Measurements of spec 011", "", "## Start", ""]
    lines += [f"- `{name}`: {'found' if found else 'MISSING'}" for name, found in rows]
    if not all(found for _, found in rows):
        path.write_text("\n".join(lines) + "\n")
        raise SystemExit("start check failed: " + path.as_posix())
    sup, bad = _fault_supports()
    lines += [
        "",
        "## Fault supports (OP7)",
        "",
        "| Case | Fault | Frame members |",
        "| --- | --- | --- |",
    ]
    lines += [f"| {c} | {f} | {', '.join(n)} |" for c, f, n in sup]
    if bad:
        lines += [
            "",
            "A frame member is not a structured grid: " + ", ".join(f"{c}/{f}" for c, f, _ in bad),
        ]
        path.write_text("\n".join(lines) + "\n")
        raise SystemExit("fault support is not a structured grid: " + path.as_posix())
    t_build = _median(_build)
    _, bb, (s2, s1, s0) = _build()
    rng = np.random.default_rng(0)
    pts = bb[0] + rng.random((N_POINTS, 3)) * (bb[1] - bb[0])
    feats = {
        "s2[0]": s2[0],
        "s2[1]": s2[1],
        "s2[2]": s2[2],
        "s1[0]": s1[0],
        "s1[1]": s1[1],
        "s1[2]": s1[2],
        "s0": s0,
    }
    t = {k: _median(lambda f=f: f.evaluate_value(pts)) for k, f in feats.items()}
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    lines += [
        "",
        "## Baselines",
        "",
        f"Commit: `{sha}`",
        f"CPU: {_cpu()}",
        f"RAYON_NUM_THREADS: {os.environ.get('RAYON_NUM_THREADS', 'not set')}",
        f"OMP_NUM_THREADS: {os.environ.get('OMP_NUM_THREADS', 'not set')}",
        "",
        f"Median of {RUNS}, no profiler, native model on (default).",
        f"Evaluation: {N_POINTS} points in the box, `default_rng(0)`.",
        "",
        "| Measure | Median time |",
        "| --- | --- |",
        f"| Build of `plot_2_refolded_folds.py` model | {t_build:.3f} s |",
    ]
    lines += [f"| evaluate_value {k} | {v:.3f} s |" for k, v in t.items()]
    lines += [
        "",
        "## Targets (OP9)",
        "",
        f"- SC-002: {SC002_FACTOR} x build = {SC002_FACTOR * t_build:.3f} s",
    ]
    lines += [
        f"- SC-003 {k}: {SC003_FACTOR} x {v:.3f} s = {SC003_FACTOR * v:.3f} s" for k, v in t.items()
    ]
    path.write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--measure", action="store_true")
    parser.add_argument("--write", type=Path)
    args = parser.parse_args()
    if args.measure:
        raise SystemExit("T026")
    if args.baseline and args.write:
        baseline(args.write)
    else:
        parser.error("use --baseline --write FILE")


if __name__ == "__main__":
    main()
