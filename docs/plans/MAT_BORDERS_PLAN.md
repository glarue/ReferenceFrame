# Independent mat borders and a condensed window guide

**Status:** four borders and the guide implemented 2026-12-28. The first version
used Same / Different; Equal / Paired / Custom replaces it before the public
iOS 1.20.0 release. Covers core, web and iOS.

## Why

Two controls describe the same borders: "Asymmetrical" / "Separate sides" sets
top/bottom and sides, and bottom weighting then splits top from bottom. One
control should cover both, with no arbitrary limit on which border may be larger.
The window guide also repeats one distance on four buttons when every border
is equal.

## Goals

- One control that starts simple and shows more fields only when needed: Equal,
  Paired, or Custom with Top, Bottom, Left and Right.
- Any non-negative border on any side.
- One guide choice per different distance.

Not included: double mats, more than one window, stock planner changes.
The planner uses only the blank's size.

## Approaches

| Approach | Trade-off |
|---|---|
| **Equal / Paired / Custom (chosen)** | Follows how mats are usually cut: one width, then matching pairs, then anything else. A larger bottom is Custom plus one edit |
| Same / Different with four fields (first version) | Each field is a real border, but narrower sides take four fields instead of two |
| Two pairs, each with its own split button | A larger bottom needs three fields, not four, but it adds two small controls and the state is harder to see |
| Even / Bottom-weighted / Custom | Weighting is easier to find, but it is still a special case of Custom |
| Top, Bottom and Sides only | Smaller change, but the same labels and guide would be reworked again for left/right |

## Behaviour

### Borders control

    Borders   [ Equal | Paired | Custom ]
    Equal       Width
    Paired      Top & bottom   Left & right
    Custom      Top            Bottom
                Left           Right

- Editing one field leaves the others alone. The frame grows or shrinks by that
  amount.
- Moving toward Custom keeps every border. Moving to Paired uses the top border
  for top and bottom, and the left border for both sides. Moving to Equal uses
  the top border everywhere. Undo restores the previous borders and option.
- Opening a design, saved configuration or share link picks the simplest option
  that shows its borders: 3/3/2/2 is Paired, 2/2.5/2/2 is Custom.
- While editing, the option stays put even if borders happen to match. It moves
  by itself only when the borders need more fields, for example after "Fit an
  existing frame".
- Existing weighted designs open as Custom with their true borders and an
  unchanged frame size.
- Changing the artwork's orientation leaves each border on its side, as now.
- "Fit an existing frame" keeps the differences between opposite borders and
  resizes the rest. If a border would go below zero, it explains why and changes
  nothing.

### Window guide

Edges with equal distances share one choice:

    2 / 2 / 2 / 2           All four edges (no buttons)
    3 / 3 / 2 / 2           Top & bottom | Left & right
    2 / 2.5 / 2 / 2         Top, left & right | Bottom
    all different           Top | Bottom | Left | Right

(Listed as top / bottom / left / right.)

- Edge names always mean the finished mat seen from the front. Face down with
  the top up, the front's left edge is on the right.
- The diagram marks TOP and LEFT on the back, and the text says to mark both.
  When all four are equal, only TOP is marked.
- A group shows one diagram, for its first edge, and says to repeat the setting
  for the others.

### Labels

Results, cut list, PDF, copied text, plan diagram and Workbench use the same
grouping. "Raised" and "Window shifted up" are removed. Workbench says "Centered"
or "Off-center" and lists the distances.

## Data

`mat_width_top_bottom` and `mat_width_sides` remain the average of each pair, so
frame size, cut list, blank, weight and hanging code do not change.

- `mat_bottom_weight` may be negative: top = average - weight, bottom = average + weight.
- New `mat_right_weight` works the same way: left = average - weight, right = average + weight.
  Missing means 0.
- Each weight is limited to its average, so no border is negative.
- `symmetrical_mat` is true only for Equal. A design with a nonzero weight is
  never flattened.
- The option itself is not saved or shared; it is worked out from the borders.
  Only the undo history remembers it.
- The conversion between four borders and stored values, and the grouping of
  equal edges, live in core. `MatCuts` gains `left` and `right` in place of `sides`.

Share links:

| Design | Format |
|---|---|
| Centered | v2, unchanged |
| Larger bottom only | v3, unchanged |
| Larger top, or left and right differ | new v4 with two signed offsets |

All older links still open. A web page cached from before the release rejects a v4
link instead of drawing it incorrectly.

Saved designs and backups gain one optional field. Loading a saved configuration
without it centers left/right instead of inheriting the open design's offset.
An older app version restoring a newer backup ignores the field, so left/right
offsets are lost there.

## Checks

- Existing golden SVGs and v0-v3 link fixtures pass unchanged.
- New golden SVGs: larger top, larger right, all four different, and a zero
  border, in portrait and landscape, with no overlapping labels.
- Window guide: start from the window seen from the front, flip and rotate the
  board by independent geometry, and compare every edge on both platforms.
  Include left and right unequal, which today's tests cannot catch.
- Four borders round-trip through storage, links, history, backup and undo.
- Web tests, Flutter tests and the iOS simulator workshop flow.

## Left to the builder

Function names, field layout on narrow screens, diagram label placement, and
whether iOS keeps preset chips on all four fields.
