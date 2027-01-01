//! Layout primitives: every page declares structure with these helpers and
//! never hard-codes absolute coordinates. All breakpoints and chrome heights
//! come from theme tokens.

use super::theme::{
    DECK_HEIGHT, FOOTER_HEIGHT, HEADER_HEIGHT, OOBE_CONTENT_WIDTH, SIDEBAR_MIN_WIDTH, SPACE_2,
};
use ratatui::layout::{Constraint, Layout, Rect};

/// Stack rectangles vertically (`[Rect; N]` in order, top to bottom).
pub fn vstack<const N: usize>(area: Rect, constraints: [Constraint; N]) -> [Rect; N] {
    Layout::vertical(constraints).areas(area)
}

/// Stack rectangles horizontally (`[Rect; N]` in order, left to right).
pub fn hstack<const N: usize>(area: Rect, constraints: [Constraint; N]) -> [Rect; N] {
    Layout::horizontal(constraints).areas(area)
}

/// Merge two vertically adjacent rectangles into one (used when the
/// now-playing page absorbs the deck area to avoid a duplicate progress bar).
pub fn merge_v(top: Rect, bottom: Rect) -> Rect {
    let y = top.y.min(bottom.y);
    let end = top.bottom().max(bottom.bottom());
    Rect {
        x: top.x.min(bottom.x),
        y,
        width: top.width.max(bottom.width),
        height: end.saturating_sub(y),
    }
}

/// A `width` x `height` rectangle centred inside `area` (clamped to `area`).
pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    }
}

/// Overlay rectangle for modal dialogs: centred, leaving one token of margin
/// on each side, with a minimum usable size.
pub fn modal(area: Rect) -> Rect {
    let margin = SPACE_2 as u16;
    let width = area
        .width
        .saturating_sub(margin * 2)
        .max(area.width.min(40));
    let height = area.height.saturating_sub(margin).max(area.height.min(10));
    centered(area, width, height)
}

/// Responsive width classes used by pages that re-flow content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Breakpoint {
    /// Narrow terminal: single column, compact chrome.
    Compact,
    /// Standard terminal: full-width single column.
    Regular,
    /// Wide terminal: multi-column detail layouts.
    Wide,
}

pub fn breakpoint(width: u16) -> Breakpoint {
    if width < SIDEBAR_MIN_WIDTH {
        Breakpoint::Compact
    } else if width < 160 {
        Breakpoint::Regular
    } else {
        Breakpoint::Wide
    }
}

/// Top-level shell: 1-row header (brand + navigation tabs + status), 2-row
/// persistent now-playing deck, full-width body and 1-row key-hint footer.
/// Total chrome height stays 4 rows for every terminal size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shell {
    pub header: Rect,
    pub deck: Rect,
    pub body: Rect,
    pub footer: Rect,
}

pub fn shell(area: Rect) -> Shell {
    let [header, deck, body, footer] = vstack(
        area,
        [
            Constraint::Length(HEADER_HEIGHT),
            Constraint::Length(DECK_HEIGHT),
            Constraint::Min(0),
            Constraint::Length(FOOTER_HEIGHT),
        ],
    );
    Shell {
        header,
        deck,
        body,
        footer,
    }
}

/// Detail-page ("now playing") structure. Wide layouts use a hero row with an
/// artwork column plus an info column and lyrics underneath; compact layouts
/// stack everything in a single column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detail {
    pub art: Option<Rect>,
    pub info: Rect,
    pub lyrics: Rect,
    /// Optional one-row rule separating the hero/info block from lyrics.
    pub divider: Option<Rect>,
    /// Usable height (rows) for the lyrics section.
    pub lyrics_height: usize,
}

