"""
4a. Building a model using ProcessInputData
=============================================
This example is the v2 twin of the v1 example of the same name. It builds
the same models with the ``RecipeBuilder`` of ``loop_model_core`` and the
Rust engine.

There is a disconnect between the input data required by 3D modelling
software and a geological map. In LoopStructural the geological model is
a collection of implicit functions that can be mapped to the
distribution of stratigraphic units and the location of fault surfaces.
Building each implicit function from raw map observations requires
grouping conformable geological units together as a single implicit
function, mapping the different stratigraphic horizons to a value of
that implicit function, and determining the relationship with geological
structures such as faults.

The **ProcessInputData** class automates this conversion from
geologically meaningful datasets to LoopStructural input. It uses:

* stratigraphic contacts, orientations, thickness and order - to build a
  model of the stratigraphic horizons, and
* fault locations, orientations, properties and edges - to incorporate
  faults into the geological model.

In this twin, ``ProcessInputData`` gives the model table and the
stratigraphic column. The ``RecipeBuilder`` takes them and builds the model.
"""

##############################
# Imports
# ~~~~~~~

import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder

from LoopStructural.datasets import load_geological_map_data
from LoopStructural.modelling import ProcessInputData

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}

##############################
# Read stratigraphy from csv
# ~~~~~~~~~~~~~~~~~~~~~~~~~~

(
    contacts,
    stratigraphic_orientations,
    stratigraphic_thickness,
    stratigraphic_order,
    bbox,
    fault_locations,
    fault_orientations,
    fault_properties,
    fault_edges,
) = load_geological_map_data()

thicknesses = dict(
    zip(
        list(stratigraphic_thickness["name"]),
        list(stratigraphic_thickness["thickness"]),
    )
)

##############################
#  Stratigraphic Contacts
# ***********************


# Contacts are loaded and plotted below to inspect the input dataset.

fig, ax = plt.subplots(1)
ax.scatter(contacts["X"], contacts["Y"], c=contacts["name"].astype("category").cat.codes)
ax.set_title("Contact data")
plt.show()

##############################
# Stratigraphic orientations
# ~~~~~~~~~~~~~~~~~~~~~~~~~~
# The map processor (v1 input) needs X, Y, Z and either azimuth and dip, dipdirection and dip, strike
# and dip (RH thumb rule) or the normal vector. The import below converts its output to vx, vy, vz.

# Stratigraphic orientations are inspected here before being passed into the processor.

##############################
# Stratigraphic thickness
# ~~~~~~~~~~~~~~~~~~~~~~~
# Stratigraphic thickness should be a dictionary containing the unit name (which should be in the contacts table)
# and the corresponding thickness of this unit.

# Thicknesses are assembled into a dictionary for the processor input.

##############################
# Bounding box
# ~~~~~~~~~~~~
# * Origin - bottom left corner of the model
# * Maximum - top right hand corner of the model

origin = bbox.loc["origin"].to_numpy()
maximum = bbox.loc["maximum"].to_numpy()

# The bounding box values are used to define the model extent.

##############################
# Stratigraphic column
# ~~~~~~~~~~~~~~~~~~~~
# The order of stratigraphic units is defined as a list of tuples
# containing the name of the group and the order of units within the
# group, oldest last. For example, the following would describe 7 units
# forming two groups::
#
#    [
#        ("youngest_group", ["unit1", "unit2", "unit3", "unit4"]),
#        ("older_group", ["unit5", "unit6", "unit7"]),
#    ]
#
# Here all the units belong to a single group, "supergroup_0", since the
# dataset only contains one conformable sequence.

# The stratigraphic order is converted to the tuple format expected by the processor.

order = [("supergroup_0", list(stratigraphic_order["unit name"]))]

##############################
# Building a stratigraphic model
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# A ProcessInputData object can be built from these datasets using the
# argument names. A full list of possible arguments can be found in the
# documentation.

processor = ProcessInputData(
    contacts=contacts,
    contact_orientations=stratigraphic_orientations.rename({"formation": "name"}, axis=1),
    thicknesses=thicknesses,
    stratigraphic_order=order,
    origin=origin,
    maximum=maximum,
)

##############################
# v1 -> v2: ``GeologicalModel.from_processor`` is v1 only. In v2 the builder
# takes the table of the processor as its model table. The units of the group come
# from the stratigraphic column of the processor. The oldest unit of the
# column has no lower limit, so it is the basement of the engine model. The
# other units are the units of the group, from the base up. Each unit gets a
# thickness and an id. The settings after ``units`` are the ones of the
# reference model: they are the v1 settings of the group.
#
# The table of the processor has the v1 columns (``nx``, ``polarity``). The
# polarity is applied to the vectors already, so drop it.
# ``import_orientations`` changes the table to the columns
# ``vx vy vz vector_type`` and keeps the vector values and the row order.
table = pd.DataFrame(RecipeBuilder.import_orientations(processor.data.drop(columns="polarity")))
column = processor.stratigraphic_column["supergroup_0"]
basement_name = next(name for name, unit in column.items() if np.isneginf(unit["min"]))
units = [
    {"name": name, "thickness": thicknesses[name], "id": i}
    for i, name in enumerate((n for n in column if n != basement_name), start=1)
]
group_settings = {
    "cpw": 1.0,
    "npw": 1.0,
    "regularisation": 1.0,
    "nelements": 10_000,
    "interpolatortype": "FDI",
    "tol": 3.2406175999999977e-6,
}

