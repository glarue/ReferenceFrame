//! Golden SVG regression test matrix.
//!
//! Generates SVGs for a matrix of designs x view options x display settings
//! and compares them against stored golden files.
//!
//! - Normal run: compare generated SVG against golden file, fail on mismatch.
//! - `UPDATE_GOLDEN=1 cargo test`: overwrite golden files with current output.
//! - First run (no golden file): auto-create it locally (no env var needed);
//!   under CI (`CI` env var set) a missing golden FAILS instead, so a case
//!   can't pass by silently recording its own output.

use std::path::PathBuf;

use referenceframe_core::{FrameDesign, FrameStyle};
use referenceframe_core::frame::MatCuts;
use referenceframe_core::visualization::{
    DepthCues, DiagramOptions, ViewOption, WoodLod, WoodRender, WoodTone, generate_diagram,
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Canonical base design with every field set explicitly (no reliance on
/// presets.json defaults).  Callers override the fields they care about.
fn base_design() -> FrameDesign {
    FrameDesign {
        artwork_width: 8.0,
        artwork_height: 10.0,
        mat_width_top_bottom: 0.0,
        mat_bottom_weight: 0.0,
        mat_right_weight: 0.0,
        mat_width_sides: 0.0,
        mat_overlap: 0.125,
        rabbet_width: 0.375,
        rabbet_depth: 0.375,
        frame_material_width: 1.0,
        matboard_thickness: 0.055,
        artwork_thickness: 0.008,
        backing_thickness: 0.125,
        glazing_thickness: 0.093,
        frame_material_depth: 0.75,
        assembly_margin: 0.0625,
        symmetrical_mat: true,
        no_artwork_margin: false,
        frame_style: FrameStyle::Rabbet,
        float_reveal: 0.0,
    }
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden_svgs")
}

/// Every `&` in emitted SVG must start a known entity — a bare ampersand is
/// invalid XML and breaks browser rendering even though string comparison
/// passes. (Caught in the wild via a "Joinery & Hanging" label.)
fn assert_valid_entities(name: &str, svg: &str) {
    for (i, _) in svg.match_indices('&') {
        let rest = &svg[i + 1..];
        let ok = ["amp;", "lt;", "gt;", "quot;", "apos;", "#"]
            .iter()
            .any(|e| rest.starts_with(e));
        assert!(
            ok,
            "`{name}`: bare `&` at byte {i} is invalid XML: ...{}...",
            &svg[i.saturating_sub(40)..(i + 20).min(svg.len())]
        );
    }
}

/// Compare `svg` against the golden file at `name.svg` (after checking entities).
///
/// - If `UPDATE_GOLDEN=1`, always write.
/// - If the golden file does not exist: fail under CI, otherwise create it
///   (first-run friendly locally).
/// - Otherwise assert equality.
fn assert_golden(name: &str, svg: &str) {
    assert_valid_entities(name, svg);
    let path = golden_dir().join(format!("{name}.svg"));
    let update = std::env::var("UPDATE_GOLDEN").map(|v| v == "1").unwrap_or(false);
    // GitHub Actions (and most CI) sets CI=true; treat empty/"0"/"false" as unset.
    let in_ci = std::env::var("CI")
        .map(|v| !v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false"))
        .unwrap_or(false);

    if !update && !path.exists() && in_ci {
        panic!(
            "Golden file missing for `{name}`: {}\n\
             Generate it locally (run `cargo test` without CI set, or with \
             UPDATE_GOLDEN=1), review it, and commit it.",
            path.display(),
        );
    }

    if update || !path.exists() {
        std::fs::write(&path, svg).unwrap_or_else(|e| {
            panic!("Failed to write golden file {}: {e}", path.display());
        });
        // On first creation we don't fail — the file is simply recorded.
        return;
    }

    let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!("Failed to read golden file {}: {e}", path.display());
    });

    if expected != svg {
        // Write the actual output next to the golden for easy diffing.
        let actual_path = golden_dir().join(format!("{name}.actual.svg"));
        let _ = std::fs::write(&actual_path, svg);
        panic!(
            "Golden SVG mismatch for `{name}`.\n\
             Golden: {}\n\
             Actual: {}\n\
             Run with UPDATE_GOLDEN=1 to accept the new output.",
            path.display(),
            actual_path.display(),
        );
    }
}

// ---------------------------------------------------------------------------
// Design builders
// ---------------------------------------------------------------------------

fn standard_8x10() -> FrameDesign {
    FrameDesign {
        artwork_width: 10.0,
        artwork_height: 8.0,
        frame_material_width: 1.0,
        frame_material_depth: 0.75,
        rabbet_width: 0.375,
        rabbet_depth: 0.375,
        ..base_design()
    }
}

fn matted_16x20() -> FrameDesign {
    FrameDesign {
        artwork_width: 20.0,
        artwork_height: 16.0,
        mat_width_top_bottom: 2.0,
        mat_width_sides: 2.0,
        frame_material_width: 1.5,
        frame_material_depth: 0.75,
        rabbet_width: 0.375,
        rabbet_depth: 0.375,
        ..base_design()
    }
}

fn bottom_weighted_16x20() -> FrameDesign {
    FrameDesign {
        mat_bottom_weight: 0.5,
        ..matted_16x20()
    }
}

fn with_borders(mut design: FrameDesign, top: f64, bottom: f64, left: f64, right: f64) -> FrameDesign {
    design.set_mat_borders(MatCuts { top, bottom, left, right }, false);
    design
}

fn top_heavy_16x20() -> FrameDesign {
    with_borders(matted_16x20(), 3.0, 2.0, 2.0, 2.0)
}

fn right_heavy_16x20() -> FrameDesign {
    with_borders(matted_16x20(), 2.0, 2.0, 1.5, 3.0)
}

fn four_borders_16x20() -> FrameDesign {
    with_borders(matted_16x20(), 1.0, 2.5, 3.0, 1.5)
}

fn four_borders_20x16_portrait() -> FrameDesign {
    let art = matted_16x20();
    let (long, short) = (art.artwork_width.max(art.artwork_height), art.artwork_width.min(art.artwork_height));
    FrameDesign { artwork_height: long, artwork_width: short, ..four_borders_16x20() }
}

/// The window meets the frame's inside edge at the top.
fn zero_top_16x20() -> FrameDesign {
    with_borders(matted_16x20(), 0.0, 2.5, 2.0, 2.0)
}

/// Cropped, so the corner inset covers where the left and bottom cuts sit.
fn four_borders_wide_50x18() -> FrameDesign {
    with_borders(wide_50x18(), 1.0, 2.5, 3.0, 1.5)
}

fn wide_50x18() -> FrameDesign {
    FrameDesign {
        artwork_width: 50.0,
        artwork_height: 18.0,
        frame_material_width: 1.0,
        ..base_design()
    }
}

fn tall_8x60() -> FrameDesign {
    FrameDesign {
        artwork_width: 8.0,
        artwork_height: 60.0,
        frame_material_width: 1.0,
        ..base_design()
    }
}

fn small_4x6() -> FrameDesign {
    FrameDesign {
        artwork_width: 6.0,
        artwork_height: 4.0,
        frame_material_width: 0.75,
        ..base_design()
    }
}

fn dual_break() -> FrameDesign {
    FrameDesign {
        artwork_width: 80.0,
        artwork_height: 80.0,
        frame_material_width: 1.0,
        ..base_design()
    }
}

fn asymmetric_mat() -> FrameDesign {
    FrameDesign {
        artwork_width: 14.0,
        artwork_height: 11.0,
        mat_width_top_bottom: 2.5,
        mat_width_sides: 2.0,
        frame_material_width: 1.0,
        symmetrical_mat: false,
        ..base_design()
    }
}

/// Sight-size frame: opening = artwork, no lip over the art face.
fn sight_size_11x14() -> FrameDesign {
    FrameDesign {
        artwork_width: 14.0,
        artwork_height: 11.0,
        frame_material_width: 1.0,
        frame_material_depth: 0.75,
        rabbet_width: 0.375,
        rabbet_depth: 0.375,
        frame_style: FrameStyle::SightSize,
        ..base_design()
    }
}

// ---------------------------------------------------------------------------
// Options builders
// ---------------------------------------------------------------------------

fn opts_plan_inches() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::PlanOnly,
        canvas_width: 800.0,
        canvas_height: 600.0,
        ..Default::default()
    }
}

