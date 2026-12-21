"""
3c. Defining the fault displacement function
============================================
By default LoopStructural displaces a faulted surface following a smooth,
symmetric profile: displacement is greatest at the fault surface/centre
and decays to zero at the edges of the fault's ellipsoidal region of
influence, the same on both the hanging wall and footwall. Real faults
are not always this symmetric - for example, a **drag fault** shows extra
deformation of the faulted surface close to the fault on one side only.

This example shows how the default displacement profile looks, then defines
a custom profile and uses it to build a drag fault. It is the twin of the v1
example of the same name. It uses the ``RecipeBuilder`` of
``loop_model_core`` and the engine ``Model``.
"""

from __future__ import annotations

import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}

# A minimal dataset for a single vertical fault (two points defining its
# plane, "coord" 0 and 1) offsetting a single stratigraphic contact.

origin = [0, 0, 0]
extent = [10, 10, 10]

data = pd.DataFrame(
    [
        [5, 5, 5, 0, 0.70710678, 0.0, 0.70710678, 0, "fault"],
        [5, 5, 5, 0, -0.70710678, 0.0, 0.70710678, 1, "fault"],
        [8, 5, 5, 0, 0, 0, 1, np.nan, "strati"],
    ],
    columns=["X", "Y", "Z", "val", "vx", "vy", "vz", "coord", "feature_name"],
)
data["vector_type"] = "normal"

# The prepared dataset is used below to build the example model.


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


######################################################################
# Create model using the standard fault displacement model
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# In v2 the history has the age order: oldest first. The fault is the first
# call and "strati" is the second one. "strati" names the fault in
# ``faults``, so the fault displaces it. The settings below are the ones of
# the reference of the v1 example. The v1 argument ``interpolator_type`` is
# not used: the engine uses its own interpolator. The default ``nsteps`` is
# the v1 default for 1,000 elements.


def make_model(displacement: float, minor_axis: float, faultfunction: dict | None = None) -> Model:
    """Build the model with one fault and one foliation."""
    b = RecipeBuilder(origin, extent, data=data)
    b.add_fault(
        "fault",
        displacement,
        nelements=1000,
        buffer=0.5,
        major_axis=10,
        minor_axis=minor_axis,
        intermediate_axis=10,
        faultfunction=faultfunction,
    )
    b.add_foliation("strati", nelements=1000, faults=["fault"], tol=1e-9)
    return b.build()


model = make_model(1, 3)
golden_models["ex_fault_3_default_displacement"] = model


def draw(model: Model) -> None:
    """Draw the fault surface and the "strati" surface of a model."""
    plotter = pv.Plotter()
    plotter.set_background("white")
    for surface in model.fault_surfaces()["surfaces"]:
        plotter.add_mesh(to_mesh(surface), color="tab:blue", opacity=0.5)
    for surface in model.isosurfaces("strati", [0.0])["surfaces"]:
        plotter.add_mesh(to_mesh(surface), color="tab:orange")
    plotter.show()


draw(model)

######################################################################
# The default displacement profile
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# The displacement profile of a fault has three 1D functions, one per fault
# frame coordinate:
#
# * ``gx`` - displacement as a function of distance from the fault
#   surface (0 at the fault, decaying to 0 again at the edge of its
#   ellipsoidal region of influence). This is where the hanging
#   wall/footwall asymmetry lives - by default this profile is
#   antisymmetric, giving equal and opposite displacement on each side.
# * ``gy`` - displacement as a function of position along the fault slip
#   direction
# * ``gz`` - displacement as a function of position along the fault
#   extent (strike) direction
#
# The final displacement at a point is the product of all three profiles,
# scaled by the requested displacement magnitude. The method
# ``model.displacement`` gives the displacement of the fault at points. The
# figure shows it along a line across the fault.

line = np.column_stack([np.linspace(0, 10, 200), np.full(200, 5.0), np.full(200, 5.0)])


def plot_profile(model: Model, title: str) -> None:
    """Draw the displacement of the fault along the line across the fault."""
    plt.figure()
    plt.plot(line[:, 0], model.displacement(line, "fault"))
    plt.xlabel("x")
    plt.ylabel("displacement")
    plt.title(title)
    plt.show()


plot_profile(model, "Default displacement profile")

######################################################################
# A custom drag-fault profile
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~
# A drag fault shows extra bending of the faulted surface adjacent to the
# fault on one side only. To reproduce this we replace the default,
# symmetric ``gx`` profile with a ``composite`` of a footwall function
# that decays away from the fault (as before) and a hanging wall function
# that is constant (``ones``) - i.e. no drag on the hanging wall side,
# full drag on the footwall side.
#
# In v2 the profile is a mapping of version 3 of the recipe. The ``scale``
# is the scale of the reference.

drag_fault = {
    "type": "displacement",
    "gx": {
        "type": "composite",
        "negative": {
            "type": "cubic",
            "constraints": [
                {"type": "value", "x": 0.0, "y": -1.0},
                {"type": "gradient", "x": 0.0, "y": 0.0},
                {"type": "value", "x": -1.0, "y": 0.0},
                {"type": "gradient", "x": -1.0, "y": 0.0},
            ],
            "lim": [-1.0, 1.0],
            "max": 999999.0,
            "min": -1.0,
        },
        "positive": {"type": "ones"},
    },
    "gy": {"type": "ones"},
    "gz": {"type": "ones"},
    "scale": 0.5,
}

######################################################################
# Rebuilding the model with the custom profile
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# The custom profile is passed in as ``faultfunction`` when the fault is
# added. The rest of the workflow is unchanged - "strati" still just
# needs to know which faults affect it.

model = make_model(-1, 6, drag_fault)
golden_models["ex_fault_3_drag_displacement"] = model

plot_profile(model, "Drag fault displacement profile")
draw(model)
