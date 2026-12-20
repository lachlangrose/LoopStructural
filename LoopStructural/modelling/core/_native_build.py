"""Make the jobs of the native build and write the results back.

The native build is the Rust method ``loop_model_core.NativeModel.build_features``.
Python makes one job for each feature (and three for each fault) from the builders
and the interpolators. A feature that the native build does not support uses the
Python build (``_NotNative``).
"""

from __future__ import annotations

import re
from collections.abc import Mapping

import numpy as np
from loop_interpolation._discrete_interpolator import EQUALITY_WEIGHT
from loop_interpolation._solver_pipeline import extract_ridge_options
from loop_interpolation._solver_strategy import resolve_solver_choice

from ...utils import getLogger
from ._change_tracking import fault_objects, revision_of
from ..features._native_faults import _Build, _fault_spec, _region, _Unsupported, native_threads
from . import _native_model
from ._native_model import _ERRORS, _State, native_model_enabled

logger = getLogger(__name__)

_LOGGED: set = set()

# Name and column count of the 7 data tables of a job.
_FAMILIES = {
    "value": 5,
    "gradient": 7,
    "normal": 7,
    "tangent": 7,
    "interface": 5,
    "inequality": 5,
    "inequality_pairs": 4,
}


class _NotNative(Exception):
    """A feature uses the Python build. ``str(exc)`` is the setting name."""


def native_build_enabled(model: object) -> bool:
    """Return True if the model uses the native build.

    Parameters
    ----------
    model : GeologicalModel
        The model.

    Returns
    -------
    bool
        True if the native model is on and ``model._native_build_enabled`` is not False.
    """
    return (
        native_model_enabled(model) and getattr(model, "_native_build_enabled", None) is not False
    )


def log_python_build(feature_name: str, setting: str) -> None:
    """Log one time for each feature and setting that the feature uses the Python build.

    Parameters
    ----------
    feature_name : str
        Name of the feature.
    setting : str
        Name of the setting that the native build does not support.
    """
    key = (feature_name, setting)
    if key in _LOGGED:
        return
    _LOGGED.add(key)
    if setting.startswith("dependency "):
        reason = f"'{setting[11:]}' is not built yet when this feature is built"
    else:
        reason = f"the native build does not support '{setting}'"
    logger.warning(f"Feature '{feature_name}' uses the Python build: {reason}")


class _Index:
    """Model fault indices: the faults of the last state and the faults of this run."""

    def __init__(
        self,
        state: _State | None,
        pending: Mapping[int, tuple] | None,
        members: Mapping[int, int] | None = None,
    ) -> None:
        self.state = state
        self.pending = dict(pending or {})
        self.members = dict(members or {})

    def of(self, fault: object) -> int:
        """Return the model index of a fault, or raise ``_NotNative``."""
        if id(fault) in self.pending:
            return self.pending[id(fault)][1]
        entry = self.state.faults.get(id(fault)) if self.state is not None else None
        if entry is None or entry.index is None:
            raise _NotNative(f"dependency {fault.name}")
        return entry.index

    def feature(self, feature: object) -> int:
        """Return the model index of a feature, or raise ``_NotNative``."""
        if id(feature) in self.members:
            return self.members[id(feature)]
        entry = self.state.features.get(id(feature)) if self.state is not None else None
        if entry is None or entry.index is None:
            raise _NotNative(f"dependency {feature.name}")
        return entry.index

    def faults(self) -> list:
        """Return the pairs (fault, index) of the faults that are known."""
        found = list(self.pending.values())
        if self.state is not None:
            for key, entry in self.state.faults.items():
                if entry.index is not None and key not in self.pending:
                    found.append((entry.obj, entry.index))
        return found


class _IndexBuild(_Build):
    """A spec build that takes the fault indices from an ``_Index``."""

    def __init__(self, index: _Index) -> None:
        super().__init__()
        self._index = index

    def add(self, fault: object) -> int:
        """Return the model index of a fault."""
        return self._index.of(fault)


def _setting(error: NotImplementedError) -> str:
    """Return the setting name in the message of ``check_supported``."""
    found = re.search(r"(?:setting|keyword) '([^']+)'", str(error))
    return found.group(1) if found else "interpolator class"


def _reference(feature: object, known: _Index) -> dict:
    """Return the target dict of a frame member that is in the native model."""
    for fault, index in known.faults():
        for c in range(3):
            if fault[c] is feature:
                return {"fault": index, "coordinate": c}
    return {"feature": known.feature(feature)}


