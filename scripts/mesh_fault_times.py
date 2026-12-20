"""Measure the build times of the fault frames of the mesh fault cases (spec 021, T023).

For each case of ``CASES`` and each method of ``METHODS`` the script measures the build
time of each frame coordinate of each fault with two programs:

- Rust: the example ``fault_frame_times`` of ``loop-model-core``. The script builds it in
  release mode and runs it. It reads the times from the ``build_seconds`` of the update
  report.
- Python: the script loads the version 2 recipe, sets ``interpolatortype`` of each fault
  to the method and times ``model[fault].builder.builders[c].update()`` for each
  coordinate ``c``, in the order 0, 2, 1. The loading of the model is not in the time.

Each measurement runs ``--runs`` times (default 3). The result of a coordinate is the
median. The script prints a Markdown table, then the failures. A failed Rust update
gives no times (the update report is lost). A failed Python build gives the error text.
There is no speed limit: the script only measures.

Run one measurement at a time. A second program on the machine changes the times.
Run it from the repository root:
``.venv/bin/python scripts/mesh_fault_times.py [--runs N] [--cases ...] [--methods ...]``
"""

from __future__ import annotations

import argparse
import json
import pathlib
import statistics
import subprocess
import sys
import time
import warnings

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

#: Folder of the golden cases.
CASE_FOLDER = ROOT / "tests" / "model_golden" / "cases"
#: Folder of the package that holds the Rust example.
PACKAGE = ROOT / "packages" / "loop_model_core"
#: Name of the Rust example.
EXAMPLE = "fault_frame_times"
#: Names of the case folders.
CASES = [
    "an_fault_throw",
    "an_fault_tip",
    "ex_fault_1_fault_only",
    "ex_basic_7_fault_parameters_a",
]
#: The methods of the faults.
METHODS = ("FDI", "PLI", "P2")
#: The number of frame coordinates of a fault.
COORDINATES = 3
#: The order of the Python builds. The builder of coordinate 1 builds coordinate 2 first,
#: so coordinate 2 must come first or its time is in the time of coordinate 1.
PYTHON_ORDER = (0, 2, 1)


def _fault_names(case: str) -> list[str]:
    """Return the names of the faults of a case.

    Parameters
    ----------
    case : str
        Name of the case folder.

    Returns
    -------
    list of str
        The fault names, in recipe order.
    """
    from LoopStructural.modelling.core._recipe_io import read_recipe_file

    recipe = read_recipe_file(CASE_FOLDER / case / "recipe.yaml")
    return [f["name"] for f in recipe["model"]["features"] if f["kind"] == "fault"]


def build_rust() -> None:
    """Build the Rust example in release mode.

    Raises
    ------
    subprocess.CalledProcessError
        If the build fails.
    """
    subprocess.run(
        ["cargo", "build", "--release", "--example", EXAMPLE],
        cwd=PACKAGE,
        check=True,
    )


