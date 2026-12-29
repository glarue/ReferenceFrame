# Fit more mats per sheet

Slightly narrower borders can let a stock sheet yield more mats of the same
size. Show how much narrower, before anything is cut and again in the mat
cutting plan. Ships in app 1.20.0.

## Behavior

- All borders shrink by the same proportion, then round down to 1/16" (1 mm in
  metric). Never below half the present borders. The artwork is unchanged and
  the frame gets smaller.
- List each step that adds mats, up to four. A count includes the mat being made.
- **Dimensions / design form:** one row under "Fit an existing frame". No sheet
  yet: "Fit to a mat sheet". Otherwise the count per sheet and the first step.
  It opens a panel with the sheet size and every step; Use sets the borders as
  one undoable edit.
- **Mat cutting plan:** a collapsed row above the layouts, only when a step
  exists. Use selects the fullest layout. If cuts are marked, confirm first:
  the rails, glazing and backing change size and the marks are cleared.
- Both places share one sheet, max pass and rotation setting. The last sheet
  used is restored after a restart.
- "No spare material" when a mat 1/32" larger would lose a mat, with what
  one more mark off every border would leave.

## Approaches

1. Row beside the borders plus a row in the mat plan (chosen).
2. Mat plan only: too late, the rails may be cut.
3. An extra card among the cut layouts: reads as a layout for the same mat.

## Parts

- `core/src/mat_planner/border_fit.rs`: `mat_border_fits(json)`, exposed as
  `matBorderFits` (WASM) and `mat_border_fits` (bridge).
- Web: `mat-planner.mjs`. iOS: `state/mat_sheet.dart`,
  `models/mat_border_fit.dart`, `widgets/border_fit_rows.dart`,
  `widgets/mat_sheet_row.dart`.
