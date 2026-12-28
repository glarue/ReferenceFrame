//! Shareable URL encoding/decoding for frame designs.
//!
//! A design is packed into a compact fixed-point binary payload, base64-encoded
//! (URL-safe, no padding), and carried in the `?d=` query parameter. The v0
//! layout was originally ported from the Python `shareable_url.py`; formats v1
//! through v4 extend it (see "Format versioning" below), and every format still
//! decodes.

use serde::{Deserialize, Serialize};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use crate::frame::{FrameDesign, FrameStyle};

/// Parameters for shareable URL encoding
///
/// `mat_width` is the top/bottom mat border; `mat_width_sides` is the left/right
/// border. The fields added in format v1 (`mat_width_sides`, `mat_overlap`,
/// `assembly_margin`) and v2 (`frame_style`, `float_reveal`) carry
/// `#[serde(default)]` so JSON produced before they existed still deserializes.
/// Note that a missing JSON field defaults to zero (rabbet for `frame_style`),
/// unlike decoding an older *URL*, which fills the v1 fields from
/// `DEFAULT_MAT_OVERLAP` / `DEFAULT_ASSEMBLY_MARGIN` and mirrors `mat_width`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShareableParams {
    pub artwork_height: f64,
    pub artwork_width: f64,
    pub mat_width: f64, // top/bottom mat border (single value in format v0)
    #[serde(default)]
    pub mat_width_sides: f64, // left/right mat border (format v1)
    #[serde(default)]
    pub mat_overlap: f64, // format v1
    pub frame_width: f64,
    pub frame_depth: f64,
    pub glazing_thickness: f64,
    pub matboard_thickness: f64,
    pub artwork_thickness: f64,
    pub backing_thickness: f64,
    #[serde(default)]
    pub assembly_margin: f64, // format v1
    pub rabbet_width: f64,  // Horizontal lip overlap
    pub rabbet_depth: f64,  // Z-axis cutout depth
    pub blade_width: f64,
    pub include_mat: bool,
    pub unit_mm: bool,
    #[serde(default)]
    pub frame_style: FrameStyle, // format v2 (packed into reserved flag bits 3-2)
    #[serde(default)]
    pub float_reveal: f64, // format v2 (appended uint16)
    #[serde(default)]
    pub mat_bottom_weight: f64, // v3, absent when top and bottom match
    #[serde(default)]
    pub mat_right_weight: f64, // v4, absent unless left and right differ
}

impl ShareableParams {
    /// Share parameters for a design — the one design → link mapping both
    /// platforms use.
    ///
    /// `include_mat` is [`FrameDesign::has_mat`] (false for sight-size/float
    /// and for zero borders). Without a mat, the mat borders and overlap are
    /// sent as zero, so a link never carries an inactive mat; everything
    /// else, `float_reveal` included, is copied from the design as-is.
    /// `blade_width` (the saw kerf, a setting rather than a design field) and
    /// `unit_mm` (the display unit the link opens in) come from the caller.
    pub fn from_design(design: &FrameDesign, blade_width: f64, unit_mm: bool) -> Self {
        let include_mat = design.has_mat();
        let (mat_width, mat_width_sides, mat_overlap) = if include_mat {
            (design.mat_width_top_bottom, design.mat_width_sides, design.mat_overlap)
        } else {
            (0.0, 0.0, 0.0)
        };
        Self {
            artwork_height: design.artwork_height,
            artwork_width: design.artwork_width,
            mat_width,
            mat_width_sides,
            mat_overlap,
            frame_width: design.frame_material_width,
            frame_depth: design.frame_material_depth,
            glazing_thickness: design.glazing_thickness,
            matboard_thickness: design.matboard_thickness,
            artwork_thickness: design.artwork_thickness,
            backing_thickness: design.backing_thickness,
            assembly_margin: design.assembly_margin,
            rabbet_width: design.rabbet_width,
            rabbet_depth: design.rabbet_depth,
            blade_width,
            include_mat,
            unit_mm,
            frame_style: design.frame_style,
            float_reveal: design.float_reveal,
            mat_bottom_weight: design.mat_shift(),
            mat_right_weight: design.mat_side_shift(),
        }
    }

    /// The design a link describes (inverse of [`from_design`](Self::from_design)).
    ///
    /// Mat borders and overlap are kept only when `include_mat` is set (as
    /// [`from_design`](Self::from_design) writes them; also how the web
    /// renders an unchecked "Include mat").
    /// `symmetrical_mat` is inferred (borders within 0.001" count as
    /// symmetric, as the web's link loader decides), and `no_artwork_margin`,
    /// which links don't carry, stays false. `blade_width` and `unit_mm` are
    /// settings, not design fields — read them from `self`.
    pub fn to_design(&self) -> FrameDesign {
        let (mat_tb, mat_sides, mat_overlap) = if self.include_mat {
            (self.mat_width, self.mat_width_sides, self.mat_overlap)
        } else {
            (0.0, 0.0, 0.0)
        };
        FrameDesign {
            artwork_height: self.artwork_height,
            artwork_width: self.artwork_width,
            mat_width_top_bottom: mat_tb,
            mat_bottom_weight: if self.include_mat { self.mat_bottom_weight } else { 0.0 },
            mat_right_weight: if self.include_mat { self.mat_right_weight } else { 0.0 },
            mat_width_sides: mat_sides,
            mat_overlap,
            rabbet_width: self.rabbet_width,
            rabbet_depth: self.rabbet_depth,
            frame_material_width: self.frame_width,
            frame_material_depth: self.frame_depth,
            glazing_thickness: self.glazing_thickness,
            matboard_thickness: self.matboard_thickness,
            artwork_thickness: self.artwork_thickness,
            backing_thickness: self.backing_thickness,
            assembly_margin: self.assembly_margin,
            symmetrical_mat: (mat_tb - mat_sides).abs() <= 0.001
                && self.mat_bottom_weight == 0.0
                && self.mat_right_weight == 0.0,
            no_artwork_margin: false,
            frame_style: self.frame_style,
            float_reveal: self.float_reveal,
        }
    }
}

/// Defaults applied to the format-v1 fields when decoding an older (v0) URL
/// that never carried them. These match the app's factory defaults so a shared
/// v0 link resolves to the same design it did before v1 existed.
const DEFAULT_MAT_OVERLAP: f64 = 0.125;
const DEFAULT_ASSEMBLY_MARGIN: f64 = 0.0625;

/// Error type for URL decoding failures
#[derive(Debug)]
pub enum DecodeError {
    InvalidUrl,
    InvalidBase64,
    TruncatedData,
    /// Format version (top 3 bits of the flags byte) is not one this decoder
    /// understands, or disagrees with the version implied by the payload length
    /// (e.g. version-1 bits on a 30-byte v0 payload)
    UnsupportedVersion(u8),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::InvalidUrl => write!(f, "Invalid URL format"),
            DecodeError::InvalidBase64 => write!(f, "Invalid base64 encoding"),
            DecodeError::TruncatedData => write!(f, "Truncated data (expected 28, 30, 37, 39, 42, or 45 bytes)"),
            DecodeError::UnsupportedVersion(v) => {
                write!(f, "Unsupported format version {} (decoder supports version {})", v, FORMAT_VERSION)
            }
        }
    }
}

impl std::error::Error for DecodeError {}

