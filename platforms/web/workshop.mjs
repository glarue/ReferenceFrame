// Workshop UI state stays in this tab. Owners supply access to the current
// WASM design and formatters so this module never holds native handles.

// One [label, visible border, distance from cut edge] row per group of equal
// edges. Equal borders all round need no label.
export function borderRows({ matGroups }) {
    return matGroups.map(({ label, visible, cut }) => [matGroups.length > 1 ? label : '', visible, cut]);
}

// Stored designs keep each pair's average and how much its bottom or right
// border exceeds it.
export function matBordersFrom(topBottom, sides, bottomWeight = 0, rightWeight = 0) {
    const pair = (average, weight) => {
        const shift = Math.min(Math.max(weight, -average), average);
        return [average - shift, average + shift];
    };
    const [top, bottom] = pair(topBottom, bottomWeight);
    const [left, right] = pair(sides, rightWeight);
    return { top, bottom, left, right };
}

// The Borders options, simplest first; each shows more fields.
const MAT_BORDER_MODES = ['equal', 'paired', 'custom'];

// The simplest option, no simpler than `atLeast`, that shows every border.
export function matBorderMode({ top, bottom, left, right }, atLeast = 'equal') {
    const differ = (a, b) => Math.abs(a - b) > 0.001;
    const needed = differ(top, bottom) || differ(left, right) ? 'custom'
        : differ(top, left) ? 'paired' : 'equal';
    return MAT_BORDER_MODES[Math.max(...[needed, atLeast].map(mode => MAT_BORDER_MODES.indexOf(mode)))];
}

// Paired keeps the top and left borders; Equal keeps the top one.
export function bordersInMode({ top, bottom, left, right }, mode) {
    if (mode === 'custom') return { top, bottom, left, right };
    const side = mode === 'paired' ? left : top;
    return { top, bottom: top, left: side, right: side };
}

// Compare exact long-point lengths before any rounding for display.
export function benchPlan(d) {
    const h = d.horizontalPiece.outside_length;
    const v = d.verticalPiece.outside_length;
    const rows = h === v
        ? [{ id: 'square', name: 'All rails', size: h, qty: 4 }]
        : [{ id: 'horizontal', name: 'Top & bottom', size: h, qty: 2 },
           { id: 'vertical', name: 'Left & right', size: v, qty: 2 }];
    if (d.glazingThickness > 0) {
        rows.push({ id: 'glazing', name: 'Glazing', size: d.fitted, qty: 1, thickness: d.glazingThickness });
    }
    if (d.backingThickness > 0) {
        rows.push({ id: 'backing', name: 'Backing', size: d.fitted, qty: 1, thickness: d.backingThickness });
    }
    if (d.hasMat) {
        rows.push({ id: 'matOuter', name: 'Mat outer', size: d.fitted, qty: 1, thickness: d.matboardThickness });
        rows.push({ id: 'matWindow', name: 'Mat window', size: d.matOpening, qty: 1 });
    }
    return rows;
}

function benchKey(d) {
    if (!d) return null;
    const { validation, ...measurements } = d;
    return JSON.stringify(measurements);
}

// Advance one piece at a time, then clear the completed row in one step.
// Undo restores the previous counts for either a row reset or a full clear.
export class BenchProgress {
    constructor(rows) {
        this.rows = rows;
        this.total = rows.reduce((n, row) => n + row.qty, 0);
        this.counts = rows.map(() => 0);
        this.history = [];
    }

    get completed() { return this.counts.reduce((n, count) => n + count, 0); }
    get canUndo() { return this.history.length > 0; }

    remember() {
        this.history.push(this.counts.slice());
        if (this.history.length > 40) this.history.shift();
    }

    tap(index) {
        this.remember();
        const count = this.counts[index];
        this.counts[index] = count === this.rows[index].qty ? 0 : count + 1;
    }

    clear() {
        if (!this.completed) return;
        this.remember();
        this.counts.fill(0);
    }

    undo() {
        if (this.canUndo) this.counts = this.history.pop();
    }
}

