"""

1b. Implicit surface modelling
===============================
This tutorial shows how to make an implicit surface representation of
surfaces from orientation and location observations. It is the twin of the
v1 example of the same name. It uses the ``RecipeBuilder`` of
``loop_model_core`` and the engine ``Model``.

Implicit surface representation finds an unknown function where
:math:`f(x,y,z)` matches observations of the surface geometry. The scalar
field gives the distance away from a reference horizon. The reference
horizon is arbitrary and can be:

-  a single geological surface, where the scalar field gives the signed
   distance away from this surface (positive above, negative below)
-  a set of conformable horizons, where the same scalar field represents all
   of them and the thickness of each layer gives the relative scalar value
   of each surface

This tutorial shows both approaches for a number of horizons picked from
seismic data. It does these steps:

1. make a recipe builder, which includes the data and one foliation with
   the stratigraphy of the model, then
2. draw the data, the model surfaces and a block diagram.
"""

#########################################################################
# Imports
# ~~~~~~~
# Import the builder from ``loop_model_core`` and the demo data from
# LoopStructural. Use ``pyvista`` for the 3D figures.

import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder

from LoopStructural.datasets import load_claudius  # demo data

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}

######################################################################
# Load Example Data
# ~~~~~~~~~~~~~~~~~
# The data is the same as in the v1 example. The `load_claudius` function
# gives the data and the bounding box (bb) of the model.

data, bb = load_claudius()
data = pd.DataFrame(RecipeBuilder.import_orientations(data))

# Show the unique scalar field values in the data
print(data["val"].unique())

######################################################################
# Look at the data
# ~~~~~~~~~~~~~~~~
# The table has these columns:
# * `X`, `Y`, `Z`: coordinates of the observation
# * `feature_name`: the name that links the data to a feature
# * `val`: scalar field value (distance from a reference horizon)
# * `vx`, `vy`, `vz`: components of the orientation vector
# * `vector_type`: what the vector is (here `normal`, the normal to the surface)
#
# The v1 table has `nx`, `ny` and `nz`. ``RecipeBuilder.import_orientations``
# changes them to these columns. A version 3 table stores `vx`, `vy`, `vz`
# and `vector_type`. Strike and dip are an import.

# Show the unique feature names in the data
print(data["feature_name"].unique())

# Draw the data points and the orientation vectors in 3D
value_rows = data[~np.isnan(data["val"])]
normal_rows = data[~np.isnan(data["vx"])]
plotter = pv.Plotter()
plotter.set_background("white")
plotter.add_points(
    value_rows[["X", "Y", "Z"]].to_numpy(dtype=float),
    scalars=value_rows["val"].to_numpy(dtype=float),
)
plotter.add_arrows(
    normal_rows[["X", "Y", "Z"]].to_numpy(dtype=float),
    normal_rows[["vx", "vy", "vz"]].to_numpy(dtype=float),
    mag=100,
)
plotter.show()

######################################################################
# Make the recipe
# ~~~~~~~~~~~~~~~
# The builder takes the box and the data table. In v2 the stratigraphic
# column is part of the foliation: the argument ``units`` gives the units
# of the group from the base up, with thickness and id. The scalar field
# ranges are the cumulative thicknesses 0, 60, 250, 330 and 600.
# The v1 default column ends in an empty basement. The v2 builder has no
# basement here (``basement=False``).
#
# The settings below are the ones of the v1 reference. The "nsteps" keyword
# is the v1 default for 10,000 elements.

vals = [0, 60, 250, 330, 600]
b = RecipeBuilder(
    bb[0, :],
    bb[1, :],
    nsteps=(22, 32, 16),
    data=data,
    basement=False,
)
b.add_foliation(
    "strati",
    units=[
        {"name": f"unit_{i}", "thickness": vals[i + 1] - vals[i], "id": i}
        for i in range(len(vals) - 1)
    ],
    interpolatortype="FDI",  # Finite Difference Interpolator
    nelements=1e4,  # Number of elements for discretisation
    buffer=0.3,  # Buffer fraction around the model area
    regularisation=1.0,
    cpw=1.0,
    npw=1.0,
    tol=5.4e-7,
)
model = b.build()
golden_models["ex_basic_2_surface_modelling"] = model

######################################################################
# Visualise Model Surfaces
# ~~~~~~~~~~~~~~~~~~~~~~~~
# Draw the stratigraphic surfaces of the model in 3D. Each surface is a
# mesh with ``vertices`` and ``triangles``.


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


plotter = pv.Plotter()
plotter.set_background("white")
colours = ["tab:blue", "tab:orange", "tab:green", "tab:red"]
for surface, colour in zip(model.stratigraphic_surfaces()["surfaces"], colours):
    plotter.add_mesh(to_mesh(surface), color=colour, label=surface["name"])
plotter.show()

######################################################################
# Visualise Block Diagram
# ~~~~~~~~~~~~~~~~~~~~~~~
# Draw a block diagram of the model to see the stratigraphic units in 3D.
# The block model gives the unit id of each cell. Cell data runs with x
# fastest, so the flat array has the order of a pyvista ``ImageData``.

block = model.block_model()
grid = pv.ImageData(
    dimensions=np.asarray(block["cells"]) + 1,
    spacing=block["cell_sizes"],
    origin=block["origin"],
)
grid.cell_data["unit_id"] = np.asarray(block["data"]["unit_id"])
plotter = pv.Plotter()
plotter.set_background("white")
plotter.add_mesh(grid, scalars="unit_id", cmap="tab20", show_edges=False)
plotter.show()
