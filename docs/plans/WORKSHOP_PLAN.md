# ReferenceFrame workshop improvements

Starting points are root 9857107 and mobile 3621f35. Work locally in the two existing repositories. Each numbered step is a checkpoint. Keep commits small by concern and repository. Work on platform adapters independently within a checkpoint, with one owner per file. Record the checks and any outstanding device work. No deployment, tags or release version changes.

## Implementation record

All six checkpoints are implemented locally. The original plan follows below.
The last code revisions for this pass are root `291a144` and mobile `55800d0`.
The mobile repo is separate and stays local. Publish a v3-capable web reader
before distributing iOS builds that create weighted QR codes.

| Area | Where to start | Behavior checked |
|---|---|---|
| Cut sheets | `core/src/validation.rs`, `platforms/web/cut-sheet.test.mjs`, mobile `lib/services/export_service.dart` | Fitted cuts, exact seat, window and long-point lengths. Errors block export. The web timestamp sits clear of the QR code. |
| Save and restore | Mobile `lib/services/history_save.dart`, `lib/state/backup.dart`, `lib/state/storage.dart`, `docs/BACKUPS.md` | Snapshot saves, failed writes, checked iOS v3 files, staged images, merge and replace. Restore leaves the current design open. |
| Shared dimensions | `core/src/workshop.rs`, `core/tests/workshop_cases.json` | Both bridges run the same reference designs. Clients format the Rust measurements. |
| Existing frames | `fit_existing_frame`, `platforms/web/workshop.mjs`, mobile `lib/widgets/fit_frame_dialog.dart` | Preview a fit from opening or outside measurements and apply it in a single edit. |
| Mat cutting plan | `core/src/mat_planner/`, `platforms/web/mat-planner.mjs`, mobile `lib/screens/mat_planner_screen.dart` | Rank straight-cut layouts for the fitted blank on a stock sheet and guide the face-down window cuts. |
| Workshop and edits | `platforms/web/workshop.mjs`, mobile `lib/screens/workbench_screen.dart`, `lib/state/session_edits.dart` | Per-piece checks reset with changed measurements. Each client retains up to 40 edits for this session. |
| Mat and presentation | `core/src/frame.rs`, `core/src/shareable_url.rs`, mobile `lib/screens/photo_preview_screen.dart` | Equal and opposite border changes, trimmed-edge offsets, weighted v3 links and centered v2 links. Hold-to-compare lives in the iOS artwork preview. |

### Verification

- Rust core passed 428 tests including edge cases, golden SVGs and doctests.
  Two manual SVG dump helpers stayed ignored. Preset drift checks passed.
- The WASM build and 83 Node tests passed. A Chromium check exercised fit,
  undo, validation recovery, workbench and a weighted link. The rendered
  A4 PDF showed the expected cut offsets. Decoding its QR image with Core
  Image returned the printed URL. Deployment staging included the new module.
- On macOS, `bash scripts/check_mobile.sh` in the mobile repo passed 15 bridge,
  269 Flutter and two native-host tests. Flutter analysis and Fastfile syntax
  checks passed. The test lane logs both revisions. No release lane ran.
- Three integration tests passed on a disposable iPhone simulator across
  `integration_test/simple_test.dart` and `integration_test/workshop_test.dart`.
  The workshop flow fitted a frame, reversed and restored the edit, checked
  a cut, compared a pinned preview, generated a PDF with a sample artwork,
  restored the saved image and merged the same backup without duplication.

### Before release

Use the manual checks in mobile `docs/BACKUPS.md` to exercise the system
Files picker, including cancellation and a relaunch after restore. The
integration test used a temporary library and passed JSON directly into
the restore code. Reported write failures roll back. Termination between
file and preference writes can interrupt recovery. Keep an independent
backup until verified. Check a physical print for margins and try a
non-ASCII title. The iOS PDF library warned about its built-in fonts.
The simulator build used CocoaPods and warned that the printing and
Rust bridge plugins lack Swift Package Manager support.

## 1. Reliable cut sheets

