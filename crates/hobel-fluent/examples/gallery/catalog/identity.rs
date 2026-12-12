//! A small notebook contributor directory.

use hobel::{Cx, El, col, text};
use hobel_fluent::{
    Avatar, AvatarGroup, Card, Divider, FluentTheme, Persona, Presence, PresenceKind,
};

use super::{State, card};

struct Person {
    id: &'static str,
    name: &'static str,
    detail: &'static str,
    status: Presence<'static>,
}

fn people() -> [Person; 6] {
    use PresenceKind::{Available, Away, Busy, Offline};
    [
        Person {
            id: "noor",
            name: "Noor",
            detail: "Field recorder",
            status: Presence::new(Available, "Available"),
        },
        Person {
            id: "mai",
            name: "Mai Nakamura",
            detail: "Route editor",
            status: Presence::new(Busy, "Busy"),
        },
        Person {
            id: "amara",
            name: "Amara Nwosu",
            detail: "Notebook reviewer",
            status: Presence::new(Away, "Away"),
        },
        Person {
            id: "xiaoyu",
            name: "王 小雨",
            detail: "Trail mapper",
            status: Presence::new(Available, "Available"),
        },
        Person {
            id: "ana",
            name: "Ana López",
            detail: "Collection editor",
            status: Presence::new(Offline, "Offline"),
        },
        Person {
            id: "sameer",
            name: "Sameer Arora",
            detail: "Archive reviewer",
            status: Presence::new(Away, "Away"),
        },
    ]
}

impl Person {
    fn avatar(&self) -> Avatar<'static> {
        Avatar::new(self.name).presence(self.status)
    }
}

pub(super) struct Showcase {
    selected: &'static str,
    overflow_open: bool,
}

impl Default for Showcase {
    fn default() -> Self {
        Self {
            selected: "noor",
            overflow_open: false,
        }
    }
}

impl Showcase {
    pub(super) fn dismiss(&mut self) {
        self.overflow_open = false;
    }
}

pub(super) fn view(s: &State, cx: &Cx<State>, t: &FluentTheme, layer: &mut Vec<El>) -> El {
    let state = &s.catalog.identity;
    let members = people();
    let kit = t.kit(cx.system_dark());
    let mut group = AvatarGroup::new("contributors", "Notebook contributors", "More contributors")
        .open(state.overflow_open);
    for person in &members {
        group = group.item(person.id, person.avatar());
    }
    let selected = members
        .iter()
        .find(|person| person.id == state.selected)
        .unwrap_or(&members[0]);
    let mut team = Avatar::new("River survey team").group().size(48.0);
    if let Some(covers) = &s.covers {
        team = team.image(&covers[0]);
    }
    col()
        .w_full()
        .gap(8.0)
        .child(
            card("Notebook contributors", t)
                .child(group.build(
                    cx,
                    t,
                    &kit,
                    layer,
                    |s: &mut State, opened, _| s.catalog.identity.overflow_open = opened,
                    |s: &mut State, id, _| {
                        if let Some(person) = people().into_iter().find(|person| person.id == id) {
                            s.catalog.identity.selected = person.id;
                        }
                    },
                ))
                .child(Divider::horizontal().decorative().build(t))
                .child(
                    Persona::new(selected.avatar().size(48.0))
                        .detail(selected.detail)
                        .build(t, &kit)
                        .key("selected-contributor"),
                ),
        )
        .child(
            Card::new("survey-team", "Field survey")
                .header(
                    Persona::new(team)
                        .detail("Field survey collection")
                        .build(t, &kit),
                )
                .body(
                    text("Reviewers")
                        .role("heading")
                        .level(3)
                        .font(FluentTheme::BODY)
                        .color(t.text()),
                )
                .footer(
                    col()
                        .gap(10.0)
                        .children(members.iter().skip(1).take(2).map(|person| {
                            Persona::new(person.avatar())
                                .presence_only(true)
                                .detail(person.detail)
                                .build(t, &kit)
                        })),
                )
                .build(t),
        )
}
