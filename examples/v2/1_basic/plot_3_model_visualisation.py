"""

1c. Visualising models
===============================
The following tutorial will demonstrate how to draw a model of the v2 engine
with ``pyvista``. It is the twin of the v1 example of the same name. The v1
example uses ``Loop3DView``. The v2 example makes pyvista meshes from the
surfaces and the block model of the engine ``Model``.

"""

#########################################################################
# Imports
# ~~~~~~~
# Import the builder from ``loop_model_core`` and the demo data from
# LoopStructural. Use ``pyvista`` for the 3D figures.

import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import RecipeBuilder

from LoopStructural.datasets import load_claudius  # demo data

#####################
# Build the model
# ~~~~~~~~~~~~~~~~~
# The units of the stratigraphic column are part of the foliation in v2.
# The v1 example clears the default column. The v2 builder has no basement
# (``basement=False``). The "nsteps" keyword is the v1 default for 10,000
# elements.
data, bb = load_claudius()
data = pd.DataFrame(RecipeBuilder.import_orientations(data))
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
    nelements=1e4,
)
model = b.build()

######################################################################
# Visualising results
# ~~~~~~~~~~~~~~~~~~~
#
# The engine ``Model`` gives surfaces and the block model as dictionaries
# of arrays. A small helper makes a pyvista mesh from one surface.
#
# The implicit function can be drawn by its isosurfaces:
# ``model.isosurfaces(feature, values)``. The scalar field can be drawn on a
# block: ``model.block_model(features=[feature])``. The input data can be drawn
# from the table with ``add_points`` and ``add_arrows``.


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


def to_grid(block: dict) -> pv.ImageData:
    """Make a pyvista grid from the block model of the engine."""
    grid = pv.ImageData(
        dimensions=np.asarray(block["cells"]) + 1,
        spacing=block["cell_sizes"],
        origin=block["origin"],
    )
    for name, values in block["data"].items():
        # some arrays are tables of the units, not cell data
        if len(values) == grid.n_cells:
            grid.cell_data[name] = np.asarray(values)
    return grid


# Draw the isosurfaces of the scalar field at the unit boundaries
plotter = pv.Plotter()
plotter.set_background("white")
for surface in model.isosurfaces("strati", vals)["surfaces"]:
    plotter.add_mesh(to_mesh(surface), color="tab:blue", opacity=0.8)
plotter.show()

# Draw the scalar field on the block
grid = to_grid(model.block_model(features=["strati"]))
plotter = pv.Plotter()
plotter.set_background("white")
plotter.add_mesh(grid, scalars="strati", cmap="prism")
plotter.show()

# Draw the block model of the units
grid = to_grid(model.block_model())
plotter = pv.Plotter()
plotter.set_background("white")
plotter.add_mesh(grid, scalars="unit_id", cmap="tab20")
plotter.show()

# Draw the data: the values and the gradient vectors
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
