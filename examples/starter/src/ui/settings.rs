use hobel::{text, El};
use hobel_icons as icons;
use hobel_kit::{Adaptive, Button, Kit, ListGroup, ListTile, Screen, Section, SegmentedControl};

use crate::app::{Sheet, State};
use crate::model::Appearance;
use crate::theme::APP_NAME;

const LOOKS: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

pub fn screen(s: &State, k: &Kit, a: &Adaptive) -> El {
    let look = SegmentedControl::new(&["System", "Light", "Dark"], LOOKS.iter().position(|l| *l == s.data.appearance))
        .label("Appearance")
        .on_pick(|s: &mut State, i, tx| s.set_appearance(LOOKS[i], tx))
        .build(k);
    let appearance = Section::new("Appearance")
        .footnote("System follows your device.")
        .child(k.panel().child(look))
        .build(k);

    let clear = Button::new("Delete all").destructive().on_press(|s: &mut State| s.sheet = Sheet::ConfirmReset).build(k);
    let data = Section::new("Your data")
        .child(
            ListGroup::new()
                .row(
                    ListTile::new("Plans")
                        .subtitle(format!("{} saved on this device", s.data.plans.len()))
                        .leading(k.icon_badge(&icons::HARD_DRIVE))
                        .trailing(clear)
                        .build(k),
                )
                .build(k),
        )
        .build(k);

    let version = text(env!("CARGO_PKG_VERSION")).font(k.ty.ui).color(k.c.text_muted);
    let about = Section::new("About")
        .child(
            ListGroup::new()
                .row(ListTile::new(APP_NAME).leading(k.icon_badge(&icons::INFO)).trailing(version).build(k))
                .build(k),
        )
        .build(k);

    Screen::new("settings", "Settings").narrow().child(appearance).child(data).child(about).build(k, a)
}
