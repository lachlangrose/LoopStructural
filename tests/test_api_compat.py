"""Check that the 1.x ``GeologicalModel`` API is kept or listed as removed."""

import json
import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
API_FILE = ROOT / "tests" / "data" / "geological_model_api_1x.json"
ROADMAP = ROOT / "ROADMAP.md"


def removed_in_2_0(text):
    """Return the names listed in the "Removed in 2.0" section.

    Parameters
    ----------
    text : str
        Content of ``ROADMAP.md``.

    Returns
    -------
    set of str
        Words found in the section body. The section ends at the next
        heading of the same or a higher level.
    """
    match = re.search(
        r"^(#+)[ \t]*Removed in 2\.0[^\n]*\n(.*?)(?=^#{1,%d}[ \t]|\Z)" % 6,
        text,
        re.S | re.M,
    )
    if not match:
        return set()
    level = len(match.group(1))
    body = match.group(2)
    # Cut the body at the next heading of the same or a higher level.
    cut = re.search(r"^#{1,%d}[ \t]" % level, body, re.M)
    if cut:
        body = body[: cut.start()]
    return set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", body))


def missing_names(names, roadmap_text, cls):
    """Return the names that are neither on ``cls`` nor listed as removed."""
    removed = removed_in_2_0(roadmap_text)
    return [n for n in names if not hasattr(cls, n) and n not in removed]


def load_names(path=API_FILE):
    """Read the 1.x name list from the JSON file."""
    return json.loads(Path(path).read_text())["names"]


def test_1x_api_kept_or_listed_as_removed():
    from LoopStructural import GeologicalModel

    roadmap = ROADMAP.read_text() if ROADMAP.exists() else ""
    missing = missing_names(load_names(), roadmap, GeologicalModel)
    assert not missing, (
        "1.x names missing from GeologicalModel and not in the "
        "'Removed in 2.0' section of ROADMAP.md: %s" % missing
    )


def test_missing_name_is_detected(tmp_path):
    """A name that is absent and not listed must be reported."""
    from LoopStructural import GeologicalModel

    assert missing_names(["no_such_name_xyz"], "", GeologicalModel) == ["no_such_name_xyz"]
    text = "## Removed in 2.0\n\n- `no_such_name_xyz`\n\n## Other\n"
    assert missing_names(["no_such_name_xyz"], text, GeologicalModel) == []


@pytest.mark.parametrize("name", load_names())
def test_name_access_warns_only_with_deprecation(name):
    """Access to a kept name may warn, but only with DeprecationWarning."""
    import warnings

    from LoopStructural import GeologicalModel

    if not hasattr(GeologicalModel, name):
        pytest.skip("listed as removed")
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        try:
            getattr(GeologicalModel, name)
        except DeprecationWarning:
            pass