// ============================================================================
// Format versioning
// ============================================================================
//
// The flags byte (byte 29 for v1 and later) is laid out as:
//
//     bit 7..5: format version (2 for centered mats, 3 or 4 for uneven ones)
//     bit 4:    reserved (must be 0)
//     bit 3..2: frame_style (0 = rabbet, 1 = sight-size, 2 = float; format v2)
//     bit 1:    unit_mm
//     bit 0:    include_mat
//
// Version 0 covers the 30-byte format and the legacy 28-byte format
// (distinguished by payload length); version 1 adds 7 trailing bytes for
// mat_width_sides, mat_overlap, and assembly_margin (37 bytes total); version 2
// appends float_reveal (uint16 → 39 bytes total) and stores frame_style in the
// previously-reserved flag bits 3..2. All URLs generated before versioning have
// zero in the top bits, so they decode as version 0 / rabbet. The decoder reads
// v0 through v4. Version 3 adds a uint24 bottom weight to v2. Version 4 adds
// signed int24 bottom and right weights to v2 instead, for a larger top or for
// sides that differ. Payload length implies the version (28/30 → v0, 37 → v1,
// 39 → v2, 42 → v3, 45 → v4) and is cross-checked against the version bits so a mismatched/future payload can't be misparsed.

/// Current binary format version (stored in the top 3 bits of the flags byte)
const FORMAT_VERSION: u8 = 4;

/// Byte length of a version-1 payload (30-byte v0 layout + 7 appended bytes)
const V1_LEN: usize = 37;

/// Byte length of a version-2 payload (37-byte v1 layout + float_reveal uint16)
const V2_LEN: usize = 39;
const V3_LEN: usize = 42;
const V4_LEN: usize = 45;

/// Bit position of the version within the flags byte
const VERSION_SHIFT: u8 = 5;

// Field ranges: values are stored as fixed-point ×10000, rounded to nearest.
//   uint24 fields max: 0xFFFFFF / 10000 = 1677.7215"
//   uint16 fields max: 0xFFFF / 10000 = 6.5535"
// Out-of-range values are clamped on encode (never silently wrapped).
const MAX_UINT24: f64 = 0xFF_FFFF as f64;
const MAX_INT24: f64 = 0x7F_FFFF as f64;
const MAX_UINT16: f64 = 0xFFFF as f64;

/// Pack a value as big-endian uint24 (3 bytes), clamped to [0, 1677.7215]
fn pack_uint24(val: f64) -> [u8; 3] {
    // Round (not truncate): 1.13 × 10000 = 11299.999… must store 11300
    let v = (val * 10000.0).round().clamp(0.0, MAX_UINT24) as u32;
    [
        ((v >> 16) & 0xFF) as u8,
        ((v >> 8) & 0xFF) as u8,
        (v & 0xFF) as u8,
    ]
}

/// Unpack a big-endian uint24 (3 bytes) to f64
fn unpack_uint24(bytes: &[u8]) -> f64 {
    let v = ((bytes[0] as u32) << 16) | ((bytes[1] as u32) << 8) | (bytes[2] as u32);
    v as f64 / 10000.0
}

/// Pack a value as big-endian two's complement int24 (3 bytes), clamped to
/// ±838.8607
fn pack_int24(val: f64) -> [u8; 3] {
    let v = (val * 10000.0).round().clamp(-MAX_INT24, MAX_INT24) as i32;
    let [_, a, b, c] = v.to_be_bytes();
    [a, b, c]
}

/// Unpack a big-endian two's complement int24 (3 bytes) to f64
fn unpack_int24(bytes: &[u8]) -> f64 {
    // Load into the top three bytes, then shift down to extend the sign.
    let v = i32::from_be_bytes([bytes[0], bytes[1], bytes[2], 0]) >> 8;
    v as f64 / 10000.0
}

/// Pack a value as big-endian uint16 (2 bytes), clamped to [0, 6.5535]
fn pack_uint16(val: f64) -> [u8; 2] {
    let v = (val * 10000.0).round().clamp(0.0, MAX_UINT16) as u16;
    [
        ((v >> 8) & 0xFF) as u8,
        (v & 0xFF) as u8,
    ]
}

/// Unpack a big-endian uint16 (2 bytes) to f64
fn unpack_uint16(bytes: &[u8]) -> f64 {
    let v = ((bytes[0] as u16) << 8) | (bytes[1] as u16);
    v as f64 / 10000.0
}

/// Map a frame style to its 2-bit code for the flags byte (format v2).
fn frame_style_to_bits(style: FrameStyle) -> u8 {
    match style {
        FrameStyle::Rabbet => 0,
        FrameStyle::SightSize => 1,
        FrameStyle::Float => 2,
    }
}

/// Decode a frame style from flag bits 3..2 (0 / absent → rabbet).
fn frame_style_from_bits(bits: u8) -> FrameStyle {
    match bits & 0x03 {
        1 => FrameStyle::SightSize,
        2 => FrameStyle::Float,
        _ => FrameStyle::Rabbet,
    }
}

/// Generate a compact shareable URL encoding all frame settings
///
/// Binary format version 2 (39 bytes → ~52 chars base64):
///     5 × uint24: h, w, mw (top/bottom), fw, fd (×10000, max 1677.7215")
///     7 × uint16: gt, mt, at, bt, rw, rd, bw (×10000, max 6.5535")
///     1 × byte:   flags (bit 0 = mat, bit 1 = unit_mm, bits 3-2 = frame_style,
///                        bits 5-7 = format version)
///     1 × uint24: mat_width_sides (left/right)
///     2 × uint16: mat_overlap, assembly_margin
///     1 × uint16: float_reveal
/// Version 3 adds a larger bottom border as a uint24 (42 bytes total). Version 4
/// adds signed int24 bottom and right weights to version 2 (45 bytes total).
///
/// The first 30 bytes retain the v0 layout, with version bits in the flags.
/// Versions 1 and 2 append 7 and 2 bytes, then version 3 or 4 appends 3 or 6.
/// Measurements use inches and clamp at the representable limits.
pub fn generate_shareable_url(params: &ShareableParams) -> String {
    // Use the oldest format that fits, so older clients still read those designs
    // and their QR codes stay stable. Compare what will be stored, not noise.
    let stored = |v: f64| if params.include_mat { (v * 10000.0).round() } else { 0.0 };
    let (bottom, right) = (stored(params.mat_bottom_weight), stored(params.mat_right_weight));
    let version = if right != 0.0 || bottom < 0.0 {
        FORMAT_VERSION
    } else if bottom > 0.0 {
        3
    } else {
        2
    };
    let mut packed = Vec::with_capacity(V4_LEN);

    // uint24 fields: h, w, mw (top/bottom), fw, fd (15 bytes total)
    packed.extend_from_slice(&pack_uint24(params.artwork_height));
    packed.extend_from_slice(&pack_uint24(params.artwork_width));
    packed.extend_from_slice(&pack_uint24(params.mat_width));
    packed.extend_from_slice(&pack_uint24(params.frame_width));
    packed.extend_from_slice(&pack_uint24(params.frame_depth));

    // uint16 fields: gt, mt, at, bt, rw, rd, bw (14 bytes total)
    packed.extend_from_slice(&pack_uint16(params.glazing_thickness));
    packed.extend_from_slice(&pack_uint16(params.matboard_thickness));
    packed.extend_from_slice(&pack_uint16(params.artwork_thickness));
    packed.extend_from_slice(&pack_uint16(params.backing_thickness));
    packed.extend_from_slice(&pack_uint16(params.rabbet_width));
    packed.extend_from_slice(&pack_uint16(params.rabbet_depth));
    packed.extend_from_slice(&pack_uint16(params.blade_width));

    // Flags byte (1 byte total): flag bits, frame_style (bits 3-2), and version
    // in the top 3 bits.
    let flags = (params.include_mat as u8)
        | ((params.unit_mm as u8) << 1)
        | (frame_style_to_bits(params.frame_style) << 2)
        | (version << VERSION_SHIFT);
    packed.push(flags);

    // Version-1 appended fields (7 bytes total).
    packed.extend_from_slice(&pack_uint24(params.mat_width_sides));
    packed.extend_from_slice(&pack_uint16(params.mat_overlap));
    packed.extend_from_slice(&pack_uint16(params.assembly_margin));

    // Version-2 appended field (2 bytes).
    packed.extend_from_slice(&pack_uint16(params.float_reveal));
    match version {
        3 => packed.extend_from_slice(&pack_uint24(params.mat_bottom_weight)),
        FORMAT_VERSION => {
            packed.extend_from_slice(&pack_int24(params.mat_bottom_weight));
            packed.extend_from_slice(&pack_int24(params.mat_right_weight));
        }
        _ => {}
    }

    // Base64 encode (URL-safe, no padding). Returns just the encoded string;
    // the caller builds the full URL based on their deployment location.
    URL_SAFE_NO_PAD.encode(&packed)
}

