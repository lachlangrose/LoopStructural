"""
1g. Fault parameters
============================
This example reuses the model from the previous tutorial (Unconformities
and faults). It uses the recipe builder of ``loop_model_core``. It shows
how the geometric parameters of the fault change the extent and the shape
of its influence on the faulted surfaces:

* ``displacement`` - the amount of offset across the fault
* ``major_axis``, ``intermediate_axis``, ``minor_axis`` - the size of the
  ellipsoid that controls how far the effect of the fault extends away from
  the fault surface and the fault center in each direction. The
  ``minor_axis`` controls how far the influence extends away from the
  fault surface itself. This determines how local the deformation of the
  faulted surface is.

The model-building code is in a function. The function is called more than
once with different fault parameters to compare the results.
"""

# %%
# Data
# ~~~~
# This is the same table as in the previous tutorial.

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
# The model function
# ~~~~~~~~~~~~~~~~~~
# The calls of the builder are in age order, oldest first (see the previous
# tutorial for the reason of each step):
#
# * "strati4" is a plain foliation. The fault displaces it.
# * "nconf" is a group with one unit, because an unconformity needs a
#   group. The onlap unconformity at the value 0 makes it the surface that
#   the younger groups lie on. The unit ids are not the v1 ids.
# * "strati3" is a plain foliation.
# * "strati" is a group. "fault" is younger than "strati".
# * "strati2" is the youngest group. Its erosional unconformity cuts the
#   fault and all older features.
#
# The settings of the foliations are the v1 settings: the FDI interpolator,
# 10,000 elements and no buffer. The function can set a tight solver
# tolerance (``tight``). The reference of the last case of this example
# was made with this tolerance for all features.


def build_model(
    displacement=50,
    minor_axis=300,
    major_axis=500,
    intermediate_axis=300,
    fault_center=None,
    tight=False,
):
    """Build the model with the given fault parameters."""
    if fault_center is None:
        fault_center = [700, 500, 0]
    foliation = {"interpolatortype": "FDI", "nelements": 10000}
    if tight:
        foliation.update(tol=1e-10, solver_kwargs={"rtol": 1e-12})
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
        displacement,
        fault_center=fault_center,
        major_axis=major_axis,
        intermediate_axis=intermediate_axis,
        minor_axis=minor_axis,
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
    return b.build()


def plot_model(model, title):
    """Plot the fields of the model on a vertical cross-section."""
    xx, zz = np.meshgrid(np.linspace(0, 1000, 100), np.linspace(0, 200, 100))
    yy = np.zeros_like(xx) + 500
    points = np.array([xx.flatten(), yy.flatten(), zz.flatten()]).T
    val = model.evaluate("strati", points)
    val2 = model.evaluate("strati2", points)
    val3 = model.evaluate("strati3", points)
    val4 = model.evaluate("strati4", points)
    fval = model.evaluate("fault", points)
    _fig, ax = plt.subplots()
    extent = (0, 1000, 0, 200)
    ax.contourf(val.reshape((100, 100)), extent=extent, cmap="viridis")
    ax.contourf(val2.reshape((100, 100)), extent=extent, cmap="Reds")
    ax.contourf(val3.reshape((100, 100)), extent=extent, cmap="Blues")
    ax.contourf(val4.reshape((100, 100)), extent=extent, cmap="Greens")
    ax.contour(fval.reshape((100, 100)), [0], extent=extent, colors="k")
    ax.set_xlabel("X")
    ax.set_ylabel("Z")
    ax.set_title(title)
    plt.show()


# %%
# Baseline: displacement of 50
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
model = build_model(50)
golden_models["ex_basic_7_fault_parameters_a"] = model
plot_model(
    model,
    "displacement=50, minor_axis=300, major_axis=500, intermediate_axis=300",
)

# %%
# Doubling the displacement to 100
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# The offset between the two sides of the fault is larger. The shape and
# the extent of the deformed zone around the fault do not change.
model = build_model(100)
golden_models["ex_basic_7_fault_parameters_b"] = model
plot_model(
    model,
    "displacement=100, minor_axis=300, major_axis=500, intermediate_axis=300",
)

# %%
# Shrinking the minor axis to 100
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# A smaller minor axis keeps the influence of the fault in a narrower zone
# around the fault surface. The offset looks sharper and more local.
model = build_model(displacement=50, minor_axis=100)
golden_models["ex_basic_7_fault_parameters_c"] = model
plot_model(
    model,
    "displacement=50, minor_axis=100, major_axis=500, intermediate_axis=300",
)

# %%
# Growing the minor axis to 500
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# A larger minor axis spreads the influence of the fault over a wider zone.
# The offset looks smoother and more gradual. This case uses the tight
# solver tolerance of its reference.
model = build_model(displacement=50, minor_axis=500, tight=True)
golden_models["ex_basic_7_fault_parameters_d"] = model
plot_model(
    model,
    "displacement=50, minor_axis=500, major_axis=500, intermediate_axis=300",
)
