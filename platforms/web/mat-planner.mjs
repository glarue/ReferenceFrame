// All dimensions stay in inches until display. SVG diagrams are decorative;
// their cut sequence, measurements and orientation are also available as text.
// The front's edges clockwise from the bench's left, with the mat face down and
// its top up. Turning the board over swaps left and right.
const faceDown = ['right', 'top', 'left', 'bottom'];

function svgElement(doc, tag, attrs, text) {
    const el = doc.createElementNS('http://www.w3.org/2000/svg', tag);
    for (const [key, value] of Object.entries(attrs)) el.setAttribute(key, value);
    if (text !== undefined) el.textContent = text;
    return el;
}

export function stockDiagram(doc, stock, plan, mini = false) {
    const scale = Math.min(220 / stock.stockWidth, 160 / stock.stockHeight);
    const width = stock.stockWidth * scale;
    const height = stock.stockHeight * scale;
    const x = (240 - width) / 2;
    const y = (180 - height) / 2;
    const svg = svgElement(doc, 'svg', { viewBox: '0 0 240 180', 'aria-hidden': true });
    const draw = (tag, attrs, text) => svg.append(svgElement(doc, tag, attrs, text));
    draw('rect', { x, y, width, height, class: 'stock-sheet' });
    draw('rect', { x, y, width: plan.blankWidth * scale, height: plan.blankHeight * scale, class: 'stock-blank' });
    for (const offcut of plan.offcuts) {
        for (const blank of offcut.blanks) {
            // The solver locates each future blank relative to its own offcut.
            const pad = Math.min(2, Math.min(blank.width, blank.height) * scale / 8);
            draw('rect', {
                x: x + (offcut.x + blank.x) * scale + pad,
                y: y + (offcut.y + blank.y) * scale + pad,
                width: blank.width * scale - 2 * pad, height: blank.height * scale - 2 * pad,
                class: 'stock-future',
            });
        }
    }
    plan.cuts.forEach(({ vertical, keep, pass }, i) => {
        const x1 = x + (vertical ? keep * scale : 0);
        const y1 = y + (vertical ? 0 : keep * scale);
        const x2 = x1 + (vertical ? 0 : pass * scale);
        const y2 = y1 + (vertical ? pass * scale : 0);
        draw('line', { x1, y1, x2, y2, 'stroke-width': mini && !i ? 4 : 2 });
        if (mini) return;
        const cx = vertical ? x1 : x + plan.blankWidth * scale / 2;
        const cy = vertical ? y + plan.blankHeight * scale / 2 : y1;
        draw('circle', { cx, cy, r: 10, class: 'stock-number' });
        draw('text', { x: cx, y: cy + 5 }, i + 1);
    });
    return svg;
}

/** Distances as seen on the bench, face down, with `edge` on the left guide. */
export function guideLayout({ fitted, matCuts }, edge) {
    const turns = faceDown.indexOf(edge);
    const ring = faceDown.map((_, i) => faceDown[(turns + i) % 4]);
    const [left, above, right, below] = ring.map(name => matCuts[name]);
    const positionOf = name => ['left', 'top', 'right', 'bottom'][ring.indexOf(name)];
    // Odd quarter turns swap height and width.
    return {
        width: fitted[1 - turns % 2], height: fitted[turns % 2],
        left, above, right, below, topPosition: positionOf('top'), leftPosition: positionOf('left'),
    };
}

function guideDiagram(doc, layout, markLeft) {
    const scale = Math.min(200 / layout.width, 166 / layout.height);
    const width = layout.width * scale;
    const height = layout.height * scale;
    const x = 50 + (200 - width) / 2;
    const y = (210 - height) / 2;
    const left = x + layout.left * scale;
    const top = y + layout.above * scale;
    const bottom = y + height - layout.below * scale;
    const right = x + width - layout.right * scale;
    const svg = svgElement(doc, 'svg', { viewBox: '0 0 275 210', 'aria-hidden': true });
    const draw = (tag, attrs, text) => svg.append(svgElement(doc, tag, attrs, text));
    draw('rect', { x: x - 20, y, width: 20, height, class: 'stock-rail' });
    draw('rect', { x, y, width, height, class: 'stock-blank' });
    draw('rect', { x: left, y: top, width: right - left, height: bottom - top, class: 'stock-window' });
    draw('line', { x1: left, x2: left, y1: top, y2: bottom, 'stroke-width': 3 });
    for (const cy of [top, bottom]) draw('circle', { cx: left, cy, r: 4 });
    draw('text', { transform: `translate(${x - 31} 105) rotate(-90)` }, 'Guide');
    const mark = (name, position) => {
        const [tx, ty, angle] = {
            top: [150, y - 6, 0], left: [x - 5, 105, -90],
            bottom: [150, y + height + 17, 0], right: [x + width + 7, 105, 90],
        }[position];
        draw('text', { transform: `translate(${tx} ${ty}) rotate(${angle})` }, name);
    };
    mark('TOP', layout.topPosition);
    if (markLeft) mark('LEFT', layout.leftPosition);
    return svg;
}