pub fn detail(area: Rect, width: u16, height: u16) -> Detail {
    // "Compact" here is about the panel's inner width, not the whole
    // terminal: a 100-column terminal still has ~96 inner columns, which is
    // not enough room for the artwork + info hero row, so stack instead.
    let compact = width < 76 || height < 24;
    if compact {
        let show_art = area.height >= 22 && area.width >= 60;
        if show_art {
            let art_h = 12u16.min(area.height / 3);
            let [art_row, info, lyrics] = vstack(
                area,
                [
                    Constraint::Length(art_h),
                    Constraint::Length(8),
                    Constraint::Min(0),
                ],
            );
            let art_w = (art_h * 2 + 4).min(art_row.width);
            let art = Rect {
                x: art_row.x,
                y: art_row.y,
                width: art_w,
                height: art_row.height,
            };
            Detail {
                art: Some(art),
                info,
                lyrics,
                divider: None,
                lyrics_height: lyrics.height as usize,
            }
        } else {
            let info_h = 7u16.min(area.height);
            let [info, lyrics] = vstack(area, [Constraint::Length(info_h), Constraint::Min(0)]);
            Detail {
                art: None,
                info,
                lyrics,
                divider: None,
                lyrics_height: lyrics.height as usize,
            }
        }
    } else {
        let hero_h = (area.height * 46 / 100)
            .clamp(10, 15)
            .min(area.height.saturating_sub(6));
        let [hero, divider, lyrics] = vstack(
            area,
            [
                Constraint::Length(hero_h),
                Constraint::Length(1),
                Constraint::Min(0),
            ],
        );
        let art_w = (hero_h * 2).clamp(22, 30).min(hero.width / 3);
        let [art, gap, info] = hstack(
            hero,
            [
                Constraint::Length(art_w),
                Constraint::Length(SPACE_2 as u16),
                Constraint::Min(0),
            ],
        );
        let _ = gap;
        Detail {
            art: Some(art),
            info,
            lyrics,
            divider: Some(divider),
            lyrics_height: lyrics.height as usize,
        }
    }
}

/// Width of the OOBE content card used by the onboarding wizard.
pub fn oobe_card(area: Rect, show_figure: bool, figure_w: u16, gap: u16) -> Rect {
    let outer_w = (OOBE_CONTENT_WIDTH + 2)
        .min(area.width.saturating_sub(4))
        .max(20);
    let group_w = outer_w + if show_figure { figure_w + gap } else { 0 };
    let group_x = area.x + area.width.saturating_sub(group_w) / 2;
    let content_x = if show_figure {
        group_x + figure_w + gap
    } else {
        group_x
    };
    // Height is decided by the caller (content-dependent); width/placement by
    // the layout primitive.
    Rect {
        x: content_x,
        y: area.y,
        width: outer_w,
        height: area.height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_uses_full_width_and_keeps_chrome_height() {
        for (w, h) in [(80u16, 24u16), (120, 40), (200, 60)] {
            let s = shell(Rect::new(0, 0, w, h));
            assert_eq!(s.header.height, HEADER_HEIGHT);
            assert_eq!(s.deck.height, DECK_HEIGHT);
            assert_eq!(s.footer.height, FOOTER_HEIGHT);
            assert_eq!(
                s.header.height + s.deck.height + s.body.height + s.footer.height,
                h
            );
            assert_eq!(s.header.width, w);
            assert_eq!(s.deck.width, w);
            assert_eq!(
                s.body.height,
                h - HEADER_HEIGHT - DECK_HEIGHT - FOOTER_HEIGHT
            );
            assert_eq!(s.body.width, w);
        }
    }

    #[test]
    fn centered_modal_stays_inside_its_area_for_every_size() {
        for (w, h) in [(20u16, 6u16), (80, 24), (120, 40), (200, 60)] {
            let area = Rect::new(0, 0, w, h);
            let popup = modal(area);
            assert!(popup.width <= area.width && popup.height <= area.height);
            assert!(popup.x + popup.width <= area.right());
            assert!(popup.y + popup.height <= area.bottom());
            let c = centered(area, 10, 3);
            assert!(c.x + c.width <= area.right() && c.y + c.height <= area.bottom());
        }
    }

    #[test]
    fn detail_layout_never_overlaps_and_always_has_lyrics_space() {
        for (w, h) in [(80u16, 24u16), (120, 40), (200, 60), (60, 16)] {
            let area = Rect::new(0, 0, w, h);
            let d = detail(area, w, h);
            if let Some(art) = d.art {
                assert!(art.x + art.width <= area.right());
                assert!(art.y + art.height <= area.bottom());
                assert!(art.height > 0 && art.width > 0);
                // Art and info do not overlap vertically or horizontally.
                let overlap_x = art.x < d.info.right() && d.info.x < art.right();
                let overlap_y = art.y < d.info.bottom() && d.info.y < art.bottom();
                assert!(!(overlap_x && overlap_y), "art overlaps info at {w}x{h}");
            }
            assert!(d.lyrics.y >= d.info.y);
            if let Some(divider) = d.divider {
                assert_eq!(divider.height, 1);
                assert!(divider.y >= d.info.y);
                assert!(d.lyrics.y >= divider.bottom());
            }
        }
    }
}