export function attachWorkbench({ document, formatDisplay, openDialog, closeDialog, isMetric, woodName, getArt, updatePlanner }) {
    const field = id => document.getElementById(id);
    const open = field('open-bench');
    const rows = field('bench-rows');
    const clear = field('bench-clear');
    const undo = field('bench-undo');
    const close = field('bench-close');
    let job = null;
    let summary = null;
    let progress = null;
    let rowViews = [];

    function updateBenchJob(next) {
        const key = benchKey(next);
        const changed = job !== key;
        updatePlanner?.(next, changed, () => progress?.completed ?? 0);
        if (changed) {
            job = key;
            progress = next ? new BenchProgress(benchPlan(next)) : null;
        }
        summary = next;
        open.disabled = !next;
        // The mat plan can change the design behind an open checklist.
        if (changed && next && field('bench-modal').classList?.contains('visible')) renderBench();
    }

    function node(tag, className, text = '') {
        const element = document.createElement(tag);
        element.className = className;
        element.textContent = text;
        return element;
    }

    function refresh() {
        const { completed, total } = progress;
        field('bench-progress').textContent = completed === total
            ? `All ${total} cuts done` : `${completed} of ${total} cuts done`;
        field('bench-track-fill').style.width = `${100 * completed / total}%`;
        rowViews.forEach((update, index) => update(progress.counts[index]));
        const active = document.activeElement;
        clear.disabled = completed === 0;
        undo.disabled = !progress.canUndo;
        if ((active === clear || active === undo) && active.disabled) {
            (active === clear && progress.canUndo ? undo : close).focus();
        }
    }

    function group(name, measure) {
        const header = node('div', 'bench-group');
        header.append(node('h4', '', name), node('span', '', measure));
        rows.append(header);
    }

    function illustrate(container, svg) {
        if (typeof svg !== 'string' || !svg.includes('<svg')) return;
        const img = node('img', 'bench-art');
        img.alt = '';
        img.addEventListener('error', () => img.remove());
        img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
        container.append(img);
    }

    function makeRow({ id, name, size, qty, thickness }, index, fmt, art) {
        const row = node('button', 'bench-row');
        row.type = 'button';
        row.dataset.part = id;
        illustrate(row, art?.[id]);
        const details = node('span', 'bench-details');
        const label = node('span', 'bench-name', name);
        if (qty > 1) label.append(node('span', 'bench-qty', `×${qty}`));
        const value = Array.isArray(size) ? size.map(fmt).join(' × ') : fmt(size);
        const hint = node('span', 'bench-hint');
        details.append(label, node('strong', 'bench-measure', value), hint);
        // Where the window sits is part of its cut, one edge group a line.
        const edges = id === 'matWindow' ? summary.matGroups.map(group => [group.label, fmt(group.cut)]) : [];
        for (const [edge, distance] of edges) {
            const line = node('span', 'bench-edge');
            line.append(node('span', '', edge), node('b', '', distance));
            details.append(line);
        }
        const check = node('span', 'bench-check');
        check.setAttribute('aria-hidden', 'true');
        // CSS places these in row-major order. A pair fills top then bottom
        // for horizontal rails, and left then right for vertical rails.
        const segments = Array.from({ length: qty }, () => node('span', ''));
        check.append(...segments);
        row.append(details, check);
        rows.append(row);
        row.addEventListener('click', () => {
            progress.tap(index);
            refresh();
        });
        return count => {
            const full = count === qty;
            row.dataset.progress = full ? 'complete' : count ? 'partial' : 'empty';
            segments.forEach((segment, i) => segment.className = i < count ? 'filled' : '');
            const status = `${count} of ${qty} cut`;
            if (qty > 1) hint.textContent = status;
            else if (id === 'matWindow') {
                hint.textContent = `${summary.matCentered ? 'Centered' : 'Off-center'} · from mat edges`;
            }
            else hint.textContent = `${fmt(thickness)} thick`;
            const action = full ? 'Clear this row' : 'Mark one cut';
            const distances = edges.map(edge => edge.join(' ')).join(', ');
            const info = qty === 1 ? `${hint.textContent}${distances && ': ' + distances}, ` : '';
            row.setAttribute('aria-label', `${name}, ${value}, ${info}${status}. ${action}`);
        };
    }

    function renderBench() {
        // Generate illustrations once on open. Older cached WASM may lack
        // the renderer, but the cut list remains usable without any images.
        let art;
        try { art = getArt?.(); } catch { /* illustrations are optional */ }
        const frame = field('bench-frame');
        frame.replaceChildren();
        illustrate(frame, art?.frame);
        const metric = isMetric();
        const fmt = value => formatDisplay(value, metric);
        field('bench-description').textContent =
            [woodName(), summary.artwork.map(fmt).join(' × ') + ' art'].filter(Boolean).join(' · ');
        rows.replaceChildren();
        group('Frame rails', 'Long point to long point');
        const total = node('p', 'bench-total');
        total.append(node('span', '', 'Total wood'), node('b', '', fmt(summary.totalWood)));
        let panels = false;
        rowViews = progress.rows.map((item, i) => {
            if (!panels && item.qty === 1) {
                rows.append(total);
                group(summary.hasMat ? 'Panels & mat' : 'Panels', 'Height × width');
                panels = true;
            }
            return makeRow(item, i, fmt, art);
        });
        if (!panels) rows.append(total);
        refresh();
    }

    open.addEventListener('click', () => {
        if (!summary) return;
        renderBench();
        // The planner renders for one design when opened from the checklist.
        field('mat-planner').hidden = true;
        field('bench-main').hidden = false;
        openDialog('bench-modal');
        field('bench-content').scrollTop = 0;
    });
    close.addEventListener('click', () => closeDialog('bench-modal'));
    clear.addEventListener('click', () => { progress.clear(); refresh(); });
    undo.addEventListener('click', () => { progress.undo(); refresh(); });
    return updateBenchJob;
}

