//! Window-local notifications with expiry and one-shot actions.

use std::rc::Rc;

use hobel::{Cx, LiveRegion, Tx};

use super::stack::{ToastEntry, ToastEvent, ToastStack};
use super::{Toast, ToastRegion};
use crate::{glyphs, Kit};

/// The four severities shared by inline and transient notifications.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeIntent {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl NoticeIntent {
    /// Priority for a message shown beside the content it describes.
    pub fn inline_region(self) -> LiveRegion {
        match self {
            Self::Info | Self::Success => LiveRegion::Polite,
            Self::Warning | Self::Error => LiveRegion::Assertive,
        }
    }

    fn toast_region(self) -> LiveRegion {
        match self {
            Self::Info => LiveRegion::Polite,
            Self::Success | Self::Warning | Self::Error => LiveRegion::Assertive,
        }
    }
}

type Callback<S> = dyn Fn(&mut S, &mut Tx);

/// Action and presentation data used by a window's toast queue.
pub struct ToastNotice<S> {
    title: String,
    body: Option<String>,
    intent: NoticeIntent,
    action: Option<(String, Rc<Callback<S>>)>,
    duration: Option<f64>,
    dismissible: bool,
    return_to: Option<String>,
}

impl<S: 'static> ToastNotice<S> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: None,
            intent: NoticeIntent::Info,
            action: None,
            duration: Some(7.0),
            dismissible: false,
            return_to: None,
        }
    }

    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn intent(mut self, intent: NoticeIntent) -> Self {
        self.intent = intent;
        self
    }

    /// Adds an action and makes the toast persistent. Call `duration` afterwards for a timed action.
    pub fn action(mut self, label: impl Into<String>, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.action = Some((label.into(), Rc::new(run)));
        self.duration = None;
        self
    }

    /// Sets the duration in seconds. `None` keeps the toast until an action or dismissal.
    pub fn duration(mut self, seconds: Option<f64>) -> Self {
        self.duration = seconds.filter(|seconds| seconds.is_finite() && *seconds > 0.0);
        self
    }

    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    /// The element that receives focus when a focused toast is dismissed.
    pub fn return_focus(mut self, key: impl Into<String>) -> Self {
        self.return_to = Some(key.into());
        self
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn message(&self) -> Option<&str> {
        self.body.as_deref()
    }

    pub fn severity(&self) -> NoticeIntent {
        self.intent
    }

    pub fn action_label(&self) -> Option<&str> {
        self.action.as_ref().map(|(label, _)| label.as_str())
    }

    pub fn can_dismiss(&self) -> bool {
        self.dismissible
    }

    pub fn focus_return(&self) -> Option<&str> {
        self.return_to.as_deref()
    }

    fn announcement(&self) -> String {
        let mut announcement = self.title.clone();
        for part in self.message().into_iter().chain(self.action_label()) {
            announcement.push_str(". ");
            announcement.push_str(part);
        }
        announcement
    }
}

/// Reuses the Kit toast timer to keep one bounded queue per window. Connect `poll`
/// to the window and `hold` to pointer and focus changes within the toast region.
pub struct ToastQueue<S> {
    stack: ToastStack<ToastNotice<S>>,
}

impl<S> Default for ToastQueue<S> {
    fn default() -> Self {
        Self { stack: ToastStack::default() }
    }
}

