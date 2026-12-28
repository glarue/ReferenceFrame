//! One immutable set of measurements for calculator views, cut sheets and print.
//! Dimension pairs are (height, width) in inches. Clients format them for display.
use crate::frame::{FrameDesign, FramePiece, FrameStyle, MatCuts, MatEdgeGroup};
use crate::validation::{validate_design, ValidationConfig, ValidationResult};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkshopSummary {
    pub artwork: (f64, f64),
    pub outside: (f64, f64),
    pub inside: (f64, f64),
    pub frame_width: f64,
    pub frame_depth: f64,
    pub frame_style: FrameStyle,
    pub has_mat: bool,
    pub seat: (f64, f64),
    pub fitted: (f64, f64),
    pub mat_opening: (f64, f64),
    pub mat_width_top_bottom: f64,
    pub mat_width_sides: f64,
    pub mat_overlap: f64,
    pub mat_centered: bool,
    pub mat_groups: Vec<MatEdgeGroup>,
    pub mat_cuts: Option<MatCuts>,
    pub rabbet_width: f64,
    pub rabbet_depth: f64,
    pub depth_required: f64,
    pub depth_clearance: f64,
    pub horizontal_piece: FramePiece,
    pub vertical_piece: FramePiece,
    pub total_wood: f64,
    pub blade_width: f64,
    pub assembly_margin: f64,
    pub glazing_thickness: f64,
    pub matboard_thickness: f64,
    pub artwork_thickness: f64,
    pub backing_thickness: f64,
    pub validation: ValidationResult,
}

impl FrameDesign {
    pub fn workshop_summary(
        &self,
        blade_width: f64,
        error_margin: f64,
        config: &ValidationConfig,
        use_mm: bool,
    ) -> WorkshopSummary {
        let depth_required = self.get_rabbet_z_depth_required();
        let (horizontal_piece, vertical_piece) = self.miter_pairs();
        WorkshopSummary {
            artwork: (self.artwork_height, self.artwork_width),
            outside: self.get_frame_outside_dimensions(),
            inside: self.get_frame_inside_dimensions(),
            frame_width: self.frame_material_width,
            frame_depth: self.frame_material_depth,
            frame_style: self.frame_style,
            has_mat: self.has_mat(),
            seat: self.get_matboard_dimensions(),
            fitted: self.get_fitted_component_dimensions(),
            mat_opening: self.get_mat_opening_dimensions(),
            mat_width_top_bottom: self.mat_width_top_bottom,
            mat_width_sides: self.mat_width_sides,
            mat_overlap: self.mat_overlap,
            mat_centered: self.mat_is_centered(),
            mat_groups: self.mat_edge_groups(),
            mat_cuts: self.has_mat().then(|| self.mat_cuts()),
            rabbet_width: self.rabbet_width,
            rabbet_depth: self.rabbet_depth,
            depth_required,
            depth_clearance: self.rabbet_depth - depth_required,
            horizontal_piece,
            vertical_piece,
            total_wood: self.get_total_wood_length(blade_width, error_margin),
            blade_width,
            assembly_margin: self.assembly_margin,
            glazing_thickness: self.glazing_thickness,
            matboard_thickness: self.matboard_thickness,
            artwork_thickness: self.artwork_thickness,
            backing_thickness: self.backing_thickness,
            validation: validate_design(self, config, use_mm),
        }
    }

    /// Shared boundary for the two JSON bridges. An empty string signals a
    /// malformed request, distinct from a design with validation issues.
    pub fn workshop_json(&self, blade: f64, extra: f64, limits: Option<&str>, mm: bool) -> String {
        if !blade.is_finite() || !extra.is_finite() || blade < 0.0 || extra < 0.0 {
            return String::new();
        }
        let config = match limits
            .filter(|s| !s.is_empty())
            .map(ValidationConfig::from_json)
        {
            Some(Ok(c)) => c,
            Some(Err(_)) => return String::new(),
            None => ValidationConfig::default(),
        };
        serde_json::to_string(&self.workshop_summary(blade, extra, &config, mm)).unwrap_or_default()
    }
}

