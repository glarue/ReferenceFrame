import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import init, { WasmFrameDesign, generateSharePayload, decodeSharePayload } from './pkg/referenceframe_wasm.js';

const read = path => readFileSync(new URL(path, import.meta.url));
await init({ module_or_path: read('pkg/referenceframe_wasm_bg.wasm') });
for (const c of JSON.parse(read('../../core/tests/workshop_cases.json'))) {
    test('workshop bridge and QR data: ' + c.name, () => {
        const design = WasmFrameDesign.fromJson(JSON.stringify(c.design));
        try {
            for (const mm of [true, false]) {
                const data = JSON.parse(design.getWorkshopSummary(1/8, 1/16, null, mm));
                assert.deepEqual(data.fitted, c.fitted);
                assert.equal(data.horizontalPiece.outside_length, c.long);
                assert.equal(data.hasMat, c.hasMat);
                assert.equal(data.validation.issues.some(i => i.severity === 'Error'), c.error);
                const link = JSON.parse(decodeSharePayload(generateSharePayload(design, 1/8, mm)));
                assert.equal(link.mat_bottom_weight, c.design.mat_bottom_weight ?? 0);
                assert.equal(data.matBottomWeight, link.mat_bottom_weight);
                assert.equal(link.unit_mm, mm);
                assert.equal(link.include_mat, c.hasMat);
                assert.equal(link.assembly_margin, data.assemblyMargin);
            }
        } finally {
            design.free();
        }
    });
}
