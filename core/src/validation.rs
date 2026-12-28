//! Input validation for frame designs
//!
//! Provides configurable validation with:
//! - Hard errors (block visualization/export)
//! - Soft warnings (informational)
//! - User-configurable limits stored in localStorage

use serde::{Deserialize, Serialize};

use crate::conversions;
use crate::frame::{FrameDesign, FrameStyle};
use crate::presets;

/// Validation configuration with user-adjustable limits
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ValidationConfig {
    // Structural minimums (must leave this much material after rabbet cut)
    /// Minimum remaining lip width after rabbet width cut (inches)
    pub min_lip_width: f64,
    /// Minimum remaining face depth after rabbet depth cut (inches)
    pub min_face_depth: f64,

    // Frame material bounds
    /// Minimum frame moulding width (inches)
    pub min_frame_width: f64,
    /// Maximum frame moulding width (inches)
    pub max_frame_width: f64,
    /// Minimum frame moulding depth (inches)
    pub min_frame_depth: f64,
    /// Maximum frame moulding depth (inches)
    pub max_frame_depth: f64,

    // Opening bounds
    /// Minimum opening dimension (inches)
    pub min_opening: f64,
    /// Maximum opening dimension (inches)
    pub max_opening: f64,

    // Artwork dimension bounds
    /// Maximum artwork dimension (inches) — caps the largest single dimension
    pub max_artwork_dimension: f64,

    // Rabbet bounds
    /// Minimum rabbet dimension (inches)
    pub min_rabbet: f64,
    /// Maximum rabbet dimension (inches)
    pub max_rabbet: f64,

    // Material thickness bounds
    pub min_glazing: f64,
    pub max_glazing: f64,
    pub min_matboard: f64,
    pub max_matboard: f64,
    pub min_artwork: f64,
    pub max_artwork: f64,
    pub min_backing: f64,
    pub max_backing: f64,
    pub min_margin: f64,
    pub max_margin: f64,

    // Soft warning thresholds
    /// Warn if artwork extends less than this past opening per side (inches)
    pub warn_artwork_opening_overlap: f64,
    /// Warn if aspect ratio exceeds this value
    pub warn_extreme_aspect_ratio: f64,

    // Mat constraints
    /// Minimum visible artwork through mat opening per side (inches)
    pub min_visible_opening: f64,
    /// Warn if mat opening dimension is smaller than this (inches)
    pub warn_min_mat_opening: f64,
    /// Minimum mat overlap (inches)
    pub min_mat_overlap: f64,
    /// Maximum mat overlap (inches)
    pub max_mat_overlap: f64,
}

impl ValidationConfig {
    /// Create default validation config with sensible limits
    pub fn new() -> Self {
        Self::default()
    }

    /// Serialize to JSON string for localStorage
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(self)
            .map_err(|e| format!("Serialization error: {}", e))
    }

    /// Deserialize from JSON string
    pub fn from_json(json: &str) -> Result<ValidationConfig, String> {
        serde_json::from_str(json)
            .map_err(|e| format!("Parse error: {}", e))
    }
}

impl Default for ValidationConfig {
    fn default() -> Self {
        // Load limits from presets.json (single source of truth)
        let l = presets::get_validation_limits();
        Self {
            // Structural minimums
            min_lip_width: l.min_lip_width,
            min_face_depth: l.min_face_depth,

            // Frame material bounds
            min_frame_width: l.min_frame_width,
            max_frame_width: l.max_frame_width,
            min_frame_depth: l.min_frame_depth,
            max_frame_depth: l.max_frame_depth,

            // Opening bounds
            min_opening: l.min_opening,
            max_opening: l.max_opening,

            // Artwork dimension bounds
            max_artwork_dimension: l.max_artwork_dimension,

            // Rabbet bounds
            min_rabbet: l.min_rabbet,
            max_rabbet: l.max_rabbet,

            // Material thickness bounds
            min_glazing: l.min_glazing,
            max_glazing: l.max_glazing,
            min_matboard: l.min_matboard,
            max_matboard: l.max_matboard,
            min_artwork: l.min_artwork,
            max_artwork: l.max_artwork,
            min_backing: l.min_backing,
            max_backing: l.max_backing,
            min_margin: l.min_margin,
            max_margin: l.max_margin,

            // Warning thresholds
            warn_artwork_opening_overlap: l.warn_artwork_opening_overlap,
            warn_extreme_aspect_ratio: l.warn_extreme_aspect_ratio,

            // Mat constraints
            min_visible_opening: l.min_visible_opening,
            warn_min_mat_opening: l.warn_min_mat_opening,
            min_mat_overlap: l.min_mat_overlap,
            max_mat_overlap: l.max_mat_overlap,
        }
    }
}

/// Typical value ranges for UI hints (inches), from presets.json `typical_ranges`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypicalRanges {
    pub frame_width_min: f64,
    pub frame_width_max: f64,
    pub frame_depth_min: f64,
    pub frame_depth_max: f64,
    pub rabbet_width_min: f64,
    pub rabbet_width_max: f64,
    pub rabbet_depth_min: f64,
    pub rabbet_depth_max: f64,
    pub glazing_min: f64,
    pub glazing_max: f64,
    pub matboard_min: f64,
    pub matboard_max: f64,
    pub artwork_min: f64,
    pub artwork_max: f64,
    pub backing_min: f64,
    pub backing_max: f64,
    pub margin_min: f64,
    pub margin_max: f64,
}

impl TypicalRanges {
    pub fn new() -> Self {
        Self::default()
    }

    /// Get typical range as formatted string for a field
    pub fn get_range_hint(&self, field: &str, use_mm: bool) -> String {
        let (min, max) = match field {
            "frame_width" | "frame_material_width" => (self.frame_width_min, self.frame_width_max),
            "frame_depth" | "frame_material_depth" => (self.frame_depth_min, self.frame_depth_max),
            "rabbet_width" => (self.rabbet_width_min, self.rabbet_width_max),
            "rabbet_depth" => (self.rabbet_depth_min, self.rabbet_depth_max),
            "glazing" | "glazing_thickness" => (self.glazing_min, self.glazing_max),
            "matboard" | "matboard_thickness" => (self.matboard_min, self.matboard_max),
            "artwork" | "artwork_thickness" => (self.artwork_min, self.artwork_max),
            "backing" | "backing_thickness" => (self.backing_min, self.backing_max),
            "margin" | "assembly_margin" => (self.margin_min, self.margin_max),
            _ => return String::new(),
        };

        if use_mm {
            let mm = conversions::Unit::Millimeters;
            format!("Typical: {} - {}", conversions::format_value(min, mm), conversions::format_value(max, mm))
        } else {
            format!("Typical: {} - {}", conversions::format_inches_as_fraction(min), conversions::format_inches_as_fraction(max))
        }
    }
}

