#!/usr/bin/env python3
"""Check the crate layers of the native workspace (spec 013, D11).

Prints one line for each problem and exits 1 if there is any, else 0.
Standard library only.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

SHARED = [
    "StructuredGrid3D",
    "BoundingBox",
    "RigidTransform",
    "TetraSupport",
    "Observation",
    "CoreError",
    "SolveReport",
    "Interpolator",
    "ScalarEvaluator",
    "VectorEvaluator",
    "RegionEvaluator",
]
ENGINE_CRATES = ["loop-common-core", "loop-interpolation-core", "loop-model-core"]
FORBIDDEN_DEPS = ["pyo3", "numpy", "wasm-bindgen"]
ROW_EXCEPTIONS = []
ROW_WORDS = ["SparseProblem", "Problem::", "add_rows(", "loop_interpolation_core"]
# `static` as a keyword: not a lifetime (`'static`) and not part of a longer word.
STATIC_RE = re.compile(r"(?<![\w'])static\b|lazy_static|thread_local|\bOnceLock\b")
DEF_RE = re.compile(r"\b(?:struct|enum|trait|type)\s+({})\b".format("|".join(SHARED)))


def _rs_files(src: Path) -> list[Path]:
    return sorted(src.rglob("*.rs")) if src.is_dir() else []


def _code(line: str) -> str:
    """Return ``line`` without a ``//`` comment (doc comments included)."""
    return line.split("//", 1)[0]


def check_shared_definitions(root: Path) -> list[str]:
    """Rule 1: a shared name defined in the solver or model crate."""
    out: list[str] = []
    for crate in ("loop_interpolation_core", "loop_model_core"):
        for f in _rs_files(root / "packages" / crate / "src"):
            for n, line in enumerate(f.read_text(errors="replace").splitlines(), 1):
                m = DEF_RE.search(_code(line))
                if m:
                    out.append(
                        f"rule 1: {f.relative_to(root)}:{n} defines shared name {m.group(1)}"
                    )
    return out


def _cargo_tree(root: Path, crate: str) -> tuple[list[str] | None, str]:
    try:
        r = subprocess.run(
            ["cargo", "tree", "-p", crate, "-e", "normal", "--prefix", "none"],
            cwd=str(root),
            capture_output=True,
            text=True,
            check=False,
        )
    except OSError as exc:
        return None, str(exc)
    if r.returncode != 0:
        return None, r.stderr.strip().splitlines()[-1] if r.stderr.strip() else "failed"
    return [ln.split()[0] for ln in r.stdout.splitlines() if ln.strip()], ""


def check_dependencies(root: Path) -> list[str]:
    """Rules 2 and 3: forbidden crates in the dependency trees."""
    out: list[str] = []
    for crate in ENGINE_CRATES:
        names, err = _cargo_tree(root, crate)
        if names is None:
            out.append(f"rule 2: cargo tree -p {crate} failed: {err}")
            continue
        for bad in FORBIDDEN_DEPS:
            if bad in names:
                out.append(f"rule 2: {crate} depends on {bad}")
        if crate == "loop-model-core" and "loop-interpolation-core" in names:
            out.append("rule 3: loop-model-core depends on loop-interpolation-core")
    return out


def check_rows_and_statics(root: Path) -> list[str]:
    """Rules 4 and 5: row code and global state in the model crate."""
    out: list[str] = []
    src = root / "packages" / "loop_model_core" / "src"
    for f in _rs_files(src):
        rel = f.relative_to(src).as_posix()
        for n, line in enumerate(f.read_text(errors="replace").splitlines(), 1):
            if rel not in ROW_EXCEPTIONS:
                for w in ROW_WORDS:
                    if w in line:
                        out.append(f"rule 4: {f.relative_to(root)}:{n} contains {w}")
            m = STATIC_RE.search(_code(line))
            if m:
                out.append(f"rule 5: {f.relative_to(root)}:{n} contains {m.group(0)}")
    return out


def main(argv: list[str] | None = None) -> int:
    """Run all checks. Returns the exit code."""
    default = Path(__file__).resolve().parents[3]
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--root", type=Path, default=default, help="repository root")
    root = ap.parse_args(argv).root.resolve()
    problems = (
        check_shared_definitions(root) + check_dependencies(root) + check_rows_and_statics(root)
    )
    for p in problems:
        print(p)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
