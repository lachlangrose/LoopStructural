"""Time the refolded-fold model and its feature evaluation (spec 011, FR-012).

Usage::

    python -m benchmarks.native_folds.timing --baseline --write specs/011-native-folds-and-meshes/measurements.md

``--baseline`` checks the start condition and lists the support class of each fault
frame member. It builds the model part of ``examples/v1/2_fold/plot_2_refolded_folds.py``
(median of 3). It then evaluates the value of ``s2[0..2]``, ``s1[0..2]`` and ``s0`` at
500 000 points (median of 3). It writes the sections "Start", "Fault supports",
"Baselines" and "Targets". SC-002 is 0.25 x the build time. SC-003 is 0.15 x the
evaluation time of each feature.

``--baseline-quick`` skips the check of the start and of the fault supports. It builds
with the native fold build off (the baseline of the Python path), and writes the section
"Baselines (re-measured)".

``--measure`` runs ``--baseline-quick``. It then builds with the native fold build on,
evaluates the same points, and writes the section "Results" (SC-002, SC-003, the time of
the Python part). If a target fails, it adds the top 15 lines of ``cProfile`` (a
separate run).
"""

# ruff: noqa: ANN001, ANN201, ANN202, D103  (a measurement script)

from __future__ import annotations

import argparse
import cProfile
import importlib
import inspect
import io
import os
import pstats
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


def _build(native=None):
    """Build the model part of ``plot_2_refolded_folds.py`` (no viewer).

    ``native`` sets the native fold build and the native model evaluation
    (None: the default; False: the Python path of both).
    """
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
    if native is not None:
        model._native_build_enabled = native
        model._native_model_enabled = native
    s2 = model.create_and_add_fold_frame("s2", nelements=10000, buffer=0.5, solver="lu", damp=True)
    s1 = model.create_and_add_folded_fold_frame(
        "s1", fold_frame=s2, av_fold_axis=True, nelements=50000, buffer=0.3, limb_wl=4
    )
    s0 = model.create_and_add_folded_foliation(
        "s0", fold_frame=s1, av_fold_axis=True, nelements=50000, buffer=0.2
    )
    model.update()  # the features build on demand; force the solves into the build time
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


def _conditions():
    """Return the lines that describe the run conditions."""
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    return [
        f"Commit: `{sha}`",
        f"CPU: {_cpu()}",
        f"RAYON_NUM_THREADS: {os.environ.get('RAYON_NUM_THREADS', 'not set')}",
        f"OMP_NUM_THREADS: {os.environ.get('OMP_NUM_THREADS', 'not set')}",
        f"Load average (1, 5, 15 min): {', '.join(f'{x:.2f}' for x in os.getloadavg())}",
    ]


def _points(bb):
    rng = np.random.default_rng(0)
    return bb[0] + rng.random((N_POINTS, 3)) * (bb[1] - bb[0])


def _features(s2, s1, s0):
    return dict(zip(NAMES, (s2[0], s2[1], s2[2], s1[0], s1[1], s1[2], s0)))


def _time_all(native):
    """Return the median build time and the median evaluation time of each feature."""
    t_build = _median(lambda: _build(native))
    _, bb, parts = _build(native)
    pts = _points(bb)
    t = {k: _median(lambda f=f: f.evaluate_value(pts)) for k, f in _features(*parts).items()}
    return t_build, t


def _replace_section(path, title, body):
    """Write the section ``## title`` at the end of the file; drop an older one."""
    text = path.read_text() if path.exists() else ""
    head, sep, rest = text.partition(f"## {title}\n")
    if sep:
        rest = rest[rest.find("\n## ") + 1 :] if "\n## " in rest else ""
        text = head + rest
    path.write_text(text.rstrip("\n") + f"\n\n## {title}\n\n" + "\n".join(body) + "\n")


def _baseline_quick_lines():
    t_build, t = _time_all(False)
    lines = [
        *_conditions(),
        "",
        f"Median of {RUNS}, no profiler. Native fold build and native model off (the Python",
        "path). The fault-support listing is not run.",
        f"Evaluation: {N_POINTS} points in the box, `default_rng(0)`.",
        "",
        "| Measure | Median time |",
        "| --- | --- |",
        f"| Build of `plot_2_refolded_folds.py` model (with `model.update()`) | {t_build:.3f} s |",
    ]
    lines += [f"| evaluate_value {k} | {v:.3f} s |" for k, v in t.items()]
    return lines, t_build, t


