//! Web page frames (`El::web_frame`, [`web_frame`]): a sandboxed browser `<iframe>` that follows
//! its element's box on the web.
//!
//! The canvas can't draw a web page, so on `wasm32` the page lives in an `<iframe>` laid over the
//! canvas. It follows the element through layout, scrolling, resizing and zoom, is cut by its
//! scroll views and other rectangular clips, and is removed when the element unmounts. Because a
//! DOM element can't sit between two canvas draw calls, the frame hides while one of the app's
//! overlays (a popover, menu, dialog or raised panel) lies above it, and the element's own canvas
//! paint (its fill, border and children) shows instead. While a modal elsewhere in the app is
//! open, the frame stays visible but passes the pointer to the app.
//!
//! On native targets nothing shows a web page: the element draws its own fill, border and
//! children, and [`web_frame_supported`] returns `false`, so an app can offer to open the page in
//! the browser instead.

use std::fmt::Write as _;
use std::sync::Arc;

use hobel_motion::NodeId;
use serde_json::{Map, Value, json};

use crate::el::El;
use crate::runtime::Runtime;

/// Whether this build can show [`El::web_frame`] pages: `true` on the web (`wasm32`), `false` on
/// native targets, where the element draws only its own paint and an app offers to open the
/// page in the browser.
#[must_use]
pub const fn web_frame_supported() -> bool {
    cfg!(target_arch = "wasm32")
}

/// One permission the `sandbox` attribute of a [`WebFrame`] grants its page (a token of the HTML
/// `sandbox` attribute).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WebFramePermission {
    /// `allow-scripts`: the page runs JavaScript.
    Scripts,
    /// `allow-forms`: the page submits forms.
    Forms,
    /// `allow-same-origin`: the page keeps its own origin (cookies, storage, same-origin access
    /// to the host page when the URL shares its origin). Together with [`Self::Scripts`] a
    /// same-origin page can remove its own sandbox.
    SameOrigin,
    /// `allow-popups`: the page opens new windows.
    Popups,
    /// `allow-popups-to-escape-sandbox`: windows the page opens are not sandboxed.
    PopupsToEscapeSandbox,
    /// `allow-modals`: the page shows `alert`, `confirm`, `prompt` and print dialogs.
    Modals,
    /// `allow-downloads`: the page starts downloads.
    Downloads,
    /// `allow-top-navigation-by-user-activation`: a click in the page navigates the app's tab.
    TopNavigationByUserActivation,
    /// `allow-pointer-lock`: the page locks the pointer.
    PointerLock,
}

impl WebFramePermission {
    const ALL: [Self; 9] = [
        Self::Scripts,
        Self::Forms,
        Self::SameOrigin,
        Self::Popups,
        Self::PopupsToEscapeSandbox,
        Self::Modals,
        Self::Downloads,
        Self::TopNavigationByUserActivation,
        Self::PointerLock,
    ];

    /// The `sandbox` attribute token (`"allow-scripts"`, ...).
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::Scripts => "allow-scripts",
            Self::Forms => "allow-forms",
            Self::SameOrigin => "allow-same-origin",
            Self::Popups => "allow-popups",
            Self::PopupsToEscapeSandbox => "allow-popups-to-escape-sandbox",
            Self::Modals => "allow-modals",
            Self::Downloads => "allow-downloads",
            Self::TopNavigationByUserActivation => "allow-top-navigation-by-user-activation",
            Self::PointerLock => "allow-pointer-lock",
        }
    }

    const fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// The permissions of a [`WebFrame`]'s `sandbox` attribute. The frame always carries the
/// attribute; what it doesn't allow, the page can't do.
///
/// [`WebFrameSandbox::STRICT`] (the default) lets the page run scripts and submit forms, in an
/// opaque origin of its own, without popups, dialogs, downloads, or navigating the app's tab.
///
/// ```
/// use hobel::{WebFramePermission, WebFrameSandbox};
///
/// let sandbox = WebFrameSandbox::STRICT.allow(WebFramePermission::Modals);
/// assert_eq!(sandbox.attribute(), "allow-scripts allow-forms allow-modals");
/// assert_eq!(WebFrameSandbox::LOCKED.attribute(), "");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WebFrameSandbox(u16);

impl WebFrameSandbox {
    /// An empty `sandbox` attribute: no scripts, no forms, an opaque origin.
    pub const LOCKED: Self = Self(0);
    /// `allow-scripts allow-forms`: scripts and forms run in an opaque origin.
    pub const STRICT: Self = Self::LOCKED
        .allow(WebFramePermission::Scripts)
        .allow(WebFramePermission::Forms);

    /// This sandbox with `permission` granted.
    #[must_use]
    pub const fn allow(self, permission: WebFramePermission) -> Self {
        Self(self.0 | permission.bit())
    }

    /// This sandbox with `permission` withdrawn.
    #[must_use]
    pub const fn deny(self, permission: WebFramePermission) -> Self {
        Self(self.0 & !permission.bit())
    }

    /// Whether `permission` is granted.
    #[must_use]
    pub const fn allows(self, permission: WebFramePermission) -> bool {
        self.0 & permission.bit() != 0
    }

