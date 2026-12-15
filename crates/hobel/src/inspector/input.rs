//! Query the presented tree and drive the runtime through its native input paths.

use std::collections::HashMap;

use crate::a11y::{dump, tree::element_id};
use crate::runtime::{AppDriver, RuntimeCore};
use crate::{Ime, TouchPhase, WheelEvent};

use super::protocol::{Input, InputResult, Match, Response, Selector, Target};

struct Candidate {
    info: Match,
    id: Option<accesskit::NodeId>,
    visible: bool,
}

fn matches<'a>(
    rt: &'a RuntimeCore,
    selector: &'a Selector,
    accessible: &'a accesskit::TreeUpdate,
) -> impl Iterator<Item = Candidate> + 'a {
    let name_of = dump::names(accessible);
    let nodes: HashMap<_, _> = rt
        .tree
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.path.as_str(), (i, element_id(n.id))))
        .collect();
    let (width, height) = rt.window_viewport();
    rt.elements().into_iter().filter_map(move |element| {
        if element.exiting
            || selector.key.as_ref().is_some_and(|key| {
                element.key.as_ref() != Some(key)
                    && element.test_id.as_ref() != Some(key)
                    && element.path != *key
            })
            || selector
                .role
                .as_ref()
                .is_some_and(|role| element.role != role)
            || selector.text.as_ref().is_some_and(|text| {
                element.text.as_ref() != Some(text) && element.label.as_ref() != Some(text)
            })
        {
            return None;
        }
        let node = nodes.get(element.path.as_str()).copied();
        let [x, y, w, h] = element.visible;
        let (left, top) = (x.max(0.0), y.max(0.0));
        let clipped = [
            left,
            top,
            (x + w).min(width).max(left) - left,
            (y + h).min(height).max(top) - top,
        ];
        let (visible, center) = node
            .and_then(|(i, _)| rt.query_turned_visibility(i))
            .unwrap_or_else(|| (clipped, [left + clipped[2] * 0.5, top + clipped[3] * 0.5]));
        let shown = element.opacity > 0.0
            && element.layer_opacity > 0.0
            && visible[2] > 0.0
            && visible[3] > 0.0;
        if !selector.include_hidden && !shown {
            return None;
        }
        let id = node.map(|(_, id)| id);
        let name = id
            .and_then(&name_of)
            .or_else(|| element.label.clone())
            .or_else(|| element.text.clone());
        if selector
            .name
            .as_ref()
            .is_some_and(|filter| name.as_ref() != Some(filter))
        {
            return None;
        }
        Some(Candidate {
            info: Match {
                key: element.key,
                path: element.path,
                role: element.role,
                name,
                text: element.text.or(element.label),
                rect: element.rect,
                visible,
                center,
            },
            id,
            visible: shown,
        })
    })
}

pub(super) fn query(rt: &RuntimeCore, selector: &Selector) -> Response {
    let accessible = rt.accessibility_tree();
    Response::QueryResult(
        matches(rt, selector, &accessible)
            .map(|candidate| candidate.info)
            .collect(),
    )
}

fn unique(
    rt: &RuntimeCore,
    selector: &Selector,
    accessible: &accesskit::TreeUpdate,
    require_visible: bool,
) -> Result<Candidate, String> {
    let mut candidates =
        matches(rt, selector, accessible).filter(|candidate| !require_visible || candidate.visible);
    let Some(first) = candidates.next() else {
        return Err("selector matched no candidates".into());
    };
    let Some(second) = candidates.next() else {
        return Ok(first);
    };
    let mut paths = [first.info.path, second.info.path]
        .into_iter()
        .chain(candidates.map(|c| c.info.path));
    let paths_shown = paths.by_ref().take(8).collect::<Vec<_>>().join(", ");
    let suffix = if paths.next().is_some() { ", …" } else { "" };
    Err(format!(
        "selector matched multiple candidates: {paths_shown}{suffix}"
    ))
}

fn target(rt: &RuntimeCore, target: Target) -> Result<([f32; 2], InputResult), String> {
    Ok(match target {
        Target::Point(point) => (
            point,
            InputResult {
                point: Some(point),
                ..InputResult::default()
            },
        ),
        Target::Selector(selector) => {
            let Match {
                center, key, path, ..
            } = unique(rt, &selector, &rt.accessibility_tree(), true)?.info;
            (
                center,
                InputResult {
                    point: Some(center),
                    key: Some(key),
                    path: Some(path),
                    accepted: None,
                },
            )
        }
    })
}