def _orthogonal(builder: object, known: _Index) -> list:
    """Return the orthogonal entries of the job of one builder."""
    interpolator = builder.interpolator
    out = []
    for feature, w, region, step, b, sample_rule in builder._orthogonal_features.values():
        if region is not None or b != 0 or sample_rule is not None:
            raise _NotNative("orthogonal feature")
        if w == 0:
            continue
        reference = _reference(feature, known)
        # As Python: the tetrahedron scale comes from the model of the reference feature
        # (a frame member builder can have no model).
        model = feature.model
        scale = float(np.min(model.bounding_box.step_vector) / 10) if model is not None else 1.0
        tets = np.arange(interpolator.support.n_elements)[::step]
        out.append(
            {
                "reference": reference,
                "points": np.ascontiguousarray(interpolator.support.barycentre[tets], dtype=float),
                "weight": float(w),
                "scale": scale,
            }
        )
    return out


def _equality(builder: object, known: _Index) -> list:
    """Return the equality entries (splays) of the job of one builder."""
    out = []
    for host, region, scale in builder._equality_constraints.values():
        if getattr(region, "__name__", None) != "default_splay_region":
            raise _NotNative("splay region")
        rows = builder.data[["X", "Y", "Z", "val"]].to_numpy(float)
        out.append(
            {
                "host": known.of(host),
                "scale": float(scale),
                "weight": float(EQUALITY_WEIGHT),
                "surface_points": np.ascontiguousarray(rows[rows[:, 3] == 0, :3]),
            }
        )
    return out


def _grid_dict(interpolator: object) -> dict:
    """Return the grid dict (007) of an interpolator, without the values."""
    support = interpolator.support
    if not support._has_uniform_lookup():
        raise _NotNative("support type")
    box = interpolator.bounding_box
    return {
        "origin": np.asarray(support.origin, dtype=float).tolist(),
        "nsteps": [int(n) for n in support.nsteps],
        "step_vector": np.asarray(support.step_vector, dtype=float).tolist(),
        "local_origin": None if box is None else np.asarray(box.local_origin, dtype=float).tolist(),
        "local_rotation": (
            None if box is None else np.asarray(box.local_rotation, dtype=float).tolist()
        ),
    }


def _data(interpolator: object) -> dict:
    """Return the 7 data tables of an interpolator as float64 arrays."""
    out = {}
    for family, cols in _FAMILIES.items():
        table = interpolator.data.get(family)
        if table is None or np.size(table) == 0:
            out[family] = np.zeros((0, cols))
        else:
            # The inequality table can have a weight column; the job has none.
            out[family] = np.ascontiguousarray(np.asarray(table, dtype=float)[:, :cols])
    return out


def _check_builder(builder: object, owner: object) -> None:
    """Run the support checks that need no setup (D5 table, rows 1 to 5)."""
    from ..features._unconformity_feature import UnconformityFeature
    from ..features.builders._geological_feature_builder import GeologicalFeatureBuilder

    if not isinstance(builder, GeologicalFeatureBuilder):
        raise _NotNative("feature type")
    arguments = builder.build_arguments
    # OP2: a string that resolves to "cg" (for example "lu") uses the native build.
    if resolve_solver_choice(arguments.get("solver"), logger) not in ("cg", "native"):
        raise _NotNative("solver")
    if arguments.get("position_tolerance", getattr(builder.model, "position_tolerance", None)):
        raise _NotNative("position_tolerance")  # a stop rule of cg only
    if arguments.get("data_region") is not None:
        raise _NotNative("region")
    # shortcut: 'domain' is not rejected (the model factory sets it on every
    # foliation); prepare_native_job grows the support as the Python build does.
    for region in getattr(owner, "regions", None) or []:
        if not isinstance(region, UnconformityFeature):
            raise _NotNative("region")


def _fresh(builder: object, seen: set) -> bool:
    """Return True if the builder and its fault builders hold a solved field.

    Only flags are read. This function never builds.
    """
    if builder is None or id(builder) in seen:
        return builder is not None
    seen.add(id(builder))
    return (
        bool(builder._up_to_date)
        and bool(builder.interpolator.up_to_date)
        and all(_fresh(f.builder, seen) for f in builder.faults)
    )


def _own(region: object, owner: object) -> bool:
    """Return True for the unconformity region that the owner feature defines itself."""
    from ..features._unconformity_feature import UnconformityFeature

    return type(region) is UnconformityFeature and region.parent is owner


def _guard(regions: list, owner: object) -> None:
    """Raise ``_NotNative`` if a region needs a build of its parent feature.

    The region code of ``_native_faults`` builds the parent. A job must not do this.
    The own region of the owner has no such need: Rust reads the field after the solve.
    """
    from ..features._unconformity_feature import UnconformityFeature

    for region in regions:
        if _own(region, owner):
            continue
        if type(region) is UnconformityFeature and not _fresh(region.builder, set()):
            raise _NotNative(f"dependency {region.parent.name}")


