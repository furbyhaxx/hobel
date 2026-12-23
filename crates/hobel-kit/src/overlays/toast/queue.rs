//! Window-local notifications with expiry and one-shot actions.

use std::rc::Rc;

use hobel::{col, icon, row, text, Cx, Edge, El, LiveRegion, Spring, Transition, Tx};

use super::stack::{ToastEntry, ToastEvent, ToastStack};
use crate::{glyphs, Button, IconButton, IconButtonVariant, Kit};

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

    /// Shows `notice` until it is dismissed, without a clock or an announcement: for a scene that
    /// `hobel review` draws.
    pub fn stage(&mut self, notice: ToastNotice<S>) {
        self.stack.step(ToastEvent::Shown { key: "staged".into(), options: notice, secs: None, now: 0.0 });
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

    /// Builds the cards for [`Scaffold::toasts`](crate::Scaffold::toasts), which places them.
    /// `queue` finds the queue in the state again, for the buttons and for holding the clock while
    /// the pointer or the keyboard is on a card. Call [`Self::poll`] from `AppSpec::poll` so toasts
    /// expire.
    ///
    /// ```
    /// # use hobel::{Cx, El};
    /// # use hobel_kit::{Kit, Scaffold, ToastQueue};
    /// # struct App { toasts: ToastQueue<App> }
    /// # fn shell(s: &App, screen: El, k: &Kit, cx: &mut Cx<App>) -> El {
    /// Scaffold::new(screen).toasts(s.toasts.build(k, |s| &mut s.toasts)).build(k, cx)
    /// # }
    /// ```
    pub fn build(&self, k: &Kit, queue: fn(&mut S) -> &mut ToastQueue<S>) -> El {
        const KEY: &str = "toasts";
        let region = col().key(KEY);
        if self.entries().is_empty() {
            return region;
        }
        region
            .role("region")
            .label("Notifications")
            .gap(8.0)
            .children(self.entries().iter().map(|entry| card(k, entry.id, &entry.options, queue)))
            .on_hover_change(move |s: &mut S, over, tx| {
                queue(s).hold(over || tx.focus_within(KEY), tx);
                tx.live_only();
            })
            .on_focus_within_change(move |s: &mut S, within, tx| {
                queue(s).hold(within || tx.is_hovered(KEY), tx);
                tx.live_only();
            })
    }

    /// Places the cards at the bottom of a window that has no [`Scaffold`](crate::Scaffold), clear
    /// of the safe areas and the keyboard.
    pub fn mount(&self, k: &Kit, cx: &mut Cx<S>, queue: fn(&mut S) -> &mut ToastQueue<S>) {
        let wide = cx.window_size().0 >= crate::SIDEBAR_BREAKPOINT;
        let cards = self.build(k, queue);
        let cards = if wide { cards.w(WIDE_CARD) } else { cards.w_full() };
        let edge = if wide { 24.0 } else { 16.0 };
        let layer = col().absolute(0.0, 0.0).w_full().h_full().window_inset_padding([edge; 4]).justify_end();
        cx.push_overlay(layer.child(row().w_full().justify_end().child(cards)));
    }

    fn schedule(&self, tx: &mut Tx) {
        if let Some(due) = self.stack.next_due() {
            tx.wake_at(due);
        }
    }
}

/// How wide a card is where the window has room to spare.
pub(crate) const WIDE_CARD: f32 = 360.0;

/// One line in most cases: what happened, and the one thing to do about it. A notice that doesn't
/// leave by itself has a close button.
fn card<S: 'static>(k: &Kit, id: u64, notice: &ToastNotice<S>, queue: fn(&mut S) -> &mut ToastQueue<S>) -> El {
    let (glyph, colors) = match notice.intent {
        NoticeIntent::Info => (&glyphs::CHECK, k.c.info),
        NoticeIntent::Success => (&glyphs::CHECK, k.c.success),
        NoticeIntent::Warning => (&glyphs::CIRCLE_X, k.c.warning),
        NoticeIntent::Error => (&glyphs::CIRCLE_X, k.c.danger),
    };
    let title = text(notice.title.clone()).font(crate::leading(k.ty.ui_medium, 20.0, 13.0)).color(k.c.text_base);
    let body = notice.body.clone().map(|body| text(body).font(crate::leading(k.ty.ui, 20.0, 13.0)).color(k.c.text_muted));
    let words = std::iter::once(title).chain(body).map(|line| line.wrap().w_full());
    let action = notice.action_label().map(|label| {
        Button::new(label)
            .on_press_tx(move |s: &mut S, tx| {
                if let Some(run) = queue(s).take_action(id, tx) {
                    run(s, tx);
                }
            })
            .build(k)
    });
    let close = (notice.dismissible || notice.duration.is_none()).then(|| {
        IconButton::new(k.glyph.close)
            .variant(IconButtonVariant::Ghost)
            .label(hobel::labels::label(hobel::Label::Close))
            .on_press_tx(move |s: &mut S, tx| queue(s).dismiss(id, tx))
            .build(k)
    });
    let end = if action.is_some() || close.is_some() { 8.0 } else { 16.0 };
    let card = row()
        .key(format!("toast-{id}"))
        .role("status")
        .label(notice.title.clone())
        .description(notice.body.clone().unwrap_or_default())
        .w_full()
        .min_h(52.0)
        .pl(16.0)
        .pr(end)
        .py(8.0)
        .gap(12.0)
        .center_y()
        .radius(k.radius.lg)
        .fill(k.c.layer_01)
        .child(icon(glyph, 20.0).color(colors.icon).a11y_hidden())
        .child(col().grow(1.0).shrink().min_w(0.0).gap(2.0).children(words).a11y_hidden())
        .children(action)
        .children(close);
    k.elevate(card, &k.elevation.floating).transition(Transition::move_edge(Edge::Bottom)).motion(Spring::new(0.28, 0.0))
}
