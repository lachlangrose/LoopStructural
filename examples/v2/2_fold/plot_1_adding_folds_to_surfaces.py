"""
2a. Modelling folds
====================
This tutorial shows how the recipe builder models folds with an accurate
parameterisation of fold geometry. It does this in two steps:

1. model a folded surface without structural geology - that is, use only
   data points and let the regularisation of the interpolator shape the
   surface between them, and
2. model the same surface with structural geology: describe a local fold
   frame, calculate fold rotation angles, and build a folded foliation
   with fold geostatistics in the fold frame coordinate system.

This example is the v2 twin of ``examples/v1/2_fold/plot_1_adding_folds_to_surfaces.py``.
It uses ``loop_model_core.RecipeBuilder`` and the Rust engine.
"""

######################################################################
# Imports
# -------

import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import Model, RecipeBuilder
from matplotlib import pyplot as plt

from LoopStructural.datasets import load_noddy_single_fold

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    triangles = np.asarray(surface["triangles"], dtype=np.int64)
    faces = np.hstack([np.full((len(triangles), 1), 3, dtype=np.int64), triangles])
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces.ravel())


def orientation_arrows(model: Model, feature: str, rows: pd.DataFrame) -> pv.PolyData:
    """Make arrows for the normal vectors of the feature at the data points."""
    xyz = rows[["X", "Y", "Z"]].to_numpy(dtype=float)
    points = pv.PolyData(xyz)
    points["normals"] = model.gradients(feature, xyz)
    return points.glyph(orient="normals", scale=False, factor=500.0)


######################################################################
# Structural geology of folds
# ----------------------------
# Folds are one of the most common features found in deformed rocks and
# are defined by the location of higher curvature. The geometry of the
# folded surface can be characterised by three geometrical elements:
#
# 1. the fold hinge is the point of maximum curvature along folded surface
# 2. the axial surface is a surfaces that passes through all curvature
#    points in all folded foliations
# 3. the fold axis is the intersection of the folded foliation and the
#    axial surface
#
# Modelling folded surfaces using standard implicit algorithms is
# challenging because the implicit modelling methods are generally trying
# to minimise the resulting curvature of the surface. To model folded
# surfaces the geologist will need to characterise the geometry of the
# folded surface in high detail.


######################################################################
# Modelling folded surfaces without structural geology
# ----------------------------------------------------
#
# In the following section we will attempt to model a synthetic fold shape
# that is defined by a sinusoidal folded surface. For simplicity we will
# consider the fold as cylindrical and therefore only consider the fold in
# a 2D plane. The data set has been sampled from a model generated using
# Noddy and represents a fold with a wavelength of ~10km and amplitude of
# ~2km.
#
# The orientation of the structure has been sampled within the model
# volume (10km,7km,5km) at 500m intervals.
#
# **The aim of this exercise is to investigate how standard implicit
# modelling techniques are fundamentally limited when trying to model
# folded surfaces.**
#
# 1. Load data from sample datasets
# 2. Visualise data
# 3. Look at varying degrees of sampling e.g. 200 points, 100 points, 10
#    points.
# 4. Look at using data points ONLY from a map surface
#


######################################################################
# Modelling folded surfaces using the recipe builder
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
#

# load the sample data
data, boundary_points = load_noddy_single_fold()
# The table has the v1 columns (``strike``, ``dip``). v1 reads them as the
# normal of the plane, so the vector type is ``normal``.
# ``import_orientations`` changes the table to the columns
# ``vx vy vz vector_type`` and keeps the vector values and the row order.
data = pd.DataFrame(RecipeBuilder.import_orientations(data, vector_type="normal"))
data.head()


######################################################################
# The input dataset was generated using Noddy by sampling the orientation
# of a structure on a regular grid. We have loaded it into a pandas
# DataFrame, this is basically an excel spreadsheet for python. Above are
# the first 5 rows of the dataset and as we can see it is regularly
# sampled with data points being sampled regularly along the :math:`z`,
# :math:`y` and :math:`x` axes. In order to avoid artefacts due to the
# sampling errors we will shuffle the data. We can do this using the
# ``random`` column in the DataFrame (ensuring everyone has the same
# data).
#

data = data.sort_values(
    "random"
)  # sort the data by a random int then we can select N random points
data.head()


######################################################################
# The data points are now randomly ordered and can now be subsampled by
# choosing the first N samples from the dataframe
#
# .. code:: python
#
#    data[:100]
#
# returns the first 100 data points from the array
#


######################################################################
# Testing data density
# ~~~~~~~~~~~~~~~~~~~~
#
# The number of points used to build the model is controlled by
# ``npoints`` below - try changing it and re-running to see how the shape
# of the interpolated fold degrades as fewer points are used, since
# without a fold frame the interpolator only has the regularisation term
# to constrain the surface between observations.
#
# **The black arrows are the normal vector to the folded surface**
#
# v1 -> v2: the builder takes the box and the data in its constructor.
# The settings are the same as in v1. ``cgw`` is a setting of the
# foliation, and the builder keeps it in ``**settings``.
npoints = 20
foliation_data = data[:npoints]
builder = RecipeBuilder(boundary_points[0, :], boundary_points[1, :], data=foliation_data)
builder.add_foliation("s0", interpolatortype="PLI", nelements=5000, buffer=0.3, cgw=0.1)
model = builder.build()
golden_models["ex_fold_1_foliation"] = model

