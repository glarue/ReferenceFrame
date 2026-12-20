// Workshop UI state stays in this tab. Owners supply access to the current
// WASM design and formatters so this module never holds native handles.

// Keep measured window offsets separate from visible border widths.
export function borderRows(d) {
    const { top, bottom, sides } = d.matCuts;
    if (d.matBottomWeight > 0) {
        return [['top', d.matVisibleTop, top], ['bottom', d.matVisibleBottom, bottom],
            ['L/R', d.matWidthSides, sides]];
    }
    if (Math.abs(top - sides) < 1e-9) return [['', d.matVisibleTop, top]];
    return [['T/B', d.matVisibleTop, top], ['L/R', d.matWidthSides, sides]];
}

// A workbench is local to the current physical job. Display units,
// warnings and appearance can change without invalidating a cut.
export function benchPlan(d) {
    const rows = [
        ['Top', d.horizontalPiece.outside_length],
        ['Bottom', d.horizontalPiece.outside_length],
        ['Left', d.verticalPiece.outside_length],
        ['Right', d.verticalPiece.outside_length],
    ];
    if (d.glazingThickness > 0) rows.push(['Glazing', d.fitted]);
    if (d.backingThickness > 0) rows.push(['Backing', d.fitted]);
    if (d.hasMat) rows.push(['Mat exterior', d.fitted], ['Mat window', d.matOpening]);
    return rows;
}

function benchKey(d) {
    if (!d) return null;
    const { validation, ...measurements } = d;
    return JSON.stringify(measurements);
}

export function attachWorkbench({ document, formatDisplay, openDialog, closeDialog, isMetric }) {
    let benchJob = null;
    let currentSummary = null;
    const benchChecks = new Set();
    const benchOpen = document.getElementById('open-bench');
    const benchRows = document.getElementById('bench-rows');
    const benchClear = document.getElementById('bench-clear');

    function updateBenchJob(summary) {
        currentSummary = summary;
        const next = benchKey(summary);
        if (benchJob !== next) benchChecks.clear();
        benchJob = next;
        benchOpen.disabled = !summary;
    }

    function updateBenchProgress() {
        document.getElementById('bench-progress').textContent =
            `${benchChecks.size} of ${benchPlan(currentSummary).length} cut`;
        benchClear.disabled = !benchChecks.size;
    }

    function renderBench() {
        const metric = isMetric();
        const fmt = value => formatDisplay(value, metric);
        const rows = benchPlan(currentSummary);
        benchRows.replaceChildren();
        let previousGroup;
        for (const [part, dimensions] of rows) {
            const group = Array.isArray(dimensions)
                ? 'Cut to fit · height × width' : 'Miters · long point to long point';
            if (group !== previousGroup) {
                const heading = document.createElement('h4');
                heading.textContent = group;
                benchRows.append(heading);
                previousGroup = group;
            }
            const label = document.createElement('label');
            const box = document.createElement('input');
            box.type = 'checkbox';
            box.checked = benchChecks.has(part);
            box.addEventListener('change', () => {
                if (box.checked) benchChecks.add(part);
                else benchChecks.delete(part);
                updateBenchProgress();
            });
            const value = document.createElement('strong');
            value.textContent = Array.isArray(dimensions)
                ? dimensions.map(fmt).join(' × ') : fmt(dimensions);
            label.append(box, part, value);
            benchRows.append(label);
        }
        if (currentSummary.matCuts) {
            const { top, bottom, sides } = currentSummary.matCuts;
            const note = document.createElement('p');
            note.textContent = `Window from cut edge · Top ${fmt(top)} · Bottom ${fmt(bottom)} · Sides ${fmt(sides)}`;
            benchRows.append(note);
        }
        updateBenchProgress();
    }

    benchOpen.addEventListener('click', () => {
        if (!currentSummary) return;
        renderBench();
        openDialog('bench-modal');
    });
    document.getElementById('bench-close').addEventListener('click', () => closeDialog('bench-modal'));
    benchClear.addEventListener('click', () => {
        benchChecks.clear();
        renderBench();
        benchRows.querySelector('input').focus();
    });
    return updateBenchJob;
}

export function attachFit({ document, formatDisplay, openDialog, closeDialog, isMetric,
    DimensionInput, mmToInches, getDesign, getConfig, applyFit }) {
    // A fit is a preview until explicitly applied. Both measurements use the
    // current unit and preserve the exact solver results in setMatWidths.
    function measuredInches(text, metric) {
        const raw = text.trim();
        if (metric) return /^([0-9]+(\.[0-9]*)?|\.[0-9]+)$/.test(raw) ? mmToInches(Number(raw)) : NaN;
        const input = new DimensionInput(raw);
        try {
            return input.isValid ? input.value : NaN;
        } finally {
            input.free();
        }
    }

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
        const { design, error } = JSON.parse(base.fitExistingFrame(
            h, w, outside, getConfig(), metric));
        if (!design) {
            output.textContent = error || 'Check the measurements.';
            return;
        }
        const tb = formatDisplay(design.mat_width_top_bottom, metric);
        const lr = formatDisplay(design.mat_width_sides, metric);
        const shift = design.mat_bottom_weight || 0;
        const vertical = shift
            ? `Top ${formatDisplay(design.mat_width_top_bottom - shift, metric)} · Bottom ${formatDisplay(design.mat_width_top_bottom + shift, metric)}`
            : `Top and bottom ${tb}`;
        output.textContent = `Visible mat borders · ${vertical} · Left and right ${lr}`;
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
    return { observeEdit, resetEdits: () => edits.reset() };
}
