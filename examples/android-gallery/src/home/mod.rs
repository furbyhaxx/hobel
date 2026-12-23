//! Inline launcher shortcuts and home widgets demonstration.

use hobel::app_shortcuts::{self, Action};
use hobel::home_widgets::{self, Card};
use hobel::{AppHandle, Cx, El, TextEdit, Tx, col, row, text};
use hobel_kit::{Button, ButtonVariant, Kit, TextInput};
use std::sync::mpsc::SyncSender;

use crate::hub::Hub;

mod persistence;
mod store;

#[cfg(test)]
use persistence::loaded;
pub(crate) use persistence::ready;

const BASE: &str = "hobel-gallery://home/";
const KINDS: [&str; 2] = ["sessions", "favorites"];
const SAMPLE: [(&str, &str); 3] = [("a7", "Orchard"), ("b2", "Field notes"), ("c9", "Sketches")];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Session {
    id: &'static str,
    title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Destination {
    List,
    Composer(usize),
    Session(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route<'a> {
    New,
    List,
    Session(&'a str),
    Invalid,
    Other,
}

enum PendingRoute {
    New,
    List,
    Session(String),
    Invalid,
}

impl PendingRoute {
    fn from_route(route: Route<'_>) -> Option<Self> {
        match route {
            Route::New => Some(Self::New),
            Route::List => Some(Self::List),
            Route::Session(id) => Some(Self::Session(id.to_owned())),
            Route::Invalid => Some(Self::Invalid),
            Route::Other => None,
        }
    }

    fn route(&self) -> Route<'_> {
        match self {
            Self::New => Route::New,
            Self::List => Route::List,
            Self::Session(id) => Route::Session(id),
            Self::Invalid => Route::Invalid,
        }
    }
}

enum Storage {
    Loading(Vec<PendingRoute>),
    Ready,
    Failed,
}

struct Save {
    snapshot: store::Snapshot,
    revision: u64,
    reset: bool,
}

fn parse_route(url: &str) -> Route<'_> {
    let Some(path) = url.strip_prefix(BASE) else {
        // Reserve malformed attempts at the home authority too, so the generic
        // link demo cannot echo a private home URL.
        let authority = url
            .strip_prefix("hobel-gallery://")
            .and_then(|rest| rest.split(['/', '?', '#']).next())
            .unwrap_or_default();
        let host = authority.rsplit('@').next().unwrap_or_default();
        return if host.eq_ignore_ascii_case("home")
            || host.to_ascii_lowercase().starts_with("home:")
            || authority.to_ascii_lowercase().starts_with("home@")
        {
            Route::Invalid
        } else {
            Route::Other
        };
    };
    match path {
        "new" => Route::New,
        "list" => Route::List,
        _ => match path.strip_prefix("session/") {
            Some(id)
                if !id.is_empty()
                    && id.len() <= 48
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') =>
            {
                Route::Session(id)
            }
            _ => Route::Invalid,
        },
    }
}

pub(crate) struct Home {
    handle: Option<AppHandle<Hub>>,
    storage: Storage,
    writer: Option<SyncSender<Save>>,
    revision: u64,
    storage_status: String,
    signed_in: bool,
    sessions: Vec<Session>,
    recents: Vec<&'static str>,
    destination: Destination,
    drafts: Vec<TextEdit>,
    rename: TextEdit,
    events: u64,
    epoch: u64,
    launch_status: String,
    publication_status: String,
    shortcuts_status: String,
    widget_status: String,
    kind: &'static str,
    instances: Vec<(i32, i32, i32)>,
}

impl Default for Home {
    fn default() -> Self {
        Self {
            handle: None,
            storage: Storage::Loading(Vec::new()),
            writer: None,
            revision: 0,
            storage_status: "Loading sample account…".into(),
            signed_in: false,
            sessions: SAMPLE
                .iter()
                .map(|&(id, title)| Session {
                    id,
                    title: title.into(),
                })
                .collect(),
            recents: SAMPLE.iter().map(|&(id, _)| id).collect(),
            destination: Destination::List,
            drafts: Vec::new(),
            rename: TextEdit::default(),
            events: 0,
            epoch: 0,
            launch_status: "Loading sample account…".into(),
            publication_status: "Recents have not been published.".into(),
            shortcuts_status: "Recents have not been published.".into(),
            widget_status: "Choose a widget kind, then preview or place it.".into(),
            kind: KINDS[0],
            instances: Vec::new(),
        }
    }
}

impl Home {
    fn session(&self, id: &str) -> Option<&Session> {
        self.signed_in
            .then(|| self.sessions.iter().find(|s| s.id == id))
            .flatten()
    }

    fn open(&mut self, route: Route<'_>) -> Option<&'static str> {
        if route == Route::Other {
            return None;
        }
        self.events = self.events.saturating_add(1);
        match route {
            Route::New => {
                self.drafts.push(TextEdit::default());
                self.destination = Destination::Composer(self.drafts.len() - 1);
                self.launch_status = "New composer opened. Earlier drafts are kept below.".into();
            }
            Route::List => {
                self.destination = Destination::List;
                self.launch_status = "Session list opened.".into();
            }
            Route::Session(id) => {
                if let Some(session) = self.session(id).cloned() {
                    self.recents.retain(|&recent| recent != session.id);
                    self.recents.insert(0, session.id);
                    self.rename = TextEdit::new(&session.title);
                    self.destination = Destination::Session(session.id);
                    self.launch_status = format!("Opened {}.", session.title);
                    return Some(session.id);
                }
                self.destination = Destination::List;
                self.launch_status =
                    "Session unavailable. It may have been deleted or signed out.".into();
            }
            Route::Invalid => self.launch_status = "Invalid home link ignored.".into(),
            Route::Other => unreachable!(),
        }
        None
    }

    fn action(&self, id: &str) -> Option<Action> {
        self.session(id).map(|session| {
            Action::new(
                session.id,
                &session.title,
                format!("{BASE}session/{}", session.id),
            )
        })
    }

    fn actions(&self) -> Vec<Action> {
        self.recents
            .iter()
            .filter_map(|id| self.action(id))
            .collect()
    }

    fn card(&self, kind: &str, only: Option<&str>) -> Card {
        let title = if kind == "favorites" {
            "Favorite sessions"
        } else {
            "Recent sessions"
        };
        let mut card = Card::new(title, "New session", format!("{BASE}new"));
        if let Some(id) = only {
            if let Some(session) = self.session(id) {
                card = card.row(&session.title, format!("{BASE}session/{}", session.id));
            }
            return card;
        }
        for id in &self.recents {
            if let Some(session) = self.session(id) {
                card = card.row(&session.title, format!("{BASE}session/{}", session.id));
            }
        }
        card
    }
}

/// Store the hub handle before calling `ready`, including on a cold link launch.
pub(crate) fn set_handle(s: &mut Hub, handle: AppHandle<Hub>) {
    s.home.handle = Some(handle);
}

fn reply<T: std::fmt::Debug + Send + 'static, E: std::fmt::Display + Send + 'static>(
    home: &Home,
    widget: bool,
    label: &'static str,
) -> impl FnOnce(Result<T, E>) + Send + 'static {
    let handle = home.handle.clone();
    let epoch = home.epoch;
    move |result| {
        let message = match result {
            Ok(value) => format!("{label}: {value:?}"),
            Err(error) => format!("{label}: {error}"),
        };
        if let Some(handle) = handle {
            handle.update(move |s, tx| {
                if s.home.epoch == epoch {
                    if widget {
                        s.home.widget_status = message;
                    } else {
                        s.home.shortcuts_status = message;
                    }
                    tx.instant();
                }
            });
        }
    }
}

fn publish(home: &mut Home) {
    home.publication_status = "Publishing recents…".into();
    let handle = home.handle.clone();
    let epoch = home.epoch;
    app_shortcuts::publish(home.actions(), move |result| {
        if let Some(handle) = handle {
            handle.update(move |s, tx| {
                if s.home.epoch == epoch {
                    s.home.publication_status = match result {
                        Ok(result) => format!(
                            "Manager published: {:?}; omitted: {:?}. The launcher may show fewer.",
                            result.published, result.omitted
                        ),
                        Err(error) => format!("Publish recents: {error}"),
                    };
                    tx.instant();
                }
            });
        }
    });
}

fn invalidate_widgets(home: &Home) {
    for kind in KINDS {
        home_widgets::clear(kind, reply(home, true, "Widget cleared"));
    }
}

fn refresh(home: &mut Home) {
    for session in &home.sessions {
        if home.signed_in {
            app_shortcuts::enable(session.id, reply(home, false, "Enable"));
            if let Some(action) = home.action(session.id) {
                app_shortcuts::update(action, reply(home, false, "Update pin"));
            }
        }
    }
    publish(home);
    let handle = home.handle.clone();
    let epoch = home.epoch;
    app_shortcuts::pinned(move |result| {
        if let Some(handle) = handle {
            handle.update(move |s, tx| {
                if s.home.epoch == epoch {
                    s.home.shortcuts_status = match result {
                        Ok(ids) => {
                            format!("Confirmed pinned IDs: {ids:?}. Launcher display may differ.")
                        }
                        Err(e) => format!("Pinned query: {e}"),
                    };
                    tx.instant();
                }
            });
        }
    });
}

fn snapshot(home: &Home) -> store::Snapshot {
    store::Snapshot {
        signed_in: home.signed_in,
        sessions: home.sessions.clone(),
        recents: home.recents.clone(),
    }
}

fn save(home: &mut Home, reset: bool) {
    home.revision = home.revision.wrapping_add(1);
    let item = Save {
        snapshot: if reset {
            store::Snapshot::fresh()
        } else {
            snapshot(home)
        },
        revision: home.revision,
        reset,
    };
    home.storage_status = "Saving account…".into();
    if let Some(writer) = &home.writer {
        if let Err(error) = writer.try_send(item) {
            home.storage_status = format!("Account not saved: {error}. Try Save account again.");
        }
    } else {
        home.storage_status = "Account storage is unavailable; changes are not saved.".into();
    }
}

fn dispatch(home: &mut Home, route: Route<'_>) {
    if let Route::Session(id) = route {
        if home.session(id).is_none() && SAMPLE.iter().any(|&(known, _)| known == id) {
            app_shortcuts::disable(id, reply(home, false, "Disable unavailable pin"));
        }
    }
    if let Some(id) = home.open(route) {
        save(home, false);
        app_shortcuts::report_used(id, reply(home, false, "Report use"));
        publish(home);
    }
}

fn receive(home: &mut Home, url: &str) -> bool {
    let Some(route) = PendingRoute::from_route(parse_route(url)) else {
        return false;
    };
    if let Storage::Loading(pending) = &mut home.storage {
        if pending.len() < 64 {
            pending.push(route);
        } else {
            home.launch_status = "Too many home links while loading; try again.".into();
        }
    } else {
        dispatch(home, route.route());
    }
    true
}

pub(crate) fn route(s: &mut Hub, url: &str, _tx: &mut Tx) -> bool {
    receive(&mut s.home, url)
}

fn instances(home: &mut Home) {
    home.instances.clear();
    home.widget_status = "Loading widget instances…".into();
    let handle = home.handle.clone();
    let epoch = home.epoch;
    let kind = home.kind;
    home_widgets::instances(kind, move |result| {
        if let Some(handle) = handle {
            handle.update(move |s, tx| {
                if s.home.epoch == epoch && s.home.kind == kind {
                    match result {
                        Ok(items) => {
                            s.home.instances = items
                                .into_iter()
                                .map(|i| (i.id, i.width, i.height))
                                .collect();
                            s.home.widget_status =
                                format!("{}: {} live instance(s).", kind, s.home.instances.len());
                        }
                        Err(e) => s.home.widget_status = format!("List instances: {e}"),
                    }
                    tx.instant();
                }
            });
        }
    });
}

fn sign_out(home: &mut Home) {
    home.epoch = home.epoch.wrapping_add(1);
    home.signed_in = false;
    home.destination = Destination::List;
    home.drafts.clear();
    home.rename = TextEdit::default();
    home.launch_status = "Signed out. Session links are unavailable.".into();
    save(home, false);
    publish(home);
    for &(id, _) in &SAMPLE {
        app_shortcuts::disable(id, reply(home, false, "Disable pin"));
    }
    invalidate_widgets(home);
}

fn restore(home: &mut Home) {
    home.epoch = home.epoch.wrapping_add(1);
    home.signed_in = true;
    home.launch_status = "Sample account restored. Publish widgets again to show content.".into();
    save(home, false);
    refresh(home);
}

fn delete(home: &mut Home, id: &'static str) {
    home.epoch = home.epoch.wrapping_add(1);
    home.sessions.retain(|session| session.id != id);
    home.recents.retain(|&recent| recent != id);
    home.destination = Destination::List;
    home.launch_status =
        "Session deleted locally. Disabling its shortcut and clearing widgets…".into();
    save(home, false);
    app_shortcuts::disable(id, reply(home, false, "Disable deleted pin"));
    publish(home);
    invalidate_widgets(home);
}

pub(crate) fn view(s: &Hub, cx: &mut Cx<Hub>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let home = &s.home;
    if matches!(home.storage, Storage::Loading(_)) {
        return col()
            .key("home-demo")
            .w_full()
            .gap(10.0)
            .padding(16.0)
            .radius(12.0)
            .fill(k.c.layer_01)
            .child(
                text("Home screen")
                    .font(k.ty.body_medium)
                    .color(k.c.text_base),
            )
            .child(
                text(home.storage_status.clone())
                    .font(k.ty.ui)
                    .color(k.c.text_muted)
                    .wrap(),
            );
    }
    if matches!(home.storage, Storage::Failed) {
        let recovery = if home.writer.is_some() {
            Button::new("Reset sample account")
                .on_press(|s: &mut Hub| save(&mut s.home, true))
                .build(&k)
        } else {
            Button::new("Retry account storage")
                .on_press_tx(|s: &mut Hub, tx: &mut Tx| ready(s, tx))
                .build(&k)
        };
        return col()
            .key("home-demo")
            .w_full()
            .gap(10.0)
            .padding(16.0)
            .radius(12.0)
            .fill(k.c.layer_01)
            .child(
                text("Home screen")
                    .font(k.ty.body_medium)
                    .color(k.c.text_base),
            )
            .child(
                text(home.storage_status.clone())
                    .font(k.ty.ui)
                    .color(k.c.text_muted)
                    .wrap(),
            )
            .child(
                text("Reset replaces the damaged sample account and its saved session changes.")
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .wrap(),
            )
            .child(recovery.w_full().min_h(48.0));
    }
    let label = |value: String| {
        text(value)
            .font(k.ty.ui)
            .color(k.c.text_base)
            .wrap()
            .w_full()
    };
    let small = |value: String| {
        text(value)
            .font(k.ty.small)
            .color(k.c.text_muted)
            .wrap()
            .w_full()
    };
    let button = |title: &'static str, action: fn(&mut Hub)| {
        Button::new(title)
            .variant(ButtonVariant::Outline)
            .on_press(action)
            .build(&k)
            .w_full()
            .min_h(48.0)
    };
    let destination = match &home.destination {
        Destination::List => "Session list".to_owned(),
        Destination::Composer(index) => format!("Composer {}", index + 1),
        Destination::Session(id) => home
            .session(id)
            .map(|s| format!("Session: {}", s.title))
            .unwrap_or_else(|| "Session unavailable".into()),
    };
    let mut content = col().key("home-demo").w_full().gap(10.0).padding(16.0).radius(12.0).fill(k.c.layer_01)
        .child(text("Home screen").font(k.ty.body_medium).color(k.c.text_base))
        .child(small("Use the launcher shortcut or a widget to return here. Sample data only; launcher surfaces are visible to others.".into()))
        .child(label(format!("Destination: {destination} · {} home events", home.events)))
        .child(label(home.launch_status.clone()))
        .child(button("New composer", |s| { s.home.open(Route::New); }))
        .child(button("Session list", |s| { s.home.open(Route::List); }));

    if let Destination::Composer(index) = home.destination {
        if let Some(draft) = home.drafts.get(index) {
            content = content.child(
                TextInput::new(draft)
                    .label("Draft")
                    .placeholder("Write a note")
                    .on_edit(move |s: &mut Hub| &mut s.home.drafts[index])
                    .build(&k)
                    .key(format!("home-draft-{index}"))
                    .w_full(),
            );
        }
    }
    if !home.drafts.is_empty() {
        content = content.child(small("Earlier drafts".into()));
        for index in 0..home.drafts.len() {
            content = content.child(
                Button::new(format!("Open draft {}", index + 1))
                    .variant(ButtonVariant::Outline)
                    .on_press(move |s: &mut Hub| {
                        s.home.destination = Destination::Composer(index);
                        s.home.launch_status = "Draft restored.".into();
                    })
                    .build(&k)
                    .w_full()
                    .min_h(48.0),
            );
        }
    }
    if home.signed_in {
        content = content.child(small(
            "Sessions · tap to open and move to the top of recents".into(),
        ));
        for id in &home.recents {
            if let Some(session) = home.session(id) {
                let id = session.id;
                content = content.child(
                    Button::new(format!("Open {}", session.title))
                        .variant(ButtonVariant::Outline)
                        .on_press(move |s: &mut Hub| {
                            dispatch(&mut s.home, Route::Session(id));
                        })
                        .build(&k)
                        .w_full()
                        .min_h(48.0),
                );
            }
        }
        if let Destination::Session(id) = home.destination {
            content = content
                .child(
                    TextInput::new(&home.rename)
                        .label("Session name")
                        .on_edit(|s: &mut Hub| &mut s.home.rename)
                        .build(&k)
                        .w_full(),
                )
                .child(button("Rename selected session", |s| {
                    if let Destination::Session(id) = s.home.destination {
                        let title = s.home.rename.text.trim().to_owned();
                        if title.is_empty() {
                            s.home.launch_status = "Enter a session name first.".into();
                        } else if title.len() > 256 {
                            s.home.launch_status = "Session names must be at most 256 bytes.".into();
                        } else if let Some(session) =
                            s.home.sessions.iter_mut().find(|session| session.id == id)
                        {
                            session.title = title;
                            s.home.launch_status =
                                "Renamed. Clearing widget content; publish it again after the result.".into();
                            s.home.epoch = s.home.epoch.wrapping_add(1);
                            save(&mut s.home, false);
                            if let Some(action) = s.home.action(id) {
                                app_shortcuts::update(action, reply(&s.home, false, "Update pin"));
                            }
                            publish(&mut s.home);
                            invalidate_widgets(&s.home);
                        }
                    }
                }))
                .child(
                    Button::new("Pin selected session")
                        .variant(ButtonVariant::Outline)
                        .on_press(move |s: &mut Hub| {
                            if s.home.session(id).is_some() {
                                s.home.shortcuts_status = "Requesting pin…".into();
                                app_shortcuts::request_pin(
                                    id,
                                    reply(&s.home, false, "Pin requested (not yet confirmed)"),
                                );
                            }
                        })
                        .build(&k)
                        .w_full()
                        .min_h(48.0),
                )
                .child(
                    Button::new("Remove selected from recents")
                        .variant(ButtonVariant::Outline)
                        .on_press(move |s: &mut Hub| {
                            if s.home.session(id).is_some() {
                                s.home.recents.retain(|&recent| recent != id);
                                s.home.launch_status =
                                    "Removed from recents; any pin remains available.".into();
                                save(&mut s.home, false);
                                publish(&mut s.home);
                            }
                        })
                        .build(&k)
                        .w_full()
                        .min_h(48.0),
                )
                .child(
                    Button::new("Delete selected session")
                        .variant(ButtonVariant::Outline)
                        .on_press(move |s: &mut Hub| {
                            if s.home.session(id).is_some() {
                                delete(&mut s.home, id);
                            }
                        })
                        .build(&k)
                        .w_full()
                        .min_h(48.0),
                );
        }
        content = content
            .child(button("Publish recents", |s| publish(&mut s.home)))
            .child(button("Refresh shortcuts and pins", |s| {
                refresh(&mut s.home)
            }))
            .child(button("Sign out", |s| sign_out(&mut s.home)));
    } else {
        content = content.child(button("Restore sample account", |s| restore(&mut s.home)));
    }
    content = content.child(small(home.storage_status.clone()))
        .child(button("Save account now", |s| save(&mut s.home, false)))
        .child(small(home.publication_status.clone())).child(small(home.shortcuts_status.clone()))
        .child(text("Widgets").font(k.ty.ui_medium).color(k.c.text_base))
        .child(small(format!("Kind: {}. Pinning opens the launcher request; if unavailable, use your launcher's Widgets picker.", home.kind)))
        .child(row().w_full().gap(8.0)
            .child(Button::new("Recent sessions").on_press(|s: &mut Hub| { s.home.kind = KINDS[0]; instances(&mut s.home); }).build(&k).grow(1.0).min_h(48.0))
            .child(Button::new("Favorites").on_press(|s: &mut Hub| { s.home.kind = KINDS[1]; instances(&mut s.home); }).build(&k).grow(1.0).min_h(48.0)))
        .child(small(home.widget_status.clone()))
        .child(button("Refresh widget instances", |s| instances(&mut s.home)))
        .child(button("Request widget placement", |s| {
            s.home.widget_status = "Requesting placement…".into();
            home_widgets::request_pin(s.home.kind, reply(&s.home, true, "Placement requested (not yet confirmed)"));
        }))
        .child(button("Clear all for this kind", |s| {
            home_widgets::clear(s.home.kind, reply(&s.home, true, "Clear kind"));
        }));
    if home.signed_in {
        content = content
            .child(small(format!(
                "Preview: {} · {} · New session",
                if home.kind == "favorites" {
                    "Favorite sessions"
                } else {
                    "Recent sessions"
                },
                home.recents
                    .iter()
                    .filter_map(|id| home.session(id).map(|s| s.title.as_str()))
                    .collect::<Vec<_>>()
                    .join(" · ")
            )))
            .child(button("Publish widget preview", |s| {
                if s.home.signed_in {
                    home_widgets::publish(
                        s.home.kind,
                        s.home.card(s.home.kind, None),
                        reply(&s.home, true, "Publish default"),
                    );
                }
            }));
        for &(instance, width, height) in &home.instances {
            content = content.child(label(format!("Widget {instance} · {width} × {height} dp")));
            for session in &home.sessions {
                let id = session.id;
                content = content.child(
                    Button::new(format!("Show {} on widget {instance}", session.title))
                        .variant(ButtonVariant::Outline)
                        .on_press(move |s: &mut Hub| {
                            if s.home.session(id).is_some() {
                                home_widgets::publish_instance(
                                    s.home.kind,
                                    instance,
                                    s.home.card(s.home.kind, Some(id)),
                                    reply(&s.home, true, "Publish instance"),
                                );
                            }
                        })
                        .build(&k)
                        .w_full()
                        .min_h(48.0),
                );
            }
            content = content.child(
                Button::new(format!("Clear override for widget {instance}"))
                    .variant(ButtonVariant::Outline)
                    .on_press(move |s: &mut Hub| {
                        home_widgets::clear_instance(
                            s.home.kind,
                            instance,
                            reply(&s.home, true, "Clear instance"),
                        )
                    })
                    .build(&k)
                    .w_full()
                    .min_h(48.0),
            );
        }
    }
    content
}

#[cfg(test)]
mod tests;