fn pointer(
    rt: &mut RuntimeCore,
    app: &mut dyn AppDriver,
    phase: TouchPhase,
    [x, y]: [f32; 2],
    id: u64,
) {
    if rt.touch_controls() {
        rt.touch(app, id, phase, x, y, rt.now_clock());
        return;
    }
    match phase {
        TouchPhase::Started => {
            rt.pointer_move(app, x, y);
            rt.pointer_down(app, x, y);
        }
        TouchPhase::Moved => rt.pointer_move(app, x, y),
        TouchPhase::Ended => rt.pointer_up(app, x, y),
        TouchPhase::Cancelled => rt.pointer_release_lost(app, x, y),
    }
}

pub(super) fn input(
    rt: &mut RuntimeCore,
    app: &mut dyn AppDriver,
    input: Input,
) -> Result<InputResult, String> {
    match input {
        Input::Tap { target: aim, count } => {
            let (point, result) = target(rt, aim)?;
            for _ in 0..count {
                pointer(rt, app, TouchPhase::Started, point, 0);
                pointer(rt, app, TouchPhase::Ended, point, 0);
            }
            Ok(result)
        }
        Input::Pointer { phase, point, id } => {
            pointer(rt, app, phase, point, id);
            Ok(InputResult {
                point: Some(point),
                ..InputResult::default()
            })
        }
        Input::Scroll {
            target: aim,
            delta: [dx, dy],
        } => {
            let ([x, y], result) = target(rt, aim)?;
            if !rt.touch_controls() {
                rt.pointer_move(app, x, y);
            }
            rt.wheel_event(WheelEvent::new(dx, dy).at(x, y));
            Ok(result)
        }
        Input::TypeText(text) => {
            rt.ime(Ime::Commit(text));
            Ok(InputResult::default())
        }
        Input::Key { event, repeat } => {
            if repeat {
                rt.repeat_key(event.clone());
            } else {
                rt.key(event.clone());
            }
            rt.key_up(app, event);
            Ok(InputResult::default())
        }
    }
}

pub(super) fn invoke(
    rt: &mut RuntimeCore,
    selector: &Selector,
    action: accesskit::Action,
    value: Option<String>,
) -> Result<InputResult, String> {
    let accessible = rt.accessibility_tree();
    let candidate = unique(rt, selector, &accessible, false)?;
    let accepted = candidate.id.is_some_and(|target_node| {
        accessible.nodes.iter().any(|(id, _)| *id == target_node)
            && rt.a11y_action(&accesskit::ActionRequest {
                action,
                target_tree: accesskit::TreeId::ROOT,
                target_node,
                data: value.map(|value| accesskit::ActionData::Value(value.into())),
            })
    });
    let Match { path, key, .. } = candidate.info;
    Ok(InputResult {
        key: Some(key),
        path: Some(path),
        accepted: Some(accepted),
        point: None,
    })
}

pub(super) fn status(rt: &RuntimeCore) -> Response {
    let mut reasons = Vec::new();
    for (active, reason) in [
        (rt.animating, "animation"),
        (rt.needs_commit(), "commit"),
        (rt.has_pending_input(), "input"),
        (rt.live_pending(), "live"),
        (rt.has_pending_frame_captures(), "capture"),
    ] {
        if active {
            reasons.push(reason.into());
        }
    }
    for deadline in rt.frame.wake_deadlines() {
        reasons.push(format!("timer at {deadline:.3}s"));
    }
    if let Some(deadline) = rt.poll_wake_deadline()
        && rt.frame.wake_deadlines().is_empty()
    {
        reasons.push(format!("scheduled wake at {deadline:.3}s"));
    }
    for element in rt
        .elements()
        .into_iter()
        .filter(|e| e.moving || e.revealing || e.scrolling)
    {
        reasons.push(format!("motion at {}", element.path));
    }
    for (id, property) in rt.scene.store().active() {
        if let Some(node) = rt.tree.node_by_id(id) {
            reasons.push(format!("active track {property:?} at {}", node.path));
        }
    }
    for node in &rt.tree.nodes {
        if let Some(track) = rt.motion.loop_track(node.id)
            && track.is_finite()
            && track.active(rt.scene.store().node_time(node.id))
        {
            reasons.push(format!(
                "active loop {:?} at {}",
                track.spec().kind,
                node.path
            ));
        }
    }
    Response::Status {
        animating: rt.animating,
        needs_frame: !reasons.is_empty(),
        reasons,
    }
}
