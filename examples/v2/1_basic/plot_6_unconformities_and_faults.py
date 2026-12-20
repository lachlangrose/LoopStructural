"""
1f. Unconformities and faults
==============================
This tutorial builds a model that combines both types of unconformity
with a fault. It uses the recipe builder of ``loop_model_core``. It
evaluates the scalar fields of the model for a 2D cross-section that is
plotted with matplotlib.

* :code:`add_unconformity` adds an **erosional** unconformity at the base
  of a group. The group erodes the groups that are older than it.
* :code:`add_onlap_unconformity` adds an **onlap** unconformity at the top
  of a group. The groups that are younger than it lie on its surface.

The builder is different from the v1 API in three ways:

* The calls are in age order. The oldest feature comes first. A fault
  displaces the features that are added *before* it.
* An unconformity belongs to a group. A group is a foliation that is
  added with ``units``.
* Two groups that are next to each other need an unconformity between them.
"""

# %%
# Data
# ~~~~
# A single data point (with a normal vector) defines each foliation. One
# more point is on the fault surface. It has the slip direction
# (vx, vy, vz) and no value (val=nan). This is the same table as in the v1
# example.

import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
from loop_model_core import Model, RecipeBuilder

data = pd.DataFrame(
    [
        [100, 100, 150, 0.17, 0, 0.98, 0, "strati"],
        [100, 100, 170, 0, 0, 0.86, 0, "strati3"],
        [100, 100, 100, 0, 0, 1, 0, "strati2"],
        [100, 100, 50, 0, 0, 1, 0, "nconf"],
        [100, 100, 50, 0, 0, 1, 0, "strati4"],
        [700, 100, 190, 1, 0, 0, np.nan, "fault"],
    ],
    columns=["X", "Y", "Z", "vx", "vy", "vz", "val", "feature_name"],
)
data["vector_type"] = "normal"

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}

# %%
# Build the model
# ~~~~~~~~~~~~~~~
# The box has 37 by 37 by 8 steps. This is the grid of the v1 example
# (10,000 elements). The settings of each foliation are the v1 settings:
# the FDI interpolator, 10,000 elements and no buffer.
#
# The order of the calls, oldest first:
#
# * "strati4" is the oldest foliation. It has no units, so it is a plain
#   foliation. The fault displaces it.
# * "nconf" is a group with one unit. The v1 example has no unit for
#   "nconf", but an unconformity needs a group. The base value of the
#   group is -100, so that the unit covers the whole box. The onlap
#   unconformity at the value 0 makes "nconf" the surface that the younger
#   groups lie on. The unit ids of this model are not the v1 ids.
# * "strati3" is a plain foliation. It is added after "strati4" and
#   "nconf", so it is younger than both of them.
# * "strati" is a group. The onlap unconformity of "nconf" is its contact
#   with the older group.
# * "fault" is younger than "strati" and older than "strati2", so it
#   displaces "strati" and the features that are older than "strati".
# * "strati2" is the youngest group. Its erosional unconformity at the
#   value 0 cuts the fault and all older features.
#
# The fault gets the v1 settings: the center, the three axes and 10 steps.
# The other fault settings are the engine defaults.

foliation = {"interpolatortype": "FDI", "nelements": 10000}

b = RecipeBuilder(
    [0, 0, 0],
    [1000, 1000, 200],
    nsteps=[37, 37, 8],
    data=data,
)
b.add_foliation("strati4", **foliation)
nconf = b.add_foliation(
    "nconf",
    units=[{"name": "series4", "id": 5}],
    base_value=-100.0,
    buffer=0.0,
    **foliation,
)
b.add_foliation("strati3", buffer=0.0, **foliation)
b.add_onlap_unconformity(nconf, 0)
b.add_foliation(
    "strati",
    units=[
        {"name": "series2_blue", "id": 3, "colour": "blue"},
        {"name": "series3_blue", "id": 4, "colour": "blue"},
    ],
    buffer=0.0,
    **foliation,
)
b.add_fault(
    "fault",
    50,
    fault_center=[700, 500, 0],
    major_axis=500,
    intermediate_axis=300,
    minor_axis=300,
    steps=10,
    **foliation,
)
strati2 = b.add_foliation(
    "strati2",
    units=[
        {"name": "series1", "thickness": 2.0, "id": 0, "colour": "red"},
        {"name": "series2", "thickness": 3.0, "id": 1, "colour": "red"},
        {"name": "series3", "thickness": 5.0, "id": 2, "colour": "red"},
    ],
    buffer=0.0,
    **foliation,
)
b.add_unconformity(strati2, 0)
model = b.build()
golden_models["ex_basic_6_unconformities_and_faults"] = model

# %%
# Evaluating features directly on a cross-section
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# Each feature is evaluated at a regular grid of points on a vertical (X-Z)
# slice through the model. The fields are plotted as a stack of filled
# contours. A field is NaN where its group does not exist, so each contour
# shows only the part of the model where its feature exists.

xx, zz = np.meshgrid(np.linspace(0, 1000, 100), np.linspace(0, 200, 100))
yy = np.zeros_like(xx) + 500
points = np.array([xx.flatten(), yy.flatten(), zz.flatten()]).T
val = model.evaluate("strati", points)
val2 = model.evaluate("strati2", points)
val3 = model.evaluate("strati3", points)
val4 = model.evaluate("strati4", points)
fval = model.evaluate("fault", points)

fig, ax = plt.subplots(figsize=(10, 3))
extent = (0, 1000, 0, 200)
ax.contourf(val.reshape((100, 100)), extent=extent, cmap="viridis")
ax.contourf(val2.reshape((100, 100)), extent=extent, cmap="Reds")
ax.contourf(val3.reshape((100, 100)), extent=extent, cmap="Blues")
ax.contourf(val4.reshape((100, 100)), extent=extent, cmap="Greens")
# The fault surface is the 0 isovalue of the fault scalar field.
ax.contour(fval.reshape((100, 100)), [0], extent=extent, colors="k")
ax.set_xlabel("X")
ax.set_ylabel("Z")
plt.show()