def _region_dict(region: object, owner: object, build: object) -> dict:
    """Return the region dict. The own region has a grid without values (Rust fills it)."""
    if not _own(region, owner):
        return _region(region, build)
    return {
        "kind": "unconformity",
        "field": _grid_dict(owner.interpolator),
        "faults": build.indices(region.faults, region),
        "value": float(region.value),
        "sign": bool(region.sign),
    }


def _is_mesh(interpolator: object) -> bool:
    """Return True if the interpolator works on a tetrahedral mesh."""
    from LoopStructural.common.supports import P2UnstructuredTetMesh, TetMesh

    return isinstance(getattr(interpolator, "support", None), (TetMesh, P2UnstructuredTetMesh))


def _profile(profile: object) -> dict:
    """Return the profile dict of a built-in fold rotation profile (D7)."""
    from ..features.fold.fold_function import (
        FourierSeriesFoldRotationAngleProfile,
        TrigoFoldRotationAngleProfile,
    )

    if type(profile) is FourierSeriesFoldRotationAngleProfile:
        kind = "FOURIER_SERIES"
    elif type(profile) is TrigoFoldRotationAngleProfile:
        kind = "TRIGONOMETRIC"
    else:
        raise _NotNative("fold profile")
    return {"type": kind, **{k: float(v) for k, v in profile.params.items()}}


def _fold_frame(builder: object, known: _Index) -> list:
    """Check the fold of a builder. Return the model indices of its 2 frame features.

    This runs before the interpolator is prepared, so a missing frame feature never
    reaches Rust.
    """
    from ..features.fold import FoldEvent

    fold = builder.fold
    if type(fold) is not FoldEvent:
        raise _NotNative("fold class")
    if (builder.build_arguments.get("fold_weights") or {}).get("mask_fn") is not None:
        raise _NotNative("fold mask")
    return [known.feature(member) for member in fold.foldframe.features[:2]]


def _fold_dict(builder: object, frame: list, fold_weights: dict) -> dict:
    """Return the fold dict of a mesh job (D7)."""
    fold = builder.fold
    scale = []
    for member in fold.foldframe.features[:2]:
        model = member.model
        scale.append(
            float(np.min(model.bounding_box.step_vector) / 10) if model is not None else 1.0
        )
    if fold.fold_axis_rotation is not None:
        axis = {"rotation": _profile(fold.fold_axis_rotation)}
    else:
        axis = {"constant": np.asarray(fold.fold_axis, dtype=float).tolist()}
    return {
        "frame": [{"feature": i} for i in frame],
        "scale": scale,
        "axis": axis,
        "limb": _profile(fold.fold_limb_rotation),
        "invert_norm": bool(fold.invert_norm),
        # The P1 class has no sample rule and the P2 class no regularisation.
        "weights": {"regularisation": None, "sample_rule": "centroid", **fold_weights},
    }


def _mesh_inputs(interpolator: object, setup: dict, solver_kwargs: dict, tol: object) -> tuple:
    """Return the ``inputs`` dict (no rows) and the mesh dict of a mesh job."""
    from loop_interpolation import _native

    try:
        found = _native.mesh_inputs(interpolator, setup, solver_kwargs, tol)
    except NotImplementedError as error:
        raise _NotNative(_setting(error)) from error
    rows = {"rows": [], "weights": []}
    inputs = {
        **dict.fromkeys(("value", "gradient", "normal", "tangent", "value_bound"), rows),
        "interface": None,
        "pair_bound": {"a": [], "b": [], "lower": [], "upper": [], "weights": []},
        "regularisation": dict.fromkeys(("dxx", "dyy", "dzz", "dxy", "dxz", "dyz"), 0.0),
        "border": dict.fromkeys(("dx", "dy", "dz"), 0.0),
        "directional": [],
        "ridge_factor": found["ridge_factor"],
        "settings": found["settings"],
    }
    support = _native_model._mesh_support(interpolator, True)
    mesh = {"support": support, "weights": found["weights"], "fold": None}
    return inputs, mesh, found["fold_weights"]


