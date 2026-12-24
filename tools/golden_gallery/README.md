# Golden model gallery

A local tool. It writes one HTML page for each golden case of
`tests/model_golden/cases` and an index page, so you can look at the baseline
that the golden tests compare against. It is not run in CI and not published.

```bash
python -m tools.golden_gallery --out dist/golden-gallery
```

Options: `--case ID [ID ...]` makes only these cases. `--no-engine` shows the
reference only (fast, no Rust engine needed). `--threads N` sets the engine
threads (default 8). Open `dist/golden-gallery/index.html` in a browser with
WebGPU (Chrome, Edge, Safari 26).

## What a page shows

- **Reference (Python)**: the stored unit ids of `reference.npz`
  (100 × 100 × 50 cell centres) as the block model "Reference units". Where the
  case has `surfaces.npz` (16 cases), also its stored scalar fields
  (`nodes__<feature>`, on the coarser surface grid) as "Reference fields
  (surface grid)", and its surfaces. For the other cases the page shows the
  stored surface vertex samples of `reference.npz` (at most 2000 points per
  surface) as points.
- **Engine (Rust)**: the case recipe converted with `loop-model convert`, built
  with `loop_model_core.Model`, then `block_model(cells=(100, 100, 50))` with the
  unit ids and the stratigraphic scalar fields (all fields if the recipe has no
  foliation), and the stratigraphic and fault surfaces. If the build fails, the
  group is empty and the index shows the error.
- **Input data**: the value points of `data.csv`, and the orientations as dip
  and dip direction (from `nx, ny, nz`, `gx, gy, gz`, or `dip, strike` with the
  right-hand rule).

Many cases have no units: 24 of the 36 references are "no unit" in every cell,
because their stratigraphic column has only a basement. For those, the scalar
field shows the model.

The unit ids are a float array: a cell with no unit is NaN and is drawn grey.
The viewer colours arrays with a colour map (viridis); it does not use unit
colours. The engine numbers and names its units in its own way (the converter
may rename them, for example `series2_3`), so the same colour in the two groups
need not be the same unit.

The page format cannot set a starting colouring or visibility, so each page
ends with a small script that uses the page's own controls when the model has
loaded. It colours each block model by `unit` when it has more than one unit,
else by the main stratigraphic field. It shows the reference first if the
reference has units or that field, else the engine. The two groups overlap: to
compare, tick one group and untick the other. To see the surfaces, untick the
block model (it is opaque).

The index shows the tags of `reference.json`, the tier (`an_*` fast,
`ex_*` `golden_slow`), the known failures (the xfail cases of
`tests/model_golden/test_example_cases.py`) and the engine result.

The engine needs `loop_model_core` in the environment, for example
`pip install ./packages/loop_model_core_py`.

## The viewer template and the packer

`template/model-viewer.template.html` is the loop3d model viewer (spec 091,
with the spec 034 browser bundle), built from the geoviewer repository at
commit `84158cc3` with `python3 scripts/build_model_viewer.py` (needs Rust with
the `wasm32-unknown-unknown` target, `wasm-bindgen` 0.2.129 and Node). It is a
stored file: update it by hand. To rebuild it, export geoviewer into a scratch
folder (`git archive HEAD | tar -x -C <dir>`), run the build script there and
copy `dist/model-viewer.template.html` here. Update the commit above.

`model_pack/` is a copy of `tools/model_pack` of geoviewer at the same commit
(`__init__`, `assemble`, `frames`, `manifest`, `objects`, `pack`; a header line added and formatted with black).
It is copied, not imported from a geoviewer checkout, so the packer and the
template always come from the same commit and the tool needs no second
repository. Copy both again when you update the template.

Each page holds the whole template (about 9.9 MB) plus the model data: pages
are 10.0 to 12.8 MB, so the block model is not downsampled. Each scalar field
adds about 2 MB, which is why the engine block model leaves out the fault
fields.
