//! Element queries for the headless test harness.

use crate::runtime::ElementInfo;
use std::collections::HashMap;
use std::time::Duration;

use super::{STEP_DT, TestApp, rect_center};

/// Diagnostic information when a test app does not settle within the allotted virtual time.
#[derive(Debug)]
pub struct SettleTimeout {
    /// Number of frames pumped.
    pub frames: usize,
    /// Moving elements, active tracks and scheduled wakes, when available.
    pub reasons: Vec<String>,
}

impl std::fmt::Display for SettleTimeout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "app did not settle after {} frames: {}",
            self.frames,
            self.reasons.join(", ")
        )
    }
}

impl std::error::Error for SettleTimeout {}

/// A selector over elements in the last committed frame.
pub struct By<'a> {
    matches: Box<dyn Fn(&ElementInfo) -> bool + 'a>,
    description: String,
    name: Option<&'a str>,
    parent: Option<String>,
    include_hidden: bool,
}

impl<'a> By<'a> {
    /// Selects an element by key, test identifier, or path.
    pub fn key(key: &'a str) -> Self {
        Self::new(format!("key {key:?}"), move |e| {
            e.key.as_deref() == Some(key) || e.test_id.as_deref() == Some(key) || e.path == key
        })
    }

    /// Selects elements with the given element role.
    pub fn role(role: &'a str) -> Self {
        Self::new(format!("role {role:?}"), move |e| e.role == role)
    }

    /// Selects elements with the given role and accessible name.
    pub fn role_and_name(role: &'a str, name: &'a str) -> Self {
        let mut selector = Self::role(role);
        selector.description = format!("role {role:?}, name {name:?}");
        selector.name = Some(name);
        selector
    }

    /// Selects elements with exactly matching text or label.
    pub fn text(text: &'a str) -> Self {
        Self::new(format!("text {text:?}"), move |e| {
            e.text.as_deref() == Some(text) || e.label.as_deref() == Some(text)
        })
    }

    /// Selects elements accepted by a caller-supplied predicate.
    pub fn predicate(predicate: impl Fn(&ElementInfo) -> bool + 'a) -> Self {
        Self::new("predicate".into(), predicate)
    }

    fn new(description: String, matches: impl Fn(&ElementInfo) -> bool + 'a) -> Self {
        Self {
            matches: Box::new(matches),
            description,
            name: None,
            parent: None,
            include_hidden: false,
        }
    }

    /// Restricts this selector to descendants of `parent` (not the parent itself).
    pub fn within(mut self, parent: &ElementInfo) -> Self {
        self.parent = Some(parent.path.clone());
        self
    }

    /// Also includes fully clipped or transparent elements. Exiting elements remain excluded.
    pub fn include_hidden(mut self) -> Self {
        self.include_hidden = true;
        self
    }
}

/// A selector evaluated against a snapshot of the last committed element tree.
pub struct Query<'a> {
    selector: By<'a>,
    elements: Vec<ElementInfo>,
    scope: Option<usize>,
    parents: Vec<Option<usize>>,
    names: HashMap<String, String>,
}

impl<'a> Query<'a> {
    fn visible(element: &ElementInfo) -> bool {
        element.opacity > 0.0 && element.layer_opacity > 0.0 && element.visible[2] > 0.0 && element.visible[3] > 0.0
    }

    fn name<'e>(&'e self, element: &'e ElementInfo) -> Option<&'e str> {
        self.names.get(&element.path).map(String::as_str).or(element.label.as_deref()).or(element.text.as_deref())
    }

    fn scoped(&self) -> impl Iterator<Item = &ElementInfo> {
        self.elements.iter().filter(move |element| {
            if element.exiting {
                return false;
            }
            if self.selector.parent.is_some() {
                let Some(parent) = self.scope else {
                    return false;
                };
                let mut ancestor = element.parent;
                let mut found = false;
                while let Some(index) = ancestor {
                    if index == parent {
                        found = true;
                        break;
                    }
                    ancestor = self.parents[index];
                }
                if !found {
                    return false;
                }
            }
            true
        })
    }

