//! Full-length straight cuts for one fitted mat. Inputs and output are in inches.
//! A knife removes negligible material. The sheet is already square, with the
//! blank at its upper left. All remaining rectangles are disjoint.
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
mod border_fit;
mod yield_search;
pub use border_fit::mat_border_fits;

// Integer nanometres preserve both 1/64" increments and metric inputs. Bound
// untrusted bridge measurements so products and sums fit their integer types.
const NM: f64 = 25_400_000.0;
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(try_from = "f64", into = "f64")]
struct Len(u64);

impl TryFrom<f64> for Len {
    type Error = &'static str;
    fn try_from(inches: f64) -> Result<Self, Self::Error> {
        let value = (inches * NM).round();
        if !(1.0..=1e6 * NM).contains(&value) {
            return Err("Invalid measurement");
        }
        Ok(Self(value as u64))
    }
}
impl From<Len> for f64 {
    fn from(v: Len) -> Self {
        v.0 as f64 / NM
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    blank_height: Len,
    blank_width: Len,
    stock_height: Len,
    stock_width: Len,
    max_pass: Option<Len>,
    allow_rotation: bool,
    prioritize_matches: bool,
}

#[derive(Debug, Serialize, Clone, Copy, Default, PartialEq, Eq)]
struct Rect {
    x: Len,
    y: Len,
    width: Len,
    height: Len,
}
impl Rect {
    fn new(x: u64, y: u64, width: u64, height: u64) -> Self {
        Self {
            x: Len(x),
            y: Len(y),
            width: Len(width),
            height: Len(height),
        }
    }
    fn area(self) -> u128 {
        self.width.0 as u128 * self.height.0 as u128
    }
}

#[derive(Debug, Serialize)]
struct Cut {
    vertical: bool,
    keep: Len,
    pass: Len,
    remove: Len,
}

#[derive(Debug, Serialize)]
struct Offcut {
    #[serde(flatten)]
    sheet: Rect,
    // Relative to this offcut, unlike sheet coordinates on the original stock.
    blanks: Vec<Rect>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    rotated: bool,
    blank_height: Len,
    blank_width: Len,
    cuts: Vec<Cut>,
    offcuts: Vec<Offcut>,
    extra: Option<usize>,
}

#[derive(Debug, Serialize)]
struct ResultSet {
    plans: Vec<Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<&'static str>,
}

impl Request {
    fn plans(&self) -> Result<ResultSet, &'static str> {
        let (sw, sh) = (self.stock_width, self.stock_height);
        let mut plans = Vec::new();
        let mut fits = false;
        for rotated in [false, true] {
            if rotated && (!self.allow_rotation || self.blank_height == self.blank_width) {
                continue;
            }
            let (bw, bh) = if rotated {
                (self.blank_height, self.blank_width)
            } else {
                (self.blank_width, self.blank_height)
            };
            if bw > sw || bh > sh {
                continue;
            }
            fits = true;
            for vertical_first in [true, false] {
                // When one or both sides fit already the orders are identical.
                if !vertical_first && (bw == sw || bh == sh) {
                    continue;
                }
                let (mut w, mut h) = (sw.0, sh.0);
                let mut cuts = Vec::new();
                let mut offcuts = Vec::new();
                for vertical in [vertical_first, !vertical_first] {
                    let (keep, pass, remove, sheet) = if vertical {
                        (bw, h, w - bw.0, Rect::new(bw.0, 0, w - bw.0, h))
                    } else {
                        (bh, w, h - bh.0, Rect::new(0, bh.0, w, h - bh.0))
                    };
                    if remove == 0 {
                        continue;
                    }
                    cuts.push(Cut {
                        vertical,
                        keep,
                        pass: Len(pass),
                        remove: Len(remove),
                    });
                    offcuts.push(Offcut {
                        sheet,
                        blanks: Vec::new(),
                    });
                    if vertical {
                        w = bw.0
                    } else {
                        h = bh.0
                    }
                }
                if self
                    .max_pass
                    .is_some_and(|max| cuts.iter().any(|c| c.pass > max))
                {
                    continue;
                }
                plans.push(Plan {
                    rotated,
                    blank_height: bh,
                    blank_width: bw,
                    cuts,
                    offcuts,
                    extra: None,
                });
            }
        }
        if plans.is_empty() {
            return Err(if fits {
                "No cut order fits the maximum pass. Check the cutter length or orientation."
            } else if !self.allow_rotation && self.blank_width <= sh && self.blank_height <= sw {
                "The blank fits if you allow rotation."
            } else {
                "This sheet is too small for the fitted blank."
            });
        }
        let warning = yield_search::populate(self, &mut plans);
        plans.sort_by_key(|p| {
            let largest = p
                .offcuts
                .iter()
                .map(|r| (r.sheet.area(), r.sheet.width.min(r.sheet.height)))
                .max()
                .unwrap_or_default();
            (
                Reverse(if self.prioritize_matches {
                    p.extra
                } else {
                    None
                }),
                Reverse(largest),
                Reverse(p.extra),
                p.cuts.len(),
                p.cuts.iter().map(|c| c.pass.0).sum::<u64>(),
                p.rotated,
            )
        });
        Ok(ResultSet { plans, warning })
    }
}