function describe(plan) {
    if (!plan.cuts.length) return 'Already sized';
    return (plan.cuts[0].vertical ? 'Vertical' : 'Horizontal') +
        (plan.cuts.length === 2 ? ' first' : ' only');
}

// A size is an ordered [height, width] pair in inches, including metric stock.
// Keep machine precision separate from editable text and display formatting.
export function stockNumber(inches, metric) {
    if (!Number.isFinite(inches) || inches <= 0) return '';
    if (!metric) {
        const count = Math.round(inches * 64);
        if (count && Math.abs(count / 64 - inches) < 1e-9) {
            const whole = Math.floor(count / 64);
            let numerator = count % 64;
            if (!numerator) return String(whole);
            let denominator = 64;
            while (numerator % 2 === 0) {
                numerator /= 2;
                denominator /= 2;
            }
            return (whole ? whole + ' ' : '') + numerator + '/' + denominator;
        }
    }
    return (metric ? inches * 25.4 : inches).toFixed(8).replace(/\.?0+$/, '');
}

function validSize(size) {
    // The Rust planner accepts lengths from one nanometre to 1e6 inches.
    return Array.isArray(size) && size.length === 2 &&
        size.every(n => Number.isFinite(n) && Math.round(n * 25400000) >= 1 && n <= 1e6);
}

function same(a, b) {
    return a.every((n, i) => Math.abs(n - b[i]) < 1e-8);
}

function uniqueSizes(list, exclude = []) {
    const sizes = [];
    if (Array.isArray(list)) {
        for (const size of list) {
            if (validSize(size) && !exclude.some(s => same(s, size)) &&
                !sizes.some(s => same(s, size))) sizes.push(size);
        }
    }
    return sizes;
}

export class StockSizes {
    constructor(key, storage = () => globalThis.localStorage) {
        this.key = key;
        this.storage = storage;
        this.saved = [];
        this.recent = [];
        this.used = null;
        this.temporary = false;
        try {
            const data = JSON.parse(storage().getItem(key));
            if (data?.version === 1) {
                this.saved = uniqueSizes(data.saved);
                this.recent = uniqueSizes(data.recent, this.saved).slice(0, 5);
                this.used = validSize(data.last) ? data.last : null;
            }
        } catch {
            this.temporary = true;
        }
    }

    persist() {
        const { saved, recent, used } = this;
        try {
            this.storage().setItem(this.key, JSON.stringify({ version: 1, saved, recent, last: used }));
            this.temporary = false;
        } catch {
            // Retain edits in this tab if storage is blocked or full.
            this.temporary = true;
        }
    }

    isSaved(size) { return this.saved.some(s => same(s, size)); }

    // The sheet used last. Recent leaves out saved sizes.
    get last() { return this.used ?? this.recent[0] ?? null; }

    remember(size) {
        if (!validSize(size) || this.last && same(this.last, size)) return;
        this.used = size;
        if (!this.isSaved(size)) {
            this.recent = [size, ...this.recent.filter(s => !same(s, size))].slice(0, 5);
        }
        this.persist();
    }

    save(size) {
        if (!validSize(size) || this.isSaved(size)) return;
        this.saved.unshift(size);
        this.recent = this.recent.filter(s => !same(s, size));
        this.persist();
    }

    remove(size) {
        this.saved = this.saved.filter(s => !same(s, size));
        this.recent = this.recent.filter(s => !same(s, size));
        if (this.used && same(this.used, size)) this.used = null;
        this.persist();
    }

    groups(metric, presets) {
        const mm = metric ? uniqueSizes(presets?.mm).map(pair => pair.map(n => n / 25.4)) : [];
        const common = uniqueSizes([...mm, ...uniqueSizes(presets?.inches)], [...this.saved, ...this.recent]);
        return [['Recent', this.recent], ['Saved', this.saved], ['Common sizes', common]]
            .filter(([, sizes]) => sizes.length);
    }
}