def _job(
    builder: object,
    owner: object,
    state: _State | None,
    known: _Index,
    target: dict,
    name: str,
    shell: bool,
    saved: list,
    member: bool = False,
) -> dict:
    """Make the job dict of one member builder (D5).

    The pre-job mutations (``owner.faults``, ``data_added=False``, the domain grid
    restore, ``_native_weights``) are idempotent, so a rollback does not undo them.
    """
    from loop_interpolation import _native

    from ...utils._fault_block import cutters_first, restore_order, with_cutters

    _check_builder(builder, owner)
    interpolator = builder.interpolator
    folded = getattr(builder, "fold", None) is not None
    mesh = _is_mesh(interpolator)
    if mesh and type(interpolator) not in _mesh_classes():
        raise _NotNative("interpolator class")
    if folded and not mesh:
        raise _NotNative("interpolator class")
    if mesh and "fault" in target:
        raise _NotNative("fault support")
    frame = _fold_frame(builder, known) if folded else []
    # ``BaseBuilder.update`` does this before the build; the native build skips it.
    owner.faults = builder.faults
    # Save what prepare_native_job changes, so that the Python build can start again.
    saved.append((builder, interpolator.solver))
    # The native build restores the data; the rows must be the raw rows.
    builder.data_added = False
    arguments = dict(builder.build_arguments)
    if arguments.get("domain"):
        # prepare_native_job does not restore the grid: do it here, with the built faults.
        for fault in with_cutters(builder.faults):
            if _stale(fault):
                raise _NotNative(f"dependency {fault.name}")
        builder.check_interpolation_geometry(None, restore=True)
        arguments = {**builder.build_arguments, "domain": None}
    setup, solver_kwargs, tol = builder.prepare_native_job(**arguments)
    mesh_job = None
    if mesh:
        if builder._orthogonal_features or builder._equality_constraints:
            raise _NotNative("orthogonal feature")
        inputs, mesh_job, fold_weights = _mesh_inputs(interpolator, setup, solver_kwargs, tol)
        if folded:
            if fold_weights is None:
                raise _NotNative("interpolator class")
            mesh_job["fold"] = _fold_dict(builder, frame, fold_weights)
        orthogonal, equality = [], []
        grid = {
            "origin": [0.0] * 3,
            "nsteps": [2] * 3,
            "step_vector": [1.0] * 3,
            "local_origin": mesh_job["support"]["local_origin"],
            "local_rotation": mesh_job["support"]["local_rotation"],
        }
    else:
        try:
            _native.check_supported(
                interpolator, getattr(interpolator, "_setup_kwargs", None) or setup, solver_kwargs
            )
        except NotImplementedError as error:
            raise _NotNative(_setting(error)) from error
        inputs = _native.problem_inputs(
            interpolator, getattr(interpolator, "_setup_kwargs", None) or setup, solver_kwargs, tol
        )
        # OP2: the ridge factor is the Python value.
        add_ridge, ridge = extract_ridge_options(
            dict(solver_kwargs),
            interpolator.add_ridge_regulatisation,
            interpolator.ridge_factor,
            logger,
        )
        inputs["ridge_factor"] = ridge if add_ridge else 0.0
        orthogonal = _orthogonal(builder, known)
        equality = _equality(builder, known)
        grid = _grid_dict(interpolator)
    data = _data(interpolator)
    # The Python build logs "Not enough constraints" and continues: let it do so.
    if not (orthogonal or equality or any(len(table) for table in data.values())):
        if not member or builder.faults:
            raise _NotNative("no data")
        # A frame member with no data has a field of zeros in the Python build. The
        # solver needs one row: a zero value row at a node gives the same field.
        node = np.asarray(grid["origin"]) + (np.asarray(grid["nsteps"]) // 2) * np.asarray(
            grid["step_vector"]
        )
        data["value"] = np.array([[*node, 0.0, 1.0]])
        inputs["value"] = {"rows": np.array([0]), "weights": np.array([1.0])}
    elif mesh:
        for family in ("inequality", "interface"):
            if len(data[family]):
                raise _NotNative(family)
    elif not (orthogonal or equality or _any_in_grid(interpolator, data)):
        # The solver drops points outside the grid and has no rows left: the Python
        # build solves the regularisation only.
        raise _NotNative("no data in the grid")
    enabled = bool(getattr(owner, "faults_enabled", False))
    faults = restore_order(owner.faults, owner=owner) if enabled else []
    vector_faults = cutters_first(with_cutters(owner.faults)) if enabled else []
    feature = None
    if shell:
        build = _IndexBuild(known)
        _guard(owner.regions, owner)
        try:
            regions = [_region_dict(r, owner, build) for r in owner.regions]
        except _ERRORS as error:
            raise _NotNative("region") from error
        for region in regions:
            if "values" in region["field"]:
                region["field"]["values"] = np.asarray(region["field"]["values"], dtype=float)
        feature = {"faults": [known.of(f) for f in faults], "regions": regions}
    return {
        "target": target,
        "name": name,
        "grid": grid,
        "faults": [known.of(f) for f in faults],
        "vector_faults": [known.of(f) for f in vector_faults],
        "data": data,
        "inputs": inputs,
        "orthogonal": orthogonal,
        "equality": equality,
        # Another solver name (for example "lu") resolves to cg in Python with no warm
        # start. A warm cg solve differs from a fresh one by the cg tolerance.
        "warm_start": bool(
            solver_kwargs.get(
                "warm_start", builder.build_arguments.get("solver") in (None, "cg", "native")
            )
            and _has_native_field(state, owner, target)
        ),
        "feature": feature,
        "mesh": mesh_job,
        "data_restored": folded,
    }


