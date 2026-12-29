// Run after ./build_wasm.sh. Uses the real solver with a minimal document.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import init, { matCutPlans, matBorderFits, getPresetsJson, DimensionInput, mmToInches,
    WasmFrameDesign } from './pkg/referenceframe_wasm.js';
import { measurementParser } from './workshop.mjs';
import { attachMatPlanner, attachSheetFit, MatSheet, StockSizes } from './mat-planner.mjs';

await init({ module_or_path: readFileSync(new URL('pkg/referenceframe_wasm_bg.wasm', import.meta.url)) });

const all = width => ({ top: width, bottom: width, left: width, right: width });
function summaryOf(height, width, { top, bottom, left, right }) {
    const design = new WasmFrameDesign(height, width);
    design.setMatBorders(top, bottom, left, right, top === bottom && left === right && top === left);
    const summary = JSON.parse(design.getWorkshopSummary(.125, 0, null, false));
    design.free();
    return summary;
}

function setup({ art = [12, 16], borders = all(2), stored, marked = 0, answer = true } = {}) {
    const elements = {};
    const createElement = tag => ({
        tag, children: [], attrs: {}, value: '', hidden: false,
        append(...nodes) { this.children.push(...nodes); },
        replaceChildren(...nodes) { this.children = nodes; },
        setAttribute(key, value) { this.attrs[key] = String(value); },
        addEventListener(event, callback) { this[event] = callback; },
        focus() { document.activeElement = this; },
        reset() {},
    });
    const get = id => elements[id] ??= createElement(id);
    const document = { createElement, createElementNS: (_, tag) => createElement(tag),
        getElementById: get, addEventListener() {} };
    const data = new Map(stored && [['stock', JSON.stringify(stored)]]);
    const storage = () => ({ getItem: key => data.get(key) ?? null, setItem: (key, value) => data.set(key, value) });
    const sizes = new StockSizes('stock', storage);
    const sheet = new MatSheet(sizes.last);
    const applied = [];
    const questions = [];
    const history = [];
    let metric = false;
    let searches = 0;
    let summary = summaryOf(...art, borders);
    const show = (next, changed = true) => {
        summary = next;
        planner(next, changed, () => marked);
        fit(next);
    };
    const shared = {
        document, sizes, sheet, isMetric: () => metric,
        openDialog: id => get(id).open = true, closeDialog: id => { get(id).open = false; get(id).close?.(); },
        formatDisplay: (n, mm) => mm ? Math.round(n * 25.4) + ' mm' : n + '″',
        getPresets: () => JSON.parse(getPresetsJson()).mat_stock_sizes,
        measuredInches: measurementParser(DimensionInput, mmToInches),
        solveBorders: request => { searches++; return JSON.parse(matBorderFits(JSON.stringify(request))); },
        applyBorders(next) {
            applied.push(next);
            history.push(summary);
            show(summaryOf(...art, next));
        },
        undoEdit: () => show(history.pop()),
        confirm: text => { questions.push(text); return answer; },
    };
    const planner = attachMatPlanner({ ...shared, solve: request => JSON.parse(matCutPlans(JSON.stringify(request))) });
    const fit = attachSheetFit(shared);
    get('mat-planner').hidden = true;
    show(summary);
    const text = node => [node.textContent ?? '', ...node.children.map(text)].filter(Boolean).join(' | ');
    const find = (node, tag) => [...(node.tag === tag ? [node] : []), ...node.children.flatMap(c => find(c, tag))];
    return {
        get, sheet, sizes, applied, questions, show, document,
        row: () => [get('mat-sheet-text').textContent, get('mat-sheet-hint').textContent],
        text: id => text(get(id)), buttons: id => find(get(id), 'button'),
        type(ids, values) {
            ids.forEach((id, i) => { get(id).value = values[i]; });
        },
        searches: () => searches,
        switchUnit() { metric = !metric; show(summary, false); },
        reload: () => new StockSizes('stock', storage),
    };
}