// The mat sheet and cutter in use, shared by the design form and the plan.
// They belong to the bench, so they are never saved with a design.
export class MatSheet {
    constructor(size = null) {
        this.size = size;
        this.maxPass = null;
        this.allowRotation = true;
        this.listeners = [];
    }

    set(values) {
        Object.assign(this, values);
        for (const listener of this.listeners) listener();
    }
}

function stockLabel([height, width], metric) {
    const h = stockNumber(height, metric);
    const w = stockNumber(width, metric);
    return metric ? `${h} × ${w} mm` : `${h}″ × ${w}″`;
}

function option(document, value, label) {
    const item = document.createElement('option');
    item.textContent = label;
    item.value = value;
    return item;
}

// Append the size groups to a select. Each option's value indexes the result.
function appendSizes(document, picker, sizes, metric, presets) {
    const menu = [];
    for (const [name, list] of sizes.groups(metric, presets)) {
        const group = document.createElement('optgroup');
        group.label = name;
        for (const size of list) {
            group.append(option(document, String(menu.push(size) - 1), stockLabel(size, metric)));
        }
        picker.append(group);
    }
    return menu;
}

const mats = n => `${n} mat${n === 1 ? '' : 's'}`;

// Visible borders by edge
const bordersOf = ({ matGroups }) => Object.fromEntries(
    matGroups.flatMap(({ edges, visible }) => edges.map(edge => [edge, visible])));

const bordersText = ({ matGroups }, borders, fmt) => matGroups.length === 1
    ? fmt(borders.top) + ' all round'
    : matGroups.map(({ label, edges }) => `${label} ${fmt(borders[edges[0]])}`).join(' · ');

// Uneven borders lose different amounts.
const narrowerText = ({ matGroups }, { trim }, fmt) =>
    `${matGroups.length > 1 ? 'up to ' : ''}${fmt(trim)} narrower`;

// A tight step still works, but a trimmed or undersized sheet would not do.
function spareText({ matGroups }, { borders, roomier }, fmt) {
    if (!roomier) return 'No spare material';
    const change = matGroups.length === 1 ? `${fmt(roomier.borders.top)} borders leave`
        : `${fmt(borders.top - roomier.borders.top)} less on each border leaves`;
    return `No spare material. ${change} ${fmt(roomier.spare)} per mat.`;
}

// How much narrower the borders must be for `sheet` to yield more mats. Keep
// the last answer: a sheet of small mats takes a while to compare.
function borderFitter(solveBorders) {
    let asked;
    let answer;
    return (summary, sheet, metric) => {
        const [blankHeight, blankWidth] = summary.fitted;
        const [stockHeight, stockWidth] = sheet.size;
        const request = { blankHeight, blankWidth, stockHeight, stockWidth,
            maxPass: sheet.maxPass, allowRotation: sheet.allowRotation, prioritizeMatches: true,
            borders: bordersOf(summary), metric };
        const key = JSON.stringify(request);
        if (key !== asked) {
            let response;
            try {
                response = solveBorders(request);
            } catch {
                response = { error: 'Could not compare narrower borders.' };
            }
            answer = { count: response.count ?? null, reason: response.error ?? response.reason, fits: response.fits ?? [] };
            asked = key;
        }
        return answer;
    };
}

// One row per step: its fullest layout, borders, frame size and a Use button.
function borderFitRows(document, summary, stock, fits, format, onUse) {
    // Never break a line inside a measurement such as 1 13/16".
    const fmt = n => format(n).replaceAll(' ', '\u00a0');
    const node = (tag, text = '') => {
        const el = document.createElement(tag);
        el.textContent = text;
        return el;
    };
    const [stockHeight, stockWidth] = stock;
    const rows = fits.map(fit => {
        const row = node('div');
        row.className = 'border-fit-row';
        const frame = [fit.blankHeight, fit.blankWidth].map((n, i) => fmt(summary.outside[i] - summary.fitted[i] + n));
        const details = node('div');
        details.append(node('b', mats(fit.count) + ' per sheet'),
            node('small', bordersText(summary, fit.borders, fmt)),
            node('small', 'Frame ' + frame.join(' × ')));
        if (fit.tight) details.append(node('small', spareText(summary, fit, fmt)));
        const use = node('button', 'Use');
        use.type = 'button';
        use.setAttribute('aria-label', `Use borders for ${mats(fit.count)} per sheet`);
        use.addEventListener('click', () => onUse(fit));
        row.append(stockDiagram(document, { stockHeight, stockWidth }, fit.plan, true), details, use);
        return row;
    });
    return [...rows, node('small', 'The artwork stays the same size and the frame gets smaller.')];
}