fn opts_section_inches() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::SectionOnly,
        canvas_width: 800.0,
        canvas_height: 600.0,
        ..Default::default()
    }
}

fn opts_both_inches() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::Both,
        canvas_width: 800.0,
        canvas_height: 600.0,
        ..Default::default()
    }
}

fn opts_plan_mm() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::PlanOnly,
        canvas_width: 800.0,
        canvas_height: 600.0,
        unit_mm: true,
        ..Default::default()
    }
}

fn opts_plan_decimal() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::PlanOnly,
        canvas_width: 800.0,
        canvas_height: 600.0,
        use_decimal_display: true,
        ..Default::default()
    }
}

fn wood(species: &str, lod: WoodLod, depth: DepthCues) -> Option<WoodRender> {
    Some(WoodRender { species: species.into(), variant: None, tone: WoodTone::Natural, lod, depth, reshuffle: 0 })
}

/// Wood grain over the plan view (one ring-porous, one softwood); the
/// generator itself is unit-tested in `visualization::wood`.
fn opts_plan_red_oak() -> DiagramOptions {
    DiagramOptions { wood: wood("red_oak", WoodLod::Grain, DepthCues::Inner), ..opts_plan_inches() }
}

fn opts_plan_douglas_fir() -> DiagramOptions {
    DiagramOptions { wood: wood("douglas_fir", WoodLod::Grain, DepthCues::Inner), ..opts_plan_inches() }
}

