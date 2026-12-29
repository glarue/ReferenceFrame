import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { applyWorkbenchColor, attachWorkbench, benchPlan, workbenchInk } from './workshop.mjs';

const job = {
    horizontalPiece: { outside_length: 17.25 }, verticalPiece: { outside_length: 13.25 },
    glazingThickness: .125, backingThickness: .125, fitted: [12.375, 16.375],
    matOpening: [7.75, 11.75], hasMat: true, matboardThickness: .0625,
    matCuts: { top: 2, bottom: 2.625, left: 2.3125, right: 2.3125 }, matCentered: false,
    matGroups: [
        { edges: ['top'], label: 'Top', visible: 1.6875, cut: 2 },
        { edges: ['bottom'], label: 'Bottom', visible: 2.3125, cut: 2.625 },
        { edges: ['left', 'right'], label: 'Left & right', visible: 2, cut: 2.3125 },
    ],
    totalWood: 64, artwork: [8, 12],
};
const square = { ...job, verticalPiece: job.horizontalPiece };

function setup(options = {}) {
    const elements = {};
    const createElement = tag => ({
        tag, children: [], dataset: {}, style: {},
        addEventListener(kind, listener) { this[kind] = listener; },
        append(...children) { this.children.push(...children); },
        replaceChildren(...children) { this.children = children; },
        setAttribute(name, value) { this[name] = value; },
        focus() { document.activeElement = this; },
    });
    const field = id => elements[id] ??= createElement(id);
    const document = { getElementById: field, createElement };
    const update = attachWorkbench({
        document, isMetric: () => false, formatDisplay: String, woodName: () => 'Oak',
        openDialog() {}, closeDialog() {}, ...options,
    });
    const row = id => field('bench-rows').children.find(node => node.dataset.part === id);
    const open = summary => { update(summary); field('open-bench').click(); };
    return { open, update, field, row, document };
}

test('combine rails only when unrounded long points match, omit absent panels', () => {
    const rows = benchPlan(job);
    assert.deepEqual(rows.map(r => [r.name, r.qty]), [
        ['Top & bottom', 2], ['Left & right', 2], ['Glazing', 1], ['Backing', 1],
        ['Mat outer', 1], ['Mat window', 1],
    ]);
    assert.equal(rows.at(-1).size, job.matOpening);
    assert.equal(rows[2].size, job.fitted);
    const bare = { ...square, hasMat: false, glazingThickness: 0, backingThickness: 0 };
    assert.deepEqual(benchPlan(bare), [{ id: 'square', name: 'All rails', size: 17.25, qty: 4 }]);
    assert.equal(benchPlan({ ...bare, verticalPiece: { outside_length: 17.25 + 1e-10 } }).length, 2);
});

test('pairs cycle through empty, partial, full and empty without clearing other cuts', () => {
    const { open, row, field } = setup();
    open(job);
    for (const id of ['horizontal', 'vertical']) {
        const button = row(id);
        assert.equal(button.tag, 'button');
        button.click();
        assert.equal(button.dataset.progress, 'partial');
        assert.deepEqual(button.children.at(-1).children.map(n => n.className), ['filled', '']);
        assert.match(button['aria-label'], /1 of 2 cut. Mark one/);
        button.click();
        assert.equal(button.dataset.progress, 'complete');
        assert.match(button['aria-label'], /2 of 2 cut. Clear this row/);
        button.click();
        assert.equal(button.dataset.progress, 'empty');
        assert.deepEqual(button.children.at(-1).children.map(n => n.className), ['', '']);
        assert.match(button['aria-label'], /0 of 2 cut. Mark one/);
        field('bench-undo').click();
        assert.equal(button.dataset.progress, 'complete');
        button.click();
        button.click();
        assert.equal(button.dataset.progress, 'partial');
    }
    row('matWindow').click();
    assert.equal(field('bench-progress').textContent, '3 of 8 cuts done');
    assert.equal(field('bench-track-fill').style.width, '37.5%');
    row('matWindow').click();
    assert.equal(row('matWindow').dataset.progress, 'empty');
});

