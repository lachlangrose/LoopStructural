"""Figures of the report, from the CSV files and from short solves.

python -m scripts.validation.direction_distance.figures
"""

from __future__ import annotations

import logging
from pathlib import Path

import matplotlib
import matplotlib.pyplot as plt
import numpy as np
import pandas as pd

from .cases import Concentric, Similar
from .experiments_frames import FullRing, build_now, cells_for
from .methods import solve_least_squares, solve_upwind

matplotlib.use("Agg")
ROOT = Path("docs/investigations/frame-direction-distance")
BLUE, ORANGE, AQUA = "#257de0", "#f47230", "#00b894"
INK, INK2, GRID, AXIS = "#191919", "#666666", "#e7e7e7", "#c2c2c2"
plt.rcParams.update(
    {
        "font.size": 10,
        "text.color": INK,
        "axes.edgecolor": AXIS,
        "axes.labelcolor": INK2,
        "axes.titlesize": 10.5,
        "axes.titlelocation": "left",
        "xtick.color": INK2,
        "ytick.color": INK2,
        "axes.spines.top": False,
        "axes.spines.right": False,
        "legend.frameon": False,
        "figure.dpi": 130,
    }
)
SEQUENTIAL = matplotlib.colors.LinearSegmentedColormap.from_list(
    "blue", ["#cce3fd", "#84b9f3", "#338ced", "#1b64be", "#0e3d7e"]
)
DIVERGING = matplotlib.colors.LinearSegmentedColormap.from_list(
    "blue_red", ["#1757ac", "#84b9f3", "#efefef", "#f2a3a3", "#b32a2b"]
)


def save(fig, name):
    (ROOT / "figures").mkdir(parents=True, exist_ok=True)
    fig.savefig(ROOT / "figures" / name)
    plt.close(fig)
    print("wrote", name)


def read(name):
    return pd.read_csv(ROOT / "results" / f"{name}.csv")


def section(case, n=180):
    """Grid of points in the x-z section at mid y."""
    x = np.linspace(case.lo[0], case.hi[0], 2 * n)
    z = np.linspace(case.lo[2], case.hi[2], n)
    xx, zz = np.meshgrid(x, z)
    margin = 1e-6 * (case.hi - case.lo)
    p = np.c_[xx.ravel(), np.full(xx.size, 1.0), zz.ravel()]
    return xx, zz, np.clip(p, case.lo + margin, case.hi - margin)


def sections():
    """T and its rate along the layers, for the frame of today and for the new model."""
    fig, axes = plt.subplots(4, 3, figsize=(12, 10.5), layout="constrained")
    for block, case in enumerate((Concentric(), Similar())):
        q = np.random.default_rng(1).uniform(case.eval_lo, case.eval_hi, (12, 3))
        data = np.c_[q, case.distance(q)]
        now = build_now(case, "FDI", data)
        new = solve_least_squares("FDI", case.lo, case.hi, cells_for(case), case.t1, data)
        xx, zz, p = section(case)
        t, f0 = case.t1(p), case.f0(p).reshape(xx.shape)
        truth = case.distance(p)
        levels = np.linspace(truth.min(), truth.max(), 21)
        columns = (
            ("Truth", truth, np.ones(len(p))),
            (
                "Now: one field, 12 values",
                now.evaluate_value(p),
                np.einsum("ij,ij->i", now.evaluate_gradient(p), t),
            ),
            (
                "New: t and T (option a, FDI), 12 values",
                new.evaluate_value(p),
                np.einsum("ij,ij->i", new.evaluate_gradient(p), t),
            ),
        )
        for j, (title, value, rate) in enumerate(columns):
            ax = axes[2 * block, j]
            value = np.ma.masked_invalid(value.reshape(xx.shape))
            im = ax.contourf(xx, zz, value, levels=levels, cmap=SEQUENTIAL, extend="both")
            ax.contour(xx, zz, f0, levels=9, colors="white", linewidths=0.8)
            ax.set_title(f"{title}: T")
            ax2 = axes[2 * block + 1, j]
            rate = np.ma.masked_invalid(rate.reshape(xx.shape))
            im2 = ax2.pcolormesh(xx, zz, rate, cmap=DIVERGING, vmin=0, vmax=2, rasterized=True)
            ax2.contour(xx, zz, f0, levels=9, colors=INK2, linewidths=0.5)
            ax2.set_title("dT/ds along the layer (1 is correct)")
            for a in (ax, ax2):
                a.set_aspect("equal")
            if j == 0:
                ax.set_ylabel(f"{case.name} fold\nz")
                ax2.set_ylabel("z")
        fig.colorbar(im, ax=axes[2 * block, :], shrink=0.85, label="T")
        fig.colorbar(im2, ax=axes[2 * block + 1, :], shrink=0.85).set_label("dT/ds", labelpad=8)
    save(fig, "sections.png")


