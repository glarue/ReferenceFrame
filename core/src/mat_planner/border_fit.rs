//! How much narrower the mat borders must be for a sheet to yield more mats.
//! Every border shrinks by the same proportion, then rounds down to a mark on
//! the tape, so the artwork never changes and a listed step always fits.
use super::{Len, Plan, Request};
use crate::frame::MatCuts;
use serde::{Deserialize, Serialize};

/// Never offer less than this share of the present borders.
const NARROWEST: f64 = 0.5;
/// Small mats on a large sheet can gain one at nearly every mark.
const MOST_STEPS: usize = 4;
/// Repeats along one side. Yield search gives up beyond this too.
const MOST_REPEATS: u32 = 256;
/// A cut or sheet this far out of true (1/32") would lose a tight mat.
const TOLERANCE: f64 = 1.0 / 32.0;

#[derive(Deserialize)]
struct FitRequest {
    #[serde(flatten)]
    cut: Request,
    /// Visible borders in inches
    borders: MatCuts,
    metric: bool,
}

/// One more mark off every border: the same mats with material to spare.
#[derive(Serialize)]
struct Roomier {
    borders: MatCuts,
    /// How much smaller each mat is, in both directions
    spare: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BorderFit {
    /// Mats per sheet, including the one being made
    count: usize,
    borders: MatCuts,
    /// The most taken off any one border
    trim: f64,
    blank_height: Len,
    blank_width: Len,
    /// The sheet has no material to spare for these mats
    tight: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    roomier: Option<Roomier>,
    plan: Plan,
}

#[derive(Serialize)]
struct BorderFits {
    /// Mats per sheet with the present borders. None when there are too many
    /// possible repeats to count.
    count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    fits: Vec<BorderFit>,
}

fn edges(b: MatCuts) -> [f64; 4] {
    [b.top, b.bottom, b.left, b.right]
}

impl FitRequest {
    /// The layout holding the most mats, or None when they can't be counted.
    fn fullest(&self, height: f64, width: f64) -> Result<Option<(usize, Plan)>, &'static str> {
        let request = Request {
            blank_height: Len::try_from(height)?,
            blank_width: Len::try_from(width)?,
            prioritize_matches: true,
            ..self.cut
        };
        let plan = request.plans()?.plans.swap_remove(0);
        Ok(plan.extra.map(|extra| (extra + 1, plan)))
    }

    fn fits(&self) -> Result<BorderFits, &'static str> {
        let now = self.borders;
        if edges(now).iter().any(|b| !b.is_finite() || *b < 0.0) {
            return Err("Check the mat borders.");
        }
        let (height, width) = (self.cut.blank_height.into(), self.cut.blank_width.into());
        let (count, reason) = match self.fullest(height, width) {
            Ok(None) => {
                return Ok(BorderFits {
                    count: None,
                    reason: Some("Too many mats fit this sheet to compare."),
                    fits: Vec::new(),
                })
            }
            Ok(Some((count, _))) => (count, None),
            Err(reason) => (0, Some(reason)),
        };

