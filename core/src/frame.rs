//! Frame design model and dimension calculations.
//!
//! `FrameDesign` holds every design input (all lengths in inches); its methods
//! derive the opening, moulding, mat, component-cut, and depth-stack sizes.
//! Frame styles (rabbet / sight-size / float) are unified behind
//! [`FrameDesign::lip_over_art`].

use serde::{Deserialize, Serialize};
use crate::presets;

/// How the frame relates to the artwork edge.
///
/// Determines the sight (visible) opening and whether the frame lip covers the
/// artwork face — see [`FrameDesign::lip_over_art`] for the geometry each style
/// implies. Serializes as `snake_case` ("rabbet", "sight_size", "float") for
/// clean JS/JSON interop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FrameStyle {
    /// Traditional rabbet: the frame lip overlaps the artwork by `rabbet_width`,
    /// so the sight opening is smaller than the artwork. Historical default.
    #[default]
    Rabbet,
    /// Sight-size: the sight opening equals the artwork exactly — no lip over the
    /// art face, the full image is visible edge to edge.
    SightSize,
    /// Float frame: the opening is *larger* than the art by `float_reveal` per
    /// side (a visible gap), art mounted from behind. The reveal is wired up in
    /// Phase 2 — today Float behaves like SightSize (zero lip, opening = art).
    Float,
}

/// Complete frame design with all dimensions and materials
///
/// `#[serde(default)]` keeps old saved JSON (history entries, shared designs)
/// loadable when new fields are added later: missing fields fall back to the
/// presets.json defaults via the `Default` impl below.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrameDesign {
    // Artwork dimensions
    pub artwork_width: f64,
    pub artwork_height: f64,

    // Mat configuration
    pub mat_width_top_bottom: f64,
    /// Signed offset within the top/bottom pair, whose average is
    /// `mat_width_top_bottom`: top = average - weight, bottom = average + weight.
    pub mat_bottom_weight: f64,
    pub mat_width_sides: f64,
    /// The same for the sides: left = average - weight, right = average + weight.
    pub mat_right_weight: f64,
    pub mat_overlap: f64,

    // Frame dimensions
    /// Rabbet width - horizontal distance the lip extends over content (XY plane overlap)
    pub rabbet_width: f64,
    /// Rabbet depth - z-axis depth of the rabbet cutout (vertical space for materials)
    pub rabbet_depth: f64,
    pub frame_material_width: f64,

    // Material thicknesses (z-axis)
    pub matboard_thickness: f64,
    pub artwork_thickness: f64,
    pub backing_thickness: f64,
    pub glazing_thickness: f64,
    pub frame_material_depth: f64,
    /// Assembly clearance (inches), applied both ways: added to the Z depth
    /// stack (`get_rabbet_z_depth_required`), and taken off each side of the
    /// parts that seat in the rabbet as XY drop-in clearance
    /// (`get_fitted_component_dimensions`, capped at `rabbet_width`).
    pub assembly_margin: f64,

    // Flags
    pub symmetrical_mat: bool,
    pub no_artwork_margin: bool,

    // Frame style — sight-size / float support
    /// Traditional rabbet (default), sight-size (opening = art), or float.
    pub frame_style: FrameStyle,
    /// Float reveal: gap per side between art and opening (inches). Only used by
    /// `FrameStyle::Float`; wired up in Phase 2 (stored but inert before then).
    pub float_reveal: f64,
}

impl Default for FrameDesign {
    fn default() -> Self {
        // Load defaults from presets.json (single source of truth)
        let d = presets::get_defaults();
        Self {
            artwork_width: d.artwork_width,
            artwork_height: d.artwork_height,
            mat_width_top_bottom: d.mat_width,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
            mat_width_sides: d.mat_width,
            mat_overlap: d.mat_overlap,
            rabbet_width: d.rabbet_width,
            rabbet_depth: d.rabbet_depth,
            frame_material_width: d.frame_material_width,
            matboard_thickness: d.matboard_thickness,
            artwork_thickness: d.artwork_thickness,
            backing_thickness: d.backing_thickness,
            glazing_thickness: d.glazing_thickness,
            frame_material_depth: d.frame_material_depth,
            assembly_margin: d.assembly_margin,
            symmetrical_mat: d.symmetrical_mat,
            no_artwork_margin: false,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
        }
    }
}

impl FrameDesign {
    /// Create a new frame design with custom artwork dimensions
    pub fn new(artwork_height: f64, artwork_width: f64) -> Self {
        Self {
            artwork_height,
            artwork_width,
            ..Default::default()
        }
    }

    /// Check if this design includes matting
    ///
    /// Only traditional rabbet frames use a mat; sight-size and float styles
    /// never do, even with mat widths set. This is mat-only: sight-size still
    /// seats glazing and backing under the lip, cut to the rabbet opening
    /// (art + 2·rabbet_width).
    pub fn has_mat(&self) -> bool {
        self.frame_style == FrameStyle::Rabbet
            && (self.mat_width_sides > 0.0 || self.mat_width_top_bottom > 0.0)
    }

    /// How much the frame lip covers the artwork face, per side (inches).
    ///
    /// The signed "art reveal": positive = traditional lip overlap
    /// (opening = art − 2·lip); zero = sight-size (opening = art). Float's
    /// negative reveal (opening > art) is wired up in Phase 2 — for now Float
    /// reports zero lip, identical to sight-size.
    pub fn lip_over_art(&self) -> f64 {
        match self.frame_style {
            FrameStyle::Rabbet => self.rabbet_width,
            FrameStyle::SightSize | FrameStyle::Float => 0.0,
        }
    }

    /// Helper: add border to both dimensions
    fn add_border(&self, height: f64, width: f64, border: f64) -> (f64, f64) {
        (height + (2.0 * border), width + (2.0 * border))
    }

    /// Calculate visible (face) dimensions of the frame opening
    ///
    /// With mat: mat opening + visible mat borders
    /// Without mat: artwork − 2·`lip_over_art()` — smaller than the artwork for
    /// rabbet frames, equal to it for sight-size (and float, until Phase 2)
    pub fn get_visible_dimensions(&self) -> (f64, f64) {
        if self.has_mat() {
            let (mat_opening_height, mat_opening_width) = self.get_mat_opening_dimensions();
            let visible_height = mat_opening_height + (2.0 * self.mat_width_top_bottom);
            let visible_width = mat_opening_width + (2.0 * self.mat_width_sides);
            (visible_height, visible_width)
        } else {
            // No mat: the frame lip covers the art by `lip_over_art()` per side —
            // rabbet_width for traditional frames, zero for sight-size/float
            // (opening = artwork).
            let lip = self.lip_over_art();
            let visible_height = self.artwork_height - (2.0 * lip);
            let visible_width = self.artwork_width - (2.0 * lip);
            (visible_height, visible_width)
        }
    }

    /// Calculate inside (cut) dimensions of the frame
    ///
    /// These match the visible dimensions
    pub fn get_frame_inside_dimensions(&self) -> (f64, f64) {
        self.get_visible_dimensions()
    }

    /// Calculate outside dimensions of the frame
    ///
    /// Inside dimensions plus frame material border on each side
    pub fn get_frame_outside_dimensions(&self) -> (f64, f64) {
        let (inside_h, inside_w) = self.get_frame_inside_dimensions();
        self.add_border(inside_h, inside_w, self.frame_material_width)
    }

    /// Calculate total wood length required to build the frame
    ///
    /// Outer perimeter plus margin for each of four pieces
    pub fn get_total_wood_length(&self, saw_margin: f64, error_margin: f64) -> f64 {
        let (outside_height, outside_width) = self.get_frame_outside_dimensions();
        let base_length = 2.0 * (outside_width + outside_height);
        let total_margin = 4.0 * (saw_margin + error_margin);
        base_length + total_margin
    }