impl Default for TypicalRanges {
    fn default() -> Self {
        // Load from presets.json (single source of truth)
        presets::get_typical_ranges().clone()
    }
}

/// Severity level for validation issues
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValidationSeverity {
    Error,   // Hard error - blocks visualization
    Warning, // Soft warning - informational only
}

/// A single validation issue
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub severity: ValidationSeverity,
    pub field: String,
    pub message: String,
    pub details: Option<String>,
}

impl ValidationIssue {
    /// Create a new validation issue
    pub fn new(severity: ValidationSeverity, field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity,
            field: field.into(),
            message: message.into(),
            details: None,
        }
    }

    /// Add detail text to this issue
    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    /// Convenience: create an error issue
    pub fn error(field: &str, message: &str) -> Self {
        Self::new(ValidationSeverity::Error, field, message)
    }

    /// Convenience: create a warning issue
    pub fn warning(field: &str, message: &str) -> Self {
        Self::new(ValidationSeverity::Warning, field, message)
    }
}

/// Result of validating a design
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    pub issues: Vec<ValidationIssue>,
}

impl ValidationResult {
    pub fn new() -> Self {
        Self { issues: Vec::new() }
    }

    pub fn has_errors(&self) -> bool {
        self.issues.iter().any(|i| i.severity == ValidationSeverity::Error)
    }

    pub fn has_warnings(&self) -> bool {
        self.issues.iter().any(|i| i.severity == ValidationSeverity::Warning)
    }

    pub fn is_valid(&self) -> bool {
        !self.has_errors()
    }

    pub fn errors(&self) -> Vec<&ValidationIssue> {
        self.issues.iter().filter(|i| i.severity == ValidationSeverity::Error).collect()
    }

    pub fn warnings(&self) -> Vec<&ValidationIssue> {
        self.issues.iter().filter(|i| i.severity == ValidationSeverity::Warning).collect()
    }

    fn add(&mut self, issue: ValidationIssue) {
        self.issues.push(issue);
    }
}

/// WASM-friendly wrapper for ValidationResult
pub struct WasmValidationResult {
    inner: ValidationResult,
}

impl WasmValidationResult {
    /// Create from a ValidationResult (for platform bindings)
    pub fn new(result: ValidationResult) -> Self {
        WasmValidationResult { inner: result }
    }

    /// Check if there are any hard errors
    pub fn has_errors(&self) -> bool {
        self.inner.has_errors()
    }

    /// Check if there are any warnings
    pub fn has_warnings(&self) -> bool {
        self.inner.has_warnings()
    }

    /// Get all issues as JSON string
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.inner)
            .map_err(|e| format!("Serialization error: {}", e))
    }
}

/// Whether an opening larger than the artwork deserves a "will show gap"
/// warning. Float frames reveal a deliberate gap around the art (opening =
/// art + 2·float_reveal once Float Phase 2 lands), so the gap is the design,
/// not a mistake.
fn warns_on_artwork_gap(style: FrameStyle) -> bool {
    style != FrameStyle::Float
}

