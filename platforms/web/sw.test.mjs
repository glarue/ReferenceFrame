import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const source = readFileSync(new URL('sw.js', import.meta.url), 'utf8');

for (const version of ['18', 'cd4ba290']) {
    test(`activation v${version} removes only obsolete ReferenceFrame caches`, async () => {
        const keep = [
            `referenceframe-wasm-v${version}`, `referenceframe-runtime-v${version}`,
            'other-app-v1', 'referenceframe-data-v1', 'referenceframe-wasm-preview',
        ];
        const names = new Set([...keep, 'referenceframe-wasm-v17', 'referenceframe-runtime-vcbe687d0']);
        const listeners = {};
        let claimed = false;
        const stamped = source.replace(/(const (?:CACHE_NAME|RUNTIME_CACHE) = '[^']+-v)[^']+/g,
            (_, prefix) => prefix + version);
        runInNewContext(stamped, {
            self: {
                addEventListener(event, handler) { listeners[event] = handler; },
                clients: { claim() { claimed = true; } },
            },
            caches: { keys: async () => [...names], delete: async name => names.delete(name) },
        });
        let task;
        listeners.activate({ waitUntil(promise) { task = promise; } });
        await task;
        assert.ok(claimed);
        assert.deepEqual([...names], keep);
    });
}
