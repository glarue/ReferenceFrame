# ReferenceFrame Architecture

A picture-frame design calculator: one pure-Rust core, two thin platform
shells. All calculation, validation, formatting, and diagram (SVG) generation
lives in the core, so the web app and the iOS app compute identical numbers
and draw identical diagrams.

```
core/  (Rust, pure lib)
 ├── WASM   ──> platforms/web/wasm_bindings  ──> platforms/web       (GitHub Pages)
 └── FFI    ──> platforms/mobile/rust        ──> platforms/mobile    (Flutter, iOS App Store)
```

## Repositories

| Repo | Location | Contents | Remote |
|---|---|---|---|
| Root | `/` | core, web, build/release tooling, shared git hooks, docs | GitHub (public) |
| Mobile | `platforms/mobile/` | Flutter app, FRB bridge crate, Fastlane | none (local only) |

The root repo gitignores `platforms/mobile/`, so root CI never sees the mobile
code. Both repos use the shared `hooks/commit-msg` (conventional commits) via
`git config core.hooksPath`; see README.md for setup.

## Crates

| Crate | Path | Type | Role |
|---|---|---|---|
| `referenceframe_core` | `core/` | rlib | All business logic; no platform dependencies |
| `referenceframe_wasm` | `platforms/web/wasm_bindings/` | cdylib | `wasm-bindgen` wrapper; JS-facing names are camelCase |
| `rust_lib_referenceframe` | `platforms/mobile/rust/` | cdylib + staticlib | `flutter_rust_bridge` API (`src/api/simple.rs`); Dart bindings generated into `lib/src/rust/` |

Both wrappers depend on the core by path (`../../../core`). Only the WASM and
bridge crates' `Cargo.lock` files are tracked; the core library's is not.

## Core modules (`core/src/`)

| Module | Responsibility |
|---|---|
| `frame.rs` | `FrameDesign` (every input, in inches) and derived dimensions: opening, rabbet, matboard, fitted component sizes, depth stack, cut list, total wood |
| `workshop.rs` | `WorkshopSummary` for one validated design, including cut quantities, fitted sizes, offsets and wood allowances. `fit_existing_frame` previews a candidate from measured dimensions. |
| `mat_planner/` | `mat_cut_plans`: ranked straight-cut layouts for one fitted mat blank on a stock sheet (JSON in and out, integer nanometres internally). `yield_search.rs` finds the most matching blanks the offcuts can hold, within a fixed search budget. `border_fit.rs` (`mat_border_fits`) finds how much narrower the borders must be to get more mats from the sheet |
| `constraints.rs` | Input-constraint policy (`apply_input_constraints`): the one place both platforms clamp input; each clamp returns a user-facing, unit-aware notice |
| `validation.rs` | `validate_design`: errors/warnings for whatever is still out of range, against a user-editable `ValidationConfig` |
| `conversions.rs`, `input_parser.rs` | inches/mm conversion; fraction, decimal, and mm formatting; parsing input like `12 3/4` |
| `aspect_ratio.rs` | Ratio display names and aspect-lock math |
| `joinery.rs` | Spline (corner key) slot planning for mitered corners |
| `hanging.rs` | D-ring placement and picture-wire sizing |
| `weight.rs` | Weight estimate from sourced material densities (with error bounds) and wire tension |
| `shareable_url.rs` | Compact binary share-link format (see below) |
| `overlay_params.rs` | Spline/hanging/weight overlay parameters and the JSON helpers both bindings call (one parse per request) |
| `diagram_request.rs` | `DiagramRequest` = `DiagramOptions` + theme (light/dark/pdf): the single options-object entry point for diagram SVGs on both platforms |
| `history.rs` | Design-history entries (versioned, capped list) |
| `presets.rs` | Loads `core/data/presets.json` (compiled in with `include_str!`) |
| `version.rs` | Version info from Cargo.toml |
| `visualization/` | SVG generation: plan view (`plan_svg.rs`), section view (`section_svg.rs`), combined/entry points (`svg.rs`), geometry (`geometry/{mod,plan,section}.rs`), callouts/layout/collision, overlays (spline/hanging), `style.rs` (`DiagramStyle`, incl. `for_dark()`/`for_pdf()`) |

### Key concepts

- **Units.** Everything is inches internally. mm is converted on input and
  formatted on display.
