#!/usr/bin/env python3
"""Shards of the Rust tests for the workflow native.yml.

Every test binary of the workspace (tests/*.rs and tests/*/main.rs of each
member crate) runs in exactly one shard of a feature set. The named shards
below list the slow binaries; the shard "rest" runs all other binaries and the
unit tests (--lib, --bins) and doc tests of the selected crates. A binary can
be split by test name: one shard runs the named tests (--exact), another runs
the binary with the same names skipped, so every test of it still runs once.

Commands:

  check                    Fail if a test binary is in no shard or in two
                           shards, or if a shard names a binary or a test
                           that does not exist.
  matrix --crates C --parallel full|threads|none
                           Print the JSON list for the matrix of the test job.
                           C is a comma-separated list of crate folders under
                           packages/, or "all".
  run --shard S --features none|parallel --crates C [--dry-run]
                           Run the cargo test commands of one shard.

Times are from run 50582911291 (ubuntu-latest, 4 cores, release).
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

MODEL = "loop_model_core"

# These 2 tests of update_mesh_fault take about 20 min each (single thread).
# The other 34 tests of the binary take about 13 min on 4 threads.
SLOW_MESH_FAULT = [
    "s4_a_mesh_fault_with_no_coordinate_2_data_has_frame_2_zero",
    "s4_the_raw_data_fallback_of_a_mesh_fault_gives_a_warning",
]


@dataclass(frozen=True)
class Bin:
    crate: str  # folder under packages/
    name: str  # test target name (file stem)
    only: tuple[str, ...] = ()  # run only these tests (exact names)
    skip: tuple[str, ...] = ()  # run all tests but these (exact names)


@dataclass
class Shard:
    name: str
    bins: list[Bin] = field(default_factory=list)
    rest: bool = False  # all binaries no other shard names, plus lib/bin/doc tests


SHARDS = [
    Shard("mesh-fault-slow", [Bin(MODEL, "update_mesh_fault", only=tuple(SLOW_MESH_FAULT))]),  # ~20 min
    Shard("mesh-fault-rest", [Bin(MODEL, "update_mesh_fault", skip=tuple(SLOW_MESH_FAULT))]),  # ~13 min
    Shard("faulted-fault", [Bin(MODEL, "update_faulted_fault"), Bin(MODEL, "engine_progress")]),  # ~11 + 3 min
    Shard("fault", [Bin(MODEL, "update_fault"), Bin(MODEL, "golden_surfaces")]),  # ~9 + 3 min
    Shard("rest", rest=True),  # ~7 min
]

# On a pull request the feature "parallel" runs only these tests: the tests
# that compile code behind cfg(feature = "parallel") or that check threads.
# A push to loopstructural2 or master runs all shards with "parallel".
THREADS_LIBS = ["loop_common_core", "loop_interpolation_core", MODEL]
THREADS_BINS = [
    Bin("loop_common_core", "mesh_parallel"),
    Bin("loop_interpolation_core", "mesh_threads"),
    Bin("loop_interpolation_core", "constraint_families"),
    Bin(MODEL, "golden_surfaces"),
    Bin(MODEL, "fault_gradient"),
    Bin(MODEL, "fault_restore"),
    Bin(MODEL, "model_eval"),
    Bin(MODEL, "surfaces_clip"),
]

# Crates with a feature "parallel". The others get it through these.
PARALLEL_CRATES = {"loop_common_core", "loop_interpolation_core", MODEL}


def members() -> dict[str, str]:
    """Map the folder of each workspace member to its package name."""
    ws = tomllib.loads((ROOT / "Cargo.toml").read_text())
    out = {}
    for m in ws["workspace"]["members"]:
        pkg = tomllib.loads((ROOT / m / "Cargo.toml").read_text())
        out[Path(m).name] = pkg["package"]["name"]
    return out


def test_bins() -> dict[str, list[str]]:
    """Map each member folder to the names of its integration test targets."""
    out: dict[str, list[str]] = {}
    for crate in members():
        tests = ROOT / "packages" / crate / "tests"
        names = []
        if tests.is_dir():
            names += [p.stem for p in tests.glob("*.rs")]
            names += [p.parent.name for p in tests.glob("*/main.rs")]
        out[crate] = sorted(names)
    return out


def named_bins() -> set[tuple[str, str]]:
    return {(b.crate, b.name) for s in SHARDS for b in s.bins}


def check() -> int:
    errors = []
    bins = test_bins()
    every = {(c, n) for c, names in bins.items() for n in names}
    rest_shards = [s.name for s in SHARDS if s.rest]
    if len(rest_shards) != 1:
        errors.append(f"there must be exactly one rest shard, found {rest_shards}")

    # A binary named in a shard must exist, and its test names must exist.
    for s in SHARDS:
        for b in s.bins:
            if (b.crate, b.name) not in every:
                errors.append(f"shard {s.name}: no test binary {b.crate}/tests/{b.name}.rs")
                continue
            src = (ROOT / "packages" / b.crate / "tests" / f"{b.name}.rs").read_text()
            for t in b.only + b.skip:
                if not re.search(rf"\bfn {re.escape(t)}\s*\(", src):
                    errors.append(f"shard {s.name}: no test {t} in {b.crate}/tests/{b.name}.rs")
    for b in THREADS_BINS:
        if (b.crate, b.name) not in every:
            errors.append(f"threads: no test binary {b.crate}/tests/{b.name}.rs")

    # Each binary runs in exactly one shard. A binary that is split by test
    # name is in 2 shards: one runs the names (only), one skips them (skip),
    # and the two lists must be equal.
    for crate, name in sorted(every):
        entries = [(s, b) for s in SHARDS for b in s.bins if (b.crate, b.name) == (crate, name)]
        if not entries:
            shards = rest_shards  # the rest shard runs it
        else:
            whole = [s.name for s, b in entries if not b.only and not b.skip]
            only = [set(b.only) for _, b in entries if b.only]
            skip = [set(b.skip) for _, b in entries if b.skip]
            ok = (len(whole) == 1 and not only and not skip) or (
                not whole and len(only) == 1 and len(skip) == 1 and only[0] == skip[0]
            )
            if not ok:
                errors.append(
                    f"{crate}/tests/{name}.rs is not in exactly one shard: "
                    + ", ".join(s.name for s, _ in entries)
                )
            shards = [s.name for s, _ in entries]
        print(f"{crate}/tests/{name}.rs -> {', '.join(shards)}")

    for e in errors:
        print(f"ERROR: {e}", file=sys.stderr)
    if not errors:
        print(f"OK: {len(every)} test binaries, each in exactly one shard.")
    return 1 if errors else 0


def parse_crates(text: str) -> list[str]:
    known = list(members())
    if text.strip() == "all":
        return known
    crates = [c for c in (x.strip() for x in text.split(",")) if c]
    unknown = [c for c in crates if c not in known]
    if unknown:
        sys.exit(f"unknown crates: {unknown}; known: {known}")
    return crates


def shard_runs(shard: Shard, crates: list[str]) -> bool:
    if shard.rest:
        return bool(crates)
    return any(b.crate in crates for b in shard.bins)


def matrix(crates: list[str], parallel: str) -> list[dict]:
    out = []
    for s in SHARDS:
        if shard_runs(s, crates):
            out.append({"features": "none", "shard": s.name})
    has_parallel = any(c in PARALLEL_CRATES for c in crates)
    if parallel == "full" and has_parallel:
        for s in SHARDS:
            if shard_runs(s, crates):
                out.append({"features": "parallel", "shard": s.name})
    elif parallel == "threads" and has_parallel:
        out.append({"features": "parallel", "shard": "threads"})
    return out


def commands(shard_name: str, features: str, crates: list[str]) -> list[list[str]]:
    pkgs = members()
    base = ["cargo", "test", "--release"]
    if features == "parallel":
        if not any(c in PARALLEL_CRATES for c in crates):
            return []
        base += ["--features", "parallel"]
    elif features != "none":
        sys.exit(f"unknown feature set {features}")

    def sel(cs):
        return [a for c in cs for a in ("-p", pkgs[c])]

    def bin_cmds(bins: list[Bin]) -> list[list[str]]:
        cmds = []
        whole = [b for b in bins if not b.only and not b.skip and b.crate in crates]
        if whole:
            cs = sorted({b.crate for b in whole})
            cmds.append(base + sel(cs) + [a for b in whole for a in ("--test", b.name)])
        for b in bins:
            if b.crate not in crates or not (b.only or b.skip):
                continue
            cmd = base + sel([b.crate]) + ["--test", b.name, "--", "--exact"]
            cmd += list(b.only) if b.only else [a for t in b.skip for a in ("--skip", t)]
            cmds.append(cmd)
        return cmds

    if shard_name == "threads":
        if features != "parallel":
            sys.exit("the threads shard runs with --features parallel")
        libs = [c for c in THREADS_LIBS if c in crates]
        cmds = [base + sel(libs) + ["--lib"]] if libs else []
        return cmds + bin_cmds(THREADS_BINS)

    shard = next((s for s in SHARDS if s.name == shard_name), None)
    if shard is None:
        sys.exit(f"unknown shard {shard_name}")
    if not shard.rest:
        return bin_cmds(shard.bins)

    named = named_bins()
    bins = test_bins()
    rest = [Bin(c, n) for c in crates for n in bins[c] if (c, n) not in named]
    cmds = [base + sel(crates) + ["--lib", "--bins"]]
    cmds += bin_cmds(rest)
    cmds.append(base + sel(crates) + ["--doc"])
    return cmds


def run(shard: str, features: str, crates: list[str], dry_run: bool) -> int:
    failed = []
    for cmd in commands(shard, features, crates):
        print("+ " + " ".join(cmd), flush=True)
        if dry_run:
            continue
        if subprocess.run(cmd, cwd=ROOT).returncode != 0:
            failed.append(" ".join(cmd))
    for f in failed:
        print(f"FAILED: {f}", file=sys.stderr)
    return 1 if failed else 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("check")
    m = sub.add_parser("matrix")
    m.add_argument("--crates", required=True)
    m.add_argument("--parallel", choices=["full", "threads", "none"], required=True)
    r = sub.add_parser("run")
    r.add_argument("--shard", required=True)
    r.add_argument("--features", choices=["none", "parallel"], required=True)
    r.add_argument("--crates", required=True)
    r.add_argument("--dry-run", action="store_true")
    a = p.parse_args()
    if a.cmd == "check":
        return check()
    if a.cmd == "matrix":
        print(json.dumps(matrix(parse_crates(a.crates), a.parallel)))
        return 0
    return run(a.shard, a.features, parse_crates(a.crates), a.dry_run)


if __name__ == "__main__":
    sys.exit(main())