def _python_part():
    """Return the median times of the Python part of one native build."""
    from LoopStructural.modelling.features.builders import FoldedFeatureBuilder
    from LoopStructural.modelling.features.fold import FoldFrame
    from LoopStructural.modelling.features.fold.fold_function._base_fold_rotation_angle import (
        BaseFoldRotationAngleProfile,
    )

    targets = {
        "prepare_native_job (total)": (FoldedFeatureBuilder, "prepare_native_job"),
        "profile fit (`fit`)": (BaseFoldRotationAngleProfile, "fit"),
        "av_fold_axis (`calculate_intersection_lineation`)": (
            FoldFrame,
            "calculate_intersection_lineation",
        ),
    }
    acc = dict.fromkeys(targets, 0.0)
    originals = {k: getattr(c, n) for k, (c, n) in targets.items()}

    def wrap(key):
        def timed(*a: object, **kw: object) -> object:
            start = time.perf_counter()
            try:
                return originals[key](*a, **kw)
            finally:
                acc[key] += time.perf_counter() - start

        return timed

    for k, (c, n) in targets.items():
        setattr(c, n, wrap(k))
    runs = {k: [] for k in targets}
    try:
        for _ in range(RUNS):
            acc.update(dict.fromkeys(acc, 0.0))
            _build(True)
            for k, v in acc.items():
                runs[k].append(v)
    finally:
        for k, (c, n) in targets.items():
            setattr(c, n, originals[k])
    return {k: statistics.median(v) for k, v in runs.items()}


def _profile(fn, rows=15):
    """Return the first ``rows`` function rows of a cumulative cProfile of ``fn``."""
    prof = cProfile.Profile()
    prof.runcall(fn)
    out = io.StringIO()
    pstats.Stats(prof, stream=out).sort_stats("cumulative").print_stats(rows)
    text = out.getvalue().splitlines()
    start = next(i for i, x in enumerate(text) if "ncalls" in x)
    return text[start : start + 1 + rows]


def measure(path):
    base_lines, b_build, b_t = _baseline_quick_lines()
    _replace_section(path, "Baselines (re-measured)", base_lines)
    print("\n".join(base_lines))
    t_build, t = _time_all(True)
    py = _python_part()
    rows = [("SC-002 build", SC002_FACTOR, b_build, t_build)]
    rows += [(f"SC-003 {k}", SC003_FACTOR, b_t[k], t[k]) for k in NAMES]
    lines = [
        *_conditions(),
        "",
        f"Median of {RUNS}, no profiler. Native fold build on (default). Same points and",
        "thread settings as the re-measured baselines. Targets use the re-measured baselines.",
        "",
        "| Measure | Baseline | Factor | Target | Measured | Result |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    failed = []
    for name, factor, base, now in rows:
        if base < 0.005:
            res = "not measurable (baseline about 0)"
        elif now <= factor * base:
            res = "pass"
        else:
            res = "fail"
            failed.append(name)
        lines.append(
            f"| {name} | {base:.3f} s | {factor} | {factor * base:.3f} s | {now:.3f} s | {res} |"
        )
    lines += ["", "Python part of one native build (median of 3):", ""]
    lines += [f"- {k}: {v:.3f} s" for k, v in py.items()]
    if failed:
        lines += ["", "Failed: " + ", ".join(failed), "", "cProfile, top 15 rows (separate run):"]
        _, bb, parts = _build(True)
        pts = _points(bb)
        feats = _features(*parts)
        profiled = []
        if "SC-002 build" in failed:
            profiled.append(("build", lambda: _build(True)))
        for n in failed:
            key = n.split(" ", 1)[1]
            if key in feats:
                profiled.append((key, lambda f=feats[key]: f.evaluate_value(pts)))
        for name, fn in profiled:
            lines += ["", f"`{name}`:", "", "```", *_profile(fn), "```"]
    _replace_section(path, "Results", lines)
    print("\n".join(lines))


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
    t_build, t = _time_all(None)
    lines += [
        "",
        "## Baselines",
        "",
        *_conditions(),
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
    parser.add_argument("--baseline-quick", action="store_true")
    parser.add_argument("--measure", action="store_true")
    parser.add_argument("--write", type=Path)
    args = parser.parse_args()
    if args.measure and args.write:
        measure(args.write)
    elif args.baseline_quick and args.write:
        lines, _, _ = _baseline_quick_lines()
        _replace_section(args.write, "Baselines (re-measured)", lines)
        print("\n".join(lines))
    elif args.baseline and args.write:
        baseline(args.write)
    else:
        parser.error("use --baseline, --baseline-quick or --measure with --write FILE")


if __name__ == "__main__":
    main()
