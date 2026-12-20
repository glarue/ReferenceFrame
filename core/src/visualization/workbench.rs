//! Small, self-contained checklist illustrations. Rail thickness is exaggerated
//! for legibility. The panel aspect ratio and window position use fitted sizes.
use super::wood::{num, WoodLod, WoodRender};
use super::{generate_presentation, PresentationOptions};
use crate::frame::FrameDesign;
use crate::presets::get_mat_colors;
use std::collections::BTreeMap;
use std::fmt::Write;

fn icon(body: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 72 72">{body}</svg>"#)
}

fn rails(wood: &WoodRender, square: bool, vertical: bool) -> String {
    // Each transformation places a long edge, with the short edge 12 units inward.
    let mut body = String::new();
    let placements: &[(&str, usize)] = if square {
        &[
            ("translate(3 7)", 0),
            ("translate(3 23)", 1),
            ("translate(3 39)", 2),
            ("translate(3 55)", 3),
        ]
    } else if vertical {
        &[
            ("translate(19 69) rotate(-90)", 3),
            ("translate(53 3) rotate(90)", 1),
        ]
    } else {
        &[("translate(3 19)", 0), ("translate(69 53) rotate(180)", 2)]
    };
    for (transform, side) in placements {
        let _ = write!(body, r#"<g transform="{transform}">"#);
        wood.thumbnail_rail(&mut body, *side, 66., if square { 10. } else { 12. });
        body.push_str("</g>");
    }
    icon(&body)
}

fn panels(design: &FrameDesign, mat_key: Option<&str>, art: &mut BTreeMap<&'static str, String>) {
    let (height, width) = design.get_fitted_component_dimensions();
    if !(height > 0. && width > 0.) {
        return;
    }
    let scale = 62. / height.max(width);
    let (w, h) = (width * scale, height * scale);
    let (x, y) = ((72. - w) / 2., (70. - h) / 2.);
    let face = format!("M{} {}h{}v{}h-{}Z", num(x), num(y), num(w), num(h), num(w));
    let panel = |fill: &str, edge: &str, hole: &str, finish: &str| {
        icon(&format!(
            r#"<path d="M{} {}h{}v-{}l2 2v{}h-{}Z" fill="{edge}"/><path d="{face}{hole}" fill="{fill}" fill-rule="evenodd" stroke="{edge}" stroke-width=".85"/>{finish}"#,
            num(x),
            num(y + h),
            num(w),
            num(h),
            num(h),
            num(w)
        ))
    };
    if design.glazing_thickness > 0. {
        let glint = format!(
            r##"<path d="M{} {}L{} {}M{} {}L{} {}" stroke="#fff" stroke-width="2" opacity=".95"/>"##,
            num(x + w * 0.08),
            num(y + h * 0.73),
            num(x + w * 0.73),
            num(y + h * 0.08),
            num(x + w * 0.08),
            num(y + h * 0.89),
            num(x + w * 0.89),
            num(y + h * 0.08)
        );
        art.insert("glazing", panel("#CCE4EB", "#779FAC", "", &glint));
    }
    if design.backing_thickness > 0. {
        art.insert("backing", panel("#B59A7E", "#795E47", "", ""));
    }
    if design.has_mat() {
        let mat = get_mat_colors().get(mat_key);
        let outer = panel(&mat.hex, "#A3987F", "", "");
        let cuts = design.mat_cuts();
        let (left, top, right, bottom) = (
            num(x + cuts.sides * scale),
            num(y + cuts.top * scale),
            num(x + w - cuts.sides * scale),
            num(y + h - cuts.bottom * scale),
        );
        let hole = format!("M{left} {top}H{right}V{bottom}H{left}Z");
        let bevel = format!(
            r##"<path d="M{left} {bottom}V{top}H{right}" fill="none" stroke="#928775" stroke-width="1.5"/><path d="M{left} {bottom}H{right}V{top}" fill="none" stroke="{}" stroke-width="1.5"/>"##,
            mat.core
        );
        art.insert("matOuter", outer);
        art.insert("matWindow", panel(&mat.hex, "#A3987F", &hole, &bevel));
    }
}

/// Render once on entering Workbench. Photos and arbitrary assets are excluded.
/// Keys match the checklist rows. Only the parts required for this job are drawn.
pub fn workbench_art_json(
    design: &FrameDesign,
    wood: &WoodRender,
    mat_key: Option<&str>,
) -> String {
    let mut art = BTreeMap::new();
    let (height, width) = design.get_frame_outside_dimensions();
    if height == width {
        art.insert("square", rails(wood, true, false));
    } else {
        art.insert("horizontal", rails(wood, false, false));
        art.insert("vertical", rails(wood, false, true));
    }
    panels(design, mat_key, &mut art);
    // Grain detail belongs on the individual rails. Use the preview's flat
    // animation mode for the few pixels of moulding in the assembled view.
    let options = PresentationOptions {
        canvas_width: 84.,
        canvas_height: 72.,
        margin: 3.,
        wood: Some(WoodRender {
            lod: WoodLod::Flat,
            ..wood.clone()
        }),
        mat_color: mat_key.map(str::to_owned),
        frame_color: None,
        photo: None,
        background: None,
    };
    art.insert("frame", generate_presentation(design, &options).svg);
    serde_json::to_string(&art).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draw(d: &FrameDesign) -> BTreeMap<String, String> {
        let wood = serde_json::from_str(r#"{"species":"red_oak"}"#).unwrap();
        serde_json::from_str(&workbench_art_json(d, &wood, None)).unwrap()
    }
    #[test]
    fn only_required_parts_and_no_embedded_images() {
        let mut d = FrameDesign::default();
        let a = draw(&d);
        assert_eq!(a.len(), 7);
        for svg in a.values() {
            assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
            assert!(!svg.contains("<image") && !svg.contains("NaN"));
        }
        assert_eq!(a["horizontal"].matches("<clipPath").count(), 2);
        assert!(a["vertical"].contains("rotate(-90)"));
        d.artwork_width = d.artwork_height;
        d.glazing_thickness = 0.;
        d.backing_thickness = 0.;
        d.mat_width_top_bottom = 0.;
        d.mat_width_sides = 0.;
        let square = draw(&d);
        assert_eq!(square.len(), 2);
        assert_eq!(square["square"].matches("<clipPath").count(), 4);
        d.artwork_width += 0.00001;
        assert!(draw(&d).contains_key("vertical"));
    }
    #[test]
    fn bottom_weight_moves_the_window_only() {
        let mut d = FrameDesign::default();
        let a = draw(&d);
        d.mat_bottom_weight = 0.5;
        let b = draw(&d);
        assert_eq!(a["matOuter"], b["matOuter"]);
        assert_eq!(a["horizontal"], b["horizontal"]);
        assert_ne!(a["matWindow"], b["matWindow"]);
        assert_ne!(a["frame"], b["frame"]);
    }
}