        let step = if self.metric { 1.0 / 25.4 } else { 1.0 / 16.0 };
        let mut best = count;
        let mut fits: Vec<BorderFit> = Vec::new();
        let mut tried = None;
        let sheet = f64::from(self.cut.stock_height) * f64::from(self.cut.stock_width);
        for scale in self.scales(height, width) {
            if fits.len() == MOST_STEPS {
                break;
            }
            // Absorb float error so an exact mark isn't rounded down to the next.
            let cut = |b: f64| ((b * scale / step + 1e-6).floor() * step).min(b);
            let borders = MatCuts {
                top: cut(now.top),
                bottom: cut(now.bottom),
                left: cut(now.left),
                right: cut(now.right),
            };
            if tried == Some(borders) {
                continue;
            }
            tried = Some(borders);
            let pairs = || edges(now).into_iter().zip(edges(borders));
            if pairs().any(|(from, to)| to < from * NARROWEST - 1e-9) {
                continue;
            }
            let blank_height = height - (now.top - borders.top) - (now.bottom - borders.bottom);
            let blank_width = width - (now.left - borders.left) - (now.right - borders.right);
            // Skip the search when even a perfect packing gains nothing.
            if sheet / (blank_height * blank_width) + 1e-6 < (best + 1) as f64 {
                continue;
            }
            let Ok(Some((count, plan))) = self.fullest(blank_height, blank_width) else {
                continue;
            };
            if count <= best {
                continue;
            }
            best = count;
            let larger = self.fullest(blank_height + TOLERANCE, blank_width + TOLERANCE);
            let tight = !matches!(larger, Ok(Some((n, _))) if n >= count);
            let roomier = MatCuts {
                top: borders.top - step,
                bottom: borders.bottom - step,
                left: borders.left - step,
                right: borders.right - step,
            };
            let spare = 2.0 * step;
            let allowed = edges(now)
                .into_iter()
                .zip(edges(roomier))
                .all(|(from, to)| to > 0.0 && to >= from * NARROWEST - 1e-9);
            // When it holds even more mats, it is the next step instead.
            let same = || matches!(self.fullest(blank_height - spare, blank_width - spare), Ok(Some((n, _))) if n == count);
            let roomier = (tight && allowed && same()).then_some(Roomier {
                borders: roomier,
                spare,
            });
            fits.push(BorderFit {
                count,
                borders,
                trim: pairs().map(|(from, to)| from - to).fold(0.0, f64::max),
                blank_height: Len::try_from(blank_height)?,
                blank_width: Len::try_from(blank_width)?,
                tight,
                roomier,
                plan,
            });
        }
        Ok(BorderFits {
            count: Some(count),
            reason,
            fits,
        })
    }

    /// The yield can only change where mats in a row exactly span the sheet,
    /// or where one becomes short enough to cut across. Widest borders first.
    fn scales(&self, height: f64, width: f64) -> Vec<f64> {
        let b = self.borders;
        let (tall, wide) = (b.top + b.bottom, b.left + b.right);
        let (fixed_h, fixed_w) = (height - tall, width - wide);
        let sides = [
            Some(self.cut.stock_height),
            Some(self.cut.stock_width),
            self.cut.max_pass,
        ];
        let mut scales = Vec::new();
        for side in sides.into_iter().flatten().map(f64::from) {
            for m in (0..=MOST_REPEATS).map(f64::from) {
                if m * (fixed_h + NARROWEST * tall) > side {
                    break;
                }
                for n in (0..=MOST_REPEATS).map(f64::from) {
                    let scale = (side - m * fixed_h - n * fixed_w) / (m * tall + n * wide);
                    if scale < NARROWEST {
                        break;
                    }
                    if scale < 1.0 {
                        scales.push(scale);
                    }
                }
            }
        }
        scales.sort_unstable_by(|a, b| b.total_cmp(a));
        scales
    }
}

