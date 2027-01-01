//! Cursor-anchored scrolling shared by every list, table and overlay.
//!
//! The model has three parts:
//! * **cursor (anchor)** — the selected index (`sel`) is the single source of
//!   truth; the viewport is derived from it, never the other way around;
//! * **viewport** — [`Viewport`] / [`window_with_scrolloff`] compute `(top,
//!   count)` so the cursor stays visible with a `SCROLLOFF` row breathing
//!   margin on both sides, and the window never scrolls past the list ends;
//! * **virtualization** — callers only build rows for `top..top + count`, so
//!   rendering cost depends on the viewport height, not the list length.
//!
//! The computation is a pure function of `(sel, len, height, scrolloff)`:
//! monotonic in `sel`, no oscillation, safe for any combination of zero/one
//! lengths or tiny heights, so fast repeated keys never lose the anchor.

/// Rows kept between the cursor and the top/bottom edge of a list viewport
/// (vim `scrolloff` style). Shared by every scrolling list: songs, albums,
/// artists, favorites, queue, settings, help.
pub const SCROLLOFF: usize = 3;

/// Computed viewport window `(top, count)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub top: usize,
    pub count: usize,
}

impl Viewport {
    /// Viewport for `sel` in a list of `len` items using the shared
    /// [`SCROLLOFF`].
    pub fn new(sel: usize, len: usize, height: usize) -> Self {
        Self::with_scrolloff(sel, len, height, SCROLLOFF)
    }

    pub fn with_scrolloff(sel: usize, len: usize, height: usize, scrolloff: usize) -> Self {
        let (top, count) = window_with_scrolloff(sel, len, height, scrolloff);
        Self { top, count }
    }

    /// Visible indices, `top..top + count`.
    pub fn range(&self) -> std::ops::Range<usize> {
        self.top..self.top + self.count
    }

