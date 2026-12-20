import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import init, { mat_cut_plans, DimensionInput, mmToInches } from './pkg/referenceframe_wasm.js';
import { measurementParser } from './workshop.mjs';
import { attachMatPlanner, guideLayout, stockDiagram } from './mat-planner.mjs';

await init({ module_or_path: readFileSync(new URL('pkg/referenceframe_wasm_bg.wasm', import.meta.url)) });

const design = {
    hasMat: true, fitted: [10, 14], matOpening: [6, 8],
    matCuts: { top: 1.5, bottom: 2.5, sides: 3 },
};
const plan = {
    blankHeight: 10, blankWidth: 14, rotated: false,
    cuts: [{ vertical: true, keep: 14, pass: 20 }, { vertical: false, keep: 10, pass: 14 }],
    offcuts: [
        { x: 14, y: 0, height: 20, width: 11, blanks: [{ x: 0, y: 0, height: 14, width: 10 }] },
        { x: 0, y: 10, height: 10, width: 14, blanks: [{ x: 0, y: 0, height: 10, width: 14 }] },
    ],
    extra: 2,
};

function setup(solve) {
    const inputs = {};
    const createElement = tag => ({
        tag, children: [], attrs: {}, value: '',
        append(...nodes) { this.children.push(...nodes); },
        replaceChildren(...nodes) { this.children = nodes; },
        setAttribute(key, value) { this.attrs[key] = value; },
        addEventListener(event, callback) { this[event] = callback; },
        focus() { document.activeElement = this; },
    });
    const get = id => inputs[id] ??= createElement(id);
    const document = { createElement, createElementNS: (_, tag) => createElement(tag), getElementById: get };
    let metric = false;
    const update = attachMatPlanner({
        document, solve, isMetric: () => metric,
        formatDisplay: (n, mm) => mm ? Math.round(n * 25.4) + ' mm' : n + '″',
        measuredInches: measurementParser(DimensionInput, mmToInches),
    });
    update(design, true);
    get('plan-mat').click();
    return { get, document, update, switchUnit() { metric = true; update(design, false); } };
}

test('rotating a weighted blank preserves top, bottom and side offsets in all four orientations', () => {
    assert.deepEqual([0, 1, 2, 3].map(i => {
        const m = guideLayout(design, i);
        return [m.width, m.height, m.left, m.above, m.right, m.below, m.topPosition];
    }), [
        [14, 10, 3, 1.5, 3, 2.5, 'top'], [10, 14, 1.5, 3, 2.5, 3, 'left'],
        [14, 10, 3, 2.5, 3, 1.5, 'bottom'], [10, 14, 2.5, 3, 1.5, 3, 'right'],
    ]);
});

test('the window guide needs no stock and Back and Escape return focus to Workbench', () => {
    const { get, document, update } = setup(() => assert.fail('stock not entered'));
    assert.equal(document.activeElement, get('planner-back'));
    assert.ok(get('stock-results').hidden);
    assert.match(get('planner-sizes').textContent, /10″ × 14″.*6″ × 8″/);
    get('guide-edges').children[3].click();
    assert.equal(get('guide-view').children[1].children[1].textContent, '2.5″');
    get('planner-back').click();
    assert.equal(document.activeElement, get('plan-mat'));
    get('plan-mat').click();
    assert.equal(get('guide-edges').children[3].attrs['aria-pressed'], 'true');
    get('mat-planner').keydown({ key: 'Escape', preventDefault() {}, stopPropagation() {} });
    assert.equal(document.activeElement, get('plan-mat'));
    assert.ok(!get('bench-main').hidden && get('mat-planner').hidden);
    update({ hasMat: false }, true);
    assert.ok(get('plan-mat').hidden);
});

test('scaled stock draws both passes and offsets future blanks relative to each offcut', () => {
    const { document } = setup();
    const { children } = stockDiagram(document, { stockWidth: 25, stockHeight: 20 }, plan);
    const future = children.filter(el => el.attrs.class === 'stock-future');
    assert.deepEqual(future.map(el => [el.attrs.x, el.attrs.y]), [[134, 12], [22, 92]]);
    const lines = children.filter(el => el.tag === 'line');
    assert.deepEqual(lines.map(({ attrs: { x1, y1, x2, y2 } }) => [x1, y1, x2, y2]),
        [[132, 10, 132, 170], [20, 90, 132, 90]]);
    assert.deepEqual(children.filter(el => el.tag === 'text').map(el => el.textContent), [1, 2]);
});

