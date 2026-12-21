"""
1h. Exporting models
===============================
Once a model has been built, its surfaces and volumes typically need to be
brought into other software (a GIS, a 3D viewer, another modelling
package). This example shows how to extract and export individual
surfaces from a feature. It is the twin of the v1 example of the same name.
It uses the ``RecipeBuilder`` of ``loop_model_core`` and the engine ``Model``.

The engine ``Model`` gives surfaces as arrays of vertices and triangles. This
example makes pyvista meshes from them. ``pyvista`` writes the meshes to
``vtk``, ``obj``, ``ply`` and other formats, and picks the writer from the file
extension.
"""

import pathlib
import tempfile

import numpy as np
import pandas as pd
import pyvista as pv
from loop_model_core import RecipeBuilder

from LoopStructural.datasets import load_claudius

data, bb = load_claudius()
# The table has the v1 columns (``nx``, ``ny``, ``nz``).
# ``import_orientations`` changes the table to the columns
# ``vx vy vz vector_type`` and keeps the vector values and the row order.
data = pd.DataFrame(RecipeBuilder.import_orientations(data))

b = RecipeBuilder(bb[0, :], bb[1, :], data=data)
b.add_foliation("strati")
model = b.build()


def to_mesh(surface: dict) -> pv.PolyData:
    """Make a pyvista mesh from one surface of the engine."""
    faces = np.hstack([np.full((len(surface["triangles"]), 1), 3), surface["triangles"]]).ravel()
    return pv.PolyData(np.asarray(surface["vertices"], dtype=float), faces)


# write outputs to a temporary directory so this example doesn't leave
# files behind - replace `output_dir` with a real path to keep the output
output_dir = pathlib.Path(tempfile.mkdtemp())

######################################################################
# Export a single surface
# ~~~~~~~~~~~~~~~~~~~~~~~~
# Isosurfaces can be extracted from a feature by calling
# ``model.isosurfaces`` with the feature name. The second argument is the
# value, the list of values, or the number of evenly-spaced surfaces to
# extract. The result has a list of surfaces. Each surface has the vertices and
# the triangles. A pyvista mesh made from a surface can be written to disk with
# ``.save()``.

surfaces = model.isosurfaces("strati", [0.0])["surfaces"]
print(
    f"{len(surfaces)} surface(s), {len(surfaces[0]['vertices'])} vertices, "
    f"{len(surfaces[0]['triangles'])} triangles"
)

to_mesh(surfaces[0]).save(str(output_dir / "strati_surface.vtk"))

######################################################################
# Exporting multiple horizons
# ~~~~~~~~~~~~~~~~~~~~~~~~~~~
# Passing a list of values (or a count) to ``model.isosurfaces`` extracts an
# isosurface per value, which can be saved individually - useful for
# exporting each stratigraphic horizon as a separate object.

for i, surface in enumerate(model.isosurfaces("strati", [0.0, 100.0, 200.0])["surfaces"]):
    to_mesh(surface).save(str(output_dir / f"strati_horizon_{i}.vtk"))

print(sorted(p.name for p in output_dir.glob("*")))

######################################################################
# Exporting an entire model
# ~~~~~~~~~~~~~~~~~~~~~~~~~
# ``model.save(filename)`` of the engine writes the recipe and the solved
# fields, not the surfaces. To export the whole model, make a mesh from each
# stratigraphic and fault surface and save each mesh in a loop. The block
# model can become a pyvista grid in the same way.
#
# .. code:: python
#
#    for surface in model.stratigraphic_surfaces()["surfaces"]:
#        to_mesh(surface).save(f"{surface['name']}.vtk")
