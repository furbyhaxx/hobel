//! Automated accessibility guideline checks for [`super::TestApp`].

use std::collections::HashMap;
use std::fmt;

use accesskit::{Action, Node, NodeId, Role};

use crate::runtime::Runtime;

/// Policy controlling accessibility guideline checks in [`super::TestApp::a11y_issues_with`].
#[derive(Clone, Debug, PartialEq)]
pub struct A11yPolicy {
    /// Require every visible interactive node to have a non-empty accessible name.
    pub require_names: bool,
    /// Minimum width and height (in logical points) required for visible interactive targets
    /// when touch controls are enabled (`Cx::touch_controls() == true`).
    pub min_touch_target: f32,
}

impl Default for A11yPolicy {
    fn default() -> Self {
        Self {
            require_names: true,
            min_touch_target: 44.0,
        }
    }
}

/// Specific accessibility guideline violation found by [`super::TestApp::a11y_issues`].
#[derive(Clone, Debug, PartialEq)]
pub enum A11yIssueKind {
    /// Interactive node has no accessible name (label, text, or labelled-by descendant).
    MissingName,
    /// Interactive node in touch mode is smaller than [`A11yPolicy::min_touch_target`].
    TouchTargetTooSmall {
        width: f32,
        height: f32,
        min_required: f32,
    },
}

/// One accessibility violation discovered on an element in the accessibility tree.
#[derive(Clone, Debug, PartialEq)]
pub struct A11yIssue {
    /// AccessKit role name (for example `"Button"`, `"Switch"`).
    pub role: String,
    /// Element key/author ID when present.
    pub key: Option<String>,
    /// Bounds in logical window points `[x, y, width, height]` when available.
    pub bounds: Option<[f32; 4]>,
    /// What failed.
    pub kind: A11yIssueKind,
}

impl fmt::Display for A11yIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let id = self.key.as_deref().unwrap_or("<unkeyed>");
        match self.kind {
            A11yIssueKind::MissingName => {
                write!(f, "{} ({id}) is missing an accessible name", self.role)
            }
            A11yIssueKind::TouchTargetTooSmall { width, height, min_required } => {
                write!(
                    f,
                    "{} ({id}) touch target is {width:.1}x{height:.1} pt (minimum {min_required:.1}x{min_required:.1} pt)",
                    self.role
                )
            }
        }
    }
}

pub(super) fn collect_issues<S: 'static>(rt: &Runtime<S>, policy: &A11yPolicy) -> Vec<A11yIssue> {
    let update = rt.accessibility_tree();
    let touch_mode = rt.touch_controls();
    let nodes: HashMap<u64, &Node> = update.nodes.iter().map(|(id, n)| (id.0, n)).collect();
    let root = update
        .tree
        .as_ref()
        .map_or_else(|| update.nodes.first().map_or(NodeId(1), |(id, _)| *id), |t| t.root);

    let mut issues = Vec::new();
    walk(root, [0.0, 0.0], true, &nodes, touch_mode, policy, &mut issues);
    issues
}

fn walk(
    id: NodeId,
    origin: [f64; 2],
    is_root: bool,
    nodes: &HashMap<u64, &Node>,
    touch_mode: bool,
    policy: &A11yPolicy,
    issues: &mut Vec<A11yIssue>,
) {
    let Some(&node) = nodes.get(&id.0) else { return };
    if node.is_hidden() {
        return;
    }

    let origin = match node.transform().filter(|_| !is_root) {
        Some(t) => {
            let c = t.as_coeffs();
            [origin[0] + c[4], origin[1] + c[5]]
        }
        None => origin,
    };

    if !is_root && is_interactive(node) && !node.is_disabled() {
        let bounds = node.bounds().map(|b| {
            let x = (origin[0] + b.x0) as f32;
            let y = (origin[1] + b.y0) as f32;
            let w = (b.x1 - b.x0).max(0.0) as f32;
            let h = (b.y1 - b.y0).max(0.0) as f32;
            [x, y, w, h]
        });

        let key = node.author_id().map(str::to_owned);
        let role = format!("{:?}", node.role());

        if policy.require_names && !has_accessible_name(node, nodes, 0) {
            issues.push(A11yIssue {
                role: role.clone(),
                key: key.clone(),
                bounds,
                kind: A11yIssueKind::MissingName,
            });
        }

        if touch_mode
            && policy.min_touch_target > 0.0
            && let Some([_, _, width, height]) = bounds
            && (width > 0.0 || height > 0.0)
            && (width + 0.01 < policy.min_touch_target || height + 0.01 < policy.min_touch_target)
        {
            issues.push(A11yIssue {
                role,
                key,
                bounds,
                kind: A11yIssueKind::TouchTargetTooSmall {
                    width,
                    height,
                    min_required: policy.min_touch_target,
                },
            });
        }
    }

    for &child in node.children() {
        walk(child, origin, false, nodes, touch_mode, policy, issues);
    }
}

fn is_interactive(node: &Node) -> bool {
    matches!(
        node.role(),
        Role::Button
            | Role::DefaultButton
            | Role::Link
            | Role::CheckBox
            | Role::Switch
            | Role::RadioButton
            | Role::Tab
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::Slider
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::PasswordInput
            | Role::ComboBox
            | Role::ListBoxOption
            | Role::SpinButton
    ) || node.supports_action(Action::Click)
}

fn has_accessible_name(node: &Node, nodes: &HashMap<u64, &Node>, depth: usize) -> bool {
    if depth > 8 {
        return false;
    }
    if node.label().is_some_and(|s| !s.trim().is_empty()) {
        return true;
    }
    if node.placeholder().is_some_and(|s| !s.trim().is_empty()) {
        return true;
    }
    for &label_id in node.labelled_by() {
        if let Some(&label_node) = nodes.get(&label_id.0)
            && (label_node.label().is_some_and(|s| !s.trim().is_empty())
                || label_node.value().is_some_and(|s| !s.trim().is_empty()))
        {
            return true;
        }
    }
    // Buttons, links, tabs, and menu items derive their accessible name from visible text children.
    if matches!(
        node.role(),
        Role::Button
            | Role::DefaultButton
            | Role::Link
            | Role::CheckBox
            | Role::Switch
            | Role::RadioButton
            | Role::Tab
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::ListBoxOption
    ) {
        for &child_id in node.children() {
            if let Some(&child) = nodes.get(&child_id.0) {
                if child.is_hidden() {
                    continue;
                }
                if child.label().is_some_and(|s| !s.trim().is_empty())
                    || child.value().is_some_and(|s| !s.trim().is_empty())
                    || has_accessible_name(child, nodes, depth + 1)
                {
                    return true;
                }
            }
        }
    }
    false
}
