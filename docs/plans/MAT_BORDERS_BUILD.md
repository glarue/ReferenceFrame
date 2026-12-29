# Independent Mat Borders Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> Built as written, then the Same/Different control was replaced by Equal / Paired / Custom. The spec describes the current control.

**Goal:** One Same/Different control for four independent mat borders, and a window guide with one choice per different distance.

**Architecture:** Core keeps each pair's average (`mat_width_top_bottom`, `mat_width_sides`) and adds a signed offset per axis, so sizes do not change. Core converts to and from four borders and groups equal edges. Web and iOS display those results.

**Tech Stack:** Rust core, wasm-bindgen + plain JS (web), flutter_rust_bridge + Flutter (iOS).

**Spec:** `docs/plans/MAT_BORDERS_PLAN.md`

## Global Constraints

- Work on a `mat-borders` branch in the root repo and another in `platforms/mobile/`. A push to root `main` deploys the site: do not push or merge without the user's go-ahead.
- All values are inches. Convert only on input and display.
- Existing golden SVGs and v0-v3 link fixtures must pass **unchanged**. Never run `UPDATE_GOLDEN=1`; new goldens are written on first run.
- Edge names always mean the finished mat seen from the front.
- Edge order everywhere: top, bottom, left, right.
- Conventional commits, one per feature or fix.
- Rebuild WASM only with `./build_wasm.sh` from the root. Never hand-edit `frb_generated` files.
- Build 68 / app 1.19.0 ships from existing commits and must not include this work.

## Review Focus

Each has a test in the task shown.

1. An existing "symmetrical" design with bottom weight: opens as Different with the same borders and frame size (Task 1).
2. Equal borders typed in millimetres: still one group despite conversion rounding (Task 2).
3. Include mat turned off, then on: all four borders return (Tasks 5 and 7).
4. A border field cleared or set to 0 while typing: the other three do not move, and nothing goes negative (Tasks 1, 5 and 7).
5. Long tape-format labels with four different borders on a narrow phone: no overflow (Tasks 4 and 8).

---

### Task 1: Core border model

**Files:** Modify `core/src/frame.rs`, `constraints.rs`, `validation.rs`, `workshop.rs`, `visualization/geometry/plan.rs`, `visualization/callouts.rs`, `visualization/workbench.rs`. Tests go in each file's `mod tests`.

**Interfaces - Produces:**
- `FrameDesign.mat_right_weight: f64` (default 0). left = sides - weight, right = sides + weight.
- `pub struct MatCuts { pub top: f64, pub bottom: f64, pub left: f64, pub right: f64 }` (`sides` removed)
- `FrameDesign::mat_shift(&self) -> f64` and new `mat_side_shift(&self) -> f64`: each weight clamped to plus or minus its average, 0 without a mat
- `FrameDesign::set_mat_borders(&mut self, borders: MatCuts, same: bool)`

- [ ] **Step 1: Write failing tests in `frame.rs`**

```rust
fn borders(top: f64, bottom: f64, left: f64, right: f64) -> MatCuts { MatCuts { top, bottom, left, right } }

#[test]
fn four_borders_round_trip_and_size_the_frame() {
    let mut d = FrameDesign::default();
    let before = d.get_frame_outside_dimensions();
    for b in [borders(2., 2., 2., 2.), borders(3., 1., 2., 2.), borders(1., 2.5, 3., 0.), borders(0., 4., 1., 2.)] {
        d.set_mat_borders(b, false);
        assert_eq!(d.visible_mat_borders(), b);
        let after = d.get_frame_outside_dimensions();
        assert_eq!(after.0 - before.0, b.top + b.bottom - 4.0); // default mat is 2" all round
        assert_eq!(after.1 - before.1, b.left + b.right - 4.0);
        let (cuts, fitted, window) = (d.mat_cuts(), d.get_fitted_component_dimensions(), d.get_mat_opening_dimensions());
        assert_eq!(cuts.top + window.0 + cuts.bottom, fitted.0);
        assert_eq!(cuts.left + window.1 + cuts.right, fitted.1);
    }
}

#[test]
fn a_negative_border_becomes_zero_without_moving_the_others() {
    let mut d = FrameDesign::default();
    d.set_mat_borders(borders(-1., 3., 2., 2.), false);
    assert_eq!(d.visible_mat_borders(), borders(0., 3., 2., 2.));
}

#[test]
fn same_uses_the_top_border() {
    let mut d = FrameDesign::default();
    d.set_mat_borders(borders(2.5, 4., 1., 3.), true);
    assert_eq!(d.visible_mat_borders(), borders(2.5, 2.5, 2.5, 2.5));
    assert!(d.symmetrical_mat);
}
```