test('the form row starts plain, then reports the sheet and the first step', () => {
    const { get, row, type, text, buttons, applied, sizes, searches, show, reload } = setup();
    assert.deepEqual(row(), ['Fit to a mat sheet…', '']);
    get('mat-sheet-row').click();
    assert.ok(get('sheet-modal').open);
    assert.equal(buttons('sheet-fits').length, 0);
    type(['sheet-height', 'sheet-width'], ['32', '40']);
    get('sheet-form').input();
    assert.match(text('sheet-now'), /Borders now: 2 mats per sheet.*2″ all round/);
    assert.match(text('sheet-fits'), /4 mats per sheet \| 1\.8125″ all round \| Frame 16\.875″ × 20\.875″ \| No spare material\. 1\.75″ borders leave 0\.125″ per mat\./);
    assert.deepEqual(row(), ['2 mats per 32″ × 40″ sheet', '4 with borders 0.1875″ narrower']);
    buttons('sheet-fits')[0].click();
    assert.deepEqual(applied, [all(1.8125)]);
    assert.equal(get('sheet-modal').open, false);
    assert.deepEqual(row(), ['4 mats per 32″ × 40″ sheet', '']);
    assert.deepEqual(sizes.recent, [[32, 40]]);
    assert.deepEqual(reload().last, [32, 40]);
    // An unchanged mat isn't searched again.
    const before = searches();
    show(summaryOf(12, 16, all(1.8125)), false);
    assert.equal(searches(), before);
});

test('uneven borders list each step, a poor fit says why', () => {
    const uneven = { top: 2, bottom: 3, left: 2, right: 2 };
    const { get, row, text, buttons, applied } = setup({
        art: [8, 12], borders: uneven, stored: { version: 1, saved: [], recent: [[32, 40]] } });
    assert.deepEqual(row(), ['4 mats per 32″ × 40″ sheet', '5 with borders up to 0.0625″ narrower']);
    get('mat-sheet-row').click();
    assert.equal(get('sheet-height').value, '32');
    assert.match(text('sheet-fits'), /Top, left & right 1\.8125″ · Bottom 2\.6875″/);
    assert.match(text('sheet-fits'), /No spare material\. 0\.0625″ less on each border leaves 0\.125″ per mat\./);
    buttons('sheet-fits')[1].click();
    assert.deepEqual(applied, [{ top: 1.8125, bottom: 2.6875, left: 1.8125, right: 1.8125 }]);
    const small = setup({ art: [16, 20], stored: { version: 1, saved: [], recent: [[20, 30]] } });
    assert.deepEqual(small.row(), ['Can’t be cut from a 20″ × 30″ sheet', 'Fits with borders 0.1875″ narrower']);
    small.get('mat-sheet-row').click();
    assert.match(small.text('sheet-now'), /too small/);
});

test('sizes, unreadable input and units in the form panel', () => {
    const { get, sheet, type, text, row, switchUnit, sizes } = setup();
    get('mat-sheet-row').click();
    const picker = get('sheet-picker');
    const common = picker.children.find(el => el.label === 'Common sizes');
    picker.value = common.children.find(el => el.textContent === '32″ × 40″').value;
    picker.change({ stopPropagation() {} });
    assert.deepEqual(sheet.size, [32, 40]);
    assert.deepEqual(sizes.recent, [[32, 40]]);
    type(['sheet-width'], ['bad']);
    get('sheet-form').input();
    assert.match(text('sheet-now'), /positive dimensions/);
    assert.equal(get('sheet-fits').children.length, 0);
    assert.deepEqual(sheet.size, [32, 40]);
    switchUnit();
    assert.equal(row()[0], '2 mats per 812.8 × 1016 mm sheet');
    get('mat-sheet-row').click();
    assert.equal(get('sheet-height').value, '812.8');
    assert.match(text('sheet-fits'), /46\u00a0mm all round/);
});

test('a typed sheet is remembered however the panel closes', () => {
    const { get, type, reload, sizes } = setup();
    get('mat-sheet-row').click();
    type(['sheet-height', 'sheet-width'], ['32', '4']);
    get('sheet-form').input();
    type(['sheet-width'], ['40']);
    get('sheet-form').input();
    assert.deepEqual(sizes.recent, []);
    get('sheet-modal').close(); // Escape
    assert.deepEqual(reload().recent, [[32, 40]]);
    sizes.remember([20, 30]);
    get('sheet-modal').close();
    assert.deepEqual(reload().last, [20, 30]);
});

test('the plan shares its cutter without a sheet, and its sheet without a readable cutter', () => {
    const { get, sheet, type } = setup();
    get('plan-mat').click();
    type(['stock-limit'], ['20']);
    get('stock-rotate').checked = false;
    get('stock-fields').input();
    assert.deepEqual([sheet.size, sheet.maxPass, sheet.allowRotation], [null, 20, false]);
    type(['stock-height', 'stock-width', 'stock-limit'], ['30', '44', 'abc']);
    get('stock-fields').input();
    assert.deepEqual([sheet.size, sheet.maxPass], [[30, 44], 20]);
    get('planner-back').click();
    get('plan-mat').click();
    assert.equal(get('stock-width').value, '44');
});

