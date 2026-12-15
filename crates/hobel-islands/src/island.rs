use crate::{IslandsTheme, IslandsTransition};
use hobel::{El, Tx, row, text};

/// A pane caption with an optional badge or eyebrow and reveal-on-focus actions.
pub struct IslandHeader {
    /// Caption of the current tool.
    pub title: String,
    /// Supplemental status or context.
    pub badge: Option<El>,
    /// Whether to show Restore rather than Maximise.
    pub maximised: bool,
}
impl IslandHeader {
    /// Renders a title and actions with keys scoped by the pane.
    pub fn build<S: 'static>(
        self,
        theme: IslandsTheme,
        key: &str,
        toggle: impl Fn(&mut S, &mut Tx) + 'static,
        hide: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let m = theme.metrics();
        row()
            .key(format!("{key}-header"))
            .w_full()
            .h(m.island_header_height * theme.text_scale())
            .hover_group()
            .center_y()
            .gap(4.)
            .px(8.)
            .child(
                text(self.title)
                    .color(theme.tokens().text_primary)
                    .font(theme.ui(13.))
                    .truncate()
                    .min_w(0.)
                    .grow(1.),
            )
            .children(self.badge)
            .child(maximise(theme, key, self.maximised, toggle))
            .child(
                theme
                    .glyph_button(&hobel_icons::X, "Hide", hide)
                    .key(format!("{key}-hide"))
                    .group_opacity(0., 1.),
            )
    }
}
pub(crate) fn maximise<S: 'static>(
    theme: IslandsTheme,
    key: &str,
    expanded: bool,
    toggle: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let (name, label, glyph) = if expanded {
        ("restore", "Restore", &hobel_icons::MINIMIZE_2)
    } else {
        ("maximise", "Maximise", &hobel_icons::MAXIMIZE_2)
    };
    let fade = theme.animation(IslandsTransition::Overlay);
    theme
        .glyph_button(glyph, label, toggle)
        .key(format!("{key}-{name}"))
        .radius(12.)
        .group_motion(fade, fade)
        .group_opacity(if expanded { 1. } else { 0. }, 1.)
}