/// Axis-break masks over the grain, and the corner-detail inset's own grain.
fn opts_plan_generic() -> DiagramOptions {
    DiagramOptions { wood: wood("generic", WoodLod::Grain, DepthCues::Inner), ..opts_plan_inches() }
}

/// Flat LOD keeps these small; they pin the wiring (section colour, flat
/// corner detail, preview wall shadow), not the grain.
fn opts_both_cherry_flat() -> DiagramOptions {
    DiagramOptions { wood: wood("black_cherry", WoodLod::Flat, DepthCues::Inner), ..opts_both_inches() }
}

fn opts_preview_walnut_flat() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::PlanOnly,
        canvas_width: 400.0,
        canvas_height: 500.0,
        show_callouts: false,
        wood: wood("black_walnut", WoodLod::Flat, DepthCues::InnerAndWall),
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Matrix definition
// ---------------------------------------------------------------------------

struct MatrixEntry {
    name: &'static str,
    design_fn: fn() -> FrameDesign,
    options_fn: fn() -> DiagramOptions,
}

/// Full test matrix.
///
/// Every base design (7) gets PlanOnly, SectionOnly, and Both in inches.
/// A representative subset also gets mm and decimal views, followed by
/// sight-size, spline/hanging overlay, interference, portrait-canvas and wood cases.
const MATRIX: &[MatrixEntry] = &[
    // -- All designs x PlanOnly x inches (8) --
    MatrixEntry { name: "standard_8x10_plan_inches",   design_fn: standard_8x10,   options_fn: opts_plan_inches },
    MatrixEntry { name: "weighted_16x20_plan_inches",  design_fn: bottom_weighted_16x20, options_fn: opts_plan_inches },
    MatrixEntry { name: "matted_16x20_plan_inches",    design_fn: matted_16x20,    options_fn: opts_plan_inches },
    MatrixEntry { name: "wide_50x18_plan_inches",      design_fn: wide_50x18,      options_fn: opts_plan_inches },
    MatrixEntry { name: "tall_8x60_plan_inches",       design_fn: tall_8x60,       options_fn: opts_plan_inches },
    MatrixEntry { name: "small_4x6_plan_inches",       design_fn: small_4x6,       options_fn: opts_plan_inches },
    MatrixEntry { name: "dual_break_plan_inches",      design_fn: dual_break,       options_fn: opts_plan_inches },
    MatrixEntry { name: "asymmetric_mat_plan_inches",  design_fn: asymmetric_mat,   options_fn: opts_plan_inches },

    // -- Uneven mat borders x PlanOnly, plus Both and mm for four different borders --
    MatrixEntry { name: "top_heavy_16x20_plan_inches",    design_fn: top_heavy_16x20,    options_fn: opts_plan_inches },
    MatrixEntry { name: "right_heavy_16x20_plan_inches",  design_fn: right_heavy_16x20,  options_fn: opts_plan_inches },
    MatrixEntry { name: "zero_top_16x20_plan_inches",     design_fn: zero_top_16x20,     options_fn: opts_plan_inches },
    MatrixEntry { name: "four_borders_16x20_plan_inches", design_fn: four_borders_16x20, options_fn: opts_plan_inches },
    MatrixEntry { name: "four_borders_16x20_plan_mm",     design_fn: four_borders_16x20, options_fn: opts_plan_mm },
    MatrixEntry { name: "four_borders_16x20_both_inches", design_fn: four_borders_16x20, options_fn: opts_both_inches },
    MatrixEntry { name: "four_borders_20x16_portrait_plan_inches", design_fn: four_borders_20x16_portrait, options_fn: opts_plan_inches },
    MatrixEntry { name: "four_borders_wide_50x18_plan_inches",     design_fn: four_borders_wide_50x18,     options_fn: opts_plan_inches },

    // -- All designs x SectionOnly x inches (7) --
    MatrixEntry { name: "standard_8x10_section_inches",   design_fn: standard_8x10,   options_fn: opts_section_inches },
    MatrixEntry { name: "matted_16x20_section_inches",    design_fn: matted_16x20,    options_fn: opts_section_inches },
    MatrixEntry { name: "wide_50x18_section_inches",      design_fn: wide_50x18,      options_fn: opts_section_inches },
    MatrixEntry { name: "tall_8x60_section_inches",       design_fn: tall_8x60,       options_fn: opts_section_inches },
    MatrixEntry { name: "small_4x6_section_inches",       design_fn: small_4x6,       options_fn: opts_section_inches },
    MatrixEntry { name: "dual_break_section_inches",      design_fn: dual_break,       options_fn: opts_section_inches },
    MatrixEntry { name: "asymmetric_mat_section_inches",  design_fn: asymmetric_mat,   options_fn: opts_section_inches },

    // -- All designs x Both x inches (7) --
    MatrixEntry { name: "standard_8x10_both_inches",   design_fn: standard_8x10,   options_fn: opts_both_inches },
    MatrixEntry { name: "matted_16x20_both_inches",    design_fn: matted_16x20,    options_fn: opts_both_inches },
    MatrixEntry { name: "wide_50x18_both_inches",      design_fn: wide_50x18,      options_fn: opts_both_inches },
    MatrixEntry { name: "tall_8x60_both_inches",       design_fn: tall_8x60,       options_fn: opts_both_inches },
    MatrixEntry { name: "small_4x6_both_inches",       design_fn: small_4x6,       options_fn: opts_both_inches },
    MatrixEntry { name: "dual_break_both_inches",      design_fn: dual_break,       options_fn: opts_both_inches },
    MatrixEntry { name: "asymmetric_mat_both_inches",  design_fn: asymmetric_mat,   options_fn: opts_both_inches },

    // -- Subset x PlanOnly x mm (representative 4) --
    MatrixEntry { name: "standard_8x10_plan_mm",   design_fn: standard_8x10,   options_fn: opts_plan_mm },
    MatrixEntry { name: "matted_16x20_plan_mm",    design_fn: matted_16x20,    options_fn: opts_plan_mm },
    MatrixEntry { name: "wide_50x18_plan_mm",      design_fn: wide_50x18,      options_fn: opts_plan_mm },
    MatrixEntry { name: "asymmetric_mat_plan_mm",  design_fn: asymmetric_mat,   options_fn: opts_plan_mm },

    // -- Subset x PlanOnly x decimal (representative 4) --
    MatrixEntry { name: "standard_8x10_plan_decimal",   design_fn: standard_8x10,   options_fn: opts_plan_decimal },
    MatrixEntry { name: "matted_16x20_plan_decimal",    design_fn: matted_16x20,    options_fn: opts_plan_decimal },
    MatrixEntry { name: "small_4x6_plan_decimal",       design_fn: small_4x6,       options_fn: opts_plan_decimal },
    MatrixEntry { name: "dual_break_plan_decimal",      design_fn: dual_break,       options_fn: opts_plan_decimal },

    // -- Subset x SectionOnly x mm (2) --
    MatrixEntry { name: "standard_8x10_section_mm",  design_fn: standard_8x10,  options_fn: opts_section_mm },
    MatrixEntry { name: "matted_16x20_section_mm",   design_fn: matted_16x20,   options_fn: opts_section_mm },

    // -- Subset x Both x mm (2) --
    MatrixEntry { name: "standard_8x10_both_mm",  design_fn: standard_8x10,  options_fn: opts_both_mm },
    MatrixEntry { name: "matted_16x20_both_mm",   design_fn: matted_16x20,   options_fn: opts_both_mm },

    // -- Sight-size (no lip; opening = artwork), inches --
    MatrixEntry { name: "sight_size_11x14_plan_inches",    design_fn: sight_size_11x14, options_fn: opts_plan_inches },
    MatrixEntry { name: "sight_size_11x14_section_inches", design_fn: sight_size_11x14, options_fn: opts_section_inches },
    MatrixEntry { name: "sight_size_11x14_both_inches",    design_fn: sight_size_11x14, options_fn: opts_both_inches },

    // -- Spline / hanging overlays (opt-in flags), inches --
    MatrixEntry { name: "spline_standard_8x10_section_inches", design_fn: standard_8x10, options_fn: opts_section_spline },
    MatrixEntry { name: "spline_standard_8x10_plan_inches",    design_fn: standard_8x10, options_fn: opts_plan_spline },
    MatrixEntry { name: "hanging_matted_16x20_plan_inches",    design_fn: matted_16x20,  options_fn: opts_plan_hanging },
    MatrixEntry { name: "overlays_matted_16x20_both_inches",   design_fn: matted_16x20,  options_fn: opts_both_overlays },

    // -- Interference warning (backdropped, drawn above the legend) --
    MatrixEntry { name: "interference_8x10_section_inches", design_fn: interference_8x10, options_fn: opts_section_inches },

    // -- Portrait (phone) canvas: overlay card moves below the content --
    MatrixEntry { name: "overlays_matted_16x20_plan_portrait", design_fn: matted_16x20, options_fn: opts_portrait_overlays },

    // -- Wide moulding on a phone canvas: slot label centers on the band --
    MatrixEntry { name: "spline_wide_moulding_section_portrait", design_fn: wide_moulding_16x20, options_fn: opts_portrait_spline_section },

    // -- Wood grain (DiagramOptions::wood) --
    MatrixEntry { name: "wood_red_oak_matted_16x20_plan_inches",     design_fn: matted_16x20,  options_fn: opts_plan_red_oak },
    MatrixEntry { name: "wood_douglas_fir_standard_8x10_plan_inches", design_fn: standard_8x10, options_fn: opts_plan_douglas_fir },
    MatrixEntry { name: "wood_generic_tall_8x60_plan_inches",        design_fn: tall_8x60,     options_fn: opts_plan_generic },
    MatrixEntry { name: "wood_flat_matted_16x20_both_inches",        design_fn: matted_16x20,  options_fn: opts_both_cherry_flat },
    MatrixEntry { name: "wood_flat_portrait_16x20_preview",          design_fn: portrait_16x20, options_fn: opts_preview_walnut_flat },
];

