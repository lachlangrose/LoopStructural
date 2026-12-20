# Merge checks (for verification.md)

## 1. `Region::FeatureSign` margin and spec 026 FR-007 difference 2

- `contains` and `margin` both call one private function, `feature_sign_value`
  (`packages/loop_model_core/src/fault/region.rs`). Where all extents contain the
  point, it returns the source field at the restored point, clamped into the
  support (`SupportField::value_extended`). Only where an extent does not contain
  the point (a crop removes the source value, 026 OP6) does it return the plane
  distance. The region and the surface clip (which calls `margin`) therefore
  use the same value.
- New test: `fault::region::tests::feature_sign_outside_the_support_uses_the_clamped_value_in_contains_and_margin`.
  A point outside the support where the clamped value is +5 and the plane value
  is -3: `contains` gives the positive side and `margin` gives +5 (−5 for the
  negative region).
- Engine-level note: in 026's T024 case (`tests/regions.rs`,
  `s4_outside_the_support_the_side_is_the_sign_of_the_clamped_source_value`) the
  point outside the source support lies outside the model box. The surface grid
  covers only the box, so a surface cannot show the difference there. The unit
  test checks `margin`, the function the clip calls.

## 2. `packages/loop_io_core` out of the uv workspace

- `packages/loop_io_core` is a Rust crate only (no `pyproject.toml`), so the uv
  workspace cannot hold it. Leaving it out changes no Python install.
- 027's VTK reader test `tests/native/test_vtk_export.py` (3 cases) runs cargo
  on `loop_model_core` and reads the files with `vtk`. `vtk` 9.7.2 is in
  `.venv` as a dependency of `pyvista` 0.49.3 (the `visualisation` extra).
- Result: `.venv/bin/python -m pytest tests/native/test_vtk_export.py -rs -v`
  -> 3 passed, 0 skipped.

## 3. Release trigger of the command line archives (wave 9 review, managing session approved)

- `model-cli-release.yml` triggers on `release: published`, but release-please
  publishes with `GITHUB_TOKEN`, and GitHub starts no workflow from such events.
- `.github/workflows/release-please.yml` now has a step "Trigger build of the
  loop-model command line archives". It follows the pypi/conda/docs dispatch steps
  and POSTs to `model-cli-release.yml/dispatches` with `inputs.tag`. It runs when
  `packages/loop_common_core--release_created` is true. `on: release` stays as the
  fallback.
- Component check: `loop_model_cli`, `loop_model_core` and `loop_model_core_py` use
  `version.workspace = true`. Only the `loopstructural-native` component (path
  `packages/loop_common_core`, `extra-files` = `/Cargo.toml`
  `$.workspace.package.version`) sets that version, so it is the right component.
- Follow-up (not changed): release-please opens a `loopstructural-native` release
  only for commits under `packages/loop_common_core`. A change only in
  `packages/loop_model_cli` or `packages/loop_model_core` does not by itself make a
  new native release. This predates spec 028.
- Nothing was pushed or triggered. `actionlint` is not installed; the YAML parses.

## 4. Other notes

- T016: `Model.save` makes a missing folder (earlier spec), so the save error test
  uses a path whose parent is a regular file.
