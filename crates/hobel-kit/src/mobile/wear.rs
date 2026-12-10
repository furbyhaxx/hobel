//! Wear OS round-screen geometry helpers and compact circular watch scaffold.

use hobel::{col, text, Align, Cx, El, ScrollSpec, TextStyle};

use crate::Kit;

/// Fraction of a circular display's diameter cut off on each side by the inscribed square:
/// `(1.0 - 1.0 / sqrt(2.0)) / 2.0 ≈ 0.1464466`.
pub const ROUND_INSET_FACTOR: f32 = 0.146_446_6;

/// Returns `[top, right, bottom, left]` logical-point insets that keep content inside the
/// inscribed square of a circular watch screen, merged element-wise with `safe_area` (for
/// display cutouts or bottom chins). Returns `safe_area` unchanged on rectangular displays.
pub fn round_screen_insets(size: (f32, f32), safe_area: [f32; 4], is_round: bool) -> [f32; 4] {
    if !is_round {
        return safe_area;
    }
    let diameter = size.0.min(size.1).max(0.0);
    let edge = (diameter * ROUND_INSET_FACTOR).ceil();
    [
        safe_area[0].max(edge),
        safe_area[1].max(edge),
        safe_area[2].max(edge),
        safe_area[3].max(edge),
    ]
}

/// Returns `[top, right, bottom, left]` insets for scrollable lists on a circular watch screen:
/// narrower horizontal padding (`~5.2%` of diameter, matching Wear OS Material list margins) paired
/// with generous vertical end-cap padding (`~22%` of diameter) so the first and last items scroll
/// cleanly into the wide center of the circle.
pub fn round_list_insets(size: (f32, f32), safe_area: [f32; 4], is_round: bool) -> [f32; 4] {
    if !is_round {
        return safe_area;
    }
    let diameter = size.0.min(size.1).max(0.0);
    let side = (diameter * 0.052).ceil();
    let cap = (diameter * 0.22).ceil();
    [
        safe_area[0].max(cap),
        safe_area[1].max(side),
        safe_area[2].max(cap),
        safe_area[3].max(side),
    ]
}

/// Compact watch-scaled root container for Wear OS and circular displays.
///
/// Wraps content in a full-screen vertical scroll viewport with round-screen end-cap and side
/// padding (when [`Cx::is_round_screen`] is true) or `safe_area` padding on rectangular watches,
/// optional centered title header, and rotary-crown scroll compatibility (since `HobelView`
/// dispatches `SOURCE_ROTARY_ENCODER` `AXIS_SCROLL` events to the center of the viewport).
pub struct WearScaffold {
    title: Option<String>,
    children: Vec<El>,
    gap: f32,
    inscribed: bool,
}

impl WearScaffold {
    /// Creates an empty watch scaffold with scrollable list padding by default.
    pub fn new() -> Self {
        Self {
            title: None,
            children: Vec::new(),
            gap: 8.0,
            inscribed: false,
        }
    }

    /// Adds a centered compact title above the list content.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets vertical spacing between items (default `8.0` pt).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }

    /// Uses strict inscribed-square padding (`ROUND_INSET_FACTOR`) on all four sides instead of
    /// scrollable list padding, for non-scrolling single-screen watch layouts (timers, controls).
    pub fn inscribed(mut self) -> Self {
        self.inscribed = true;
        self
    }

    /// Appends a child element.
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }

    /// Appends multiple child elements.
    pub fn children(mut self, items: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(items);
        self
    }

    /// Builds the watch root element using window size, safe area, and round-screen state from `cx`.
    pub fn build<S: 'static>(self, k: &Kit, cx: &Cx<S>) -> El {
        let size = cx.window_size();
        let safe = cx.safe_area();
        let round = cx.is_round_screen();
        let [top, right, bottom, left] = if self.inscribed {
            round_screen_insets(size, safe, round)
        } else {
            round_list_insets(size, safe, round)
        };

        let mut content = col()
            .key("wear-content")
            .w_full()
            .gap(self.gap)
            .pt(top)
            .pr(right)
            .pb(bottom)
            .pl(left);

        if let Some(title) = self.title {
            content = content.child(
                text(title)
                    .w_full()
                    .align(Align::Center)
                    .font(TextStyle::new(15.0, 700.0).lh(19.0))
                    .color(k.c.text_base)
                    .wrap()
                    .max_lines(2),
            );
        }
        content = content.children(self.children);

        if self.inscribed {
            col()
                .key("wear-scaffold")
                .role("main")
                .w_full()
                .h_full()
                .fill(k.c.bg_base)
                .child(content.grow(1.0).min_h(0.0).center())
        } else {
            col()
                .key("wear-scaffold")
                .role("main")
                .w_full()
                .h_full()
                .fill(k.c.bg_base)
                .child(
                    col()
                        .key("wear-scroll")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec { stick_bottom: false })
                        .child(content),
                )
        }
    }
}

impl Default for WearScaffold {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "wear_tests.rs"]
mod tests;