/// Portrait 16x20 with a 2" mat: the live-preview shape.
fn portrait_16x20() -> FrameDesign {
    FrameDesign {
        artwork_width: 16.0,
        artwork_height: 20.0,
        mat_width_top_bottom: 2.0,
        mat_width_sides: 2.0,
        frame_material_width: 1.5,
        ..base_design()
    }
}

/// Wide, shallow moulding (2" x 3/4") — the slot label can't fit inside the
/// slot at phone scale and must not collide with the stack's dog-leg labels.
fn wide_moulding_16x20() -> FrameDesign {
    FrameDesign {
        frame_material_width: 2.0,
        ..matted_16x20()
    }
}

fn opts_portrait_spline_section() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::SectionOnly,
        canvas_width: 390.0,
        canvas_height: 600.0,
        show_spline: true,
        ..Default::default()
    }
}

fn opts_portrait_overlays() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::PlanOnly,
        canvas_width: 390.0,
        canvas_height: 844.0,
        show_spline: true,
        show_hanging: true,
        ..Default::default()
    }
}

/// Shallow rabbet: the material stack overruns the channel -> INTERFERENCE.
fn interference_8x10() -> FrameDesign {
    FrameDesign {
        rabbet_depth: 0.25,
        ..standard_8x10()
    }
}

