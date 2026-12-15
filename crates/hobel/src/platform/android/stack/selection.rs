use crate::runtime::selection::touch_ui::{Handle, TouchSelectionSnapshot};
use crate::runtime::{AppDriver, RuntimeCore};

use super::super::selection::ToolbarActions;
use super::PageStack;

impl PageStack {
    pub(crate) fn selection_snapshot(&self) -> Option<TouchSelectionSnapshot> {
        self.top_page()?.selection_snapshot()
    }

    /// Runs `f` on the top page's runtime; `None` when there is no top page or runtime.
    pub(super) fn top_core<R>(
        &mut self,
        f: impl FnOnce(&mut RuntimeCore, &mut dyn AppDriver) -> R,
    ) -> Option<R> {
        let page = self.top_page_mut()?;
        let mut f = Some(f);
        let mut out = None;
        page.with_core(&mut |core, app| out = f.take().map(|f| f(core, app)));
        out
    }

    #[cfg(target_os = "android")]
    pub(crate) fn with_spell_labels<R>(&mut self, f: impl FnOnce(Vec<&str>) -> R) -> Option<R> {
        self.top_core(|core, _| core.popup_menu().map(|menu| f(ToolbarActions::spell_labels(menu))))?
    }

    pub(crate) fn take_text_menu(&mut self, can_select_all: bool) -> Option<ToolbarActions> {
        let show = self.top_core(|core, _| core.take_text_menu())??;
        Some(ToolbarActions::from_popup_menu(&show.menu, can_select_all))
    }

    pub(crate) fn resolve_text_menu(&mut self, picked: Option<&str>) {
        self.top_core(|core, app| core.resolve_popup(app, picked).ok());
    }

    pub(crate) fn open_selection_text_menu(&mut self) -> bool {
        self.top_core(|core, app| core.open_selection_text_menu(app))
            .unwrap_or(false)
    }

    pub(crate) fn collapse_selection(&mut self) -> bool {
        self.top_core(|core, app| core.collapse_touch_selection(app))
            .unwrap_or(false)
    }

    pub(crate) fn handle_grab(&mut self, handle: Handle, x: f32, y: f32) -> bool {
        self.top_core(|core, _| core.touch_handle_grab(handle, x, y))
            .unwrap_or(false)
    }

    pub(crate) fn handle_drag(&mut self, x: f32, y: f32) -> bool {
        self.top_core(|core, app| core.touch_handle_drag(app, x, y))
            .unwrap_or(false)
    }

    pub(crate) fn handle_release(&mut self) {
        self.top_core(|core, _| core.touch_handle_release());
    }
}