def same_data():
    """Now against new with the same values and headings."""
    table = read("same_data")
    methods = {
        "now: values and headings": ("now", ORANGE, "o"),
        "new: fitted vector": ("new, t from a fitted vector", BLUE, "s"),
        "new: axis and pitch": ("new, t from axis and pitch", AQUA, "^"),
    }
    fig, axes = plt.subplots(2, 3, figsize=(11, 6), layout="constrained", sharex=True, sharey="row")
    for j, case in enumerate(("concentric", "similar", "curved")):
        for i, (key, label) in enumerate(
            (("nrmse", "error of T (nrmse)"), ("rate_cv", "variation of dT/ds (CV)"))
        ):
            ax = axes[i, j]
            for method, (name, color, marker) in methods.items():
                s = table[(table.case == case) & (table.method == method)]
                ax.plot(
                    s.n_data, s[key], color=color, marker=marker, ms=8, lw=2, label=name,
                    mec="white", mew=1.5,
                )  # fmt: skip
            ax.set_yscale("log")
            ax.set_xscale("log")
            ax.set_xticks([4, 12, 40], ["4", "12", "40"])
            ax.minorticks_off()
            ax.grid(axis="y", color=GRID, lw=0.8)
            if j == 0:
                ax.set_ylabel(label)
            if i == 0:
                ax.set_title({"curved": "curved fault"}.get(case, f"{case} fold"))
            else:
                ax.set_xlabel("number of points with a value and a heading")
    handles, labels = axes[0, 0].get_legend_handles_labels()
    fig.legend(handles, labels, loc="outside upper center", ncols=3)
    save(fig, "same_data.png")


def methods():
    """Accuracy and missing points of the options, with t from a fitted f0."""
    table = read("methods")
    table = table[
        (table.t == "from fitted f0") & table.case.isin(["concentric", "similar", "curved"])
    ]
    cells = {"concentric": "48x4x24", "similar": "48x4x24", "curved": "20x20x20"}
    table = table[table.cells == table.case.map(cells)]
    order = list(dict.fromkeys(table.method))[::-1]
    fig, axes = plt.subplots(1, 3, figsize=(12, 4), layout="constrained", sharey=True)
    styles = {"concentric": (BLUE, "o"), "similar": (ORANGE, "s"), "curved": (AQUA, "^")}
    for ax, (key, label) in zip(
        axes,
        (
            ("nrmse", "error of T (nrmse)"),
            ("rate_cv", "variation of dT/ds (CV)"),
            ("lost", "part of reachable points with no T"),
        ),
    ):
        for case, (color, marker) in styles.items():
            s = table[table.case == case].set_index("method").loc[order]
            ax.scatter(
                s[key], range(len(order)), color=color, marker=marker, s=70, edgecolor="white",
                linewidth=1.5, label={"curved": "curved fault"}.get(case, f"{case} fold"), zorder=3,
            )  # fmt: skip
        ax.set_xlabel(label)
        ax.set_yticks(range(len(order)), order)
        ax.grid(axis="y", color=GRID, lw=0.8)
        ax.set_xlim(left=0)
    axes[2].legend(loc="lower right", fontsize=9)
    save(fig, "methods.png")


