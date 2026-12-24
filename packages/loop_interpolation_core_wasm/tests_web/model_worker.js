// Module worker of model.spec.js. It runs a faulted model and posts the results.
import init, { Model } from '../../loop_model_core_wasm/pkg/loop_model_core.js';

// A vertical fault at x = 500 with a vertical slip, and one group with 2 units.
function recipe() {
  const fault = [];
  for (const y of [200, 500, 800]) {
    for (const z of [200, 500, 800]) fault.push([500, y, z, 0, null, null, null, 0]);
  }
  fault.push([500, 500, 500, null, 1, 0, 0, 0]);
  const rows = [];
  for (const x of [100, 300, 700, 900]) {
    for (const y of [150, 500, 850]) {
      rows.push(['upper', 'base', x, y, x < 500 ? 500 : 400, null, null, null]);
    }
  }
  rows.push(['upper', 'orientation', 300, 500, 700, 0, 0, 1]);
  return {
    schema: 'LoopStructural.GeologicalModelRecipe',
    version: 3,
    model: {
      bounding_box: { origin: [0, 0, 0], maximum: [1000, 1000, 1000], nsteps: [10, 10, 10] },
      features: [
        {
          kind: 'fault',
          name: 'f',
          displacement: 100,
          steps: 10,
          // The side of the positive normal moves by the full displacement.
          profile: {
            type: 'displacement',
            scale: 1,
            gx: { type: 'composite', negative: { type: 'zeros' }, positive: { type: 'ones' } },
            gy: { type: 'ones' },
            gz: { type: 'ones' },
          },
          settings: {
            nelements: 1000,
            interpolatortype: 'FDI',
            fault_center: [500, 500, 500],
            fault_normal_vector: [1, 0, 0],
            fault_slip_vector: [0, 0, 1],
            major_axis: 2000,
            minor_axis: 1000,
            intermediate_axis: 2000,
          },
          data_source: {
            kind: 'inline',
            dataframe: { columns: ['X', 'Y', 'Z', 'val', 'vx', 'vy', 'vz', 'coord'], data: fault },
          },
        },
      ],
      history: [
        { kind: 'unit', name: 'lower', group: { name: 'g', settings: { nelements: 1000, domain_buffer: 0 } } },
        { kind: 'unit', name: 'upper' },
        { kind: 'fault', feature: 'f' },
      ],
      data_source: {
        kind: 'inline',
        dataframe: { columns: ['unit', 'kind', 'X', 'Y', 'Z', 'vx', 'vy', 'vz'], data: rows },
      },
    },
  };
}

function thrown(f) {
  try {
    f();
  } catch (e) {
    try {
      return JSON.parse(e.message).kind;
    } catch (_e) {
      return e.message;
    }
  }
  return null;
}

function run() {
  const points = [];
  for (const x of [150, 420, 580, 850]) {
    for (const z of [100, 450, 550, 650, 900]) points.push(x, 480, z);
  }
  const at = Float64Array.from(points);
  const out = {};
  const read = (m) => ({
    values: m.evaluateFeature('g', at),
    ids: m.evaluateIds(at),
    displacement: m.evaluateDisplacement(at),
  });

  const text = JSON.stringify(recipe());
  const model = new Model(text);
  out.staleBefore = model.stale();
  out.stopped = thrown(() =>
    model.update(() => {
      throw new Error('stop');
    }),
  );
  out.staleAfterStop = model.stale();
  out.events = [];
  out.report = model.update((e) => out.events.push(e));
  out.first = read(model);

  // An edit, then the bytes. The recipe with the edits goes with the bytes.
  out.impact = model.edit(
    'data',
    JSON.stringify({
      add: {
        columns: ['unit', 'kind', 'X', 'Y', 'Z', 'vx', 'vy', 'vz'],
        data: [['upper', 'base', 200, 480, 520, null, null, null]],
      },
    }),
  );
  out.pending = thrown(() => model.fieldsBytes());
  out.second = model.update();
  out.edited = read(model);
  const bytes = model.fieldsBytes();

  const loaded = new Model(model.recipeJson());
  out.damaged = thrown(() => loaded.loadFields(bytes.slice(0, 100)));
  out.staleAfterDamage = loaded.stale();
  out.otherRecipe = thrown(() => new Model(text).loadFields(bytes));
  loaded.loadFields(bytes);
  out.staleLoaded = loaded.stale();
  out.thirdBuilt = loaded.update().built;
  out.loaded = read(loaded);

  out.isosurfaces = loaded.isosurfaces('g', null, [12, 12, 12], 3);
  out.units = loaded.stratigraphicSurfaces(null, false, [12, 12, 12]);
  out.faults = loaded.faultSurfaces();
  out.blocks = loaded.blockModel([5, 6, 7], ['g'], true);
  out.errors = [
    thrown(() => new Model('{')),
    thrown(() => loaded.evaluateFeature('none', at)),
    thrown(() => loaded.evaluateIds(new Float64Array(4))),
    thrown(() => loaded.edit('none', '{}')),
  ];
  return out;
}

init().then(run).then(
  (result) => self.postMessage({ result }),
  (e) => self.postMessage({ error: String((e && e.stack) || e) }),
);
