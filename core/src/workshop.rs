//! One immutable set of measurements for calculator views, cut sheets and print.
//! Dimension pairs are (height, width) in inches. Clients format them for display.
use crate::frame::{FrameDesign, FramePiece, FrameStyle, MatCuts};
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_uses_fitted_edges_and_respects_custom_validation() {
        let d = FrameDesign::default();
        let summary = d.workshop_summary(0.125, 0.0625, &ValidationConfig::default(), false);
        let cuts = summary.mat_cuts.unwrap();
        assert_eq!(
            cuts.top + cuts.bottom + summary.mat_opening.0,
            summary.fitted.0
        );
        assert_eq!(2.0 * cuts.sides + summary.mat_opening.1, summary.fitted.1);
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
