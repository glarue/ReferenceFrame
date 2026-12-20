//! Maximum number of additional matching blanks in an offcut, allowing
//! different rotations after each full cut. Shared memo across all candidates.
use super::{Plan, Rect, Request};
use std::collections::HashMap;

type Layout = Vec<Rect>;
struct Search {
    w: u64,
    h: u64,
    turn: bool,
    limit: u64,
    marks: Vec<u64>,
    memo: HashMap<(u64, u64), Layout>,
    budget: usize,
}

// Keep synchronous calls bounded for pathological sizes. Never mix unknown
// counts with real ones when ranking options.
pub(super) fn populate(r: &Request, plans: &mut [Plan]) -> Option<&'static str> {
    if let Some(mut search) = Search::new(r) {
        let mut complete = true;
        for plan in plans.iter_mut() {
            let mut count = 0;
            for o in &mut plan.offcuts {
                let Some(layout) = search.solve(o.sheet.width.0, o.sheet.height.0) else {
                    complete = false;
                    break;
                };
                count += layout.len();
                o.blanks = layout;
            }
            if !complete {
                break;
            }
            plan.extra = Some(count);
        }
        if complete {
            return None;
        }
    }
    for p in plans {
        p.extra = None;
        for o in &mut p.offcuts {
            o.blanks.clear()
        }
    }
    Some("Too many possible repeat cuts to compare. Showing the largest intact offcut first.")
}

impl Search {
    fn new(r: &Request) -> Option<Self> {
        let (w, h) = (r.blank_width.0, r.blank_height.0);
        let (sw, sh) = (r.stock_width.0, r.stock_height.0);
        let max = sw.max(sh);
        if sw as u128 * sh as u128 > 256 * w as u128 * h as u128 || max / w.min(h) > 256 {
            return None;
        }
        // A tight guillotine packing spans a sum of blank sides on each axis.
        // Rounding down to these spans avoids a DP cell per unit of precision.
        let mut marks = Vec::new();
        for a in 0..=max / w {
            for b in 0..=(max - a * w) / h {
                marks.push(a * w + b * h)
            }
        }
        marks.sort_unstable();
        marks.dedup();
        Some(Self {
            w,
            h,
            turn: r.allow_rotation,
            limit: r.max_pass.map_or(max, |m| m.0),
            marks,
            memo: HashMap::new(),
            budget: 150_000,
        })
    }
    fn snap(&self, n: u64) -> u64 {
        self.marks[self.marks.partition_point(|&m| m <= n) - 1]
    }
    fn solve(&mut self, mut w: u64, mut h: u64) -> Option<Layout> {
        let direct = w >= self.w && h >= self.h;
        let rotated = self.turn && w >= self.h && h >= self.w;
        if !direct && !rotated {
            return Some(vec![]);
        }
        if (w == self.w && h == self.h) || (self.turn && w == self.h && h == self.w) {
            return Some(vec![Rect::new(0, 0, w, h)]);
        }
        if w.min(h) > self.limit {
            return Some(vec![]);
        }
        if self.limit < self.w.max(self.h) {
            // The long side cannot be cut across. Only an exact-width strip works.
            let (short, long) = (self.w.min(self.h), self.w.max(self.h));
            if h == short && w >= long && (self.turn || self.h == short) {
                return Some(
                    (0..w / long)
                        .map(|i| Rect::new(i * long, 0, long, short))
                        .collect(),
                );
            }
            if w == short && h >= long && (self.turn || self.w == short) {
                return Some(
                    (0..h / long)
                        .map(|i| Rect::new(0, i * long, short, long))
                        .collect(),
                );
            }
            return Some(vec![]);
        }
        w = self.snap(w);
        h = self.snap(h);
        if let Some(known) = self.memo.get(&(w, h)) {
            return Some(known.clone());
        }
        let (bw, bh) = if direct {
            (self.w, self.h)
        } else {
            (self.h, self.w)
        };
        // Trimming away a sliver can unlock cuts in the other direction.
        let mut best = if w > self.limit {
            self.solve(self.limit, h)?
        } else if h > self.limit {
            self.solve(w, self.limit)?
        } else {
            vec![Rect::new(0, 0, bw, bh)]
        };
        let bound = (w as u128 * h as u128 / (bw as u128 * bh as u128)) as usize;
        for vertical in [false, true] {
            let (span, pass) = if vertical { (w, h) } else { (h, w) };
            if pass > self.limit {
                continue;
            }
            for i in 1..self.marks.len() {
                let d = self.marks[i];
                if d * 2 > span || best.len() == bound {
                    break;
                }
                self.budget = self.budget.checked_sub(1)?;
                let mut a = if vertical {
                    self.solve(d, h)?
                } else {
                    self.solve(w, d)?
                };
                if a.is_empty() {
                    continue;
                }
                let mut b = if vertical {
                    self.solve(w - d, h)?
                } else {
                    self.solve(w, h - d)?
                };
                if a.len() + b.len() > best.len() {
                    for rect in &mut b {
                        if vertical {
                            rect.x.0 += d
                        } else {
                            rect.y.0 += d
                        }
                    }
                    a.extend(b);
                    best = a;
                }
            }
        }
        self.memo.insert((w, h), best.clone());
        Some(best)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::mat_planner::Len;
    #[test]
    fn matches_exhaustive_splits_and_packs_without_overlap() {
        // Independent bottom-up oracle: try every possible integer through cut.
        for (bw, bh) in [(3, 4), (4, 3), (5, 5), (3, 7), (7, 4)] {
            for turn in [false, true] {
                for limit in [2, 3, 4, 5, 7, 9, 14, 24] {
                    let mut search = Search::new(&Request {
                        stock_width: Len(24),
                        stock_height: Len(24),
                        blank_width: Len(bw),
                        blank_height: Len(bh),
                        max_pass: Some(Len(limit)),
                        allow_rotation: turn,
                        prioritize_matches: false,
                    })
                    .unwrap();
                    let mut counts = [[0; 25]; 25];
                    for w in 1..=24 {
                        for h in 1..=24 {
                            let mut count =
                                usize::from((w, h) == (bw, bh) || turn && (w, h) == (bh, bw));
                            let (i, j) = (w as usize, h as usize);
                            if h <= limit {
                                for a in 1..i {
                                    count = count.max(counts[a][j] + counts[i - a][j])
                                }
                            }
                            if w <= limit {
                                for a in 1..j {
                                    count = count.max(counts[i][a] + counts[i][j - a])
                                }
                            }
                            counts[i][j] = count;
                            let layout = search.solve(w, h).unwrap();
                            assert_eq!(
                                layout.len(),
                                count,
                                "{w}x{h} for {bw}x{bh}, limit {limit} turn {turn}"
                            );
                            for (k, r) in layout.iter().enumerate() {
                                let (x, y, u, v) = (r.x.0, r.y.0, r.width.0, r.height.0);
                                assert!(x + u <= w && y + v <= h);
                                assert!((u, v) == (bw, bh) || turn && (u, v) == (bh, bw));
                                for s in &layout[..k] {
                                    assert!(
                                        x + u <= s.x.0
                                            || y + v <= s.y.0
                                            || s.x.0 + s.width.0 <= x
                                            || s.y.0 + s.height.0 <= y
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
