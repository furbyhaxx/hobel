//! Automated accessibility guideline checks for [`super::TestApp`].

use std::collections::{HashMap, HashSet};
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

/// How far, in points, two hit areas may overlap in either direction before
/// [`A11yIssueKind::HitAreasOverlap`]: rounding and touching edges are not an overlap.
const HIT_AREA_SLIVER: f32 = 1.0;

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
    /// The hit area of an element with [`El::hit_outset`](crate::El::hit_outset) overlaps another
    /// control's hit area (not its own ancestor's or descendant's) by more than a point on both
    /// axes, so part of what it reports as its target goes to the other control: it is not
    /// really as big as its bounds say.
    HitAreasOverlap {
        /// Key of the other control, when it has one.
        other: Option<String>,
        /// Width and height of the overlap, in logical points.
        width: f32,
        height: f32,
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
            A11yIssueKind::HitAreasOverlap { ref other, width, height } => {
                write!(
                    f,
                    "{} ({id}) hit area overlaps {} by {width:.1}x{height:.1} pt",
                    self.role,
                    other.as_deref().unwrap_or("another control")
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

    let mut walk = Walk { nodes: &nodes, touch_mode, policy, issues: Vec::new(), targets: Vec::new(), ancestors: Vec::new(), scrollers: Vec::new() };
    walk.visit(root, [0.0, 0.0], true);
    let outset: HashSet<u64> = rt.core().a11y_outset_ids().into_iter().collect();
    overlap_issues(&walk.targets, &outset, &mut walk.issues);
    walk.issues
}

/// An interactive element and the bounds assistive technology reports for it.
struct Target {
    id: u64,
    role: String,
    key: Option<String>,
    /// `[x0, y0, x1, y1]` in window points.
    edges: [f32; 4],
    /// The ids of the elements it sits inside, outermost first.
    ancestors: Vec<u64>,
    /// The innermost scroll view it moves with.
    scroller: Option<u64>,
}

impl Target {
    /// Whether `other` scrolls away under this control, as list rows do under a floating button.
    fn floats_over(&self, other: &Self) -> bool {
        other.scroller.is_some_and(|id| self.scroller != Some(id) && !self.ancestors.contains(&id))
    }
}

/// Reports each element with a hit outset whose hit area meets another control's, once per pair.
/// A control without an outset that floats over scrolling content covers what it draws over, so it is no issue.
fn overlap_issues(targets: &[Target], outset: &HashSet<u64>, issues: &mut Vec<A11yIssue>) {
    for (k, a) in targets.iter().enumerate().filter(|(_, a)| outset.contains(&a.id)) {
        for (j, b) in targets.iter().enumerate() {
            let paired = outset.contains(&b.id) && j < k;
            let floats = !outset.contains(&b.id) && b.floats_over(a);
            if j == k || paired || floats || a.ancestors.contains(&b.id) || b.ancestors.contains(&a.id) {
                continue;
            }
            let width = a.edges[2].min(b.edges[2]) - a.edges[0].max(b.edges[0]);
            let height = a.edges[3].min(b.edges[3]) - a.edges[1].max(b.edges[1]);
            if width > HIT_AREA_SLIVER && height > HIT_AREA_SLIVER {
                issues.push(A11yIssue {
                    role: a.role.clone(),
                    key: a.key.clone(),
                    bounds: Some([a.edges[0], a.edges[1], a.edges[2] - a.edges[0], a.edges[3] - a.edges[1]]),
                    kind: A11yIssueKind::HitAreasOverlap { other: b.key.clone(), width, height },
                });
            }
        }
    }
}

/// The tree walk of [`collect_issues`]: what it checks against, and what it has found.
struct Walk<'a> {
    nodes: &'a HashMap<u64, &'a Node>,
    touch_mode: bool,
    policy: &'a A11yPolicy,
    issues: Vec<A11yIssue>,
    targets: Vec<Target>,
    ancestors: Vec<u64>,
    scrollers: Vec<u64>,
}

impl Walk<'_> {
    fn visit(&mut self, id: NodeId, origin: [f64; 2], is_root: bool) {
        let Some(&node) = self.nodes.get(&id.0) else { return };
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
            if let Some([x, y, w, h]) = bounds.filter(|b| b[2] > 0.0 && b[3] > 0.0) {
                self.targets.push(Target { id: id.0, role: role.clone(), key: key.clone(), edges: [x, y, x + w, y + h], ancestors: self.ancestors.clone(), scroller: self.scrollers.last().copied() });
            }

            if self.policy.require_names && !has_accessible_name(node, self.nodes, 0) {
                self.issues.push(A11yIssue {
                    role: role.clone(),
                    key: key.clone(),
                    bounds,
                    kind: A11yIssueKind::MissingName,
                });
            }

            let min = self.policy.min_touch_target;
            if self.touch_mode
                && min > 0.0
                && let Some([_, _, width, height]) = bounds
                && (width > 0.0 || height > 0.0)
                && (width + 0.01 < min || height + 0.01 < min)
            {
                self.issues.push(A11yIssue {
                    role,
                    key,
                    bounds,
                    kind: A11yIssueKind::TouchTargetTooSmall { width, height, min_required: min },
                });
            }
        }

        let scrolls = node.role() == Role::ScrollView;
        self.ancestors.push(id.0);
        self.scrollers.extend(scrolls.then_some(id.0));
        for &child in node.children() {
            self.visit(child, origin, false);
        }
        self.ancestors.pop();
        if scrolls {
            self.scrollers.pop();
        }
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