def rust_once(case: str, method: str) -> tuple[dict | None, str | None]:
    """Run the Rust example one time.

    Parameters
    ----------
    case : str
        Name of the case folder.
    method : str
        ``FDI``, ``PLI`` or ``P2``.

    Returns
    -------
    tuple
        ``(seconds, error)``. ``seconds`` maps a job name (``<fault>__<c>``) to its time,
        or is None if the update failed. ``error`` is the error text, or None.
    """
    result = subprocess.run(
        [
            "cargo",
            "run",
            "--release",
            "--quiet",
            "--example",
            EXAMPLE,
            "--",
            str(CASE_FOLDER / case / "recipe.yaml"),
            method,
        ],
        cwd=PACKAGE,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        return None, result.stderr.strip().splitlines()[-1]
    return json.loads(result.stdout)["seconds"], None


def python_once(case: str, method: str) -> tuple[dict | None, str | None, list[str]]:
    """Build the faults of a case with Python one time.

    Parameters
    ----------
    case : str
        Name of the case folder.
    method : str
        ``FDI``, ``PLI`` or ``P2``.

    Returns
    -------
    tuple
        ``(seconds, error, warnings)``. ``seconds`` maps ``<fault>__<c>`` to the time of
        ``builders[c].update()``, or is None if the build failed. ``error`` is the error
        text, or None. ``warnings`` are the texts of the warnings of the build.
    """
    from LoopStructural.modelling.core._recipe_io import read_recipe_file
    from LoopStructural.modelling.core._recipe_loader import model_from_recipe
    from LoopStructural.modelling.core.geological_model import GeologicalModel

    recipe = read_recipe_file(CASE_FOLDER / case / "recipe.yaml")
    for item in recipe["model"]["features"]:
        if item["kind"] == "fault":
            item["settings"]["interpolatortype"] = method
    seconds: dict = {}
    texts: list[str] = []
    try:
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            model = model_from_recipe(GeologicalModel, recipe, base_path=CASE_FOLDER / case)
            for fault in _fault_names(case):
                for c in PYTHON_ORDER:
                    start = time.perf_counter()
                    model[fault].builder.builders[c].update()
                    seconds[f"{fault}__{c}"] = time.perf_counter() - start
        texts = sorted({str(w.message) for w in caught})
    except Exception as error:  # noqa: BLE001 - the script reports any Python error
        return None, f"{type(error).__name__}: {error}", texts
    return seconds, None, texts


def median_of(runs: list[dict]) -> dict:
    """Return the median of each job time over the runs.

    Parameters
    ----------
    runs : list of dict
        One ``{job: seconds}`` dict for each run.

    Returns
    -------
    dict
        Job name to median time.
    """
    return {k: statistics.median(r[k] for r in runs) for k in runs[0]}


def measure(case: str, method: str, runs: int) -> dict:
    """Measure one case and method with Rust and with Python.

    Parameters
    ----------
    case : str
        Name of the case folder.
    method : str
        ``FDI``, ``PLI`` or ``P2``.
    runs : int
        The number of runs of each program.

    Returns
    -------
    dict
        Keys ``rust`` and ``python`` (median times, or None), ``rust_error`` and
        ``python_error`` (text or None) and ``python_warnings`` (list of str).
    """
    out: dict = {}
    for name, once in (("rust", rust_once), ("python", python_once)):
        done: list[dict] = []
        error: str | None = None
        texts: list[str] = []
        for _ in range(runs):
            if name == "rust":
                seconds, error = once(case, method)
            else:
                seconds, error, texts = once(case, method)
            if seconds is None:
                break
            done.append(seconds)
        out[name] = median_of(done) if error is None else None
        out[f"{name}_error"] = error
        if name == "python":
            out["python_warnings"] = texts
        print(f"{case} {method} {name}: {error or 'done'}", file=sys.stderr)
    return out


def _cell(times: dict | None, key: str) -> str:
    """Return the table text of one time."""
    return "-" if times is None or key not in times else f"{times[key]:.3f}"


def table(results: dict) -> str:
    """Return the Markdown table of the results.

    Parameters
    ----------
    results : dict
        ``{(case, method): measure(...)}``.

    Returns
    -------
    str
        The table. It has one row for each fault, with the median seconds of the 3
        coordinates of Rust and of Python. ``-`` marks a time that does not exist.
    """
    head = "| case | method | fault | Rust c0 | Rust c1 | Rust c2 | Python c0 | Python c1 | Python c2 |"
    lines = [head, "|" + "---|" * 9]
    for (case, method), r in results.items():
        for fault in _fault_names(case):
            cells = [
                _cell(r[who], f"{fault}__{c}")
                for who in ("rust", "python")
                for c in range(COORDINATES)
            ]
            lines.append(f"| {case} | {method} | {fault} | " + " | ".join(cells) + " |")
    return "\n".join(lines)


def failures(results: dict) -> str:
    """Return the failure lines of the results, one for each failed program.

    Parameters
    ----------
    results : dict
        ``{(case, method): measure(...)}``.

    Returns
    -------
    str
        The lines, or the text ``none``.
    """
    lines = []
    for (case, method), r in results.items():
        for who in ("rust", "python"):
            if r[f"{who}_error"]:
                lines.append(f"- {case} {method} {who}: {r[f'{who}_error']}")
        for text in r["python_warnings"]:
            lines.append(f"- {case} {method} python warning: {text}")
    return "\n".join(lines) or "none"


def main() -> None:
    """Run the measurements and print the Markdown table and the failures."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--cases", nargs="+", default=CASES, choices=CASES)
    parser.add_argument("--methods", nargs="+", default=list(METHODS), choices=METHODS)
    args = parser.parse_args()
    build_rust()
    results = {
        (case, method): measure(case, method, args.runs)
        for case in args.cases
        for method in args.methods
    }
    print(table(results))
    print()
    print("Failures:")
    print(failures(results))


if __name__ == "__main__":
    main()
