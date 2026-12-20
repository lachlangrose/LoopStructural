"""
2c. Quadratic fold interpolation
==============================

``P2Fold`` uses quadratic tetrahedra and samples the fold constraints inside
each tetrahedron. Select it when you add a folded foliation or the first
coordinate of a folded fold frame. ``gauss4`` is the default sample rule.

Start with a small mesh and look at the box and the number of steps of the
model. The engine reads ``nelements`` as a grid-cell budget, then splits
each cell into five tetrahedra. P2 also adds nodes on the tetrahedron edges.

This example is the v2 twin of ``examples/v1/2_fold/plot_3_p2_fold.py``.
It uses ``loop_model_core.RecipeBuilder`` and the Rust engine. The twin
prints the box and ``nsteps``, not the tetrahedron count, because the
engine model has no access to the support of the interpolator.
"""

import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
from loop_model_core import Model, RecipeBuilder

from LoopStructural.datasets import load_noddy_single_fold

# For the tests (spec 031 SC-001): case id -> built model.
golden_models: dict[str, Model] = {}

# This bundled synthetic dataset makes the example independent of Bermagui data.
data, bounds = load_noddy_single_fold()
# The table has the v1 columns (``strike``, ``dip``). v1 reads them as the
# normal of the plane, so the vector type is ``normal``.
# ``import_orientations`` changes the table to the columns
# ``vx vy vz vector_type`` and keeps the vector values and the row order.
data = pd.DataFrame(RecipeBuilder.import_orientations(data, vector_type="normal"))

# v1 -> v2: the builder takes the box and the data in its constructor.
# The fold frame comes first, then the folded foliation. Fold settings
# (``fold_axis``, ``limb_wl``, ``fold_weights``, ``solver_kwargs``) go to
# ``**settings``. The reference model uses ``FDI`` for the fold frame and
# ``cg`` for the solver of the folded foliation. The twin gives ``cg``.
builder = RecipeBuilder(
    bounds[0], bounds[1], data=pd.concat([data[:100], data[data["feature_name"] == "s1"]])
)
frame = builder.add_fold_frame("s1", nelements=1000, buffer=0.2)
builder.add_folded_foliation(
    "s0",
    fold_frame=frame,
    interpolatortype="P2Fold",
    nelements=1000,
    buffer=0.0,
    fold_axis=[-6.51626577e-06, -5.00013645e-01, -8.66017526e-01],
    limb_wl=1,
    fold_weights={"sample_rule": "gauss4"},
    solver="cg",
    solver_kwargs={"maxiter": 20000, "rtol": 1e-8},
)
box = builder.to_dict()["model"]["bounding_box"]
model = builder.build()
golden_models["ex_fold_3_p2_fold"] = model

# Evaluation of the model gives the fit and solve.
x = np.linspace(
    bounds[0, 0] + 0.1 * np.ptp(bounds[:, 0]), bounds[1, 0] - 0.1 * np.ptp(bounds[:, 0]), 60
)
z = np.linspace(
    bounds[0, 2] + 0.1 * np.ptp(bounds[:, 2]), bounds[1, 2] - 0.1 * np.ptp(bounds[:, 2]), 60
)
xx, zz = np.meshgrid(x, z)
points = np.c_[xx.ravel(), np.full(xx.size, np.mean(bounds[:, 1])), zz.ravel()]
values = model.evaluate("s0", points)
assert np.isfinite(values).all()
print(f"P2Fold: box {box['origin']} to {box['maximum']}, nsteps {box['nsteps']}")

fig, ax = plt.subplots(figsize=(7, 5), layout="constrained")
contours = ax.contourf(xx, zz, values.reshape(xx.shape), levels=20, cmap="viridis")
ax.contour(xx, zz, values.reshape(xx.shape), levels=10, colors="white", linewidths=0.5)
ax.set(xlabel="X", ylabel="Z", title="P2Fold with gauss4: section through the synthetic fold")
fig.colorbar(contours, ax=ax, label="Folded scalar field (arbitrary units)")
plt.show()