fn opts_section_spline() -> DiagramOptions {
    DiagramOptions {
        show_spline: true,
        ..opts_section_inches()
    }
}

fn opts_plan_spline() -> DiagramOptions {
    DiagramOptions {
        show_spline: true,
        ..opts_plan_inches()
    }
}

fn opts_plan_hanging() -> DiagramOptions {
    DiagramOptions {
        show_hanging: true,
        ..opts_plan_inches()
    }
}

fn opts_both_overlays() -> DiagramOptions {
    DiagramOptions {
        show_spline: true,
        show_hanging: true,
        ..opts_both_inches()
    }
}

fn opts_section_mm() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::SectionOnly,
        canvas_width: 800.0,
        canvas_height: 600.0,
        unit_mm: true,
        ..Default::default()
    }
}

fn opts_both_mm() -> DiagramOptions {
    DiagramOptions {
        view: ViewOption::Both,
        canvas_width: 800.0,
        canvas_height: 600.0,
        unit_mm: true,
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn weighting_changes_neither_the_material_stack_nor_section_render() {
    let opts = opts_section_inches();
    assert_eq!(
        generate_diagram(&bottom_weighted_16x20(), &opts).svg,
        generate_diagram(&matted_16x20(), &opts).svg
    );
}

#[test]
fn golden_svg_matrix() {
    let mut count = 0;
    let mut failures = Vec::new();

    for entry in MATRIX {
        let design = (entry.design_fn)();
        let options = (entry.options_fn)();
        let result = generate_diagram(&design, &options);

        // Catch panics so we can report all failures, not just the first.
        let name = entry.name;
        let svg = &result.svg;
        let outcome = std::panic::catch_unwind(|| {
            assert_golden(name, svg);
        });

        if let Err(e) = outcome {
            let msg = if let Some(s) = e.downcast_ref::<String>() {
                s.clone()
            } else if let Some(s) = e.downcast_ref::<&str>() {
                s.to_string()
            } else {
                "unknown panic".to_string()
            };
            failures.push((name, msg));
        }
        count += 1;
    }

    println!("Golden SVG matrix: {count} entries checked.");

    if !failures.is_empty() {
        let summary: Vec<String> = failures
            .iter()
            .map(|(name, msg)| format!("  - {name}: {msg}"))
            .collect();
        panic!(
            "{} golden SVG mismatch(es):\n{}",
            failures.len(),
            summary.join("\n"),
        );
    }
}
