// The model of loop_model_core_wasm in a worker: load, update, evaluate, and move the solved
// fields to a second model as bytes.
// @ts-check
const { test, expect } = require('@playwright/test');

test('a faulted model runs in a worker and its fields load with no solve', async ({ page }) => {
  await page.goto('/loop_interpolation_core_wasm/tests_web/harness.html');
  const out = await page.evaluate(async () => {
    const worker = new Worker('/loop_interpolation_core_wasm/tests_web/model_worker.js', {
      type: 'module',
    });
    /** @type {any} */
    const message = await new Promise((resolve) => {
      worker.onmessage = (e) => resolve(e.data);
      worker.onerror = (e) => resolve({ error: e.message });
    });
    worker.terminate();
    if (message.error) throw new Error(message.error);
    const r = message.result;
    const type = (a) => a.constructor.name;
    // Typed arrays do not go through `evaluate`: change them to lists.
    const plain = (s) => ({ ...s, values: [...s.values], ids: [...s.ids], displacement: [...s.displacement] });
    const surface = (s) => ({
      name: s.name,
      vertices: s.vertices.length / 3,
      triangles: s.triangles.length / 3,
      types: [type(s.vertices), type(s.triangles)],
      inRange: s.triangles.every((i) => i < s.vertices.length / 3),
      data: s.data.map((a) => a.name),
    });
    return {
      ...r,
      first: plain(r.first),
      edited: plain(r.edited),
      loaded: plain(r.loaded),
      types: [type(r.first.values), type(r.first.ids)],
      isosurfaces: r.isosurfaces.surfaces.map(surface),
      units: r.units.surfaces.map(surface),
      faults: r.faults.surfaces.map(surface),
      blocks: {
        ...r.blocks,
        data: r.blocks.data.map((a) => [a.name, a.association, type(a.values), a.values.length]),
      },
    };
  });

  // Update. A stopped update changes nothing.
  expect(out.staleBefore.sort()).toEqual(['f', 'g']);
  expect(out.stopped).toBe('stop');
  expect(out.staleAfterStop.sort()).toEqual(['f', 'g']);
  expect(out.report.built.sort()).toEqual(['f', 'g']);
  expect(out.events.map((e) => [e.feature, e.stage])).toEqual([
    ['f', 'start'],
    ['f', 'end'],
    ['g', 'start'],
    ['g', 'end'],
  ]);

  // Evaluate. The contact is at z = 500 for x < 500 and at z = 400 for x > 500. The points 1
  // and 11 are at z = 450, on the two sides.
  expect(out.types).toEqual(['Float64Array', 'Int32Array']);
  expect(out.first.values[11] - out.first.values[1]).toBeCloseTo(100, 1);
  expect(out.first.ids[11]).toBe(2);
  expect(out.first.ids[1]).not.toBe(2);
  expect(out.first.displacement[2]).toBeCloseTo(0, 3);
  expect(out.first.displacement[12]).toBeCloseTo(100, 3);

  // Edit, then load the bytes into a new model.
  expect(out.impact).toEqual({ g: 'new_solve' });
  expect(out.pending).toBe('PendingEdits');
  expect(out.second.built).toEqual(['g']);
  expect(out.edited.values).not.toEqual(out.first.values);
  expect(out.damaged).toBe('Recipe');
  expect(out.staleAfterDamage.sort()).toEqual(['f', 'g']);
  expect(out.otherRecipe).toBe('Recipe');
  expect(out.staleLoaded).toEqual([]);
  expect(out.thirdBuilt).toEqual([]);
  expect(out.loaded).toEqual(out.edited);

  // Surfaces and blocks.
  expect(out.isosurfaces.length).toBe(3);
  expect(out.units.length).toBeGreaterThan(0);
  expect(out.faults.length).toBe(1);
  for (const s of [...out.isosurfaces, ...out.units, ...out.faults]) {
    expect(s.triangles).toBeGreaterThan(0);
    expect(s.types).toEqual(['Float64Array', 'Uint32Array']);
    expect(s.inRange).toBe(true);
  }
  expect(out.blocks.cells).toEqual([5, 6, 7]);
  const cells = out.blocks.data.filter((d) => d[1] === 'cell');
  expect(cells.map((d) => d[3])).toEqual([210, 210, 210]);
  expect(out.blocks.data.map((d) => d[2])).toContain('Int32Array');

  expect(out.errors).toEqual(['Recipe', 'UnknownFeature', 'InvalidInput', 'Edit']);
});