- [ ] **Step 2: Write failing tests in `constraints.rs` and `geometry/plan.rs`**

```rust
#[test] // constraints.rs
fn a_legacy_symmetrical_weighted_mat_becomes_different_unchanged() {
    let d = FrameDesign { symmetrical_mat: true, mat_bottom_weight: 0.375, ..FrameDesign::default() };
    let out = apply_input_constraints(&d, &ValidationConfig::default(), false);
    assert!(!out.design.symmetrical_mat && out.adjustments.is_empty());
    assert_eq!(out.design.visible_mat_borders(), d.visible_mat_borders());
    assert_eq!(out.design.get_frame_outside_dimensions(), d.get_frame_outside_dimensions());
}
```

In `plan.rs`, add `right_weight_moves_window_and_artwork_left`: with `mat_right_weight: 0.5`, both the window and the artwork move by `(-0.5 * scale, 0.0)` from the centered design and `frame_outer` is equal. Repeat with `-0.5` for the right.

- [ ] **Step 3: Run** `cd core && cargo test --lib`. Expected: compile errors for `mat_right_weight` and `set_mat_borders`.

- [ ] **Step 4: Implement.**
  - `set_mat_borders` raises each border to at least 0, applies top to all four when `same`, stores averages and half-differences, and sets `symmetrical_mat = same`.
  - `interpolate` lerps `mat_right_weight`.
  - Constraints: mirror sides as now, clamp both weights, then set `symmetrical_mat = false` if either is nonzero. Notice copy: `"Mat borders limited to keep the window inside the frame"`.
  - Validation: check `mat_right_weight` for non-finite values and range, like `mat_bottom_weight`. Labels: `"Top/bottom offset"`, `"Left/right offset"`.
  - `plan.rs`: subtract `mat_side_shift() * scale` from the window and artwork x.
  - `callouts.rs`, `workbench.rs`: use `left` and `right`. In `callouts.rs` keep today's labels for now (Task 4 changes them).
  - `workshop.rs`: replace the assertion that a negative weight clamps to 0 with one that it clamps to minus the average.

- [ ] **Step 5: Run** `cd core && cargo test`. Expected: PASS and `git status --short core/tests` empty.

- [ ] **Step 6: Commit** `feat(core): support a different mat border on each side`

---

### Task 2: Edge groups and existing-frame fit

**Files:** Modify `core/src/frame.rs`, `core/src/workshop.rs`, `core/tests/workshop_cases.json`.

**Interfaces - Produces:**
- `enum MatEdge { Top, Bottom, Left, Right }`, serialized lowercase
- `struct MatEdgeGroup { edges: Vec<MatEdge>, label: String, visible: f64, cut: f64 }`
- `FrameDesign::mat_edge_groups(&self) -> Vec<MatEdgeGroup>` (empty without a mat)
- `WorkshopSummary`: adds `mat_groups` and `mat_centered: bool`. JSON: `matGroups`, `matCentered`, and `matCuts.{top,bottom,left,right}`. Remove `mat_bottom_weight`, `mat_visible_top` and `mat_visible_bottom`; clients stop using them in Tasks 5-8, so web and mobile tests fail on the branch until Tasks 5 and 7.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn equal_edges_share_a_group() {
    let labels = |t, b, l, r| {
        let mut d = FrameDesign::default();
        d.set_mat_borders(MatCuts { top: t, bottom: b, left: l, right: r }, false);
        d.mat_edge_groups().into_iter().map(|g| g.label).collect::<Vec<_>>()
    };
    assert_eq!(labels(2., 2., 2., 2.), ["All four edges"]);
    assert_eq!(labels(3., 3., 2., 2.), ["Top & bottom", "Left & right"]);
    assert_eq!(labels(2., 2.5, 2., 2.), ["Top, left & right", "Bottom"]);
    assert_eq!(labels(1., 2., 3., 4.), ["Top", "Bottom", "Left", "Right"]);
    // 50.8 mm typed and converted against an exact 2"
    assert_eq!(labels(50.8 / 25.4, 2.0 + 1e-12, 2., 2.), ["All four edges"]);
}

