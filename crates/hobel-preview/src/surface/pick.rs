//! Resolve authored JSX ancestors in a presented preview without retaining a second layout tree.

use hobel::{Runtime, Tx};
use hobel_script::JsxSource;

use super::PreviewSurface;

/// A surface-local point tied to the host's last presented frame.
pub struct PickPoint<'a, S: 'static> {
    runtime: &'a Runtime<S>,
    point: [f32; 2],
}

impl<'a, S: 'static> PickPoint<'a, S> {
    /// `point` is measured from the surface's top left in unscaled layout points.
    pub fn new(runtime: &'a Runtime<S>, point: [f32; 2]) -> Self {
        Self { runtime, point }
    }
}

/// An opening JSX tag, relative to the bundle root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// Module path.
    pub file: String,
    /// One-based source line.
    pub line: usize,
    /// One-based UTF-16 column.
    pub column: usize,
}

/// The innermost authored element or the containing surface for blank space.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    /// Hobel path segments below the surface's insets, empty for the surface itself.
    pub key_path: Vec<String>,
    /// Surface-local `[left, top, width, height]` in points.
    pub rect: [f32; 4],
    /// JSX tag name, or `container` for the surface itself.
    pub tag: String,
    /// Nearest authored opening tag; native-only content has no source.
    pub source: Option<Source>,
}

impl Picked {
    pub(crate) fn path_in(path: &str, key: &str) -> Vec<String> {
        path.split('/')
            .skip_while(|segment| *segment != key)
            .skip(3)
            .map(str::to_owned)
            .collect()
    }

    fn from_hit(hit: &hobel::Picked, key: &str) -> Self {
        let origin = hit.data::<JsxSource>();
        let key_path = Self::path_in(hit.path(), key);
        Self {
            key_path,
            rect: hit.rect(),
            tag: origin.map_or("container", |o| &o.tag).to_owned(),
            source: origin.map(|o| Source {
                file: o.file.clone(),
                line: o.line,
                column: o.column,
            }),
        }
    }
}

impl<S: 'static> PreviewSurface<S> {
    /// With a runtime (for example in a headless host), pick synchronously in its last frame.
    pub fn pick(&self, point: PickPoint<'_, S>) -> Option<Picked> {
        let hit = point
            .runtime
            .pick_local::<JsxSource>(self.key(), point.point)?;
        Some(Picked::from_hit(&hit, self.key()))
    }

    /// In press or pointer-move handlers, pick in surface points before the next view commit.
    pub fn pick_in(
        &self,
        tx: &mut Tx,
        point: [f32; 2],
        callback: impl FnOnce(&mut S, Option<Picked>, &mut Tx) + 'static,
    ) {
        let surface = self.clone();
        tx.pick_local::<JsxSource, S>(self.key(), point, move |state, hit, tx| {
            callback(
                state,
                hit.as_ref().map(|h| Picked::from_hit(h, surface.key())),
                tx,
            );
        });
    }
}
