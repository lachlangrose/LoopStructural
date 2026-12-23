Examples (v2)
=============
These examples build the same models as the examples in ``examples/v1``,
but they use the recipe builder and the Rust engine.

How v2 differs from v1
----------------------
The v1 examples use ``LoopStructural.GeologicalModel``, which runs in
Python. The v2 examples use ``loop_model_core.RecipeBuilder``, which runs
on the Rust engine. You call the methods of the builder to add data and
features. Then you call ``build()``. ``build()`` gives a
``loop_model_core.Model``.

Rules for the order of the calls
--------------------------------
- Age order: call the methods oldest first. A fault displaces the
  features that you added before it.
- Unconformities: ``add_unconformity`` and ``add_onlap_unconformity``
  need a foliation that you added with ``units``.

Examples with no v2 twin
------------------------
These v1 examples have no v2 twin:

- ``3_fault/plot_4_updating_fault_geometry.py``: changes a v1 model after the build; the builder has no edit of a built model
- ``4_advanced/plot_2_using_logging.py``: shows the logging of the Python engine
- ``4_advanced/plot_4_2d_interpolation_comparison.py``: compares the Python 2D interpolators; the engine has no 2D model

Examples only in v2
-------------------
- ``3_fault/plot_5_listric_fault.py``: a listric fault with the slip stepped through the mesh

Differences from v1
-------------------
These v2 examples are not exact copies of their v1 twins:

- ``1_basic/plot_6_unconformities_and_faults.py``: ``nconf`` gets one unit because an unconformity needs a group; the unit ids differ from v1
- ``1_basic/plot_7_fault_parameters.py``: ``nconf`` gets one unit because an unconformity needs a group; the unit ids differ from v1
- ``1_basic/plot_9_unconformity_stack_performance.py``: the patched v1 ``add_onlap_unconformity`` is v1 only
- ``2_fold/plot_2_refolded_folds.py``: ``damp`` is not supported, and ``solver="lu"`` is left out
- ``2_fold/plot_3_p2_fold.py``: the twin prints the box and ``nsteps``, not the tetrahedron count
