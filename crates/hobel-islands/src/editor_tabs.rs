use crate::{
    IslandsShell, IslandsTheme,
    island::maximise,
    shell::{Access, pane_key},
};
use hobel::{Drag, El, Phase, Tx, el, icon, row, text};
use hobel_kit::shell::{DockNodeId, DockTabId, DropZone, MaximiseTarget};

/// Document metadata independent of the persisted tab arrangement.
#[derive(Default)]
pub struct EditorTab {
    /// Document name.
    pub title: String,
    /// Show the unsaved indicator.
    pub dirty: bool,
    /// Show a pin beside the name.
    pub pinned: bool,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Preview {
    leaf: DockNodeId,
    zone: DropZone,
    size: [f32; 2],
}
/// The tab strip of one editor group.
pub struct EditorTabs<'a> {
    /// Target of split and maximise actions.
    pub leaf: DockNodeId,
    /// Current visual order.
    pub tabs: &'a [DockTabId],
    /// Selected document.
    pub active: Option<DockTabId>,
}
impl EditorTabs<'_> {
    /// Builds a scrolling tab list with a fixed maximise pill.
    pub fn build<S: 'static>(
        &self,
        shell: &IslandsShell<'_, S>,
        theme: IslandsTheme,
        tab: impl Fn(DockTabId) -> EditorTab,
    ) -> El {
        let t = theme.tokens();
        let m = theme.metrics();
        let target = MaximiseTarget::Leaf(self.leaf);
        let key = pane_key(&shell.key, target);
        let mut list = row()
            .h_full()
            .grow(1.)
            .min_w(0.)
            .scroll_x()
            .role("tablist")
            .label("Editor tabs")
            .focus_group();
        for &id in self.tabs {
            let info = tab(id);
            let selected = self.active == Some(id);
            let ink = if selected { t.selection_ink } else { t.text_secondary };
            let access = shell.access.clone();
            let scope = shell.key.clone();
            let drag = access.clone();
            let mut button = row()
                .center_y()
                .gap(6.)
                .h_full()
                .px(8.)
                .role("tab")
                .focusable(true)
                .label(info.title.clone())
                .focus_selected(selected)
                .key(format!("{}-tab-{}", shell.key, id.0))
                .on_press(move |s: &mut S| {
                    access(s).model.activate_tab(id);
                });
            if !shell.expanded() {
                button =
                    button.on_drag(move |s: &mut S, event: &mut Drag, tx| drag_tab(&drag, &scope, id, s, event, tx));
            }
            if info.pinned {
                button = button.child(icon(&hobel_icons::PIN, 14.).color(ink));
            }
            button = button.child(text(info.title.clone()).font(theme.ui(13.)).color(ink));
            if info.dirty {
                button = button.child(el().size(6., 6.).radius(3.).fill(ink));
            }
            button = button.description(match (info.pinned, info.dirty) {
                (true, true) => "Pinned, unsaved",
                (true, false) => "Pinned",
                (false, true) => "Unsaved",
                _ => "",
            });
            let close = shell.close.clone();
            let access = shell.access.clone();
            let close = theme
                .glyph_button(
                    &hobel_icons::X,
                    format!("Close {}", info.title),
                    move |s: &mut S, tx| {
                        if let Some(close) = &close {
                            close(s, id, tx);
                        } else {
                            access(s).close(id);
                        }
                    },
                )
                .key(format!("{}-close-{}", shell.key, id.0));
            let close = if selected && theme.is_forced_colors() {
                close.fill(t.island)
            } else {
                close
            };
            let item = row()
                .center_y()
                .h_full()
                .pr(4.)
                .radius(m.row_radius)
                .child(button)
                .child(close);
            list = list.child(if selected {
                item.fill(t.selection)
            } else {
                theme.interactive(item)
            });
        }
        row()
            .key(format!("{key}-tabs"))
            .hover_group()
            .w_full()
            .center_y()
            .h(m.tab_height * theme.text_scale())
            .pr(4.)
            .child(list)
            .child(maximise(theme, &key, shell.expanded(), shell.toggle(target)))
    }
    /// Adds the current split/merge preview above the whole pane without intercepting drops.
    pub fn overlay<S>(&self, shell: &IslandsShell<'_, S>, theme: IslandsTheme, pane: El) -> El {
        let Some(preview) = shell.state.preview.filter(|p| p.leaf == self.leaf) else {
            return pane;
        };
        let [w, h] = preview.size;
        let [x, y, w, h] = preview.zone.preview_rect([0., 0., w, h]);
        let t = theme.tokens();
        let mut mark = el()
            .key(format!("{}-drop-preview", shell.key))
            .absolute(x, y)
            .size(w, h)
            .radius(theme.metrics().tile_radius)
            .border(2., t.border_focus)
            .inert();
        if !theme.is_forced_colors() {
            mark = mark.fill(t.accent.alpha(0.22));
        }
        pane.child(mark)
    }
}
fn drag_tab<S: 'static>(access: &Access<S>, scope: &str, id: DockTabId, s: &mut S, event: &Drag, tx: &mut Tx) {
    if event.cancelled() || event.phase == Phase::Down {
        access(s).preview = None;
        return;
    }
    if access(s).preview.is_none() && event.dx.abs().max(event.dy.abs()) < 4. {
        tx.live_only();
        return;
    }
    let finish = event.phase == Phase::Up;
    let point = event.window_point();
    let prefix = format!("{scope}-leaf-");
    let access = access.clone();
    let key = scope.to_owned();
    tx.elements_at_in(scope.to_owned(), point[0], point[1], move |s: &mut S, hits, tx| {
        let state = access(s);
        let next = hits.iter().find_map(|hit| {
            let leaf = DockNodeId(hit.key()?.strip_prefix(&prefix)?.parse().ok()?);
            let rect = hit.rect();
            let zone = DropZone::hit_test(rect, point)?;
            if matches!(state.model.root().find(leaf),Some(hobel_kit::shell::DockNode::Tabs{tabs,..}) if tabs==&[id]) {
                return None;
            }
            Some(Preview {
                leaf,
                zone,
                size: [rect[2], rect[3]],
            })
        });
        if finish {
            state.preview = None;
            if let Some(p) = next
                && state.model.dock_tab(id, p.leaf, p.zone)
                && let Some(target) = state.model.focused_pane()
            {
                tx.focus(pane_key(&key, target), true);
            }
        } else if state.preview != next {
            state.preview = next;
            tx.instant();
        } else {
            tx.live_only();
        }
    });
}