    /// Calculate physical dimensions of the matboard
    ///
    /// Matboard extends into the rabbet area on all sides (by rabbet_width).
    /// This is the **rabbet opening** — the exact size the loose components
    /// (glazing, backing, matboard outer) seat into. It is the reference size
    /// used by the diagrams; the drop-in *cut* size (with assembly clearance)
    /// is `get_fitted_component_dimensions`.
    pub fn get_matboard_dimensions(&self) -> (f64, f64) {
        let (inside_h, inside_w) = self.get_frame_inside_dimensions();
        self.add_border(inside_h, inside_w, self.rabbet_width)
    }

    /// The XY assembly clearance applied to component cuts, per side (inches).
    ///
    /// This is the same `assembly_margin` value that provides depth clearance
    /// for the material stack — broadened to mean "assembly slack around the
    /// package in every direction". Capped at `rabbet_width`. Validation rejects
    /// the zero-overlap case at that limit.
    pub fn xy_assembly_margin(&self) -> f64 {
        self.assembly_margin.min(self.rabbet_width).max(0.0)
    }

    /// Cut size for the loose components that seat in the rabbet — glazing,
    /// backing, and the matboard's outer edge — i.e. the rabbet opening
    /// (`get_matboard_dimensions`) reduced by the assembly margin on each side
    /// so they drop in without binding. Frame shops build in this clearance;
    /// the exact rabbet opening is always available alongside it.
    pub fn get_fitted_component_dimensions(&self) -> (f64, f64) {
        let (h, w) = self.get_matboard_dimensions();
        let m = 2.0 * self.xy_assembly_margin();
        ((h - m).max(0.0), (w - m).max(0.0))
    }

    /// Effective upward window shift, including during animation overshoot.
    pub fn mat_shift(&self) -> f64 {
        self.limit_mat_weight(self.mat_bottom_weight, self.mat_width_top_bottom)
    }

    /// Effective leftward window shift.
    pub fn mat_side_shift(&self) -> f64 {
        self.limit_mat_weight(self.mat_right_weight, self.mat_width_sides)
    }

    /// Whether opposite borders match, ignoring mm conversion noise.
    pub fn mat_is_centered(&self) -> bool {
        self.ends_match() && self.sides_match()
    }

    /// Whether the top and bottom borders are equal.
    pub(crate) fn ends_match(&self) -> bool {
        2.0 * self.mat_shift().abs() < EQUAL_BORDER_TOLERANCE
    }

    /// Whether the left and right borders are equal.
    pub(crate) fn sides_match(&self) -> bool {
        2.0 * self.mat_side_shift().abs() < EQUAL_BORDER_TOLERANCE
    }

    /// Hold a weight to its pair's average, so neither border is negative.
    fn limit_mat_weight(&self, weight: f64, average: f64) -> f64 {
        if self.has_mat() {
            let limit = average.max(0.0);
            weight.clamp(-limit, limit)
        } else {
            0.0
        }
    }

    /// Set the visible borders. `same` applies the top border to every side.
    /// Negative borders become zero.
    pub fn set_mat_borders(&mut self, borders: MatCuts, same: bool) {
        let top = borders.top.max(0.0);
        let [bottom, left, right] = if same {
            [top; 3]
        } else {
            [borders.bottom, borders.left, borders.right].map(|b| b.max(0.0))
        };
        self.mat_width_top_bottom = (top + bottom) / 2.0;
        self.mat_bottom_weight = (bottom - top) / 2.0;
        self.mat_width_sides = (left + right) / 2.0;
        self.mat_right_weight = (right - left) / 2.0;
        self.symmetrical_mat = same;
    }

    pub fn visible_mat_borders(&self) -> MatCuts {
        let (up, left) = (self.mat_shift(), self.mat_side_shift());
        MatCuts {
            top: self.mat_width_top_bottom - up,
            bottom: self.mat_width_top_bottom + up,
            left: self.mat_width_sides - left,
            right: self.mat_width_sides + left,
        }
    }

    /// Distances from the trimmed mat edges to the window, in inches.
    pub fn mat_cuts(&self) -> MatCuts {
        let visible = self.visible_mat_borders();
        let hidden = self.rabbet_width - self.xy_assembly_margin();
        MatCuts {
            top: visible.top + hidden,
            bottom: visible.bottom + hidden,
            left: visible.left + hidden,
            right: visible.right + hidden,
        }
    }

    /// Sides with equal borders share one group, in top, bottom, left, right
    /// order. Every client lists borders and guide settings this way.
    pub fn mat_edge_groups(&self) -> Vec<MatEdgeGroup> {
        if !self.has_mat() {
            return Vec::new();
        }
        let (visible, cuts) = (self.visible_mat_borders(), self.mat_cuts());
        let mut groups: Vec<MatEdgeGroup> = Vec::new();
        for (edge, visible, cut) in [
            (MatEdge::Top, visible.top, cuts.top),
            (MatEdge::Bottom, visible.bottom, cuts.bottom),
            (MatEdge::Left, visible.left, cuts.left),
            (MatEdge::Right, visible.right, cuts.right),
        ] {
            match groups.iter_mut().find(|g| (g.cut - cut).abs() < EQUAL_BORDER_TOLERANCE) {
                Some(group) => group.edges.push(edge),
                None => groups.push(MatEdgeGroup { edges: vec![edge], label: String::new(), visible, cut }),
            }
        }
        for group in &mut groups {
            group.label = MatEdge::label(&group.edges);
        }
        groups
    }

    /// Calculate dimensions of the opening cut in the matboard
    ///
    /// If no_artwork_margin is true, returns full artwork dimensions
    /// Otherwise, subtracts twice the mat_overlap
    pub fn get_mat_opening_dimensions(&self) -> (f64, f64) {
        if self.no_artwork_margin {
            (self.artwork_height, self.artwork_width)
        } else {
            let mat_opening_height = self.artwork_height - (2.0 * self.mat_overlap);
            let mat_opening_width = self.artwork_width - (2.0 * self.mat_overlap);
            (mat_opening_height, mat_opening_width)
        }
    }

    /// Calculate required rabbet z-axis depth based on material thicknesses
    pub fn get_rabbet_z_depth_required(&self) -> f64 {
        self.glazing_thickness
            + self.artwork_thickness
            + self.backing_thickness
            + if self.has_mat() { self.matboard_thickness } else { 0.0 }
            + self.assembly_margin
    }

    /// Generate cut list with dimensions for each frame piece
    pub fn get_cut_list(&self) -> CutList {
        let (horizontal, vertical) = self.miter_pairs();
        CutList {
            horizontal_pieces: vec![horizontal],
            vertical_pieces: vec![vertical],
        }
    }

    pub(crate) fn miter_pairs(&self) -> (FramePiece, FramePiece) {
        let (inside_h, inside_w) = self.get_frame_inside_dimensions();
        let (outside_h, outside_w) = self.get_frame_outside_dimensions();
        let pair = |inside_length, outside_length| FramePiece {
            quantity: 2,
            inside_length,
            outside_length,
            width: self.frame_material_width,
        };
        (pair(inside_w, outside_w), pair(inside_h, outside_h))
    }