/// Validate a frame design against the given configuration
pub fn validate_design(design: &FrameDesign, config: &ValidationConfig, use_mm: bool) -> ValidationResult {
    let mut result = ValidationResult::new();

    // Non-finite values (NaN/inf) slip through every range comparison below,
    // so reject them up front and skip the remaining checks.
    let numeric_fields = [
        ("artwork_width", "Artwork width", design.artwork_width),
        ("artwork_height", "Artwork height", design.artwork_height),
        ("mat_bottom_weight", "Top/bottom offset", design.mat_bottom_weight),
        ("mat_right_weight", "Left/right offset", design.mat_right_weight),
        ("mat_width_top_bottom", "Mat width (top/bottom)", design.mat_width_top_bottom),
        ("mat_width_sides", "Mat width (sides)", design.mat_width_sides),
        ("mat_overlap", "Mat overlap", design.mat_overlap),
        ("rabbet_width", "Rabbet width", design.rabbet_width),
        ("rabbet_depth", "Rabbet depth", design.rabbet_depth),
        ("frame_material_width", "Frame width", design.frame_material_width),
        ("frame_material_depth", "Frame depth", design.frame_material_depth),
        ("matboard_thickness", "Matboard thickness", design.matboard_thickness),
        ("artwork_thickness", "Artwork thickness", design.artwork_thickness),
        ("backing_thickness", "Backing thickness", design.backing_thickness),
        ("glazing_thickness", "Glazing thickness", design.glazing_thickness),
        ("assembly_margin", "Assembly margin", design.assembly_margin),
        ("float_reveal", "Float reveal", design.float_reveal),
    ];
    for (field, label, value) in numeric_fields {
        if !value.is_finite() {
            result.add(ValidationIssue::error(field, &format!("{} must be a finite number", label)));
        }
    }
    if result.has_errors() {
        return result;
    }

    let unit = if use_mm { conversions::Unit::Millimeters } else { conversions::Unit::Inches };
    // Decimal style (replaces the old {:.3}"/{:.1}" value formats). Trims trailing
    // zeros for a clean read: 12.000" -> 12", 0.750" -> 0.75", 0.093" kept; mm uses
    // the shared "12.7 mm" formatter (same as fmt_frac).
    let fmt_dec = |v: f64| -> String {
        if use_mm {
            conversions::format_value(v, unit)
        } else {
            let s = format!("{:.3}", v);
            format!("{}\"", s.trim_end_matches('0').trim_end_matches('.'))
        }
    };
    // Fraction style (was format_inches_as_fraction): app-style fraction inches, or mm.
    let fmt_frac = |v: f64| -> String { conversions::format_value(v, unit) };

    // === HARD ERRORS ===

    // Frame material width bounds
    if design.frame_material_width < config.min_frame_width {
        result.add(ValidationIssue::error(
            "frame_material_width",
            &format!("Frame width must be at least {}", fmt_dec(config.min_frame_width)),
        ).with_details(
            format!("Current: {}, Minimum: {}", fmt_dec(design.frame_material_width), fmt_dec(config.min_frame_width)),
        ));
    }
    if design.frame_material_width > config.max_frame_width {
        result.add(ValidationIssue::error(
            "frame_material_width",
            &format!("Frame width must be at most {}", fmt_dec(config.max_frame_width)),
        ).with_details(
            format!("Current: {}, Maximum: {}", fmt_dec(design.frame_material_width), fmt_dec(config.max_frame_width)),
        ));
    }

    // Frame material depth bounds
    if design.frame_material_depth < config.min_frame_depth {
        result.add(ValidationIssue::error(
            "frame_material_depth",
            &format!("Frame depth must be at least {}", fmt_dec(config.min_frame_depth)),
        ).with_details(
            format!("Current: {}, Minimum: {}", fmt_dec(design.frame_material_depth), fmt_dec(config.min_frame_depth)),
        ));
    }
    if design.frame_material_depth > config.max_frame_depth {
        result.add(ValidationIssue::error(
            "frame_material_depth",
            &format!("Frame depth must be at most {}", fmt_dec(config.max_frame_depth)),
        ).with_details(
            format!("Current: {}, Maximum: {}", fmt_dec(design.frame_material_depth), fmt_dec(config.max_frame_depth)),
        ));
    }

    // Rabbet width - structural constraint: the rabbet cut must leave a lip.
    // Rabbet frames' lip holds the art (or mat); sight-size frames' lip holds
    // the oversized glazing and backing (cut to art + 2·rabbet_width), so both
    // are checked. Float is exempt until Float Phase 2 defines its channel.
    let max_rabbet_width = design.frame_material_width - config.min_lip_width;
    if design.frame_style != FrameStyle::Float {
        if design.rabbet_width > max_rabbet_width {
            result.add(ValidationIssue::error(
                "rabbet_width",
                &format!("Rabbet width too large - must leave at least {} lip", fmt_dec(config.min_lip_width)),
            ).with_details(
                format!("Current rabbet: {}, Frame width: {}, Max rabbet: {}",
                    fmt_dec(design.rabbet_width), fmt_dec(design.frame_material_width), fmt_dec(max_rabbet_width)),
            ));
        }
        if design.rabbet_width < config.min_rabbet {
            result.add(ValidationIssue::error(
                "rabbet_width",
                &format!("Rabbet width must be at least {}", fmt_dec(config.min_rabbet)),
            ).with_details(
                format!("Current: {}", fmt_dec(design.rabbet_width)),
            ));
        }
        if design.rabbet_width > config.max_rabbet {
            result.add(ValidationIssue::error(
                "rabbet_width",
                &format!("Rabbet width must be at most {}", fmt_dec(config.max_rabbet)),
            ).with_details(
                format!("Current: {}", fmt_dec(design.rabbet_width)),
            ));
        }
    }

    // Rabbet depth - structural constraint
    let max_rabbet_depth = design.frame_material_depth - config.min_face_depth;
    if design.rabbet_depth > max_rabbet_depth {
        result.add(ValidationIssue::error(
            "rabbet_depth",
            &format!("Rabbet depth too large - must leave at least {} face", fmt_dec(config.min_face_depth)),
        ).with_details(
            format!("Current rabbet: {}, Frame depth: {}, Max rabbet: {}",
                fmt_dec(design.rabbet_depth), fmt_dec(design.frame_material_depth), fmt_dec(max_rabbet_depth)),
        ));
    }
    if design.rabbet_depth < config.min_rabbet {
        result.add(ValidationIssue::error(
            "rabbet_depth",
            &format!("Rabbet depth must be at least {}", fmt_dec(config.min_rabbet)),
        ).with_details(
            format!("Current: {}", fmt_dec(design.rabbet_depth)),
        ));
    }
    if design.rabbet_depth > config.max_rabbet {
        result.add(ValidationIssue::error(
            "rabbet_depth",
            &format!("Rabbet depth must be at most {}", fmt_dec(config.max_rabbet)),
        ).with_details(
            format!("Current: {}", fmt_dec(design.rabbet_depth)),
        ));
    }

    // Artwork dimension bounds
    if design.artwork_height > config.max_artwork_dimension {
        result.add(ValidationIssue::error(
            "artwork_height",
            &format!("Artwork height ({}) exceeds maximum ({})",
                fmt_frac(design.artwork_height),
                fmt_frac(config.max_artwork_dimension)),
        ));
    }
    if design.artwork_width > config.max_artwork_dimension {
        result.add(ValidationIssue::error(
            "artwork_width",
            &format!("Artwork width ({}) exceeds maximum ({})",
                fmt_frac(design.artwork_width),
                fmt_frac(config.max_artwork_dimension)),
        ));
    }

    // Helper: check value against min/max and add error if out of range
    let mut check_range = |field: &str, label: &str, value: f64, min: f64, max: f64| {
        if value < min {
            result.add(ValidationIssue::error(
                field,
                &format!("{} ({}) must be at least {}",
                    label, fmt_frac(value),
                    fmt_frac(min)),
            ));
        }
        if value > max {
            result.add(ValidationIssue::error(
                field,
                &format!("{} ({}) must be at most {}",
                    label, fmt_frac(value),
                    fmt_frac(max)),
            ));
        }
    };

    // Opening/inside dimensions
    let (opening_height, opening_width) = design.get_frame_inside_dimensions();
    check_range("artwork_width", "Frame opening width", opening_width, config.min_opening, config.max_opening);
    check_range("artwork_height", "Frame opening height", opening_height, config.min_opening, config.max_opening);

    // Material thickness bounds
    check_range("glazing_thickness", "Glazing thickness", design.glazing_thickness, config.min_glazing, config.max_glazing);
    check_range("matboard_thickness", "Matboard thickness", design.matboard_thickness, config.min_matboard, config.max_matboard);
    check_range("artwork_thickness", "Artwork thickness", design.artwork_thickness, config.min_artwork, config.max_artwork);
    check_range("backing_thickness", "Backing thickness", design.backing_thickness, config.min_backing, config.max_backing);
    check_range("assembly_margin", "Assembly margin", design.assembly_margin, config.min_margin, config.max_margin);

    // A panel must extend beyond the visible opening, even when the
    // artwork itself is intentionally sight-sized. The XY clearance
    // is capped at the rabbet width, where the overlap reaches zero.
    if design.frame_style != FrameStyle::Float {
        let (fit_h, fit_w) = design.get_fitted_component_dimensions();
        if design.xy_assembly_margin() >= design.rabbet_width
            || fit_h <= opening_height || fit_w <= opening_width
        {
            result.add(ValidationIssue::error(
                "assembly_margin",
                "Glazing and backing need to extend past the frame opening",
            ).with_details(format!(
                "Reduce assembly margin below the rabbet width ({}) or widen the rabbet.",
                fmt_dec(design.rabbet_width),
            )));
        }
    }

    // Mat overlap bounds (when mat is present)
    if design.has_mat() {
        for (field, limited, weight) in [
            ("mat_bottom_weight", design.mat_shift(), design.mat_bottom_weight),
            ("mat_right_weight", design.mat_side_shift(), design.mat_right_weight),
        ] {
            if limited != weight {
                result.add(ValidationIssue::error(field, "Mat borders cannot be negative."));
            }
        }
        if design.mat_overlap < config.min_mat_overlap {
            result.add(ValidationIssue::error(
                "mat_overlap",
                &format!("Mat overlap must be at least {}", fmt_dec(config.min_mat_overlap)),
            ).with_details(
                format!("Current: {}", fmt_dec(design.mat_overlap)),
            ));
        }
        if design.mat_overlap > config.max_mat_overlap {
            result.add(ValidationIssue::error(
                "mat_overlap",
                &format!("Mat overlap must be at most {}", fmt_dec(config.max_mat_overlap)),
            ).with_details(
                format!("Current: {}", fmt_dec(design.mat_overlap)),
            ));
        }

        // Additional check: the overlap must leave `min_visible_opening` of art
        // visible on each side of centre, i.e. overlap ≤ dim/2 − min_visible_opening
        // (floored at 0). Same rule as the input-constraint policy's clamp.
        let min_opening = 2.0 * config.min_visible_opening;
        let overlap_detail = |max: f64| -> String {
            if max > 0.0 {
                format!("Maximum overlap: {} (keeps at least a {} opening)",
                    fmt_dec(max), fmt_dec(min_opening))
            } else {
                format!("Maximum overlap: {} (artwork is smaller than the {} minimum opening)",
                    fmt_dec(max), fmt_dec(min_opening))
            }
        };
        let max_safe_overlap_h = (design.artwork_height / 2.0 - config.min_visible_opening).max(0.0);
        let max_safe_overlap_w = (design.artwork_width / 2.0 - config.min_visible_opening).max(0.0);
        if design.mat_overlap > max_safe_overlap_h {
            result.add(ValidationIssue::error(
                "mat_overlap",
                &format!("Mat overlap ({}) too large for artwork height ({})",
                    fmt_dec(design.mat_overlap), fmt_dec(design.artwork_height)),
            ).with_details(overlap_detail(max_safe_overlap_h)));
        }
        if design.mat_overlap > max_safe_overlap_w {
            result.add(ValidationIssue::error(
                "mat_overlap",
                &format!("Mat overlap ({}) too large for artwork width ({})",
                    fmt_dec(design.mat_overlap), fmt_dec(design.artwork_width)),
            ).with_details(overlap_detail(max_safe_overlap_w)));
        }
    }

    // === SOFT WARNINGS ===

    // Material stack overflow (already shown in viz, but also warn here). Uses
    // the same stack as the section view: matboard only counts when there's a mat.
    let total_stack = design.get_rabbet_z_depth_required();

    if total_stack > design.rabbet_depth {
        let overflow = total_stack - design.rabbet_depth;
        result.add(ValidationIssue::warning(
            "rabbet_depth",
            "Material stack exceeds rabbet depth",
        ).with_details(
            format!("Stack: {}, Rabbet: {}, Overflow: {}",
                fmt_dec(total_stack), fmt_dec(design.rabbet_depth), fmt_dec(overflow)),
        ));
    }

    // Mat opening size warning
    if design.has_mat() {
        let (mat_h, mat_w) = design.get_mat_opening_dimensions();
        if mat_h < config.warn_min_mat_opening || mat_w < config.warn_min_mat_opening {
            result.add(ValidationIssue::warning(
                "mat_overlap",
                &format!("Mat opening ({} × {}) is very small", fmt_dec(mat_h), fmt_dec(mat_w)),
            ).with_details("Check mat overlap setting"));
        }
    }

    // Artwork vs visible opening warnings
    // When mat is present: artwork is compared to mat opening (visible window)
    // When no mat: artwork is compared to frame inside dimensions
    // The mat opening is artwork_size - 2*mat_overlap, so by definition artwork > mat_opening
    // Thus we only need to check artwork vs frame opening when NO mat is present
    if !design.has_mat() {
        // No mat - artwork must cover the frame opening (except Float, whose
        // opening exceeds the art on purpose; see `warns_on_artwork_gap`)
        let warn_gap = warns_on_artwork_gap(design.frame_style);
        if design.artwork_width < opening_width {
            if warn_gap {
                let gap = opening_width - design.artwork_width;
                result.add(ValidationIssue::warning(
                    "artwork_width",
                    "Artwork narrower than frame opening - will show gap",
                ).with_details(
                    format!("Artwork: {}, Opening: {}, Gap: {}",
                        fmt_dec(design.artwork_width), fmt_dec(opening_width), fmt_dec(gap)),
                ));
            }
        } else {
            let overlap_per_side = (design.artwork_width - opening_width) / 2.0;
            if overlap_per_side < config.warn_artwork_opening_overlap && overlap_per_side > 0.0 {
                result.add(ValidationIssue::warning(
                    "artwork_width",
                    &format!("Artwork extends only {} past opening per side", fmt_dec(overlap_per_side)),
                ).with_details("May not secure properly under glazing"));
            }
        }

        if design.artwork_height < opening_height {
            if warn_gap {
                let gap = opening_height - design.artwork_height;
                result.add(ValidationIssue::warning(
                    "artwork_height",
                    "Artwork shorter than frame opening - will show gap",
                ).with_details(
                    format!("Artwork: {}, Opening: {}, Gap: {}",
                        fmt_dec(design.artwork_height), fmt_dec(opening_height), fmt_dec(gap)),
                ));
            }
        } else {
            let overlap_per_side = (design.artwork_height - opening_height) / 2.0;
            if overlap_per_side < config.warn_artwork_opening_overlap && overlap_per_side > 0.0 {
                result.add(ValidationIssue::warning(
                    "artwork_height",
                    &format!("Artwork extends only {} past opening per side", fmt_dec(overlap_per_side)),
                ).with_details("May not secure properly under glazing"));
            }
        }
    }
    // When mat IS present, the mat overlap setting directly controls how much 
    // artwork extends past the visible opening - this is validated separately
    // via the mat_overlap bounds check above

    // Extreme aspect ratio warning
    let (outer_h, outer_w) = design.get_frame_outside_dimensions();
    let aspect_ratio = if outer_w > outer_h {
        outer_w / outer_h
    } else {
        outer_h / outer_w
    };
    
    if aspect_ratio > config.warn_extreme_aspect_ratio {
        result.add(ValidationIssue::warning(
            "artwork",
            &format!("Extreme aspect ratio ({:.1}:1)", aspect_ratio),
        ).with_details("Verify dimensions are correct"));
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_design() -> FrameDesign {
        let mut design = FrameDesign::default();
        design.frame_material_width = 1.5;
        design.frame_material_depth = 0.75;
        design.artwork_width = 8.5;
        design.artwork_height = 10.5;
        design.rabbet_width = 0.375;
        design.rabbet_depth = 0.375;
        design.glazing_thickness = 0.09375; // 3/32"
        design.matboard_thickness = 0.0;
        design.artwork_thickness = 0.01;
        design.backing_thickness = 0.125;
        design.assembly_margin = 0.03125;
        design
    }

    #[test]
    fn fitted_panel_needs_positive_overlap_even_at_sight_size() {
        for style in [FrameStyle::Rabbet, FrameStyle::SightSize, FrameStyle::Float] {
            for margin in [0.124, 0.125, 0.1875] {
                let mut d = test_design();
                d.frame_style = style;
                d.rabbet_width = 0.125;
                d.assembly_margin = margin;
                let r = validate_design(&d, &ValidationConfig::default(), true);
                let issue = r.errors().into_iter().find(|i| i.field == "assembly_margin");
                assert_eq!(issue.is_some(), style != FrameStyle::Float && margin >= 0.125,
                    "{style:?} margin {margin}: {:?}", r.issues);
                if let Some(issue) = issue {
                    assert!(issue.details.as_ref().unwrap().contains("mm"));
                }
            }
        }
    }

    #[test]
    fn test_valid_design() {
        let design = test_design();
        let config = ValidationConfig::default();
        let result = validate_design(&design, &config, false);
        assert!(result.is_valid(), "Design should be valid: {:?}", result.issues);
    }

    #[test]
    fn test_rabbet_too_wide() {
        let mut design = test_design();
        design.rabbet_width = 1.4; // Almost as wide as frame
        let config = ValidationConfig::default();
        let result = validate_design(&design, &config, false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "rabbet_width"));
    }

    #[test]
    fn test_stack_overflow_warning() {
        let mut design = test_design();
        design.backing_thickness = 0.5; // Make stack too thick
        let config = ValidationConfig::default();
        let result = validate_design(&design, &config, false);
        assert!(result.has_warnings());
        assert!(result.issues.iter().any(|i| 
            i.severity == ValidationSeverity::Warning && 
            i.message.contains("stack exceeds")));
    }

    #[test]
    fn test_artwork_smaller_than_opening() {
        // When no mat is present, the frame inside dimension is derived from
        // artwork_size - 2*rabbet, so artwork always exceeds the opening.
        // To test the "artwork narrower than opening" warning, we need a
        // scenario where artwork is explicitly smaller than the computed opening.
        // This can happen with mat: if mat is present but mat_overlap is 0 and
        // artwork is smaller than mat_width*2, the opening could exceed artwork.
        //
        // Simplest approach: no mat, but override frame inside dimensions
        // by making rabbet_width = 0 so opening = artwork, then assembly_margin
        // makes the effective opening slightly larger than the artwork.
        let mut design = test_design();
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;
        design.rabbet_width = 0.375;
        // With no mat: opening = artwork - 2*rabbet. Artwork is always > opening.
        // The "narrower" warning can't fire here because the math prevents it.
        // Instead, test that small overlap triggers the "extends only" warning.
        // opening_width = artwork - 2*rabbet = 8.5 - 0.75 = 7.75
        // overlap_per_side = (8.5 - 7.75) / 2 = 0.375
        // This overlap is fine. Make it smaller:
        design.rabbet_width = 0.05; // Very small rabbet
        // opening_width = 8.5 - 0.1 = 8.4
        // overlap_per_side = (8.5 - 8.4) / 2 = 0.05
        // warn_artwork_opening_overlap default is 0.25, so 0.05 < 0.25 → warning
        let config = ValidationConfig::default();
        let result = validate_design(&design, &config, false);
        assert!(result.has_warnings(), "Expected warning about small overlap: {:?}", result.issues);
        assert!(result.issues.iter().any(|i|
            i.field == "artwork_width" &&
            i.message.contains("extends only")));
    }

    #[test]
    fn test_artwork_exceeds_max_dimension() {
        let mut design = test_design();
        design.artwork_width = 150.0;
        let config = ValidationConfig::default();
        let result = validate_design(&design, &config, false);
        assert!(result.has_errors(), "Expected error for oversized artwork: {:?}", result.issues);
        assert!(result.issues.iter().any(|i|
            i.field == "artwork_width" &&
            i.message.contains("exceeds maximum")));
    }

    #[test]
    fn test_serde_default_fills_max_artwork_dimension() {
        // Simulate a stored config missing the new field
        let json = r#"{"min_opening": 0.5, "max_opening": 120.0}"#;
        let config: ValidationConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.max_artwork_dimension, 120.0);
    }

    // --- Frame bounds ---

    #[test]
    fn test_frame_width_below_minimum() {
        let mut design = test_design();
        design.frame_material_width = 0.25; // Below min 0.5"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "frame_material_width" && i.message.contains("at least")));
    }

    #[test]
    fn test_frame_width_above_maximum() {
        let mut design = test_design();
        design.frame_material_width = 15.0; // Above max 12"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "frame_material_width" && i.message.contains("at most")));
    }

    #[test]
    fn test_frame_depth_below_minimum() {
        let mut design = test_design();
        design.frame_material_depth = 0.25; // Below min 0.5"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "frame_material_depth" && i.message.contains("at least")));
    }

    #[test]
    fn test_frame_depth_above_maximum() {
        let mut design = test_design();
        design.frame_material_depth = 7.0; // Above max 6"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "frame_material_depth" && i.message.contains("at most")));
    }

    // --- Rabbet structural constraints ---

    #[test]
    fn test_rabbet_depth_too_deep() {
        let mut design = test_design();
        design.rabbet_depth = 0.7; // Leaves < 0.125" face on 0.75" depth
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "rabbet_depth" && i.message.contains("leave")));
    }

    #[test]
    fn test_rabbet_below_minimum() {
        let mut design = test_design();
        design.rabbet_width = 0.05; // Below min 0.125"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "rabbet_width" && i.message.contains("at least")));
    }

    #[test]
    fn test_rabbet_above_maximum() {
        let mut design = test_design();
        design.frame_material_width = 6.0; // Wide enough to allow large rabbet
        design.rabbet_width = 3.5; // Above max 3.0"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "rabbet_width" && i.message.contains("at most")));
    }

    // --- check_range: material thickness bounds ---

    #[test]
    fn test_glazing_thickness_above_maximum() {
        let mut design = test_design();
        design.glazing_thickness = 1.0; // Above max 0.5"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "glazing_thickness"));
    }

    #[test]
    fn test_artwork_thickness_below_minimum() {
        let mut design = test_design();
        design.artwork_thickness = 0.0; // Below min 0.001"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "artwork_thickness"));
    }

    #[test]
    fn test_backing_thickness_above_maximum() {
        let mut design = test_design();
        design.backing_thickness = 1.0; // Above max 0.5"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "backing_thickness"));
    }

    #[test]
    fn test_assembly_margin_above_maximum() {
        let mut design = test_design();
        design.assembly_margin = 0.5; // Above max 0.25"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "assembly_margin"));
    }

    #[test]
    fn test_matboard_thickness_above_maximum() {
        let mut design = test_design();
        design.matboard_thickness = 0.75; // Above max 0.5"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "matboard_thickness"));
    }

    // --- Mat overlap safety checks ---

    #[test]
    fn test_mat_overlap_exceeds_safe_limit_for_height() {
        let mut design = test_design();
        design.mat_width_top_bottom = 2.0; // Enable mat
        design.artwork_height = 4.0;
        design.mat_overlap = 1.95; // max_safe = 4.0/2 - min_visible_opening (0.125) = 1.875
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "mat_overlap" && i.message.contains("too large for artwork height")));
    }

    #[test]
    fn test_mat_overlap_exceeds_safe_limit_for_width() {
        let mut design = test_design();
        design.mat_width_sides = 2.0; // Enable mat
        design.artwork_width = 3.0;
        design.mat_overlap = 1.45; // max_safe = 3.0/2 - min_visible_opening (0.125) = 1.375
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "mat_overlap" && i.message.contains("too large for artwork width")));
    }

    #[test]
    fn test_mat_overlap_below_minimum() {
        let mut design = test_design();
        design.mat_width_top_bottom = 2.0;
        design.mat_overlap = 0.01; // Below min 0.0625"
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.has_errors());
        assert!(result.issues.iter().any(|i| i.field == "mat_overlap" && i.message.contains("at least")));
    }

    // --- Soft warnings ---

    #[test]
    fn test_extreme_aspect_ratio_warning() {
        let mut design = test_design();
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;
        design.artwork_width = 2.0;
        design.artwork_height = 80.0; // Outer ratio well above 10:1
        let config = ValidationConfig::default();
        let result = validate_design(&design, &config, false);
        assert!(result.issues.iter().any(|i|
            i.severity == ValidationSeverity::Warning &&
            i.message.contains("aspect ratio")),
            "Expected aspect ratio warning, got: {:?}", result.issues);
    }

    #[test]
    fn test_mat_opening_too_small_warning() {
        let mut design = test_design();
        design.mat_width_top_bottom = 2.0;
        design.mat_width_sides = 2.0;
        design.artwork_width = 2.5;
        design.artwork_height = 2.5;
        design.mat_overlap = 0.625; // Opens to 2.5 - 1.25 = 1.25, but width opening = same
        // Actually mat_opening = artwork - 2*overlap = 2.5 - 1.25 = 1.25, but we need < 1.0
        design.mat_overlap = 0.875; // Opens to 2.5 - 1.75 = 0.75 < 1.0
        let config = ValidationConfig::default();
        let result = validate_design(&design, &config, false);
        assert!(result.issues.iter().any(|i|
            i.severity == ValidationSeverity::Warning &&
            i.message.contains("very small")));
    }

    // --- ValidationConfig defaults from presets.json ---

    #[test]
    fn test_default_limits_match_presets_json() {
        // Defaults must remain numerically identical to the historical
        // hardcoded values, now sourced from presets.json
        let config = ValidationConfig::default();
        assert_eq!(config.min_lip_width, 0.125);
        assert_eq!(config.min_face_depth, 0.125);
        assert_eq!(config.min_frame_width, 0.5);
        assert_eq!(config.max_frame_width, 12.0);
        assert_eq!(config.min_frame_depth, 0.5);
        assert_eq!(config.max_frame_depth, 6.0);
        assert_eq!(config.min_opening, 0.5);
        assert_eq!(config.max_opening, 120.0);
        assert_eq!(config.max_artwork_dimension, 120.0);
        assert_eq!(config.min_rabbet, 0.125);
        assert_eq!(config.max_rabbet, 3.0);
        assert_eq!(config.min_glazing, 0.0);
        assert_eq!(config.max_glazing, 0.5);
        assert_eq!(config.min_matboard, 0.0);
        assert_eq!(config.max_matboard, 0.5);
        assert_eq!(config.min_artwork, 0.001);
        assert_eq!(config.max_artwork, 2.0);
        assert_eq!(config.min_backing, 0.03125);
        assert_eq!(config.max_backing, 0.5);
        assert_eq!(config.min_margin, 0.0);
        assert_eq!(config.max_margin, 0.25);
        assert_eq!(config.warn_artwork_opening_overlap, 0.25);
        assert_eq!(config.warn_extreme_aspect_ratio, 10.0);
        assert_eq!(config.min_visible_opening, 0.125);
        assert_eq!(config.warn_min_mat_opening, 1.0);
        assert_eq!(config.min_mat_overlap, 0.0625);
        assert_eq!(config.max_mat_overlap, 6.0);
    }

    // --- ValidationConfig serde roundtrip ---

    #[test]
    fn test_validation_config_json_roundtrip() {
        let config = ValidationConfig::default();
        let json = config.to_json().unwrap();
        let restored = ValidationConfig::from_json(&json).unwrap();
        assert_eq!(config.min_frame_width, restored.min_frame_width);
        assert_eq!(config.max_artwork_dimension, restored.max_artwork_dimension);
        assert_eq!(config.warn_extreme_aspect_ratio, restored.warn_extreme_aspect_ratio);
        assert_eq!(config.max_mat_overlap, restored.max_mat_overlap);
    }

    // --- Opening dimension bounds via check_range ---

    #[test]
    fn test_opening_exceeds_maximum() {
        let mut design = test_design();
        design.artwork_width = 200.0; // Produces opening >> 120"
        let config = ValidationConfig::default();
        let result = validate_design(&design, &config, false);
        assert!(result.has_errors());
        // Should have both artwork_width max dimension error AND opening error
        assert!(result.issues.iter().any(|i| i.field == "artwork_width"));
    }

    // --- Material stack warning uses the real (mat-aware) stack ---

    fn has_stack_warning(result: &ValidationResult) -> bool {
        result.warnings().iter().any(|w| w.message.contains("stack exceeds"))
    }

    #[test]
    fn test_stack_warning_no_mat_excludes_matboard() {
        // Regression: 8x10, no mat, 5/16" rabbet. Needed stack is
        // glazing .093 + art .008 + backing .125 + margin .0625 = .2885" < .3125",
        // but the warning used to add the (unused) matboard → .3435" → false alarm.
        let mut design = FrameDesign::new(8.0, 10.0);
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;
        design.rabbet_depth = 0.3125;
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(!has_stack_warning(&result), "no-mat stack fits: {:?}", result.issues);
    }

    #[test]
    fn test_stack_warning_sight_size_ignores_mat_thickness() {
        // Sight-size never has a mat, even with mat widths set
        let mut design = FrameDesign::new(8.0, 10.0);
        design.frame_style = FrameStyle::SightSize;
        design.rabbet_depth = 0.3125;
        assert!(design.mat_width_top_bottom > 0.0, "test setup: mat widths set");
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(!has_stack_warning(&result), "sight-size stack fits: {:?}", result.issues);
    }

    #[test]
    fn test_stack_warning_matted_overflow_warns() {
        // With a mat the same 5/16" rabbet overflows: .3435" > .3125"
        let mut design = FrameDesign::new(8.0, 10.0);
        design.rabbet_depth = 0.3125;
        assert!(design.has_mat());
        let result = validate_design(&design, &ValidationConfig::default(), false);
        let warning = result.warnings().into_iter()
            .find(|w| w.message.contains("stack exceeds"))
            .expect("matted stack should overflow");
        assert_eq!(warning.field, "rabbet_depth");
        assert!(warning.details.as_deref().unwrap_or("").contains("Overflow: 0.031\""),
            "details: {:?}", warning.details);
    }

    // --- Non-finite guard ---

    #[test]
    fn test_non_finite_fields_are_errors() {
        let mut design = FrameDesign::new(f64::NAN, 10.0);
        design.frame_material_width = f64::INFINITY;
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(!result.is_valid(), "NaN/inf must not validate clean");
        let errors = result.errors();
        assert!(errors.iter().any(|e| e.field == "artwork_height"
            && e.message == "Artwork height must be a finite number"));
        assert!(errors.iter().any(|e| e.field == "frame_material_width"));
        // Remaining checks are skipped, so no nonsense cascade (e.g. "inf" limits)
        assert_eq!(errors.len(), 2, "only the non-finite fields: {:?}", errors);
    }

    // --- Frame styles ---

    #[test]
    fn test_sight_size_design_is_valid_and_skips_mat_checks() {
        let mut design = FrameDesign::new(11.0, 14.0);
        design.frame_style = FrameStyle::SightSize;
        design.mat_overlap = 50.0; // would fail every mat check if a mat applied
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.is_valid(), "sight-size default should be valid: {:?}", result.issues);
        assert!(!result.issues.iter().any(|i| i.field == "mat_overlap"),
            "no mat → no mat checks: {:?}", result.issues);
        // Opening = art, so no "artwork extends only" / gap warnings either
        assert!(!result.issues.iter().any(|i| i.field == "artwork_width" || i.field == "artwork_height"),
            "{:?}", result.issues);
    }

    #[test]
    fn test_sight_size_rabbet_width_needs_a_lip() {
        // The sight-size lip holds the oversized glazing/backing, so a rabbet
        // as wide as the moulding (no lip) is an error, as for rabbet frames
        let mut design = FrameDesign::new(11.0, 14.0);
        design.frame_style = FrameStyle::SightSize;
        design.rabbet_width = design.frame_material_width;
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.errors().iter().any(|e| e.field == "rabbet_width"
            && e.message.contains("must leave at least")), "{:?}", result.issues);

        // Default sight-size design still passes
        let default_sight = FrameDesign { frame_style: FrameStyle::SightSize, ..FrameDesign::default() };
        let result = validate_design(&default_sight, &ValidationConfig::default(), false);
        assert!(result.is_valid(), "{:?}", result.issues);
    }

    #[test]
    fn test_float_exempt_from_rabbet_width_checks() {
        // Float stays exempt until Float Phase 2 defines its channel
        let mut design = FrameDesign::new(11.0, 14.0);
        design.frame_style = FrameStyle::Float;
        design.rabbet_width = design.frame_material_width;
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(!result.issues.iter().any(|i| i.field == "rabbet_width"), "{:?}", result.issues);
    }

    // --- Mat overlap uses min_visible_opening ---

    #[test]
    fn test_mat_overlap_limit_uses_min_visible_opening() {
        // Default 1/8" per side: 4" art allows up to 1 7/8" overlap (1/4" opening).
        // 1.75" used to fail the old hardcoded 1" minimum opening.
        let mut design = FrameDesign::new(4.0, 6.0);
        design.mat_overlap = 1.75;
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(!result.issues.iter().any(|i| i.message.contains("too large for artwork")),
            "{:?}", result.issues);

        // A custom 1/2" per side restores the stricter limit (max 1.5")
        let config = ValidationConfig { min_visible_opening: 0.5, ..ValidationConfig::default() };
        let result = validate_design(&design, &config, false);
        let err = result.errors().into_iter()
            .find(|e| e.message.contains("too large for artwork height"))
            .expect("overlap error with the stricter config");
        assert_eq!(err.details.as_deref(), Some("Maximum overlap: 1.5\" (keeps at least a 1\" opening)"));
    }

    #[test]
    fn test_mat_overlap_detail_for_tiny_artwork() {
        let mut design = FrameDesign::new(0.2, 6.0);
        design.mat_overlap = 0.0625;
        let result = validate_design(&design, &ValidationConfig::default(), false);
        let err = result.errors().into_iter()
            .find(|e| e.message.contains("too large for artwork height"))
            .expect("overlap error");
        assert_eq!(err.details.as_deref(),
            Some("Maximum overlap: 0\" (artwork is smaller than the 0.25\" minimum opening)"));
    }

    #[test]
    fn test_artwork_gap_warning_gated_for_float() {
        // Float's opening exceeds the art on purpose (Float Phase 2 reveal),
        // so "will show gap" must never fire for it; other styles keep it.
        assert!(!warns_on_artwork_gap(FrameStyle::Float));
        assert!(warns_on_artwork_gap(FrameStyle::Rabbet));
        assert!(warns_on_artwork_gap(FrameStyle::SightSize));

        let mut design = FrameDesign::new(11.0, 14.0);
        design.frame_style = FrameStyle::Float;
        design.float_reveal = 0.5;
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(!result.issues.iter().any(|i| i.message.contains("will show gap")),
            "{:?}", result.issues);
    }

    #[test]
    fn test_float_design_is_valid() {
        // Float is inert (behaves like sight-size) until Phase 2
        let mut design = FrameDesign::new(11.0, 14.0);
        design.frame_style = FrameStyle::Float;
        design.float_reveal = 0.25;
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.is_valid(), "float default should be valid: {:?}", result.issues);
    }

    // --- mm-mode messages ---

    #[test]
    fn test_mm_messages_use_consistent_mm_format() {
        let mut design = test_design();
        design.frame_material_width = 0.25; // below the 1/2" minimum
        design.glazing_thickness = 0.75;    // above the 1/2" maximum (check_range path)
        let result = validate_design(&design, &ValidationConfig::default(), true);
        let frame_err = result.errors().into_iter()
            .find(|e| e.field == "frame_material_width")
            .expect("frame width error");
        assert_eq!(frame_err.message, "Frame width must be at least 12.7 mm");
        assert!(result.errors().iter().any(|e| e.field == "glazing_thickness"
            && e.message.ends_with("must be at most 12.7 mm")));
        // Every value renders as "<n> mm": no inch marks, no "12.7mm" style
        for issue in &result.issues {
            for text in [issue.message.as_str(), issue.details.as_deref().unwrap_or("")] {
                assert!(!text.contains('"'), "inch mark in mm message: {text}");
                let bytes = text.as_bytes();
                for (i, _) in text.match_indices("mm") {
                    assert!(i == 0 || !bytes[i - 1].is_ascii_digit(), "unspaced mm: {text}");
                }
            }
        }
    }

    #[test]
    fn test_typical_ranges_match_presets_json() {
        // presets.json values (the web shows these as "Typical: …" hints),
        // kept consistent with the presets guidance comments
        let r = TypicalRanges::default();
        let expected = [
            (r.frame_width_min, 0.5), (r.frame_width_max, 4.0),
            (r.frame_depth_min, 0.5), (r.frame_depth_max, 2.0),
            (r.rabbet_width_min, 0.25), (r.rabbet_width_max, 0.5),
            (r.rabbet_depth_min, 0.3125), (r.rabbet_depth_max, 0.5),
            (r.glazing_min, 0.0625), (r.glazing_max, 0.25),
            (r.matboard_min, 0.03125), (r.matboard_max, 0.1875),
            (r.artwork_min, 0.0), (r.artwork_max, 0.25),
            (r.backing_min, 0.0625), (r.backing_max, 0.25),
            (r.margin_min, 0.0), (r.margin_max, 0.125),
        ];
        for (i, (got, want)) in expected.iter().enumerate() {
            assert_eq!(got, want, "typical range #{i}");
        }
        // Hint text (matches the web's static placeholders)
        assert_eq!(r.get_range_hint("frame_width", false), "Typical: 1/2\" - 4\"");
        assert_eq!(r.get_range_hint("rabbet_width", false), "Typical: 1/4\" - 1/2\"");
        assert_eq!(r.get_range_hint("rabbet_depth", false), "Typical: 5/16\" - 1/2\"");
        assert_eq!(r.get_range_hint("artwork_thickness", false), "Typical: 0\" - 1/4\"");
        assert_eq!(r.get_range_hint("margin", false), "Typical: 0\" - 1/8\"");
        assert_eq!(r.get_range_hint("unknown", false), "");
    }

    #[test]
    fn test_typical_range_hint_mm_format() {
        let ranges = TypicalRanges::default();
        assert_eq!(ranges.get_range_hint("frame_width", true), "Typical: 12.7 mm - 101.6 mm");
        assert_eq!(ranges.get_range_hint("frame_width", false), "Typical: 1/2\" - 4\"");
    }
}