/// Decode a shareable URL back to parameters.
///
/// Everything after `?d=` is the payload (see [`decode_payload`]).
pub fn decode_shareable_url(url: &str) -> Result<ShareableParams, DecodeError> {
    let b64 = url
        .split("?d=")
        .nth(1)
        .ok_or(DecodeError::InvalidUrl)?;
    decode_payload(b64)
}

/// Decode a bare payload — the `d` query value, as produced by
/// [`generate_shareable_url`] — back to parameters.
pub fn decode_payload(b64: &str) -> Result<ShareableParams, DecodeError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(b64)
        .map_err(|_| DecodeError::InvalidBase64)?;

    // Payload length selects the format: 28/30 = v0 (flags is the last byte),
    // 37 = v1, 39 = v2, 42 = v3 and 45 = v4 (the 30-byte v0 layout with appended bytes;
    // flags at index 29).
    let flags = match bytes.len() {
        28 => bytes[27],
        30 => bytes[29],
        V1_LEN | V2_LEN | V3_LEN | V4_LEN => bytes[29],
        _ => return Err(DecodeError::TruncatedData),
    };

    // Shared prefix: uint24 fields (15 bytes) then the first four uint16 fields.
    let artwork_height = unpack_uint24(&bytes[0..3]);
    let artwork_width = unpack_uint24(&bytes[3..6]);
    let mat_width = unpack_uint24(&bytes[6..9]);
    let frame_width = unpack_uint24(&bytes[9..12]);
    let frame_depth = unpack_uint24(&bytes[12..15]);
    let glazing_thickness = unpack_uint16(&bytes[15..17]);
    let matboard_thickness = unpack_uint16(&bytes[17..19]);
    let artwork_thickness = unpack_uint16(&bytes[19..21]);
    let backing_thickness = unpack_uint16(&bytes[21..23]);

    // rabbet/blade and the v1+ fields depend on the format.
    let (rabbet_width, rabbet_depth, blade_width, mat_width_sides, mat_overlap, assembly_margin) =
        match bytes.len() {
            28 => {
                // Legacy v0: no rabbet_width (square rabbet), no v1 fields.
                let rd = unpack_uint16(&bytes[23..25]);
                let bw = unpack_uint16(&bytes[25..27]);
                (rd, rd, bw, mat_width, DEFAULT_MAT_OVERLAP, DEFAULT_ASSEMBLY_MARGIN)
            }
            30 => {
                // v0: rabbet_width present; v1 fields fall back to defaults and
                // mat_width_sides mirrors mat_width (symmetric borders).
                let rw = unpack_uint16(&bytes[23..25]);
                let rd = unpack_uint16(&bytes[25..27]);
                let bw = unpack_uint16(&bytes[27..29]);
                (rw, rd, bw, mat_width, DEFAULT_MAT_OVERLAP, DEFAULT_ASSEMBLY_MARGIN)
            }
            _ => {
                // v1 through v4: appended mat_width_sides (uint24) + mat_overlap +
                // assembly_margin (uint16), after the flags byte at index 29
                // (v2's trailing float_reveal is read below).
                let rw = unpack_uint16(&bytes[23..25]);
                let rd = unpack_uint16(&bytes[25..27]);
                let bw = unpack_uint16(&bytes[27..29]);
                let mws = unpack_uint24(&bytes[30..33]);
                let mo = unpack_uint16(&bytes[33..35]);
                let am = unpack_uint16(&bytes[35..37]);
                (rw, rd, bw, mws, mo, am)
            }
        };

    // Format v2 appends float_reveal (uint16) and stores frame_style in the
    // flag bits; older formats have zero there → rabbet / zero reveal.
    let frame_style = frame_style_from_bits(flags >> 2);
    let float_reveal = if bytes.len() >= V2_LEN {
        unpack_uint16(&bytes[37..39])
    } else {
        0.0
    };

    // The version bits must match the version implied by the payload length,
    // so a corrupt or future payload is rejected rather than misparsed.
    let version = flags >> VERSION_SHIFT;
    let expected_version = match bytes.len() {
        V4_LEN => FORMAT_VERSION,
        V3_LEN => 3,
        V2_LEN => 2,
        V1_LEN => 1,
        _ => 0,
    };
    if version != expected_version {
        return Err(DecodeError::UnsupportedVersion(version));
    }

    let (mat_bottom_weight, mat_right_weight) = match bytes.len() {
        V3_LEN => (unpack_uint24(&bytes[39..42]), 0.0),
        V4_LEN => (unpack_int24(&bytes[39..42]), unpack_int24(&bytes[42..45])),
        _ => (0.0, 0.0),
    };

    let include_mat = (flags & 0x01) != 0;
    let unit_mm = (flags & 0x02) != 0;

    Ok(ShareableParams {
        artwork_height,
        artwork_width,
        mat_width,
        mat_width_sides,
        mat_overlap,
        frame_width,
        frame_depth,
        glazing_thickness,
        matboard_thickness,
        artwork_thickness,
        backing_thickness,
        assembly_margin,
        rabbet_width,
        rabbet_depth,
        blade_width,
        include_mat,
        unit_mm,
        frame_style,
        float_reveal,
        mat_bottom_weight,
        mat_right_weight,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn use_the_oldest_format_that_can_carry_the_borders() {
        for (bottom, right, len) in [
            (0.0, 0.0, V2_LEN),
            (1e-12, 1e-12, V2_LEN), // mm conversion noise
            (0.375, 0.0, V3_LEN),
            (-0.375, 0.0, V4_LEN),
            (0.0, 0.25, V4_LEN),
            (0.5, -1.25, V4_LEN),
        ] {
            let d = FrameDesign {
                mat_bottom_weight: bottom,
                mat_right_weight: right,
                symmetrical_mat: false,
                ..FrameDesign::default()
            };
            let payload = generate_shareable_url(&ShareableParams::from_design(&d, 0.125, false));
            assert_eq!(URL_SAFE_NO_PAD.decode(&payload).unwrap().len(), len);
            let back = decode_payload(&payload).unwrap().to_design();
            assert!((back.mat_bottom_weight - bottom).abs() < 1e-9);
            assert!((back.mat_right_weight - right).abs() < 1e-9);
            assert_eq!(back.symmetrical_mat, len == V2_LEN);
        }
    }

    #[test]
    fn version_four_bits_must_match_the_length() {
        let d = FrameDesign { mat_right_weight: 0.25, ..FrameDesign::default() };
        let payload = generate_shareable_url(&ShareableParams::from_design(&d, 0.125, false));
        let mut bytes = URL_SAFE_NO_PAD.decode(&payload).unwrap();
        bytes.pop();
        assert!(decode_payload(&URL_SAFE_NO_PAD.encode(&bytes)).is_err());
        bytes.push(0);
        bytes[29] = (bytes[29] & 0x1f) | (3 << VERSION_SHIFT);
        assert!(matches!(
            decode_payload(&URL_SAFE_NO_PAD.encode(&bytes)),
            Err(DecodeError::UnsupportedVersion(3))
        ));
    }

    #[test]
    fn only_weighted_mats_need_version_three() {
        let mut d = FrameDesign::default();
        for shift in [0.0, 0.375, 7.25] {
            d.mat_width_top_bottom = 8.0;
            d.mat_bottom_weight = shift;
            let payload = generate_shareable_url(&ShareableParams::from_design(&d, 0.125, true));
            let mut bytes = URL_SAFE_NO_PAD.decode(&payload).unwrap();
            assert_eq!(bytes.len(), if shift == 0.0 { V2_LEN } else { V3_LEN });
            let decoded = decode_payload(&payload).unwrap();
            assert_eq!(decoded.to_design().mat_shift(), shift);
            assert_eq!(decoded.to_design().mat_cuts(), d.mat_cuts());
            if shift > 0.0 {
                bytes.truncate(V2_LEN);
                assert!(matches!(decode_payload(&URL_SAFE_NO_PAD.encode(bytes)), Err(DecodeError::UnsupportedVersion(3))));
            }
        }
    }

    #[test]
    fn test_pack_unpack_uint24() {
        let val = 12.5;
        let packed = pack_uint24(val);
        let unpacked = unpack_uint24(&packed);
        assert!((unpacked - val).abs() < 0.0001);
    }

    #[test]
    fn test_pack_unpack_uint16() {
        let val = 0.375;
        let packed = pack_uint16(val);
        let unpacked = unpack_uint16(&packed);
        assert!((unpacked - val).abs() < 0.0001);
    }

    #[test]
    fn test_basic_url_generation() {
        let params = ShareableParams {
            artwork_height: 12.5,
            artwork_width: 18.75,
            mat_width: 2.0,
            frame_width: 0.75,
            frame_depth: 0.75,
            glazing_thickness: 0.093,
            matboard_thickness: 0.055,
            artwork_thickness: 0.008,
            backing_thickness: 0.125,
            rabbet_width: 0.375,
            rabbet_depth: 0.375,
            blade_width: 0.125,
            include_mat: true,
            unit_mm: false,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };

        let encoded = generate_shareable_url(&params);
        // generate_shareable_url returns raw base64, not a full URL
        assert!(!encoded.is_empty());
        // Verify roundtrip by constructing a URL for decode
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();
        assert!((decoded.artwork_height - 12.5).abs() < 0.0001);
        assert!((decoded.artwork_width - 18.75).abs() < 0.0001);
    }

    #[test]
    fn test_non_square_rabbet_roundtrip() {
        let params = ShareableParams {
            artwork_height: 12.5,
            artwork_width: 18.75,
            mat_width: 2.0,
            frame_width: 0.75,
            frame_depth: 0.75,
            glazing_thickness: 0.093,
            matboard_thickness: 0.055,
            artwork_thickness: 0.008,
            backing_thickness: 0.125,
            rabbet_width: 0.25,   // Different from depth
            rabbet_depth: 0.375,
            blade_width: 0.125,
            include_mat: true,
            unit_mm: false,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };

        let encoded = generate_shareable_url(&params);
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();

        assert!((decoded.rabbet_width - 0.25).abs() < 0.0001);
        assert!((decoded.rabbet_depth - 0.375).abs() < 0.0001);
    }

    // --- Legacy 28-byte format ---

    #[test]
    fn test_legacy_28_byte_decode() {
        // Manually construct a 28-byte legacy payload:
        //   5 × uint24: h=10.0, w=8.0, mw=2.0, fw=1.5, fd=0.75
        //   5 × uint16: gt=0.093, mt=0.055, at=0.008, bt=0.125, rd=0.375
        //   1 × uint16: bw=0.125
        //   1 × byte:   flags=0x01 (include_mat=true, unit_mm=false)
        // (no separate rabbet_width field — legacy format)
        let mut payload: Vec<u8> = Vec::with_capacity(28);
        payload.extend_from_slice(&pack_uint24(10.0));
        payload.extend_from_slice(&pack_uint24(8.0));
        payload.extend_from_slice(&pack_uint24(2.0));
        payload.extend_from_slice(&pack_uint24(1.5));
        payload.extend_from_slice(&pack_uint24(0.75));
        payload.extend_from_slice(&pack_uint16(0.093));
        payload.extend_from_slice(&pack_uint16(0.055));
        payload.extend_from_slice(&pack_uint16(0.008));
        payload.extend_from_slice(&pack_uint16(0.125));
        // Legacy: rd then bw then flags (no rw field)
        payload.extend_from_slice(&pack_uint16(0.375));
        payload.extend_from_slice(&pack_uint16(0.125));
        payload.push(0x01);
        assert_eq!(payload.len(), 28);

        let b64 = URL_SAFE_NO_PAD.encode(&payload);
        let url = format!("https://example.com/?d={}", b64);
        let decoded = decode_shareable_url(&url).unwrap();

        assert!((decoded.artwork_height - 10.0).abs() < 0.0001);
        assert!((decoded.artwork_width - 8.0).abs() < 0.0001);
        // Legacy: rabbet_width should equal rabbet_depth
        assert!((decoded.rabbet_width - 0.375).abs() < 0.0001);
        assert!((decoded.rabbet_depth - 0.375).abs() < 0.0001);
        assert!((decoded.blade_width - 0.125).abs() < 0.0001);
        assert!(decoded.include_mat);
        assert!(!decoded.unit_mm);
    }

    // --- Invalid base64 / URL inputs ---

    #[test]
    fn test_decode_empty_string() {
        let result = decode_shareable_url("");
        assert!(matches!(result, Err(DecodeError::InvalidUrl)));
    }

    #[test]
    fn test_decode_missing_query_param() {
        let result = decode_shareable_url("https://example.com/");
        assert!(matches!(result, Err(DecodeError::InvalidUrl)));
    }

    #[test]
    fn test_decode_garbage_base64() {
        let result = decode_shareable_url("https://example.com/?d=not-base64!!!");
        assert!(matches!(result, Err(DecodeError::InvalidBase64)));
    }

    #[test]
    fn test_decode_valid_base64_too_short() {
        // 4 bytes — valid base64, wrong length
        let b64 = URL_SAFE_NO_PAD.encode(&[0u8; 4]);
        let url = format!("https://example.com/?d={}", b64);
        let result = decode_shareable_url(&url);
        assert!(matches!(result, Err(DecodeError::TruncatedData)));
    }

    #[test]
    fn test_decode_valid_base64_too_long() {
        let b64 = URL_SAFE_NO_PAD.encode(&[0u8; 40]);
        let url = format!("https://example.com/?d={}", b64);
        let result = decode_shareable_url(&url);
        assert!(matches!(result, Err(DecodeError::TruncatedData)));
    }

    #[test]
    fn test_decode_valid_base64_29_bytes() {
        // 29 bytes — not a valid payload length (valid: 28, 30, 37, 39, 42)
        let b64 = URL_SAFE_NO_PAD.encode(&[0u8; 29]);
        let url = format!("https://example.com/?d={}", b64);
        let result = decode_shareable_url(&url);
        assert!(matches!(result, Err(DecodeError::TruncatedData)));
    }

    // --- Format versioning ---

    #[test]
    fn centered_mats_keep_version_two() {
        let params = ShareableParams {
            artwork_height: 8.0,
            artwork_width: 12.0,
            mat_width: 2.0,
            frame_width: 0.75,
            frame_depth: 0.75,
            glazing_thickness: 0.093,
            matboard_thickness: 0.055,
            artwork_thickness: 0.008,
            backing_thickness: 0.125,
            rabbet_width: 0.375,
            rabbet_depth: 0.375,
            blade_width: 0.125,
            include_mat: true,
            unit_mm: true,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let encoded = generate_shareable_url(&params);
        let bytes = URL_SAFE_NO_PAD.decode(&encoded).unwrap();
        let flags = bytes[29];
        assert_eq!(flags >> VERSION_SHIFT, 2);
        assert_eq!(flags & 0x03, 0x03);
    }

    #[test]
    fn test_decode_version_length_mismatch_rejected() {
        // 30-byte (v0-length) payload whose flags byte claims version 1: the
        // version bits disagree with the length-implied version, so reject
        let mut payload = vec![0u8; 30];
        payload[29] = 0x01 | (1 << VERSION_SHIFT); // version 1, include_mat set
        let b64 = URL_SAFE_NO_PAD.encode(&payload);
        let url = format!("https://example.com/?d={}", b64);
        let result = decode_shareable_url(&url);
        assert!(matches!(result, Err(DecodeError::UnsupportedVersion(1))));
    }

    #[test]
    fn test_decode_legacy_unknown_version_rejected() {
        // The version check also applies to the legacy 28-byte format
        let mut payload = vec![0u8; 28];
        payload[27] = 7 << VERSION_SHIFT; // version 7
        let b64 = URL_SAFE_NO_PAD.encode(&payload);
        let url = format!("https://example.com/?d={}", b64);
        let result = decode_shareable_url(&url);
        assert!(matches!(result, Err(DecodeError::UnsupportedVersion(7))));
    }

    // --- Encode clamping (out-of-range values must not wrap) ---

    #[test]
    fn test_encode_clamps_oversized_uint16_fields() {
        // 7.0" exceeds the uint16 max of 6.5535" — must clamp, not wrap
        let params = ShareableParams {
            artwork_height: 10.0,
            artwork_width: 10.0,
            mat_width: 2.0,
            frame_width: 0.75,
            frame_depth: 0.75,
            glazing_thickness: 7.0,
            matboard_thickness: 0.055,
            artwork_thickness: 0.008,
            backing_thickness: 0.125,
            rabbet_width: 100.0,
            rabbet_depth: 0.375,
            blade_width: 0.125,
            include_mat: true,
            unit_mm: false,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let encoded = generate_shareable_url(&params);
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();
        assert!((decoded.glazing_thickness - 6.5535).abs() < 0.0001);
        assert!((decoded.rabbet_width - 6.5535).abs() < 0.0001);
        // In-range neighbors are untouched
        assert!((decoded.rabbet_depth - 0.375).abs() < 0.0001);
    }

    #[test]
    fn test_encode_clamps_oversized_uint24_fields() {
        // 2000" exceeds the uint24 max of 1677.7215" — must clamp, not wrap
        let params = ShareableParams {
            artwork_height: 2000.0,
            artwork_width: 12.0,
            mat_width: 2.0,
            frame_width: 0.75,
            frame_depth: 0.75,
            glazing_thickness: 0.093,
            matboard_thickness: 0.055,
            artwork_thickness: 0.008,
            backing_thickness: 0.125,
            rabbet_width: 0.375,
            rabbet_depth: 0.375,
            blade_width: 0.125,
            include_mat: true,
            unit_mm: false,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let encoded = generate_shareable_url(&params);
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();
        assert!((decoded.artwork_height - 1677.7215).abs() < 0.0001);
        assert!((decoded.artwork_width - 12.0).abs() < 0.0001);
    }

    #[test]
    fn test_encode_clamps_negative_values_to_zero() {
        let params = ShareableParams {
            artwork_height: -5.0,
            artwork_width: 12.0,
            mat_width: 2.0,
            frame_width: 0.75,
            frame_depth: 0.75,
            glazing_thickness: -0.1,
            matboard_thickness: 0.055,
            artwork_thickness: 0.008,
            backing_thickness: 0.125,
            rabbet_width: 0.375,
            rabbet_depth: 0.375,
            blade_width: 0.125,
            include_mat: false,
            unit_mm: false,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let encoded = generate_shareable_url(&params);
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();
        assert_eq!(decoded.artwork_height, 0.0);
        assert_eq!(decoded.glazing_thickness, 0.0);
    }

    // --- Precision round-trip at boundaries ---

    #[test]
    fn test_roundtrip_very_small_value() {
        let params = ShareableParams {
            artwork_height: 0.0001,
            artwork_width: 0.0001,
            mat_width: 0.0,
            frame_width: 0.0001,
            frame_depth: 0.0001,
            glazing_thickness: 0.0001,
            matboard_thickness: 0.0001,
            artwork_thickness: 0.0001,
            backing_thickness: 0.0001,
            rabbet_width: 0.0001,
            rabbet_depth: 0.0001,
            blade_width: 0.0001,
            include_mat: false,
            unit_mm: false,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let encoded = generate_shareable_url(&params);
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();
        assert!((decoded.artwork_height - 0.0001).abs() < 0.00015);
        assert!((decoded.glazing_thickness - 0.0001).abs() < 0.00015);
    }

    #[test]
    fn test_roundtrip_zero_values() {
        let params = ShareableParams {
            artwork_height: 0.0,
            artwork_width: 0.0,
            mat_width: 0.0,
            frame_width: 0.0,
            frame_depth: 0.0,
            glazing_thickness: 0.0,
            matboard_thickness: 0.0,
            artwork_thickness: 0.0,
            backing_thickness: 0.0,
            rabbet_width: 0.0,
            rabbet_depth: 0.0,
            blade_width: 0.0,
            include_mat: false,
            unit_mm: false,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let encoded = generate_shareable_url(&params);
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();
        assert_eq!(decoded.artwork_height, 0.0);
        assert_eq!(decoded.mat_width, 0.0);
        assert_eq!(decoded.rabbet_width, 0.0);
        assert!(!decoded.include_mat);
        assert!(!decoded.unit_mm);
    }

    #[test]
    fn test_roundtrip_max_uint24() {
        // uint24 max: 0xFFFFFF = 16777215, /10000 = 1677.7215
        let max_u24 = 16_777_215.0 / 10000.0; // 1677.7215
        let params = ShareableParams {
            artwork_height: max_u24,
            artwork_width: max_u24,
            mat_width: max_u24,
            frame_width: max_u24,
            frame_depth: max_u24,
            glazing_thickness: 0.0,
            matboard_thickness: 0.0,
            artwork_thickness: 0.0,
            backing_thickness: 0.0,
            rabbet_width: 0.0,
            rabbet_depth: 0.0,
            blade_width: 0.0,
            include_mat: true,
            unit_mm: true,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let encoded = generate_shareable_url(&params);
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();
        assert!((decoded.artwork_height - max_u24).abs() < 0.0001);
        assert!((decoded.artwork_width - max_u24).abs() < 0.0001);
    }

    #[test]
    fn test_roundtrip_max_uint16() {
        // uint16 max: 0xFFFF = 65535, /10000 = 6.5535
        let max_u16 = 65_535.0 / 10000.0; // 6.5535
        let params = ShareableParams {
            artwork_height: 10.0,
            artwork_width: 10.0,
            mat_width: 0.0,
            frame_width: 1.0,
            frame_depth: 1.0,
            glazing_thickness: max_u16,
            matboard_thickness: max_u16,
            artwork_thickness: max_u16,
            backing_thickness: max_u16,
            rabbet_width: max_u16,
            rabbet_depth: max_u16,
            blade_width: max_u16,
            include_mat: false,
            unit_mm: false,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let encoded = generate_shareable_url(&params);
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();
        assert!((decoded.glazing_thickness - max_u16).abs() < 0.0001);
        assert!((decoded.rabbet_width - max_u16).abs() < 0.0001);
        assert!((decoded.blade_width - max_u16).abs() < 0.0001);
    }

    // --- All-fields non-default round-trip ---

    #[test]
    fn test_all_fields_roundtrip() {
        let params = ShareableParams {
            artwork_height: 24.333,
            artwork_width: 36.777,
            mat_width: 3.125,
            frame_width: 1.875,
            frame_depth: 2.5,
            glazing_thickness: 0.118,
            matboard_thickness: 0.067,
            artwork_thickness: 0.012,
            backing_thickness: 0.25,
            rabbet_width: 0.312,
            rabbet_depth: 0.437,
            blade_width: 0.093,
            include_mat: true,
            unit_mm: true,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            assembly_margin: 0.0,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };

        let encoded = generate_shareable_url(&params);
        let url = format!("https://example.com/?d={}", encoded);
        let decoded = decode_shareable_url(&url).unwrap();

        let tol = 0.0001;
        assert!((decoded.artwork_height - params.artwork_height).abs() < tol);
        assert!((decoded.artwork_width - params.artwork_width).abs() < tol);
        assert!((decoded.mat_width - params.mat_width).abs() < tol);
        assert!((decoded.frame_width - params.frame_width).abs() < tol);
        assert!((decoded.frame_depth - params.frame_depth).abs() < tol);
        assert!((decoded.glazing_thickness - params.glazing_thickness).abs() < tol);
        assert!((decoded.matboard_thickness - params.matboard_thickness).abs() < tol);
        assert!((decoded.artwork_thickness - params.artwork_thickness).abs() < tol);
        assert!((decoded.backing_thickness - params.backing_thickness).abs() < tol);
        assert!((decoded.rabbet_width - params.rabbet_width).abs() < tol);
        assert!((decoded.rabbet_depth - params.rabbet_depth).abs() < tol);
        assert!((decoded.blade_width - params.blade_width).abs() < tol);
        assert_eq!(decoded.include_mat, true);
        assert_eq!(decoded.unit_mm, true);
    }

    #[test]
    fn test_v1_new_fields_roundtrip() {
        // Separate mat borders, custom overlap, and assembly margin must all
        // survive a v1 encode/decode round-trip.
        let params = ShareableParams {
            artwork_height: 11.0,
            artwork_width: 14.0,
            mat_width: 2.0,       // top/bottom
            mat_width_sides: 1.5, // left/right (intentionally != top/bottom)
            mat_overlap: 0.25,
            frame_width: 0.75,
            frame_depth: 0.75,
            glazing_thickness: 0.093,
            matboard_thickness: 0.055,
            artwork_thickness: 0.008,
            backing_thickness: 0.125,
            assembly_margin: 0.05,
            rabbet_width: 0.375,
            rabbet_depth: 0.3125,
            blade_width: 0.125,
            include_mat: true,
            unit_mm: false,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };

        let encoded = generate_shareable_url(&params);
        // Centered designs still use v2 and retain the v1 fields.
        assert_eq!(URL_SAFE_NO_PAD.decode(&encoded).unwrap().len(), V2_LEN);

        let decoded = decode_shareable_url(&format!("?d={}", encoded)).unwrap();
        let tol = 0.0001;
        assert!((decoded.mat_width - 2.0).abs() < tol);
        assert!((decoded.mat_width_sides - 1.5).abs() < tol);
        assert!((decoded.mat_overlap - 0.25).abs() < tol);
        assert!((decoded.assembly_margin - 0.05).abs() < tol);
        assert!((decoded.rabbet_width - 0.375).abs() < tol);
        assert!((decoded.rabbet_depth - 0.3125).abs() < tol);
    }

    #[test]
    fn test_v0_30byte_decode_fills_v1_defaults() {
        // A hand-crafted v0 (30-byte, version 0) payload must still decode, with
        // the v1-only fields filled from defaults and mat_width_sides mirroring
        // mat_width (symmetric borders).
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&pack_uint24(8.0)); // artwork_height
        bytes.extend_from_slice(&pack_uint24(12.0)); // artwork_width
        bytes.extend_from_slice(&pack_uint24(2.0)); // mat_width
        bytes.extend_from_slice(&pack_uint24(0.75)); // frame_width
        bytes.extend_from_slice(&pack_uint24(0.75)); // frame_depth
        bytes.extend_from_slice(&pack_uint16(0.093)); // glazing
        bytes.extend_from_slice(&pack_uint16(0.055)); // matboard
        bytes.extend_from_slice(&pack_uint16(0.008)); // artwork
        bytes.extend_from_slice(&pack_uint16(0.125)); // backing
        bytes.extend_from_slice(&pack_uint16(0.375)); // rabbet_width
        bytes.extend_from_slice(&pack_uint16(0.375)); // rabbet_depth
        bytes.extend_from_slice(&pack_uint16(0.125)); // blade_width
        bytes.push(0b0000_0011); // flags: version 0, unit_mm + include_mat set
        assert_eq!(bytes.len(), 30);

        let url = format!("?d={}", URL_SAFE_NO_PAD.encode(&bytes));
        let p = decode_shareable_url(&url).unwrap();
        let tol = 0.0001;
        assert!((p.mat_width - 2.0).abs() < tol);
        assert!((p.mat_width_sides - 2.0).abs() < tol); // mirrors mat_width
        assert!((p.mat_overlap - DEFAULT_MAT_OVERLAP).abs() < tol);
        assert!((p.assembly_margin - DEFAULT_ASSEMBLY_MARGIN).abs() < tol);
        assert!(p.include_mat && p.unit_mm);
        // Pre-v2 payload → rabbet style, no reveal.
        assert_eq!(p.frame_style, FrameStyle::Rabbet);
        assert_eq!(p.float_reveal, 0.0);
    }

    // --- Format v2: frame_style + float_reveal ---

    #[test]
    fn test_v2_frame_style_and_reveal_roundtrip() {
        let params = ShareableParams {
            artwork_height: 16.0,
            artwork_width: 20.0,
            mat_width: 0.0,
            mat_width_sides: 0.0,
            mat_overlap: 0.0,
            frame_width: 1.5,
            frame_depth: 1.5,
            glazing_thickness: 0.0,
            matboard_thickness: 0.0,
            artwork_thickness: 0.75,
            backing_thickness: 0.125,
            assembly_margin: 0.0625,
            rabbet_width: 0.375,
            rabbet_depth: 1.0,
            blade_width: 0.125,
            include_mat: false,
            unit_mm: false,
            frame_style: FrameStyle::SightSize,
            float_reveal: 0.25,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let encoded = generate_shareable_url(&params);
        // v2 payloads are 39 bytes.
        assert_eq!(URL_SAFE_NO_PAD.decode(&encoded).unwrap().len(), V2_LEN);
        let decoded = decode_shareable_url(&format!("?d={}", encoded)).unwrap();
        assert_eq!(decoded.frame_style, FrameStyle::SightSize);
        assert!((decoded.float_reveal - 0.25).abs() < 0.0001);
        // Neighbouring fields still round-trip.
        assert!((decoded.rabbet_depth - 1.0).abs() < 0.0001);
        assert!((decoded.artwork_thickness - 0.75).abs() < 0.0001);
    }

    #[test]
    fn test_v2_float_style_roundtrip() {
        let mut params = ShareableParams::default();
        params.artwork_height = 12.0;
        params.artwork_width = 12.0;
        params.frame_style = FrameStyle::Float;
        params.float_reveal = 0.375;
        let encoded = generate_shareable_url(&params);
        let decoded = decode_shareable_url(&format!("?d={}", encoded)).unwrap();
        assert_eq!(decoded.frame_style, FrameStyle::Float);
        assert!((decoded.float_reveal - 0.375).abs() < 0.0001);
    }

    #[test]
    fn test_v1_payload_decodes_as_rabbet() {
        // A hand-built v1 (37-byte) payload predates frame_style; it must decode
        // as rabbet with zero reveal (flag bits 3-2 were reserved/zero).
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&pack_uint24(8.0));
        bytes.extend_from_slice(&pack_uint24(12.0));
        bytes.extend_from_slice(&pack_uint24(2.0));
        bytes.extend_from_slice(&pack_uint24(0.75));
        bytes.extend_from_slice(&pack_uint24(0.75));
        bytes.extend_from_slice(&pack_uint16(0.093));
        bytes.extend_from_slice(&pack_uint16(0.055));
        bytes.extend_from_slice(&pack_uint16(0.008));
        bytes.extend_from_slice(&pack_uint16(0.125));
        bytes.extend_from_slice(&pack_uint16(0.375));
        bytes.extend_from_slice(&pack_uint16(0.375));
        bytes.extend_from_slice(&pack_uint16(0.125));
        bytes.push(0x01 | (1 << VERSION_SHIFT)); // version 1, include_mat set
        bytes.extend_from_slice(&pack_uint24(2.0));
        bytes.extend_from_slice(&pack_uint16(0.125));
        bytes.extend_from_slice(&pack_uint16(0.0625));
        assert_eq!(bytes.len(), V1_LEN);
        let p = decode_shareable_url(&format!("?d={}", URL_SAFE_NO_PAD.encode(&bytes))).unwrap();
        assert_eq!(p.frame_style, FrameStyle::Rabbet);
        assert_eq!(p.float_reveal, 0.0);
    }

    // --- Encoder rounding ---

    #[test]
    fn test_encoder_rounds_instead_of_truncating() {
        // Regression: 1.13 × 10000 = 11299.999… used to truncate to 11299
        // (→ 1.1299), so a loaded design never equalled the one that was shared.
        let params = ShareableParams {
            artwork_height: 1.13,
            artwork_width: 0.57,
            mat_width_sides: 1.13,
            glazing_thickness: 0.57,
            rabbet_width: 1.13,
            float_reveal: 0.57,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
            ..ShareableParams::default()
        };
        let d = decode_shareable_url(&format!("?d={}", generate_shareable_url(&params))).unwrap();
        for (label, got, want) in [
            ("artwork_height (u24)", d.artwork_height, 1.13),
            ("artwork_width (u24)", d.artwork_width, 0.57),
            ("mat_width_sides (u24)", d.mat_width_sides, 1.13),
            ("glazing_thickness (u16)", d.glazing_thickness, 0.57),
            ("rabbet_width (u16)", d.rabbet_width, 1.13),
            ("float_reveal (u16)", d.float_reveal, 0.57),
        ] {
            assert!((got - want).abs() < 1e-9, "{label}: expected {want}, got {got}");
        }
    }

    // --- Frozen fixtures ---
    //
    // Literal payloads for every supported format, generated once from raw
    // fixed-point integers (NOT via this module's pack helpers or encoder) and
    // hardcoded. They pin the wire format: a change that alters encoder and
    // decoder together would still break these, just as it would break links
    // already shared in the wild. Never regenerate them to make a test pass.

    fn assert_params(actual: &ShareableParams, expected: &ShareableParams) {
        let nums = [
            ("artwork_height", actual.artwork_height, expected.artwork_height),
            ("artwork_width", actual.artwork_width, expected.artwork_width),
            ("mat_width", actual.mat_width, expected.mat_width),
            ("mat_width_sides", actual.mat_width_sides, expected.mat_width_sides),
            ("mat_overlap", actual.mat_overlap, expected.mat_overlap),
            ("frame_width", actual.frame_width, expected.frame_width),
            ("frame_depth", actual.frame_depth, expected.frame_depth),
            ("glazing_thickness", actual.glazing_thickness, expected.glazing_thickness),
            ("matboard_thickness", actual.matboard_thickness, expected.matboard_thickness),
            ("artwork_thickness", actual.artwork_thickness, expected.artwork_thickness),
            ("backing_thickness", actual.backing_thickness, expected.backing_thickness),
            ("assembly_margin", actual.assembly_margin, expected.assembly_margin),
            ("rabbet_width", actual.rabbet_width, expected.rabbet_width),
            ("rabbet_depth", actual.rabbet_depth, expected.rabbet_depth),
            ("blade_width", actual.blade_width, expected.blade_width),
            ("float_reveal", actual.float_reveal, expected.float_reveal),
        ];
        for (name, got, want) in nums {
            assert!((got - want).abs() < 1e-9, "{name}: expected {want}, got {got}");
        }
        assert_eq!(actual.include_mat, expected.include_mat, "include_mat");
        assert_eq!(actual.unit_mm, expected.unit_mm, "unit_mm");
        assert_eq!(actual.frame_style, expected.frame_style, "frame_style");
    }

    #[test]
    fn test_frozen_fixture_v0_legacy_28_bytes() {
        // h=10 w=8 mw=2 fw=1.5 fd=0.75, gt/mt/at/bt=.093/.055/.008/.125,
        // rd=.375 (no rw field), bw=.125, flags=0x01 (mat, inches)
        const V0_28: &str = "AYagATiAAE4gADqYAB1MA6ICJgBQBOIOpgTiAQ";
        let d = decode_shareable_url(&format!("?d={V0_28}")).unwrap();
        assert_params(&d, &ShareableParams {
            artwork_height: 10.0, artwork_width: 8.0,
            mat_width: 2.0, mat_width_sides: 2.0, // mirrors mat_width
            mat_overlap: DEFAULT_MAT_OVERLAP, assembly_margin: DEFAULT_ASSEMBLY_MARGIN,
            frame_width: 1.5, frame_depth: 0.75,
            glazing_thickness: 0.093, matboard_thickness: 0.055,
            artwork_thickness: 0.008, backing_thickness: 0.125,
            rabbet_width: 0.375, rabbet_depth: 0.375, // square rabbet
            blade_width: 0.125,
            include_mat: true, unit_mm: false,
            frame_style: FrameStyle::Rabbet, float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        });
    }

    #[test]
    fn test_frozen_fixture_v0_30_bytes() {
        // h=8 w=12 mw=2.5 fw=1.25 fd=0.875, gt/mt/at/bt=.093/.055/.008/.125,
        // rw=.25 rd=.375 bw=.125, flags=0x03 (mat, mm)
        const V0_30: &str = "ATiAAdTAAGGoADDUACIuA6ICJgBQBOIJxA6mBOID";
        let d = decode_shareable_url(&format!("?d={V0_30}")).unwrap();
        assert_params(&d, &ShareableParams {
            artwork_height: 8.0, artwork_width: 12.0,
            mat_width: 2.5, mat_width_sides: 2.5,
            mat_overlap: DEFAULT_MAT_OVERLAP, assembly_margin: DEFAULT_ASSEMBLY_MARGIN,
            frame_width: 1.25, frame_depth: 0.875,
            glazing_thickness: 0.093, matboard_thickness: 0.055,
            artwork_thickness: 0.008, backing_thickness: 0.125,
            rabbet_width: 0.25, rabbet_depth: 0.375, blade_width: 0.125,
            include_mat: true, unit_mm: true,
            frame_style: FrameStyle::Rabbet, float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        });
    }

    #[test]
    fn test_frozen_fixture_v1_37_bytes() {
        // h=11 w=14 mw=3 fw=1 fd=0.75, gt/mt/at/bt=.093/.055/.008/.125,
        // rw=.375 rd=.5 bw=.125, flags=0x21 (v1, mat, inches),
        // mws=2.5 mo=.1875 am=.0625
        const V1_37: &str = "Aa2wAiLgAHUwACcQAB1MA6ICJgBQBOIOphOIBOIhAGGoB1MCcQ";
        let d = decode_shareable_url(&format!("?d={V1_37}")).unwrap();
        assert_params(&d, &ShareableParams {
            artwork_height: 11.0, artwork_width: 14.0,
            mat_width: 3.0, mat_width_sides: 2.5,
            mat_overlap: 0.1875, assembly_margin: 0.0625,
            frame_width: 1.0, frame_depth: 0.75,
            glazing_thickness: 0.093, matboard_thickness: 0.055,
            artwork_thickness: 0.008, backing_thickness: 0.125,
            rabbet_width: 0.375, rabbet_depth: 0.5, blade_width: 0.125,
            include_mat: true, unit_mm: false,
            frame_style: FrameStyle::Rabbet, float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        });
    }

    #[test]
    fn test_frozen_fixture_v2_39_bytes() {
        // h=16 w=20 mw=0 fw=1.5 fd=1.25, gt/mt/at/bt=.093/.055/.75/.125,
        // rw=.375 rd=1 bw=.125, flags=0x46 (v2, sight-size, mm, no mat),
        // mws=0 mo=.125 am=.0625 reveal=.25
        const V2_39: &str = "AnEAAw1AAAAAADqYADDUA6ICJh1MBOIOpicQBOJGAAAABOICcQnE";
        let expected = ShareableParams {
            artwork_height: 16.0, artwork_width: 20.0,
            mat_width: 0.0, mat_width_sides: 0.0,
            mat_overlap: 0.125, assembly_margin: 0.0625,
            frame_width: 1.5, frame_depth: 1.25,
            glazing_thickness: 0.093, matboard_thickness: 0.055,
            artwork_thickness: 0.75, backing_thickness: 0.125,
            rabbet_width: 0.375, rabbet_depth: 1.0, blade_width: 0.125,
            include_mat: false, unit_mm: true,
            frame_style: FrameStyle::SightSize, float_reveal: 0.25,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        };
        let d = decode_shareable_url(&format!("?d={V2_39}")).unwrap();
        assert_params(&d, &expected);
        // The current encoder must reproduce the frozen v2 payload byte-for-byte
        assert_eq!(generate_shareable_url(&expected), V2_39);
        // A bare payload decodes the same as a full URL
        assert_params(&decode_payload(V2_39).unwrap(), &expected);
    }

    // --- Design ↔ params mapping ---

    fn asymmetric_design() -> FrameDesign {
        FrameDesign {
            artwork_height: 16.0,
            artwork_width: 20.0,
            mat_width_top_bottom: 3.0,
            mat_width_sides: 2.25,
            mat_overlap: 0.25,
            rabbet_width: 0.3125,
            rabbet_depth: 0.5,
            frame_material_width: 1.5,
            frame_material_depth: 1.25,
            glazing_thickness: 0.093,
            matboard_thickness: 0.055,
            artwork_thickness: 0.008,
            backing_thickness: 0.125,
            assembly_margin: 0.0625,
            symmetrical_mat: false,
            no_artwork_margin: false,
            frame_style: FrameStyle::Rabbet,
            float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        }
    }

    #[test]
    fn test_from_design_copies_fields_and_derives_include_mat() {
        let design = asymmetric_design();
        let p = ShareableParams::from_design(&design, 0.09375, true);
        assert_params(&p, &ShareableParams {
            artwork_height: 16.0, artwork_width: 20.0,
            mat_width: 3.0, mat_width_sides: 2.25, mat_overlap: 0.25,
            frame_width: 1.5, frame_depth: 1.25,
            glazing_thickness: 0.093, matboard_thickness: 0.055,
            artwork_thickness: 0.008, backing_thickness: 0.125,
            assembly_margin: 0.0625,
            rabbet_width: 0.3125, rabbet_depth: 0.5, blade_width: 0.09375,
            include_mat: true, unit_mm: true,
            frame_style: FrameStyle::Rabbet, float_reveal: 0.0,
            mat_bottom_weight: 0.0,
            mat_right_weight: 0.0,
        });

        // Sight-size never uses a mat: the flag is off and the inactive
        // borders/overlap are zeroed; the float reveal is still carried
        let mut sight = design.clone();
        sight.frame_style = FrameStyle::SightSize;
        sight.float_reveal = 0.25;
        let p = ShareableParams::from_design(&sight, 0.125, false);
        assert!(!p.include_mat);
        assert_eq!((p.mat_width, p.mat_width_sides, p.mat_overlap), (0.0, 0.0, 0.0));
        assert_eq!((p.frame_style, p.float_reveal), (FrameStyle::SightSize, 0.25));
    }

    #[test]
    fn test_from_design_without_mat_zeroes_overlap() {
        // Mat switched off (zero borders) but a remembered overlap, as the
        // iOS "Include mat" switch leaves it: the link carries no mat at all
        let mut design = asymmetric_design();
        design.mat_width_top_bottom = 0.0;
        design.mat_width_sides = 0.0;
        let p = ShareableParams::from_design(&design, 0.125, false);
        assert!(!p.include_mat);
        assert_eq!((p.mat_width, p.mat_width_sides, p.mat_overlap), (0.0, 0.0, 0.0));
        // ...which encodes byte-identically to a design whose overlap is 0
        design.mat_overlap = 0.0;
        assert_eq!(
            generate_shareable_url(&p),
            generate_shareable_url(&ShareableParams::from_design(&design, 0.125, false)),
        );
    }

    #[test]
    fn test_to_design_round_trips_through_a_link() {
        let design = asymmetric_design();
        let payload = generate_shareable_url(&ShareableParams::from_design(&design, 0.125, false));
        let back = decode_payload(&payload).unwrap().to_design();
        assert_eq!(back, design);

        // Symmetric borders come back symmetric; a link without a mat
        // yields a design without one
        let mut symmetric = design.clone();
        symmetric.mat_width_sides = 3.0;
        symmetric.symmetrical_mat = true;
        assert_eq!(ShareableParams::from_design(&symmetric, 0.125, false).to_design(), symmetric);
        let mut without = design.clone();
        without.frame_style = FrameStyle::SightSize;
        let no_mat = ShareableParams::from_design(&without, 0.125, false).to_design();
        assert!(!no_mat.has_mat());
        assert_eq!(no_mat.mat_overlap, 0.0);
    }

    #[test]
    fn equal_borders_stay_grouped_after_a_link() {
        let inches = [2.0, 2.0625, 2.0625, 2.0625];
        for b in [inches, [50.0, 60.0, 60.0, 60.0].map(|mm| mm / 25.4), [70.0, 45.0, 70.0, 45.0].map(|mm| mm / 25.4)] {
            let mut design = FrameDesign::default();
            let borders = crate::frame::MatCuts { top: b[0], bottom: b[1], left: b[2], right: b[3] };
            design.set_mat_borders(borders, false);
            let payload = generate_shareable_url(&ShareableParams::from_design(&design, 0.125, true));
            let back = decode_payload(&payload).unwrap().to_design();
            let edges = |d: &FrameDesign| d.mat_edge_groups().into_iter().map(|g| g.label).collect::<Vec<_>>();
            assert_eq!(edges(&back), edges(&design), "{b:?}");
            assert_eq!(edges(&back).len(), 2);
        }
    }

    #[test]
    fn test_decode_payload_errors() {
        assert!(matches!(decode_payload("not-base64!!!"), Err(DecodeError::InvalidBase64)));
        assert!(matches!(decode_payload(""), Err(DecodeError::TruncatedData)));
    }
}