#[test]
fn fit_keeps_differences_or_explains_why_it_cannot() {
    let mut d = FrameDesign::default(); // window 7.75 x 11.75
    d.set_mat_borders(MatCuts { top: 2., bottom: 3., left: 1.5, right: 2.5 }, false);
    let config = ValidationConfig::default();
    let fit = fit_existing_frame(&d, 13.75, 16.75, false, &config, false).unwrap();
    assert_eq!(fit.visible_mat_borders(), MatCuts { top: 2.5, bottom: 3.5, left: 2., right: 3. });
    let error = fit_existing_frame(&d, 8.25, 16.75, false, &config, false).unwrap_err();
    assert_eq!(error, "This frame is too small to keep the difference between your top and bottom borders.");
}
```

- [ ] **Step 2: Run** `cd core && cargo test --lib workshop frame`. Expected: FAIL, `mat_edge_groups` not found.
- [ ] **Step 3: Implement.** Group in edge order by first appearance, tolerance `1e-6`. The width error swaps in "left and right". Check the offset before running constraints. A fit is Same only when all four borders match.
- [ ] **Step 4: Add shared cases** to `workshop_cases.json`: `top heavy` (`mat_bottom_weight: -0.5`) and `off center` (`mat_right_weight: 0.25`), both with fitted `[12.375,16.375]`, long `17.25`, no error.
- [ ] **Step 5: Run** `cd core && cargo test`. Expected: PASS.
- [ ] **Step 6: Commit** `feat(core): group equal mat edges and keep border differences when fitting a frame`

---

### Task 3: Share link format v4

**Files:** Modify `core/src/shareable_url.rs`.

**Interfaces - Produces:** `ShareableParams.mat_right_weight: f64` (`#[serde(default)]`), `FORMAT_VERSION = 4`, `V4_LEN = 45`: the v2 layout plus `mat_bottom_weight` and `mat_right_weight` as signed 24-bit big-endian ten-thousandths of an inch.

- [ ] **Step 1: Write a failing test**

```rust
#[test]
fn use_the_oldest_format_that_can_carry_the_borders() {
    for (bottom, right, len) in [(0., 0., V2_LEN), (0.375, 0., V3_LEN), (-0.375, 0., V4_LEN), (0., 0.25, V4_LEN), (0.5, -1.25, V4_LEN)] {
        let d = FrameDesign { mat_bottom_weight: bottom, mat_right_weight: right, symmetrical_mat: false, ..FrameDesign::default() };
        let payload = generate_shareable_url(&ShareableParams::from_design(&d, 0.125, false));
        assert_eq!(URL_SAFE_NO_PAD.decode(&payload).unwrap().len(), len);
        let back = decode_payload(&payload).unwrap().to_design();
        assert_eq!((back.mat_bottom_weight, back.mat_right_weight), (bottom, right));
        assert_eq!(back.symmetrical_mat, (bottom, right) == (0., 0.));
    }
}
```

- [ ] **Step 2: Run** `cd core && cargo test --lib shareable_url`. Expected: FAIL.
- [ ] **Step 3: Implement** `pack_int24` / `unpack_int24`, the version choice, and the doc and error text (`28, 30, 37, 39, 42, or 45 bytes`). `to_design` infers Same only when both weights are 0.
- [ ] **Step 4: Run** `cd core && cargo test`. Expected: PASS with old fixtures untouched.
- [ ] **Step 5: Commit** `feat(core): share uneven mat borders with v4 links and keep older formats for the rest`

---

### Task 4: Plan diagram labels

**Files:** Modify `core/src/visualization/callouts.rs`, `geometry/plan.rs`, and `layout.rs` if placement needs it. Test: `core/tests/golden_svg_matrix.rs` plus new files in its golden directory.

**Labels.** The diagram keeps its per-side style so existing goldens do not change:

| Borders | Horizontal | Vertical |
|---|---|---|
| Both pairs equal | as today | as today |
| Only top/bottom differ | `Side Cut` | `Top Cut`, `Bottom Cut` |
| Only left/right differ | `Left Cut`, `Right Cut` | `Top/Bottom Cut` |
| Both differ | `Left Cut`, `Right Cut` | `Top Cut`, `Bottom Cut` |

