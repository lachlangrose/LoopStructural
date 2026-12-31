"""Type stub of the module `loop_model_core`: the engine model and its errors."""

import os
from collections.abc import Mapping, Sequence
from typing import (
    Any,
    Callable,
    Literal,
    NoReturn,
)

import numpy as np
import numpy.typing as npt
from typing_extensions import TypeAlias

ENGINE_VERSION: int
RECIPE_VERSION: int
FAULT_KERNEL_VERSION: int

def _check_table_columns(names: list[str]) -> None: ...
def _engine_error_for_test(kind: str) -> NoReturn: ...
def _panic_for_test() -> NoReturn: ...

class FaultChain:
    """A set of faults. It is read only after it is made."""

    def __init__(self, spec: Mapping[str, Any]) -> None: ...
    def restore(self, *args: object, **kwargs: object) -> object: ...
    def frame_value(self, *args: object, **kwargs: object) -> object: ...
    def feature_gradient(self, *args: object, **kwargs: object) -> object: ...

class GridField:
    """A field on a grid. It is read only after it is made."""

    def __init__(self, spec: Mapping[str, Any]) -> None: ...
    def values(self, *args: object, **kwargs: object) -> object: ...
    def gradients(self, *args: object, **kwargs: object) -> object: ...

PathLike: TypeAlias = str | os.PathLike[str]
Points = npt.ArrayLike
Nodes: TypeAlias = tuple[int, int, int]

class EngineError(Exception):
    """The base class of the errors of the engine."""

class RecipeError(EngineError): ...
class RecipeVersionError(EngineError): ...
class NoCallbackError(EngineError): ...
class CallbackError(EngineError): ...
class UnknownFeatureError(EngineError): ...
class DataError(EngineError): ...
class EditError(EngineError): ...
class InUseError(EngineError): ...
class InstructionsError(EngineError): ...
class UnsupportedEventsError(EngineError): ...
class NoConvergenceError(EngineError): ...
class PendingEditsError(EngineError): ...
class BlockedError(EngineError): ...
class CoreError(EngineError): ...
class BuildError(EngineError): ...
class CancelledError(EngineError): ...
class EnginePanicError(EngineError): ...

