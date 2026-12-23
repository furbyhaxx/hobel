//! The dump is a preorder element table with parent indices and a nested AccessKit tree.

use hobel::theme::{srgb_decode, srgb_encode};
use hobel::{Color, color};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub(super) struct Rect(pub f32, pub f32, pub f32, pub f32);

impl Rect {
    pub fn right(self) -> f32 {
        self.0 + self.2
    }
    pub fn bottom(self) -> f32 {
        self.1 + self.3
    }
    pub fn area(self) -> f32 {
        self.2.max(0.0) * self.3.max(0.0)
    }
    pub fn intersect(self, other: Self) -> Self {
        let x = self.0.max(other.0);
        let y = self.1.max(other.1);
        Self(
            x,
            y,
            (self.right().min(other.right()) - x).max(0.0),
            (self.bottom().min(other.bottom()) - y).max(0.0),
        )
    }
    pub fn overflows(self, width: f32) -> bool {
        self.0 < -1.0 || self.right() > width + 1.0
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Access {
    pub role: String,
    pub key: String,
    pub name: String,
    pub bounds: Rect,
    pub actions: Vec<String>,
    pub states: Vec<String>,
    pub children: Vec<Access>,
}

impl Access {
    pub fn disabled(&self) -> bool {
        self.states
            .iter()
            .any(|s| matches!(s.as_str(), "disabled" | "hidden"))
    }
    pub fn clicks(&self) -> bool {
        self.actions.iter().any(|a| a == "click")
    }
    pub fn scrolls(&self) -> bool {
        self.role == "scroll-view" || self.actions.iter().any(|a| a == "set-scroll-offset")
    }
    pub fn horizontal(&self) -> bool {
        self.actions
            .iter()
            .any(|a| matches!(a.as_str(), "scroll-left" | "scroll-right"))
    }

    fn scroll_for(&self, el: &Element, horizontal: bool) -> bool {
        let same_node = if let Some(key) = &el.key {
            key == &self.key
        } else {
            self.bounds == el.rect
        };
        same_node
            && if horizontal {
                self.horizontal()
            } else {
                self.scrolls()
            }
            || self
                .children
                .iter()
                .any(|child| child.scroll_for(el, horizontal))
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Style {
    pub size: f32,
    pub weight: f32,
    pub line_height: f32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Layout {
    pub position: String,
    pub direction: String,
}

fn one() -> f32 {
    1.0
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Element {
    pub path: String,
    pub parent: Option<usize>,
    pub key: Option<String>,
    #[serde(default)]
    pub role: String,
    pub rect: Rect,
    pub visible: Option<Rect>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub text_style: Style,
    pub truncated: Option<bool>,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub fill: String,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default = "one")]
    pub layer_opacity: f32,
    #[serde(default)]
    pub inert: bool,
    #[serde(default)]
    pub exiting: bool,
    #[serde(default)]
    pub clips: bool,
    #[serde(default, rename = "box")]
    pub layout: Layout,
    #[serde(default)]
    pub accessibility: Access,
    pub image: Option<serde::de::IgnoredAny>,
    pub gradient: Option<serde::de::IgnoredAny>,
    pub video: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    pub backdrop_blur: f32,
}

impl Element {
    pub fn id(&self) -> &str {
        self.key.as_deref().unwrap_or(&self.path)
    }
    pub fn excerpt(&self) -> &str {
        if !self.text.is_empty() {
            &self.text
        } else if !self.label.is_empty() {
            &self.label
        } else {
            &self.accessibility.name
        }
    }
    pub fn is_button(&self) -> bool {
        self.role == "button" || self.accessibility.role == "button"
    }
    pub fn is_input(&self) -> bool {
        matches!(self.role.as_str(), "textbox" | "text-input" | "searchbox")
            || self.accessibility.role == "text-input"
    }
    pub fn is_scroll(&self) -> bool {
        self.accessibility.scrolls() || self.role == "scroll-view"
    }
    pub fn horizontal(&self) -> bool {
        self.accessibility.horizontal()
            || self.role == "scroll-view" && self.layout.direction == "Row"
    }
    pub fn painted(&self) -> Rect {
        self.visible.unwrap_or(self.rect)
    }
    pub fn solid(&self) -> Option<Color> {
        parse_color(&self.fill)
    }
}

/// Windows blend translucent colours sRGB-encoded, so the checks do too.
fn encoded(c: Color) -> [f32; 4] {
    [
        srgb_encode(c.r) * c.a,
        srgb_encode(c.g) * c.a,
        srgb_encode(c.b) * c.a,
        c.a,
    ]
}

fn decoded([r, g, b, a]: [f32; 4]) -> Color {
    Color {
        r: srgb_decode(r),
        g: srgb_decode(g),
        b: srgb_decode(b),
        a,
    }
}

/// `top` painted on the opaque `under`.
pub(super) fn painted(top: Color, under: Color) -> Color {
    decoded(color::over(encoded(top), encoded(under)))
}

pub(super) fn parse_color(s: &str) -> Option<Color> {
    if s.is_ascii() { color::hex(s) } else { None }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tree {
    pub viewport: [f32; 2],
    #[serde(default)]
    pub safe_area: [f32; 4],
    pub elements: Vec<Element>,
    #[serde(default)]
    pub accessibility: Access,
}

impl Tree {
    pub fn screen(&self) -> Rect {
        Rect(0.0, 0.0, self.viewport[0], self.viewport[1])
    }

    pub fn scroll_ancestor(&self, i: usize, horizontal: bool) -> bool {
        self.ancestors(i).skip(1).any(|(_, el)| {
            let scroll = if horizontal {
                el.horizontal()
            } else {
                el.is_scroll()
            };
            // Older dumps only include scroll actions in the separate accessibility tree.
            scroll
                || el.clips
                    && el.accessibility.role.is_empty()
                    && self.accessibility.scroll_for(el, horizontal)
        })
    }
    pub fn ancestors(&self, i: usize) -> impl Iterator<Item = (usize, &Element)> {
        std::iter::successors(Some(i), |&n| self.elements[n].parent.filter(|&p| p < n))
            .map(|n| (n, &self.elements[n]))
    }
    pub fn background(&self, i: usize) -> Option<Color> {
        let mut c = [0.0; 4];
        for (_, el) in self.ancestors(i) {
            if el.image.is_some()
                || el.gradient.is_some()
                || el.video.is_some()
                || el.backdrop_blur > 0.0
            {
                return None;
            }
            if el.fill.is_empty() {
                continue;
            }
            c = color::over(c, encoded(el.solid()?));
            if c[3] > 0.999 {
                return Some(decoded(c));
            }
        }
        None
    }
}