    /// Row of `sel` inside the viewport (`0..count`), if visible.
    pub fn row_of(&self, sel: usize) -> Option<usize> {
        if sel >= self.top && sel < self.top + self.count {
            Some(sel - self.top)
        } else {
            None
        }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Viewport window for a cursor-based list using the shared [`SCROLLOFF`].
pub fn window(sel: usize, len: usize, height: usize) -> (usize, usize) {
    window_with_scrolloff(sel, len, height, SCROLLOFF)
}

/// Returns `(top, count)` for a viewport of `height` rows over `len` items.
///
/// Invariants:
/// - `top <= len.saturating_sub(height)` (never scrolls past the end);
/// - `top == 0` when `len <= height` (short lists never scroll);
/// - the cursor is always visible: `top <= sel < top + count`;
/// - `top` is a pure, non-decreasing function of `sel` (no oscillation);
/// - at least `scrolloff` rows stay below the cursor until the list end is
///   reached; near the top/bottom the margin naturally collapses.
pub fn window_with_scrolloff(
    sel: usize,
    len: usize,
    height: usize,
    scrolloff: usize,
) -> (usize, usize) {
    let height = height.max(1);
    if len == 0 {
        return (0, 0);
    }
    if len <= height {
        return (0, len);
    }
    let sel = sel.min(len - 1);
    let margin = scrolloff.min(height.saturating_sub(1));
    let max_top = len - height;
    let top = (sel + 1 + margin).saturating_sub(height).min(max_top);
    let count = len.saturating_sub(top).min(height);
    (top, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_keeps_selection_visible_and_scrolls_with_three_row_margin() {
        assert_eq!(window(0, 100, 10), (0, 10));
        assert_eq!(window(15, 100, 10), (9, 10)); // cursor row 6, 3 rows below
        assert_eq!(window(99, 100, 10), (90, 10));
        assert_eq!(window(0, 0, 10), (0, 0));
        assert_eq!(window(5, 3, 10), (0, 3), "short list never scrolls");
        assert_eq!(window(0, 5, 0), (0, 1), "height is at least one row");
    }

    #[test]
    fn scrolloff_zero_reproduces_the_old_bottom_pinned_behaviour() {
        assert_eq!(window_with_scrolloff(0, 100, 10, 0), (0, 10));
        assert_eq!(window_with_scrolloff(9, 100, 10, 0), (0, 10));
        assert_eq!(window_with_scrolloff(10, 100, 10, 0), (1, 10));
        assert_eq!(window_with_scrolloff(15, 100, 10, 0), (6, 10));
        assert_eq!(window_with_scrolloff(99, 100, 10, 0), (90, 10));
    }

    #[test]
    fn scrolling_starts_before_the_cursor_reaches_the_bottom_edge() {
        let height = 10;
        let len = 30;
        assert_eq!(window(6, len, height), (0, 10), "still at the top edge");
        assert_eq!(window(7, len, height), (1, 10), "scrolls one line early");
        let (top, count) = window(7, len, height);
        assert_eq!(count, 10);
        let cursor_row = 7 - top;
        assert_eq!(cursor_row, 6);
        assert_eq!(
            height - 1 - cursor_row,
            SCROLLOFF,
            "margin rows below cursor"
        );
    }

    #[test]
    fn scrolloff_margin_table_matches_expected_tops() {
        let cases = [
            (0usize, 30usize, 10usize, 3usize, 0usize),
            (3, 30, 10, 3, 0),
            (6, 30, 10, 3, 0),
            (7, 30, 10, 3, 1),
            (15, 30, 10, 3, 9),
            (20, 30, 10, 3, 14),
            (26, 30, 10, 3, 20),
            (29, 30, 10, 3, 20),
            (0, 10, 10, 3, 0),
            (9, 10, 10, 3, 0),
            (0, 1, 10, 3, 0),
            (0, 30, 1, 3, 0),
            (29, 30, 1, 3, 29),
            (12, 30, 10, 0, 3),
            (12, 30, 10, 5, 8),
            (12, 30, 4, 9, 9),
        ];
        for (sel, len, height, scrolloff, expected_top) in cases {
            let (top, _count) = window_with_scrolloff(sel, len, height, scrolloff);
            if (sel, len, height, scrolloff) == (12, 30, 4, 9) {
                assert_eq!(top, 12, "margin cannot exceed height-1");
            } else {
                assert_eq!(
                    top, expected_top,
                    "sel={sel} len={len} height={height} scrolloff={scrolloff}"
                );
            }
        }
    }

    #[test]
    fn window_invariants_hold_for_every_combination() {
        for scrolloff in 0..=8usize {
            for height in 1..=25usize {
                for len in 0..=40usize {
                    let max_sel = len.saturating_sub(1);
                    for sel in 0..=max_sel {
                        let (top, count) = window_with_scrolloff(sel, len, height, scrolloff);
                        if len == 0 {
                            assert_eq!((top, count), (0, 0));
                            continue;
                        }
                        let max_top = len.saturating_sub(height);
                        assert!(top <= max_top, "top={top} max_top={max_top}");
                        if len <= height {
                            assert_eq!(top, 0, "short list must not scroll");
                            assert_eq!(count, len);
                        }
                        assert_eq!(count, len.saturating_sub(top).min(height.max(1)));
                        assert!(
                            sel >= top && sel < top + count,
                            "sel={sel} top={top} count={count} len={len} height={height}"
                        );
                        let margin = scrolloff.min(height.saturating_sub(1));
                        if len > height {
                            let cursor_row = sel - top;
                            let rows_below = count - 1 - cursor_row;
                            if rows_below < margin {
                                assert_eq!(
                                    top, max_top,
                                    "margin only collapses at the end of the list"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn top_is_monotonic_and_never_oscillates() {
        let (len, height) = (40usize, 8usize);
        let mut previous_top = 0usize;
        for sel in 0..len {
            let top = window(sel, len, height).0;
            assert!(
                top >= previous_top,
                "top went backwards at sel={sel}: {previous_top} -> {top}"
            );
            previous_top = top;
        }
        let mut sel = 0usize;
        for step in 0..100usize {
            let (top, count) = window(sel, len, height);
            assert!(sel >= top && sel < top + count, "step {step}");
            sel = (sel + 1).min(len - 1);
        }
        let bottom_window = window(sel, len, height);
        assert_eq!(bottom_window.0, len - height);
        for _ in 0..100 {
            sel = sel.saturating_sub(1);
            let (top, count) = window(sel, len, height);
            assert!(sel >= top && sel < top + count);
        }
        assert_eq!(
            window(sel, len, height),
            (0, height),
            "back at the top cleanly"
        );
        assert_eq!(window(0, len, height), (0, height));
    }

    #[test]
    fn fast_scroll_jumps_keep_the_anchor_visible_and_stable() {
        let (len, height) = (100_000usize, 30usize);
        // Simulate key-repeat storms jumping around: the anchor is always
        // inside the viewport and repeated computation is deterministic.
        let mut sel = 0usize;
        for target in [50_000usize, 99_999, 0, 12_345, 87_654, 42] {
            let step = if target > sel { 1usize } else { usize::MAX };
            // Fast scroll: jump straight to the target (like G/g/PgDn repeats).
            sel = target;
            let vp = Viewport::new(sel, len, height);
            assert!(vp.row_of(sel).is_some(), "anchor lost at sel={sel}");
            assert!(vp.top + vp.count <= len);
            assert_eq!(vp, Viewport::new(sel, len, height));
            let _ = step;
        }
        // Window height changes (terminal resize) never drop the anchor.
        for height in [1usize, 5, 24, 40, 60] {
            let vp = Viewport::new(sel, len, height);
            assert!(vp.row_of(sel).is_some(), "anchor lost at height={height}");
        }
    }

    #[test]
    fn viewport_reserves_work_for_visible_rows_only() {
        let vp = Viewport::new(50_000, 100_000, 30);
        assert_eq!(vp.range().count(), 30);
        assert!(vp.range().start <= 50_000 && vp.range().end > 50_000);
        assert_eq!(vp.row_of(50_000), Some(50_000 - vp.top));
        assert_eq!(vp.row_of(10), None);
    }
}