s0_rows = foliation_data[foliation_data["feature_name"] == "s0"]
plotter = pv.Plotter()
plotter.set_background("white")
plotter.add_mesh(orientation_arrows(model, "s0", s0_rows), color="black")
plotter.add_mesh(to_mesh(model.isosurfaces("s0", [10])["surfaces"][0]), color="lightgrey")
plotter.show()


######################################################################
# Modelling folds using structural geology
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
#
# The following section will describe how the fold axis, fold axial
# surface and fold vergence can be used to help constrain the shape of the
# folded surface. To do this we need to build a fold frame which is
# curvilinear coordinate system based around the fold axis and the fold
# axial surface.
#
# There are three coordinates to the fold frame:
#
# * coordinate 0 is the axial surface of the fold and is parallel to the
#   axial foliation
# * coordinate 1 is the fold axis direction field and is orthogonal to the
#   axial foliation
# * coordinate 2 is orthogonal to both the fold axis direction field and
#   axial foliation and is roughly parallel to the extension direction of
#   the fold
#
# Three direction vectors are defined by the normalised gradient of these
# fields: :math:`e_0` (red), :math:`e_1` (green), :math:`e_2` (blue).
#
# The orientation of the folded foliation can be defined by rotating
# :math:`e_1` around :math:`e_0` by the fold axis rotation angle
# :math:`\alpha_P` to give the orientation of the fold axis. The
# orientation of the folded foliation can then be defined by rotating the
# plane defined by the fold axis and :math:`e_0` around the fold axis by
# the fold limb rotation angle :math:`\alpha_L`.
#
# Calculating the fold rotation angles
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
#
# The rotation angles can be calculated for observations of the folded
# foliation and associated lineations. For example, the fold axis rotation
# angle is found by calculating the angle between the gradient of the fold
# axis direction field and the intersection lineations. The fold limb
# rotation angle is found by finding the angle needed to rotate the
# folded foliation to be parallel to the plane of the axial foliation.
# The wavelength can be specified by the user or, in some cases, estimated
# from the s-variogram of the fold frame coordinate system.
#
# v1 -> v2: v1 builds a second model. The v2 twin makes a second builder.
# The fold frame comes first, then the folded foliation. Fold settings
# (``fold_axis``, ``limb_wl``) go to ``**settings``. The reference model
# uses ``DFI`` for the folded foliation, so the twin gives it.
folded_data = pd.concat([data[:npoints], data[data["feature_name"] == "s1"]])
builder = RecipeBuilder(boundary_points[0, :], boundary_points[1, :], data=folded_data)
fold_frame = builder.add_fold_frame("s1", interpolatortype="PLI", nelements=10000, buffer=0.5)
builder.add_folded_foliation(
    "s0",
    fold_frame=fold_frame,
    interpolatortype="DFI",
    nelements=10000,
    fold_axis=[-6.51626577e-06, -5.00013645e-01, -8.66017526e-01],
    limb_wl=12000,
    buffer=0.5,
)
model = builder.build()
golden_models["ex_fold_1_folded_foliation"] = model

s0_rows = folded_data[folded_data["feature_name"] == "s0"]
plotter = pv.Plotter()
plotter.set_background("white")
# The feature name of a fold frame gives its first coordinate (the axial surface).
plotter.add_mesh(to_mesh(model.isosurfaces("s1", [10])["surfaces"][0]), color="blue", opacity=0.5)
plotter.add_mesh(orientation_arrows(model, "s0", s0_rows), color="black")
plotter.add_mesh(to_mesh(model.isosurfaces("s0", [10])["surfaces"][0]), color="lightgrey")
plotter.show()

###########################################
# Plotting the fold rotation angles
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# v1 plots the fold limb rotation angle against the fold frame coordinate.
# The engine model has no rotation angle plot. The twin shows the folded
# foliation and the fold frame coordinate on a vertical section instead.
x = np.linspace(boundary_points[0, 0], boundary_points[1, 0], 80)
z = np.linspace(boundary_points[0, 2], boundary_points[1, 2], 50)
xx, zz = np.meshgrid(x, z)
section = np.c_[xx.ravel(), np.full(xx.size, 3500.0), zz.ravel()]
fig, ax = plt.subplots(figsize=(7, 4), layout="constrained")
contours = ax.contourf(
    xx, zz, model.evaluate("s0", section).reshape(xx.shape), levels=20, cmap="viridis"
)
ax.contour(
    xx,
    zz,
    model.evaluate("s1", section).reshape(xx.shape),
    levels=10,
    colors="white",
    linewidths=0.5,
)
ax.set(xlabel="X", ylabel="Z", title="Folded foliation s0 and fold frame coordinate 0 (white)")
fig.colorbar(contours, ax=ax, label="s0")
plt.show()
