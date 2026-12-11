//! Contextual surfaces and export settings in the Field Notes showcase.

use hobel::{Color, El, col, memo, row, text};
use hobel_fluent::{
    Button, ButtonAppearance, Drawer, DrawerViewport, FluentDensity, FluentElevation, FluentScope,
    FluentTheme, Flyout, Popover, Switch, TeachingTip,
};
use hobel_kit::Kit;

use super::{State, card};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Surface {
    #[default]
    Closed,
    Popover,
    Scoped,
    Flyout {
        formats: bool,
    },
    Tip,
    InlineDrawer,
    ModalDrawer,
}

#[derive(Default)]
pub(super) struct Overlays {
    surface: Surface,
    markdown: bool,
    references: bool,
    alternate_theme: bool,
    pub(super) promote: bool,
}

impl Overlays {
    pub(super) fn dismiss(&mut self) {
        self.surface = Surface::Closed;
    }
}

fn close(s: &mut State, _: &mut hobel::Tx) {
    s.catalog.overlays.dismiss();
}

fn words(body: impl Into<String>, t: &FluentTheme) -> El {
    text(body.into())
        .font(FluentTheme::BODY)
        .color(t.secondary_text())
        .wrap()
        .min_w(0.0)
}

pub(super) fn view(
    s: &State,
    t: &FluentTheme,
    k: &Kit,
    viewport: DrawerViewport,
    layer: &mut Vec<El>,
) -> El {
    let state = &s.catalog.overlays;
    let immediate = t.immediate_presence();
    let details =
        Button::new("export-details-open", "About export").build(t, move |s: &mut State, tx| {
            if immediate {
                tx.instant();
            }
            s.catalog.overlays.surface = Surface::Popover;
        });
    let details = Popover::new("export-details", "About export", details)
        .open(state.surface == Surface::Popover)
        .content(
            col()
                .gap(8.0)
                .child(words(
                    "Export keeps your original notes in the notebook.",
                    t,
                ))
                .child(Button::new("export-details-done", "Got it").build(t, move |s, tx| {
                    if immediate {
                        tx.instant();
                    }
                    close(s, tx);
                })),
        )
        .build(t, k, layer, close);

    let format = if state.markdown {
        "Markdown"
    } else {
        "Plain text"
    };
    let flyout = Button::new("export-flyout-open", "Export format").build(t, |s: &mut State, _| {
        s.catalog.overlays.surface = Surface::Flyout { formats: false };
    });
    let mut nested = Vec::new();
    let format_menu =
        Button::new("export-formats-open", "Change format").build(t, |s: &mut State, _| {
            s.catalog.overlays.surface = Surface::Flyout { formats: true };
        });
    let format_menu = Flyout::anchored("export-formats", "Change format", format_menu)
        .open(matches!(state.surface, Surface::Flyout { formats: true }))
        .width(200.0)
        .content(
            col()
                .gap(6.0)
                .items_start()
                .child(
                    Button::new("export-select-text", "Plain text")
                        .build(t, |s: &mut State, _| choose(s, false)),
                )
                .child(
                    Button::new("export-select-markdown", "Markdown")
                        .build(t, |s: &mut State, _| choose(s, true)),
                ),
        )
        .build(t, k, &mut nested, |s: &mut State, _| {
            s.catalog.overlays.surface = Surface::Flyout { formats: false }
        });
    let flyout = Flyout::anchored("export-flyout", "Export format", flyout)
        .open(matches!(state.surface, Surface::Flyout { .. }))
        .content(
            col()
                .gap(8.0)
                .child(words(format!("Current format: {format}"), t))
                .child(format_menu),
        )
        .build(t, k, layer, close);
    layer.extend(nested);

    let tip = Button::new("export-tip-open", "Show export tip").build(t, |s: &mut State, _| {
        s.catalog.overlays.surface = Surface::Tip;
    });
    let inline = Button::new("export-inline-open", "Inline settings")
        .build(t, |s: &mut State, _| {
            s.catalog.overlays.surface = if s.catalog.overlays.surface == Surface::InlineDrawer {
                Surface::Closed
            } else {
                Surface::InlineDrawer
            };
        })
        .expanded(state.surface == Surface::InlineDrawer);
    let modal = Button::new("export-drawer-open", "Overlay settings")
        .build(t, |s: &mut State, _| {
            s.catalog.overlays.surface = Surface::ModalDrawer
        })
        .has_popup(hobel::HasPopup::Dialog)
        .expanded(state.surface == Surface::ModalDrawer);

    if state.surface == Surface::Tip {
        TeachingTip::new(
            "export-tip",
            "export-inline-open",
            "Preview as you edit",
            "Inline settings keep the export summary beside the options.",
            "Dismiss",
        )
        .action(
            Button::new("export-tip-try", "Try it")
                .appearance(ButtonAppearance::Primary)
                .build(t, |s: &mut State, tx| {
                    s.catalog.overlays.surface = Surface::InlineDrawer;
                    tx.focus("export-inline-open", true);
                }),
        )
        .mount(t, k, layer, close);
    }

    let main = card("Export preview", t)
        .key("export-preview")
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(details)
                .child(flyout)
                .child(tip)
                .child(inline)
                .child(modal),
        )
        .child(words(
            if state.references {
                format!("{format} with source references")
            } else {
                format!("{format} without source references")
            },
            t,
        ))
        .child(scoped_appearance(state, t, k.dark, layer));

    let settings = || {
        col()
            .w_full()
            .gap(12.0)
            .child(words(
                "Choose the details to include with your field notes.",
                t,
            ))
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .justify_between()
                    .child(words("Include references", t).shrink())
                    .child(
                        Switch::new("export-references", "Include references", state.references)
                            .build(t, |s: &mut State, on, _| s.catalog.overlays.references = on),
                    ),
            )
    };
    if state.surface == Surface::ModalDrawer {
        Drawer::new("export-drawer", "Export settings", settings())
            .footer(
                Button::new("export-drawer-done", "Done")
                    .appearance(ButtonAppearance::Primary)
                    .build(t, close),
            )
            .modal("export-drawer-open", viewport, t, k, layer, close);
    }

    Drawer::new("export-inline", "Export settings", settings()).inline(
        main,
        state.surface == Surface::InlineDrawer,
        "export-inline-open",
        t,
        close,
    )
}