impl<S: 'static> ToastQueue<S> {
    /// Oldest first. A new entry beyond the fourth replaces the oldest entry.
    pub fn entries(&self) -> &[ToastEntry<ToastNotice<S>>] {
        self.stack.entries()
    }

    pub fn show(&mut self, key: impl Into<String>, notice: ToastNotice<S>, tx: &mut Tx) -> u64 {
        tx.announce(notice.announcement(), notice.intent.toast_region());
        let now = tx.clock();
        let secs = notice.duration;
        self.stack.step(ToastEvent::Shown { key: key.into(), options: notice, secs, now });
        if self.entries().len() > 4
            && let Some(oldest) = self.entries().first()
        {
            self.stack.step(ToastEvent::Dismissed { id: Some(oldest.id), now });
        }
        self.schedule(tx);
        self.stack.front().map_or(0, |entry| entry.id)
    }

    pub fn dismiss(&mut self, id: u64, tx: &mut Tx) {
        self.stack.step(ToastEvent::Dismissed { id: Some(id), now: tx.clock() });
        if self.entries().is_empty() {
            self.stack.hold(false, tx.clock());
        }
        self.schedule(tx);
    }

    /// Consumes a live action before returning it. A retry or an old tree's event cannot run it twice.
    pub fn take_action(&mut self, id: u64, tx: &mut Tx) -> Option<impl FnOnce(&mut S, &mut Tx) + use<S>> {
        let (_, callback) = self.entries().iter().find(|entry| entry.id == id)?.options.action.as_ref()?;
        let callback = Rc::clone(callback);
        self.dismiss(id, tx);
        Some(move |s: &mut S, tx: &mut Tx| callback(s, tx))
    }

    /// Pause while the pointer or keyboard focus is within the notification region.
    pub fn hold(&mut self, paused: bool, tx: &mut Tx) {
        self.stack.hold(paused && !self.entries().is_empty(), tx.clock());
        self.schedule(tx);
    }

    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        if !self.stack.next_due().is_some_and(|due| now >= due) {
            return false;
        }
        let prior = self.entries().len();
        self.stack.step(ToastEvent::Tick { now });
        self.schedule(tx);
        self.entries().len() != prior
    }

    /// Draws the queue over the window, clear of the safe areas and `bottom` points of bottom bars.
    /// `queue` finds it in the state again, for the action and close buttons. Call [`Self::poll`]
    /// from `AppSpec::poll` so toasts expire.
    ///
    /// ```
    /// # use hobel::Cx;
    /// # use hobel_kit::{Kit, ToastQueue};
    /// # struct App { toasts: ToastQueue<App> }
    /// # fn overlays(s: &App, k: &Kit, cx: &mut Cx<App>) {
    /// s.toasts.mount(k, cx, 0.0, |s: &mut App| &mut s.toasts);
    /// # }
    /// ```
    pub fn mount(&self, k: &Kit, cx: &mut Cx<S>, bottom: f32, queue: fn(&mut S) -> &mut ToastQueue<S>) {
        if self.entries().is_empty() {
            return;
        }
        let [_, right, safe_bottom, left] = cx.safe_area();
        let edge = 16.0;
        let mut region = ToastRegion::new().spacing([edge, right + edge, safe_bottom + bottom + edge, left + edge], 8.0);
        for entry in self.entries() {
            let (id, notice) = (entry.id, &entry.options);
            let (glyph, colors) = match notice.intent {
                NoticeIntent::Info => (&glyphs::CHECK, k.c.info),
                NoticeIntent::Success => (&glyphs::CHECK, k.c.success),
                NoticeIntent::Warning => (&glyphs::CIRCLE_X, k.c.warning),
                NoticeIntent::Error => (&glyphs::CIRCLE_X, k.c.danger),
            };
            let mut toast = Toast::new(format!("toast-{id}"), notice.title.clone())
                .lead(hobel::icon(glyph, 18.0).color(colors.icon).a11y_hidden());
            if let Some(body) = &notice.body {
                toast = toast.description(body.clone());
            }
            if let Some(label) = notice.action_label() {
                toast = toast.action(k, label, true, move |s: &mut S, tx| {
                    if let Some(run) = queue(s).take_action(id, tx) {
                        run(s, tx);
                    }
                });
            }
            region = region.toast(toast.on_close_tx(move |s: &mut S, tx| queue(s).dismiss(id, tx)).build(k));
        }
        region.mount(k, cx);
    }

    fn schedule(&self, tx: &mut Tx) {
        if let Some(due) = self.stack.next_due() {
            tx.wake_at(due);
        }
    }
}
