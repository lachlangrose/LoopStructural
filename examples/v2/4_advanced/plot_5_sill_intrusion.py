"""
5. Modelling a sill intrusion
=============================
This example builds a layered host and a tabular sill that cuts the layers.
It uses the ``RecipeBuilder`` of ``loop_model_core`` and the engine ``Model``.
It has no v1 twin. The data are the tabular intrusion data set of
``LoopStructural.datasets``: observations of the host layers and of the roof
and the floor of the sill.
"""

import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder

from LoopStructural.datasets import load_tabular_intrusion

# For the tests (spec 032 FR-016): the model that the example builds.
golden_models: dict[str, Model] = {}

data, bb = load_tabular_intrusion()
data = data.copy()

######################################################################
# The data
# ~~~~~~~~
# The data set has three kinds of rows:
#
# - ``stratigraphy``: the value and the gradient of the host layers.
# - ``tabular_intrusion``: the observations of the sill. The column
#   ``intrusion_contact_type`` is ``roof`` or ``floor``.
# - ``tabular_intrusion_frame``: the rows that the v1 intrusion frame needs.
#   The engine makes its own frame from the host gradient and the
#   ``direction`` of the sill, so the example does not use these rows.
#
# The roof and the floor rows are on the contact of the sill with the host.
# In v2 they are ``contact`` rows of the sill unit (value 0).

host_rows = data[data["feature_name"] == "stratigraphy"].drop(
    columns=["intrusion_contact_type", "intrusion_anisotropy", "intrusion_side"]
)
# ``import_orientations`` changes ``gx gy gz`` to the columns ``vx vy vz vector_type``.
host_rows = pd.DataFrame(RecipeBuilder.import_orientations(host_rows))
sill_rows = data[data["feature_name"] == "tabular_intrusion"].copy()
sill_rows["kind"] = "contact"
sill_rows["val"] = 0.0
print(sill_rows[["X", "Y", "Z", "intrusion_contact_type", "kind"]])
# The engine does not use the v1 columns, so keep only the columns that it reads.
contact_rows = sill_rows[["X", "Y", "Z", "val", "kind"]]

######################################################################
# The shape of the sill
# ~~~~~~~~~~~~~~~~~~~~~
# The shape is a tabular body. The engine needs the plan size and the
# thickness. The example takes them from the extent of the contact rows:
#
# - the centre is the middle of the extent in X, Y and Z,
# - the plan of the sill is an ellipse. The length and the width are the
#   full sizes of the plan. They are the extent of the contact rows in X and
#   Y, times ``sqrt(2)`` (so the corners of the extent are on the ellipse)
#   and a margin of 10 %. Then each contact row is inside the plan,
# - the thickness is the distance from the mean floor Z to the mean roof Z.
#
# The long axis of the sill is X, so ``direction`` is the X axis.

xyz = sill_rows[["X", "Y", "Z"]].to_numpy(dtype=float)
low, high = xyz.min(axis=0), xyz.max(axis=0)
centre = [float(v) for v in (low + high) / 2]
margin = 1.1 * np.sqrt(2.0)
length, width = (high[:2] - low[:2]) * margin
roof = sill_rows[sill_rows["intrusion_contact_type"] == "roof"]["Z"].mean()
floor = sill_rows[sill_rows["intrusion_contact_type"] == "floor"]["Z"].mean()
thickness = roof - floor
centre[2] = float((roof + floor) / 2)
shape = {
    "type": "tabular",
    "centre": centre,
    "length": float(length),
    "width": float(width),
    "thickness": float(thickness),
}
print(shape)

######################################################################
# Building the model
# ~~~~~~~~~~~~~~~~~~
# The host is a foliation group with units. The layer value is 0 on the
# plane Z = 2 and it grows by 1 for each 1 of Z. The group starts at
# ``base_value`` -2, so the unit ``strat_lower`` has the values -2 to 0
# (Z 0 to 2) and the unit ``strat_upper`` is above it (Z above 2). The sill
# has Z about 1.1 to 2.2, so it crosses the boundary of these two units.
# The sill is the younger feature: ``add_intrusion`` takes the host, the
# direction, the shape and the contact rows. The grid has 40 cells in each
# direction, so the sill is more than two cells thick.

b = RecipeBuilder(bb[0, :], bb[1, :], nsteps=(40, 40, 40))
b.add_foliation(
    "stratigraphy",
    units=[
        {"name": "strat_lower", "thickness": 2.0, "id": 1},
        {"name": "strat_upper", "id": 2},
    ],
    base_value=-2.0,
    nelements=1000,
    data=host_rows,
)
b.add_intrusion(
    "tabular_intrusion",
    "stratigraphy",
    [1.0, 0.0, 0.0],
    shape,
    id=3,
    data=contact_rows,
)
model = b.build()
golden_models["ex_advanced_5_sill_intrusion"] = model

######################################################################
# The sill value
# ~~~~~~~~~~~~~~
# The value of the intrusion feature is negative inside the sill. The unit
# id at a point gives the unit of the sill (3) or of the host.

centre_point = np.array([centre])
print("sill value at the centre:", model.evaluate("tabular_intrusion_feature", centre_point))
print("unit id at the centre:", model.unit_ids(centre_point))

######################################################################
# The sill surface and the block model
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# Draw the surface of the sill in red, the surfaces of the host in grey, and
# the contact rows of the sill as points. Then draw the block
# model: the unit id of each cell. Cell data runs with x fastest, so the
# flat array has the order of a pyvista ``ImageData``.


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


plotter = pv.Plotter()
plotter.set_background("white")
for surface in model.stratigraphic_surfaces()["surfaces"]:
    if len(surface["triangles"]):
        is_sill = surface["name"] == "tabular_intrusion"
        plotter.add_mesh(to_mesh(surface), color="tab:red" if is_sill else "lightgrey", opacity=0.6)
plotter.add_points(xyz, color="black", point_size=8)
plotter.show()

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
