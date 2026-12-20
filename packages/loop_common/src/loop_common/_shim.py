"""Support for the old ``loop_common`` import paths."""

import importlib
import sys
import warnings


def deprecated_module(old: str, new: str) -> None:
    """Make the module ``old`` an alias of the module ``new``.

    Import ``new``, warn that ``old`` is moved, and copy the names
    of ``new`` into ``sys.modules[old]``.

    Parameters
    ----------
    old : str
        Dotted name of the old module.
    new : str
        Dotted name of the new module.
    """
    warnings.warn(
        f"{old} moved to {new}; the old path is removed in 3.0",
        DeprecationWarning,
        stacklevel=3,
    )
    module = importlib.import_module(new)
    # Copy private names too: old code imports some of them.
    names = [n for n in vars(module) if not n.startswith("__")]
    target = sys.modules[old]
    for name in names:
        setattr(target, name, getattr(module, name))
    if "deprecated_module" not in names:
        vars(target).pop("deprecated_module", None)
    if hasattr(module, "__all__"):
        target.__all__ = list(module.__all__)