- [ ] **Step 1: Write failing tests** in `callouts.rs`: `each_uneven_side_gets_its_own_measurement` checks the label prefixes for every row of the table, and that each callout's extent equals its cut times `scale` within the tolerance used by the existing asymmetric test. `uneven_labels_never_overlap` builds portrait 8x12, landscape 12x8 and small 4x6 designs with borders (1, 2.5, 3, 1.5), in inch, mm and tape formats, and asserts no two label masks overlap.
- [ ] **Step 2: Run** `cd core && cargo test --lib callouts`. Expected: FAIL.
- [ ] **Step 3: Implement.** With uneven sides, the left callout uses the bottom-left extent and the right callout uses the bottom-right extent, and both reserve space before the thumbnail is placed. Otherwise keep `choose_mat_cut_extent`.
- [ ] **Step 4: Add goldens** `top_heavy_16x20`, `right_heavy_16x20`, `four_borders_16x20`, `four_borders_20x16_portrait` and `zero_top_16x20` for the views the matrix already covers. Run `cd core && cargo test` twice. Expected: PASS both times, with only new files under the golden directory.
- [ ] **Step 5: Look at every new SVG** rendered to PNG, light and dark. Labels must be readable and point at the correct side.
- [ ] **Step 6: Commit** `feat(core): label uneven mat borders on the plan diagram`

---

### Task 5: Web borders control and labels

**Files:** Modify `platforms/web/wasm_bindings/src/lib.rs`, `platforms/web/index.html`, `workshop.mjs`, `styles.css`. Test: `workshop.test.mjs`, `cut-sheet.test.mjs`, `workbench.test.mjs`.

**Interfaces**
- Consumes: `set_mat_borders`, `matGroups`, `matCentered`.
- Produces: WASM `design.setMatBorders(top, bottom, left, right, same)` and a `matRightWeight` getter/setter. `borderRows(d)` returns `[label, visible, cut][]`, one per group, with label `''` for a single group. In `index.html`, `setMatBorders({ top, bottom, left, right }, overlap, separate, preserve = [])` replaces `setMatWidths`.

- [ ] **Step 1: Write failing tests**
  - `border rows follow the core groups`: through WASM, borders (2, 2.5, 2, 2) give labels `['Top, left & right', 'Bottom']`; equal borders give `['']`.
  - `a saved configuration restores four borders`: `{ mat_width_tb: 2, mat_width_lr: 2, mat_bottom_weight: -.25, mat_right_weight: .5 }` sets top 2.25, bottom 1.75, left 1.5, right 2.5. Without either weight, all four are 2.
  - `the original four-value format keeps its borders`: `mat_width_top/bottom/left/right` of 1, 2, 3, 4 load exactly.
  - `Workbench describes the window position`: the window row says `Centered` or `Off-center`, never `Raised`, and the note lists each group.
- [ ] **Step 2: Run** `./build_wasm.sh && node --test platforms/web/*.test.mjs`. Expected: new tests FAIL.
- [ ] **Step 3: Implement the control.**
  - Label `Borders`, two buttons `Same` and `Different` styled like the existing segmented controls, with `aria-pressed`. Remove the "Separate sides" checkbox, the top/bottom and left/right inputs, and the "Raise mat window by" field.
  - Different shows `mat-width-top`, `mat-width-bottom`, `mat-width-left` and `mat-width-right` in a 2 x 2 grid with the existing 1/8" steppers.
  - Same to Different copies the width to all four. Different to Same uses top.
  - `calculate()` calls `design.setMatBorders(...)`. A blank field counts as 0, as blank mat fields do now.
  - Update every list that names the old fields: input ids, defaults, reset, adjustment and error maps, labels, share links, fit, history and undo snapshots. `grep -n "mat-width-tb\|mat-width-lr\|mat-bottom-weight\|separate-mat-borders" platforms/web/index.html` must return nothing.
  - `getCurrentConfig()` keeps writing `mat_width_tb`, `mat_width_lr`, `separate_mat_borders` and `mat_bottom_weight` for older readers, and adds `mat_right_weight`.
  - Results, copied text, print and PDF use `borderRows`.
- [ ] **Step 4: Run** the web tests. Expected: PASS.
- [ ] **Step 5: Check in Chromium** at 375 px and 1280 px: change one border and confirm the frame grows by that amount while the others stay; undo and redo; open an old weighted link; turn Include mat off and on; reload a saved configuration; switch to mm. No console errors or sideways scrolling.
- [ ] **Step 6: Commit** `feat(web): set each mat border with one Same or Different control`

