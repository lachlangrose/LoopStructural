# loop-model-cli

The command line of the LoopStructural engine. The program `loop-model` builds
a version 3 recipe, evaluates a built model at points, and converts older recipes.
It does not link Python. The wheel `loop-model-core` also puts the same command
on the path of a Python environment.

## Commands

```text
loop-model build RECIPE --out DIR [--force] [--threads N] [--no-saved-fields]
                 [--surfaces] [--block-model] [--cells NX NY NZ] [--json] [--progress]
loop-model evaluate RECIPE --points FILE --out FILE --what WHAT [--threads N]
loop-model convert IN OUT [--accept-differences]
loop-model convert IN OUT --orientations import|export [--vector-type TYPE]
```

Each command has `--help`. `--version` gives the version.

### build

`build` loads the recipe, builds the stale features, and writes an output folder.
`--out` must name a folder.

| Option | Meaning |
|---|---|
| `--force` | Replace an `--out` folder that exists. Without it, an existing folder is an error and stays as it was. |
| `--threads N` | The number of threads of the engine. |
| `--no-saved-fields` | Do not read the solved fields next to the recipe. |
| `--surfaces` | Write the stratigraphic and fault surfaces as VTK files in `surfaces/`. |
| `--block-model` | Write the block model as a VTK file in `block_model`. |
| `--cells NX NY NZ` | The cell counts of the block model. |
| `--json` | Write the summary as one JSON object. |
| `--progress` | Write `start` and `end` lines of each solve to stderr. |

The command writes the output into a temporary folder and renames it at the end.
The folder holds the recipe, its data and the fields file. A failed or cancelled
build leaves an earlier `--out` folder as it was.

The summary has the lines `built`, `blocked`, `not built events`, `warnings` and
`time`. With `--json` it is one object with the keys `status` (`"ok"` or
`"incomplete"`), `built`, `blocked`, `not_built_events`, `warnings`, `seconds`,
`output` and `report`.

If some features are blocked, or some events are not built, the exit code is 1. The
build still writes the recipe and the data, but not the fields file. It writes the
warning "solved fields not written: ...".

With `--surfaces` or `--block-model`, each build (with any exit code) writes one
warning "left out: <feature>[ unit <unit>][ value <value>]: <reason>" for each feature
or surface that the request leaves out.

### evaluate

`--what` is one of `value:<feature>`, `gradient:<feature>`, `ids`, `displacement`
or `displacement:<fault>`. The command loads the solved fields. It builds the
features that `--what` needs and that are stale. It saves nothing.

Points file, by its suffix:

- `.csv`: a header with the columns `X`, `Y` and `Z` in any order. Other columns are
  ignored.
- `.npy`: `float64`, shape (N, 3), C order. Any other form gives exit code 2.

Output file, by its suffix:

- `.csv`: the header `X,Y,Z,<column>`. The column is `value`, `gx,gy,gz`, `unit_id` or
  `displacement`. A NaN is written as `NaN`.
- `.npy`: `float64` of shape (N,) or (N, 3), or `int64` of shape (N,) for `ids`.

The command writes a temporary file and renames it.

### convert

`convert IN OUT` converts a recipe of an earlier version to version 3. It prints
the notes and the differences. Without `--accept-differences`, differences give
exit code 1.

#### `--orientations import|export`

With `--orientations`, IN and OUT are CSV tables of orientations. The command does not
convert a recipe.

- `import` reads `strike`, `dip`, `polarity` and the old vector columns. It writes the
  columns `vx`, `vy`, `vz` and `vector_type`.
- `export` reads the columns `vx`, `vy`, `vz` and `vector_type`. It writes `strike` and
  `dip`. A row of type `tangent` has no strike and dip.

The command prints a `note:` line for each note and a `wrote:` line. `--accept-differences`
is not used with `--orientations`.

```text
loop-model convert in.csv out.csv --orientations import
loop-model convert in.csv out.csv --orientations export
```

#### `--vector-type normal|gradient|tangent`

`--vector-type` sets the vector type of the rows that `import` makes from strike and dip.
The default is `gradient`. It is an error with `--orientations export`.

```text
loop-model convert in.csv out.csv --orientations import --vector-type normal
```

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Done. `--help` and `--version` also give 0. |
| 1 | `build`: blocked features or events that are not built. `convert`: differences that were not accepted. |
| 2 | An error or a usage error. One line `error: <text>` goes to stderr. |
| 130 | Cancelled, for example by Ctrl-C. |