    fn matching(&self) -> impl Iterator<Item = &ElementInfo> {
        self.scoped().filter(|element| {
            (self.selector.include_hidden || Self::visible(element))
                && (self.selector.matches)(element)
                && self.selector.name.is_none_or(|name| self.name(element) == Some(name))
        })
    }

    #[cold]
    fn candidates<'e>(&'e self, elements: impl Iterator<Item = &'e ElementInfo>) -> String {
        use std::fmt::Write;
        let mut summary = String::new();
        for (index, e) in elements.enumerate() {
            if index == 12 {
                summary.push_str("\n  … more candidates omitted");
                break;
            }
            let path = e.test_id.as_deref().or(e.key.as_deref()).unwrap_or(&e.path);
            let hidden = if Self::visible(e) { "" } else { " (hidden or offscreen)" };
            let name = self.name(e).unwrap_or("");
            let name = name.split_at(name.floor_char_boundary(100)).0;
            write!(summary, "\n  {} {name:?} [{path:.80}]{hidden}", e.role).ok();
        }
        if summary.is_empty() {
            summary.push_str(" none in scope");
        }
        summary
    }

    /// Returns the unique match, panicking with a short list of candidates otherwise.
    #[track_caller]
    pub fn one(&self) -> ElementInfo {
        let mut matches = self.matching();
        let first = matches.next();
        let count = usize::from(first.is_some()) + matches.count();
        if let (Some(element), 1) = (first, count) {
            element.clone()
        } else {
            let candidates = if count == 0 {
                self.candidates(self.scoped().filter(|e| {
                    if let Some(name) = self.selector.name {
                        (self.selector.matches)(e) || self.name(e) == Some(name)
                    } else {
                        self.name(e).is_some() || e.key.is_some() || e.test_id.is_some()
                    }
                }))
            } else {
                self.candidates(self.matching())
            };
            panic!(
                "expected one element matching {}, found {count}; candidates:{candidates}",
                self.selector.description
            );
        }
    }

    /// Returns the first matching element, if any.
    pub fn first(&self) -> Option<ElementInfo> {
        self.matching().next().cloned()
    }

    /// Returns every matching element in tree order.
    pub fn all(&self) -> Vec<ElementInfo> {
        self.matching().cloned().collect()
    }

    /// Returns the number of matching elements.
    pub fn count(&self) -> usize {
        self.matching().count()
    }

    /// Returns whether no elements match.
    pub fn absent(&self) -> bool {
        self.matching().next().is_none()
    }
}

