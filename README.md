# ReferenceFrame

A picture-frame design calculator for woodworkers, built on a shared Rust core.

[![Download on the App Store](https://developer.apple.com/assets/elements/badges/download-on-the-app-store.svg)](https://apps.apple.com/us/app/referenceframe/id6758589669)

**Web app:** https://glarue.github.io/ReferenceFrame

![ReferenceFrame Web Interface](docs/images/main_interface.png)

## Features

- **Frame math:**
  - opening, rabbet, and matboard sizes
  - cut list (inside and outside lengths of the mitered pieces) and total wood
  - depth stack (glazing, mat, art, backing) against rabbet depth
- **Frame styles:**
  - traditional **rabbet**, where the lip overlaps the art
  - **sight-size**, where the opening equals the art and the lip holds oversized glazing and backing
  - float frames are planned (`FLOAT_FRAME_PLAN.md`)
- **Mats** have configurable overlap and either the same border all round or a different one on each side. Changing one border resizes the frame and leaves the other three alone. For a bottom-weighted mat, choose Different and enter a larger bottom border.
- **Fit an existing frame** previews borders from a visible opening or outside measurements. Enter the moulding width first when measuring the outside.
- **Workbench** has its own mobile tab and a button in the web header. It groups matching rails in pairs or all four for a square frame. Tap anywhere on a row once per cut. A half-filled box shows the first rail in a pair, and a four-part grid tracks square frames. Each panel and mat cut has its own check.
  - Tap a completed row to reset just that row to zero. Undo reverses the last action, including clearing all checks.
  - Changing the cut plan clears progress. The illustrations show orientation and materials. Use the printed measurements for cuts.
  - **Mat cutting plan** opens for matted frames. The window guide works without stock dimensions. Place the fitted blank face down and follow the marks to make on the back. Edges are named from the front, so face down the left edge is on your right. Edges needing the same distance share one setting. Use the displayed distance from the edge, including any mat hidden under the frame lip. Check your cutter’s instructions for blade direction, depth and stop calibration.
  - To size the blank, enter the squared sheet height and width. Set **Max pass** to the usable cutting length if space is limited. Disable rotation for directional stock. Select a layout for numbered straight cuts, measuring from the indicated edges. Only the numbered lines are cuts for this blank.
  - **Largest offcut** preserves the largest intact rectangle. **Most matching mats** maximizes the additional blanks available across the offcuts. Dashed outlines show one layout for those future blanks. Both assume full-length cuts on each piece and negligible material loss to the knife. The planner falls back to largest offcut with a notice for unusually large searches.
  - **Sizes** offers common sheets, the last five you used and any you save, including offcuts. Recent and saved sizes stay on the device and are not included in backups. Changing the design clears the current sheet. Switching units converts it on the web and clears it on iOS.
- **Design edits** support undo and redo for up to 40 changes in the current session.
- **Assembly clearance:** "cut to fit" sizes for glazing, backing, and the mat's outer edge.
- **Joinery and hanging:**
  - spline (corner key) slot planning
  - D-ring placement and picture-wire length
  - both are optional diagram layers
- **Weight estimate** from sourced material densities, with wire tension.
- **Constraint notices:** input the design can't physically hold (for example, a rabbet wider than the moulding allows) is clamped by one shared core policy. You get a short explanation of each clamp. User-editable validation limits catch the rest.
- **Diagrams:** vector plan and section views generated in Rust, with light and dark themes.
- **Units:** inches (fractions or decimal) or mm. All math is done in inches.
- **Output:**
  - PDF export with the diagrams and a QR code linking to the design
  - a plain-text cut list (web)
- **Saving:** saved configurations, design history, customizable dimension colors, and presets from a single `core/data/presets.json`.

### Platform differences

| | Web | iOS |
|---|---|---|
| Share links (`?d=…`) | create and open | create (in the PDF QR code and share sheet) |
| Print stylesheet, copy cut list to clipboard | yes | — |
| Live animated preview, pinch-zoom/pan, diagram detail levels | — | yes |
| Haptics, native share sheet, custom defaults at launch | — | yes |

On iOS, pin a look in the artwork preview and hold **Compare** to see it again.
Use **Saved Data** to export an iOS backup or restore one from Files. Merge adds
missing items. Replace asks before overwriting the library. A backup can contain
artwork images and should be kept private. Web backups use a different format.

Share links carry base64url design data in `?d=`. Centered designs use v2
(39 bytes). A larger bottom border uses v3 (42 bytes). A larger top border, or
left and right borders that differ, uses v4 (45 bytes). The web app opens v0
through v4 links. A page cached from before a format was added reports an error
instead of opening it. The links and QR codes omit artwork images.

## Architecture

```
core/                   Pure Rust business logic + SVG generation (all platforms)
  data/presets.json     Single source of truth: defaults, presets, limits, palette
platforms/web/          Web app: index.html + workshop.mjs + styles.css + wasm_bindings/ (WASM wrapper)
platforms/mobile/       Flutter iOS app (separate git repo): lib/, rust/ (FFI bridge), ios/ (Fastlane)
hooks/                  Shared commit-msg hook (conventional commits)
scripts/                check_presets_drift.py (cross-platform SSOT check, runs in CI)
release.sh              Conventional-commit version bumping (core / app / bridge)
build_wasm.sh           WASM build → platforms/web/pkg/
legacy/pyscript/        Archived original PyScript version
docs/                   Plans (docs/plans/) and archived docs (docs/archive/)
```

See [ARCHITECTURE.md](ARCHITECTURE.md) for the module layout, key concepts,
and the build and release flow.

## Development

**One-time setup** (after cloning): turn on the shared commit-msg hook. It enforces conventional commits.
```bash
git config core.hooksPath hooks/
# The mobile repo points its own core.hooksPath at this same hooks/ directory
```

**Core** (all platforms):
```bash
cargo test --manifest-path core/Cargo.toml  # unit + edge-case + golden SVG + doctests
python3 scripts/check_presets_drift.py
```

**Web:**
```bash
./build_wasm.sh                              # always from the repo root → platforms/web/pkg/
node --test platforms/web/*.test.mjs         # includes built WASM
cd platforms/web && python3 serve.py         # http://localhost:8887
```

**iOS:**
```bash
cd platforms/mobile
./rebuild.sh run      # rebuilds Rust when core/bridge sources change, then flutter run
bash scripts/check_mobile.sh  # macOS host, including the Rust bridge
```

## Tech Stack

| Layer | Technology |
|---|---|
| Core | Rust (pure, no platform dependencies) |
| Web | Rust → WASM via wasm-bindgen |
| iOS | Rust → FFI via flutter_rust_bridge → Flutter |
| Visualization | SVG generated in Rust |
| PDF (web) | jsPDF + svg2pdf.js |
| PDF (iOS) | Dart `pdf` package with embedded SVG |

## Deployment

**Web:** every push to `main` deploys to GitHub Pages through `.github/workflows/deploy.yml`, if the tests pass. The workflow builds the WASM and stamps the commit SHA into the cache-busting URLs and service-worker caches of the deployed copy.

**iOS:** built and uploaded with Fastlane from `platforms/mobile/ios/`. See `platforms/mobile/RELEASING.md` in the mobile repo.

## Versioning

`release.sh` scans conventional commits and bumps semver independently per scope:

| Scope | Version file | Tag |
|---|---|---|
| core | `core/Cargo.toml` | `core-v*` |
| app | `platforms/mobile/pubspec.yaml` | `app-v*` |
| bridge | `platforms/mobile/rust/Cargo.toml` | `bridge-v*` |

```bash
./release.sh           # Dry run
./release.sh --apply   # Bump, commit, and tag (refuses on a dirty tree)
```

## License

MIT OR Apache-2.0