// Share the app's fractional inch parser and strict metric input between
// workshop tools. Never round measured stock or frame sizes for a solver.
export function measurementParser(DimensionInput, mmToInches) {
    return function measuredInches(text, metric) {
        const raw = text.trim();
        if (metric) return /^([0-9]+(\.[0-9]*)?|\.[0-9]+)$/.test(raw) ? mmToInches(Number(raw)) : NaN;
        const input = new DimensionInput(raw);
        try {
            return input.isValid ? input.value : NaN;
        } finally {
            input.free();
        }
    };
}

export function attachFit({ document, formatDisplay, openDialog, closeDialog, isMetric,
    DimensionInput, mmToInches, getDesign, getConfig, applyFit }) {
    // A fit is a preview until explicitly applied. Both measurements use the
    // current unit and preserve the exact solver results in setMatBorders.
    const measuredInches = measurementParser(DimensionInput, mmToInches);

    function previewFit() {
        const output = document.getElementById('fit-preview');
        const apply = document.getElementById('fit-apply');
        apply.disabled = true;
        const metric = isMetric();
        const height = document.getElementById('fit-height').value;
        const width = document.getElementById('fit-width').value;
        if (!height.trim() || !width.trim()) {
            output.textContent = 'Enter the measured height and width to preview both borders.';
            return;
        }
        const h = measuredInches(height, metric);
        const w = measuredInches(width, metric);
        if (![h, w].every(value => Number.isFinite(value) && value > 0)) {
            output.textContent = 'Enter positive dimensions in ' + (metric ? 'millimetres.' : 'inches, such as 16 1/2.');
            return;
        }
        const outside = document.getElementById('fit-mode').value === 'outside';
        const base = getDesign();
        if (!base) {
            output.textContent = 'Check the artwork and frame settings first.';
            return;
        }
        const { design, groups, error } = JSON.parse(base.fitExistingFrame(
            h, w, outside, getConfig(), metric));
        if (!design) {
            output.textContent = error || 'Check the measurements.';
            return;
        }
        output.textContent = ['Visible mat borders',
            ...groups.map(({ label, visible }) => `${label} ${formatDisplay(visible, metric)}`)].join(' · ');
        apply.disabled = false;
        return design;
    }

    const fitForm = document.getElementById('fit-form');
    document.getElementById('fit-frame').addEventListener('click', () => {
        fitForm.reset();
        const metric = isMetric();
        const base = getDesign();
        if (!base) return;
        const fmt = value => formatDisplay(value, metric);
        document.getElementById('fit-context').textContent =
            `Art ${fmt(base.artworkHeight)} × ${fmt(base.artworkWidth)} · Overlap ${fmt(base.matOverlap)} · Frame face ${fmt(base.frameWidth)}`;
        fitForm.querySelectorAll('.fit-unit').forEach(label => label.textContent = metric ? '(mm)' : '(in)');
        fitForm.querySelectorAll('input').forEach(el => el.inputMode = metric ? 'decimal' : 'text');
        previewFit();
        openDialog('fit-modal');
    });
    fitForm.addEventListener('input', previewFit);
    document.getElementById('fit-cancel').addEventListener('click', () => closeDialog('fit-modal'));
    fitForm.addEventListener('submit', event => {
        event.preventDefault();
        const design = previewFit();
        if (!design) return;
        closeDialog('fit-modal');
        applyFit(design);
    });
}

