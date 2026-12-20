"""
============================
1a. Getting started
============================
This tutorial will demonstrate how to setup a basic geological model for using with LoopStructural.
It is the twin of the v1 example of the same name. It uses the ``RecipeBuilder`` of
``loop_model_core`` and the engine ``Model``.

"""

#########################################################################################
# Implicit surface modelling
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# LoopStructural uses implicit surface representation to build upper and lower surfaces for geological horizons.
# Implicit surface representation involves approximating an unknown function :math:`f(x,y,z)` where the function value
# represents the distance from a reference horizon.
# Geological surfaces can be represented by tracing isovalues of the scalar field.
# The implicit function is approximated using numerical techniques to find a function that fits the observations.
# There are two main approaches used in implicit modelling for approximating these implicit functions:
#
# 1. Data supported approximation using polynomial trend methods
# 2. Discrete approaches using a interpolation support and minimising the misfit to observations and a regularisation term.
#
# The main interpolation approach used by LoopStructural is Discrete implicit modelling approaches where the geological observations
# are combined with a regularisation term to find the best resulting surface.
#
# There are two main interpolators that can be used:
#
# 1. Piecewise Linear interpolator - which uses a regular tetrahedron mesh with P1 finite elements
# 2. Finite difference interpolator - which uses a regular Cartesian grid with cubic elements using trilinear interpolation
#
# Data types
# ~~~~~~~~~~
# There are three constraints that can be added to the interpolator
#
# 1. Value constraints which set enforce :math:`f(x,y,z) = value`
# 2. Gradient constraints which set the interpolated gradient of the function to be orthogonal to an observed vector :math:`f'(x,y,z) \cdot v = 0`
# 3. Gradient norm constraints which set the partial derivative of the implicit function to be equal to the components of the observed normal vector.
#
# Features
# ~~~~~~~~~~~~~~~~~~
# A typical geological model may contain multiple geological interfaces, including unconformities and faults.
# Conformable surfaces can be represented by a single implicit function where different isosurfaces represent different horizons.
#
# In the v2 engine an implicit function is a feature of the recipe.
# The ``Model`` evaluates a feature at any location within the model area.
#
#
#


#################################################################
# Define the model area
# Origin = (0,0,0)
# Maximum = (10,10,10)
#
# Create a pointset representing two flat surfaces one at z = 1 with a value of 0 and one at z = 5 with a value of 1,
# add some noise to make it interesting!
#
import numpy as np

from LoopStructural.utils import rng

extent = np.zeros((3, 2))
extent[:, 1] = 10

x = np.linspace(0, 10, 10)
y = np.linspace(0, 10, 10)

xx, yy = np.meshgrid(x, y)
zz = np.zeros_like(xx)
zz[:] = 1 + rng.random(zz.shape)
val = np.zeros_like(xx)
val[:] = 0
surface_1 = np.array([xx.flatten(), yy.flatten(), zz.flatten(), val.flatten()]).T
zz[:] = 5 + rng.random(zz.shape)
val[:] = 1
surface_2 = np.array([xx.flatten(), yy.flatten(), zz.flatten(), val.flatten()]).T

##########################################################################################
# Creating LoopStructural dataset
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
# LoopStructural uses pandas dataframes for importing and manipulating the data used for geological
# modelling. There are key headers that are used to interpret the numerical data into the geological
# interpolators
#
# * :code:`X,Y,Z` represent the location of the observation
# * :code:`val` represents the value constraints
# * :code:`tx,ty,tz` represent the components of a vector which should be orthogonal to the interpolated function
# * :code:`gx,gy,gz` represent a constraint where the interpolated scalar field is parallel to this vector
# * :code:`vx,vy,vz` represent the components of an orientation vector, and :code:`vector_type`
#   says what the vector is (``normal``, ``gradient`` or ``tangent``). A row with no ``vector_type`` is a normal.
#   A version 3 table stores :code:`vx,vy,vz` and :code:`vector_type`. Strike and dip are an import:
#   ``RecipeBuilder.import_orientations`` makes these columns from a table with strike and dip, or with :code:`nx,ny,nz`.
# * :code:`feature_name` assigns which geologicalfeature the observations control
# **Note** for the interpolator to solve there needs to be two unique values or a norm constraint
# for the interpolator to be able to find a solution.

import pandas as pd

data = pd.DataFrame(np.vstack([surface_1, surface_2]), columns=["X", "Y", "Z", "val"])
data["feature_name"] = "conformable"
data.head()

###############################################################################################
# Creating a recipe
# ~~~~~~~~~~~~~~~~~
# The ``RecipeBuilder`` is the entry point of the v2 engine. It takes the model box (an origin
# vector and a maximum vector) and the table with the data. The builder keeps the table
# and the features until ``build`` makes the engine ``Model``.
#
# Add a conformable foliation
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~
# ``add_foliation`` makes a scalar field from the "conformable" rows of the table.
# In v2 there is only one feature, so the age order is not a problem here.

from loop_model_core import RecipeBuilder

b = RecipeBuilder(extent[:, 0], extent[:, 1], data=data)
b.add_foliation("conformable")
model = b.build()

###############################################################################################
# Visualising a 2-D section
# ~~~~~~~~~~~~~~~~~~~~~~~~~
# A feature can be evaluated:
#
# * for the scalar field value at a location
# * for the gradient of the scalar field at a location
#
# To evaluate a model feature (scalar value or gradient) use
# :code:`model.evaluate(feature_name, locations)` or
# :code:`model.gradients(feature_name, locations)`
# where ``feature_name`` is the name of the feature and ``locations`` is a numpy array of
# xyz coordinates.
#
# In the following example we use matplotlib to draw these results.


import matplotlib.pyplot as plt

# X section
y = np.linspace(0, 10, 100)
z = np.linspace(0, 10, 100)

yy, zz = np.meshgrid(y, z)
xx = np.zeros_like(yy)
xx[:] = 5

vals = model.evaluate("conformable", np.array([xx.flatten(), yy.flatten(), zz.flatten()]).T)
fig, ax = plt.subplots(1, 2, figsize=(20, 10))
ax[0].contourf(vals.reshape((100, 100)), extent=(0, 10, 0, 10))
ax[0].contour(vals.reshape((100, 100)), [0, 1], extent=(0, 10, 0, 10))

# Y section
x = np.linspace(0, 10, 100)
z = np.linspace(0, 10, 100)

xx, zz = np.meshgrid(x, z)
yy = np.zeros_like(xx)
yy[:] = 5

vals = model.evaluate("conformable", np.array([xx.flatten(), yy.flatten(), zz.flatten()]).T)
ax[1].contourf(vals.reshape((100, 100)), extent=(0, 10, 0, 10))
ax[1].contour(vals.reshape((100, 100)), [0, 1], extent=(0, 10, 0, 10))

plt.show()
