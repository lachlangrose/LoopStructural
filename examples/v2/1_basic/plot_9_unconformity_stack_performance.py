"""
1i. Performance of a deep unconformity stack
=============================================
This example is the twin of the v1 example of the same name. It builds a
stack of 10 boundaries that alternate between **erosional** unconformities
(:code:`add_unconformity`) and **onlap** unconformities
(:code:`add_onlap_unconformity`), with a fault inserted partway up the
stack. It uses the ``RecipeBuilder`` of ``loop_model_core`` and times how
long ``build()`` takes.

The v1 example also copies the old ``add_onlap_unconformity`` of v1 to
compare the speed of the old and the fixed code. That comparison is v1
only. This twin has no such copy.
"""

import time

import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
from loop_model_core import RecipeBuilder

######################################################################
# Building the stack
# ~~~~~~~~~~~~~~~~~~~
# 11 units are separated by 10 boundaries (alternating erosional/onlap), with
# a fault inserted early in the sequence. ``unit0`` is the oldest feature in
# the model.
#
# In v2 the features are added in age order, oldest first. A fault displaces
# the features that you added before it, so the fault comes after ``unit1``.
# An unconformity needs a foliation that has ``units``, so each foliation
# here has one unit. The unit names are new: they only give each group a
# unit. Two adjacent groups need an unconformity between them, so each
# boundary is added after the younger foliation. An erosional boundary is
# the base of the younger group. An onlap boundary is the top of the older
# group. The one unit of a group
# starts at the value 0, so an onlap unconformity needs a value above 0.

N_BOUNDARIES = 10


def build_stacked_model() -> RecipeBuilder:
    unit_names = [f"unit{i}" for i in range(N_BOUNDARIES + 1)]

    rows = [[100, 100, 20 + i * 15, 0, 0, 1, 0, name] for i, name in enumerate(unit_names)]
    rows.append([700, 100, 190, 1, 0, 0, np.nan, "fault"])
    data = pd.DataFrame(rows, columns=["X", "Y", "Z", "vx", "vy", "vz", "val", "feature_name"])
    data["vector_type"] = "normal"

    b = RecipeBuilder([0, 0, 0], [1000, 1000, 200], data=data, basement=False)
    b.add_foliation(unit_names[0], units=[f"{unit_names[0]}_unit"])
    for i in range(N_BOUNDARIES):
        b.add_foliation(unit_names[i + 1], units=[f"{unit_names[i + 1]}_unit"])
        if i % 2 == 0:
            b.add_unconformity(unit_names[i + 1], 0)
        else:
            b.add_onlap_unconformity(unit_names[i], 1)
        if i == 1:
            # The fault displaces unit0 and unit1, the features before it.
            b.add_fault(
                "fault",
                50,
                minor_axis=300,
                major_axis=500,
                intermediate_axis=300,
                fault_center=[700, 500, 0],
            )

    return b


######################################################################
# Timing the build
# ~~~~~~~~~~~~~~~~
# ``build()`` solves the model. Do not call ``update()`` after it.

b = build_stacked_model()
t0 = time.perf_counter()
model = b.build()
build_ms = (time.perf_counter() - t0) * 1e3

print(f"Stack of {N_BOUNDARIES} alternating erosional/onlap unconformities + 1 fault")
print(f"  build() time : {build_ms:8.1f} ms")

fig, ax = plt.subplots(figsize=(4, 4))
ax.bar(["build()"], [build_ms], color=["tab:green"])
ax.set_ylabel("build time (ms)")
ax.set_title(f"Building a {N_BOUNDARIES}-boundary stack")
plt.tight_layout()
plt.show()
