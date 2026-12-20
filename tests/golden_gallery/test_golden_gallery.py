"""The golden gallery script writes the index and the case pages."""

from __future__ import annotations

from tools.golden_gallery.gallery import main


def test_gallery_writes_pages_without_engine(tmp_path):
    cases = ["an_flat_layers", "an_fault_throw"]
    assert main(["--out", str(tmp_path), "--case", *cases, "--no-engine"]) == 0
    index = (tmp_path / "index.html").read_text(encoding="utf-8")
    for case in cases:
        page = tmp_path / f"{case}.html"
        assert page.stat().st_size > 1_000_000  # the viewer template is inside
        assert f'href="{case}.html"' in index
        text = page.read_text(encoding="utf-8")
        assert "Reference (Python)" in text
        assert "Reference units" in text and text.count("</body>") == 1