    /// Create an interpolated design between two designs for animation.
    /// 
    /// This function linearly interpolates ALL numeric fields between `from` and `to`
    /// based on parameter `t`. This is used by the Flutter preview animation to create
    /// smooth, springy transitions when design values change.
    /// 
    /// # Parameters
    /// - `from`: The starting design state (before the change)
    /// - `to`: The target design state (after the change)
    /// - `t`: Interpolation parameter
    ///   - t=0.0 → returns `from` (start)
    ///   - t=1.0 → returns `to` (target)
    ///   - t>1.0 → extrapolates PAST target (spring overshoot)
    ///   - t<1.0 and t>0 → interpolates toward target
    /// 
    /// # Animation System Context
    /// 
    /// The Flutter animation uses Curves.elasticOut which outputs t values that
    /// oscillate around 1.0 (overshoot, undershoot, settle). By passing these
    /// directly to interpolate(), we get a springy bounce effect in the actual
    /// frame geometry - all dimensions animate together maintaining consistency.
    /// 
    /// For example, with elasticOut:
    /// - t≈1.1 (overshoot): frame dimensions extrapolate 10% past target
    /// - t≈0.97 (undershoot): frame bounces back, slightly smaller than target
    /// - t=1.0 (settle): frame arrives at exact target dimensions
    /// 
    /// # Boolean Fields
    /// 
    /// Boolean fields (`symmetrical_mat`, `no_artwork_margin`) use the destination
    /// value immediately - they cannot be meaningfully interpolated. Toggle changes
    /// are detected and skip animation entirely in the Flutter layer.
    pub fn interpolate(from: &FrameDesign, to: &FrameDesign, t: f64) -> FrameDesign {
        fn lerp(a: f64, b: f64, t: f64) -> f64 {
            a + (b - a) * t
        }

        FrameDesign {
            artwork_width: lerp(from.artwork_width, to.artwork_width, t),
            artwork_height: lerp(from.artwork_height, to.artwork_height, t),
            mat_bottom_weight: lerp(from.mat_bottom_weight, to.mat_bottom_weight, t),
            mat_right_weight: lerp(from.mat_right_weight, to.mat_right_weight, t),
            mat_width_top_bottom: lerp(from.mat_width_top_bottom, to.mat_width_top_bottom, t),
            mat_width_sides: lerp(from.mat_width_sides, to.mat_width_sides, t),
            mat_overlap: lerp(from.mat_overlap, to.mat_overlap, t),
            rabbet_width: lerp(from.rabbet_width, to.rabbet_width, t),
            rabbet_depth: lerp(from.rabbet_depth, to.rabbet_depth, t),
            frame_material_width: lerp(from.frame_material_width, to.frame_material_width, t),
            matboard_thickness: lerp(from.matboard_thickness, to.matboard_thickness, t),
            artwork_thickness: lerp(from.artwork_thickness, to.artwork_thickness, t),
            backing_thickness: lerp(from.backing_thickness, to.backing_thickness, t),
            glazing_thickness: lerp(from.glazing_thickness, to.glazing_thickness, t),
            frame_material_depth: lerp(from.frame_material_depth, to.frame_material_depth, t),
            assembly_margin: lerp(from.assembly_margin, to.assembly_margin, t),
            float_reveal: lerp(from.float_reveal, to.float_reveal, t),
            // Boolean/enum fields: use destination value (can't interpolate)
            symmetrical_mat: to.symmetrical_mat,
            no_artwork_margin: to.no_artwork_margin,
            frame_style: to.frame_style,
        }
    }
}

/// Represents a piece of frame material with dimensions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FramePiece {
    pub quantity: usize,
    pub inside_length: f64,
    pub outside_length: f64,
    pub width: f64,
}

/// Complete cut list for frame construction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CutList {
    pub horizontal_pieces: Vec<FramePiece>,
    pub vertical_pieces: Vec<FramePiece>,
}

/// Borders closer than this (inches) are equal. It absorbs mm conversion and
/// share-link rounding, which can part two equal borders by 0.0002".
const EQUAL_BORDER_TOLERANCE: f64 = 5e-4;

/// A side of the finished mat, named as seen from the front.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MatEdge {
    Top,
    Bottom,
    Left,
    Right,
}

impl MatEdge {
    /// "Top", "Top & bottom", "Top, left & right" or "All four edges"
    fn label(edges: &[MatEdge]) -> String {
        if edges.len() == 4 {
            return "All four edges".to_string();
        }
        let mut label = String::new();
        for (i, edge) in edges.iter().enumerate() {
            let name = match edge {
                MatEdge::Top => "Top",
                MatEdge::Bottom => "Bottom",
                MatEdge::Left => "Left",
                MatEdge::Right => "Right",
            };
            if i == 0 {
                label.push_str(name);
            } else {
                label.push_str(if i + 1 == edges.len() { " & " } else { ", " });
                label.push_str(&name.to_lowercase());
            }
        }
        label
    }
}

/// Sides that share one border: the visible width and the distance from the
/// trimmed mat edge to the window, in inches.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MatEdgeGroup {
    pub edges: Vec<MatEdge>,
    pub label: String,
    pub visible: f64,
    pub cut: f64,
}

