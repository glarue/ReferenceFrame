import assert from 'node:assert/strict';
import { test } from 'node:test';
import { attachWorkbench, benchPlan } from './workshop.mjs';

const job = {
    horizontalPiece: { outside_length: 17.25 }, verticalPiece: { outside_length: 13.25 },
    glazingThickness: .125, backingThickness: .125, fitted: [12.375, 16.375],
    matOpening: [7.75, 11.75], hasMat: true,
};
test('individual miter checks, optional parts and session invalidation', () => {
    const elements = {};
    const field = id => elements[id] ??= {
        addEventListener(kind, listener) { this[kind] = listener; },
        append(...children) { this.children.push(...children); },
        replaceChildren() { this.children = []; },
    };
    const updateBenchJob = attachWorkbench({
        document: {
            getElementById: field,
            createElement: () => ({ ...field('template'), children: [] }),
        },
        isMetric: () => false, formatDisplay: String, openDialog() {},
    });
    const button = field('open-bench');
    const rows = Array.from(benchPlan(job));
    assert.deepEqual(rows.map(([label]) => label),
        ['Top', 'Bottom', 'Left', 'Right', 'Glazing', 'Backing', 'Mat exterior', 'Mat window']);
    assert.equal(rows.at(-1)[1], job.matOpening);
    assert.equal(rows[4][1], job.fitted);
    const bare = { ...job, hasMat: false, glazingThickness: 0 };
    assert.deepEqual(Array.from(benchPlan(bare), row => row[0]), ['Top', 'Bottom', 'Left', 'Right', 'Backing']);
    updateBenchJob(job);
    button.click();
    const box = field('bench-rows').children[1].children[0];
    box.checked = true;
    box.change();
    updateBenchJob({ ...job, validation: { issues: [] } });
    button.click();
    assert.equal(field('bench-progress').textContent, '1 of 8 cut');
    updateBenchJob({ ...job, fitted: [12.374, 16.375] });
    button.click();
    assert.equal(field('bench-progress').textContent, '0 of 8 cut');
    assert.ok(!button.disabled);
    updateBenchJob(null);
    assert.ok(button.disabled);
});
