import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { borderRows, bordersInMode, matBorderMode } from './workshop.mjs';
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
                assert.equal(link.mat_right_weight, c.design.mat_right_weight ?? 0);
                assert.equal(data.matCentered, !link.mat_bottom_weight && !link.mat_right_weight);
                assert.equal(link.unit_mm, mm);
                assert.equal(link.include_mat, c.hasMat);
                assert.equal(link.assembly_margin, data.assemblyMargin);
            }
        } finally {
            design.free();
        }
    });
}

test('border rows follow the core groups', () => {
    const design = new WasmFrameDesign(8, 12);
    design.matOverlap = 1/8;
    const rows = (...borders) => {
        design.setMatBorders(...borders);
        return borderRows(JSON.parse(design.getWorkshopSummary(1/8, 1/16, null, false)));
    };
    try {
        assert.deepEqual(rows(2, 2.5, 2, 2, false).map(r => r[0]), ['Top, left & right', 'Bottom']);
        assert.deepEqual(rows(3, 1, 2.5, .5, false).map(r => r[1]), [3, 1, 2.5, .5]);
        assert.ok(Math.abs(design.matRightWeight + 1) < 1e-12);
        const [[label, visible], ...others] = rows(2, 9, 9, 9, true);
        assert.deepEqual([label, visible, others.length], ['', 2, 0]);
    } finally {
        design.free();
    }
});

test('workbench artwork uses the actual species and unrounded dimensions', () => {
    for (const width of [8, 8.00001]) {
        const design = new WasmFrameDesign(8, width);
        try {
            const art = JSON.parse(design.getWorkbenchArt('red_oak'));
            const other = JSON.parse(design.getWorkbenchArt('cherry'));
            const parts = width === 8 ? ['square'] : ['horizontal', 'vertical'];
            assert.deepEqual(Object.keys(art).filter(k => ['square', 'horizontal', 'vertical'].includes(k)), parts);
            for (const part of parts) {
                assert.match(art[part], /^<svg/);
                assert.notEqual(art[part], other[part]);
            }
            assert.match(art.frame, /^<svg/);
            assert.equal(art.glazing, other.glazing);
        } finally {
            design.free();
        }
    }
});

const mat = (top, bottom, left, right) => ({ top, bottom, left, right });

test('the borders control opens on the simplest option that shows every border', () => {
    assert.equal(matBorderMode(mat(2, 2, 2, 2)), 'equal');
    assert.equal(matBorderMode(mat(2, 2, 2.0005, 2)), 'equal', 'share-link rounding');
    assert.equal(matBorderMode(mat(3, 3, 2, 2)), 'paired');
    assert.equal(matBorderMode(mat(2, 2.5, 2, 2)), 'custom');
    assert.equal(matBorderMode(mat(2, 2, 2, 1)), 'custom');
});

test('the borders control keeps the chosen option until it needs more fields', () => {
    assert.equal(matBorderMode(mat(2, 2, 2, 2), 'custom'), 'custom');
    assert.equal(matBorderMode(mat(2, 2, 2, 2), 'paired'), 'paired');
    assert.equal(matBorderMode(mat(3, 3, 2, 2), 'equal'), 'paired');
    assert.equal(matBorderMode(mat(2, 3, 2, 2), 'paired'), 'custom');
});

test('a simpler borders option uses the top border, and the left for the sides', () => {
    const four = mat(1, 2.5, 3, 1.5);
    assert.deepEqual(bordersInMode(four, 'custom'), four);
    assert.deepEqual(bordersInMode(four, 'paired'), mat(1, 1, 3, 3));
    assert.deepEqual(bordersInMode(four, 'equal'), mat(1, 1, 1, 1));
});
