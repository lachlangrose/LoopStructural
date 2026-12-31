# loop_model_core_wasm: the geological model in a browser

This crate is the WebAssembly binding of `loop_model_core`. It has one class, `Model`.
`src/lib.rs` has the description of each function. The build writes the TypeScript types.

## Build

Install the target `wasm32-unknown-unknown` and the `wasm-bindgen` CLI with the version in
`Cargo.lock`. From the root of the repository, run:

```sh
bash packages/loop_interpolation_core_wasm/scripts/build_wasm.sh loop_model_core_wasm
```

The script makes `packages/loop_model_core_wasm/pkg/`. The browser test is
`packages/loop_interpolation_core_wasm/tests_web/model.spec.js`.

## Use

`update` does not return until the solve ends. Use the model in a module worker, not in the page.

```js
import init, { Model } from './pkg/loop_model_core.js';

await init();
const model = new Model(recipeJson);
const report = model.update((event) => self.postMessage(event));
const values = model.evaluateFeature('group', Float64Array.from([500, 500, 500]));

// Store the recipe text and the bytes together. The bytes load only with their own recipe.
const recipe = model.recipeJson();
const bytes = model.fieldsBytes();

const copy = new Model(recipe);
copy.loadFields(bytes); // no solve
```

- The data of the recipe must be inline tables. A browser has no data files.
- Points are a `Float64Array` with x, y, z of the first point, then of the second point.
- Each error is an `Error`. Its message is JSON text with the keys `kind` and `message`.
- Call `free()` when you do not need a model.

## Stop an update

A worker that solves does not get messages. To stop at once, call `worker.terminate()`, start
a new worker and load the stored recipe and bytes. If `onProgress` throws, the update stops and
the model does not change. If it throws at the end of the last feature, the update is complete.