    /// The `sandbox` attribute value: the granted tokens, space-separated.
    #[must_use]
    pub fn attribute(self) -> String {
        let mut out = String::new();
        for p in WebFramePermission::ALL
            .into_iter()
            .filter(|&p| self.allows(p))
        {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(p.token());
        }
        out
    }
}

impl Default for WebFrameSandbox {
    fn default() -> Self {
        Self::STRICT
    }
}

/// What an [`El::web_frame`] shows: the page URL, its sandbox and its accessible title.
///
/// ```
/// use hobel::{WebFrame, WebFrameSandbox, el};
///
/// let frame = el()
///     .key("preview")
///     .size(390.0, 844.0)
///     .web_frame(WebFrame::new("https://preview.example.com/p/home.html").title("Home screen"));
/// # let _ = frame;
/// let _ = WebFrame::new("/docs/").sandbox(WebFrameSandbox::LOCKED);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebFrame {
    url: String,
    sandbox: WebFrameSandbox,
    title: Option<String>,
}

impl WebFrame {
    /// A frame showing `url` (`http:`, `https:`, or a relative URL) under
    /// [`WebFrameSandbox::STRICT`].
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            sandbox: WebFrameSandbox::STRICT,
            title: None,
        }
    }

    /// Sets the frame's `sandbox` permissions.
    #[must_use]
    pub fn sandbox(mut self, sandbox: WebFrameSandbox) -> Self {
        self.sandbox = sandbox;
        self
    }

    /// Sets the frame's accessible title (the `<iframe title>` screen readers announce).
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

impl From<&str> for WebFrame {
    fn from(url: &str) -> Self {
        Self::new(url)
    }
}

impl From<String> for WebFrame {
    fn from(url: String) -> Self {
        Self::new(url)
    }
}

/// Stored on `VisualCold` for `El::web_frame`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WebFrameSpec {
    pub(crate) url: Arc<str>,
    pub(crate) sandbox: WebFrameSandbox,
    pub(crate) title: Option<Arc<str>>,
}

/// A new element showing `frame` ([`El::web_frame`]).
#[must_use]
pub fn web_frame(frame: impl Into<WebFrame>) -> El {
    crate::el::el().web_frame(frame)
}

impl El {
    /// Shows the web page of `frame` in this element's box, in a sandboxed `<iframe>` on the web.
    ///
    /// The frame follows the element through layout, scrolling, resizing and zoom, is cut by
    /// enclosing scroll views and clips, takes the element's corner radii, sits inside its
    /// border, and is removed when the element unmounts. It takes the pointer, keys and focus
    /// while the user works in it. It hides while an app overlay (anchored popover or menu, a
    /// modal dialog, a [`El::raise`]d panel, or a filled layer covering it) lies above it, and
    /// passes the pointer to the app while a modal elsewhere is open. The element's fill, border
    /// and children are its placeholder: they show while the page is hidden and on native
    /// targets, where [`web_frame_supported`] is `false` and nothing loads `url`.
    ///
    /// Accepts `http:`, `https:` and relative URLs (not scheme-relative `//...`); other URLs are
    /// ignored and the element draws only its placeholder. The sandbox defaults to
    /// [`WebFrameSandbox::STRICT`]; changing it reloads the page.
    ///
    /// A wheel over the page scrolls the page, not an enclosing Hobel scroll view, and canvas
    /// effects (blur, shaders, tint) don't apply to it.
    #[must_use]
    pub fn web_frame(mut self, frame: impl Into<WebFrame>) -> Self {
        let WebFrame {
            url,
            sandbox,
            title,
        } = frame.into();
        let valid = crate::open_url::check_embed_url(&url).ok();
        if valid.is_some() || !self.vis.cold.is_empty() {
            self.vis.cold_mut().web_frame = valid.map(|u| {
                std::rc::Rc::new(WebFrameSpec {
                    url: Arc::from(u),
                    sandbox,
                    title: title.map(Arc::from),
                })
            });
        }
        self
    }
}

/// How a mounted [`El::web_frame`] shows this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WebFrameState {
    /// The page shows and takes input.
    Shown,
    /// The page shows, and the pointer goes to the app: a modal elsewhere in the app is open.
    Inert,
    /// An app overlay lies above the page: the page hides (staying loaded) and the element's
    /// placeholder shows.
    Covered,
    /// The element is scrolled or clipped out of sight, or fully transparent: the page hides and
    /// stays loaded.
    OutOfView,
}