---

### Task 6: Web window guide

**Files:** Modify `platforms/web/mat-planner.mjs`, `styles.css`. Test: `mat-planner.test.mjs`.

**Interfaces - Produces:** `guideLayout({ fitted, matCuts }, edge)` with `edge` one of `'top' | 'bottom' | 'left' | 'right'`, returning `{ width, height, left, above, right, below, topPosition, leftPosition }` as seen on the bench, face down, with that edge on the left guide.

Face down with the top up, clockwise from the bench's left, the front's edges are: right, top, left, bottom. Turn that ring until the chosen edge is first.

- [ ] **Step 1: Write failing tests**

```js
test('face down, the front left and right swap in every orientation', () => {
    const d = { fitted: [10, 14], matCuts: { top: 1, bottom: 2, left: 3, right: 4 } };
    const row = edge => Object.values(guideLayout(d, edge));
    // width, height, left, above, right, below, TOP mark, LEFT mark
    assert.deepEqual(row('right'),  [14, 10, 4, 1, 3, 2, 'top', 'right']);
    assert.deepEqual(row('top'),    [10, 14, 1, 3, 2, 4, 'left', 'top']);
    assert.deepEqual(row('left'),   [14, 10, 3, 2, 4, 1, 'bottom', 'left']);
    assert.deepEqual(row('bottom'), [10, 14, 2, 4, 1, 3, 'right', 'bottom']);
});
```

  - `matches a board flipped and turned by hand`: 5,000 seeded random borders. Mirror the front window's coordinates across the vertical axis, rotate counterclockwise in quarter turns, measure to each side, and compare every field for all four edges. The test must not call any production geometry except `guideLayout`.
  - `equal borders need one setting`: no buttons, heading `All four edges`, one distance.
  - `one button per different distance`: borders (2, 2.5, 2, 2) give two buttons, `Top, left & right` and `Bottom`.
- [ ] **Step 2: Run** `node --test platforms/web/mat-planner.test.mjs`. Expected: FAIL.
- [ ] **Step 3: Implement.** Buttons come from `matGroups`. The diagram uses a group's first edge, except all-equal, which uses `'right'` so TOP is up. Reset the selected group to 0 when the design changes. Copy:
  - All equal: `Face down, mark the top and all four borders on the back. Set the guide once, then cut each edge between the two intersections.`
  - Otherwise: `Face down, mark TOP, LEFT and all four borders on the back. Left and right are named from the front, so with TOP up, LEFT is on your right. Put the edge against the guide and cut between the two intersections.` For a group of two or more, add `Repeat for the other edges in this group.`
- [ ] **Step 4: Run** the web tests. Expected: PASS. Check the diagrams in Chromium for all-equal, bottom-weighted and four different borders.
- [ ] **Step 5: Commit** `feat(web): condense the window guide and mirror uneven sides face down`

---

### Task 7: iOS bridge, state and borders control

**Files (in `platforms/mobile/`):** Modify `rust/src/api/simple.rs`, `lib/models/workshop_summary.dart`, `lib/state/design_state.dart`, `lib/screens/calculator_screen.dart`, `lib/screens/workbench_screen.dart`, `lib/services/export_service.dart`, `lib/widgets/fit_frame_dialog.dart`. Test: `test/design_state_test.dart`, `test/workshop_fixture.dart`, `test/results_card_test.dart`, `test/workbench_test.dart`, `test/fit_frame_dialog_test.dart`, `test/native/edits.dart`.

**Interfaces**
- Consumes: Tasks 1 and 2.
- Produces:
  - Bridge: `set_mat_borders(design_json: String, top: f64, bottom: f64, left: f64, right: f64, same: bool) -> String` and `get_mat_borders(design_json: String) -> String`, both `#[frb(sync)]`; `update_frame_design` accepts `mat_right_weight`
  - Dart: `typedef MatCuts = ({double top, double bottom, double left, double right})`; `enum MatEdge { top, bottom, left, right }`; `typedef MatEdgeGroup = ({List<MatEdge> edges, String label, double visible, double cut})`; `WorkshopSummary.matGroups` and `.matCentered`
  - `DesignState.matBorders` (`MatCuts`) and `DesignState.setMatBorders(MatCuts borders, {required bool same})`, a single undo step

