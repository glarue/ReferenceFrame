import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import init, { matCutPlans, getPresetsJson, DimensionInput, mmToInches } from './pkg/referenceframe_wasm.js';
import { measurementParser } from './workshop.mjs';
import { attachMatPlanner, guideLayout, stockDiagram, StockSizes } from './mat-planner.mjs';

await init({ module_or_path: readFileSync(new URL('pkg/referenceframe_wasm_bg.wasm', import.meta.url)) });

const design = {
    hasMat: true, fitted: [10, 14], matOpening: [6, 8],
    matCuts: { top: 1.5, bottom: 2.5, left: 3, right: 3 },
    matGroups: [
        { edges: ['top'], label: 'Top', visible: 1.1875, cut: 1.5 },
        { edges: ['bottom'], label: 'Bottom', visible: 2.1875, cut: 2.5 },
        { edges: ['left', 'right'], label: 'Left & right', visible: 2.6875, cut: 3 },
    ],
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

function setup(solve, storage = () => ({ getItem() { return null; }, setItem() {} })) {
    const sizes = new StockSizes('testStock', storage);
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
    const document = { createElement, createElementNS: (_, tag) => createElement(tag), getElementById: get,
        addEventListener(event, callback, capture) { if (capture) this[event] = callback; } };
    let metric = false;
    const update = attachMatPlanner({
        document, solve, sizes, isMetric: () => metric,
        getPresets: () => JSON.parse(getPresetsJson()).mat_stock_sizes,
        formatDisplay: (n, mm) => mm ? Math.round(n * 25.4) + ' mm' : n + '″',
        measuredInches: measurementParser(DimensionInput, mmToInches),
    });
    update(design, true);
    get('plan-mat').click();
    const picker = get('stock-picker');
    const pick = value => { picker.value = value; picker.change(); };
    return { get, document, sizes, picker, pick, update, switchUnit() { metric = !metric; update(design, false); } };
}

test('face down, the front left and right swap in every orientation', () => {
    const d = { fitted: [10, 14], matCuts: { top: 1, bottom: 2, left: 3, right: 4 } };
    const row = edge => Object.values(guideLayout(d, edge));
    // width, height, left, above, right, below, TOP mark, LEFT mark
    assert.deepEqual(row('right'),  [14, 10, 4, 1, 3, 2, 'top', 'right']);
    assert.deepEqual(row('top'),    [10, 14, 1, 3, 2, 4, 'left', 'top']);
    assert.deepEqual(row('left'),   [14, 10, 3, 2, 4, 1, 'bottom', 'left']);
    assert.deepEqual(row('bottom'), [10, 14, 2, 4, 1, 3, 'right', 'bottom']);
});

test('the guide matches a board flipped and turned by hand', () => {
    let seed = 7;
    const random = () => (seed = seed * 48271 % 2147483647) / 2147483647;
    for (let n = 0; n < 5000; n++) {
        const [top, bottom, left, right] = Array.from({ length: 4 }, () => random() * 5);
        const W = left + right + 1 + random() * 20, H = top + bottom + 1 + random() * 20;
        // The front, y down: board, window, and points on its top and left edges.
        let board = [[0, 0], [W, H]], window = [[left, top], [W - right, H - bottom]];
        let marks = { top: [W / 2, 0], left: [0, H / 2] };
        const move = f => {
            board = board.map(f); window = window.map(f);
            marks = { top: f(marks.top), left: f(marks.left) };
        };
        move(([x, y]) => [W - x, y]); // flip over, top still up
        for (const edge of ['right', 'top', 'left', 'bottom']) {
            const span = (points, axis) => {
                const v = points.map(point => point[axis]);
                return [Math.min(...v), Math.max(...v)];
            };
            const [[bx0, bx1], [by0, by1]] = [span(board, 0), span(board, 1)];
            const [[wx0, wx1], [wy0, wy1]] = [span(window, 0), span(window, 1)];
            const side = ([x, y]) => Math.abs(x - bx0) < 1e-9 ? 'left' : Math.abs(x - bx1) < 1e-9 ? 'right'
                : Math.abs(y - by0) < 1e-9 ? 'top' : 'bottom';
            const expected = { width: bx1 - bx0, height: by1 - by0, left: wx0 - bx0, above: wy0 - by0,
                right: bx1 - wx1, below: by1 - wy1, topPosition: side(marks.top), leftPosition: side(marks.left) };
            const actual = guideLayout({ fitted: [H, W], matCuts: { top, bottom, left, right } }, edge);
            for (const [key, value] of Object.entries(expected)) {
                if (typeof value === 'string') assert.equal(actual[key], value, `${edge} ${key}`);
                else assert.ok(Math.abs(actual[key] - value) < 1e-9, `${edge} ${key}`);
            }
            move(([x, y]) => [y, -x]); // quarter turn counterclockwise
        }
    }
});

const group = (label, cut, ...edges) => ({ label, cut, visible: cut - .3125, edges });

test('equal borders need one setting', () => {
    const { get, update } = setup();
    update({ ...design, matCuts: { top: 2, bottom: 2, left: 2, right: 2 },
        matGroups: [group('All four edges', 2, 'top', 'bottom', 'left', 'right')] }, true);
    get('plan-mat').click();
    assert.ok(get('guide-edges').hidden);
    assert.equal(get('guide-edges').children.length, 0);
    const [svg, instructions] = get('guide-view').children;
    assert.deepEqual(instructions.children.slice(0, 2).map(el => el.textContent), ['All four edges', '2″']);
    assert.match(instructions.children[2].textContent, /mark the top .*Set the guide once/);
    assert.deepEqual(svg.children.filter(el => el.tag === 'text').map(el => el.textContent), ['Guide', 'TOP']);
});

test('one button per different distance, starting again when the design changes', () => {
    const { get, update } = setup();
    const weighted = { ...design, matCuts: { top: 2, bottom: 2.5, left: 2, right: 2 },
        matGroups: [group('Top, left & right', 2, 'top', 'left', 'right'), group('Bottom', 2.5, 'bottom')] };
    update(weighted, true);
    get('plan-mat').click();
    const buttons = get('guide-edges').children;
    assert.ok(!get('guide-edges').hidden);
    assert.deepEqual(buttons.map(el => el.textContent), ['Top, left & right', 'Bottom']);
    const text = () => get('guide-view').children[1].children[2].textContent;
    assert.match(text(), /LEFT is on your right.*Repeat for the other edges in this group/);
    buttons[1].click();
    assert.doesNotMatch(text(), /Repeat/);
    assert.equal(buttons[1].attrs['aria-pressed'], 'true');
    update({ ...weighted, matCuts: design.matCuts, matGroups: design.matGroups }, true);
    get('plan-mat').click();
    assert.equal(get('guide-edges').children[0].attrs['aria-pressed'], 'true');
});

test('the window guide needs no stock and Back and Escape return focus to Workbench', () => {
    const { get, document, update } = setup(() => assert.fail('stock not entered'));
    assert.equal(document.activeElement, get('planner-back'));
    assert.ok(get('stock-results').hidden);
    assert.match(get('planner-sizes').textContent, /10″ × 14″.*6″ × 8″/);
    get('guide-edges').children[1].click();
    assert.equal(get('guide-view').children[1].children[1].textContent, '2.5″');
    get('planner-back').click();
    assert.equal(document.activeElement, get('plan-mat'));
    get('plan-mat').click();
    assert.equal(get('guide-edges').children[1].attrs['aria-pressed'], 'true');
    // Clicking plain text leaves focus on the body, outside the planner.
    document.activeElement = null;
    let stopped = 0;
    const escape = { key: 'Escape', preventDefault() {}, stopPropagation() { stopped++; } };
    document.keydown(escape);
    assert.equal(stopped, 1);
    assert.equal(document.activeElement, get('plan-mat'));
    assert.ok(!get('bench-main').hidden && get('mat-planner').hidden);
    document.keydown(escape);
    assert.equal(stopped, 1, 'a second Escape closes the Workbench dialog');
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

test('select a plan, display keep and save sizes, keep the sheet but restart the layouts on design change', () => {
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
    assert.equal(steps[1].children[2].children[0].textContent, 'Right offcut · 20″ × 11″');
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
    assert.equal(get('stock-height').value, '20');
    assert.equal(get('stock-width').value, '25');
    assert.equal(request.blankHeight, 11);
    assert.equal(get('stock-options').children[0].attrs['aria-pressed'], 'true');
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
    const { get } = setup(request => JSON.parse(matCutPlans(JSON.stringify(request))));
    get('stock-height').value = '10';
    get('stock-width').value = '14 1/2';
    get('stock-limit').value = '10';
    get('stock-fields').input();
    assert.equal(get('stock-status').textContent, '');
    assert.equal(get('stock-options').children.length, 1);
    const steps = get('stock-details').children[1].children;
    assert.equal(steps[0].textContent, 'Vertical only · 10″ × 14″');
    assert.equal(steps[1].children[2].children[0].textContent, 'Right offcut · 10″ × 1/2″');
    get('stock-limit').value = '9 15/16';
    get('stock-fields').input();
    assert.match(get('stock-status').textContent, /maximum pass/);
    get('stock-width').value = '14';
    get('stock-fields').input();
    assert.match(get('stock-details').children[1].children[0].textContent, /^Already sized/);
});

test('picker uses core defaults and preserves exact dimensions, orientation and cutter settings across unit changes', () => {
    let request;
    const { get, switchUnit, picker, pick, sizes } = setup(input => {
        request = input;
        return { plans: [plan] };
    });
    const common = () => picker.children.find(el => el.label === 'Common sizes');
    assert.equal(common().children[0].textContent, '32″ × 40″');
    get('planner-back').click();
    switchUnit();
    get('plan-mat').click();
    get('stock-limit').value = '800';
    get('stock-goal').value = 'repeat';
    get('stock-rotate').checked = false;
    get('stock-fields').input();
    assert.equal(common().children[0].textContent, '810 × 1198 mm');
    pick(common().children[1].value);
    assert.deepEqual(sizes.recent, [[599 / 25.4, 810 / 25.4]]);
    get('planner-back').click();
    switchUnit();
    get('plan-mat').click();
    assert.equal(get('stock-height').value, '23.58267717');
    get('stock-swap').click();
    assert.equal(request.stockHeight, 810 / 25.4);
    assert.equal(request.stockWidth, 599 / 25.4);
    assert.equal(request.maxPass, 800 / 25.4);
    assert.equal(request.allowRotation, false);
    assert.equal(request.prioritizeMatches, true);
    assert.equal(sizes.recent.length, 2);
});

test('remember only committed usable sheets and offer the latest unsaved sheet when empty', () => {
    const { get, sizes, update, pick } = setup(request => request.stockWidth < 14 ? { error: 'small' } : { plans: [plan] });
    get('stock-height').value = '20';
    for (const w of ['1', '18', '18 1/2']) {
        get('stock-width').value = w;
        get('stock-fields').input();
    }
    get('stock-fields').focusout({ relatedTarget: get('stock-height') });
    assert.equal(sizes.recent.length, 0);
    get('stock-fields').focusout({ relatedTarget: get('guide-edges') });
    assert.deepEqual(sizes.recent, [[20, 18.5]]);
    get('stock-width').value = '19';
    get('stock-fields').input();
    get('stock-options').children[0].click();
    assert.deepEqual(sizes.recent[0], [20, 19]);
    pick('save');
    get('stock-width').value = '10';
    get('stock-fields').input();
    get('planner-back').click();
    assert.deepEqual(sizes.recent, [[20, 18.5]]);
    pick('new');
    assert.equal(get('stock-last').textContent, 'Use last sheet · 20″ × 18 1/2″');
    get('stock-last').click();
    assert.ok(get('stock-last').hidden);
    assert.equal(get('stock-width').value, '18 1/2');
});

test('save a non-fitting sheet, manage/remove and recover from blocked storage without losing the plan', () => {
    const { get, sizes, picker, pick, document } = setup(() => ({ error: 'small' }), () => { throw Error('blocked'); });
    get('stock-height').value = '4 1/4';
    get('stock-width').value = '7';
    get('stock-fields').input();
    assert.match(picker.children[1].textContent, /Save 4 1\/4″ × 7″/);
    pick('save');
    assert.deepEqual(sizes.saved, [[4.25, 7]]);
    assert.equal(picker.children.find(el => el.tag === 'optgroup').label, 'Saved');
    assert.match(get('stock-storage').textContent, /only in this tab/);
    pick('manage');
    assert.ok(!get('stock-manager').hidden);
    get('stock-manager').children[0].children[1].children[1].click();
    assert.equal(sizes.saved.length, 0);
    assert.equal(document.activeElement, picker);
    assert.equal(get('stock-status').textContent, 'small');
    get('stock-width').value = 'bad';
    get('stock-fields').input();
    assert.ok(!picker.children.some(el => el.value === 'save'));
});

test('bookmark and unbookmark each offcut, activate saved sizes and remove without re-adding to Recent', () => {
    const { get, pick, picker, sizes } = setup(() => ({ plans: [plan] }));
    get('stock-height').value = '20';
    get('stock-width').value = '25';
    get('stock-fields').input();
    const steps = get('stock-details').children[1].children;
    const right = steps[1].children[2].children[1];
    const bottom = steps[2].children[2].children[1];
    right.click();
    bottom.click();
    assert.deepEqual(sizes.saved, [[10, 14], [20, 11]]);
    assert.equal(right.attrs['aria-pressed'], 'true');
    assert.equal(right.children[1].textContent, 'Saved');
    right.click();
    assert.equal(right.attrs['aria-pressed'], 'false');
    pick(picker.children.find(el => el.label === 'Saved').children[0].value);
    assert.equal(get('stock-height').value, '10');
    assert.equal(get('stock-width').value, '14');
    pick('manage');
    get('stock-manager').children[1].children[1].children[1].click();
    get('planner-back').click();
    get('planner-back').click();
    assert.deepEqual(sizes.recent, [[20, 25]]);
});

test('New sheet clears just the dimensions and returns focus to height', () => {
    const { get, document, sizes, picker, pick } = setup(() => ({ plans: [plan] }));
    const newSheet = () => picker.children.find(el => el.value === 'new');
    assert.ok(!newSheet());
    get('stock-height').value = '18';
    get('stock-fields').input();
    assert.equal(newSheet().textContent, 'New sheet');
    get('stock-width').value = '26';
    get('stock-limit').value = '30 1/2';
    get('stock-goal').value = 'repeat';
    get('stock-rotate').checked = false;
    get('stock-fields').input();
    pick('new');
    assert.deepEqual(sizes.recent, [[18, 26]]);
    assert.ok(!newSheet());
    assert.equal(document.activeElement, get('stock-height'));
    assert.equal(get('stock-width').value, '');
    assert.equal(get('stock-limit').value, '30 1/2');
    assert.equal(get('stock-goal').value, 'repeat');
    assert.equal(get('stock-rotate').checked, false);
    assert.ok(!get('stock-last').hidden);
});

test('focusing a filled stock input selects it for replacement without touching priority', () => {
    const { get } = setup();
    const target = get('stock-width');
    let selected = 0;
    target.select = () => selected++;
    get('stock-fields').focusin({ target });
    assert.equal(selected, 0);
    target.value = '27 5/8';
    get('stock-fields').focusin({ target });
    get('stock-fields').focusin({ target: get('stock-goal') });
    assert.equal(selected, 1);
});