// How many of these mats a sheet yields, beside the borders, where the frame
// can still change size.
export function attachSheetFit({ document, isMetric, formatDisplay, openDialog, closeDialog, measuredInches,
    solveBorders, sizes, getPresets, sheet, applyBorders }) {
    const field = id => document.getElementById(id);
    const row = field('mat-sheet-row');
    const form = field('sheet-form');
    const picker = field('sheet-picker');
    const inputs = [field('sheet-height'), field('sheet-width')];
    const findFits = borderFitter(solveBorders);
    let summary = null;
    let presets;
    let menu = [];
    // Keep exact values when only the other side changes.
    let size = null;
    let shown = [];

    function updateRow() {
        row.hidden = !summary?.hasMat;
        if (row.hidden) return;
        const metric = isMetric();
        const { count = null, fits = [] } = sheet.size ? findFits(summary, sheet, metric) : {};
        let text = 'Fit to a mat sheet…';
        let hint = '';
        if (count !== null) {
            const label = stockLabel(sheet.size, metric) + ' sheet';
            text = count ? `${mats(count)} per ${label}` : `Can’t be cut from a ${label}`;
            if (fits.length) {
                hint = `${count ? fits[0].count : 'Fits'} with borders ` +
                    narrowerText(summary, fits[0], n => formatDisplay(n, metric));
            }
        }
        field('mat-sheet-text').textContent = text;
        field('mat-sheet-hint').textContent = hint;
    }

    function showFits() {
        const now = field('sheet-now');
        const results = field('sheet-fits');
        const line = (tag, text) => {
            const el = document.createElement(tag);
            el.textContent = text;
            return el;
        };
        results.replaceChildren();
        const metric = isMetric();
        if (!size) {
            const empty = inputs.some(input => !input.value.trim());
            now.replaceChildren(line('small', empty ? 'Enter the sheet size to see how many mats it holds.'
                : metric ? 'Enter positive dimensions in millimetres.'
                    : 'Enter positive dimensions in inches, such as 16 1/2.'));
            return;
        }
        const fmt = n => formatDisplay(n, metric);
        const { count, reason, fits } = findFits(summary, sheet, metric);
        now.replaceChildren(
            line('b', count ? `Borders now: ${mats(count)} per sheet` : reason ?? 'The mat doesn’t fit.'),
            line('small', bordersText(summary, bordersOf(summary), fmt)));
        if (fits.length) {
            results.replaceChildren(...borderFitRows(document, summary, size, fits, fmt, fit => {
                closeDialog('sheet-modal');
                applyBorders(fit.borders);
            }));
        } else if (count !== null) {
            results.append(line('small', count ? 'Narrower borders give no more mats, down to half their width.'
                : 'Borders half as wide would not fit either.'));
        }
    }

    function writeSize(next) {
        size = next;
        shown = inputs.map((input, i) => input.value = size ? stockNumber(size[i], isMetric()) : '');
    }

    function refreshPicker() {
        picker.replaceChildren(option(document, '', 'Sizes…'));
        menu = appendSizes(document, picker, sizes, isMetric(), presets);
        picker.value = '';
    }

    row.addEventListener('click', () => {
        presets ??= getPresets() ?? {};
        const metric = isMetric();
        inputs.forEach(input => input.inputMode = metric ? 'decimal' : 'text');
        for (const id of ['sheet-height-unit', 'sheet-width-unit']) field(id).textContent = metric ? '(mm)' : '(in)';
        writeSize(sheet.size);
        refreshPicker();
        showFits();
        openDialog('sheet-modal');
    });
    form.addEventListener('input', () => {
        const metric = isMetric();
        const next = inputs.map((input, i) => size && input.value === shown[i] ? size[i]
            : input.value.trim() ? measuredInches(input.value, metric) : null);
        shown = inputs.map(input => input.value);
        size = validSize(next) ? next : null;
        if (size) sheet.set({ size });
        showFits();
    });
    picker.addEventListener('input', event => event.stopPropagation());
    picker.addEventListener('change', () => {
        const next = menu[picker.value];
        picker.value = '';
        if (!next) return;
        writeSize(next);
        sizes.remember(next);
        sheet.set({ size: next });
        refreshPicker();
        showFits();
    });
    form.addEventListener('submit', event => {
        event.preventDefault();
        closeDialog('sheet-modal');
    });
    // However the panel closes, keep the finished size and not its keystrokes.
    const finish = () => {
        if (size) sizes.remember(size);
        size = null;
    };
    field('sheet-modal').addEventListener('close', finish);
    document.defaultView?.addEventListener('pagehide', finish);
    sheet.listeners.push(updateRow);

    return next => {
        summary = next;
        updateRow();
    };
}