- [ ] **Step 1: Write failing tests**
  - `design_state_test.dart`: merging a configuration without `mat_right_weight` sets it to 0; one with it keeps the value.
  - `native/edits.dart`, `each border is one undoable edit through the bridge`: set (2, 2.5, 1, 3), read it back, turn Include mat off and on, read the same four, undo to the original. Then set bottom to 0 and confirm the other three are unchanged.
  - `results_card_test.dart`, `workbench_test.dart`: groups listed by label with visible and cut distances; no text contains `Raised`.
  - `fit_frame_dialog_test.dart`: the preview lists each group.
- [ ] **Step 2: Regenerate the bridge** with `flutter_rust_bridge_codegen generate` from `platforms/mobile/` (2.11.1, matching the current bindings), then run `flutter test` and, after `cd rust && cargo build`, `flutter test test/native/edits.dart`. Expected: new tests FAIL.
- [ ] **Step 3: Implement.** Use the existing `SegmentedChoice` (label `Borders`, options `Same` / `Different`). Different shows two `AdaptiveFieldRow`s, Top and Bottom, then Left and Right, each a `PresetDimensionInput` with `DimensionPresets.matWidth`. Remove the Asymmetrical checkbox, the "Bottom-weight mat" button and `_editMatWeight`. Results, PDF, copied text and Workbench iterate `matGroups`, using one shared formatter.
- [ ] **Step 4: Run** `flutter analyze`, `flutter test`, the native test, and `cd rust && cargo test`. Expected: PASS.
- [ ] **Step 5: Commit** as two commits: `feat(bridge): set and read four mat borders` and `feat(app): set each mat border with one Same or Different control`

---

### Task 8: iOS window guide

**Files (in `platforms/mobile/`):** Modify `lib/widgets/mat_diagrams.dart`, `lib/widgets/mat_window_guide.dart`, `lib/screens/mat_planner_screen.dart`, `integration_test/workshop_test.dart`. Test: `test/mat_window_guide_test.dart`, `test/mat_planner_screen_test.dart`.

**Interfaces - Produces:** `guideLayout(WorkshopSummary summary, MatEdge edge)` returning `({double width, double height, double left, double above, double right, double below, AxisDirection topMark, AxisDirection leftMark})`. `GuideDiagram.paint` takes all its geometry from it. `MatEdge` replaces `GuideEdge`. `MatPlannerSession` stores the selected group index.

- [ ] **Step 1: Write failing tests**: the four rows of the Task 6 table with `AxisDirection` marks; the same 5,000-case flip-and-turn comparison written in Dart; one line and no buttons when all are equal; two buttons for (2, 2.5, 2, 2); four different borders in tape format at 320 px wide and 2x text with no exception.
- [ ] **Step 2: Run** `flutter test test/mat_window_guide_test.dart`. Expected: FAIL.
- [ ] **Step 3: Implement** with the same rules and copy as Task 6.
- [ ] **Step 4: Extend `workshop_test.dart`**: set four different borders, open the guide, select each group, and check each distance. Run it on a temporary simulator created for the test and deleted afterwards. Expected: `All tests passed!`
- [ ] **Step 5: Commit** `feat(app): condense the window guide and mirror uneven sides face down`

---

### Task 9: Docs and final check

**Files:** Modify `README.md`, `ARCHITECTURE.md` (bottom weighting, share links), `docs/plans/MAT_BORDERS_PLAN.md` (status), `docs/plans/README.md`, `platforms/mobile/docs/BACKUPS.md` (older versions ignore left/right offsets), `CLAUDE.md` if a listed fact changed.

- [ ] **Step 1: Update the docs.** `grep -rn -i "bottom weighting\|raised\|asymmetrical\|separate sides" README.md ARCHITECTURE.md platforms/web/index.html platforms/mobile/lib` must show no stale descriptions.
- [ ] **Step 2: Run everything**: `cd core && cargo test`; `./build_wasm.sh && node --test platforms/web/*.test.mjs`; `python3 scripts/check_presets_drift.py`; in mobile `flutter analyze && flutter test`. Expected: all pass.
- [ ] **Step 3: Compare platforms** for borders (1, 2.5, 3, 1.5): same outside size, cuts, groups and guide distances on web and iOS.
- [ ] **Step 4: Commit** `docs: describe independent mat borders and v4 links`
- [ ] **Step 5: Stop and report.** Merging, pushing, versioning and TestFlight each need the user's go-ahead.