def _mesh_classes() -> tuple:
    """Return the interpolator classes of the native mesh build (D7)."""
    from loop_interpolation import DiscreteFoldInterpolator, P1Interpolator, P2FoldInterpolator

    return (P1Interpolator, DiscreteFoldInterpolator, P2FoldInterpolator)


def _any_in_grid(interpolator: object, data: dict) -> bool:
    """Return True if a data row (not an inequality pair) lies in the grid."""
    grid = interpolator.support
    low = np.asarray(grid.origin, dtype=float)
    high = low + (np.asarray(grid.nsteps) - 1) * np.asarray(grid.step_vector, dtype=float)
    for name, table in data.items():
        if name != "inequality_pairs" and len(table):
            xyz = np.asarray(table)[:, :3]
            if np.any(np.all((xyz >= low) & (xyz <= high), axis=1)):
                return True
    return False


def _has_native_field(state: _State | None, owner: object, target: dict) -> bool:
    """Return True if the last state holds a field that can start the solve."""
    if state is None:
        return False
    if "fault" in target:
        fault = [e for e in state.faults.values() if e.index == target["fault"]]
        return bool(fault)
    entry = state.features.get(id(owner))
    return entry is not None and entry.index is not None


def _undo(saved: list) -> None:
    """Undo the changes of ``prepare_native_job``, so that the Python build can run."""
    for builder, solver in saved:
        builder.interpolator.solver = solver
        builder.data_added = False
        builder._up_to_date = False


def make_job(
    feature: object,
    state: _State | None,
    index: int,
    pending: Mapping[int, tuple] | None = None,
) -> dict:
    """Make the job dict of one foliation.

    Parameters
    ----------
    feature : GeologicalFeature
        The feature to build.
    state : _State or None
        The last native state.
    index : int
        The native feature index of the feature.
    pending : mapping, optional
        The faults that the same call builds: ``id(fault) -> (fault, index)``.

    Returns
    -------
    dict
        The job dict.

    Raises
    ------
    _NotNative
        If the feature uses the Python build. ``str(exc)`` is the setting name.
    """
    from ..features._geological_feature import GeologicalFeature
    from ..features._unconformity_feature import UnconformityFeature

    if (
        not isinstance(feature, GeologicalFeature)
        or isinstance(feature, UnconformityFeature)
        or getattr(feature, "builder", None) is None
    ):
        raise _NotNative("feature type")
    saved: list = []
    try:
        return _job(
            feature.builder,
            feature,
            state,
            _Index(state, pending),
            {"feature": int(index)},
            str(feature.name),
            True,
            saved,
        )
    finally:
        # The job holds its own rows. A later Python evaluation of this builder
        # (for example the domain grid of the next feature) must start clean.
        _undo(saved)


def make_fault_jobs(
    fault: object,
    state: _State | None,
    index: int,
    pending: Mapping[int, tuple] | None = None,
) -> tuple[dict, list]:
    """Make the fault shell and the 3 jobs of one fault.

    Parameters
    ----------
    fault : FaultSegment
        The fault to build.
    state : _State or None
        The last native state.
    index : int
        The native fault index of the fault.
    pending : mapping, optional
        The other faults that the same call builds: ``id(fault) -> (fault, index)``.

    Returns
    -------
    tuple
        The fault dict (with ``"frame": None`` and ``"index"``) and the jobs of
        the coordinates 0, 1 and 2.

    Raises
    ------
    _NotNative
        If the fault uses the Python build. ``str(exc)`` is the setting name.
    """
    from ..features.builders._fault_builder import FaultBuilder

    builder = getattr(fault, "builder", None)
    if not isinstance(builder, FaultBuilder):
        raise _NotNative("feature type")
    if len(builder.builders[2].data) == 0:
        raise _NotNative("fault frame")
    known = _Index(state, {**(pending or {}), id(fault): (fault, int(index))})
    saved: list = []
    try:
        for c in range(3):
            _guard(fault[c].regions, None)
            # ``_job`` sets this too, but the shell below reads the cutters first.
            fault[c].faults = builder.builders[c].faults
        try:
            shell = _fault_spec(fault, _IndexBuild(known), frame=False)
        except _Unsupported as error:
            raise _NotNative(
                "fault profile" if str(error) == "profile" else "fault frame"
            ) from error
        except _ERRORS as error:
            raise _NotNative("fault frame") from error
        shell["index"] = int(index)
        jobs = [
            _job(
                builder.builders[c],
                fault[c],
                state,
                known,
                {"fault": int(index), "coordinate": c},
                str(builder.builders[c].name),
                False,
                saved,
            )
            for c in range(3)
        ]
    finally:
        # The job holds its own rows. A later Python evaluation of this builder
        # (for example the domain grid of the next feature) must start clean.
        _undo(saved)
    return shell, jobs


