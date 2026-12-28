// Dimension callout generation
//
// Generates dimension callouts from a FrameDesign, assigning
// priorities and preferred placement sides.

use crate::frame::FrameDesign;
use crate::conversions::{format_dimension, Unit};
use super::types::{
    DimensionCallout, DimensionType, Point,
};
use super::geometry::PlanViewGeometry;
use super::style::DiagramStyle;

/// Tolerance for comparing mat cut dimensions (1/32").
const MAT_DIMENSION_TOLERANCE: f64 = 0.03125;

/// Generate all dimension callouts for a plan view
/// Shows essential dimensions for frame construction
/// Labels include descriptive prefixes (Outside:, Inside:, etc.)
pub fn generate_plan_callouts(
    design: &FrameDesign,
    geometry: &PlanViewGeometry,
    unit_mm: bool,
    use_tape_segments: bool,
    use_decimal: bool,
    style: &DiagramStyle,
) -> Vec<DimensionCallout> {
    let mut callouts = Vec::new();
    let unit = if unit_mm { Unit::Millimeters } else { Unit::Inches };
    // Helper closure for formatting dimensions
    let fmt = |value: f64| format_dimension(value, unit, use_tape_segments, use_decimal);

    // Stroke width adjustments - stroke is centered on the path
    // Visual edge is at rect_position ± stroke_width/2
    let frame_half_stroke = style.frame_stroke_width / 2.0;
    let mat_half_stroke = style.mat_stroke_width / 2.0;

    // Frame outside WIDTH - on top (primary dimension)
    // Extends from visual outer left edge to visual outer right edge
    let (frame_h, frame_w) = design.get_frame_outside_dimensions();
    callouts.push(DimensionCallout::new(
        frame_w,
        format!("Outside: {}", fmt(frame_w)),
        DimensionType::FrameOutsideWidth,
        Point::new(geometry.frame_outer.left() - frame_half_stroke, geometry.frame_outer.top() - frame_half_stroke),
        Point::new(geometry.frame_outer.right() + frame_half_stroke, geometry.frame_outer.top() - frame_half_stroke),
    ));

    // Frame outside HEIGHT - on right (primary dimension)
    // Extends from visual outer top edge to visual outer bottom edge
    callouts.push(DimensionCallout::new(
        frame_h,
        format!("Outside: {}", fmt(frame_h)),
        DimensionType::FrameOutsideHeight,
        Point::new(geometry.frame_outer.right() + frame_half_stroke, geometry.frame_outer.top() - frame_half_stroke),
        Point::new(geometry.frame_outer.right() + frame_half_stroke, geometry.frame_outer.bottom() + frame_half_stroke),
    ));

    // Visible opening WIDTH - on top (combined with outside width)
    // Extends from visual inner left edge to visual inner right edge
    let (inside_h, inside_w) = design.get_frame_inside_dimensions();
    callouts.push(DimensionCallout::new(
        inside_w,
        format!("Inside: {}", fmt(inside_w)),
        DimensionType::FrameInsideWidthInterior,
        Point::new(geometry.frame_inner.left() + frame_half_stroke, geometry.frame_inner.top() + frame_half_stroke),
        Point::new(geometry.frame_inner.right() - frame_half_stroke, geometry.frame_inner.top() + frame_half_stroke),
    ));

    // Visible opening HEIGHT - on right
    // Extends from visual inner top edge to visual inner bottom edge
    callouts.push(DimensionCallout::new(
        inside_h,
        format!("Inside: {}", fmt(inside_h)),
        DimensionType::FrameInsideHeightInterior,
        Point::new(geometry.frame_inner.right() - frame_half_stroke, geometry.frame_inner.top() + frame_half_stroke),
        Point::new(geometry.frame_inner.right() - frame_half_stroke, geometry.frame_inner.bottom() - frame_half_stroke),
    ));

    // Mat cut dimensions (if mat is present)
    // Shows both width (left/right borders) and height (top/bottom borders) when they differ
    if design.has_mat() {
        if let Some(mat_opening) = &geometry.mat_opening {
            let visible = design.visible_mat_borders();
            let cuts = design.mat_cuts();
            let fitted = geometry.fitted_mat(design);
            let (even_ends, even_sides) = (design.ends_match(), design.sides_match());
            let cut_label = |name: &str, cut: f64, visible: f64| {
                format!("{name} Cut: {} ({} visible)", fmt(cut), fmt(visible))
            };

            // Mat cut WIDTH (horizontal dimension, uses left/right borders)
            let mut width_cut = |name, cut, visible, (start, end): (Point, Point)| {
                callouts.push(DimensionCallout::new(
                    cut, cut_label(name, cut, visible), DimensionType::MatCutWidth, start, end));
            };
            if even_sides {
                // Use the pre-computed extent when available (two-pass: geometry/plan.rs chose the side
                // before thumbnail placement so the decision is consistent with what was reserved).
                // Fall back to choose_mat_cut_extent for callers that didn't go through from_design.
                let extent = geometry.annotation_bounds.mat_cut_extent.unwrap_or_else(|| {
                    PlanViewGeometry::choose_mat_cut_extent(
                        &geometry.frame_inner,
                        &fitted,
                        mat_opening,
                        &geometry.annotation_bounds.occupied_rects(),
                        style,
                    )
                });
                width_cut(if even_ends { "Mat" } else { "Side" }, cuts.left, visible.left, extent);
            } else {
                for (name, cut, visible, right) in [
                    ("Left", cuts.left, visible.left, false),
                    ("Right", cuts.right, visible.right, true),
                ] {
                    width_cut(name, cut, visible, PlanViewGeometry::mat_side_extent(
                        &geometry.frame_inner, &fitted, mat_opening, right, style));
                }
            }

            // Vertical offsets are measured from the trimmed mat edge, never the
            // rabbet seat. Uneven mats always show them, even if one happens to
            // match a side cut.
            let x = geometry.frame_outer.left() - frame_half_stroke;
            let mut height_cut = |name, cut, visible, from, to| {
                callouts.push(DimensionCallout::new(
                    cut, cut_label(name, cut, visible), DimensionType::MatCutHeight,
                    Point::new(x, from), Point::new(x, to)));
            };
            let top_name = match (even_ends, even_sides) {
                (false, _) => Some("Top"),
                (true, false) => Some("Top/Bottom"),
                (true, true) => ((visible.top - visible.left).abs() > MAT_DIMENSION_TOLERANCE).then_some("Mat"),
            };
            if let Some(name) = top_name {
                height_cut(name, cuts.top, visible.top, fitted.top(), mat_opening.top() + mat_half_stroke);
            }
            if !even_ends {
                height_cut("Bottom", cuts.bottom, visible.bottom,
                    mat_opening.bottom() - mat_half_stroke, fitted.bottom());
            }
        }
    }

    // Note: Frame width and Rabbet depth are shown in Section View
    // since they are depth/profile dimensions, not plan dimensions

    callouts
}