/// Calculate a candidate without changing the original. Never allow input
/// normalization to silently change a measured frame or its artwork.
pub fn fit_existing_frame(
    design: &FrameDesign,
    height: f64,
    width: f64,
    outside: bool,
    config: &ValidationConfig,
    mm: bool,
) -> Result<FrameDesign, String> {
    if !design.has_mat() {
        return Err("Choose a rabbet frame and turn on the mat first.".into());
    }
    if !height.is_finite() || !width.is_finite() || height <= 0.0 || width <= 0.0 {
        return Err("Enter positive measurements for both height and width.".into());
    }
    let trim = if outside {
        2.0 * design.frame_material_width
    } else {
        0.0
    };
    let (window_h, window_w) = design.get_mat_opening_dimensions();
    let vertical = (height - trim - window_h) / 2.0;
    let horizontal = (width - trim - window_w) / 2.0;
    if vertical <= 0.0 || horizontal <= 0.0 {
        let axis = if vertical <= 0.0 { "height" } else { "width" };
        return Err(format!("The frame {axis} leaves no visible mat border. Check the frame size and artwork overlap."));
    }
    let mut candidate = design.clone();
    candidate.mat_width_top_bottom = vertical;
    candidate.mat_width_sides = horizontal;
    for (weight, average, pair) in [
        (design.mat_bottom_weight, vertical, "top and bottom"),
        (design.mat_right_weight, horizontal, "left and right"),
    ] {
        if weight.abs() > average {
            return Err(format!(
                "This frame is too small to keep the difference between your {pair} borders."
            ));
        }
    }
    candidate.symmetrical_mat = (vertical - horizontal).abs() < 1e-9
        && design.mat_bottom_weight == 0.0
        && design.mat_right_weight == 0.0;
    let outcome = crate::constraints::apply_input_constraints(&candidate, config, mm);
    if let Some(adjustment) = outcome.adjustments.first() {
        return Err(format!(
            "Check the current design first. {}",
            adjustment.message
        ));
    }
    let candidate = outcome.design;
    let result = validate_design(&candidate, config, mm);
    if let Some(error) = result.errors().first() {
        return Err(error.message.clone());
    }
    Ok(candidate)
}