builder = RecipeBuilder(
    origin,
    maximum,
    nsteps=(41, 34, 8),
    data=table,
    basement={"name": basement_name, "id": 0},
)
builder.add_foliation("supergroup_0", units=units, **group_settings)
model = builder.build()
golden_models["ex_advanced_1_map_processor"] = model

##############################
# The same result can also be reached by hand, using the table of
# the processor (already in the X/Y/Z/feature_name/val form) with one
# foliation and no units. This model has the feature ``supergroup_0`` and
# no stratigraphic units.

by_hand = RecipeBuilder(origin, maximum, nsteps=(41, 34, 8), data=table)
by_hand.add_foliation("supergroup_0", **group_settings)
model2 = by_hand.build()
golden_models["ex_advanced_1_map_foliation"] = model2


##############################
# Visualising model
# ~~~~~~~~~~~~~~~~~
# Each surface of the engine is a mesh with ``vertices`` and ``triangles``.


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


def plot_model_surfaces(model: Model, faults: bool = False) -> None:
    """Draw the stratigraphic surfaces of a model, and its faults if asked."""
    plotter = pv.Plotter()
    plotter.set_background("white")
    for surface in model.stratigraphic_surfaces()["surfaces"]:
        plotter.add_mesh(to_mesh(surface), label=surface["name"])
    if faults:
        for surface in model.fault_surfaces()["surfaces"]:
            plotter.add_mesh(to_mesh(surface), color="black", opacity=0.5)
    plotter.show()


plot_model_surfaces(model)

##############################
# Adding faults
# ~~~~~~~~~~~~~
# Faults are added to ``ProcessInputData`` the same way as the
# stratigraphy: ``fault_locations``/``fault_orientations`` give the
# geometry (analogous to ``contacts``/``contact_orientations``),
# ``fault_properties`` gives per-fault parameters like displacement, and
# ``fault_edges`` declares which faults interact with each other (see the
# fault network example in :code:`3_fault` for how the interaction angle
# is used).

# Fault orientation, edge, and property tables are passed into the processor later.

processor = ProcessInputData(
    contacts=contacts,
    contact_orientations=stratigraphic_orientations.rename({"formation": "name"}, axis=1),
    thicknesses=thicknesses,
    stratigraphic_order=order,
    origin=origin,
    maximum=maximum,
    fault_edges=fault_edges,
    fault_orientations=fault_orientations,
    fault_locations=fault_locations,
    fault_properties=fault_properties,
)

##############################
# v1 -> v2: the builder adds the stratigraphy first and the faults after it,
# because a fault displaces the features that you added before it. The
# faults of the reference model have no splay and no abutting fault. Each
# fault takes the displacement of ``fault_properties`` and the settings of
# the reference model: ``tol``, ``solver_kwargs`` and ``steps``. The group
# also takes the tighter solver settings of the reference model.
table = pd.DataFrame(RecipeBuilder.import_orientations(processor.data.drop(columns="polarity")))
fault_settings = {"tol": 1e-10, "solver_kwargs": {"rtol": 1e-12}}

builder = RecipeBuilder(
    origin,
    maximum,
    nsteps=(41, 34, 8),
    data=table,
    basement={"name": basement_name, "id": 0},
)
builder.add_foliation("supergroup_0", units=units, **{**group_settings, **fault_settings})
for fault_name, displacement in processor.fault_properties["displacement"].items():
    builder.add_fault(fault_name, displacement, interpolatortype="FDI", steps=10, **fault_settings)
model = builder.build()
golden_models["ex_advanced_1_map_with_faults"] = model

plot_model_surfaces(model, faults=True)

##############################
# Visualise stratigraphic column
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# The stratigraphic column shows the units from the youngest at the top to
# the oldest at the bottom. The height of each box is the thickness of the
# unit. The basement has no thickness, so the plot gives it a fixed height.

names = [unit["name"] for unit in reversed(units)] + [basement_name]
heights = [unit["thickness"] for unit in reversed(units)] + [100.0]
fig, ax = plt.subplots(figsize=(4, 8))
bottom = 0.0
for name, height in zip(reversed(names), reversed(heights)):
    ax.bar(0, height, bottom=bottom, width=1.0, edgecolor="black", label=name)
    ax.text(0, bottom + height / 2, name, ha="center", va="center", fontsize=6)
    bottom += height
ax.set_xticks([])
ax.set_ylabel("Thickness")
ax.set_title("Stratigraphic column")
plt.show()
