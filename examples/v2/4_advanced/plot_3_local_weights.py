"""
4c. Local data weighting
============================
This example is the v2 twin of the v1 example of the same name. It uses
the ``RecipeBuilder`` of ``loop_model_core`` and the Rust engine.

LoopStructural primarily uses discrete interpolation methods (e.g. finite
differences on a regular grid, or linear/quadratic on tetrahedral
meshes). The interpolation is determined by combining a regularisation
term and the data weights. The default behaviour is for every data point
to be weighted equally, however it is also possible to vary these
weights per-datapoint or uniformly across the whole dataset.
"""

import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder

from LoopStructural.datasets import load_claudius

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


def plot_surfaces(model: Model, values: np.ndarray) -> None:
    """Draw the isosurfaces of the feature ``strati`` at the data values."""
    plotter = pv.Plotter()
    plotter.set_background("white")
    for surface in model.isosurfaces("strati", values=[float(v) for v in values])["surfaces"]:
        plotter.add_mesh(to_mesh(surface), label=surface["name"])
    plotter.show()


##################################################################################################
# Use the Claudius case study
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~
data, bb = load_claudius()
# The table has the v1 columns (``nx``, ``ny``, ``nz``).
# ``import_orientations`` changes the table to the columns
# ``vx vy vz vector_type`` and keeps the vector values and the row order.
data = pd.DataFrame(RecipeBuilder.import_orientations(data))
data.head()

# v1 -> v2: the builder takes the box and the table, and it solves in
# ``build()``. The box has the 22 by 32 by 16 steps of the reference model.
# ``cpw``, ``npw`` and ``regularisation`` go to ``**settings``. Each model
# below gives the settings that differ from the defaults of the engine:
# ``nelements``, ``interpolatortype``, the weights and ``tol``.

##################################################################################################
# Build model with constant weighting
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# ``cpw``/``npw`` set the weight for the control (value) points and the
# gradient normal constraints respectively, applied uniformly to all data
# of that type - here both are left at the default of 1.0, weighted
# equally against the regularisation term.
builder = RecipeBuilder(bb[0, :], bb[1, :], nsteps=(22, 32, 16), data=data)
builder.add_foliation(
    "strati",
    nelements=10_000,
    interpolatortype="FDI",
    cpw=1.0,
    npw=1.0,
    regularisation=1.0,
    tol=5.4e-7,
)
model = builder.build()
golden_models["ex_advanced_3_local_weights_a"] = model
plot_surfaces(model, data["val"].dropna().unique())

##################################################################################################
# Increase the weight of the value constraints
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# Raising ``cpw`` relative to ``npw`` and the regularisation term makes
# the interpolator honour the value observations more closely, at the
# cost of a less smooth surface. The reference model of this case uses a
# tighter solver: ``tol`` 1e-10 and an ``rtol`` of 1e-12.

builder = RecipeBuilder(bb[0, :], bb[1, :], nsteps=(22, 32, 16), data=data)
builder.add_foliation(
    "strati",
    nelements=10_000,
    interpolatortype="FDI",
    cpw=10.0,
    npw=1.0,
    regularisation=1.0,
    tol=1e-10,
    solver_kwargs={"rtol": 1e-12},
)
model = builder.build()
golden_models["ex_advanced_3_local_weights_b"] = model
plot_surfaces(model, data["val"].dropna().unique())

##################################################################################################
# Locally vary weights
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# Rather than a single uniform weight, an optional ``w`` column in the
# input data is picked up automatically and used as a per-point weight
# multiplier - here reduced to 1% for points in the northern part of the
# model, so those observations barely constrain the surface at all.

data, bb = load_claudius()
data = pd.DataFrame(RecipeBuilder.import_orientations(data))
data["w"] = 1.0
data.loc[data["Y"] > (bb[1, 1] - bb[0, 1]) * 0.2 + bb[0, 1], "w"] = 0.01
data.sample(10)

# cpw/npw are multipliers applied on top of the per-point "w" column
builder = RecipeBuilder(bb[0, :], bb[1, :], nsteps=(22, 32, 16), data=data)
builder.add_foliation(
    "strati",
    nelements=10_000,
    interpolatortype="FDI",
    cpw=1.0,
    npw=1.0,
    regularisation=1.0,
    tol=5.4e-7,
)
model = builder.build()
golden_models["ex_advanced_3_local_weights_c"] = model
plot_surfaces(model, data["val"].dropna().unique())
