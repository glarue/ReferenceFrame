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
        this.temporary = false;
        try {
            const data = JSON.parse(storage().getItem(key));
            if (data?.version === 1) {
                this.saved = uniqueSizes(data.saved);
                this.recent = uniqueSizes(data.recent, this.saved).slice(0, 5);
            }
        } catch {
            this.temporary = true;
        }
    }

    persist() {
        const { saved, recent } = this;
        try {
            this.storage().setItem(this.key, JSON.stringify({ version: 1, saved, recent }));
            this.temporary = false;
        } catch {
            // Retain edits in this tab if storage is blocked or full.
            this.temporary = true;
        }
    }

    isSaved(size) { return this.saved.some(s => same(s, size)); }

    remember(size) {
        if (!validSize(size) || this.isSaved(size) || this.recent[0] && same(this.recent[0], size)) return;
        this.recent = [size, ...this.recent.filter(s => !same(s, size))].slice(0, 5);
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
        this.persist();
    }

    groups(metric, presets) {
        const mm = metric ? uniqueSizes(presets?.mm).map(pair => pair.map(n => n / 25.4)) : [];
        const common = uniqueSizes([...mm, ...uniqueSizes(presets?.inches)], [...this.saved, ...this.recent]);
        return [['Recent', this.recent], ['Saved', this.saved], ['Common sizes', common]]
            .filter(([, sizes]) => sizes.length);
    }
}

export function attachMatPlanner({ document, isMetric, formatDisplay, measuredInches, solve, sizes, getPresets }) {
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

    function stockLabel([height, width]) {
        const h = stockNumber(height, metric);
        const w = stockNumber(width, metric);
        return metric ? `${h} × ${w} mm` : `${h}″ × ${w}″`;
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

    function option(value, label) {
        const item = node('option', label);
        item.value = value;
        return item;
    }

    function refreshSizes() {
        const size = raw.slice(0, 2);
        picker.replaceChildren(option('', 'Sizes…'));
        if (validSize(size) && !sizes.isSaved(size)) picker.append(option('save', 'Save ' + stockLabel(size)));
        if (displayed[0] || displayed[1]) picker.append(option('new', 'New sheet'));
        menu = [];
        for (const [name, list] of sizes.groups(metric, presets)) {
            const group = node('optgroup');
            group.label = name;
            for (const entry of list) group.append(option(String(menu.push(entry) - 1), stockLabel(entry)));
            picker.append(group);
        }
        if (sizes.saved.length || sizes.recent.length) picker.append(option('manage', 'Manage sizes…'));
        picker.value = '';
        last.hidden = !sizes.recent.length || !!displayed[0] || !!displayed[1];
        if (!last.hidden) last.textContent = 'Use last sheet · ' + stockLabel(sizes.recent[0]);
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
                    use.append(node('span', stockLabel(size)));
                    use.type = 'button';
                    use.setAttribute('aria-pressed', String(same(size, raw)));
                    use.addEventListener('click', () => useSheet(size));
                    const remove = node('button', 'Remove');
                    remove.type = 'button';
                    remove.setAttribute('aria-label', `Remove ${stockLabel(size)} from ${name}`);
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
        row.append(node('span', (vertical ? 'Right' : 'Bottom') + ' offcut · ' + stockLabel(size)));
        const save = node('button');
        save.type = 'button';
        const bookmark = svgElement(document, 'svg', { viewBox: '0 0 24 24', 'aria-hidden': true });
        bookmark.append(svgElement(document, 'path', { d: 'M6 4q0-1 1-1h10q1 0 1 1v17l-6-4-6 4Z' }));
        const label = node('span');
        save.append(bookmark, label);
        const update = () => {
            const saved = sizes.isSaved(size);
            save.setAttribute('aria-pressed', String(saved));
            save.setAttribute('aria-label', (saved ? 'Remove saved offcut ' : 'Save offcut ') + stockLabel(size));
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

    function layouts(preferred = 0) {
        options.replaceChildren();
        details.replaceChildren();
        field('stock-results').hidden = true;
        hasPlan = false;
        offcutButtons = [];
        readInputs();
        refreshSizes();
        const [stockHeight, stockWidth, maxPass] = raw;
        if (stockHeight == null || stockWidth == null) {
            status.textContent = stockHeight == null && stockWidth == null ? '' : 'Enter both stock height and width.';
            return;
        }
        if (![stockHeight, stockWidth, maxPass ?? 1].every(n => Number.isFinite(n) && n > 0)) {
            status.textContent = metric ? 'Enter positive dimensions in millimetres.' :
                'Enter positive dimensions in inches, such as 16 1/2.';
            return;
        }
        const [blankHeight, blankWidth] = design.fitted;
        const request = { blankHeight, blankWidth, stockHeight, stockWidth, maxPass,
            allowRotation: field('stock-rotate').checked, prioritizeMatches: field('stock-goal').value === 'repeat' };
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
        selectPlan(request, plans, plans[preferred] ? preferred : 0);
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

    return (summary, changed) => {
        design = summary;
        open.hidden = !summary?.hasMat;
        if (metric === undefined) {
            field('stock-rotate').checked = true;
            field('stock-goal').value = 'area';
        }
        if (changed) {
            writeInput(0, null);
            writeInput(1, null);
            pending = hasPlan = false;
            selected = group = 0;
        }
        if (metric !== isMetric()) {
            metric = isMetric();
            raw.forEach((value, i) => writeInput(i, Number.isFinite(value) && value > 0 ? value : null));
        }
    };
}
