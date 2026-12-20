# ReferenceFrame workshop improvements

Starting points are root 9857107 and mobile 3621f35. Work locally in the two existing repositories. Each numbered step is a checkpoint. Keep commits small by concern and repository. Work on platform adapters independently within a checkpoint, with one owner per file. Record the checks and any outstanding device work. No deployment, tags or release version changes.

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
