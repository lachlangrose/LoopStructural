// Run the wasm module of the example `wasm_update`. Use: node wasm_update.mjs MODULE
import { readFileSync } from 'node:fs';

const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]), {});
const built = instance.exports.update();
if (built !== 1) throw new Error(`built ${built} features, expected 1`);
console.log('ok');