fn choose(s: &mut State, markdown: bool) {
    s.catalog.overlays.markdown = markdown;
    s.catalog.overlays.surface = Surface::Flyout { formats: false };
}

fn scoped_appearance(state: &Overlays, theme: &FluentTheme, dark: bool, layer: &mut Vec<El>) -> El {
    let root = FluentScope::new(*theme, dark);
    let accent = if state.alternate_theme {
        super::super::shade(0x8144ad)
    } else {
        super::super::shade(0x006a62)
    };
    let scoped = root
        .accent(accent, Color::WHITE)
        .surface(super::super::shade(0x17332e), Color::WHITE)
        .density(FluentDensity::Compact)
        .elevation(FluentElevation::Flat);
    let trigger = memo("scope-open", scoped, || {
        Button::new("scope-open", "Preview export accent")
            .appearance(ButtonAppearance::Primary)
            .build(scoped.theme(), |s: &mut State, _| {
                s.catalog.overlays.surface = Surface::Scoped
            })
    });
    let popup = Popover::new("scope-preview", "Export accent", trigger)
        .open(state.surface == Surface::Scoped)
        .content(
            col()
                .gap(8.0)
                .child(words(
                    "The export preview uses a local accent and density.",
                    scoped.theme(),
                ))
                .child(
                    Button::new("scope-change-accent", "Change accent")
                        .appearance(ButtonAppearance::Primary)
                        .build(scoped.theme(), |s: &mut State, _| {
                            s.catalog.overlays.alternate_theme =
                                !s.catalog.overlays.alternate_theme;
                        }),
                ),
        )
        .build_scoped(&scoped, layer, close);
    card("Export appearance", root.theme())
        .child(words(
            "The notebook follows your window theme.",
            root.theme(),
        ))
        .child(popup)
}
