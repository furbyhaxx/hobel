//! Side drawer layout and modality for caller-supplied surfaces.

use hobel::{Cx, El, Tx, col, row};

/// Physical side of a drawer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawerEdge {
    Left,
    #[default]
    Right,
}

/// Window geometry for an overlay drawer, in logical points.
#[derive(Clone, Copy, Debug)]
pub struct DrawerViewport {
    width: f32,
    insets: [f32; 4],
}

impl DrawerViewport {
    /// Reserves the window safe area, native caption band, and virtual keyboard.
    pub fn from_context<S>(cx: &Cx<S>) -> Self {
        let [top, right, bottom, left] = cx.safe_area();
        Self {
            width: cx.window_size().0,
            insets: [top.max(cx.chrome_insets().height), right, bottom.max(cx.keyboard_inset()), left],
        }
    }
}

/// An inline or modal side panel. Call the appropriate builder when the drawer is open.
pub struct Drawer {
    key: String,
    label: String,
    edge: DrawerEdge,
    width: f32,
}

impl Drawer {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self { key: key.into(), label: label.into(), edge: DrawerEdge::Right, width: 320.0 }
    }

    pub fn edge(mut self, edge: DrawerEdge) -> Self {
        self.edge = edge;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(1.0);
        self
    }

    /// Places the drawer beside the primary content in the same layout and Tab order.
    pub fn inline<S: 'static>(
        self,
        main: El,
        panel: Option<El>,
        trigger: &str,
        dismiss: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let main_key = format!("{}-main", self.key);
        let panel = panel.map(|panel| {
            panel
                .key(self.key)
                .role("region")
                .label(self.label)
                .w(self.width)
                .max_w_frac(0.55)
                .focus_return(trigger)
                .on_escape(dismiss)
        });
        let main = col().key(main_key).grow(1.0).shrink().min_w(0.0).child(main);
        match self.edge {
            DrawerEdge::Left => row().w_full().min_w(0.0).children(panel).child(main),
            DrawerEdge::Right => row().w_full().min_w(0.0).child(main).children(panel),
        }
    }

    /// Mounts a window-level drawer above its scrim. Hobel traps focus, dismisses on Escape
    /// or outside press, and returns focus to the opener when the drawer closes.
    pub fn modal<S: 'static>(
        self,
        panel: El,
        scrim: El,
        viewport: DrawerViewport,
        trigger: &str,
        layer: &mut Vec<El>,
        dismiss: impl Fn(&mut S, &mut Tx) + 'static,
    ) {
        let [top, right, bottom, left] = viewport.insets;
        let width = self.width.min((viewport.width - left - right).max(0.0));
        let (left, right) = match self.edge {
            DrawerEdge::Left => (Some(left), None),
            DrawerEdge::Right => (None, Some(right)),
        };
        layer.push(scrim.key(format!("{}-scrim", self.key)).a11y_hidden().pin(
            Some(0.0),
            Some(0.0),
            Some(0.0),
            Some(0.0),
        ));
        layer.push(
            panel
                .key(self.key)
                .role("dialog")
                .label(self.label)
                .focus_return(trigger)
                .w(width)
                .pin(left, Some(top), right, Some(bottom))
                .modal_tx(true, dismiss),
        );
    }
}