impl<S: 'static> TestApp<S> {
    /// Pumps frames on the virtual clock until motion and scheduled wakes finish.
    /// A timeout reports moving elements, active tracks and scheduled wakes.
    pub fn pump_and_settle(&mut self, max_duration: Duration) -> Result<usize, SettleTimeout> {
        let limit = max_duration.as_secs_f64();
        let mut elapsed = 0.0;
        let mut frames = 0;
        let mut needs_frame = true;
        while elapsed < limit {
            let dt = STEP_DT.min(limit - elapsed);
            self.clock += dt;
            elapsed += dt;
            needs_frame = self.rt.frame(dt);
            frames += 1;
            if !needs_frame && self.rt.wake_deadline().is_none() {
                return Ok(frames);
            }
        }
        let mut reasons: Vec<_> = self
            .elements()
            .into_iter()
            .filter(|element| element.moving || element.revealing || element.scrolling)
            .map(|element| format!("motion at {}", element.path))
            .collect();
        reasons.extend(self.rt.active_loop_diagnostics());
        for (id, property) in self.rt.scene.store().active() {
            let path = self
                .rt
                .tree
                .nodes
                .iter()
                .find(|node| node.id == id)
                .map_or_else(|| format!("{id:?}"), |node| node.path.clone());
            reasons.push(format!("active track {property:?} at {path}"));
        }
        for deadline in self.rt.frame.wake_deadlines() {
            reasons.push(format!("timer at {deadline:.3}s"));
        }
        if let Some(deadline) = self.rt.wake_deadline() {
            reasons.push(format!("scheduled wake at {deadline:.3}s"));
        }
        if reasons.is_empty() && needs_frame {
            reasons.push("runtime requests another frame".into());
        }
        Err(SettleTimeout { frames, reasons })
    }

    /// Evaluates a selector against the last committed element tree.
    pub fn query<'a>(&self, selector: By<'a>) -> Query<'a> {
        let mut names = HashMap::new();
        if selector.name.is_some() {
            let update = self.rt.accessibility_tree();
            let accessible_name = crate::a11y::dump::names(&update);
            for element in self.rt.tree.nodes.iter() {
                let id = crate::a11y::tree::element_id(element.id);
                if let Some(name) = accessible_name(id) {
                    names.insert(element.path.clone(), name);
                }
            }
        }
        let mut elements = self.elements();
        let (width, height) = self.rt.window_viewport();
        let indices: HashMap<_, _> = self
            .rt
            .tree
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.path.as_str(), i))
            .collect();
        for element in &mut elements {
            let [x, y, w, h] = element.visible;
            let (left, top) = (x.max(0.0), y.max(0.0));
            element.visible = [
                left,
                top,
                (x + w).min(width).max(left) - left,
                (y + h).min(height).max(top) - top,
            ];
            if let Some(&i) = indices.get(element.path.as_str())
                && let Some((visible, _)) = self.rt.core().query_turned_visibility(i)
            {
                element.visible = visible;
            }
        }
        let scope = selector
            .parent
            .as_deref()
            .and_then(|path| indices.get(path).copied());
        let parents = if scope.is_some() {
            self.rt.tree.nodes.iter().map(|node| node.parent).collect()
        } else {
            Vec::new()
        };
        Query {
            selector,
            elements,
            scope,
            parents,
            names,
        }
    }

    /// Taps the visible center of the uniquely matching element.
    #[track_caller]
    pub fn click(&mut self, selector: By<'_>) {
        let element = self.query(selector).one();
        assert!(
            element.visible[2] > 0.0
                && element.visible[3] > 0.0
                && element.opacity > 0.0
                && element.layer_opacity > 0.0,
            "cannot click hidden element {}",
            element.path
        );
        let point = self
            .rt
            .tree
            .nodes
            .iter()
            .position(|node| node.path == element.path)
            .and_then(|i| self.rt.core().query_turned_visibility(i))
            .map(|(_, point)| (point[0], point[1]));
        let (x, y) = point.unwrap_or_else(|| rect_center(element.visible));
        self.tap_point(x, y);
    }

    /// Queues an accessibility action for the uniquely matching element.
    /// Returns false if the element has no accessibility node or does not support the action.
    pub fn invoke_a11y_action(
        &mut self,
        selector: By<'_>,
        action: accesskit::Action,
        data: Option<accesskit::ActionData>,
    ) -> bool {
        let element = self.query(selector).one();
        let id = self
            .rt
            .tree
            .nodes
            .iter()
            .find(|node| node.path == element.path)
            .map(|node| crate::a11y::tree::element_id(node.id));
        let accepted = id.is_some_and(|target_node| {
            let tree = self.rt.accessibility_tree();
            if !tree.nodes.iter().any(|(id, _)| *id == target_node) {
                return false;
            }
            self.rt.core_mut().a11y_action(&accesskit::ActionRequest {
                action,
                target_tree: accesskit::TreeId::ROOT,
                target_node,
                data,
            })
        });
        if accepted {
            self.tick();
        }
        accepted
    }
}
