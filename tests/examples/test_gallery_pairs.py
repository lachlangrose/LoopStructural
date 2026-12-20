"""Check that every v1 gallery example has a v2 twin or a list line (SC-003, SC-006, SC-007, D13)."""

from __future__ import annotations

import ast
import re
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[2]
V1 = REPO / "examples" / "v1"
V2 = REPO / "examples" / "v2"
README = V2 / "README.rst"
CONF = REPO / "docs" / "source" / "conf.py"
HTML = REPO / "docs" / "build" / "html"

NO_TWIN_HEADING = "Examples with no v2 twin"
LIST_LINE = re.compile(r"^- ``(?P<path>[^`]+)``:\s*(?P<reason>.+)$")


def v1_examples() -> list[str]:
    """Return the relative paths of the v1 examples, for example ``1_basic/plot_1_x.py``."""
    return sorted(p.relative_to(V1).as_posix() for p in V1.glob("*/plot_*.py"))


def no_twin_entries() -> list[str]:
    """Return the paths in the "Examples with no v2 twin" section of the v2 README.

    Only this section is read. Other sections, such as "Differences from v1",
    have lines of the same form that are not no-twin entries.
    """
    entries: list[str] = []
    in_section = False
    lines = README.read_text(encoding="utf-8").splitlines()
    for number, line in enumerate(lines):
        next_line = lines[number + 1] if number + 1 < len(lines) else ""
        if next_line and set(next_line) <= set("-=~") and len(next_line) >= 3:
            in_section = line.strip() == NO_TWIN_HEADING
            continue
        if not in_section:
            continue
        match = LIST_LINE.match(line)
        if match:
            entries.append(match.group("path"))
    return entries


def gallery_pairs() -> list[tuple[str, str]]:
    """Return the (examples_dir, gallery_dir) pairs of ``sphinx_gallery_conf`` in conf.py.

    The file is parsed with ``ast``, so Sphinx is not imported.
    """
    tree = ast.parse(CONF.read_text(encoding="utf-8"))
    for node in ast.walk(tree):
        if not isinstance(node, ast.Assign):
            continue
        if not any(isinstance(t, ast.Name) and t.id == "sphinx_gallery_conf" for t in node.targets):
            continue
        conf = (
            ast.literal_eval(node.value) if _is_literal(node.value) else _literal_keys(node.value)
        )
        return list(zip(conf["examples_dirs"], conf["gallery_dirs"]))
    raise AssertionError("sphinx_gallery_conf is not in docs/source/conf.py")


def _is_literal(node: ast.AST) -> bool:
    """Return True if ``ast.literal_eval`` can read the node."""
    try:
        ast.literal_eval(node)
    except ValueError:
        return False
    return True


def _literal_keys(node: ast.AST) -> dict[str, list[str]]:
    """Read the literal values of a dict node and skip values that are not literals."""
    assert isinstance(node, ast.Dict)
    result: dict[str, list[str]] = {}
    for key, value in zip(node.keys, node.values):
        if isinstance(key, ast.Constant) and _is_literal(value):
            result[str(key.value)] = ast.literal_eval(value)
    return result


def test_each_v1_example_has_a_twin_or_a_list_line() -> None:
    """Each v1 example has a v2 twin or a line in the no-twin list (SC-003)."""
    listed = no_twin_entries()
    missing = [path for path in v1_examples() if not (V2 / path).exists() and path not in listed]
    assert not missing, (
        "These v1 examples have no v2 twin and no line under "
        f"'{NO_TWIN_HEADING}' in examples/v2/README.rst:\n  " + "\n  ".join(missing)
    )
    unknown = [path for path in listed if not (V1 / path).is_file()]
    assert not unknown, "These no-twin lines name a v1 file that does not exist:\n  " + "\n  ".join(
        unknown
    )
    both = [path for path in listed if (V2 / path).exists()]
    assert (
        not both
    ), "These files are in the no-twin list and also have a v2 file:\n  " + "\n  ".join(both)


def test_v1_gallery_keeps_the_old_folder() -> None:
    """The v1 examples build into ``_auto_examples``, the old folder (SC-006)."""
    pairs = [(a.rstrip("/"), g.rstrip("/")) for a, g in gallery_pairs()]
    assert (
        "../../examples/v1",
        "_auto_examples",
    ) in pairs, (
        f"examples_dirs and gallery_dirs in conf.py do not pair v1 with _auto_examples: {pairs}"
    )


@pytest.mark.docs_built
def test_old_pages_exist() -> None:
    """Each v1 example has its page in the old ``_auto_examples`` folder (SC-006)."""
    if not HTML.is_dir():
        pytest.skip("docs/build/html does not exist")
    missing = [
        f"_auto_examples/{Path(path).parent}/{Path(path).stem}.html"
        for path in v1_examples()
        if not (HTML / "_auto_examples" / Path(path).parent / f"{Path(path).stem}.html").is_file()
    ]
    assert not missing, "These v1 pages are not built:\n  " + "\n  ".join(missing)


@pytest.mark.docs_built
def test_twins_draw_the_same_number_of_figures() -> None:
    """A v2 twin makes as many figures as its v1 example (SC-007).

    The figures are counted with a direct glob in ``images/``. The thumbnails
    are in ``images/thumb/``, so the glob does not count them.
    """
    if not HTML.is_dir():
        pytest.skip("docs/build/html does not exist")
    differences: list[str] = []
    for path in v1_examples():
        if not (V2 / path).exists():
            continue
        category, stem = Path(path).parent.as_posix(), Path(path).stem
        pattern = f"sphx_glr_{stem}_*.png"
        old = len(list((HTML / "_auto_examples" / category / "images").glob(pattern)))
        new = len(list((HTML / "_auto_examples_v2" / category / "images").glob(pattern)))
        if old != new:
            differences.append(f"{path}: v1 has {old} figures, v2 has {new}")
    assert not differences, "The figure counts differ:\n  " + "\n  ".join(differences)