/// Shared bridge envelope. All successful results are full designs in inches,
/// with their borders grouped for the preview.
pub fn fit_json(
    design: &FrameDesign,
    height: f64,
    width: f64,
    outside: bool,
    limits: Option<&str>,
    mm: bool,
) -> String {
    let config = match limits
        .filter(|s| !s.is_empty())
        .map(ValidationConfig::from_json)
    {
        Some(Ok(c)) => c,
        Some(Err(_)) => return r#"{"error":"Check the validation settings."}"#.to_string(),
        None => ValidationConfig::default(),
    };
    match fit_existing_frame(design, height, width, outside, &config, mm) {
        Ok(d) => serde_json::json!({"groups": d.mat_edge_groups(), "design": d}),
        Err(e) => serde_json::json!({"error": e}),
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weighting_shifts_the_window_without_resizing_the_sheet_or_frame() {
        let before: FrameDesign = serde_json::from_str("{}").unwrap();
        assert_eq!(before.mat_shift(), 0.0);
        let mut after = before.clone();
        after.mat_bottom_weight = 0.375;
        assert_eq!(
            before.get_frame_outside_dimensions(),
            after.get_frame_outside_dimensions()
        );
        assert_eq!(
            before.get_fitted_component_dimensions(),
            after.get_fitted_component_dimensions()
        );
        assert_eq!(
            before.get_mat_opening_dimensions(),
            after.get_mat_opening_dimensions()
        );
        assert_eq!(after.mat_cuts().top, 1.9375);
        assert_eq!(after.mat_cuts().bottom, 2.6875);
        assert_eq!(after.mat_cuts().left, 2.3125);
        assert_eq!(after.mat_cuts().right, 2.3125);
        assert_eq!(
            FrameDesign::interpolate(&before, &after, 0.5).mat_shift(),
            0.1875
        );
        let config = ValidationConfig::default();
        let mut history = crate::history::DesignHistory::default();
        assert!(history.add_entry(before, 1, String::new(), false));
        assert!(history.add_entry(after.clone(), 2, String::new(), false));
        let restored =
            crate::history::DesignHistory::from_json(&history.to_json().unwrap()).unwrap();
        assert_eq!(restored.entries[0].design.mat_shift(), 0.375);
        for (input, limit) in [(3.0, 2.0), (-3.0, -2.0)] {
            after.mat_bottom_weight = input;
            assert!(validate_design(&after, &config, false).has_errors());
            let result = crate::constraints::apply_input_constraints(&after, &config, false);
            assert_eq!(result.design.mat_bottom_weight, limit);
            assert_eq!(result.adjustments[0].field, "mat_bottom_weight");
        }
    }

    #[test]
    fn fits_outside_and_opening_without_quantizing() {
        let d = FrameDesign::default();
        let config = ValidationConfig::default();
        let outside = fit_existing_frame(&d, 16.0, 20.0, true, &config, false).unwrap();
        assert_eq!(outside.mat_width_top_bottom, 3.375);
        assert_eq!(outside.mat_width_sides, 3.375);
        assert!(outside.symmetrical_mat);
        assert_eq!(outside.get_frame_outside_dimensions(), (16.0, 20.0));
        assert_eq!(
            fit_existing_frame(&d, 14.5, 18.5, false, &config, false).unwrap(),
            outside
        );
        let (height, width) = (310.0 / 25.4, 410.0 / 25.4);
        let measured = fit_existing_frame(&d, height, width, false, &config, true).unwrap();
        assert!(!measured.symmetrical_mat);
        assert_eq!(measured.get_frame_inside_dimensions(), (height, width));
        assert_eq!(
            measured.get_mat_opening_dimensions(),
            d.get_mat_opening_dimensions()
        );
        assert_eq!(d, FrameDesign::default());
    }

    #[test]
    fn fit_keeps_differences_or_explains_why_it_cannot() {
        let config = ValidationConfig::default();
        let mut d = FrameDesign::default(); // window 7.75 x 11.75
        let borders = |top, bottom, left, right| MatCuts { top, bottom, left, right };
        d.set_mat_borders(borders(2.0, 3.0, 1.5, 2.5), false);
        let preview: serde_json::Value =
            serde_json::from_str(&fit_json(&d, 13.75, 16.75, false, None, false)).unwrap();
        assert_eq!(preview["groups"][0]["edges"][0], "top");
        assert_eq!(preview["groups"].as_array().unwrap().len(), 4);
        let fit = |h, w| fit_existing_frame(&d, h, w, false, &config, false);
        let fitted = fit(13.75, 16.75).unwrap();
        assert_eq!(fitted.visible_mat_borders(), borders(2.5, 3.5, 2.0, 3.0));
        assert!(!fitted.symmetrical_mat);
        for (h, w, pair) in [(8.25, 16.75, "top and bottom"), (13.75, 12.25, "left and right")] {
            assert_eq!(
                fit(h, w).unwrap_err(),
                format!("This frame is too small to keep the difference between your {pair} borders.")
            );
        }
    }

    #[test]
    fn summary_groups_borders_and_reports_centering() {
        let config = ValidationConfig::default();
        let mut d = FrameDesign::default();
        let json = |d: &FrameDesign| serde_json::to_value(d.workshop_summary(0.125, 0.0625, &config, false)).unwrap();
        let even = json(&d);
        assert_eq!(even["matCentered"], true);
        assert_eq!(even["matGroups"][0]["label"], "All four edges");
        d.mat_right_weight = 1e-12; // conversion noise
        assert_eq!(json(&d)["matCentered"], true);
        d.mat_right_weight = -0.5;
        let uneven = json(&d);
        assert_eq!(uneven["matCentered"], false);
        assert_eq!(uneven["matGroups"][1]["edges"], serde_json::json!(["left"]));
        assert_eq!(uneven["matCuts"]["right"], 1.8125);
    }

    #[test]
    fn rejects_unusable_targets_before_application() {
        let mut d = FrameDesign::default();
        let config = ValidationConfig::default();
        for (h, w) in [
            (f64::NAN, 12.0),
            (12.0, f64::INFINITY),
            (0.0, 10.0),
            (9.25, 20.0),
            (16.0, 13.25),
            (300.0, 400.0),
        ] {
            assert!(fit_existing_frame(&d, h, w, true, &config, false).is_err());
        }
        d.frame_style = FrameStyle::SightSize;
        assert!(fit_existing_frame(&d, 16.0, 20.0, true, &config, false).is_err());
    }

    #[test]
    fn summary_uses_fitted_edges_and_respects_custom_validation() {
        let d = FrameDesign::default();
        let summary = d.workshop_summary(0.125, 0.0625, &ValidationConfig::default(), false);
        let cuts = summary.mat_cuts.unwrap();
        assert_eq!(
            cuts.top + cuts.bottom + summary.mat_opening.0,
            summary.fitted.0
        );
        assert_eq!(
            cuts.left + cuts.right + summary.mat_opening.1,
            summary.fitted.1
        );
        assert_eq!(summary.horizontal_piece.outside_length, summary.outside.1);
        assert_eq!(summary.vertical_piece.inside_length, summary.inside.0);
        assert_eq!(
            summary.total_wood,
            2.0 * (summary.outside.0 + summary.outside.1) + 0.75
        );
        assert!(summary.validation.is_valid());
        let strict = ValidationConfig {
            max_artwork_dimension: 6.0,
            ..Default::default()
        };
        assert!(d
            .workshop_summary(0.125, 0.0625, &strict, true)
            .validation
            .has_errors());
        assert!(d.workshop_json(0.0, 0.0, Some("broken"), false).is_empty());
    }
}