// Undo is local to this tab. Save snapshots of the editable form,
// including disabled mat fields, independent of persisted design history.
export class SessionEdits {
    constructor(limit = 40) {
        this.limit = limit;
        this.reset();
    }

    reset() {
        this.states = [];
        this.at = -1;
        this.draft = null;
    }

    record(value, typing = false) {
        this.draft = null;
        if (value === this.states[this.at]) return;
        if (typing && this.at >= 0) {
            this.draft = value;
            return;
        }
        this.states.splice(this.at + 1);
        this.states.push(value);
        if (this.states.length > this.limit + 1) this.states.shift();
        this.at = this.states.length - 1;
    }

    commit() {
        if (this.draft !== null) this.record(this.draft);
    }

    get canUndo() { return this.draft !== null || this.at > 0; }
    get canRedo() { return this.draft === null && this.at < this.states.length - 1; }

    step(direction) {
        this.commit();
        if (direction < 0 ? !this.canUndo : !this.canRedo) return null;
        this.at += direction;
        return this.states[this.at];
    }
}

export function attachSessionEdits({ document, dimensionInputIds, editSnapshot, modalOpen, applySnapshot }) {
    const edits = new SessionEdits();
    const undoButton = document.getElementById('edit-undo');
    const redoButton = document.getElementById('edit-redo');
    let restoringEdit = false;

    function editButtons() {
        undoButton.disabled = !edits.canUndo;
        redoButton.disabled = !edits.canRedo;
    }

    function observeEdit() {
        const value = editSnapshot();
        if (restoringEdit) {
            // Constraint changes may clamp an older snapshot on restoration.
            edits.states[edits.at] = value;
        } else {
            edits.record(value, dimensionInputIds.includes(document.activeElement?.id));
        }
        editButtons();
    }

    function restoreEdit(direction) {
        const value = edits.step(direction);
        if (!value) return;
        restoringEdit = true;
        try {
            applySnapshot(JSON.parse(value));
        } finally {
            restoringEdit = false;
        }
    }

    for (const id of dimensionInputIds) {
        // Runs after blur normalization and clamp reflection. A complete
        // typing gesture occupies one undo slot, even with a locked ratio.
        document.getElementById(id)?.addEventListener('blur', () => {
            edits.commit();
            editButtons();
        });
    }
    undoButton.addEventListener('click', () => restoreEdit(-1));
    redoButton.addEventListener('click', () => restoreEdit(1));
    document.addEventListener('keydown', event => {
        if (event.defaultPrevented || event.isComposing || modalOpen() || event.altKey ||
            !(event.ctrlKey || event.metaKey) ||
            event.target.closest('input, textarea, select, [contenteditable]')) return;
        const key = event.key.toLowerCase();
        if (key === 'z' || (event.ctrlKey && key === 'y')) {
            event.preventDefault();
            restoreEdit(event.shiftKey || key === 'y' ? 1 : -1);
        }
    });
    return { observeEdit, resetEdits: () => edits.reset(), undoEdit: () => restoreEdit(-1) };
}

// Preserve the user's hue while leaving contrast headroom for tinted rows
// and sheet diagrams. Match the same thresholds in Flutter's Workbench.
export function workbenchInk(hex, dark) {
    const base = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));
    const linear = n => {
        const v = n / 255;
        return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
    };
    for (let step = 0; step <= 20; step++) {
        const rgb = base.map(v => Math.round(v + ((dark ? 255 : 0) - v) * step / 20));
        const [r, g, b] = rgb.map(linear);
        const luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if (dark ? luminance >= 0.46 : luminance <= 0.12) return 'rgb(' + rgb.join(', ') + ')';
    }
}

// Workbench has its own factory colors. Only explicit Settings choices
// override them. Clearing the inline variables restores the CSS defaults.
export function applyWorkbenchColor(style, role, hex) {
    if (role === 'modified') {
        style.setProperty('--bench-offcut', hex ?? '');
        return;
    }
    const prefix = { primary: '--bench-primary', success: '--bench-success',
        cutDimension: '--bench-measurement' }[role];
    if (!prefix) return;
    for (const mode of ['light', 'dark']) {
        style.setProperty(prefix + '-' + mode, hex ? workbenchInk(hex, mode === 'dark') : '');
    }
}
