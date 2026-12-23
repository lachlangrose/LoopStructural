"""
3e. Listric fault
=================
The dip of a **listric fault** decreases with depth. The hanging wall slides
along the curved surface, so the layers above the fault turn towards it (a
rollover).

To move a point along a curved fault, the engine follows the slip direction
through the mesh of the fault frame. It makes one step for each mesh element
that the path crosses, and ``steps`` is not used. The engine selects the method
from the interpolator of the fault:

* ``"FDI"``: one step for each cell of the grid
* ``"PLI"``: one step for each tetrahedron of the mesh

This example builds the same fault with the two methods and compares the throw
with the exact solution. It has no v1 twin.
"""

from __future__ import annotations

import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder

######################################################################
# The fault data
# ~~~~~~~~~~~~~~
# The fault is an arc of a circle. ``angle`` is 90 degrees minus the dip, so the
# dip changes from 70 degrees at the top to 15 degrees at the base.

origin = [0, 0, 0]
extent = [10, 8, 10]  # The fault data end at x = 10.2.
radius = 12.0
top = np.radians(20)
centre_x = 2 + radius * np.cos(top)
centre_z = 10 + radius * np.sin(top)


def on_arc(angle, r=radius):
    """Return x and z of the arc with the radius r."""
    return centre_x - r * np.cos(angle), centre_z - r * np.sin(angle)


grid = np.meshgrid(np.radians(np.linspace(20, 75, 15)), np.linspace(0.5, 7.5, 6))
angle, y = (a.ravel() for a in grid)
x, z = on_arc(angle)
zero = np.zeros_like(angle)
points = {"X": x, "Y": y, "Z": z, "feature_name": "fault"}

# Coordinate 0 is the distance from the fault. The normals point to the hanging wall.
surface = pd.DataFrame({**points, "val": 0.0, "coord": 0})
normals = pd.DataFrame(
    {**points, "vx": np.cos(angle), "vy": zero, "vz": np.sin(angle), "coord": 0}
).assign(vector_type="normal")

######################################################################
# Coordinate 1 is the position along the slip direction. By default, the engine
# sets this direction only at the fault centre. That is not sufficient for a
# curved fault: the slip path then leaves the fault surface. Thus, add the slip
# direction at each fault point. The length of these vectors must be
# 1 / ``intermediate_axis``.

axis = 40.0  # Much larger than the model, so the fault has no tips here.
slip = pd.DataFrame(
    {
        **points,
        "vx": -np.sin(angle) / axis,
        "vy": zero,
        "vz": np.cos(angle) / axis,
        "coord": 1,
    }
).assign(vector_type="normal")

# Flat layers. The data are in the footwall, which does not move.
layers = pd.DataFrame(
    [[0.5, 1, 2], [0.5, 7, 5], [0.5, 4, 8], [1, 2, 9], [1, 6, 3]], columns=["X", "Y", "Z"]
).assign(vx=0.0, vy=0.0, vz=1.0, feature_name="strati", vector_type="normal")
layers["val"] = layers["Z"]

data = pd.concat([surface, normals, slip, layers], ignore_index=True)

######################################################################
# Build the models
# ~~~~~~~~~~~~~~~~
# The profile moves the full hanging wall by the same distance. The footwall does
# not move.
#
# A ``regularisation`` below the default of 1 lets the fault frame follow the curve
# better.

displacement = 2.0
hanging_wall_only = {
    "type": "displacement",
    "gx": {"type": "composite", "negative": {"type": "zeros"}, "positive": {"type": "ones"}},
    "gy": {"type": "ones"},
    "gz": {"type": "ones"},
    "scale": 1.0,
}


def build_model(interpolatortype: str) -> Model:
    """Build the listric fault and the faulted layers."""
    middle = np.radians(45)
    x0, z0 = on_arc(middle)
    b = RecipeBuilder(origin, extent, data=data)
    b.add_fault(
        "fault",
        displacement,
        interpolatortype=interpolatortype,
        nelements=3000,
        regularisation=0.1,
        fault_center=[x0, 4, z0],
        fault_normal_vector=[np.cos(middle), 0, np.sin(middle)],
        fault_slip_vector=[-np.sin(middle), 0, np.cos(middle)],
        major_axis=axis,
        intermediate_axis=axis,
        minor_axis=axis,
        fault_buffer=0.3,
        faultfunction=hanging_wall_only,
    )
    b.add_foliation("strati", nelements=5000, faults=["fault"], tol=1e-9)
    return b.build()


models = {name: build_model(name) for name in ("FDI", "PLI")}

######################################################################
# Compare the throw with the exact solution
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# The value of "strati" is the height before the fault moved. In the exact
# solution, a point moves along a circle around the centre of the arc.

check_angle = np.radians(np.linspace(38, 70, 60))
r = radius - 1.0  # 1 unit above the fault
px, pz = on_arc(check_angle, r)
line = np.column_stack([px, np.full_like(px, 4.0), pz])
exact = on_arc(check_angle - displacement / r, r)[1] - pz

plt.figure()
plt.plot(px, exact, "k--", label="exact")
for name, model in models.items():
    throw = model.evaluate("strati", line) - pz
    print(f"{name}: maximum throw error {np.abs(throw - exact).max():.2f}")
    plt.plot(px, throw, label=name)
plt.xlabel("x")
plt.ylabel("throw")
plt.title("Throw 1 unit above the listric fault")
plt.legend()
plt.show()

######################################################################
# Cross-sections
# ~~~~~~~~~~~~~~

xx, zz = np.meshgrid(np.linspace(0, 10, 200), np.linspace(0, 10, 200))
section = np.column_stack([xx.ravel(), np.full(xx.size, 4.0), zz.ravel()])
fig, axes = plt.subplots(2, 1, figsize=(7, 12), sharex=True)
for ax, (name, model) in zip(axes, models.items()):
    ax.contourf(xx, zz, model.evaluate("strati", section).reshape(xx.shape), np.arange(-2, 15))
    ax.contour(xx, zz, model.evaluate("fault", section).reshape(xx.shape), [0], colors="r")
    ax.set_aspect("equal")
    ax.set_ylabel("z")
    ax.set_title(f"{name} fault frame")
axes[-1].set_xlabel("x")
plt.show()

######################################################################
# 3D view
# ~~~~~~~


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


plotter = pv.Plotter()
plotter.set_background("white")
for surface in models["FDI"].fault_surfaces()["surfaces"]:
    plotter.add_mesh(to_mesh(surface), color="tab:red", opacity=0.5)
for surface in models["FDI"].isosurfaces("strati", [3.0, 5.0, 7.0])["surfaces"]:
    plotter.add_mesh(to_mesh(surface), color="tab:orange")
plotter.show()
