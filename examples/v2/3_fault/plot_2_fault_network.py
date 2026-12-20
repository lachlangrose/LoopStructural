"""
3b. Modelling a fault network in LoopStructural
===============================================
Real fault networks are rarely made up of isolated faults - they interact
with each other, and the way two faults meet (splaying off one another,
or abutting against each other) affects how displacement is distributed
between them. This tutorial builds a network of two interacting faults
from fault traces digitised from a geological map. It is the twin of the
v1 example of the same name. It uses :code:`ProcessInputData` to turn the
traces into a table, and the ``RecipeBuilder`` of ``loop_model_core`` to
make the model.
"""

import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder

from LoopStructural.datasets import load_fault_trace
from LoopStructural.modelling import ProcessInputData
from LoopStructural.utils import rng

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}

##############################
# Read shapefile
# ~~~~~~~~~~~~~~
# Read the shapefile and create a point for each node of the line. The data
# is the same as in the v1 example.
fault_trace = load_fault_trace()
faults = []
for i in range(len(fault_trace)):
    for x, y in zip(fault_trace.loc[i, :].geometry.xy[0], fault_trace.loc[i, :].geometry.xy[1]):
        faults.append(
            [fault_trace.loc[i, "fault_name"], x, y, rng.random() * 0.4]
        )  # better results if points aren't from a single plane
df = pd.DataFrame(faults, columns=["fault_name", "X", "Y", "Z"])

fig, ax = plt.subplots()
ax.scatter(df["X"], df["Y"])
ax.axis("square")
plt.show()

# rescale coordinates so the model is a sensible size for the default
# interpolation settings
scale = np.min([df["X"].max() - df["X"].min(), df["Y"].max() - df["Y"].min()])
df["X"] /= scale
df["Y"] /= scale


##############################
# Orientation data
# ~~~~~~~~~~~~~~~~
# The map only gives the trace (location) of each fault, not its dip - we
# generate a vertical dip vector at the centre of each fault trace, using
# the along-trace tangent (rotated 90 degrees) as the strike direction.

ori = []
for f in df["fault_name"].unique():
    centre = df.loc[df["fault_name"] == f, ["X", "Y", "Z"]].mean().to_numpy().tolist()
    tangent = (
        df.loc[df["fault_name"] == f, ["X", "Y", "Z"]].to_numpy()[0, :]
        - df.loc[df["fault_name"] == f, ["X", "Y", "Z"]].to_numpy()[-1, :]
    )
    norm = tangent / np.linalg.norm(tangent)
    norm = norm.dot(np.array([[0, -1, 0], [1, 0, 0], [0, 0, 0]]))
    ori.append([f, *centre, *norm])
ori = pd.DataFrame(ori, columns=["fault_name", "X", "Y", "Z", "gx", "gy", "gz"])

##############################
# Model extent
# ~~~~~~~~~~~~
# Calculate the bounding box for the model using the extent of the fault
# traces, buffered by 20% of the extent in each direction (also used for
# the vertical extent, since the traces carry no depth information).

z = np.max([df["X"].max(), df["Y"].max()]) - np.min([df["X"].min(), df["Y"].min()])
z *= 0.2
origin = [df["X"].min() - z, df["Y"].min() - z, -z]
maximum = [df["X"].max() + z, df["Y"].max() + z, z]


##############################
# Modelling abutting faults
# ~~~~~~~~~~~~~~~~~~~~~~~~~
# In v1, ``fault_edges`` and ``fault_edge_properties`` tell LoopStructural
# that "fault_2" interacts with "fault_1" at an angle of :math:`40^\circ`.
# In v2, the builder has no angle rule. The recipe says the relation
# directly: ``add_abutting_fault(fault, abutting_fault, positive=...)``
# makes ``fault`` stop at one side of ``abutting_fault``.
#
# The builder adds the faults in age order, oldest first. Here "fault_1" is
# the oldest fault. It stops at the negative side of "fault_2". The engine
# settings of each fault are the defaults, except the settings that the
# reference recipe of this example gives.

processor = ProcessInputData(
    fault_orientations=ori,
    fault_locations=df,
    origin=origin,
    maximum=maximum,
)
# ``processor.data`` has the v1 columns (``gx``, ``gy``, ``gz``).
# ``import_orientations`` changes the table to the columns
# ``vx vy vz vector_type`` and keeps the vector values and the row order.
table = pd.DataFrame(RecipeBuilder.import_orientations(processor.data))
displacement = processor.fault_properties["displacement"]

b = RecipeBuilder(origin, maximum, nsteps=[21, 39, 13], data=table)
for name in ["fault_1", "fault_2"]:
    b.add_fault(
        name,
        float(displacement[name]),
        interpolatortype="FDI",
        fault_buffer=0.2,
        fault_dip=90.0,
        fault_dip_anisotropy=0.0,
        fault_trace_anisotropy=0.0,
        force_mesh_geometry=False,
        points=False,
        steps=10,
    )
b.add_abutting_fault("fault_1", "fault_2", positive=False)

# ``build`` solves the model, so no ``update`` call is needed.
model = b.build()
golden_models["ex_fault_2_fault_network"] = model

##############################
# Draw the faults
# ~~~~~~~~~~~~~~~
# Draw the surface of each fault at the value 0 of its scalar field, and
# the fault data points.


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


plotter = pv.Plotter()
for surface in model.fault_surfaces()["surfaces"]:
    plotter.add_mesh(to_mesh(surface), opacity=0.7, label=surface["name"])
for name in ["fault_1", "fault_2"]:
    rows = table[(table["feature_name"] == name) & table["X"].notna()]
    plotter.add_points(rows[["X", "Y", "Z"]].to_numpy(dtype=float), point_size=6)
plotter.show()