test('Workbench describes the window position', () => {
    const { open, row } = setup();
    const lines = () => row('matWindow').children.find(n => n.className === 'bench-details')
        .children.filter(n => n.className === 'bench-edge').map(n => n.children.map(c => c.textContent ?? c));
    open(job);
    assert.match(row('matWindow')['aria-label'],
        /Off-center · from mat edges: Top 2, Bottom 2\.625, Left & right 2\.3125, 0 of 1 cut/);
    assert.deepEqual(lines(), [['Top', '2'], ['Bottom', '2.625'], ['Left & right', '2.3125']]);
    const even = { ...job, matCentered: true, matGroups: [
        { edges: ['top', 'bottom', 'left', 'right'], label: 'All four edges', visible: 2, cut: 2.3125 }] };
    open(even);
    assert.match(row('matWindow')['aria-label'], /Centered/);
    assert.deepEqual(lines(), [['All four edges', '2.3125']]);
});

test('Total wood closes the frame rails', () => {
    const { open, field } = setup();
    const order = () => field('bench-rows').children.map(n => n.dataset.part ?? n.className);
    open(job);
    const rows = order();
    assert.equal(rows.indexOf('bench-total'), rows.indexOf('vertical') + 1);
    assert.equal(rows[rows.indexOf('bench-total') + 1], 'bench-group');
    assert.equal(rows.at(-1), 'matWindow');
});

test('resetting a full square preserves other rows and undo restores all four', () => {
    const { open, field, row } = setup();
    open(square);
    row('backing').click();
    const rails = row('square');
    for (let i = 0; i < 5; i++) rails.click();
    assert.equal(rails.dataset.progress, 'empty');
    assert.match(rails['aria-label'], /0 of 4 cut/);
    assert.equal(row('backing').dataset.progress, 'complete');
    assert.equal(field('bench-progress').textContent, '1 of 8 cuts done');
    field('bench-undo').click();
    assert.equal(rails.dataset.progress, 'complete');
    assert.equal(field('bench-progress').textContent, '5 of 8 cuts done');
    field('bench-undo').click();
    assert.match(rails['aria-label'], /3 of 4 cut/);
});

test('square fills four segments in order, undo restores a clear and the previous cut', () => {
    const { open, row, field, document } = setup();
    open(square);
    const rails = row('square');
    for (let n = 1; n <= 4; n++) {
        rails.click();
        assert.deepEqual(rails.children.at(-1).children.map(node => node.className),
            [1, 2, 3, 4].map(i => i <= n ? 'filled' : ''));
    }
    for (const id of ['glazing', 'backing', 'matOuter', 'matWindow']) row(id).click();
    const progress = field('bench-progress');
    assert.equal(progress.textContent, 'All 8 cuts done');
    const clear = field('bench-clear');
    const undo = field('bench-undo');
    clear.focus();
    clear.click();
    assert.ok(clear.disabled);
    assert.equal(document.activeElement, undo);
    assert.equal(progress.textContent, '0 of 8 cuts done');
    undo.click();
    assert.equal(progress.textContent, 'All 8 cuts done');
    undo.click();
    assert.equal(row('matWindow').dataset.progress, 'empty');
    for (let n = 0; n < 7; n++) undo.click();
    assert.ok(undo.disabled);
    assert.equal(document.activeElement, field('bench-close'));
});

test('retain checks and history on reopen and revalidation, reset on design change or invalidation', () => {
    const { open, row, field, update } = setup();
    open(job);
    row('horizontal').click();
    field('bench-close').click();
    open({ ...job, validation: { issues: [] } });
    assert.equal(field('bench-progress').textContent, '1 of 8 cuts done');
    assert.ok(!field('bench-undo').disabled);
    open({ ...job, fitted: [12.374, 16.375] });
    assert.equal(field('bench-progress').textContent, '0 of 8 cuts done');
    assert.ok(field('bench-undo').disabled);
    row('glazing').click();
    update(null);
    assert.ok(field('open-bench').disabled);
    open(job);
    assert.equal(field('bench-progress').textContent, '0 of 8 cuts done');
});

