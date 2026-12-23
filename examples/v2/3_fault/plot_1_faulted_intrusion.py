"""
3a. Modelling faults using structural frames
=============================================
This tutorial introduces how LoopStructural represents faults, and
compares that to the simpler step-function approach used by many implicit
modelling tools. It is the twin of the v1 example of the same name. It uses
the ``RecipeBuilder`` of ``loop_model_core`` and the engine ``Model``.
"""

import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder

from LoopStructural.datasets import load_intrusion

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}

data, bb = load_intrusion()
# The table has the v1 columns (``nx``, ``ny``, ``nz``).
# ``import_orientations`` changes the table to the columns
# ``vx vy vz vector_type`` and keeps the vector values and the row order.
data = pd.DataFrame(RecipeBuilder.import_orientations(data))


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


######################################################################
# Why not just use a step function?
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# Standard implicit modelling techniques either treat faults as domain
# boundaries or use a step function in the implicit function to capture
# the displacement of the faulted surface.
#
# Adding faults into the implicit function using step functions is limited
# because this does not capture the kinematics of the fault. It
# effectively defines the fault displacement by adding a value to the
# scalar field on the hanging wall of the fault. In the example below a
# 2-D ellipsoidal function is combined with a step function to show how
# the resulting geometry results in a shrinking shape rather than a
# displaced one - a step function on its own cannot reproduce a fault
# that both offsets *and* preserves the shape of a surface, which is what
# real faults do.

intrusion = lambda x, y: (x * 2) ** 2 + (y**2)
x = np.linspace(-10, 10, 100)
y = np.linspace(-10, 10, 100)
xx, yy = np.meshgrid(x, y)
fault = np.zeros(xx.shape)
fault[yy > 0] = 50
val = intrusion(xx, yy) + fault

plt.contourf(val)
plt.title("Step function added to an ellipsoidal field - shrinks, doesn't displace")
plt.show()


######################################################################
# Faults as structural frames
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~
# LoopStructural instead applies structural frames to the fault geometry to
# capture the geometry and kinematics of the fault. A fault frame
# consisting of the fault surface, fault slip direction and fault extent
# are built from observations. The geometry of the deformed surface is
# then interpolated by first restoring the observations by combining the
# fault frame and an expected displacement model - i.e. undoing the fault
# to interpolate the surface, then reapplying the displacement.
#
# ``add_fault(name, displacement)`` is all that is needed to add a fault.
# ``displacement`` sets the maximum offset across the fault. The builder
# keeps the box and the data table. ``build()`` solves the model.

b = RecipeBuilder(bb[0, :], bb[1, :], data=data)
b.add_fault("fault", 500)
model = b.build()
golden_models["ex_fault_1_fault_only"] = model

# Draw the fault surface, the fault slip direction and the strati data
fault_surface = model.fault_surfaces()["surfaces"][0]
mesh = to_mesh(fault_surface)
plotter = pv.Plotter()
plotter.set_background("white")
plotter.add_mesh(mesh, color="tab:blue", opacity=0.8)
# The fault normal gives the direction of the fault frame at each point.
points = mesh.points[::20]
plotter.add_arrows(points, model.gradients("fault", points), mag=500)
strati_rows = data[data["feature_name"] == "strati"]
plotter.add_points(strati_rows[["X", "Y", "Z"]].to_numpy(dtype=float), color="black")
plotter.show()

######################################################################
# Faulting a stratigraphic surface
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# In v2 the history has the age order: oldest first. A fault displaces the
# features added *before* it, so the fault is the first call and the
# foliation is the second one. The foliation names the fault in
# ``faults``, so it is restored and displaced with the fault frame built
# above. Try changing ``displacement`` below and re-running to see how the
# offset of "strati" across the fault surface changes.
#
# The settings below are the ones of the reference of the v1 example: the
# number of elements, the solver tolerance and the interpolator.

displacement = 400

b = RecipeBuilder(bb[0, :], bb[1, :], data=data)
b.add_fault(
    "fault",
    displacement,
    nelements=2000,
    tol=1e-10,
    solver_kwargs={"rtol": 1e-12},
)
b.add_foliation(
    "strati",
    faults=["fault"],
    nelements=1e4,
    tol=1e-10,
    solver_kwargs={"rtol": 1e-12},
)
model = b.build()
golden_models["ex_fault_1_faulted_intrusion"] = model

plotter = pv.Plotter()
plotter.set_background("white")
for surface in model.isosurfaces("strati", [0.0])["surfaces"]:
    plotter.add_mesh(to_mesh(surface), color="tab:orange", opacity=0.8)
for surface in model.fault_surfaces()["surfaces"]:
    plotter.add_mesh(to_mesh(surface), color="tab:blue", opacity=0.5)
plotter.add_points(strati_rows[["X", "Y", "Z"]].to_numpy(dtype=float), color="black")
plotter.show()
