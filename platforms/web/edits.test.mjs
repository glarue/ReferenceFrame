import assert from 'node:assert/strict';
import { test } from 'node:test';
import { attachSessionEdits, SessionEdits } from './workshop.mjs';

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

test('shortcuts leave native editing and dialogs alone, then restore one snapshot', () => {
    const events = {};
    const button = { addEventListener() {} };
    const doc = {
        getElementById: () => button,
        addEventListener: (name, fn) => { events[name] = fn; },
    };
    let modal = false;
    let current = { height: 8 };
    const api = attachSessionEdits({
        document: doc, dimensionInputIds: [], modalOpen: () => modal,
        editSnapshot: () => JSON.stringify(current),
        applySnapshot(value) {
            current = value;
            api.observeEdit();
        },
    });
    api.observeEdit();
    current = { height: 16 };
    api.observeEdit();
    let captured = 0;
    function key(input, shiftKey = false) {
        events.keydown({
            key: 'z', ctrlKey: true, shiftKey, target: { closest: () => input },
            preventDefault: () => captured++,
        });
    }
    key(true);
    modal = true;
    key(false);
    assert.equal(captured, 0);
    assert.equal(current.height, 16);
    modal = false;
    key(false);
    assert.equal(current.height, 8);
    key(false, true);
    assert.equal(current.height, 16);
    assert.equal(captured, 2);
});