def directions():
    """The 95th percentile of the error of t for each way to make t."""
    table = read("directions")
    table = table[(table.f0 == "fitted") & (table.n_headings == 20)]
    order = list(dict.fromkeys(table.option))[::-1]
    cases = ("similar", "concentric", "full ring", "curved")
    fig, axes = plt.subplots(
        1, 4, figsize=(12, 3.4), layout="constrained", sharey=True, sharex=True
    )
    for ax, case in zip(axes, cases):
        s = table[table.case == case].set_index("option").loc[order]
        ax.barh(range(len(order)), s.error_p95, height=0.55, color=BLUE)
        for i, v in enumerate(s.error_p95):
            ax.text(v + 3, i, f"{v:.0f}", va="center", color=INK, fontsize=9)
        ax.set_yticks(range(len(order)), order)
        ax.set_xlim(0, 200)
        ax.set_title({"curved": "curved fault"}.get(case, f"{case}"))
        ax.set_xlabel("error of t, p95 (degrees)")
    save(fig, "directions.png")


def faults():
    """Displacement error of the curved fault."""
    table = read("faults")
    table = table[(table.case == "curved") & (table.profile == "BaseFault")]
    order = list(table.method)[::-1]
    table = table.set_index("method").loc[order]
    fig, axes = plt.subplots(1, 2, figsize=(11, 3.2), layout="constrained", sharey=True)
    for ax, (key, label) in zip(
        axes,
        (
            ("error_rms", "rms error of the moved points (true move: up to 1.5)"),
            ("across_own_f0_rms", "rms movement across the f0 of the model"),
        ),
    ):
        ax.barh(range(len(order)), table[key], height=0.55, color=BLUE)
        for i, v in enumerate(table[key]):
            ax.text(v, i, f"  {v:.2g}", va="center", color=INK, fontsize=9)
        ax.set_yticks(range(len(order)), order)
        ax.set_xlim(0, 1.2 * table[key].max())
        ax.set_xlabel(label)
    save(fig, "faults.png")


def loops():
    """T where the streamlines are loops."""
    case = FullRing()
    cells = np.array([48, 4, 48])
    s = case.start_points(200)
    values = np.c_[s, np.zeros(len(s))]
    args = (case.lo, case.hi, cells)

    def cut(q):
        v = case.t1(q)
        far = np.abs(np.arctan2(q[:, 0], q[:, 2])) > np.radians(150)
        v[far | (case.f0(q) > 6.0)] = np.nan
        return v

    xx, zz, p = section(case)
    fields = (
        ("Truth (cut at the bottom)", case.distance(p)),
        ("c: upwind", solve_upwind(*args, case.t1, case.sigma).evaluate_value(p)),
        ("a: FDI", solve_least_squares("FDI", *args, case.t1, values).evaluate_value(p)),
        (
            "a: FDI, no rows at the cut",
            solve_least_squares("FDI", *args, cut, values).evaluate_value(p),
        ),
    )
    fig, axes = plt.subplots(1, 4, figsize=(12, 3.4), layout="constrained", sharey=True)
    for ax, (title, value) in zip(axes, fields):
        value = np.ma.masked_invalid(value.reshape(xx.shape))
        im = ax.pcolormesh(xx, zz, value, cmap=DIVERGING, vmin=-16, vmax=16, rasterized=True)
        ax.contour(xx, zz, case.f0(p).reshape(xx.shape), levels=6, colors=INK2, linewidths=0.5)
        ax.set_title(title)
        ax.set_aspect("equal")
    fig.colorbar(im, ax=axes, shrink=0.85, label="T (white: no T)")
    save(fig, "loops.png")


def main():
    logging.disable(logging.CRITICAL)
    for function in (same_data, methods, directions, faults, loops, sections):
        function()


if __name__ == "__main__":
    main()
