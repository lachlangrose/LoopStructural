"""Write the reference events, relationships and prepared data for the Rust tests.

For each case of ``tests/model_golden/cases`` this script loads the recipe with
Python, writes the model back as a recipe (no build) and writes
``<case>.json`` in ``packages/loop_model_core/tests/data/recipe_model``.
The events and the relationships come from the written recipe. The prepared
data comes from the data rows of the case recipe.

Run it from the repository root:
``python tests/native/make_recipe_model_fixtures.py``
"""

from __future__ import annotations

import json
import math
import pathlib
import sys

import pandas as pd

from LoopStructural.modelling.core._recipe_io import read_recipe_file
from LoopStructural.modelling.core.geological_model import GeologicalModel
from LoopStructural.utils.helper import all_heading

ROOT = pathlib.Path(__file__).resolve().parents[2]
CASES = ROOT / "tests" / "model_golden" / "cases"
OUT = ROOT / "packages" / "loop_model_core" / "tests" / "data" / "recipe_model"
NAMES = sorted(p.name for p in CASES.iterdir() if (p / "recipe.yaml").is_file())

_KINDS = {
    "foliation": "Foliation",
    "fault": "Fault",
    "domain_fault": "DomainFault",
    "fold_frame": "FoldFrame",
    "folded_foliation": "FoldedFoliation",
    "folded_fold_frame": "FoldedFoldFrame",
}
# The numeric columns of the prepared data. Other columns are not numbers in Rust.
_COLUMNS = [name for name in all_heading() if name != "feature_name"]


def _event(
    name: str,
    kind: str,
    value: float | None = None,
    contact: str | None = None,
    frame_block: bool = False,
) -> dict:
    """Make one event item.

    Parameters
    ----------
    name : str
        Feature name. For an unconformity, the name of the base feature.
    kind : str
        Event kind.
    value : float, optional
        Value of an unconformity.
    contact : str, optional
        Contact type of an unconformity.
    frame_block : bool, optional
        True if the feature has a ``frame`` block.

    Returns
    -------
    dict
        The event.
    """
    return {
        "name": name,
        "kind": kind,
        "value": value,
        "contact": contact,
        "frame_block": frame_block,
    }


def _events(section: dict) -> list[dict]:
    """Return the events of a recipe.

    Parameters
    ----------
    section : dict
        The ``model`` section of the recipe.

    Returns
    -------
    list of dict
        One event for each feature, then one for each distinct unconformity.
    """
    events = [
        _event(e["name"], _KINDS[e["kind"]], frame_block=e.get("frame") is not None)
        for e in section["features"]
    ]
    contacts: dict[tuple, str | None] = {}
    for u in section["unconformities"]:
        contacts.setdefault((u["feature"], u["value"]), u["type"])
    for e in section["features"]:
        for cut in e["cut_by"]:
            contacts.setdefault((cut["feature"], cut["value"]), None)
    events.extend(
        _event(name, "Unconformity", value, contact) for (name, value), contact in contacts.items()
    )
    return events


def _relationships(section: dict) -> list[dict]:
    """Return the relationships of a recipe.

    Parameters
    ----------
    section : dict
        The ``model`` section of the recipe.

    Returns
    -------
    list of dict
        The relationships.
    """
    out = []
    for e in section["features"]:
        target = e["name"]
        out.extend({"type": "FaultActs", "target": target, "fault": f} for f in e["faults"])
        out.extend({"type": "Abut", "target": target, "entry": a} for a in e.get("abuts", []))
        out.extend({"type": "Splay", "target": target, "host": h} for h in e.get("splays", []))
        fold = e.get("fold")
        frame = fold["fold_frame"] if fold else e.get("fold_frame")
        if frame is not None:
            out.append({"type": "Folds", "target": target, "frame": frame})
        out.extend({"type": "Cut", "target": target, "entry": c} for c in e["cut_by"])
        out.extend({"type": "Region", "target": target, "entry": r} for r in e["regions"])
    out.extend(
        {
            "type": "UnconformityBase",
            "feature": u["feature"],
            "value": u["value"],
            "kind": u["type"],
        }
        for u in section["unconformities"]
    )
    return out


def _rows(source: dict, folder: pathlib.Path) -> pd.DataFrame:
    """Read a data source of a recipe.

    Parameters
    ----------
    source : dict
        The data source.
    folder : pathlib.Path
        The folder for a relative path.

    Returns
    -------
    pandas.DataFrame
        The rows.
    """
    if source["kind"] == "inline":
        return pd.DataFrame(**source["dataframe"])
    return pd.read_csv(folder / source["path"], float_precision="round_trip")


def _number(value: float) -> float | str | None:
    """Change a number to its JSON form.

    Parameters
    ----------
    value : float
        The number.

    Returns
    -------
    float, str or None
        None for NaN, ``"inf"`` or ``"-inf"`` for infinity, else the number.
    """
    if math.isnan(value):
        return None
    if math.isinf(value):
        return "inf" if value > 0 else "-inf"
    return value


def _prepared(model: GeologicalModel, section: dict, folder: pathlib.Path) -> dict:
    """Return the prepared data of each feature.

    Parameters
    ----------
    model : GeologicalModel
        The model that prepares the data.
    section : dict
        The ``model`` section of the case recipe.
    folder : pathlib.Path
        The folder of the case.

    Returns
    -------
    dict
        For each feature, the row count and the numeric columns.
    """
    shared = section.get("data_source")
    table = _rows(shared, folder) if shared else pd.DataFrame()
    key = "feature_name" if "feature_name" in table else "type"
    out = {}
    for entry in section["features"]:
        name = entry["name"]
        if entry.get("data_source"):
            rows = _rows(entry["data_source"], folder)
        elif shared:
            rows = table.loc[table[key] == name]
        else:
            rows = table
        data = model.prepare_data(rows, include_feature_name=False)
        out[name] = {
            "rows": len(data),
            "columns": {
                column: [_number(v) for v in data[column].astype(float).tolist()]
                for column in _COLUMNS
            },
        }
    return out


def build(name: str) -> dict:
    """Make the reference data of one case.

    Parameters
    ----------
    name : str
        Name of the case folder.

    Returns
    -------
    dict
        The events, the relationships and the prepared data.
    """
    folder = CASES / name
    recipe = read_recipe_file(folder / "recipe.yaml")
    model = GeologicalModel.from_recipe_dict(recipe, base_path=folder)
    section = model.to_recipe_dict()["model"]
    return {
        "events": _events(section),
        "relationships": _relationships(section),
        "prepared": _prepared(model, recipe["model"], folder),
    }


def main(out: pathlib.Path = OUT) -> int:
    """Write one JSON file for each case.

    Parameters
    ----------
    out : pathlib.Path, optional
        The output folder.

    Returns
    -------
    int
        0 when the files are written.
    """
    out.mkdir(parents=True, exist_ok=True)
    for name in NAMES:
        text = json.dumps(build(name), allow_nan=False, separators=(",", ":"))
        (out / f"{name}.json").write_text(text + "\n", encoding="utf-8")
    print(f"wrote {len(NAMES)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
