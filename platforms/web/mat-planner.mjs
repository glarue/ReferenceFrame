// All dimensions stay in inches until display. SVG diagrams are decorative;
// their cut sequence, measurements and orientation are also available as text.
const edges = ['Left', 'Top', 'Right', 'Bottom'];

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

export function guideLayout({ fitted, matCuts }, edge) {
    const { sides, top, bottom } = matCuts;
    const offsets = [sides, top, sides, bottom];
    // Turn the chosen edge to the left guide. Odd quarter turns swap H/W.
    const [left, above, right, below] = edges.map((_, i) => offsets[(edge + i) % 4]);
    return {
        width: fitted[1 - edge % 2], height: fitted[edge % 2],
        left, above, right, below, topPosition: ['top', 'left', 'bottom', 'right'][edge],
    };
}

function guideDiagram(doc, layout, edge) {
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
    const [tx, ty, angle] = [
        [150, y - 6, 0], [x - 5, 105, -90], [150, y + height + 17, 0], [x + width + 7, 105, 90],
    ][edge];
    draw('text', { transform: `translate(${tx} ${ty}) rotate(${angle})` }, 'TOP');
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

export function attachMatPlanner({ document, isMetric, formatDisplay, measuredInches, solve }) {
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
    let design;
    let selected = 0;
    let edge = 0;
    let metric;
    const fmt = n => formatDisplay(n, metric);
    const pair = (h, w) => fmt(h) + ' × ' + fmt(w);
    function node(tag, text = '') {
        const el = document.createElement(tag);
        el.textContent = text;
        return el;
    }

    function showGuide(i) {
        edge = i;
        const layout = guideLayout(design, edge);
        Array.from(edgeButtons.children).forEach((button, j) => {
            button.setAttribute('aria-pressed', String(edge === j));
        });
        const instructions = node('div');
        instructions.append(node('h4', edges[edge] + ' edge against guide'),
            node('strong', fmt(layout.left)),
            node('p', `The original top is on the ${layout.topPosition}. Mark all four borders on the back. For each bevel cut, restore that edge’s setting and cut between the two intersections.`));
        field('guide-view').replaceChildren(guideDiagram(document, layout, edge), instructions);
    }

    function selectPlan(stock, plans, i) {
        selected = i;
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
                node('small', `Save ${pair(offcut.height, offcut.width)} from the ${vertical ? 'right' : 'bottom'}`));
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
        const [h, w, limit] = inputs.map(input => input.value.trim());
        if (!h || !w) {
            status.textContent = 'Enter stock height and width to compare layouts.';
            return;
        }
        const [stockHeight, stockWidth, maxPass] = [h, w, limit].map(value => value ? measuredInches(value, metric) : null);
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
            button.addEventListener('click', () => selectPlan(request, plans, i));
            options.append(button);
        });
        selectPlan(request, plans, plans[preferred] ? preferred : 0);
    }

    function returnToBench() {
        page.hidden = true;
        bench.hidden = false;
        open.focus();
    }

    open.addEventListener('click', () => {
        if (!design?.matCuts) return;
        bench.hidden = true;
        page.hidden = false;
        field('planner-content').scrollTop = 0;
        back.focus();
        field('planner-sizes').textContent =
            `Blank ${pair(...design.fitted)} · Window ${pair(...design.matOpening)} · Height × width`;
        field('stock-units').textContent = metric ? 'mm' : 'in';
        inputs.forEach(input => input.inputMode = metric ? 'decimal' : 'text');
        edgeButtons.replaceChildren();
        edges.forEach((name, i) => {
            const button = node('button', name);
            button.type = 'button';
            button.append(node('b', fmt(guideLayout(design, i).left)));
            button.addEventListener('click', () => showGuide(i));
            edgeButtons.append(button);
        });
        showGuide(edge);
        layouts(selected);
    });
    back.addEventListener('click', returnToBench);
    page.addEventListener('keydown', event => {
        if (event.key === 'Escape') {
            event.preventDefault();
            event.stopPropagation();
            returnToBench();
        }
    });
    field('stock-fields').addEventListener('input', () => layouts());

    return (summary, changed) => {
        design = summary;
        open.hidden = !summary?.hasMat || !summary.matCuts;
        if (changed || metric !== isMetric()) {
            metric = isMetric();
            inputs.forEach(input => input.value = '');
            field('stock-rotate').checked = true;
            field('stock-goal').value = 'area';
            selected = edge = 0;
        }
    };
}
