// Run after ./build_wasm.sh with node --test platforms/web/cut-sheet.test.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';
import { borderRows } from './workshop.mjs';
import init, { WasmFrameDesign } from './pkg/referenceframe_wasm.js';

const read = path => readFileSync(new URL(path, import.meta.url));
await init({ module_or_path: read('pkg/referenceframe_wasm_bg.wasm') });
const html = read('index.html').toString();
const exportCode = html.slice(html.indexOf('window.exportPdf ='), html.indexOf('async function addQrCode('));
const printCode = html.slice(html.indexOf('window.printDesign ='), html.indexOf("window.addEventListener('beforeprint'"));

test('without a validated design, no printing, PDF library request or clipboard copy', async () => {
    const errors = [];
    const context = {
        currentDesign: null, document: { getElementById: () => ({}) }, window: {},
        showExportError: message => errors.push(message), hideExportError() {},
        setTimeout() {}, console: { error() {} }, alert: message => errors.push(message),
    };
    runInNewContext(printCode + exportCode, context);
    context.window.printDesign();
    await context.window.exportPdf();
    await context.window.copySummary();
    assert.match(errors[0], /Resolve/);
    assert.match(errors[1], /Resolve/);
    assert.match(errors[2], /Calculate/);
});

for (const [style, top, sides, margin, metric, shift = 0] of [
    ['rabbet', 2, 2, 1/16, false],
    ['rabbet', 1.5, 2, 0, true],
    ['rabbet', 2, 2, 1/16, false, .25],
    ['rabbet', 0, 0, 1/16, false],
    ['sight_size', 0, 0, 1/16, true],
]) {
    test(`cut sheet ${style} borders ${top}/${sides} margin ${margin} shift ${shift}`, () => {
        const design = new WasmFrameDesign(8, 12);
        Object.assign(design, {
            frameStyle: style, matBottomWeight: shift, matWidthTopBottom: top, matWidthSides: sides,
            matOverlap: 1/8, rabbetWidth: 3/8, assemblyMargin: margin,
        });
        const fmt = n => metric ? (n * 25.4).toFixed(2) + ' mm' : n + '"';
        const summary = JSON.parse(design.getWorkshopSummary(1/8, 1/16, null, metric));
        assert.ok(!summary.validation.issues.some(issue => issue.severity === 'Error'));
        const context = {
            window: {}, borderRows, currentSummary: summary, currentUnit: metric ? 'mm' : 'inches',
            formatDisplay: fmt,
        };
        runInNewContext(exportCode, context);
        const text = context.buildTextSummary();
        const rows = [];
        const pdf = {
            setFont() {}, setFontSize() {}, setTextColor() {},
            getTextWidth: value => value.length * 2,
            text: (value, x, y) => rows.push({ value, x, y }),
        };
        context.addTextContent(pdf, 197, { summary, fmt, unitMm: metric });
        const values = rows.map(row => row.value);
        const [h, w] = design.getFittedComponentDimensions();
        assert.ok(text.includes(`Cut to fit: ${fmt(h)} × ${fmt(w)}`));
        assert.ok(text.includes('long point to long point'));
        assert.equal(text.includes('Mat window:'), top > 0);
        assert.ok(values.includes('Long point to long point'));
        assert.ok(values.includes('Rabbet seat:'));
        assert.equal(values.includes('Mat window:'), top > 0);
        assert.equal(values[values.indexOf('Cut to fit:') + 1], fmt(h).replace(/ mm$|"$/, '') + ' × ' + fmt(w).replace(' mm', 'mm'));
        assert.ok(rows.every(row => row.y < 258), 'text stays above the QR label');
        if (top === 2) {
            assert.deepEqual([h, w], [12.375, 16.375]);
            if (shift) {
                assert.ok(text.includes('From cut edge (top): 2.0625"'));
                assert.ok(text.includes('Visible border (bottom): 2.25"'));
                assert.equal(values[values.indexOf('From edge bottom:') + 1], '2.5625"');
            } else {
                assert.ok(text.includes('From cut edge: 2.3125"'));
                assert.equal(values[values.indexOf('From each edge:') + 1], '2.3125"');
            }
        }
        design.free();
    });
}

test('a legacy configuration recenters a weighted mat', () => {
    const configCode = html.slice(html.indexOf('function applyConfigToForm('), html.indexOf('function loadConfigIntoForm('));
    const inputs = { 'mat-bottom-weight': .5 };
    const context = {
        document: { getElementById: () => ({}) },
        setDimensionValue: (id, value) => { inputs[id] = value; },
        setMatWidths() {},
    };
    runInNewContext(configCode, context);
    context.applyConfigToForm({ mat_width: 2 });
    assert.equal(inputs['mat-bottom-weight'], 0);
    context.applyConfigToForm({ mat_width_tb: 2, mat_width_lr: 2, mat_bottom_weight: .25 });
    assert.equal(inputs['mat-bottom-weight'], .25);
});

test('the PDF timestamp stays clear of the QR image', async () => {
    const code = html.slice(html.indexOf('async function addQrCode('), html.indexOf('function getCurrentConfig('));
    const rows = [];
    let qr;
    const pdf = {
        setFont() {}, setFontSize() {}, setTextColor() {}, textWithLink() {},
        getTextWidth: value => value.length * 2,
        text: (value, x, y, options) => rows.push({ value, x, y, align: options?.align }),
        addImage: (_, type, x, y, width, height) => { qr = { x, y, width, height }; },
    };
    const context = {
        window: { location: { origin: 'https://example.org', pathname: '/' } },
        generateSharePayload: () => 'test', generateQrCodeDataUrl: () => 'test',
    };
    runInNewContext(code, context);
    await context.addQrCode(pdf, { summary: {} });
    context.addPdfFooter(pdf);
    assert.ok(qr);
    assert.ok(rows.some(row => /\d{4}-\d{2}-\d{2}/.test(row.value)));
    for (const row of rows) {
        if (row.y < qr.y || row.y > qr.y + qr.height) continue;
        const right = row.x + (row.align === 'right' ? 0 : pdf.getTextWidth(row.value));
        assert.ok(right < qr.x - 3, `Footer overlaps the QR code: ${row.value}`);
    }
});