1. Preserve the distinction between exact rabbet seat, fitted loose parts and mat window. Include glazing and backing with or without mat. Keep height × width consistent. Name the reference edge on miter cuts. Apply to print and text and align calculator labels. Default fixture in inches must give seat 12.5 × 16.5 and fitted 12.375 × 16.375. Exercise zero clearance, sight-size, unequal mats and metric. Check paper layout with long labels.
2. In Rust validate the *resulting* fitted panel against the opening for rabbet and sight-size. Do not alter the independent depth calculation or silently change input. Cover both sides of the boundary, the cap, default and Float exemption. Both clients should refuse a final cut sheet on errors but permit warnings. Dismissing an issue cannot enable export. Check every menu and autosave before writing anything.
3. Scope service-worker maintenance to ReferenceFrame caches, including deployed version stamps. Prove another app's cache survives.

## 2. Restore and save integrity

1. Separate created, duplicate and failed saves across Rust and Flutter. Preserve invalid originals and check preference write results. Snapshot the design, appearance, units and title when saving so a delayed duplicate action cannot capture later edits. Exercise decode failures and genuine duplicates.
2. Unify tape display preference storage, read earlier backups and migrate any legacy preference only when there is no current value. Document which settings travel.
3. Put restore next to backup on iOS. Use a system file picker. Parse and validate the complete mobile backup, version, schema, history and referenced images before mutation. Reject incompatible web files explicitly. Provide counts and merge/replace confirmation. Merge preserves local entries, resolves name and image conflicts deterministically and avoids duplicates on repeat import. Stage files and preserve previous preferences for rollback. Restore references before pruning images. Reload visible state after success. Check round trip, mixed history, malformed late field, missing image, cancellation and failed persistence.

## 3. Shared computation and simpler clients

Introduce a serializable Rust summary computed from a single design and wood allowances in inches. Distinguish named dimensions, quantities and miter endpoints, material lengths, depth, fitted size and validation. Expose through WASM and Flutter Rust Bridge. Reuse the snapshot for export and results so downstream views own formatting and layout. Preserve existing calls during migration. Factor independent export, appearance and input responsibilities out of large files as the work passes through them. Avoid a framework rewrite.

Use common reference cases through both bridges. Compare summaries, validations and link round trips including units. Keep version compatibility and golden SVG coverage. Run mobile checks locally because the root CI checkout excludes the nested repository. Preserve web deploy cache stamping for new assets.

## 4. Fit existing frames

Provide an optional solver for measured visible opening or outside dimensions. Outside less twice the moulding face gives the opening. Half the difference between opening and mat window gives each visible border. Preserve artwork, overlap and units. Reject impossible, non-finite and incompatible inputs before applying. Return both border widths as one edit through existing constraints, breaking the symmetric lock when needed. Test round trips including 16 × 20 outside, 0.75 face, 8 × 12 art and 0.125 overlap giving 3.375 borders. Check cancellation and metric.

## 5. Workshop and editing

1. Build a large-type workbench checklist from the same summary. Give each repeated part an independent check. Label long points and height/width, support mm, omit absent parts and invalidate stale checks when the cut plan changes. No new persisted job model.
2. Add bounded session undo/redo for committed design edits. Group compound changes and gestures, ignore no-ops and display preferences, clear redo on a new branch. Do not undo persisted saves or imports. Retain any referenced temporary artwork until its snapshot is discarded. Test bounds, reset, orientation, solver, edits after undo and focus handling.

## 6. Mat weighting and appearance

1. Represent the upward shift of the mat window in inches, default zero. Reduce top and increase bottom by equal amounts while keeping the outer size and window dimensions fixed. Bound by available border. Preserve old JSON, history and v0–v2 links. Extend the compact URL version and test round trips. Update plan, section where relevant, artwork crop, mobile animation, web and iOS editors and physical cut offsets together. Review affected goldens. No change to unweighted output geometry.
2. Add a temporary pinned appearance comparison in the artwork preview. Hold to compare and release or cancel to restore. Keep the original design, history and image files intact. Invalidate on artwork changes. Verify different woods, mat colour and crop with accessibility and cancellation.

## Acceptance

Use the smallest relevant tests per change and inspect staged paths before committing. Final checks include Rust core unit, edge, golden and doc tests, WASM build, Node storage and UI checks, preset drift, mobile bridge tests, Flutter tests and analysis. Exercise web and simulator flows where available, especially PDF legibility and restore. Treat unavailable runtime checks as outstanding. Keep legacy Python, tool assets, signing, release metadata and user data untouched.