/// Generate callouts for section view.
///
/// Only the total material stack height is produced: the section renderer
/// (`section_svg.rs`) draws depth, width, per-material labels, and clearance
/// directly from `SectionViewGeometry`, and consumes just `TotalStackHeight`
/// from here. Positions are placeholders (the renderer computes its own).
pub fn generate_section_callouts(
    design: &FrameDesign,
    unit_mm: bool,
    use_tape_segments: bool,
    use_decimal: bool,
) -> Vec<DimensionCallout> {
    let unit = if unit_mm { Unit::Millimeters } else { Unit::Inches };
    // Helper closure for formatting dimensions
    let fmt = |value: f64| format_dimension(value, unit, use_tape_segments, use_decimal);

    // Total material stack (excludes assembly margin)
    let total_stack = design.get_rabbet_z_depth_required() - design.assembly_margin;
    vec![DimensionCallout::new(
        total_stack,
        fmt(total_stack),  // Just the value, context is clear
        DimensionType::TotalStackHeight,
        Point::new(0.0, 0.0), // Placeholder
        Point::new(0.0, 1.0),
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visualization::types::Side;
    use crate::visualization::style::DiagramStyle;
    use crate::visualization::test_helpers::test_design;

    fn filter_by_side(callouts: &[DimensionCallout], side: Side) -> Vec<&DimensionCallout> {
        callouts.iter().filter(|c| c.preferred_side == side).collect()
    }

    fn group_by_side(callouts: &[DimensionCallout]) -> (
        Vec<&DimensionCallout>, Vec<&DimensionCallout>,
        Vec<&DimensionCallout>, Vec<&DimensionCallout>,
    ) {
        (filter_by_side(callouts, Side::Top), filter_by_side(callouts, Side::Right),
         filter_by_side(callouts, Side::Bottom), filter_by_side(callouts, Side::Left))
    }

    fn sort_by_priority(callouts: &mut [&DimensionCallout]) {
        callouts.sort_by_key(|c| c.priority);
    }

    #[test]
    fn test_generate_plan_callouts() {
        let design = test_design();
        let style = DiagramStyle::default();
        let geometry = PlanViewGeometry::from_design(&design, 800.0, 600.0, &style);
        let callouts = generate_plan_callouts(&design, &geometry, false, false, false, &style);

        // Should have at least frame outside and inside dimensions
        assert!(callouts.len() >= 4);

        // Check that we have width and height callouts
        let has_width = callouts.iter().any(|c| c.dimension_type == DimensionType::FrameOutsideWidth);
        let has_height = callouts.iter().any(|c| c.dimension_type == DimensionType::FrameOutsideHeight);
        assert!(has_width);
        assert!(has_height);
    }

    #[test]
    fn test_generate_section_callouts() {
        let design = test_design();
        let callouts = generate_section_callouts(&design, false, false, false);

        // Only the total stack height is produced (consumed by section_svg.rs)
        assert_eq!(callouts.len(), 1);
        assert_eq!(callouts[0].dimension_type, DimensionType::TotalStackHeight);
        let expected = design.get_rabbet_z_depth_required() - design.assembly_margin;
        assert!((callouts[0].value - expected).abs() < 1e-9);
    }

    #[test]
    fn test_group_by_side() {
        let design = test_design();
        let style = DiagramStyle::default();
        let geometry = PlanViewGeometry::from_design(&design, 800.0, 600.0, &style);
        let callouts = generate_plan_callouts(&design, &geometry, false, false, false, &style);

        let (top, right, _bottom, _left) = group_by_side(&callouts);

        // Frame outside width on top
        assert!(top.iter().any(|c| c.dimension_type == DimensionType::FrameOutsideWidth));

        // Frame outside height on right (combined with inside height)
        assert!(right.iter().any(|c| c.dimension_type == DimensionType::FrameOutsideHeight));

        // Inside/visible width on top (combined with outside width)
        assert!(top.iter().any(|c| c.dimension_type == DimensionType::FrameInsideWidthInterior));

        // Inside/visible height on right (combined with outside height)
        assert!(right.iter().any(|c| c.dimension_type == DimensionType::FrameInsideHeightInterior));
    }

    #[test]
    fn test_sort_by_priority() {
        let design = test_design();
        let style = DiagramStyle::default();
        let geometry = PlanViewGeometry::from_design(&design, 800.0, 600.0, &style);
        let callouts = generate_plan_callouts(&design, &geometry, false, false, false, &style);

        let mut refs: Vec<&DimensionCallout> = callouts.iter().collect();
        sort_by_priority(&mut refs);

        // First element should have lowest priority number (highest priority)
        if refs.len() >= 2 {
            assert!(refs[0].priority <= refs[1].priority);
        }
    }

    #[test]
    fn test_callout_labels_inches() {
        let design = test_design();
        let style = DiagramStyle::default();
        let geometry = PlanViewGeometry::from_design(&design, 800.0, 600.0, &style);
        let callouts = generate_plan_callouts(&design, &geometry, false, false, false, &style);

        // Labels should contain inch marks
        let frame_width_callout = callouts.iter()
            .find(|c| c.dimension_type == DimensionType::FrameOutsideWidth)
            .unwrap();
        assert!(frame_width_callout.label.contains('"'));
    }

    #[test]
    fn test_callout_labels_mm() {
        let design = test_design();
        let style = DiagramStyle::default();
        let geometry = PlanViewGeometry::from_design(&design, 800.0, 600.0, &style);
        let callouts = generate_plan_callouts(&design, &geometry, true, false, false, &style);

        // Labels should contain mm
        let frame_width_callout = callouts.iter()
            .find(|c| c.dimension_type == DimensionType::FrameOutsideWidth)
            .unwrap();
        assert!(frame_width_callout.label.contains("mm"));
    }

    #[test]
    fn test_decimal_display() {
        let design = test_design();
        let style = DiagramStyle::default();
        let geometry = PlanViewGeometry::from_design(&design, 800.0, 600.0, &style);
        // use_decimal = true
        let callouts = generate_plan_callouts(&design, &geometry, false, false, true, &style);

        let frame_width_callout = callouts.iter()
            .find(|c| c.dimension_type == DimensionType::FrameOutsideWidth)
            .unwrap();

        // Decimal display should not contain fractions (no "/" character in the value part)
        // and should contain a decimal point or whole number with inch mark
        assert!(!frame_width_callout.label.contains('/'),
            "Decimal mode should not contain fractions, got: {}", frame_width_callout.label);
    }

    #[test]
    fn each_uneven_side_gets_its_own_measurement() {
        use crate::frame::MatCuts;
        let style = DiagramStyle::default();
        for ((top, bottom, left, right), expected) in [
            ((2.0, 2.0, 2.0, 2.0), &["Mat Cut"][..]),
            ((3.0, 3.0, 2.0, 2.0), &["Mat Cut", "Mat Cut"]),
            ((2.5, 1.5, 2.0, 2.0), &["Side Cut", "Top Cut", "Bottom Cut"]),
            ((2.0, 2.0, 1.5, 2.5), &["Left Cut", "Right Cut", "Top/Bottom Cut"]),
            ((1.0, 2.5, 3.0, 1.5), &["Left Cut", "Right Cut", "Top Cut", "Bottom Cut"]),
        ] {
            let mut d = test_design();
            d.set_mat_borders(MatCuts { top, bottom, left, right }, false);
            let g = PlanViewGeometry::from_design(&d, 800.0, 600.0, &style);
            let calls: Vec<_> = generate_plan_callouts(&d, &g, false, false, false, &style)
                .into_iter()
                .filter(|c| c.label.contains(" Cut: "))
                .collect();
            let names: Vec<_> = calls.iter().map(|c| c.label.split(':').next().unwrap()).collect();
            assert_eq!(names, expected);
            let (cuts, window) = (d.mat_cuts(), g.mat_opening.unwrap());
            for c in &calls {
                let (cut, beside_window) = match c.label.split(' ').next().unwrap() {
                    "Left" => (cuts.left, c.extent_end.x - window.left()),
                    "Right" => (cuts.right, c.extent_start.x - window.right()),
                    "Top" | "Top/Bottom" => (cuts.top, c.extent_end.y - window.top()),
                    "Bottom" => (cuts.bottom, c.extent_start.y - window.bottom()),
                    _ => continue,
                };
                assert_eq!(c.value, cut);
                let span = (c.extent_end.x - c.extent_start.x) + (c.extent_end.y - c.extent_start.y);
                assert!((span - cut * g.scale).abs() <= style.mat_stroke_width, "{}", c.label);
                assert!(beside_window.abs() <= style.mat_stroke_width, "{}", c.label);
            }
        }
    }

    #[test]
    fn left_and_right_cuts_line_up_when_there_is_room() {
        use crate::frame::MatCuts;
        use crate::visualization::layout::layout_plan_callouts;
        let style = DiagramStyle::default();
        let mut d = test_design();
        d.set_mat_borders(MatCuts { top: 2.0, bottom: 2.0, left: 3.0, right: 1.5 }, false);
        let g = PlanViewGeometry::from_design(&d, 800.0, 600.0, &style);
        let calls = generate_plan_callouts(&d, &g, false, false, false, &style);
        let lines: Vec<_> = layout_plan_callouts(&calls, &g, &style).positioned_callouts.into_iter()
            .filter(|c| c.callout.dimension_type == DimensionType::MatCutWidth)
            .map(|c| c.dimension_line_position)
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], lines[1]);
    }

    #[test]
    fn uneven_labels_never_overlap() {
        use crate::frame::MatCuts;
        use crate::visualization::types::Rect;
        use crate::visualization::layout::layout_plan_callouts;
        let style = DiagramStyle::default();
        for (height, width) in [(12.0, 8.0), (8.0, 12.0), (4.0, 6.0), (18.0, 50.0), (60.0, 8.0)] {
            for (top, bottom, left, right) in [(1.0, 2.5, 3.0, 1.5), (2.0, 2.0, 0.5, 2.5), (0.0, 3.0, 2.0, 0.0)] {
                for (mm, tape) in [(false, false), (true, false), (false, true)] {
                    let mut d = test_design();
                    (d.artwork_height, d.artwork_width) = (height, width);
                    d.set_mat_borders(MatCuts { top, bottom, left, right }, false);
                    let mut g = PlanViewGeometry::from_design(&d, 800.0, 600.0, &style);
                    let calls = generate_plan_callouts(&d, &g, mm, tape, false, &style);
                    let mut layout = layout_plan_callouts(&calls, &g, &style);
                    crate::visualization::svg::run_collision_pass_for_snapshot(&mut g, &mut layout, &style);
                    let placed = &layout.positioned_callouts;
                    for (i, a) in placed.iter().enumerate() {
                        let name = &a.callout.label;
                        // The inset is drawn over the arrows, so they must clear it.
                        if let Some(inset) = g.corner_detail.as_ref().map(|c| c.box_rect) {
                            let (from, to) = (a.callout.extent_start, a.callout.extent_end);
                            let line = if a.actual_side.is_horizontal() {
                                Rect::new(from.x, a.dimension_line_position, to.x - from.x, 0.1)
                            } else {
                                Rect::new(a.dimension_line_position, from.y, 0.1, to.y - from.y)
                            };
                            assert!(!line.overlaps(&inset), "{height}x{width}: {name} arrows / corner detail");
                        }
                        for b in &placed[..i] {
                            assert!(!a.label_bounds.overlaps_with_margin(&b.label_bounds, 0.0),
                                "{height}x{width}: {name} / {}", b.callout.label);
                        }
                        for (what, other) in [
                            ("corner detail", g.corner_detail.as_ref().map(|c| c.box_rect)),
                            ("thumbnail", g.thumbnail),
                        ] {
                            if let Some(other) = other {
                                assert!(!a.label_bounds.overlaps_with_margin(&other, 0.0),
                                    "{height}x{width} {top}/{bottom}/{left}/{right}: {name} / {what}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn weighted_mat_measures_both_ends_from_the_trimmed_edges() {
        let style = DiagramStyle::default();
        for tall in [false, true] {
            let mut design = test_design();
            if tall {
                design.artwork_height = 100.0;
            }
            let render = |d: &FrameDesign| PlanViewGeometry::from_design(d, 800.0, 600.0, &style);
            let plain = render(&design);
            design.mat_bottom_weight = 0.5;
            let g = render(&design);
            let shift = 0.5 * g.scale;
            assert_eq!(g.frame_outer, plain.frame_outer);
            assert_eq!(g.frame_inner, plain.frame_inner);
            assert_eq!(g.content_area, plain.content_area);
            assert_eq!(g.artwork, plain.artwork.translated(0.0, -shift));
            let window = g.mat_opening.unwrap();
            assert_eq!(window, plain.mat_opening.unwrap().translated(0.0, -shift));
            assert_eq!(g.use_axis_break_y, tall);
            if tall {
                assert!((plain.break_y_start - g.break_y_start - shift).abs() < 1e-6);
                assert!(g.break_y_start > window.top() && g.break_y_end < window.bottom());
            }

            let calls = generate_plan_callouts(&design, &g, true, false, false, &style);
            let find = |prefix: &str| calls.iter().find(|c| c.label.starts_with(prefix)).unwrap();
            let top = find("Top Cut:");
            let bottom = find("Bottom Cut:");
            assert_eq!(top.value, 1.8125);
            assert_eq!(bottom.value, 2.8125);
            assert_eq!(find("Side Cut:").value, 2.3125);
            assert!(bottom.label.contains("mm"));
            let fitted = g.fitted_mat(&design);
            assert_eq!(top.extent_start.y, fitted.top());
            assert_eq!(bottom.extent_end.y, fitted.bottom());
            for call in [top, bottom] {
                let span = call.extent_end.y - call.extent_start.y - style.mat_stroke_width / 2.0;
                assert!((span - call.value * g.scale).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn test_symmetric_mat_no_mat_cut_height() {
        // With symmetrical mat (top_bottom == sides), only MatCutWidth should appear, not MatCutHeight
        let design = test_design(); // mat_width_top_bottom == mat_width_sides == 2.0
        let style = DiagramStyle::default();
        let geometry = PlanViewGeometry::from_design(&design, 800.0, 600.0, &style);
        let callouts = generate_plan_callouts(&design, &geometry, false, false, false, &style);

        let has_mat_cut_width = callouts.iter().any(|c| c.dimension_type == DimensionType::MatCutWidth);
        let has_mat_cut_height = callouts.iter().any(|c| c.dimension_type == DimensionType::MatCutHeight);

        assert!(has_mat_cut_width, "Symmetric mat should have MatCutWidth");
        assert!(!has_mat_cut_height, "Symmetric mat should NOT have MatCutHeight");
    }
}

#[test]
fn test_asymmetric_mat_callout_coords() {
    use crate::frame::FrameDesign;
    use crate::visualization::geometry::PlanViewGeometry;
    use crate::visualization::style::DiagramStyle;

    let mut design = FrameDesign::new(12.0, 16.0);
    design.mat_width_top_bottom = 3.0;
    design.mat_width_sides = 1.5;
    design.frame_material_width = 1.0;
    let style = DiagramStyle::default();
    let geo = PlanViewGeometry::from_design(&design, 800.0, 600.0, &style);

    let callouts = generate_plan_callouts(&design, &geo, false, false, false, &style);
    let height_callout = callouts.iter().find(|c| c.dimension_type == DimensionType::MatCutHeight);
    let width_callout  = callouts.iter().find(|c| c.dimension_type == DimensionType::MatCutWidth);

    let scale = geo.scale;
    let mat_cut_height = 3.3125; // 3 + 3/8 − 1/16 clearance
    let mat_cut_width = 1.8125;

    let hc = height_callout.expect("MatCutHeight callout must be present for asymmetric mat");
    let wc = width_callout.expect("MatCutWidth callout must be present");

    assert_eq!(wc.value, mat_cut_width);
    assert_eq!(hc.value, mat_cut_height);

    // Height callout: vertical span should equal mat_cut_height * scale (± stroke)
    let h_span = (hc.extent_end.y - hc.extent_start.y).abs();
    let expected_h = mat_cut_height * scale;
    assert!((h_span - expected_h).abs() < 2.0,
        "MatCutHeight span {:.2} should be ≈{:.2} (mat_cut_height * scale)", h_span, expected_h);

    // Width callout: horizontal span should equal mat_cut_width * scale (± stroke)
    let w_span = (wc.extent_end.x - wc.extent_start.x).abs();
    let expected_w = mat_cut_width * scale;
    assert!((w_span - expected_w).abs() < 2.0,
        "MatCutWidth span {:.2} should be ≈{:.2} (mat_cut_width * scale)", w_span, expected_w);
}