def make_frame_jobs(frame: object, state: _State | None, indices: list) -> list[dict]:
    """Make the 3 jobs of a structural frame (D7).

    Member 0 can be a mesh job (with a fold for a folded frame). Members 1 and 2
    have the orthogonal rows of member 0 (and of each other).

    Parameters
    ----------
    frame : StructuralFrame
        The frame to build.
    state : _State or None
        The last native state.
    indices : list of int
        The native feature index of each member.

    Returns
    -------
    list of dict
        The jobs of the members 0, 1 and 2.

    Raises
    ------
    _NotNative
        If the frame uses the Python build. ``str(exc)`` is the setting name.
    """
    from ..features.builders._structural_frame_builder import StructuralFrameBuilder

    builder = getattr(frame, "builder", None)
    if not isinstance(builder, StructuralFrameBuilder):
        raise _NotNative("feature type")
    # Not ``frame[c]``: member 2 can be an analytic cross product with no builder.
    members = [b.feature for b in builder.builders]
    known = _Index(state, None, {id(m): int(i) for m, i in zip(members, indices)})
    saved: list = []
    try:
        return [
            _job(
                builder.builders[c],
                members[c],
                state,
                known,
                {"feature": int(indices[c])},
                str(builder.builders[c].name),
                True,
                saved,
                True,
            )
            for c in range(3)
        ]
    finally:
        _undo(saved)


def _equality_rows(builder: object) -> None:
    """Keep the equality rows of the solve in ``interpolator._native_equality``."""
    interpolator = builder.interpolator
    for host, region, scale in builder._equality_constraints.values():
        try:
            nodes = interpolator.support.nodes
            world = interpolator.local_to_world_points(nodes)
            idc = np.flatnonzero(np.asarray(region(world), dtype=bool))
            values = np.asarray(host.evaluate_value(world[idc]), dtype=float)
            ok = np.isfinite(values)
            interpolator._native_equality[f"{host.name}_equality"] = (
                nodes[idc[ok]],
                values[ok] * scale,
                EQUALITY_WEIGHT,
            )
        except (AttributeError, TypeError, ValueError, RuntimeError) as error:
            logger.warning("native build: no equality rows for %s: %s", host.name, error)


def write_back(builder: object, report: dict) -> None:
    """Write the result of one native job to the builder and its interpolator (D7).

    Parameters
    ----------
    builder : GeologicalFeatureBuilder
        The builder that made the job.
    report : dict
        The report dict of the job.
    """
    interpolator = builder.interpolator
    # A job with restored data (a fold) has the rows in the interpolator already.
    # A builder with no data has only the row of a frame member job: do not keep it.
    keep = not report.get("data_restored") and len(builder.data) > 0
    for family, rows in (report["data"] if keep else {}).items():
        if len(rows) > 0:
            interpolator.data[family] = rows
    values = np.asarray(report["values"], dtype=float)
    values.flags.writeable = False  # read only, as 009 OP4
    interpolator.c = values
    interpolator.up_to_date = True
    # The Python build leaves the solver of the build arguments on the interpolator.
    if builder.build_arguments.get("solver") is not None:
        interpolator.solver = builder.build_arguments["solver"]
    # A change of one weight does not mark the interpolator (see ``_stale``).
    interpolator._native_weights = dict(getattr(interpolator, "interpolation_weights", {}))
    builder.data_added = True
    builder._up_to_date = True
    interpolator.latest_native_report = {
        key: report[key]
        for key in ("converged", "iterations", "residual", "warm_start", "warnings")
    }
    interpolator.latest_solve_timing = {
        "solver": "native-build",
        "total": report["seconds"],
        "iterations": report["iterations"],
        "warm_start": report["warm_start"],
        "up_to_date": report["converged"],
    }
    # shortcut: the report has one count for each kind, so a builder with several
    # entries of one kind gets the count under the name of the first entry.
    excluded = report.get("excluded", {})
    for key in [k for k in builder.excluded_rows if k.endswith(("_orthogonal", "_equality"))]:
        del builder.excluded_rows[key]
    if excluded.get("orthogonal") and builder._orthogonal_features:
        reference = next(iter(builder._orthogonal_features.values()))[0]
        builder.excluded_rows.setdefault(f"{reference.name}_orthogonal", {})[
            "invalid_reference_direction"
        ] = int(excluded["orthogonal"])
    if excluded.get("equality") and builder._equality_constraints:
        host = next(iter(builder._equality_constraints.values()))[0]
        builder.excluded_rows.setdefault(f"{host.name}_equality", {})["invalid_reference_value"] = (
            int(excluded["equality"])
        )
    for warning in report.get("warnings", []):
        logger.warning("native build: %s", warning)
    # The caller keeps the equality rows (``_equality_rows``) after ``adopt``:
    # the host fault must be in the native state before it is evaluated.