- **Single source of truth.** `core/data/presets.json` holds defaults, presets,
  validation limits, aspect ratios, and the 10-color palette with light/dark
  variants. Values that platform code must duplicate (CSS variables, Dart
  constants, inline JS) are checked by `scripts/check_presets_drift.py` in CI.
  The Dart checks run only where the mobile repo is checked out.
- **Frame styles.** `FrameStyle { Rabbet, SightSize, Float }` sits behind one
  signed quantity, `lip_over_art()`:
  - `> 0` for Rabbet: the lip overlaps the art.
  - `= 0` for SightSize: the opening equals the art, and the lip holds the
    oversized glazing and backing.
  - Float (a negative reveal) is groundwork only. It is carried in the data
    model and share links but behaves like sight-size and isn't offered in
    the UI. See `FLOAT_FRAME_PLAN.md`.
- **Constrain, then validate.** Input first passes through the constraint
  policy, which fixes what can be fixed and reports each change. Validation
  then reports whatever is still out of range. Neither platform clamps on its
  own.
- **Section view scale.** The section is drawn at one fixed scale whatever the
  face width: it is fit to a 3" reference moulding (`SECTION_REFERENCE_WIDTH`,
  more for a very wide rabbet). Faces up to 3" draw at true width; wider ones get
  an axis break drawn at 3". A narrower face's viewBox is padded by exactly the
  width it doesn't use, so the same depth always draws the same size. The stack
  total is a summed row of the label column; labels wrap a parenthetical (or a
  spline label's " · ") onto further lines.
- **Combined view layout ("fill, then space evenly").** The section lays out on a
  tall canvas (always width-fit) and takes its natural height up to half; the
  plan gets the rest. Leftover height is split equally between every gap (top,
  plan to overlay card, card to section, section to legend, bottom) up to a cap,
  then the stack is centred (`svg.rs::generate_combined_view`).
- **Wood grain.** `DiagramOptions::wood` (`visualization/wood/`) draws the frame
  face as procedural vector grain from `core/data/wood_appearance.json`; off by
  default (output unchanged). `tone` picks a lighter/darker palette and a nonzero
  `reshuffle` draws a different board with knobs varied within reviewed spans.
  See `docs/plans/WOOD_GRAIN_PLAN.md`.
- **Photo preview.** `generate_presentation` (`visualization/presentation.rs`)
  draws the frame as it will look, with no markings: wood or flat face, a filled
  mat (`presets.json` `mat_colors`) with its bevel, lip and wall shadows. Its
  photo window is left transparent for a platform photo layer (live previews),
  embeds the photo, or shows a placeholder; `PhotoLayout` gives the window,
  artwork and photo rects. A design's mat colour, wood and photo are its
  `DesignLook` (`look.rs`), kept on history entries. iOS stores photos as
  downscaled JPEGs in the app's documents (`PhotoStore`). See
  `docs/plans/PHOTO_PREVIEW_PLAN.md`.
- **Assembly clearance.** `assembly_margin` undersizes the parts that drop into
  the rabbet (glazing, backing, mat outer edge) to a "cut to fit" size. The
  exact rabbet opening is still what the diagrams draw. Mat cuts start at
  the trimmed outer edges. A fitted panel must extend past the visible opening
  for rabbet and sight-size frames. Errors block cut sheets, warnings allow them.
- **Mat borders.** Each side of the mat can differ. `mat_width_top_bottom` and
  `mat_width_sides` hold each pair's average, which alone sets the frame and
  blank sizes. `mat_bottom_weight` and `mat_right_weight` hold how far the
  bottom and right borders exceed it, in inches. They may be negative, and
  missing values mean zero. Convert with `set_mat_borders` and
  `visible_mat_borders`, never in the clients. `mat_edge_groups` groups equal
  edges for results, cut sheets and the window guide.
  `symmetrical_mat` only records the Equal choice. Clients work out Equal,
  Paired or Custom from the borders and never save it.
- **Shareable URLs.** A design is packed into a fixed-point binary payload,
  base64url-encoded, and carried in `?d=`.
  - Centered designs retain v2 (39 bytes). A larger bottom border
    adds a three-byte field (v3, 42 bytes). A larger top border, or uneven
    sides, adds two signed three-byte fields instead (v4, 45 bytes). The
    encoder picks the oldest format that fits. The decoder accepts v0 through v4.
    Artwork images stay out of the payload.
  - New fields are appended and the version bumped.
  - Both platforms encode links: web share links, and the QR code in the
    PDFs. Only the web app opens them.

## Platforms

**Web (`platforms/web/`).**
- `mat-planner.mjs` owns the mat cutting plan, window guide and saved stock sizes. Layouts come from the core `mat_planner`. `attachSheetFit` is the "Fit to a mat sheet" row and panel beside the borders; `MatSheet` is the sheet and cutter both share.
- `index.html` loads `pkg/referenceframe_wasm.js`, `mat-planner.mjs` and `workshop.mjs`. The
  latter owns the fit controls, checklist and session edits. Both clients
  use the Rust summary for measurements and format them locally.
  `core/tests/workshop_cases.json` supplies fixtures for both bridges.
- `storage.js` handles localStorage (saved configs, history, settings) and has Node tests in `storage.test.mjs`.
- `sw.js` is the service worker (network-first for app files). Activation prunes only obsolete ReferenceFrame caches.
- PDF export uses jsPDF and svg2pdf.js from a CDN.

**iOS (`platforms/mobile/`).**
- Flutter, with the `lib/` layout:
  - `state/design_state.dart`: the app state, which wraps the bridge
  - `state/session_edits.dart` retains up to 40 edits and the current snapshot. Referenced temporary artwork survives undo and redo.
  - `state/backup.dart` validates iOS v3 backups with the bridge. `state/storage.dart` stages artwork and writes preferences with rollback on reported failure. See `docs/BACKUPS.md` in the mobile repo.
  - `screens/`, `widgets/`, `services/`: export, colors, haptics, artwork images (`photo_store.dart`), the one-time App Store rating request (`review_prompt.dart`)
  - `screens/mat_planner_screen.dart` is the mat cutting plan opened from Workbench. `models/mat_cut_plan.dart` decodes the core layouts and `state/mat_stock_sizes.dart` keeps recent and saved sheets on the device. `widgets/mat_sheet_row.dart` shows mats per sheet beside the borders in Dimensions; `state/mat_sheet.dart` is the sheet and cutter both share.
  - `lib/src/rust/`: the generated bindings (don't edit)
- `frame_preview.dart` draws the live animated preview natively. Every other diagram comes from the core SVG.
- `photo_preview_screen.dart` is the framed-artwork preview (core presentation SVG over a native image layer). A temporary pin compares wood, mat colour and crop while the user holds Compare.

## Build, test, release

| Task | Command |
|---|---|
| Core tests (unit + edge + golden SVG + doctests) | `cd core && cargo test` |
| Palette/preset drift check | `python3 scripts/check_presets_drift.py` |
| Web tests after building WASM | `node --test platforms/web/*.test.mjs` |
| Build WASM (always from the repo root; output only to `platforms/web/pkg/`) | `./build_wasm.sh` |
| Local web server (`:8887`, WASM MIME + no-cache) | `cd platforms/web && python3 serve.py` |
| iOS dev run (rebuilds Rust when core/bridge sources or `presets.json` change) | `cd platforms/mobile && ./rebuild.sh run` |
| Regenerate Dart bindings after bridge API changes | `cd platforms/mobile && flutter_rust_bridge_codegen generate` |
| Mobile tests on macOS | `cd platforms/mobile && bash scripts/check_mobile.sh` |

**CI (root repo, GitHub Actions).**
- `test.yml` runs on every push and PR: core tests, the drift check, and the storage tests.
- `deploy.yml` runs on push to `main`:
  1. It reuses `test.yml` and deploys only if the tests pass.
  2. It builds the WASM with a pinned wasm-pack and runs the full Node suite.
  3. It stamps the commit SHA into six asset URLs in `index.html` and the matching precache URLs and cache names in `sw.js`.
  4. It publishes to GitHub Pages. The Pages source must stay set to **GitHub Actions**.

**Versioning.**
- `./release.sh` (dry run) and `./release.sh --apply` read conventional commits and bump three scopes independently:
  - `core`: `core/Cargo.toml`, tag `core-v*`
  - `app`: `pubspec.yaml`, tag `app-v*`
  - `bridge`: `rust/Cargo.toml`, tag `bridge-v*`
- Bump rules:
  - `feat` → minor
  - other shipping types → patch
  - `docs`/`test` and build-number-only commits → no bump
- iOS build numbers belong to Fastlane.
- The iOS release flow (`bump_build` → `beta` → `submit`) is documented in `platforms/mobile/RELEASING.md`.