class Model:
    """One engine model that Python edits, updates and evaluates.

    Make a model with `Model.from_file`, `Model.from_text` or `Model.from_dict`.
    `Model()` raises `TypeError`. A model cannot be copied or pickled. Save it with
    `Model.save` and load the file with `Model.from_file`.
    """

    def __init__(self, *args: object, **kwargs: object) -> None: ...
    @classmethod
    def from_file(cls, path: PathLike, *, solved_fields: bool = True, threads: int = 1) -> Model:
        """Make a model from a recipe file.

        Parameters
        ----------
        path : str or os.PathLike
            The recipe file. A `.json` suffix means JSON, any other suffix YAML.
        solved_fields : bool
            Read the solved fields from the fields file next to the recipe, if it exists.
        threads : int
            The number of threads of the engine.

        Returns
        -------
        Model
            The new model.
        """

    @classmethod
    def from_text(
        cls,
        text: str,
        *,
        format: Literal["yaml", "json"] = "yaml",
        base: PathLike | None = None,
        threads: int = 1,
    ) -> Model:
        """Make a model from recipe text.

        Parameters
        ----------
        text : str
            The recipe text.
        format : {"yaml", "json"}
            The format of the text. Another value raises `ValueError`.
        base : str or os.PathLike, optional
            The folder for relative data paths. Default: the current folder.
        threads : int
            The number of threads of the engine.

        Returns
        -------
        Model
            The new model.
        """

    @classmethod
    def from_dict(
        cls,
        recipe: Mapping[str, Any],
        *,
        base: PathLike | None = None,
        threads: int = 1,
    ) -> Model:
        """Make a model from a recipe mapping.

        Parameters
        ----------
        recipe : mapping
            The recipe in the form of version 3.
        base : str or os.PathLike, optional
            The folder for relative data paths. Default: the current folder.
        threads : int
            The number of threads of the engine.

        Returns
        -------
        Model
            The new model.
        """

    def update(self, progress: Callable[[dict[str, Any]], Any] | None = None) -> dict[str, Any]:
        """Build the stale features.

        Parameters
        ----------
        progress : callable, optional
            Called with a dict `{"feature", "stage", "index", "seconds"}` at the start
            and the end of each solve. `stage` is `"start"` or `"end"`. If it raises an
            exception before the end of the last solve, the update stops, keeps the pending
            edits and raises this exception. If it raises at the end of the last solve,
            the update is committed: `update` returns the report and adds a warning
            to `report["warnings"]`. Only `progress()` and `cancel()` can be called from
            this function. Any other member of the model raises `RuntimeError`.

        Returns
        -------
        dict
            The report of the update.
        """

    def progress(self) -> dict[str, Any]:
        """Return the state of the running update. It does not wait for the model lock.

        Returns
        -------
        dict
            `{"running": bool, "feature": str or None, "started": int, "finished": int}`.
        """

    def cancel(self) -> None:
        """Ask the running update to stop. It also stops in the middle of a solve.

        `update` then raises `CancelledError`, and the model keeps the pending edits.
        """

    def edit(self, kind: str, **args: object) -> dict[str, str]:
        """Edit the model.

        Parameters
        ----------
        kind : str
            The snake_case name of the edit kind.
        **args
            The arguments of the kind. Recipe-shaped values are mappings in the form of
            recipe version 3. Data rows are a mapping of column names to arrays, or a
            pandas table. Give them as `add` for the kind `data`, and as `data` for
            `add_feature` and for a history `insert`.

        Returns
        -------
        dict
            The effect of the edit on each feature, `"new_solve"` or `"extent_only"`,
            in impact order.
        """

    def evaluate(self, feature: str, points: Points) -> npt.NDArray[np.float64]:
        """Evaluate a feature.

        Parameters
        ----------
        feature : str
            The name of the feature.
        points : array_like, shape (N, 3)
            World coordinates.

        Returns
        -------
        numpy.ndarray, shape (N,)
            The values. NaN outside the feature.
        """

    def gradients(self, feature: str, points: Points) -> npt.NDArray[np.float64]:
        """Evaluate the gradients of a feature.

        Parameters
        ----------
        feature : str
            The name of the feature.
        points : array_like, shape (N, 3)
            World coordinates.

        Returns
        -------
        numpy.ndarray, shape (N, 3)
            The gradients.
        """

    def unit_ids(self, points: Points) -> npt.NDArray[np.int64]:
        """Return the unit ids.

        Parameters
        ----------
        points : array_like, shape (N, 3)
            World coordinates.

        Returns
        -------
        numpy.ndarray, shape (N,)
            The unit id at each point.
        """

    def displacement(self, points: Points, fault: str | None = None) -> npt.NDArray[np.float64]:
        """Return the fault displacement.

        Parameters
        ----------
        points : array_like, shape (N, 3)
            World coordinates.
        fault : str, optional
            One fault. Default: the sum over all faults.

        Returns
        -------
        numpy.ndarray, shape (N,)
            The displacement in model units.
        """

    def save(self, path: PathLike, *, fields: bool = True) -> None:
        """Save the recipe and its data.

        Parameters
        ----------
        path : str or os.PathLike
            The new recipe file.
        fields : bool
            Also save the solved fields.
        """

    @staticmethod
    def import_orientations(
        table: Mapping[str, Any], *, vector_type: str = "gradient"
    ) -> dict[str, list[Any]]:
        """Import strike, dip, polarity and old vector columns of a table.

        Each row gets the columns `vx`, `vy`, `vz` and `vector_type`. The columns
        `strike`, `dip` and `polarity` are not in the result.

        Parameters
        ----------
        table : mapping
            A mapping of column names to sequences, or a pandas table.
        vector_type : str
            The type of the vectors of the rows that have a strike and a dip:
            `"normal"`, `"gradient"` or `"tangent"`.

        Returns
        -------
        dict
            The table in the form of version 3. Each column is a list.

        Raises
        ------
        ValueError
            If `vector_type` is not known.
        DataError
            If a row is not valid. The text names the row.
        """

    def export_orientations(
        self, *, feature: str | None = None, unit: str | None = None
    ) -> dict[str, list[Any]]:
        """Export a table of the model with the columns `strike` and `dip` added.

        A row of type `tangent` has no strike and dip. The function warns about these rows.

        Parameters
        ----------
        feature : str, optional
            The feature whose table is exported.
        unit : str, optional
            The unit whose table is exported. Give no more than one of `feature` and `unit`.
            Default: the table of the model.

        Returns
        -------
        dict
            The table with `strike` and `dip` at the end. Each column is a list.

        Raises
        ------
        ValueError
            If both `feature` and `unit` are given.
        RecipeError
            If the model has no table for the target.
        DataError
            If a row is not valid.
        """

    @property
    def recipe(self) -> dict[str, Any]:
        """The recipe of the model. Each read gives a new copy."""

    @property
    def history(self) -> list[dict[str, Any]]:
        """The history of the model, in the form of the recipe."""

    @property
    def stale(self) -> list[str]:
        """The names of the stale features."""

    def revision(self, feature: str) -> int:
        """Return the revision of a feature.

        Parameters
        ----------
        feature : str
            The name of the feature. An unknown name raises `UnknownFeatureError`.

        Returns
        -------
        int
            The revision.
        """

    def boundary_values(self, group: str) -> list[float]:
        """Return the boundary values of a stratigraphic group.

        Parameters
        ----------
        group : str
            The name of the group.

        Returns
        -------
        list of float
            The boundary values.
        """

    def isosurfaces(
        self,
        feature: str,
        values: None | int | Sequence[float] = None,
        *,
        nodes: Nodes | None = None,
    ) -> dict[str, Any]:
        """Make the isosurfaces of a feature.

        Parameters
        ----------
        feature : str
            The name of the feature.
        values : None, int or sequence of float
            `None`: one surface at the mean. An int: that number of values. A sequence:
            these values.
        nodes : tuple of int, optional
            The node counts of the surface grid. Default: the box `nsteps`.

        Returns
        -------
        dict
            `{"surfaces": [...], "skipped": [...], "stale": [...]}`. Each surface is a
            dict with `name`, `vertices` (V, 3), `triangles` (T, 3), `data`,
            `association` and `value_maps`.
        """

    def stratigraphic_surfaces(
        self,
        units: Sequence[str] | None = None,
        *,
        tops: bool = False,
        nodes: Nodes | None = None,
    ) -> dict[str, Any]:
        """Make the stratigraphic surfaces.

        Parameters
        ----------
        units : sequence of str, optional
            Only these units. Default: all units.
        tops : bool
            Make the top of each unit, not the base.
        nodes : tuple of int, optional
            The node counts of the surface grid. Default: the box `nsteps`.

        Returns
        -------
        dict
            The same form as `isosurfaces`.
        """

    def fault_surfaces(
        self,
        faults: Sequence[str] | None = None,
        *,
        nodes: Nodes | None = None,
    ) -> dict[str, Any]:
        """Make the fault surfaces.

        Parameters
        ----------
        faults : sequence of str, optional
            Only these faults. Default: all faults.
        nodes : tuple of int, optional
            The node counts of the surface grid. Default: the box `nsteps`.

        Returns
        -------
        dict
            The same form as `isosurfaces`.
        """

    def block_model(
        self,
        *,
        cells: tuple[int, int, int] | None = None,
        features: Sequence[str] = (),
        displacement: bool = False,
    ) -> dict[str, Any]:
        """Make a block model.

        Parameters
        ----------
        cells : tuple of int, optional
            The cell counts. Default: the box `nsteps` minus 1 on each axis.
        features : sequence of str
            The features whose values each cell gets.
        displacement : bool
            Add the total fault displacement.

        Returns
        -------
        dict
            `name`, `origin`, `cell_sizes`, `cells`, `frame_origin` and `rotation`
            (`None` for the world frame), `data` (flat arrays, x fastest), `association`,
            `value_maps`, `skipped` and `stale`.
        """

    def __copy__(self) -> NoReturn: ...
    def __deepcopy__(self, memo: object) -> NoReturn: ...
    def __reduce__(self) -> NoReturn: ...
    def __reduce_ex__(self, protocol: object) -> NoReturn: ...
