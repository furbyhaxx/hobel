//! Inline workspace messages and actionable notifications.

use hobel::{Cx, El, Tx, col, row, text};
use hobel_fluent::{
    Button, FluentTheme, InfoBadge, InfoBar, MessageBar, NoticeIntent, ToastNotice, ToastQueue,
    Toaster,
};
use hobel_icons as glyphs;

use super::{State, card};

const REFRESH: &str = "refresh-preview";
const ARCHIVE: &str = "archive-river-note";

pub(super) struct Showcase {
    pub(super) queue: ToastQueue<State>,
    show_session: bool,
    selected: bool,
    include_archive: bool,
    preview_ready: bool,
    unread: u64,
}

impl Default for Showcase {
    fn default() -> Self {
        Self {
            queue: ToastQueue::default(),
            show_session: true,
            selected: false,
            include_archive: false,
            preview_ready: false,
            unread: 127,
        }
    }
}

fn return_to_preview(s: &State, tx: &mut Tx) {
    let target = if s.catalog.notifications.selected {
        REFRESH
    } else {
        "select-preview-note"
    };
    tx.return_focus(target, tx.by_keys());
}

fn refresh(s: &mut State, tx: &mut Tx) {
    s.catalog.notifications.preview_ready = true;
    s.catalog.notifications.queue.show(
        "refresh",
        ToastNotice::new("Preview refreshed").intent(NoticeIntent::Success),
        tx,
    );
}

fn archive(s: &mut State, tx: &mut Tx) {
    let note = &mut s.notes[0];
    if note.archived {
        return;
    }
    let title = note.name().to_owned();
    note.archived = true;
    s.catalog.notifications.queue.show(
        "archive-river-note",
        ToastNotice::new("Note moved to Archive")
            .body(title)
            .intent(NoticeIntent::Info)
            .dismissible(true)
            .return_focus(REFRESH)
            .action("Undo", |s: &mut State, tx| {
                if s.notes[0].archived {
                    s.notes[0].archived = false;
                    s.catalog.notifications.queue.show(
                        "archive-undone",
                        ToastNotice::new("Note returned to Notebook").intent(NoticeIntent::Success),
                        tx,
                    );
                }
            })
            .duration(Some(10.0)),
        tx,
    );
}

pub(super) fn toaster(s: &State, theme: &FluentTheme, cx: &Cx<State>) -> El {
    Toaster::new("workspace-notifications", "Workspace notifications").build(
        &s.catalog.notifications.queue,
        theme,
        &theme.kit(cx.system_dark()),
        |s: &mut State| &mut s.catalog.notifications.queue,
    )
}

pub(super) fn view(s: &State, theme: &FluentTheme, cx: &Cx<State>) -> El {
    let demo = &s.catalog.notifications;
    let errors = (!demo.selected).then(|| {
        MessageBar::new("preview-error", "Export preview needs a note")
            .body("Select the river walk note to include it in the preview.")
            .intent(NoticeIntent::Error)
            .action(Button::new("select-preview-note", "Select note").build(
                theme,
                |s: &mut State, tx| {
                    s.catalog.notifications.selected = true;
                    return_to_preview(s, tx);
                },
            ))
            .build(theme, cx)
    });
    let warning = (!demo.include_archive).then(|| {
        MessageBar::new("preview-warning", "Archived notes are excluded")
            .body("Include archived notes to review previous observations too.")
            .intent(NoticeIntent::Warning)
            .action(
                Button::new("include-preview-archive", "Include archive").build(
                    theme,
                    |s: &mut State, tx| {
                        s.catalog.notifications.include_archive = true;
                        return_to_preview(s, tx);
                    },
                ),
            )
            .build(theme, cx)
    });
    let success = demo.preview_ready.then(|| {
        let body = if demo.include_archive {
            "The preview includes archived observations."
        } else {
            "The preview includes current observations."
        };
        InfoBar::new("preview-ready", "Export preview is ready")
            .intent(NoticeIntent::Success)
            .body(body)
            .build(theme, cx)
    });
    let information = demo.show_session.then(|| {
        InfoBar::new("session-message", "Local workspace")
            .body("Notes and drafts are kept for the current session.")
            .on_dismiss(|s: &mut State, tx| {
                s.catalog.notifications.show_session = false;
                return_to_preview(s, tx);
            })
            .build(theme, cx)
    });
    let actions = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new(REFRESH, "Refresh preview")
                .disabled(!demo.selected)
                .build(theme, refresh),
        )
        .child(
            Button::new(ARCHIVE, "Archive river walk note")
                .disabled(s.notes[0].archived)
                .build(theme, archive),
        );
    col()
        .w_full()
        .gap(8.0)
        .child(
            card("Export preview", theme)
                .children(errors)
                .children(warning)
                .children(success)
                .children(information)
                .child(actions),
        )
        .child(activity(demo, theme))
}

fn activity(demo: &Showcase, theme: &FluentTheme) -> El {
    let button = Button::new("activity-read", "Mark all read")
        .disabled(demo.unread == 0)
        .build(theme, |s: &mut State, _| s.catalog.notifications.unread = 0);
    let unread = demo.unread;
    let inbox = row()
        .key("activity-inbox")
        .role("group")
        .label("Observation inbox")
        .gap(8.0)
        .items_center()
        .child(
            text("Observation inbox")
                .font(FluentTheme::BODY)
                .color(theme.text())
                .a11y_hidden(),
        );
    let inbox = if unread == 0 {
        inbox
    } else {
        InfoBadge::count(unread, format!("{unread} unread observations")).attach(inbox, theme)
    };
    let updates = row()
        .key("activity-updates")
        .role("group")
        .label("Field guide updates")
        .gap(8.0)
        .items_center()
        .child(
            text("Field guide updates")
                .font(FluentTheme::BODY)
                .color(theme.text())
                .a11y_hidden(),
        );
    let updates = if unread == 0 {
        updates
    } else {
        InfoBadge::dot("New updates").attach(updates, theme)
    };
    let archive = InfoBadge::icon(&glyphs::CHECK, "Archive is available").attach(
        row()
            .key("activity-archive")
            .role("group")
            .label("Archive")
            .gap(8.0)
            .items_center()
            .child(
                text("Archive")
                    .font(FluentTheme::BODY)
                    .color(theme.text())
                    .a11y_hidden(),
            ),
        theme,
    );
    card("Workspace activity", theme)
        .child(
            row()
                .w_full()
                .items_center()
                .flex_wrap()
                .gap(12.0)
                .child(inbox)
                .child(button),
        )
        .child(updates)
        .child(archive)
}