test('a design without a mat has no row', () => {
    const { get, show, row } = setup({ stored: { version: 1, saved: [], recent: [[32, 40]] } });
    assert.ok(!get('mat-sheet-row').hidden);
    show(null);
    assert.ok(get('mat-sheet-row').hidden);
    show({ ...summaryOf(12, 16, all(2)), hasMat: false });
    assert.ok(get('mat-sheet-row').hidden);
    show(summaryOf(12, 16, all(2)));
    assert.equal(row()[0], '2 mats per 32″ × 40″ sheet');
});

test('the plan opens on the shared sheet and shares its cutter', () => {
    const { get, sheet, type, row } = setup({ stored: { version: 1, saved: [], recent: [[32, 40]] } });
    get('plan-mat').click();
    assert.equal(get('stock-width').value, '40');
    assert.ok(!get('border-fit').hidden);
    type(['stock-limit'], ['20']);
    get('stock-fields').input();
    assert.equal(sheet.maxPass, 20);
    assert.equal(row()[0], 'Can’t be cut from a 32″ × 40″ sheet');
    type(['stock-limit'], ['']);
    get('stock-rotate').checked = false;
    get('stock-fields').input();
    assert.deepEqual([sheet.maxPass, sheet.allowRotation], [null, false]);
    get('stock-picker').value = 'new';
    get('stock-picker').change();
    assert.equal(sheet.size, null);
    assert.ok(get('border-fit').hidden);
    assert.equal(row()[0], 'Fit to a mat sheet…');
});

test('use narrower borders in the plan, see the fullest layout, then undo', () => {
    const { get, text, buttons, applied, questions, document } = setup({
        stored: { version: 1, saved: [], recent: [[32, 40]] } });
    get('plan-mat').click();
    assert.equal(get('border-fit-toggle').attrs['aria-expanded'], 'false');
    assert.ok(get('border-fit-rows').hidden);
    assert.equal(get('border-fit-title').textContent, 'Fit 4 mats instead of 2');
    assert.equal(get('border-fit-hint').textContent, 'Borders 0.1875″ narrower');
    get('border-fit-toggle').click();
    assert.ok(!get('border-fit-rows').hidden);
    buttons('border-fit-rows')[0].click();
    assert.deepEqual(applied, [all(1.8125)]);
    assert.deepEqual(questions, []);
    assert.match(get('planner-sizes').textContent, /^Blank 16″ × 20″/);
    const chosen = get('stock-options').children.find(el => el.attrs['aria-pressed'] === 'true');
    assert.match(text('stock-options'), /3 more mats/);
    assert.equal(chosen.children.at(-1).textContent, '3 more mats');
    assert.ok(get('border-fit').hidden);
    assert.ok(!get('border-fit-done').hidden);
    assert.equal(document.activeElement, get('border-fit-undo'));
    get('border-fit-undo').click();
    assert.match(get('planner-sizes').textContent, /^Blank 16\.375″/);
    assert.ok(get('border-fit-done').hidden);
    assert.ok(!get('border-fit').hidden);
});

test('marked cuts ask before the frame changes size', () => {
    const stored = { version: 1, saved: [], recent: [[32, 40]] };
    const no = setup({ stored, marked: 2, answer: false });
    no.get('plan-mat').click();
    no.buttons('border-fit-rows')[0].click();
    assert.match(no.questions[0], /marked 2 cuts\..*marks will be cleared/s);
    assert.deepEqual(no.applied, []);
    const yes = setup({ stored, marked: 1 });
    yes.get('plan-mat').click();
    yes.buttons('border-fit-rows')[0].click();
    assert.match(yes.questions[0], /marked 1 cut\./);
    assert.equal(yes.applied.length, 1);
});

test('the last sheet used is kept even when it is a saved size', () => {
    const { sizes, reload } = setup();
    sizes.remember([20, 32]);
    sizes.save([32, 40]);
    assert.deepEqual(reload().last, [20, 32]);
    sizes.remember([32, 40]);
    assert.deepEqual(reload().last, [32, 40]);
    assert.deepEqual(reload().recent, [[20, 32]]);
    sizes.remove([32, 40]);
    assert.deepEqual(reload().last, [20, 32]);
});
