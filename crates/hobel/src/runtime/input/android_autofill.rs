//! Samples and edits the text inputs exposed by Android's virtual autofill tree.

use zeroize::Zeroizing;

use crate::platform::android::autofill::{Bounds, Sample, Submission, Target, hints};
use crate::platform::android::editor::{self, TYPE_CLASS_TEXT};
use crate::runtime::{AppDriver, RuntimeCore, intersect, merge};
use crate::{Autofill, InputMode};
use hobel_motion::NodeId;

impl RuntimeCore {
    fn android_autofill_scope(&self, i: usize) -> NodeId {
        let ancestor = std::iter::successors(self.tree.nodes[i].parent, |&p| self.tree.nodes[p].parent)
            .find(|&p| matches!(self.tree.nodes[p].role, "form" | "dialog" | "alertdialog"));
        self.tree.nodes[ancestor.unwrap_or_else(|| self.app_root())].id
    }

    fn android_autofill_target(&self, i: usize) -> Option<Target> {
        let node = &self.tree.nodes[i];
        let input = node.input.as_deref()?;
        let hint = input.autofill?;
        if hints(hint).is_empty() || input.access.is_none() || !self.can_focus(i)
            || self.subtree_unmounted(i) || self.is_node_read_only(i)
        {
            return None;
        }
        Some(Target { node: node.id, hint, secure: input.edit.is_secure() })
    }

    pub(crate) fn android_autofill_focus(&self) -> Option<(NodeId, Option<NodeId>)> {
        let i = self.focused_index()?;
        Some((self.android_autofill_scope(i), self.android_autofill_target(i).map(|target| target.node)))
    }

    pub(crate) fn android_autofill_fields(&self, scope: NodeId) -> impl Iterator<Item = Sample<'_>> {
        let scale = self.env.scale;
        let viewport = [0.0, 0.0, self.viewport.0 * scale, self.viewport.1 * scale];
        self.tree.nodes.iter().enumerate().filter_map(move |(i, node)| {
            let target = self.android_autofill_target(i)?;
            if self.android_autofill_scope(i) != scope { return None; }
            let input = node.input.as_deref()?;
            let rect = self.hit_screen_rect(node.id, self.drawn_box(i)).map(|v| v * scale);
            let clip = intersect(viewport, self.screen_clip_of_parent(node.parent));
            let visible = intersect(rect, clip);
            let is_password = matches!(target.hint, Autofill::CurrentPassword | Autofill::NewPassword);
            let mode = if input.input_mode == InputMode::None { InputMode::Text } else { input.input_mode };
            let input_type = editor::editor_config(mode, input.single_line, target.secure || is_password)
                .map_or(TYPE_CLASS_TEXT, |config| config.input_type);
            Some(Sample {
                target,
                bounds: pixel_bounds(rect),
                visible_bounds: (visible[2] > visible[0] && visible[3] > visible[1]).then(|| pixel_bounds(visible)),
                input_type,
                value: &input.edit.text,
            })
        })
    }

    pub(crate) fn record_android_autofill_submit(&mut self, app: &mut dyn AppDriver, i: usize) {
        if self.tree.nodes[i].input.is_some() && self.android_autofill_target(i).is_none() { return; }
        let scope = self.android_autofill_scope(i);
        let values: Vec<_> = (0..self.tree.nodes.len()).filter_map(|i| {
            let target = self.android_autofill_target(i)?;
            if self.android_autofill_scope(i) != scope { return None; }
            let access = self.tree.nodes[i].input.as_deref()?.access.as_ref()?;
            Some((target, Zeroizing::new(access.edit(app.states()).text.clone())))
        }).collect();
        if !values.is_empty() {
            self.edit.android_autofill_submission = Some(Submission { scope, values });
        }
    }

    pub(crate) fn take_android_autofill_submission(&mut self) -> Option<Submission> {
        self.edit.android_autofill_submission.take()
    }

    /// Replaces all supplied values through the same edit and change callbacks as keyboard input.
    pub(crate) fn apply_android_autofill(
        &mut self,
        app: &mut dyn AppDriver,
        fills: impl IntoIterator<Item = (Target, Zeroizing<String>)>,
    ) -> bool {
        let mut tx = None;
        for (target, value) in fills {
            let Some(&i) = self.tree.node_index.get(&target.node) else { continue };
            if self.android_autofill_target(i) != Some(target) { continue; }
            let mut canceled_preedit = false;
            let tx = tx.get_or_insert_with(|| self.transaction(app));
            self.edit_field(app, Some(i), |state, access, _| {
                let mut edit = access.edit(state);
                canceled_preedit = edit.preedit().is_some();
                edit.cancel_composition();
                if edit.text != *value {
                    let end = edit.text.len();
                    edit.set_selection(0, end);
                    return edit.paste(&value);
                }
                Default::default()
            }, tx);
            if canceled_preedit && self.focused_index() == Some(i) {
                self.edit.ime_reset = true;
                self.edit.composition_gen = self.edit.composition_gen.wrapping_add(1);
            }
        }
        if let Some(tx) = tx {
            self.commit.dirty = true;
            merge(&mut self.frame.pending, tx);
            true
        } else {
            false
        }
    }
}

fn pixel_bounds([left, top, right, bottom]: [f32; 4]) -> Bounds {
    [left.floor() as i32, top.floor() as i32, right.ceil() as i32, bottom.ceil() as i32]
}
