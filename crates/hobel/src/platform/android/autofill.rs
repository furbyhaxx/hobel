//! Android virtual-field identity, snapshots and autofill notifications, independent of JNI.

use std::rc::Rc;

use hobel_motion::NodeId;
use zeroize::Zeroizing;

use crate::Autofill;
use crate::runtime::RuntimeCore;

pub(super) type Text = Rc<Zeroizing<String>>;
pub(crate) type Bounds = [i32; 4];

pub(crate) const fn hints(autofill: Autofill) -> &'static [&'static str] {
    match autofill {
        Autofill::Off => &[],
        Autofill::Username => &["username"],
        Autofill::Email => &["emailAddress"],
        Autofill::CurrentPassword => &["password"],
        Autofill::NewPassword => &["newPassword"],
        Autofill::OneTimeCode => &["smsOTPCode", "emailOTPCode"],
        Autofill::Name => &["personName"],
        Autofill::GivenName => &["personGivenName"],
        Autofill::FamilyName => &["personFamilyName"],
        Autofill::Organization => &["organizationName"],
        Autofill::Tel => &["phoneNumber"],
        Autofill::Url => &["url"],
        Autofill::StreetAddress => &["postalAddress"],
        Autofill::PostalCode => &["postalCode"],
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) node: NodeId,
    pub(crate) hint: Autofill,
    pub(crate) secure: bool,
}

pub(crate) struct Sample<'a> {
    pub(crate) target: Target,
    pub(crate) bounds: Bounds,
    pub(crate) visible_bounds: Option<Bounds>,
    pub(crate) input_type: i32,
    pub(crate) value: &'a str,
}

#[derive(Clone)]
pub(super) struct Field {
    pub(super) id: i32,
    pub(super) target: Target,
    pub(super) bounds: Bounds,
    pub(super) visible_bounds: Option<Bounds>,
    pub(super) input_type: i32,
    pub(super) value: Text,
}

pub(crate) struct Submission {
    pub(crate) scope: NodeId,
    pub(crate) values: Vec<(Target, Zeroizing<String>)>,
}

#[derive(Default)]
pub(super) struct Snapshot {
    pub(super) fields: Vec<Field>,
    pub(super) focused: Option<(i32, Bounds)>,
}

pub(super) enum Event {
    Enter(i32, Bounds),
    Exit(i32),
    ValueChanged(i32, Text),
    Commit,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) snapshot: Snapshot,
    scope: Option<(usize, NodeId)>,
    spare: Vec<Field>,
    last_id: i32,
}

impl State {
    /// Publishes the active form or dialog, keeping IDs attached to node keys across rebuilds.
    pub(super) fn sync(&mut self, page: usize, core: &RuntimeCore, events: &mut Vec<Event>) {
        let focus = core.android_autofill_focus();
        let current = self.scope.filter(|(owner, _)| *owner == page).map(|(_, scope)| scope);
        let scope = match focus {
            Some((scope, Some(_))) => Some(scope),
            Some((scope, None)) => current.filter(|&old| old == scope),
            None => current,
        };
        let Some(scope) = scope else {
            self.clear(events);
            return;
        };
        let same_scope = self.scope == Some((page, scope));
        let mut focused = None;
        for sample in core.android_autofill_fields(scope) {
            let previous = same_scope.then(|| {
                self.snapshot.fields.iter().find(|f| f.target == sample.target)
            }).flatten();
            let (id, value) = if let Some(previous) = previous {
                let value = if previous.value.as_str() == sample.value {
                    Rc::clone(&previous.value)
                } else {
                    let value = Rc::new(Zeroizing::new(sample.value.to_owned()));
                    events.push(Event::ValueChanged(previous.id, Rc::clone(&value)));
                    value
                };
                (previous.id, value)
            } else {
                // Never recycle an ID that could still appear in an old provider response.
                let Some(id) = self.last_id.checked_add(1) else { continue };
                self.last_id = id;
                (id, Rc::new(Zeroizing::new(sample.value.to_owned())))
            };
            if focus.is_some_and(|(_, node)| node == Some(sample.target.node))
                && let Some(bounds) = sample.visible_bounds
            {
                focused = Some((id, bounds));
            }
            self.spare.push(Field {
                id,
                target: sample.target,
                bounds: sample.bounds,
                visible_bounds: sample.visible_bounds,
                input_type: sample.input_type,
                value,
            });
        }
        self.scope = (!self.spare.is_empty()).then_some((page, scope));
        self.set_focus(focused, events);
        std::mem::swap(&mut self.snapshot.fields, &mut self.spare);
        self.spare.clear();
    }

    fn set_focus(&mut self, focused: Option<(i32, Bounds)>, events: &mut Vec<Event>) {
        let old = self.snapshot.focused.map(|(id, _)| id);
        let next = focused.map(|(id, _)| id);
        if old != next && let Some(id) = old {
            events.push(Event::Exit(id));
        }
        if self.snapshot.focused != focused && let Some((id, bounds)) = focused {
            events.push(Event::Enter(id, bounds));
        }
        self.snapshot.focused = focused;
    }

    pub(super) fn clear(&mut self, events: &mut Vec<Event>) {
        self.set_focus(None, events);
        self.snapshot.fields.clear();
        self.scope = None;
    }

    /// Reports values before a submit callback can clear the model or close its page.
    pub(super) fn submit(&mut self, page: usize, submission: Submission, events: &mut Vec<Event>) {
        if self.scope != Some((page, submission.scope)) {
            return;
        }
        for (target, value) in submission.values {
            if let Some(field) = self.snapshot.fields.iter_mut().find(|f| f.target == target)
                && field.value.as_str() != value.as_str()
            {
                field.value = Rc::new(value);
                events.push(Event::ValueChanged(field.id, Rc::clone(&field.value)));
            }
        }
        events.push(Event::Commit);
    }

    pub(super) fn target(&self, page: usize, id: i32) -> Option<Target> {
        self.scope.filter(|(owner, _)| *owner == page)?;
        self.snapshot.fields.iter().find(|f| f.id == id).map(|f| f.target)
    }
}

#[cfg(test)]
#[path = "autofill_tests.rs"]
mod tests;
