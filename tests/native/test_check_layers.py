"""Tests for ``packages/loop_common_core/tools/check_layers.py`` (spec 013, D11)."""

import os
import stat
import subprocess
import sys
from pathlib import Path
from typing import Dict, List

import pytest

REPO = Path(__file__).resolve().parents[2]
SCRIPT = REPO / "packages" / "loop_common_core" / "tools" / "check_layers.py"


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def _fake_cargo(bin_dir: Path, trees: Dict[str, str]) -> None:
    """Write a fake ``cargo`` that prints a canned tree for ``-p <crate>``."""
    lines = ["#!/bin/sh", 'crate="$3"', 'case "$crate" in']
    for crate, out in trees.items():
        lines.append("  %s) printf '%%s\\n' %s ;;" % (crate, "'" + out.replace("'", "") + "'"))
    lines += ["  *) ;;", "esac"]
    exe = bin_dir / "cargo"
    _write(exe, "\n".join(lines) + "\n")
    exe.chmod(exe.stat().st_mode | stat.S_IEXEC)


def _tree(tmp: Path, trees: Dict[str, str] = None, files: Dict[str, str] = None) -> Path:
    root = tmp / "repo"
    _write(root / "packages/loop_interpolation_core/src/lib.rs", "pub fn ok() {}\n")
    _write(root / "packages/loop_model_core/src/lib.rs", "pub fn ok() {}\n")
    for rel, text in (files or {}).items():
        _write(root / rel, text)
    _fake_cargo(
        tmp / "bin",
        trees
        or {
            "loop-common-core": "loop-common-core v0.1.0",
            "loop-interpolation-core": "loop-interpolation-core v0.1.0",
            "loop-model-core": "loop-model-core v0.1.0",
        },
    )
    return root


def _run(tmp: Path, root: Path) -> "subprocess.CompletedProcess[str]":
    env = dict(os.environ, PATH=str(tmp / "bin") + os.pathsep + os.environ["PATH"])
    return subprocess.run(
        [sys.executable, str(SCRIPT), "--root", str(root)],
        capture_output=True,
        text=True,
        env=env,
    )


def test_script_exists() -> None:
    assert SCRIPT.is_file()


def test_clean_tree_passes(tmp_path: Path) -> None:
    res = _run(tmp_path, _tree(tmp_path))
    assert res.returncode == 0, res.stdout + res.stderr


CASES: List = [
    (
        "shared_definition",
        {"packages/loop_interpolation_core/src/x.rs": "pub struct BoundingBox {}\n"},
        None,
        "BoundingBox",
    ),
    (
        "wasm_in_tree",
        {},
        {
            "loop-common-core": "loop-common-core v0.1.0",
            "loop-interpolation-core": "loop-interpolation-core v0.1.0\nwasm-bindgen v0.2",
            "loop-model-core": "loop-model-core v0.1.0",
        },
        "wasm-bindgen",
    ),
    (
        "model_depends_on_solver",
        {},
        {
            "loop-common-core": "loop-common-core v0.1.0",
            "loop-interpolation-core": "loop-interpolation-core v0.1.0",
            "loop-model-core": "loop-model-core v0.1.0\nloop-interpolation-core v0.1.0",
        },
        "loop-interpolation-core",
    ),
    (
        "row_code",
        {"packages/loop_model_core/src/model/build.rs": "let p = Problem::new();\n"},
        None,
        "Problem::",
    ),
    (
        "global_state",
        {"packages/loop_model_core/src/g.rs": "static X: u32 = 1;\n"},
        None,
        "static",
    ),
    (
        "fold_uses_problem",
        {"packages/loop_model_core/src/model/fold.rs": "use SparseProblem;\n"},
        None,
        "SparseProblem",
    ),
    (
        "mesh_rows_uses_problem",
        {"packages/loop_model_core/src/model/mesh_rows.rs": "use SparseProblem;\n"},
        None,
        "SparseProblem",
    ),
]


@pytest.mark.parametrize("name,files,trees,word", CASES, ids=[c[0] for c in CASES])
def test_violation(tmp_path: Path, name: str, files: Dict[str, str], trees, word: str) -> None:
    root = _tree(tmp_path, trees=trees, files=files)
    res = _run(tmp_path, root)
    assert res.returncode == 1, res.stdout + res.stderr
    assert word in res.stdout
    assert len([ln for ln in res.stdout.splitlines() if ln.strip()]) == 1


def test_lifetime_and_comment_are_not_static(tmp_path: Path) -> None:
    root = _tree(
        tmp_path,
        files={
            "packages/loop_model_core/src/g.rs": "// static state\nfn f() -> &'static str { \"\" }\n"
        },
    )
    assert _run(tmp_path, root).returncode == 0