export function attachMatPlanner({ document, isMetric, formatDisplay, measuredInches, solve, sizes, getPresets,
    sheet = new MatSheet(), solveBorders, applyBorders, undoEdit, confirm }) {
    const field = id => document.getElementById(id);
    const page = field('mat-planner');
    const bench = field('bench-main');
    const open = field('plan-mat');
    const back = field('planner-back');
    const options = field('stock-options');
    const details = field('stock-details');
    const status = field('stock-status');
    const edgeButtons = field('guide-edges');
    const inputs = ['stock-height', 'stock-width', 'stock-limit'].map(field);
    const picker = field('stock-picker');
    const manager = field('stock-manager');
    const last = field('stock-last');
    const fitPanel = field('border-fit');
    const fitToggle = field('border-fit-toggle');
    const fitDone = field('border-fit-done');
    const findFits = solveBorders && borderFitter(solveBorders);
    let markedCuts = () => 0;
    let showFullest = false;
    // Keep exact values when only another field or the display unit changes.
    const raw = [null, null, null];
    const displayed = ['', '', ''];
    let pending = false;
    let hasPlan = false;
    let menu = [];
    let presets;
    let offcutButtons = [];
    let design;
    let selected = 0;
    let group = 0;
    let metric;
    const fmt = n => formatDisplay(n, metric);
    const pair = (h, w) => fmt(h) + ' × ' + fmt(w);
    function node(tag, text = '') {
        const el = document.createElement(tag);
        el.textContent = text;
        return el;
    }

    function writeInput(i, value, text = stockNumber(value, metric)) {
        raw[i] = value;
        displayed[i] = inputs[i].value = text;
    }

    function readInputs() {
        inputs.forEach((input, i) => {
            if (input.value === displayed[i]) return;
            if (i < 2) pending = true;
            displayed[i] = input.value;
            raw[i] = input.value.trim() ? measuredInches(input.value, metric) : null;
        });
    }

    function refreshSizes() {
        const size = raw.slice(0, 2);
        picker.replaceChildren(option(document, '', 'Sizes…'));
        if (validSize(size) && !sizes.isSaved(size)) picker.append(option(document, 'save', 'Save ' + stockLabel(size, metric)));
        if (displayed[0] || displayed[1]) picker.append(option(document, 'new', 'New sheet'));
        menu = appendSizes(document, picker, sizes, metric, presets);
        if (sizes.saved.length || sizes.recent.length) picker.append(option(document, 'manage', 'Manage sizes…'));
        picker.value = '';
        last.hidden = !sizes.recent.length || !!displayed[0] || !!displayed[1];
        if (!last.hidden) last.textContent = 'Use last sheet · ' + stockLabel(sizes.recent[0], metric);
        field('stock-storage').textContent = sizes.temporary
            ? 'Browser storage unavailable. Size changes will last only in this tab.' : '';
        for (const update of offcutButtons) update();
    }

    // Do not add intermediate keystrokes or unusable sheets to Recent.
    function remember() {
        if (!pending || !hasPlan) return;
        pending = false;
        sizes.remember(raw.slice(0, 2));
        refreshSizes();
    }

    function showManager(visible) {
        manager.hidden = !visible;
        field('planner-main').hidden = visible;
        field('planner-title').textContent = visible ? 'Stock sizes' : 'Mat cutting plan';
        back.setAttribute('aria-label', visible ? 'Back to mat cutting plan' : 'Back to Workbench');
        if (visible) {
            manager.replaceChildren();
            for (const [name, list] of [['Recent', sizes.recent], ['Saved', sizes.saved]]) {
                if (!list.length) continue;
                const section = node('section');
                section.append(node('h4', name));
                for (const size of list) {
                    const row = node('div');
                    const use = node('button');
                    use.append(node('span', stockLabel(size, metric)));
                    use.type = 'button';
                    use.setAttribute('aria-pressed', String(same(size, raw)));
                    use.addEventListener('click', () => useSheet(size));
                    const remove = node('button', 'Remove');
                    remove.type = 'button';
                    remove.setAttribute('aria-label', `Remove ${stockLabel(size, metric)} from ${name}`);
                    remove.addEventListener('click', () => {
                        if (same(size, raw)) pending = false;
                        sizes.remove(size);
                        refreshSizes();
                        showManager(!!(sizes.recent.length || sizes.saved.length));
                    });
                    row.append(use, remove);
                    section.append(row);
                }
                manager.append(section);
            }
            field('planner-content').scrollTop = 0;
            back.focus();
        } else {
            picker.focus();
        }
    }

    function useSheet(size) {
        remember();
        writeInput(0, size[0]);
        writeInput(1, size[1]);
        pending = true;
        layouts();
        remember();
        if (!manager.hidden) showManager(false);
        picker.focus();
    }

    picker.addEventListener('change', () => {
        const key = picker.value;
        picker.value = '';
        if (key === 'save') {
            sizes.save(raw.slice(0, 2));
            pending = false;
            refreshSizes();
        } else if (key === 'new') {
            remember();
            writeInput(0, null);
            writeInput(1, null);
            pending = false;
            selected = 0;
            layouts();
            inputs[0].focus();
        } else if (key === 'manage') {
            showManager(true);
        } else if (menu[key]) {
            useSheet(menu[key]);
        }
    });
    last.addEventListener('click', () => useSheet(sizes.recent[0]));
    field('stock-swap').addEventListener('click', () => {
        const [height, width] = raw;
        const [h, w] = displayed;
        writeInput(0, width, w);
        writeInput(1, height, h);
        pending = true;
        layouts();
        remember();
    });

    function offcutRow(vertical, { height, width }) {
        const size = [height, width];
        const row = node('span');
        row.className = 'stock-offcut';
        row.append(node('span', (vertical ? 'Right' : 'Bottom') + ' offcut · ' + stockLabel(size, metric)));
        const save = node('button');
        save.type = 'button';
        const bookmark = svgElement(document, 'svg', { viewBox: '0 0 24 24', 'aria-hidden': true });
        bookmark.append(svgElement(document, 'path', { d: 'M6 4q0-1 1-1h10q1 0 1 1v17l-6-4-6 4Z' }));
        const label = node('span');
        save.append(bookmark, label);
        const update = () => {
            const saved = sizes.isSaved(size);
            save.setAttribute('aria-pressed', String(saved));
            save.setAttribute('aria-label', (saved ? 'Remove saved offcut ' : 'Save offcut ') + stockLabel(size, metric));
            label.textContent = saved ? 'Saved' : 'Save size';
        };
        offcutButtons.push(update);
        update();
        save.addEventListener('click', () => {
            if (sizes.isSaved(size)) sizes.remove(size);
            else sizes.save(size);
            remember();
            refreshSizes();
        });
        row.append(save);
        return row;
    }

    function showGuide(i) {
        group = i;
        Array.from(edgeButtons.children).forEach((button, j) => {
            button.setAttribute('aria-pressed', String(group === j));
        });
        const { label, cut, edges } = design.matGroups[group];
        const same = design.matGroups.length === 1;
        // Any edge will do when all four match, so keep the top up.
        const layout = guideLayout(design, same ? 'right' : edges[0]);
        const steps = same
            ? 'Face down, mark the top and all four borders on the back. Set the guide once, then cut each edge between the two intersections.'
            : 'Face down, mark TOP, LEFT and all four borders on the back. Left and right are named from the front, so with TOP up, LEFT is on your right. Put the edge against the guide and cut between the two intersections.' +
                (edges.length > 1 ? ' Repeat for the other edges in this group.' : '');
        const instructions = node('div');
        instructions.append(node('h4', label), node('strong', fmt(cut)), node('p', steps));
        field('guide-view').replaceChildren(guideDiagram(document, layout, !same), instructions);
    }

    function selectPlan(stock, plans, i) {
        selected = i;
        offcutButtons = [];
        const plan = plans[i];
        Array.from(options.children).forEach((button, j) => {
            button.setAttribute('aria-pressed', String(i === j));
        });
        const steps = node('div');
        const heading = node('h4', describe(plan) + ' · ' + pair(plan.blankHeight, plan.blankWidth));
        steps.append(heading);
        if (plan.cuts.length) {
            heading.append(node('small', 'Measure from the edges shown. Set the straight cutter to the size you keep.'));
        }
        plan.cuts.forEach(({ vertical, keep, pass }, j) => {
            const offcut = plan.offcuts[j];
            const step = node('p');
            step.append(node('b', `${j + 1} · Keep ${fmt(keep)} from the ${vertical ? 'left' : 'top'}`),
                `${vertical ? 'Vertical' : 'Horizontal'} pass of ${fmt(pass)} on the ${j ? 'kept strip' : 'sheet'}`,
                offcutRow(vertical, offcut));
            steps.append(step);
        });
        steps.append(node('small', plan.rotated ? 'Rotate the blank 90° before marking the window.' :
            'Keep the blank in this orientation to mark the window.'));
        details.replaceChildren(stockDiagram(document, stock, plan), steps);
    }

    function showBorderFits() {
        const { count, fits } = findFits && sheet.size ? findFits(design, sheet, metric) : { fits: [] };
        fitPanel.hidden = !fits.length;
        if (fitPanel.hidden) return;
        field('border-fit-title').textContent = count
            ? `Fit ${mats(fits[0].count)} instead of ${count}` : 'Fits with narrower borders';
        field('border-fit-hint').textContent = 'Borders ' + narrowerText(design, fits[0], fmt);
        field('border-fit-rows').replaceChildren(
            ...borderFitRows(document, design, sheet.size, fits, fmt, useBorders));
    }

    function expandFits(expanded) {
        fitToggle.setAttribute('aria-expanded', String(expanded));
        field('border-fit-rows').hidden = !expanded;
    }

    function useBorders(fit) {
        const marked = markedCuts();
        if (marked && !confirm(`You have marked ${marked} cut${marked === 1 ? '' : 's'}. Narrower borders ` +
            'shorten the rails and change the glazing and backing size, so your marks will be cleared.\n\n' +
            'Use narrower borders?')) return;
        remember();
        // The new mat arrives as another design. Show the layout that was offered.
        showFullest = true;
        applyBorders(fit.borders);
        showFullest = false;
        expandFits(false);
        fitDone.hidden = false;
        field('border-fit-undo').focus();
    }

    fitToggle.addEventListener('click', () => expandFits(field('border-fit-rows').hidden));
    field('border-fit-undo').addEventListener('click', () => {
        undoEdit();
        fitDone.hidden = true;
        (fitPanel.hidden ? back : fitToggle).focus();
    });

    function layouts(preferred = 0) {
        options.replaceChildren();
        details.replaceChildren();
        field('stock-results').hidden = true;
        fitPanel.hidden = true;
        hasPlan = false;
        offcutButtons = [];
        readInputs();
        refreshSizes();
        const [stockHeight, stockWidth, maxPass] = raw;
        const allowRotation = field('stock-rotate').checked;
        // Share each readable part, even when another keeps the plan from showing.
        const shared = { allowRotation };
        if (maxPass == null || Number.isFinite(maxPass) && maxPass > 0) shared.maxPass = maxPass;
        if (stockHeight == null && stockWidth == null) shared.size = null;
        else if (validSize([stockHeight, stockWidth])) shared.size = [stockHeight, stockWidth];
        sheet.set(shared);
        if (stockHeight == null || stockWidth == null) {
            status.textContent = stockHeight == null && stockWidth == null ? '' : 'Enter both stock height and width.';
            return;
        }
        if (![stockHeight, stockWidth, maxPass ?? 1].every(n => Number.isFinite(n) && n > 0)) {
            status.textContent = metric ? 'Enter positive dimensions in millimetres.' :
                'Enter positive dimensions in inches, such as 16 1/2.';
            return;
        }
        if (shared.size) showBorderFits();
        const [blankHeight, blankWidth] = design.fitted;
        const request = { blankHeight, blankWidth, stockHeight, stockWidth, maxPass,
            allowRotation, prioritizeMatches: field('stock-goal').value === 'repeat' };
        let response;
        try {
            response = solve(request);
        } catch {
            status.textContent = 'Could not calculate stock layouts. The window guide is still available.';
            return;
        }
        const { plans, error, warning } = response;
        if (!plans?.length) {
            status.textContent = error || 'No layout fits this stock and cutter.';
            return;
        }
        hasPlan = true;
        status.textContent = warning || '';
        field('stock-results').hidden = false;
        plans.forEach((plan, i) => {
            const button = node('button');
            button.type = 'button';
            const largest = plan.offcuts.reduce((a, b) => !a || a.height * a.width < b.height * b.width ? b : a, null);
            button.append(node('span', i ? 'Option ' + (i + 1) : 'Recommended'),
                stockDiagram(document, request, plan, true),
                node('b', describe(plan)),
                node('small', largest ? 'Save ' + pair(largest.height, largest.width) : 'No offcuts'));
            if (plan.extra != null) button.append(node('small', plan.extra + (plan.extra === 1 ? ' more mat' : ' more mats')));
            button.addEventListener('click', () => {
                selectPlan(request, plans, i);
                remember();
            });
            options.append(button);
        });
        if (showFullest) {
            const counts = plans.map(plan => plan.extra ?? 0);
            preferred = counts.indexOf(Math.max(...counts));
        }
        selectPlan(request, plans, plans[preferred] ? preferred : 0);
    }

    function render() {
        // Pick up the sheet chosen beside the borders since the last visit.
        if (sheet.size && !(validSize(raw.slice(0, 2)) && same(sheet.size, raw))) {
            sheet.size.forEach((value, i) => writeInput(i, value));
            pending = false;
            selected = 0;
        }
        field('planner-sizes').textContent =
            `Blank ${pair(...design.fitted)} · Window ${pair(...design.matOpening)} · Height × width`;
        field('stock-units').textContent = metric ? 'mm' : 'in';
        inputs.forEach(input => input.inputMode = metric ? 'decimal' : 'text');
        edgeButtons.replaceChildren();
        edgeButtons.hidden = design.matGroups.length === 1;
        if (!edgeButtons.hidden) design.matGroups.forEach(({ label, cut }, i) => {
            const button = node('button', label);
            button.type = 'button';
            button.append(node('b', fmt(cut)));
            button.addEventListener('click', () => showGuide(i));
            edgeButtons.append(button);
        });
        showGuide(group);
        layouts(selected);
    }

    function returnToBench() {
        if (!manager.hidden) {
            showManager(false);
            return;
        }
        remember();
        page.hidden = true;
        bench.hidden = false;
        open.focus();
    }

    open.addEventListener('click', () => {
        if (!design?.hasMat) return;
        presets ??= getPresets() ?? {};
        manager.hidden = true;
        bench.hidden = true;
        page.hidden = false;
        field('planner-content').scrollTop = 0;
        back.focus();
        fitDone.hidden = true;
        expandFits(false);
        render();
    });
    back.addEventListener('click', returnToBench);
    // Focus may be on the body after clicking plain text. Capture Escape before
    // the dialog handler closes Workbench with the planner still showing.
    document.addEventListener('keydown', event => {
        if (event.key === 'Escape' && !page.hidden) {
            event.preventDefault();
            event.stopPropagation();
            returnToBench();
        }
    }, true);
    const fields = field('stock-fields');
    // A first click replaces an existing measurement. Subsequent clicks edit it.
    fields.addEventListener('focusin', ({ target }) => {
        if (inputs.includes(target) && target.value) target.select();
    });
    fields.addEventListener('input', () => layouts());
    fields.addEventListener('focusout', event => {
        if (!inputs.includes(event.relatedTarget) && event.relatedTarget !== field('stock-swap')) remember();
    });
    fields.addEventListener('keydown', event => {
        if (event.key === 'Enter' && inputs.includes(event.target)) remember();
    });
    document.defaultView?.addEventListener('pagehide', remember);

    return (summary, changed, marked = markedCuts) => {
        design = summary;
        markedCuts = marked;
        open.hidden = !summary?.hasMat;
        if (metric === undefined) {
            field('stock-rotate').checked = true;
            field('stock-goal').value = 'area';
        }
        // The sheet belongs to the bench, not the design: keep it for the next mat.
        if (changed) selected = group = 0;
        if (metric !== isMetric()) {
            metric = isMetric();
            raw.forEach((value, i) => writeInput(i, Number.isFinite(value) && value > 0 ? value : null));
        }
        // The plan itself can change the borders.
        if (changed && design?.hasMat && page.hidden === false) render();
    };
}
