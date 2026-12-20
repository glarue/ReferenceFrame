import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const html = readFileSync(new URL('index.html', import.meta.url), 'utf8');
const code = html.slice(html.indexOf('class SessionEdits'), html.indexOf('const edits = new SessionEdits'));
const SessionEdits = runInNewContext(code + 'SessionEdits');

test('multiple keystrokes and simultaneous dimensions are one edit', () => {
    const edits = new SessionEdits();
    edits.record('8x12');
    for (const input of ['', '1x1.5', '16x24']) edits.record(input, true);
    assert.ok(edits.canUndo);
    edits.commit();
    assert.equal(edits.step(-1), '8x12');
    assert.equal(edits.step(-1), null);
    assert.equal(edits.step(1), '16x24');
    assert.equal(edits.step(1), null);
});

test('no-op preserves redo and a new edit branches', () => {
    const edits = new SessionEdits();
    edits.record('base');
    edits.record('fit');
    edits.step(-1);
    edits.record('base');
    edits.record('partial', true);
    edits.record('base', true);
    edits.commit();
    assert.ok(edits.canRedo);
    edits.record('flip');
    assert.ok(!edits.canRedo);
    assert.equal(edits.step(-1), 'base');
});

test('bound includes current state and reset drops the previous project', () => {
    const edits = new SessionEdits(2);
    for (const name of ['one', 'two', 'three', 'four']) edits.record(name);
    assert.equal(edits.step(-1), 'three');
    assert.equal(edits.step(-1), 'two');
    assert.ok(!edits.canUndo);
    edits.reset();
    edits.record('import');
    assert.ok(!edits.canUndo);
    assert.ok(!edits.canRedo);
});