/// One mounted [`El::web_frame`] in the current frame, in paint order and CSS pixels.
///
/// Coordinates are in viewport CSS pixels for full-viewport and inline canvases, and in document
/// CSS pixels for `App::web_document`.
#[derive(Clone, Debug, PartialEq)]
pub struct WebFrameDraw {
    /// Stable node identity across frames; the web bridge keeps one `<iframe>` per id, so the
    /// page never reloads while the element stays mounted.
    pub id: NodeId,
    /// Validated page URL (`http:`, `https:`, or a relative URL).
    pub url: Arc<str>,
    /// The frame's `sandbox` permissions.
    pub sandbox: WebFrameSandbox,
    /// Accessible title of the frame.
    pub title: Option<Arc<str>>,
    /// How the frame shows this frame.
    pub state: WebFrameState,
    /// Page box `[x, y, width, height]` in CSS pixels, inset inside any visible border. Kept from
    /// the last shown frame while [`WebFrameState::OutOfView`].
    pub rect: [f32; 4],
    /// Corner radii `[top_left, top_right, bottom_right, bottom_left]` in CSS pixels.
    pub radii: [f32; 4],
    /// Visible part `[x, y, width, height]` in CSS pixels when enclosing clips cut into the
    /// page box, or `None` when the page is wholly inside its clips.
    pub clip: Option<[f32; 4]>,
    /// Corner radii of the innermost enclosing rounded clip when it is the one cutting the page,
    /// `[top_left, top_right, bottom_right, bottom_left]` in CSS pixels.
    pub clip_radii: [f32; 4],
    /// Composed opacity in `0.0..=1.0`.
    pub opacity: f32,
    /// Composed CSS 2D affine matrix `[a, c, b, d, e, f]` when rotated, or `None` when upright.
    pub transform: Option<[f32; 6]>,
}

impl<S> Runtime<S> {
    /// Mounted [`El::web_frame`] elements in the last built frame, in paint order and CSS pixels.
    pub fn web_frames(&self) -> &[WebFrameDraw] {
        self.core().paint.web_frames.draws()
    }
}

#[inline]
fn round2(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

#[inline]
fn round4(v: f32) -> f64 {
    (f64::from(v) * 10_000.0).round() / 10_000.0
}

/// The CSS `clip-path` of `d` in its own box, or `None` when nothing cuts it. A clip corner whose
/// edges lie outside the page box doesn't round the page's corner.
fn clip_path(d: &WebFrameDraw) -> Option<String> {
    let c = d.clip?;
    if d.transform.is_some() {
        return None;
    }
    let [x, y, w, h] = d.rect;
    let [top, right, bottom, left] = [
        c[1] - y,
        x + w - (c[0] + c[2]),
        y + h - (c[1] + c[3]),
        c[0] - x,
    ];
    let mut css = String::with_capacity(64);
    write!(
        css,
        "inset({}px {}px {}px {}px",
        round2(top.max(0.0)),
        round2(right.max(0.0)),
        round2(bottom.max(0.0)),
        round2(left.max(0.0))
    )
    .ok();
    let inside = |a: f32, b: f32| a >= -0.5 && b >= -0.5;
    let [tl, tr, br, bl] = d.clip_radii;
    let radii = [
        if inside(top, left) { tl } else { 0.0 },
        if inside(top, right) { tr } else { 0.0 },
        if inside(bottom, right) { br } else { 0.0 },
        if inside(bottom, left) { bl } else { 0.0 },
    ];
    if radii.iter().any(|&v| v > 0.05) {
        let [a, b, c, e] = radii.map(round2);
        write!(css, " round {a}px {b}px {c}px {e}px").ok();
    }
    css.push(')');
    Some(css)
}

/// Serializes `draws` for `bridge.js::syncWebFrames`.
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
pub(crate) fn to_json(draws: &[WebFrameDraw]) -> String {
    if draws.is_empty() {
        return "[]".into();
    }
    let items: Vec<Value> = draws
        .iter()
        .map(|d| {
            let mut obj = Map::with_capacity(10);
            obj.insert("id".into(), Value::String(d.id.0.to_string()));
            obj.insert("u".into(), Value::String(d.url.to_string()));
            obj.insert("sb".into(), Value::String(d.sandbox.attribute()));
            if let Some(t) = &d.title {
                obj.insert("t".into(), Value::String(t.to_string()));
            }
            let state = match d.state {
                WebFrameState::Shown => None,
                WebFrameState::Inert => Some("inert"),
                WebFrameState::Covered => Some("covered"),
                WebFrameState::OutOfView => Some("hidden"),
            };
            if let Some(s) = state {
                obj.insert("s".into(), Value::String(s.into()));
            }
            obj.insert("r".into(), json!(d.rect.map(round2)));
            if d.radii.iter().any(|&v| v > 0.05) {
                obj.insert("rad".into(), json!(d.radii.map(round2)));
            }
            if let Some(cp) = clip_path(d) {
                obj.insert("cp".into(), Value::String(cp));
            }
            if d.opacity < 0.999 {
                obj.insert(
                    "o".into(),
                    json!((f64::from(d.opacity) * 1000.0).round() / 1000.0),
                );
            }
            if let Some(m) = d.transform {
                obj.insert(
                    "m".into(),
                    json!([
                        round4(m[0]),
                        round4(m[1]),
                        round4(m[2]),
                        round4(m[3]),
                        round2(m[4]),
                        round2(m[5]),
                    ]),
                );
            }
            Value::Object(obj)
        })
        .collect();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
}

#[cfg(test)]
#[path = "web_frame_tests.rs"]
mod tests;