def _members(feature: object) -> list:
    """Return the member builders of a feature (3 for a fault or a frame)."""
    builder = getattr(feature, "builder", None)
    if builder is None:
        return []
    return list(builder.builders) if hasattr(builder, "builders") else [builder]


def _member_stale(builder: object) -> bool:
    """Return True if a builder, its interpolator or its weights changed."""
    interpolator = getattr(builder, "interpolator", None)
    weights = getattr(interpolator, "interpolation_weights", {})
    return (
        not getattr(builder, "_up_to_date", True)
        or not getattr(interpolator, "up_to_date", True)
        # shortcut: a weight change marks only this feature, not its dependants (the Python build
        # does the same: up_to_date only re-solves the changed builder).
        or getattr(interpolator, "_native_weights", weights) != weights
    )


def _stale(feature: object) -> bool:
    """Return True if one member builder of a feature must be built again."""
    return any(_member_stale(m) for m in _members(feature))


class _Batch:
    """The jobs that wait for one call of ``build_features``."""

    def __init__(self, model: object, callback: object) -> None:
        self.model = model
        self.callback = callback
        self.clear()

    def clear(self) -> None:
        """Forget the jobs, the new indices and the built entries."""
        self.jobs: list = []
        self.faults: list = []
        self.pending: dict = {}
        self.builders: dict = {}
        self.built: list = []
        self.weight = 0
        self.new_faults = 0
        self.new_features = 0

    def _flush_for_fold(self, builder: object) -> None:
        """Build the waiting jobs before Python prepares a fold job (OP3)."""
        from ..features.builders._folded_feature_builder import FoldedFeatureBuilder

        if isinstance(builder, FoldedFeatureBuilder):
            self.flush()

    def add_frame(self, frame: object) -> None:
        """Make the 3 jobs of a structural frame, or raise ``_NotNative``."""
        builders = getattr(getattr(frame, "builder", None), "builders", None) or [None]
        self._flush_for_fold(builders[0])
        members = [getattr(b, "feature", None) for b in builders[:3]]
        for _ in range(2):
            state = self.model._native
            count = state.native.feature_count if state is not None else 0
            indices, new = [], 0
            for member in members:
                entry = state.features.get(id(member)) if state is not None else None
                if entry is not None and entry.index is not None:
                    indices.append(entry.index)
                else:
                    indices.append(count + self.new_features + new)
                    new += 1
            jobs = make_frame_jobs(frame, state, indices)
            # As in ``add_feature``: a region can take a slot while the jobs are made.
            grown = self.model._native
            if (grown.native.feature_count if grown is not None else 0) == count:
                break
        self.new_features += new
        self.jobs.extend(jobs)
        for member, index, job in zip(members, indices, jobs):
            self.builders[("feature", index)] = member.builder
            self.built.append((member, index, job["feature"]))
        self.weight += 3

    def add_feature(self, feature: object) -> None:
        """Make the job of a foliation, or raise ``_NotNative``."""
        self._flush_for_fold(getattr(feature, "builder", None))
        state = self.model._native
        entry = state.features.get(id(feature)) if state is not None else None
        if entry is not None and entry.index is not None:
            index = entry.index
        else:
            index = (state.native.feature_count if state is not None else 0) + self.new_features
        job = make_job(feature, state, index, self.pending)
        # make_job can evaluate a region feature, and that copies the feature to the
        # native model and takes the slot: take the next free one.
        grown = self.model._native
        if (entry is None or entry.index is None) and grown is not None:
            index = max(index, grown.native.feature_count + self.new_features)
            job["target"]["feature"] = index
        if entry is None or entry.index is None:
            self.new_features += 1
        self.jobs.append(job)
        self.builders[("feature", index)] = feature.builder
        self.built.append((feature, index, job["feature"]))
        self.weight += 1

    def add_fault(self, fault: object) -> None:
        """Make the fault shell and the 3 jobs of a fault, or raise ``_NotNative``."""
        state = self.model._native
        entry = state.faults.get(id(fault)) if state is not None else None
        if entry is not None and entry.index is not None:
            index = entry.index
        else:
            index = (len(state.fault_list) if state is not None else 0) + self.new_faults
        shell, jobs = make_fault_jobs(fault, state, index, self.pending)
        if entry is None or entry.index is None:
            self.new_faults += 1
        self.faults.append(shell)
        self.jobs.extend(jobs)
        for c in range(3):
            self.builders[("fault", index, c)] = fault.builder.builders[c]
        self.pending[id(fault)] = (fault, index)
        self.built.append((fault, index, shell))
        self.weight += 3

    def flush(self) -> None:
        """Run ``build_features`` once, write the results back and adopt the new model."""
        if not self.jobs:
            return
        from ...utils import _fault_block as fb

        model = self.model
        state = model._native
        native = (
            state.native if state is not None else _native_model._make_native(model, fb, {}, {})
        )
        native, reports = native.build_features(self.jobs, self.faults, native_threads())
        restored = {tuple(job["target"].values()): job["data_restored"] for job in self.jobs}
        written = []
        for report in reports:
            target = report["target"]
            key = (
                ("fault", target["fault"], target["coordinate"])
                if "fault" in target
                else ("feature", target["feature"])
            )
            written.append(self.builders[key])
            if restored[tuple(target.values())]:
                report = {**report, "data_restored": True}
            write_back(self.builders[key], report)
        _native_model.adopt(model, native, self.built)
        for builder in written:
            if builder._equality_constraints:
                _equality_rows(builder)
        if callable(self.callback):
            self.callback(self.weight)
        self.clear()


