"""
2b. Refolded folds
===================
The previous example modelled a single fold generation using a fold
frame. Multiply-deformed terranes often contain **refolded folds**, where
an earlier folded foliation is itself folded by a later deformation event.
The recipe builder handles this by nesting fold frames: a fold frame can
itself be folded by an older fold frame, and a folded foliation can then
be built within that nested coordinate system.

This example builds three progressively older/more-deformed features from
the Laurent et al. (2016) synthetic refolded-fold dataset:

* ``s2`` - the youngest fold frame, built directly from the data
* ``s1`` - an older fold frame, itself folded within ``s2``
* ``s0`` - the original bedding, folded within ``s1``

This example is the v2 twin of ``examples/v1/2_fold/plot_2_refolded_folds.py``.
It uses ``loop_model_core.RecipeBuilder`` and the Rust engine.
"""

import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder
from matplotlib import pyplot as plt

from LoopStructural.datasets import load_laurent2016

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    triangles = np.asarray(surface["triangles"], dtype=np.int64)
    faces = np.hstack([np.full((len(triangles), 1), 3, dtype=np.int64), triangles])
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces.ravel())


def to_grid(block: dict) -> pv.ImageData:
    """Make a pyvista grid from a block model of the engine."""
    cells = np.asarray(block["cells"], dtype=int)
    grid = pv.ImageData(dimensions=cells + 1, spacing=block["cell_sizes"], origin=block["origin"])
    for name, values in block["data"].items():
        if block["association"][name] == "cell" and len(values) == grid.n_cells:
            grid.cell_data[name] = np.asarray(values, dtype=float)
    return grid


def section(model: Model, filled: str, lines: str, title: str) -> None:
    """Draw a horizontal section of one feature with the contours of another."""
    x = np.linspace(bb[0, 0], bb[1, 0], 80)
    y = np.linspace(bb[0, 1], bb[1, 1], 80)
    xx, yy = np.meshgrid(x, y)
    xyz = np.c_[xx.ravel(), yy.ravel(), np.full(xx.size, 0.5 * (bb[0, 2] + bb[1, 2]))]
    fig, ax = plt.subplots(figsize=(6, 5), layout="constrained")
    contours = ax.contourf(
        xx, yy, model.evaluate(filled, xyz).reshape(xx.shape), levels=20, cmap="viridis"
    )
    ax.contour(
        xx,
        yy,
        model.evaluate(lines, xyz).reshape(xx.shape),
        levels=10,
        colors="white",
        linewidths=0.5,
    )
    ax.set(xlabel="X", ylabel="Y", title=title)
    fig.colorbar(contours, ax=ax, label=filled)
    plt.show()


data, bb = load_laurent2016()
# The table has the v1 columns (``gx``, ``gy``, ``gz``).
# ``import_orientations`` changes the table to the columns
# ``vx vy vz vector_type`` and keeps the vector values and the row order.
data = pd.DataFrame(RecipeBuilder.import_orientations(data))
data.head()

# add an extra value constraint for "s2" so that its scalar field has at
# least two distinct values to interpolate between
newdata = pd.DataFrame(
    [[5923.504395, 4748.135254, 3588.621094, "s2", 1.0]],
    columns=["X", "Y", "Z", "feature_name", "val"],
)
data = pd.concat([data, newdata], sort=False)

# v1 -> v2: the builder takes the box and the data in its constructor.
# The features go in age order, oldest first: s2, s1, s0. This is the same
# order as in v1. The builder has no ``damp`` setting and the twin leaves out
# ``solver="lu"``, so the engine uses its own solver.
builder = RecipeBuilder(bb[0, :], bb[1, :], data=data)

######################################################################
# Modelling S2
# ~~~~~~~~~~~~
# ``s2`` is the youngest, least-deformed fold generation, so it can be
# built as a standard fold frame directly from the orientation and
# lineation observations.

s2 = builder.add_fold_frame("s2", nelements=10000, buffer=0.5)

######################################################################
# Modelling S1
# ~~~~~~~~~~~~
# ``s1`` is an older fold frame that has itself been refolded by the
# ``s2`` deformation event, so it is built with
# :code:`add_folded_fold_frame`, passing ``s2`` as the fold
# frame it is folded within, rather than the plain
# :code:`add_fold_frame` used for ``s2`` above.

s1 = builder.add_folded_fold_frame(
    "s1", fold_frame=s2, av_fold_axis=True, nelements=50000, buffer=0.3, limb_wl=4
)

######################################################################
# Modelling S0
# ~~~~~~~~~~~~
# ``s0`` is the original bedding, folded within the (already refolded)
# ``s1`` fold frame using :code:`add_folded_foliation`, in the
# same way the single-fold example folded ``s0`` within ``s1`` directly.
# A folded foliation uses ``DFI``, so the twin gives it.

s0 = builder.add_folded_foliation(
    "s0",
    fold_frame=s1,
    interpolatortype="DFI",
    av_fold_axis=True,
    nelements=50000,
    buffer=0.2,
)

model = builder.build()
golden_models["ex_fold_2_refolded_folds"] = model

######################################################################
# Plot S2
# ~~~~~~~
# v1 draws the scalar field of the first coordinate of ``s2`` (the feature
# name gives that coordinate), its surfaces at 0 and 1, and the data.
# The twin uses a block model for the scalar field.

block = model.block_model(features=["s2", "s1", "s0"])
grid = to_grid(block)
s2_data = data[data["feature_name"] == "s2"][["X", "Y", "Z"]].to_numpy(dtype=float)

plotter = pv.Plotter()
plotter.add_mesh(grid, scalars="s2", cmap="prism")
for surface in model.isosurfaces("s2", [0, 1])["surfaces"]:
    plotter.add_mesh(to_mesh(surface), color="lightgrey")
plotter.add_points(s2_data, color="black", point_size=5)
plotter.show()

######################################################################
# Plot S1
# ~~~~~~~
plotter = pv.Plotter()
plotter.add_mesh(grid, scalars="s1", cmap="prism")
plotter.show()

######################################################################
# S2/S1 S-Plots
# ~~~~~~~~~~~~~
# v1 plots the fold limb rotation angle of ``s1`` against the ``s2``
# coordinate. The engine model has no rotation angle plot. The twin shows
# ``s1`` with the contours of ``s2`` on a horizontal section instead.
section(model, "s1", "s2", "Fold frame s1 and fold frame s2 (white)")

######################################################################
# Plot S0
# ~~~~~~~
plotter = pv.Plotter()
plotter.add_mesh(grid, scalars="s0", cmap="tab20")
plotter.show()

######################################################################
# S1/S0 S-Plots
# ~~~~~~~~~~~~~
# The twin shows ``s0`` with the contours of ``s1`` on the same section.
section(model, "s0", "s1", "Folded foliation s0 and fold frame s1 (white)")

plotter = pv.Plotter()
for surface in model.isosurfaces("s0", 10)["surfaces"]:
    mesh = to_mesh(surface)
    mesh["s0"] = np.full(mesh.n_points, surface["data"]["value"][0])
    plotter.add_mesh(mesh, scalars="s0", cmap="tab20")
plotter.show()
