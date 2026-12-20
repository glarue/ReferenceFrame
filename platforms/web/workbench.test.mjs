import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const html = readFileSync(new URL('index.html', import.meta.url), 'utf8');
const code = html.slice(html.indexOf('function benchPlan('), html.indexOf('function updateBenchProgress('));
const job = {
    horizontalPiece: { outside_length: 17.25 }, verticalPiece: { outside_length: 13.25 },
    glazingThickness: .125, backingThickness: .125, fitted: [12.375, 16.375],
    matOpening: [7.75, 11.75], hasMat: true,
};
test('individual miter checks, optional parts and session invalidation', () => {
    const button = {};
    const { benchPlan, benchChecks, updateBenchJob } = runInNewContext(
        code + '({ benchPlan, benchChecks, updateBenchJob })',
        { document: { getElementById: () => button } });
    const rows = Array.from(benchPlan(job));
    assert.deepEqual(rows.map(([label]) => label),
        ['Top', 'Bottom', 'Left', 'Right', 'Glazing', 'Backing', 'Mat exterior', 'Mat window']);
    assert.equal(rows.at(-1)[1], job.matOpening);
    assert.equal(rows[4][1], job.fitted);
    const bare = { ...job, hasMat: false, glazingThickness: 0 };
    assert.deepEqual(Array.from(benchPlan(bare), row => row[0]), ['Top', 'Bottom', 'Left', 'Right', 'Backing']);
    updateBenchJob(job);
    benchChecks.add('Top');
    updateBenchJob({ ...job, validation: { issues: [] } });
    assert.deepEqual([...benchChecks], ['Top']);
    updateBenchJob({ ...job, fitted: [12.374, 16.375] });
    assert.equal(benchChecks.size, 0);
    assert.ok(!button.disabled);
    updateBenchJob(null);
    assert.ok(button.disabled);
});
