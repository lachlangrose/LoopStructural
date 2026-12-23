"""
1e. Using Stratigraphic Columns
===============================
The previous example (Multiple groups) built a model from two separately
interpolated scalar fields but did not name the rock units of them. A
**stratigraphic column** maps ranges of scalar field value in each group
to named units with an integer id. This gives a single "which unit is
here" answer at any point in the model, with ``Model.unit_ids(xyz)``, and a
labelled block model.

This example is the twin of the v1 example of the same name. It reuses the
two-group model of the previous tutorial and gives units to the groups. It
uses the ``RecipeBuilder`` of ``loop_model_core``.
"""

import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder

from LoopStructural.datasets import load_claudius

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}

data, bb = load_claudius()
data = pd.DataFrame(RecipeBuilder.import_orientations(data.reset_index()))

data.loc[:, "val"] *= -1
data.loc[:, ["vx", "vy", "vz"]] *= -1

data.loc[792, "feature_name"] = "strati2"
data.loc[792, ["vx", "vy", "vz"]] = [0, 0, 1]
data.loc[792, "vector_type"] = "normal"
data.loc[792, "val"] = 0

########################################################################
# Stratigraphic columns
# ~~~~~~~~~~~~~~~~~~~~~
# In v2 the column is part of the groups. A foliation with ``units`` is a
# group. Each unit is a name or a mapping with ``thickness`` and ``id``.
# The units go from the base of the group up. A unit without a thickness
# has no upper limit, so it can only be the last unit of a group. Each unit
# has a unique integer ``id`` that labels it in the block model.
#
# The features are added in age order, oldest first. So ``strati`` comes
# before ``strati2`` (v1 adds ``strati2`` first). In v1 the units of
# ``strati`` go from the shallowest to the deepest. In v2 the unit order of
# ``strati`` follows the scalar field values: the v1 column lists
# "unit2" to "unit5" and the twin keeps this order, with "unit5" as the
# unit of the last, open range.
#
# The method ``add_unconformity(feature, value)`` replaces the
# ``add_unconformity`` of the v1 column. It marks the base of ``strati2``
# at the isovalue 1, so the thickness of "unit1" is the range from 1 to 9.
#
# The settings are copied from the v1 reference: ``nsteps`` is the v1
# default for 10,000 elements, and ``tol`` is the v1 solver tolerance.

settings = {
    "interpolatortype": "FDI",
    "nelements": 1e4,
    "regularisation": 1.0,
    "cpw": 1.0,
    "npw": 1.0,
    "tol": 5.4e-7,
}
b = RecipeBuilder(bb[0, :], bb[1, :], nsteps=(22, 32, 16), data=data, basement=False)
b.add_foliation(
    "strati",
    units=[
        {"name": "unit2", "thickness": 60, "id": 1},
        {"name": "unit3", "thickness": 190, "id": 2},
        {"name": "unit4", "thickness": 80, "id": 3},
        {"name": "unit5", "id": 4},  # no thickness: open range
    ],
    **settings,
)
b.add_foliation("strati2", units=[{"name": "unit1", "thickness": 9, "id": 0}], **settings)
b.add_unconformity("strati2", 1)
model = b.build()
golden_models["ex_basic_5_using_stratigraphic_column"] = model

########################################################
# Adding stratigraphic column to the model
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# With the units in the model, ``model.unit_ids(xyz)`` and
# ``model.block_model()`` give the unit of each point and each cell.
# Cell data runs with x fastest, so the flat array has the order of a
# pyvista ``ImageData``.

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