/// One distance per side of the finished mat, named as seen from the front.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct MatCuts {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 0.001;

    fn assert_close(actual: f64, expected: f64, label: &str) {
        assert!(
            (actual - expected).abs() < TOL,
            "{label}: expected {expected}, got {actual}"
        );
    }

    /// Apply the shared input-constraint policy with the default limits
    fn constrain(d: &mut FrameDesign) {
        let config = crate::validation::ValidationConfig::default();
        *d = crate::constraints::apply_input_constraints(d, &config, false).design;
    }

    fn assert_pair(actual: (f64, f64), expected: (f64, f64), label: &str) {
        assert_close(actual.0, expected.0, &format!("{label} height"));
        assert_close(actual.1, expected.1, &format!("{label} width"));
    }

    // ========================================================================
    // Construction & defaults
    // ========================================================================

    #[test]
    fn test_default_loads_from_presets() {
        let design = FrameDesign::default();
        let d = presets::get_defaults();
        assert_close(design.artwork_height, d.artwork_height, "artwork_height");
        assert_close(design.artwork_width, d.artwork_width, "artwork_width");
        assert_close(design.mat_width_top_bottom, d.mat_width, "mat_width_top_bottom");
        assert_close(design.mat_width_sides, d.mat_width, "mat_width_sides");
        assert_close(design.mat_overlap, d.mat_overlap, "mat_overlap");
        assert_close(design.frame_material_width, d.frame_material_width, "frame_material_width");
        assert_close(design.frame_material_depth, d.frame_material_depth, "frame_material_depth");
        assert_close(design.rabbet_width, d.rabbet_width, "rabbet_width");
        assert_close(design.rabbet_depth, d.rabbet_depth, "rabbet_depth");
        assert_close(design.glazing_thickness, d.glazing_thickness, "glazing");
        assert_close(design.matboard_thickness, d.matboard_thickness, "matboard");
        assert_close(design.artwork_thickness, d.artwork_thickness, "artwork");
        assert_close(design.backing_thickness, d.backing_thickness, "backing");
        assert_close(design.assembly_margin, d.assembly_margin, "assembly_margin");
    }

    #[test]
    fn test_deserialize_partial_json_fills_defaults() {
        // Old saved JSON missing fields (e.g., from before a field was added)
        // must still load, with missing fields taking their default values
        let json = r#"{"artwork_width": 14.0, "artwork_height": 11.0}"#;
        let design: FrameDesign = serde_json::from_str(json).unwrap();
        assert_close(design.artwork_width, 14.0, "artwork_width from json");
        assert_close(design.artwork_height, 11.0, "artwork_height from json");
        let d = presets::get_defaults();
        assert_close(design.frame_material_width, d.frame_material_width, "frame_width defaulted");
        assert_close(design.rabbet_depth, d.rabbet_depth, "rabbet_depth defaulted");
        assert_eq!(design.symmetrical_mat, d.symmetrical_mat);
    }

    #[test]
    fn test_new_sets_artwork_keeps_defaults() {
        let design = FrameDesign::new(10.0, 15.0);
        assert_close(design.artwork_height, 10.0, "artwork_height");
        assert_close(design.artwork_width, 15.0, "artwork_width");
        // Other fields should still be defaults
        let d = presets::get_defaults();
        assert_close(design.frame_material_width, d.frame_material_width, "frame_width from defaults");
        assert_close(design.mat_width_top_bottom, d.mat_width, "mat_width from defaults");
    }

    #[test]
    fn test_has_mat() {
        let design = FrameDesign::default();
        assert!(design.has_mat());

        let mut no_mat = FrameDesign::default();
        no_mat.mat_width_top_bottom = 0.0;
        no_mat.mat_width_sides = 0.0;
        assert!(!no_mat.has_mat());

        // One side nonzero still counts as having mat
        let mut partial = FrameDesign::default();
        partial.mat_width_top_bottom = 0.0;
        partial.mat_width_sides = 1.5;
        assert!(partial.has_mat());
    }

    // ========================================================================
    // Dimension calculations — default 8×12 with mat
    // ========================================================================
    //
    // Default: 8×12 artwork, 2" mat all sides, 1/8" overlap, 3/4" frame, 3/8" rabbet
    //
    // mat_opening      = (8 - 2×0.125, 12 - 2×0.125)         = (7.75, 11.75)
    // visible          = (7.75 + 2×2, 11.75 + 2×2)            = (11.75, 15.75)
    // frame_inside     = visible                               = (11.75, 15.75)
    // frame_outside    = (11.75 + 2×0.75, 15.75 + 2×0.75)     = (13.25, 17.25)
    // matboard_size    = (11.75 + 2×0.375, 15.75 + 2×0.375)   = (12.5, 16.5)

    #[test]
    fn test_mat_opening_default() {
        let design = FrameDesign::default();
        assert_pair(design.get_mat_opening_dimensions(), (7.75, 11.75), "mat_opening");
    }

    #[test]
    fn test_visible_dimensions_with_mat() {
        let design = FrameDesign::default();
        assert_pair(design.get_visible_dimensions(), (11.75, 15.75), "visible");
    }

    #[test]
    fn test_frame_inside_equals_visible() {
        let design = FrameDesign::default();
        assert_pair(
            design.get_frame_inside_dimensions(),
            design.get_visible_dimensions(),
            "frame_inside == visible",
        );
    }

    #[test]
    fn test_frame_outside_default() {
        let design = FrameDesign::default();
        assert_pair(design.get_frame_outside_dimensions(), (13.25, 17.25), "frame_outside");
    }

    #[test]
    fn test_matboard_dimensions_default() {
        let design = FrameDesign::default();
        assert_pair(design.get_matboard_dimensions(), (12.5, 16.5), "matboard_size");
    }

    #[test]
    fn test_visible_dimensions_no_mat() {
        let mut design = FrameDesign::default();
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;
        assert_pair(design.get_visible_dimensions(), (7.25, 11.25), "visible_no_mat");
    }

    #[test]
    fn test_frame_outside_no_mat() {
        let mut design = FrameDesign::default();
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;
        assert_pair(design.get_frame_outside_dimensions(), (8.75, 12.75), "outside_no_mat");
    }

    // ========================================================================
    // Dimension calculations — custom design (16×20, no mat, 1.5" frame, 0.5" rabbet)
    // ========================================================================
    //
    // visible      = (16 - 2×0.5, 20 - 2×0.5)       = (15.0, 19.0)
    // frame_outside = (15 + 2×1.5, 19 + 2×1.5)       = (18.0, 22.0)

    #[test]
    fn test_custom_design_dimensions() {
        let mut design = FrameDesign::new(16.0, 20.0);
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;
        design.frame_material_width = 1.5;
        design.rabbet_width = 0.5;

        assert_pair(design.get_visible_dimensions(), (15.0, 19.0), "custom_visible");
        assert_pair(design.get_frame_outside_dimensions(), (18.0, 22.0), "custom_outside");
    }

    // ========================================================================
    // Asymmetrical mat
    // ========================================================================
    //
    // 8×12 artwork, top/bottom 3", sides 2", overlap 0.125"
    //
    // mat_opening  = (8 - 2×0.125, 12 - 2×0.125)        = (7.75, 11.75)
    // visible      = (7.75 + 2×3, 11.75 + 2×2)           = (13.75, 15.75)
    // frame_outside = (13.75 + 2×0.75, 15.75 + 2×0.75)   = (15.25, 17.25)

    #[test]
    fn test_asymmetrical_mat_dimensions() {
        let mut design = FrameDesign::default();
        design.symmetrical_mat = false;
        design.mat_width_top_bottom = 3.0;
        design.mat_width_sides = 2.0;

        assert_pair(design.get_visible_dimensions(), (13.75, 15.75), "asym_visible");
        assert_pair(design.get_frame_outside_dimensions(), (15.25, 17.25), "asym_outside");
    }

    // ========================================================================
    // Independent borders
    // ========================================================================

    fn borders(top: f64, bottom: f64, left: f64, right: f64) -> MatCuts {
        MatCuts { top, bottom, left, right }
    }

    #[test]
    fn four_borders_round_trip_and_size_the_frame() {
        let mut d = FrameDesign::default();
        let before = d.get_frame_outside_dimensions();
        for b in [
            borders(2.0, 2.0, 2.0, 2.0),
            borders(3.0, 1.0, 2.0, 2.0),
            borders(1.0, 2.5, 3.0, 0.0),
            borders(0.0, 4.0, 1.0, 2.0),
        ] {
            d.set_mat_borders(b, false);
            assert_eq!(d.visible_mat_borders(), b);
            // The default mat is 2" on every side
            let after = d.get_frame_outside_dimensions();
            assert_eq!(after.0 - before.0, b.top + b.bottom - 4.0);
            assert_eq!(after.1 - before.1, b.left + b.right - 4.0);
            let cuts = d.mat_cuts();
            let fitted = d.get_fitted_component_dimensions();
            let window = d.get_mat_opening_dimensions();
            assert_eq!(cuts.top + window.0 + cuts.bottom, fitted.0);
            assert_eq!(cuts.left + window.1 + cuts.right, fitted.1);
        }
    }

    #[test]
    fn a_negative_border_becomes_zero_without_moving_the_others() {
        let mut d = FrameDesign::default();
        d.set_mat_borders(borders(-1.0, 3.0, 2.0, 2.0), false);
        assert_eq!(d.visible_mat_borders(), borders(0.0, 3.0, 2.0, 2.0));
    }

    #[test]
    fn same_uses_the_top_border() {
        let mut d = FrameDesign::default();
        d.set_mat_borders(borders(2.5, 4.0, 1.0, 3.0), true);
        assert_eq!(d.visible_mat_borders(), borders(2.5, 2.5, 2.5, 2.5));
        assert!(d.symmetrical_mat);
    }

    #[test]
    fn equal_edges_share_a_group() {
        let labels = |t, b, l, r| {
            let mut d = FrameDesign::default();
            d.set_mat_borders(borders(t, b, l, r), false);
            d.mat_edge_groups().into_iter().map(|g| g.label).collect::<Vec<_>>()
        };
        assert_eq!(labels(2.0, 2.0, 2.0, 2.0), ["All four edges"]);
        assert_eq!(labels(3.0, 3.0, 2.0, 2.0), ["Top & bottom", "Left & right"]);
        assert_eq!(labels(2.0, 2.5, 2.0, 2.0), ["Top, left & right", "Bottom"]);
        assert_eq!(labels(1.0, 2.0, 3.0, 4.0), ["Top", "Bottom", "Left", "Right"]);
        // 50.8 mm typed and converted, against an exact 2"
        assert_eq!(labels(50.8 / 25.4, 2.0 + 1e-12, 2.0, 2.0), ["All four edges"]);
        // A thousandth of an inch is still a real difference
        assert_eq!(labels(2.001, 2.0, 2.0, 2.0), ["Top", "Bottom, left & right"]);
    }

    #[test]
    fn edge_groups_report_visible_and_cut_distances() {
        let mut d = FrameDesign::default();
        d.set_mat_borders(borders(2.0, 2.5, 2.0, 2.0), false);
        let groups = d.mat_edge_groups();
        assert_eq!(groups[0].edges, [MatEdge::Top, MatEdge::Left, MatEdge::Right]);
        assert_eq!((groups[0].visible, groups[0].cut), (2.0, 2.3125));
        assert_eq!((groups[1].visible, groups[1].cut), (2.5, 2.8125));
        d.frame_style = FrameStyle::SightSize;
        assert!(d.mat_edge_groups().is_empty());
    }

    // ========================================================================
    // Depth / material stack
    // ========================================================================

    #[test]
    fn test_rabbet_depth_required_with_mat() {
        let design = FrameDesign::default();
        // glazing 0.093 + matboard 0.055 + artwork 0.008 + backing 0.125 + margin 0.0625
        let expected = 0.093 + 0.055 + 0.008 + 0.125 + 0.0625;
        assert_close(design.get_rabbet_z_depth_required(), expected, "depth_with_mat");
    }

    #[test]
    fn test_rabbet_depth_required_no_mat() {
        let mut design = FrameDesign::default();
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;
        // No matboard: glazing 0.093 + artwork 0.008 + backing 0.125 + margin 0.0625
        let expected = 0.093 + 0.008 + 0.125 + 0.0625;
        assert_close(design.get_rabbet_z_depth_required(), expected, "depth_no_mat");
    }

    // ========================================================================
    // Wood length & cut list
    // ========================================================================

    #[test]
    fn test_total_wood_length_default() {
        let design = FrameDesign::default();
        // outside = (13.25, 17.25)
        // perimeter = 2 × (13.25 + 17.25) = 61.0
        // blade kerf 0.125 per piece, no error margin: 4 × 0.125 = 0.5
        let expected = 61.0 + 0.5;
        assert_close(design.get_total_wood_length(0.125, 0.0), expected, "wood_length");
    }

    #[test]
    fn test_total_wood_length_with_error_margin() {
        let design = FrameDesign::default();
        // perimeter 61.0 + 4 × (0.125 + 0.25) = 61.0 + 1.5 = 62.5
        assert_close(design.get_total_wood_length(0.125, 0.25), 62.5, "wood_length_with_error");
    }

    #[test]
    fn test_cut_list_default() {
        let design = FrameDesign::default();
        let cut = design.get_cut_list();

        // Horizontal pieces (width axis): inside 15.75, outside 17.25
        assert_eq!(cut.horizontal_pieces.len(), 1);
        assert_eq!(cut.horizontal_pieces[0].quantity, 2);
        assert_close(cut.horizontal_pieces[0].inside_length, 15.75, "horiz_inside");
        assert_close(cut.horizontal_pieces[0].outside_length, 17.25, "horiz_outside");
        assert_close(cut.horizontal_pieces[0].width, 0.75, "horiz_width");

        // Vertical pieces (height axis): inside 11.75, outside 13.25
        assert_eq!(cut.vertical_pieces.len(), 1);
        assert_eq!(cut.vertical_pieces[0].quantity, 2);
        assert_close(cut.vertical_pieces[0].inside_length, 11.75, "vert_inside");
        assert_close(cut.vertical_pieces[0].outside_length, 13.25, "vert_outside");
        assert_close(cut.vertical_pieces[0].width, 0.75, "vert_width");
    }

    #[test]
    fn test_cut_list_inside_outside_relationship() {
        // For any design, outside = inside + 2 × frame_width
        let design = FrameDesign::new(10.0, 14.0);
        let cut = design.get_cut_list();
        let fw = design.frame_material_width;

        for piece in &cut.horizontal_pieces {
            assert_close(piece.outside_length, piece.inside_length + 2.0 * fw, "horiz_relation");
        }
        for piece in &cut.vertical_pieces {
            assert_close(piece.outside_length, piece.inside_length + 2.0 * fw, "vert_relation");
        }
    }

    #[test]
    fn test_cut_list_outside_length_trig_derivation() {
        // Orthogonal test: derive outside length from first principles using 45° miter geometry
        //
        // When frame pieces are cut with 45° miters at each end:
        //   - Each corner forms a 45-45-90 right triangle in cross-section
        //   - One leg of the triangle = frame_material_width (W)
        //   - The other leg = additional length added to outside edge
        //
        // For a 45-45-90 triangle, both legs are equal, so:
        //   additional_length_per_end = W
        //
        // Therefore:
        //   outside_length = inside_length + 2W
        //
        // This can also be derived using trig:
        //   tan(45°) = opposite / adjacent = W / extension
        //   Since tan(45°) = 1, extension = W

        let design = FrameDesign::new(10.0, 14.0);
        let cut = design.get_cut_list();
        let fw = design.frame_material_width;

        // Verify using 45-45-90 triangle identity
        let miter_angle = std::f64::consts::FRAC_PI_4; // 45° in radians
        let extension_per_end = fw / miter_angle.tan(); // Should equal fw since tan(45°) = 1

        for piece in &cut.horizontal_pieces {
            let expected_outside = piece.inside_length + (2.0 * extension_per_end);
            assert_close(piece.outside_length, expected_outside, "horiz_trig_derived");
        }
        for piece in &cut.vertical_pieces {
            let expected_outside = piece.inside_length + (2.0 * extension_per_end);
            assert_close(piece.outside_length, expected_outside, "vert_trig_derived");
        }
    }

    // ========================================================================
    // no_artwork_margin flag
    // ========================================================================

    #[test]
    fn test_no_artwork_margin_mat_opening_equals_artwork() {
        let mut design = FrameDesign::default();
        design.no_artwork_margin = true;
        // Mat opening should equal full artwork size (no overlap subtracted)
        assert_pair(
            design.get_mat_opening_dimensions(),
            (design.artwork_height, design.artwork_width),
            "no_margin_opening",
        );
    }

    // ========================================================================
    // Input constraints (constraints::apply_input_constraints, default limits)
    // ========================================================================

    #[test]
    fn test_validate_symmetrical_mat_enforcement() {
        let mut design = FrameDesign::default();
        design.symmetrical_mat = true;
        design.mat_width_top_bottom = 3.0;
        design.mat_width_sides = 2.0; // different — should be overwritten
        constrain(&mut design);
        assert_close(design.mat_width_sides, 3.0, "symmetrical_enforced");
    }

    #[test]
    fn test_validate_no_artwork_margin_clears_overlap() {
        let mut design = FrameDesign::default();
        design.no_artwork_margin = true;
        design.mat_overlap = 0.5;
        constrain(&mut design);
        assert_close(design.mat_overlap, 0.0, "no_margin_clears_overlap");
    }

    #[test]
    fn test_validate_rabbet_clamped_to_frame() {
        let mut design = FrameDesign::default();
        design.frame_material_width = 0.75;
        design.rabbet_width = 1.5; // exceeds frame width
        design.frame_material_depth = 0.75;
        design.rabbet_depth = 1.5; // exceeds frame depth
        constrain(&mut design);
        // Default policy leaves a 1/8" lip and a 1/8" face (min_lip_width /
        // min_face_depth), not just "fits in the frame"
        assert_close(design.rabbet_width, 0.625, "rabbet_width_clamped");
        assert_close(design.rabbet_depth, 0.625, "rabbet_depth_clamped");
    }

    #[test]
    fn test_validate_minimum_dimensions() {
        let mut design = FrameDesign::default();
        design.frame_material_width = 0.0;
        design.frame_material_depth = 0.0;
        design.rabbet_width = 0.0;
        design.rabbet_depth = 0.0;
        constrain(&mut design);
        // All should be clamped to 1/16"
        assert_close(design.frame_material_width, 0.0625, "min_frame_width");
        assert_close(design.frame_material_depth, 0.0625, "min_frame_depth");
        assert_close(design.rabbet_width, 0.0625, "min_rabbet_width");
        assert_close(design.rabbet_depth, 0.0625, "min_rabbet_depth");
    }

    #[test]
    fn test_validate_mat_overlap_clamped() {
        let mut design = FrameDesign::new(4.0, 6.0);
        design.mat_overlap = 5.0; // way too big for 4×6 artwork
        constrain(&mut design);
        // max_overlap = min(4/2 - 0.125, 6/2 - 0.125) = min(1.875, 2.875) = 1.875
        assert_close(design.mat_overlap, 1.875, "overlap_clamped");
    }

    // ========================================================================
    // Validation warnings
    // ========================================================================

    #[test]
    fn test_warning_material_stack_exceeds_frame_depth() {
        use crate::validation::{validate_design, ValidationConfig};
        let mut design = FrameDesign::default();
        design.frame_material_depth = 0.1; // way too shallow for the stack
        constrain(&mut design); // clamps rabbet_depth ≤ frame_material_depth
        let result = validate_design(&design, &ValidationConfig::default(), false);
        let warnings = result.warnings();
        assert!(
            warnings.iter().any(|w| w.message.contains("exceeds rabbet depth")),
            "expected stack overflow warning, got: {:?}",
            warnings
        );
    }

    #[test]
    fn test_no_warnings_default_design() {
        use crate::validation::{validate_design, ValidationConfig};
        let design = FrameDesign::default();
        let result = validate_design(&design, &ValidationConfig::default(), false);
        assert!(result.warnings().is_empty(), "default should have no warnings, got: {:?}", result.warnings());
    }

    // ========================================================================
    // Interpolation (animation)
    // ========================================================================

    #[test]
    fn test_interpolate_endpoints() {
        let from = FrameDesign::new(8.0, 12.0);
        let to = FrameDesign::new(16.0, 20.0);

        let at_0 = FrameDesign::interpolate(&from, &to, 0.0);
        assert_close(at_0.artwork_height, 8.0, "interp t=0 height");
        assert_close(at_0.artwork_width, 12.0, "interp t=0 width");

        let at_1 = FrameDesign::interpolate(&from, &to, 1.0);
        assert_close(at_1.artwork_height, 16.0, "interp t=1 height");
        assert_close(at_1.artwork_width, 20.0, "interp t=1 width");
    }

    #[test]
    fn test_interpolate_midpoint() {
        let from = FrameDesign::new(8.0, 12.0);
        let to = FrameDesign::new(16.0, 20.0);

        let mid = FrameDesign::interpolate(&from, &to, 0.5);
        assert_close(mid.artwork_height, 12.0, "interp t=0.5 height");
        assert_close(mid.artwork_width, 16.0, "interp t=0.5 width");
        // Mat width should also interpolate (both start at default 2.0)
        assert_close(mid.mat_width_top_bottom, 2.0, "interp t=0.5 mat_width");
    }

    #[test]
    fn test_interpolate_overshoot() {
        // elasticOut produces t > 1.0 for spring overshoot
        let from = FrameDesign::new(8.0, 12.0);
        let to = FrameDesign::new(10.0, 14.0);

        let overshoot = FrameDesign::interpolate(&from, &to, 1.1);
        // At t=1.1: 8 + (10-8)*1.1 = 8 + 2.2 = 10.2
        assert_close(overshoot.artwork_height, 10.2, "interp overshoot height");
        assert_close(overshoot.artwork_width, 14.2, "interp overshoot width");
    }

    // ========================================================================
    // no_artwork_margin — full calculation chain
    // ========================================================================
    //
    // 8×12 artwork, no_artwork_margin=true, asymmetric mat (top/bottom 3", sides 2")
    //
    // input constraints: set mat_overlap → 0
    // mat_opening   = (8, 12)                     (equals artwork, no overlap)
    // visible       = (8 + 2×3, 12 + 2×2)        = (14, 16)
    // frame_inside  = visible                     = (14, 16)
    // frame_outside = (14 + 2×0.75, 16 + 2×0.75) = (15.5, 17.5)
    // matboard_size = (14 + 2×0.375, 16 + 2×0.375) = (14.75, 16.75)

    #[test]
    fn test_no_artwork_margin_with_asymmetric_mat() {
        let mut design = FrameDesign::default();
        design.no_artwork_margin = true;
        design.symmetrical_mat = false;
        design.mat_width_top_bottom = 3.0;
        design.mat_width_sides = 2.0;
        constrain(&mut design);

        assert_pair(design.get_mat_opening_dimensions(), (8.0, 12.0), "no_margin_asym_opening");
        assert_pair(design.get_visible_dimensions(), (14.0, 16.0), "no_margin_asym_visible");
        assert_pair(design.get_frame_outside_dimensions(), (15.5, 17.5), "no_margin_asym_outside");
        assert_pair(design.get_matboard_dimensions(), (14.75, 16.75), "no_margin_asym_matboard");
    }

    #[test]
    fn test_no_artwork_margin_visible_chain_consistency() {
        // Verify the full chain: opening → visible → inside → outside stays consistent
        let mut design = FrameDesign::default();
        design.no_artwork_margin = true;
        constrain(&mut design);

        let (oh, ow) = design.get_mat_opening_dimensions();
        let (vh, vw) = design.get_visible_dimensions();
        let (ih, iw) = design.get_frame_inside_dimensions();
        let (ooh, oow) = design.get_frame_outside_dimensions();

        // opening = artwork exactly
        assert_close(oh, design.artwork_height, "opening == artwork_h");
        assert_close(ow, design.artwork_width, "opening == artwork_w");
        // visible = opening + 2×mat
        assert_close(vh, oh + 2.0 * design.mat_width_top_bottom, "visible = opening + mat");
        assert_close(vw, ow + 2.0 * design.mat_width_sides, "visible_w = opening_w + mat");
        // inside == visible
        assert_close(ih, vh, "inside == visible");
        assert_close(iw, vw, "inside_w == visible_w");
        // outside = inside + 2×frame
        assert_close(ooh, ih + 2.0 * design.frame_material_width, "outside = inside + frame");
        assert_close(oow, iw + 2.0 * design.frame_material_width, "outside_w = inside_w + frame");
    }

    // ========================================================================
    // Zero-value boundary conditions
    // ========================================================================

    #[test]
    fn test_all_zero_material_thicknesses() {
        let mut design = FrameDesign::default();
        design.glazing_thickness = 0.0;
        design.matboard_thickness = 0.0;
        design.artwork_thickness = 0.0;
        design.backing_thickness = 0.0;
        design.assembly_margin = 0.0;
        assert_close(design.get_rabbet_z_depth_required(), 0.0, "all_zero_stack");
    }

    #[test]
    fn test_rabbet_depth_no_mat_excludes_matboard() {
        // When has_mat() = false, matboard_thickness should NOT contribute
        let mut design = FrameDesign::default();
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;
        design.matboard_thickness = 1.0; // large value that should be excluded
        let depth = design.get_rabbet_z_depth_required();
        // Should be glazing + artwork + backing + margin, NOT including matboard
        let expected = design.glazing_thickness + design.artwork_thickness
            + design.backing_thickness + design.assembly_margin;
        assert_close(depth, expected, "no_mat_excludes_matboard");
    }

    #[test]
    fn test_input_constraints_floor_at_minimum() {
        // After the input constraints, zero inputs become the 1/16" minimum
        let mut design = FrameDesign::default();
        design.frame_material_width = 0.0;
        design.rabbet_width = 0.0;
        constrain(&mut design);
        // Calculations should still produce finite, positive results
        let (vh, vw) = design.get_visible_dimensions();
        assert!(vh > 0.0, "visible height should be positive after clamp");
        assert!(vw > 0.0, "visible width should be positive after clamp");
        let (oh, ow) = design.get_frame_outside_dimensions();
        assert!(oh > vh, "outside > visible after clamp");
        assert!(ow > vw, "outside_w > visible_w after clamp");
    }

    // ========================================================================
    // Large dimensions — verify no precision drift
    // ========================================================================

    #[test]
    fn test_large_artwork_calculations() {
        // 100×150" artwork, 4" mat, 0.25" overlap, 2" frame, 0.5" rabbet
        let mut design = FrameDesign::new(100.0, 150.0);
        design.mat_width_top_bottom = 4.0;
        design.mat_width_sides = 4.0;
        design.mat_overlap = 0.25;
        design.frame_material_width = 2.0;
        design.rabbet_width = 0.5;

        // mat_opening = (100 - 0.5, 150 - 0.5)       = (99.5, 149.5)
        // visible     = (99.5 + 8, 149.5 + 8)         = (107.5, 157.5)
        // outside     = (107.5 + 4, 157.5 + 4)         = (111.5, 161.5)
        // matboard    = (107.5 + 1, 157.5 + 1)         = (108.5, 158.5)
        assert_pair(design.get_mat_opening_dimensions(), (99.5, 149.5), "large_opening");
        assert_pair(design.get_visible_dimensions(), (107.5, 157.5), "large_visible");
        assert_pair(design.get_frame_outside_dimensions(), (111.5, 161.5), "large_outside");
        assert_pair(design.get_matboard_dimensions(), (108.5, 158.5), "large_matboard");
    }

    #[test]
    fn test_extreme_aspect_ratio_calculations() {
        // 2×48" panoramic — verify no issues with extreme L:W
        let mut design = FrameDesign::new(2.0, 48.0);
        design.mat_width_top_bottom = 2.0;
        design.mat_width_sides = 2.0;
        design.mat_overlap = 0.125;

        let (vh, vw) = design.get_visible_dimensions();
        // mat_opening = (2 - 0.25, 48 - 0.25)     = (1.75, 47.75)
        // visible     = (1.75 + 4, 47.75 + 4)      = (5.75, 51.75)
        assert_close(vh, 5.75, "panoramic_visible_h");
        assert_close(vw, 51.75, "panoramic_visible_w");
        // Verify outside is always bigger than inside
        let (oh, ow) = design.get_frame_outside_dimensions();
        assert!(oh > vh, "outside_h > visible_h for panoramic");
        assert!(ow > vw, "outside_w > visible_w for panoramic");
    }

    // ========================================================================
    // Interpolation (animation)
    // ========================================================================

    #[test]
    fn test_interpolate_booleans_use_destination() {
        let mut from = FrameDesign::default();
        from.symmetrical_mat = true;
        from.no_artwork_margin = false;

        let mut to = FrameDesign::default();
        to.symmetrical_mat = false;
        to.no_artwork_margin = true;

        // Even at t=0, booleans should use 'to' values
        let result = FrameDesign::interpolate(&from, &to, 0.0);
        assert!(!result.symmetrical_mat, "bool should use destination");
        assert!(result.no_artwork_margin, "bool should use destination");
    }

    // ========================================================================
    // Round-trip integration: parse → calculate → format
    // ========================================================================
    //
    // These tests verify the full pipeline a user would experience:
    // typed input → parsed value → design calculations → formatted output

    #[test]
    fn test_roundtrip_fraction_input_through_calculations() {
        use crate::input_parser::DimensionInput;
        use crate::conversions::format_inches_as_fraction;

        // User types "8 3/4" for artwork height
        let input = DimensionInput::new("8 3/4");
        assert!(input.is_valid());
        assert_close(input.value(), 8.75, "parsed 8 3/4");

        let design = FrameDesign::new(input.value(), 12.0);
        let (visible_h, _) = design.get_visible_dimensions();
        // mat_opening_h = 8.75 - 2×0.125 = 8.5
        // visible_h = 8.5 + 2×2 = 12.5
        assert_close(visible_h, 12.5, "visible from fraction input");

        // Format back — should produce a clean fraction, not a decimal mess
        let formatted = format_inches_as_fraction(visible_h);
        assert_eq!(formatted, "12 1/2\"", "formatted visible should be clean fraction");
    }

    #[test]
    fn test_roundtrip_decimal_input_through_calculations() {
        use crate::input_parser::DimensionInput;
        use crate::conversions::format_value_with_decimal;

        // User types "10.5" for artwork width
        let input = DimensionInput::new("10.5");
        assert!(input.is_valid());

        let design = FrameDesign::new(8.0, input.value());
        let (_, outside_w) = design.get_frame_outside_dimensions();
        // visible_w = (10.5 - 0.25) + 4 = 14.25
        // outside_w = 14.25 + 1.5 = 15.75
        assert_close(outside_w, 15.75, "outside from decimal input");

        // format_value_with_decimal shows "fraction (decimal)" for inches
        let formatted = format_value_with_decimal(outside_w, crate::conversions::Unit::Inches);
        assert!(formatted.contains("15.75"), "should contain decimal value 15.75");
        assert!(formatted.contains("3/4"), "should contain fraction 3/4");
    }

    #[test]
    fn test_roundtrip_mm_input_through_calculations() {
        use crate::conversions::{mm_to_inches, format_value, Unit};

        // User enters 200mm artwork height → convert to inches → calculate → format back as mm
        let artwork_h_inches = mm_to_inches(200.0);
        assert_close(artwork_h_inches, 7.874, "200mm in inches");

        let mut design = FrameDesign::new(artwork_h_inches, mm_to_inches(300.0));
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;

        let (visible_h, _) = design.get_visible_dimensions();
        // No mat: visible = artwork - 2×rabbet = 7.874 - 0.75 = 7.124" ≈ 180.9mm
        assert_close(visible_h, 7.124, "visible_h in inches");
        let formatted = format_value(visible_h, Unit::Millimeters);
        // Should be a reasonable mm value, not garbage
        assert!(formatted.contains("mm"), "mm format should contain 'mm'");
        // 7.124" × 25.4 = 180.95mm → formatted as "181 mm" or "180.9 mm"
        assert!(formatted.contains("180") || formatted.contains("181"),
            "expected ~181mm, got: {}", formatted);
    }

    #[test]
    fn test_roundtrip_tape_measure_format() {
        use crate::conversions::{format_value_tape_measure, Unit};

        // Standard 8×12 default: outside_h = 13.25 = 13 1/4"
        let design = FrameDesign::default();
        let (outside_h, _) = design.get_frame_outside_dimensions();
        assert_close(outside_h, 13.25, "default outside_h");

        let tape = format_value_tape_measure(outside_h, Unit::Inches);
        // Tape measure format: "13-1/4\""
        assert!(tape.contains("13"), "tape should contain whole inches");
        assert!(tape.contains("1/4"), "tape should contain 1/4 fraction");
    }

    // ========================================================================
    // Frame style — sight-size & float (Phase 1)
    // ========================================================================

    #[test]
    fn test_default_frame_style_is_rabbet() {
        let d = FrameDesign::default();
        assert_eq!(d.frame_style, FrameStyle::Rabbet);
        assert_close(d.float_reveal, 0.0, "default float_reveal");
    }

    #[test]
    fn test_lip_over_art_by_style() {
        let mut d = FrameDesign::default();
        d.rabbet_width = 0.375;
        d.frame_style = FrameStyle::Rabbet;
        assert_close(d.lip_over_art(), 0.375, "rabbet lip = rabbet_width");
        d.frame_style = FrameStyle::SightSize;
        assert_close(d.lip_over_art(), 0.0, "sight-size lip = 0");
        d.frame_style = FrameStyle::Float;
        assert_close(d.lip_over_art(), 0.0, "float lip = 0 (phase 1)");
    }

    #[test]
    fn test_sight_size_opening_equals_artwork() {
        let mut d = FrameDesign::new(8.0, 12.0);
        d.mat_width_top_bottom = 0.0;
        d.mat_width_sides = 0.0;
        d.frame_style = FrameStyle::SightSize;
        // Opening equals the artwork exactly — no lip.
        assert_pair(d.get_visible_dimensions(), (8.0, 12.0), "sight-size opening");
    }

    #[test]
    fn test_sight_size_ignores_mat() {
        // Even with mat widths set, a non-rabbet style has no mat: opening = art.
        let mut d = FrameDesign::new(8.0, 12.0);
        d.mat_width_top_bottom = 2.0;
        d.mat_width_sides = 2.0;
        d.frame_style = FrameStyle::SightSize;
        assert!(!d.has_mat(), "sight-size has no mat");
        assert_pair(d.get_visible_dimensions(), (8.0, 12.0), "opening ignores mat");
    }

    #[test]
    fn test_rabbet_style_no_mat_unchanged() {
        // Rabbet must reproduce the historical no-mat calculation exactly.
        let mut d = FrameDesign::new(8.0, 12.0);
        d.mat_width_top_bottom = 0.0;
        d.mat_width_sides = 0.0;
        d.rabbet_width = 0.375;
        // 8 - 0.75 = 7.25, 12 - 0.75 = 11.25
        assert_pair(d.get_visible_dimensions(), (7.25, 11.25), "rabbet opening unchanged");
    }

    #[test]
    fn test_float_phase1_behaves_like_sight_size() {
        let mut d = FrameDesign::new(10.0, 10.0);
        d.mat_width_top_bottom = 0.0;
        d.mat_width_sides = 0.0;
        d.frame_style = FrameStyle::Float;
        d.float_reveal = 0.25; // stored, but inert in phase 1
        assert_pair(d.get_visible_dimensions(), (10.0, 10.0), "float opening = art (phase 1)");
    }

    #[test]
    fn test_input_constraints_clamp_negative_float_reveal() {
        let mut d = FrameDesign::default();
        d.float_reveal = -1.0;
        constrain(&mut d);
        assert_close(d.float_reveal, 0.0, "negative reveal clamped");
    }

    #[test]
    fn test_frame_style_serde_snake_case() {
        let mut d = FrameDesign::default();
        d.frame_style = FrameStyle::SightSize;
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains("\"frame_style\":\"sight_size\""),
            "serializes snake_case, got: {}", json);
        let back: FrameDesign = serde_json::from_str(&json).unwrap();
        assert_eq!(back.frame_style, FrameStyle::SightSize);
    }

    #[test]
    fn test_old_json_without_frame_style_defaults_rabbet() {
        // JSON predating the field must load with frame_style = Rabbet.
        let json = r#"{"artwork_width": 14.0, "artwork_height": 11.0}"#;
        let d: FrameDesign = serde_json::from_str(json).unwrap();
        assert_eq!(d.frame_style, FrameStyle::Rabbet);
        assert_close(d.float_reveal, 0.0, "float_reveal defaulted");
    }

    #[test]
    fn test_interpolate_float_reveal_and_style() {
        let mut from = FrameDesign::new(8.0, 12.0);
        from.frame_style = FrameStyle::Rabbet;
        from.float_reveal = 0.0;
        let mut to = FrameDesign::new(8.0, 12.0);
        to.frame_style = FrameStyle::Float;
        to.float_reveal = 0.5;
        let mid = FrameDesign::interpolate(&from, &to, 0.5);
        assert_close(mid.float_reveal, 0.25, "reveal lerps");
        assert_eq!(mid.frame_style, FrameStyle::Float, "style uses destination");
    }

    // ========================================================================
    // Fitted component cut size (XY assembly clearance)
    // ========================================================================

    #[test]
    fn test_fitted_components_default() {
        // Default: matboard (rabbet opening) = 12.5 × 16.5, assembly_margin 1/16".
        // Fitted = opening − 2×(1/16") = 12.375 × 16.375.
        let d = FrameDesign::default();
        assert_pair(d.get_matboard_dimensions(), (12.5, 16.5), "rabbet opening (exact)");
        assert_pair(d.get_fitted_component_dimensions(), (12.375, 16.375), "fitted cut");
    }

    #[test]
    fn test_fitted_equals_exact_when_margin_zero() {
        let mut d = FrameDesign::default();
        d.assembly_margin = 0.0;
        assert_pair(d.get_fitted_component_dimensions(), d.get_matboard_dimensions(),
            "no margin → fitted equals exact");
    }

    #[test]
    fn test_xy_assembly_margin_capped_at_rabbet_width() {
        let mut d = FrameDesign::default();
        d.rabbet_width = 0.25;
        d.assembly_margin = 1.0; // absurdly large; must cap at rabbet_width
        assert_close(d.xy_assembly_margin(), 0.25, "capped at rabbet_width");
        let (fh, fw) = d.get_fitted_component_dimensions();
        assert!(fh >= 0.0 && fw >= 0.0, "fitted never negative");
    }

    // ========================================================================
    // Sight-size components & depth stack
    // ========================================================================
    //
    // 8×10 sight-size, 3/8" rabbet, 1/16" assembly margin (mat widths left set):
    // opening       = art                              = (8, 10)
    // rabbet seat   = art + 2×0.375                    = (8.75, 10.75)
    // fitted cut    = seat − 2×0.0625                  = (8.625, 10.625)
    // z stack       = glazing + art + backing + margin (no matboard)

    fn sight_size_8x10() -> FrameDesign {
        FrameDesign {
            frame_style: FrameStyle::SightSize,
            rabbet_width: 0.375,
            assembly_margin: 0.0625,
            glazing_thickness: 0.093,
            matboard_thickness: 0.055,
            artwork_thickness: 0.008,
            backing_thickness: 0.125,
            ..FrameDesign::new(8.0, 10.0)
        }
    }

    #[test]
    fn test_sight_size_glazing_and_backing_seat_under_lip() {
        let d = sight_size_8x10();
        assert_pair(d.get_visible_dimensions(), (8.0, 10.0), "opening = art");
        assert_pair(d.get_matboard_dimensions(), (8.75, 10.75), "seat = art + 2×rabbet");
        assert_pair(d.get_fitted_component_dimensions(), (8.625, 10.625),
            "cut = seat − 2×margin");
    }

    #[test]
    fn test_sight_size_depth_stack_excludes_matboard() {
        let d = sight_size_8x10();
        assert!(d.mat_width_top_bottom > 0.0, "test setup: mat widths still set");
        // 0.093 + 0.008 + 0.125 + 0.0625 = 0.2885 (the 0.055 matboard is ignored)
        assert_close(d.get_rabbet_z_depth_required(), 0.2885, "sight-size stack");
    }

    #[test]
    fn test_total_wood_length_with_preset_margins() {
        // Both platforms: blade kerf + 1/16" error margin per piece (presets.json)
        let d = FrameDesign::default();
        let p = presets::get_defaults();
        // perimeter 61.0 + 4 × (0.125 + 0.0625) = 61.75
        assert_close(d.get_total_wood_length(p.blade_width, p.wood_error_margin), 61.75,
            "total wood with preset margins");
    }
}