def _python_build(model: object, feature: object, batch: _Batch, setting: str) -> None:
    """Build one feature with the Python build and copy it to the native model."""
    log_python_build(str(feature.name), setting)
    batch.flush()
    feature.builder.up_to_date()
    _native_model._sync(model, [feature])
    if callable(batch.callback):
        batch.callback(3 if hasattr(feature.builder, "builders") else 1)


def _fault_changed(model: object, feature: object) -> bool:
    """Return True if a fault has a new displacement or profile since the last state.

    The native spec of the fault is old then. Build the fault again, so that the
    features it cuts use the new spec (a fresh build gives the same result).
    """
    from ..features.fault._fault_segment import FaultSegment

    state = model._native
    entry = state.faults.get(id(feature)) if state is not None else None
    return (
        isinstance(feature, FaultSegment)
        and entry is not None
        and entry.index is not None
        and entry.revision != revision_of(fault_objects(feature))
    )


def _walk(model: object, features: list, batch: _Batch) -> None:
    """Make the jobs in the order of the features and run them (D9 steps 5 to 7)."""
    from ..features import StructuralFrame
    from ..features.fault._fault_segment import FaultSegment

    for feature in features:
        if getattr(feature, "builder", None) is None:
            continue
        if not _stale(feature) and not _fault_changed(model, feature):
            feature.builder.up_to_date(callback=batch.callback)
            continue
        if isinstance(feature, FaultSegment):
            make = batch.add_fault
        elif isinstance(feature, StructuralFrame):
            make = batch.add_frame
        else:
            make = batch.add_feature
        try:
            try:
                make(feature)
            except _NotNative as error:
                if not (str(error).startswith("dependency") and batch.jobs):
                    raise
                # The parent may be in the jobs that wait. Run them and try again.
                batch.flush()
                make(feature)
        except _NotNative as error:
            _python_build(model, feature, batch, str(error))
    batch.flush()


def build(model: object, features: list, callback: object = None) -> None:
    """Build the stale features of a model with the native build (D9).

    Parameters
    ----------
    model : GeologicalModel
        The model. The caller holds ``model._native_lock``.
    features : list
        The features of the model, in dependency order.
    callback : callable, optional
        Called with the number of built builders after each feature.

    Raises
    ------
    Exception
        The exception of a failed build, after the last complete state is
        restored (FR-009).
    """
    stale = [f for f in features if _stale(f)]
    saved = [
        (m, m.interpolator.c) for f in stale for m in _members(f) if hasattr(m, "interpolator")
    ]
    native = model._native
    try:
        _walk(model, features, _Batch(model, callback))
    except BaseException:
        model._native = native
        undo = getattr(model, "_stale_undo", {})
        for m, c in saved:
            m.interpolator.c = c
            if id(m) in undo:
                # A source change marked it. Evaluation keeps the old state. The next
                # update marks it again, as the sources stay unrecorded.
                m._up_to_date = True
                if hasattr(m, "_interpolator"):
                    m._interpolator.up_to_date = True
            else:
                m.set_not_up_to_date(model)
        raise