test('select a plan, display keep and save sizes, preserve within job and reset on design change', () => {
    let request;
    const { get, update } = setup(input => {
        request = input;
        return { plans: [plan, { ...plan, rotated: true, extra: null }], warning: 'Estimate unavailable' };
    });
    get('stock-height').value = '20';
    get('stock-width').value = '25';
    get('stock-fields').input();
    assert.deepEqual(request, { blankHeight: 10, blankWidth: 14, stockHeight: 20, stockWidth: 25,
        maxPass: null, allowRotation: true, prioritizeMatches: false });
    assert.equal(get('stock-status').textContent, 'Estimate unavailable');
    const steps = get('stock-details').children[1].children;
    assert.equal(steps[1].children[0].textContent, '1 · Keep 14″ from the left');
    assert.equal(steps[1].children[2].textContent, 'Save 20″ × 11″ from the right');
    assert.equal(steps[2].children[0].textContent, '2 · Keep 10″ from the top');
    const cards = get('stock-options').children;
    assert.equal(cards[0].children.at(-1).textContent, '2 more mats');
    assert.match(cards[1].children.at(-1).textContent, /^Save/);
    cards[1].click();
    assert.match(get('stock-details').children[1].children.at(-1).textContent, /Rotate/);
    get('planner-back').click();
    update(design, false);
    get('plan-mat').click();
    assert.equal(get('stock-options').children[1].attrs['aria-pressed'], 'true');
    get('planner-back').click();
    update({ ...design, fitted: [11, 14] }, true);
    get('plan-mat').click();
    assert.equal(get('stock-height').value, '');
    assert.ok(get('stock-results').hidden);
});

test('metric input, priorities and cutter limits reach the solver and errors clear stale results', () => {
    let request;
    const { get, switchUnit } = setup(input => {
        request = input;
        return input.maxPass ? { error: 'Pass too short' } : { plans: [plan] };
    });
    get('stock-height').value = '20';
    get('planner-back').click();
    switchUnit();
    get('plan-mat').click();
    assert.equal(get('stock-height').value, '');
    get('stock-height').value = '508';
    get('stock-width').value = '635';
    get('stock-goal').value = 'repeat';
    get('stock-rotate').checked = false;
    get('stock-fields').input();
    assert.equal(request.stockHeight, 20);
    assert.equal(request.prioritizeMatches, true);
    assert.equal(request.allowRotation, false);
    assert.ok(!get('stock-results').hidden);
    get('stock-limit').value = '254';
    get('stock-fields').input();
    assert.equal(request.maxPass, 10);
    assert.equal(get('stock-status').textContent, 'Pass too short');
    assert.ok(get('stock-results').hidden);
    assert.equal(get('stock-options').children.length, 0);
    get('stock-limit').value = 'x';
    get('stock-fields').input();
    assert.match(get('stock-status').textContent, /millimetres/);
});

test('fractional stock passes through the Rust parser and planner without rounding', () => {
    const { get } = setup(request => JSON.parse(mat_cut_plans(JSON.stringify(request))));
    get('stock-height').value = '10';
    get('stock-width').value = '14 1/2';
    get('stock-limit').value = '10';
    get('stock-fields').input();
    assert.equal(get('stock-status').textContent, '');
    assert.equal(get('stock-options').children.length, 1);
    const steps = get('stock-details').children[1].children;
    assert.equal(steps[0].textContent, 'Vertical only · 10″ × 14″');
    assert.equal(steps[1].children[2].textContent, 'Save 10″ × 0.5″ from the right');
    get('stock-limit').value = '9 15/16';
    get('stock-fields').input();
    assert.match(get('stock-status').textContent, /maximum pass/);
    get('stock-width').value = '14';
    get('stock-fields').input();
    assert.match(get('stock-details').children[1].children[0].textContent, /^Already sized/);
});