/// JSON boundary shared by WASM and Flutter. Invalid input never means zero stock.
pub fn mat_cut_plans(json: &str) -> String {
    match serde_json::from_str::<Request>(json)
        .map_err(|_| "Enter positive measurements for the blank, sheet and optional pass length.")
        .and_then(|request| request.plans())
    {
        Ok(result) => serde_json::to_string(&result).expect("finite lengths"),
        Err(error) => serde_json::json!({"error":error}).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Request {
        serde_json::from_str(r#"{"blankHeight":12.375,"blankWidth":16.375,"stockHeight":32,"stockWidth":40,"maxPass":null,"allowRotation":true,"prioritizeMatches":false}"#).unwrap()
    }
    #[test]
    fn first_pass_and_area() {
        let r = example();
        let plans = r.plans().unwrap().plans;
        assert_eq!(plans.len(), 4);
        let first = &plans[0];
        assert!(first.rotated && first.cuts[0].vertical);
        assert_eq!(f64::from(first.cuts[0].keep), 12.375);
        assert_eq!(f64::from(first.cuts[1].pass), 12.375);
        assert_eq!(f64::from(first.offcuts[0].sheet.width), 27.625);
        for p in plans {
            assert_eq!(
                p.offcuts.iter().map(|o| o.sheet.area()).sum::<u128>(),
                r.stock_width.0 as u128 * r.stock_height.0 as u128
                    - r.blank_width.0 as u128 * r.blank_height.0 as u128
            );
        }
    }
    #[test]
    fn fit_rotation_and_pass_limit() {
        let mut r = example();
        r.max_pass = Some(r.stock_height);
        assert_eq!(r.plans().unwrap().plans.len(), 2);
        r.max_pass = Some(r.blank_height);
        assert!(r.plans().is_err());
        r.stock_width = r.blank_height;
        r.stock_height = r.blank_width;
        r.allow_rotation = false;
        assert!(r.plans().unwrap_err().contains("rotation"));
        r.allow_rotation = true;
        let result = r.plans().unwrap();
        assert_eq!(result.plans.len(), 1);
        assert!(result.plans[0].cuts.is_empty());
        r.stock_height = Len(r.stock_height.0 + 1);
        assert_eq!(r.plans().unwrap().plans[0].cuts.len(), 1);
        r.blank_width = r.blank_height;
        assert_eq!(r.plans().unwrap().plans.len(), 1);
    }
    #[test]
    fn malformed_or_invalid() {
        for value in [
            "{}",
            "null",
            "{} trailing",
            r#"{"blankHeight":1,"blankWidth":1,"stockHeight":1,"stockWidth":1,"maxPass":0,"allowRotation":true,"prioritizeMatches":false}"#,
        ] {
            assert!(mat_cut_plans(value).contains("error"));
        }
    }
    #[test]
    fn matching_priority_preserves_a_fourth_future_mat() {
        let mut r = example();
        let layouts = r.plans().unwrap();
        assert_eq!(
            layouts
                .plans
                .iter()
                .map(|p| p.extra.unwrap())
                .collect::<Vec<_>>(),
            [3, 4, 3, 4]
        );
        r.prioritize_matches = true;
        let best = r.plans().unwrap().plans.remove(0);
        assert!(!best.cuts[0].vertical);
        assert_eq!(best.extra, Some(4));
        assert_eq!(best.offcuts[0].blanks.len(), 3);
        assert_eq!(best.offcuts[1].blanks.len(), 1);
        r.max_pass = Some(r.stock_height);
        assert_eq!(r.plans().unwrap().plans[0].extra, Some(3));
    }

    #[test]
    fn metric_precision_and_bounded_fallback() {
        let mut r = example();
        r.stock_height = Len::try_from(320.0 / 25.4).unwrap();
        r.blank_height = Len::try_from(160.0 / 25.4).unwrap();
        r.stock_width = Len::try_from(400.0 / 25.4).unwrap();
        r.prioritize_matches = true;
        r.blank_width = Len::try_from(200.0 / 25.4).unwrap();
        assert_eq!(r.plans().unwrap().plans[0].extra, Some(3));
        r.blank_height = Len(1);
        let bounded = r.plans().unwrap();
        assert!(bounded.warning.is_some());
        assert!(bounded
            .plans
            .iter()
            .all(|p| p.extra.is_none() && p.offcuts.iter().all(|o| o.blanks.is_empty())));
    }
}