test('render isolated artwork only on open, with an assembled frame in the header', () => {
    let calls = 0;
    const keys = ['frame', 'horizontal', 'vertical', 'square', 'glazing', 'backing', 'matOuter', 'matWindow'];
    const art = Object.fromEntries(keys.map(id => [id, '<svg id="' + id + '" fill="#121314"/>']));
    const { field, update, row, open } = setup({ getArt() { calls++; return art; } });
    update(job);
    assert.equal(calls, 0);
    open(job);
    for (const key of keys) {
        if (key === 'square') continue;
        const img = (key === 'frame' ? field('bench-frame') : row(key)).children[0];
        assert.equal(img.tag, 'img');
        assert.equal(img.alt, '');
        assert.equal(img.src, 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(art[key]));
    }
    row('horizontal').click();
    field('bench-undo').click();
    assert.equal(calls, 1);
    open(square);
    assert.equal(calls, 2);
    assert.ok(row('square').children[0].src.endsWith(encodeURIComponent(art.square)));
    assert.equal(field('bench-frame').children.length, 1);
});

test('art failures never block cuts or leave stale thumbnails on a new job', () => {
    let available = true;
    const { field, row, open } = setup({ getArt() {
        if (!available) throw Error('No renderer');
        return { frame: '<svg/>', horizontal: '<svg/>' };
    } });
    open(job);
    assert.equal(field('bench-frame').children.length, 1);
    available = false;
    open(square);
    assert.equal(field('bench-frame').children.length, 0);
    row('square').click();
    assert.equal(field('bench-progress').textContent, '1 of 8 cuts done');
});

test('reopening starts at the progress and rails even after scrolling to clear', () => {
    const { open, field, row } = setup();
    open(job);
    row('horizontal').click();
    field('bench-content').scrollTop = 480;
    open(job);
    assert.equal(field('bench-content').scrollTop, 0);
    assert.equal(field('bench-progress').textContent, '1 of 8 cuts done');
});

test('opening always starts on the checklist, never on a planner left from an earlier design', () => {
    const { open, field } = setup();
    field('bench-main').hidden = true;
    field('mat-planner').hidden = false;
    open(job);
    assert.ok(!field('bench-main').hidden && field('mat-planner').hidden);
});

test('a design changed from the mat plan redraws the open checklist and starts over', () => {
    let marked;
    const { open, update, row, field } = setup({ updatePlanner(_, __, count) { marked = count; } });
    let visible = true;
    field('bench-modal').classList = { contains: () => visible };
    open(job);
    row('horizontal').click();
    assert.equal(marked(), 1);
    update({ ...job, fitted: [12, 16] });
    assert.equal(marked(), 0);
    assert.match(row('glazing').children.at(-2).children[1].textContent, /^12 × 16$/);
    assert.match(field('bench-progress').textContent, /^0 of/);
    visible = false;
    update({ ...job, fitted: [11, 15] });
    assert.match(row('glazing').children.at(-2).children[1].textContent, /^12 × 16$/);
});

test('Workbench inks preserve distinct palette choices with contrast on tinted rows', () => {
    const presets = JSON.parse(readFileSync(new URL('../../core/data/presets.json', import.meta.url), 'utf8'));
    const colors = Object.values(presets.colors.palette).map(value => '#' + value);
    for (const dark of [true, false]) {
        const inks = colors.map(hex => workbenchInk(hex, dark));
        assert.equal(new Set(inks).size, colors.length);
        for (const ink of inks) {
            const [r,g,b] = ink.match(/[0-9]+/g).map(channel => {
                const v = Number(channel) / 255;
                return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
            });
            const light = r * 0.2126 + g * 0.7152 + b * 0.0722;
            const ratio = dark ? (light + .05) / (.05 + .05) : (.80 + .05) / (light + .05);
            assert.ok(ratio >= 4.5, ink);
        }
    }
});

test('Workbench color overrides reset independently to the theme defaults', () => {
    const vars = new Map();
    const style = { setProperty(key, value) {
        if (value) vars.set(key, value);
        else vars.delete(key);
    } };
    const hex = '#f9c74f';
    applyWorkbenchColor(style, 'modified', hex);
    for (const [role, name] of [['primary', 'primary'], ['success', 'success'], ['cutDimension', 'measurement']]) {
        applyWorkbenchColor(style, role, hex);
        assert.equal(vars.get('--bench-' + name + '-light'), workbenchInk(hex, false));
        assert.equal(vars.get('--bench-' + name + '-dark'), workbenchInk(hex, true));
        applyWorkbenchColor(style, role, null);
        assert.deepEqual([...vars], [['--bench-offcut', hex]]);
    }
    applyWorkbenchColor(style, 'modified', null);
    assert.equal(vars.size, 0);
});