/// JSON boundary shared by WASM and Flutter: the `mat_cut_plans` request plus
/// the visible `borders` and whether they are measured in `metric`.
pub fn mat_border_fits(json: &str) -> String {
    match serde_json::from_str::<FitRequest>(json)
        .map_err(|_| "Enter positive measurements for the mat, sheet and optional pass length.")
        .and_then(|request| request.fits())
    {
        Ok(result) => serde_json::to_string(&result).expect("finite lengths"),
        Err(error) => serde_json::json!({"error":error}).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// Blank and borders of a print in a mat, with the default frame's lip and clearance.
    fn request(art: (f64, f64), borders: [f64; 4], stock: (f64, f64)) -> Value {
        let [top, bottom, left, right] = borders;
        // Fitted = visible opening (art - 2/8) + borders + 2 * 3/8 lip - 1/8 clearance
        json!({
            "blankHeight": art.0 + 0.375 + top + bottom,
            "blankWidth": art.1 + 0.375 + left + right,
            "stockHeight": stock.0, "stockWidth": stock.1,
            "maxPass": null, "allowRotation": true, "prioritizeMatches": false,
            "borders": {"top": top, "bottom": bottom, "left": left, "right": right},
            "metric": false,
        })
    }
    fn fits(r: &Value) -> Value {
        serde_json::from_str(&mat_border_fits(&r.to_string())).unwrap()
    }
    fn steps(v: &Value) -> Vec<(u64, f64, f64)> {
        v["fits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let b = &f["borders"];
                (
                    f["count"].as_u64().unwrap(),
                    b["top"].as_f64().unwrap(),
                    b["bottom"].as_f64().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn a_small_trim_doubles_the_yield() {
        let r = request((12.0, 16.0), [2.0; 4], (32.0, 40.0));
        let v = fits(&r);
        assert_eq!(v["count"], 2);
        assert_eq!(steps(&v), [(4, 1.8125, 1.8125)]);
        let fit = &v["fits"][0];
        assert_eq!(fit["trim"], 0.1875);
        assert_eq!(fit["blankHeight"], 16.0);
        assert_eq!(fit["blankWidth"], 20.0);
        assert_eq!(fit["tight"], true);
        // The layout to draw is the one that holds them all.
        assert_eq!(fit["plan"]["extra"], 3);
    }

    #[test]
    fn uneven_borders_shrink_in_proportion_and_list_every_step() {
        let r = request((8.0, 12.0), [2.0, 3.0, 2.0, 2.0], (32.0, 40.0));
        let v = fits(&r);
        assert_eq!(v["count"], 4);
        assert_eq!(steps(&v), [(5, 1.9375, 2.9375), (6, 1.8125, 2.6875)]);
        assert_eq!(v["fits"][1]["trim"], 0.3125);
    }

    #[test]
    fn a_sheet_that_is_too_small_says_why_and_can_still_be_reached() {
        let mut r = request((16.0, 20.0), [2.0; 4], (20.0, 30.0));
        let v = fits(&r);
        assert_eq!(v["count"], 0);
        assert!(v["reason"].as_str().unwrap().contains("too small"));
        assert_eq!(steps(&v), [(1, 1.8125, 1.8125)]);
        // Half the present borders is the narrowest offered.
        r["stockHeight"] = json!(18.0);
        r["stockWidth"] = json!(22.0);
        assert_eq!(steps(&fits(&r)), []);
    }

    #[test]
    fn cutter_settings_limit_the_steps() {
        let mut r = request((12.0, 16.0), [2.0; 4], (32.0, 40.0));
        r["maxPass"] = json!(20.0);
        let v = fits(&r);
        assert_eq!(v["count"], 0);
        assert!(v["reason"].as_str().unwrap().contains("maximum pass"));
        r["maxPass"] = json!(32.0);
        assert_eq!(steps(&fits(&r)), [(4, 1.8125, 1.8125)]);
        // Turned the other way on the sheet, one mat spans more than half.
        let mut turned = request((16.0, 12.0), [2.0; 4], (32.0, 40.0));
        assert_eq!(steps(&fits(&turned)), [(4, 1.8125, 1.8125)]);
        turned["allowRotation"] = json!(false);
        let v = fits(&turned);
        assert!(steps(&v).iter().all(|s| s.0 < 4), "{v}");
    }

    #[test]
    fn metric_borders_round_to_whole_millimetres() {
        let mm = |n: f64| n / 25.4;
        // 210 x 297 art, 50 mm borders, 9 mm of lip less clearance, 700 x 1000 sheet
        let blank = |art: f64| mm(art + 9.0 + 100.0);
        let r = json!({
            "blankHeight": blank(231.0), "blankWidth": blank(297.0),
            "stockHeight": mm(660.0), "stockWidth": mm(1000.0),
            "maxPass": null, "allowRotation": false, "prioritizeMatches": false,
            "borders": {"top": mm(50.0), "bottom": mm(50.0), "left": mm(50.0), "right": mm(50.0)},
            "metric": true,
        });
        let v = fits(&r);
        assert_eq!(v["count"], 2);
        let top = v["fits"][0]["borders"]["top"].as_f64().unwrap() * 25.4;
        assert!((top - 45.0).abs() < 1e-9, "{v}");
        assert_eq!(v["fits"][0]["count"], 4);
        assert_eq!(v["fits"][0]["tight"], true);
    }

    #[test]
    fn spare_material_is_not_tight() {
        let r = request((8.0, 10.0), [2.0; 4], (32.5, 40.0));
        for fit in fits(&r)["fits"].as_array().unwrap() {
            let count = |grow: f64| {
                let mut r = r.clone();
                r["blankHeight"] = json!(fit["blankHeight"].as_f64().unwrap() + grow);
                r["blankWidth"] = json!(fit["blankWidth"].as_f64().unwrap() + grow);
                fits(&r)["count"].as_u64().unwrap()
            };
            assert_eq!(count(0.0), fit["count"].as_u64().unwrap());
            assert_eq!(fit["tight"], count(1.0 / 32.0) < count(0.0), "{fit}");
        }
    }

    /// Every even step down to half the borders, counted the slow way.
    #[test]
    fn no_step_is_missed_or_overstated() {
        for art in [
            (8.0, 10.0),
            (5.0, 7.0),
            (11.0, 14.0),
            (12.0, 16.0),
            (9.25, 9.25),
        ] {
            for stock in [(32.0, 40.0), (20.0, 30.0), (40.0, 60.0), (31.5, 39.75)] {
                for border in [1.0, 2.0, 2.5, 3.0625] {
                    let r = request(art, [border; 4], stock);
                    let v = fits(&r);
                    let mut best = v["count"].as_u64().unwrap();
                    let mut expected = Vec::new();
                    let mut b = border - 0.0625;
                    while b >= border / 2.0 && expected.len() < MOST_STEPS {
                        let count = fits(&request(art, [b; 4], stock))["count"]
                            .as_u64()
                            .unwrap();
                        if count > best {
                            best = count;
                            expected.push((count, b, b));
                        }
                        b -= 0.0625;
                    }
                    assert_eq!(steps(&v), expected, "{art:?} {border} on {stock:?}");
                }
            }
        }
    }

    #[test]
    fn invalid_or_unbounded_requests_offer_nothing() {
        for json in ["{}", "null", ""] {
            assert!(mat_border_fits(json).contains("error"));
        }
        let mut r = request((12.0, 16.0), [2.0; 4], (32.0, 40.0));
        r["borders"]["left"] = json!(-1.0);
        assert!(fits(&r)["error"].is_string());
        let mut r = request((1.0, 1.0), [0.25; 4], (400.0, 400.0));
        let v = fits(&r);
        assert_eq!((&v["count"], &v["fits"]), (&Value::Null, &json!([])));
        // No borders left to narrow
        r = request((12.0, 16.0), [0.0; 4], (32.0, 40.0));
        assert_eq!(steps(&fits(&r)), []);
    }

    #[test]
    fn a_tight_step_says_what_one_more_mark_would_spare() {
        let v = fits(&request((12.0, 16.0), [2.0; 4], (32.0, 40.0)));
        let roomier = &v["fits"][0]["roomier"];
        assert_eq!(
            roomier["borders"],
            json!({"top": 1.75, "bottom": 1.75, "left": 1.75, "right": 1.75})
        );
        assert_eq!(roomier["spare"], 0.125);
        // With room already, there is nothing to suggest.
        let v = fits(&request((8.0, 12.0), [2.0, 3.0, 2.0, 2.0], (32.0, 40.0)));
        assert_eq!(v["fits"][0]["tight"], false);
        assert_eq!(v["fits"][0].get("roomier"), None);
        assert_eq!(v["fits"][1]["roomier"]["borders"]["bottom"], 2.625);
    }

    #[test]
    fn the_roomier_borders_hold_the_same_count_and_never_pass_half() {
        let mut offered = 0;
        for art in [(8.0, 10.0), (5.0, 7.0), (12.0, 16.0), (16.0, 20.0)] {
            for stock in [(32.0, 40.0), (20.0, 30.0), (40.0, 60.0)] {
                for border in [1.0, 1.5, 2.0, 3.0] {
                    let v = fits(&request(art, [border; 4], stock));
                    for fit in v["fits"].as_array().unwrap() {
                        let Some(roomier) = fit.get("roomier") else {
                            continue;
                        };
                        offered += 1;
                        assert_eq!(fit["tight"], true);
                        let top = roomier["borders"]["top"].as_f64().unwrap();
                        assert!(top >= border / 2.0);
                        let again = fits(&request(art, [top; 4], stock));
                        assert_eq!(again["count"], fit["count"]);
                    }
                }
            }
        }
        assert!(offered > 0);
        // Nothing comes off a side without a border.
        let v = fits(&request((12.0, 16.0), [4.0, 0.0, 2.0, 2.0], (32.0, 40.0)));
        for fit in v["fits"].as_array().unwrap() {
            assert_eq!(fit.get("roomier"), None);
        }
    }

    #[test]
    fn a_thin_border_never_disappears() {
        // The same blank as the first example, which could hold 4.
        let r = request((12.0, 16.0), [0.0625, 3.9375, 2.0, 2.0], (32.0, 40.0));
        assert_eq!(steps(&fits(&r)), []);
    }
}
