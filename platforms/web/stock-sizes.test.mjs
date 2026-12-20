import { test } from 'node:test';
import assert from 'node:assert/strict';
import { StockSizes, stockNumber } from './mat-planner.mjs';

function store() {
    const data = new Map();
    return () => ({ getItem: key => data.get(key) ?? null, setItem: (key, value) => data.set(key, value) });
}

test('stock is orientation sensitive, deduplicated by tolerance and capped at five recent sizes', () => {
    const storage = store();
    const stock = new StockSizes('sheet', storage);
    for (let i = 1; i <= 6; i++) stock.remember([i, 12]);
    stock.remember([4, 12]);
    assert.deepEqual(stock.recent, [[4, 12], [6, 12], [5, 12], [3, 12], [2, 12]]);
    stock.save([4 + 1e-9, 12]);
    stock.remember([4, 12]);
    stock.save([4, 12]);
    stock.save([12, 4]);
    const restored = new StockSizes('sheet', storage);
    assert.deepEqual(restored.saved, [[12, 4], [4 + 1e-9, 12]]);
    assert.equal(restored.recent.length, 4);
    restored.remove([4, 12]);
    assert.deepEqual(new StockSizes('sheet', storage).saved, [[12, 4]]);
});

test('common sizes use core order, metric first when active, excluding recent and saved', () => {
    const stock = new StockSizes('sheet', store());
    const presets = { inches: [[20, 30], [18, 24], [24, 36]], mm: [[599, 810]] };
    assert.deepEqual(stock.groups(true), []);
    stock.save([18, 24]);
    stock.remember([24, 36]);
    assert.deepEqual(stock.groups(false, presets), [
        ['Recent', [[24, 36]]], ['Saved', [[18, 24]]], ['Common sizes', [[20, 30]]],
    ]);
    assert.deepEqual(stock.groups(true, presets).at(-1)[1], [[599 / 25.4, 810 / 25.4], [20, 30]]);
});

test('blocked storage falls back to tab memory, malformed entries are ignored', () => {
    const blocked = new StockSizes('sheet', () => { throw Error('blocked'); });
    blocked.save([135, 160]);
    assert.ok(blocked.temporary);
    assert.deepEqual(blocked.saved, [[135, 160]]);
    const storage = store();
    storage().setItem('sheet', JSON.stringify({ version: 1,
        recent: [[1, 2], [3, 4], [null, 3], ['5', 6], 8], saved: [[1, 2], [1, 2], [3, 4, 5]] }));
    const stock = new StockSizes('sheet', storage);
    for (const size of [[Infinity, 1], [-1, 3], [0, 8], [1e7, 1], [1e-10, 1]]) stock.save(size);
    assert.deepEqual(stock.saved, [[1, 2]]);
    assert.deepEqual(stock.recent, [[3, 4]]);
});

test('editable size text preserves fractions and metric dimensions', () => {
    assert.equal(stockNumber(19.5, false), '19 1/2');
    assert.equal(stockNumber(1 / 64, false), '1/64');
    assert.equal(stockNumber(40, false), '40');
    assert.equal(stockNumber(1198 / 25.4, true), '1198');
    assert.equal(stockNumber(599 / 25.4, false), '23.58267717');
    assert.equal(stockNumber(1 / 25400000, false), '0.00000004');
});
