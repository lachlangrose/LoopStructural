"""
1d. Multiple groups
===================
The previous examples in this section built a model with a single
conformable series. Most geological models need more than one series, for
example where an unconformity separates two packages of rocks that were
deposited or intruded at different times and are not conformable with each
other. Each package needs its own implicit function ("group"), and the
relationship between groups (unconformable, intrusive, etc.) must be
defined explicitly.

This example is the twin of the v1 example of the same name. It reuses the
Claudius dataset and splits it into two groups separated by an unconformity.
It uses the ``RecipeBuilder`` of ``loop_model_core``.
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

# Flip the sign of the scalar field and the normals so that the "strati2"
# group (added below) increases in the opposite direction to "strati".
data.loc[:, "val"] *= -1
data.loc[:, ["vx", "vy", "vz"]] *= -1

# Move a single data point to a second feature, "strati2", so that there
# are observations that constrain it independently of "strati".
data.loc[792, "feature_name"] = "strati2"
data.loc[792, ["vx", "vy", "vz"]] = [0, 0, 1]
data.loc[792, "vector_type"] = "normal"
data.loc[792, "val"] = 0

######################################################################
# Adding an unconformity
# ~~~~~~~~~~~~~~~~~~~~~~
# In v2 the features are added in age order, oldest first. So ``strati``
# is added before ``strati2`` (v1 adds ``strati2`` first).
#
# A group is a foliation that has ``units``. The v1 example has no
# stratigraphic column, so each group here has one unit. The unit names
# are new: they only give the group a unit, they do not come from v1.
# The unit of ``strati`` gets the id 0, the id of the only unit of the v1
# column ("Basement"). This is a setting copied for the v1 reference.
#
# The method ``add_unconformity(feature, value)`` marks the base of
# ``strati2`` at the isovalue 1. Everything below this value belongs to the
# older ``strati`` package. Two adjacent groups need such a contact.
#
# The settings are copied from the v1 reference: ``nsteps`` is the v1
# default for 10,000 elements, and ``tol`` is the v1 solver tolerance.

b = RecipeBuilder(bb[0, :], bb[1, :], nsteps=(22, 32, 16), data=data, basement=False)
b.add_foliation(
    "strati",
    units=[{"name": "strati_unit", "id": 0}],
    interpolatortype="FDI",
    nelements=1e4,
    regularisation=1.0,
    cpw=1.0,
    npw=1.0,
    tol=5.4e-7,
)
b.add_foliation(
    "strati2",
    units=["strati2_unit"],
    interpolatortype="FDI",
    nelements=1e4,
    regularisation=1.0,
    cpw=1.0,
    npw=1.0,
    tol=5.4e-7,
)
b.add_unconformity("strati2", 1)
model = b.build()
golden_models["ex_basic_4_multiple_groups"] = model

######################################################################
# Visualising both groups
# ~~~~~~~~~~~~~~~~~~~~~~~
# Each group is a separate scalar field, so the isosurfaces of each group
# are added to the plotter independently.


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


plotter = pv.Plotter()
plotter.set_background("white")
colours = {"strati2": "tab:red", "strati": "tab:blue"}
for feature, values in (("strati2", [2, 1.5, 1]), ("strati", [0, -60, -250, -330])):
    for surface in model.isosurfaces(feature, values)["surfaces"]:
        plotter.add_mesh(to_mesh(surface), color=colours[feature])
plotter.show()
