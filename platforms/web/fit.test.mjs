// Run after ./build_wasm.sh. Keep browser interaction minimal, use the actual
// Rust parser and fit solver, and observe the one canonical mat edit.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';
import init, { WasmFrameDesign, DimensionInput, mmToInches } from './pkg/referenceframe_wasm.js';

const read = path => readFileSync(new URL(path, import.meta.url));
await init({ module_or_path: read('pkg/referenceframe_wasm_bg.wasm') });
const html = read('index.html').toString();
const start = html.indexOf('function measuredInches(');
const code = html.slice(start, html.indexOf('// Share functionality', start));

test('fit preview and cancellation preserve the design, apply commits one full-precision edit', () => {
    const fields = {};
    const field = id => fields[id] ??= {
        value: '',
        addEventListener(event, action) { this[event] = action; },
    };
    const design = new WasmFrameDesign(8, 12);
    Object.assign(design, { matWidthTopBottom: 2, matWidthSides: 2, matOverlap: 1/8, frameWidth: .75 });
    const edits = [];
    let updates = 0;
    const context = {
        document: { getElementById: field }, currentUnit: 'inches',
        currentDesign: design, DimensionInput, mmToInches, validationConfig: null,
        formatDisplay: value => String(value), closeDialog() {},
        setDimensionValue() {}, setMatWidths: (...values) => edits.push(values), calculate: () => updates++,
    };
    runInNewContext(code, context);
    const form = field('fit-form');
    const submit = () => form.submit({ preventDefault() {} });
    field('fit-height').value = '14 1/2';
    field('fit-width').value = '18 1/2';
    form.input();
    assert.match(field('fit-preview').textContent, /3.375/);
    field('fit-cancel').click();
    assert.equal(edits.length, 0);
    field('fit-height').value = '16';
    field('fit-width').value = '20';
    field('fit-mode').value = 'outside';
    submit();
    assert.deepEqual(edits[0], [3.375, 3.375, .125, false]);
    context.currentUnit = 'mm';
    field('fit-mode').value = 'opening';
    field('fit-width').value = '410';
    for (const input of ['100', '', '310x', '-1']) {
        field('fit-height').value = input;
        submit();
        assert.ok(field('fit-apply').disabled);
    }
    field('fit-height').value = '310';
    submit();
    const [top, side, overlap, separate] = edits[1];
    assert.ok(separate);
    assert.equal(overlap, .125);
    assert.ok(Math.abs((2 * top + 7.75) * 25.4 - 310) < 1e-9);
    assert.ok(Math.abs((2 * side + 11.75) * 25.4 - 410) < 1e-9);
    assert.equal(updates, 2);
    assert.equal(edits.length, 2);
    design.free();
});
