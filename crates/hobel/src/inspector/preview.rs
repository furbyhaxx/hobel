//! Session-owned paint changes. Never mutate the app's El, memo cache or motion tracks.
use crate::{Color, runtime::RuntimeCore};
use hobel_motion::NodeId;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Preview {
    fill: Option<(u64, NodeId, Color)>,
    flashes: Option<(u64, bool, bool)>,
    previous: HashMap<NodeId, [f32; 4]>,
}

impl Preview {
    pub(super) fn flash(
        &mut self,
        owner: u64,
        layout: bool,
        repaint: bool,
    ) -> Result<bool, &'static str> {
        if self.flashes.is_some_and(|f| f.0 != owner) {
            return Err("another client controls flashes");
        }
        let next = (layout || repaint).then_some((owner, layout, repaint));
        let changed = self.flashes != next;
        self.flashes = next;
        if !layout {
            self.previous = HashMap::new();
        }
        Ok(changed)
    }
    pub(super) fn disconnect(&mut self, owner: u64) -> bool {
        let reset = self.fill.take_if(|f| f.0 == owner).is_some();
        self.flash(owner, false, false).unwrap_or(false) || reset
    }
}

impl RuntimeCore {
    pub(in crate::runtime) fn inspector_fill(&self, id: NodeId) -> Option<Color> {
        let (_, target, color) = self.host.inspector.as_ref()?.preview.fill?;
        (target == id).then_some(color)
    }

    pub(super) fn preview_fill(
        &mut self,
        owner: u64,
        edit: Option<(String, String)>,
    ) -> Result<bool, &'static str> {
        let next = if let Some((path, hex)) = edit {
            let node = self
                .tree
                .nodes
                .iter()
                .find(|n| n.path == path && self.scene.presented(n.id).is_some())
                .ok_or("no presented element for path")?;
            Some((
                owner,
                node.id,
                crate::color::hex(&hex).ok_or("invalid color")?,
            ))
        } else {
            None
        };
        let preview = &mut self.host.inspector.as_mut().unwrap().preview;
        if preview.fill.is_some_and(|f| f.0 != owner) {
            return Err("another client controls fill");
        }
        let changed = preview.fill != next;
        preview.fill = next;
        Ok(changed)
    }

    // Only mark work on real paints. Leave the last marks until the next paint or reset.
    pub(super) fn paint_flashes(&mut self) {
        let Some(inspector) = self.host.inspector.as_mut() else {
            return;
        };
        let Some((_, layout, repaint)) = inspector.preview.flashes else {
            return;
        };
        let mut previous = std::mem::take(&mut inspector.preview.previous);
        const LIMIT: usize = 4096;
        previous.retain(|id, _| self.tree.node_index.contains_key(id));
        let s = self.env.scale;
        for (i, node) in self.tree.nodes.iter().enumerate().take(LIMIT) {
            let changed = layout && previous.insert(node.id, node.target) != Some(node.target);
            let painted = repaint && self.paint_reuse(i) != "kept";
            if !changed && !painted {
                continue;
            }
            let Some(rect) = self.paint.drawn.get(i) else {
                continue;
            };
            self.instances.push(crate::render::Instance {
                rect: rect.map(|v| v * s),
                radii: [0.; 4],
                border: if changed {
                    [0.1, 0.85, 1., 1.]
                } else {
                    [1., 0.35, 0.04, 1.]
                },
                fill: if painted {
                    [0.09, 0.025, 0., 0.09]
                } else {
                    [0.; 4]
                },
                params: [s, crate::render::KIND_RECT, 0., 1.],
                uv: [0.; 4],
                clip: [0., 0., self.viewport.0 * s, self.viewport.1 * s],
                fade: [0; 4],
            });
        }
        self.host.inspector.as_mut().unwrap().preview.previous = previous;
    }
}
