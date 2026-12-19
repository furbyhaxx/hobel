//! The "Layout/Pointer hit outset" playground story: small controls that take a 44 pt target
//! through `El::hit_outset` without growing, with their hit areas outlined on demand. Press (or
//! tap) beside an icon: the first row reaches, the second row, drawn the same, does not.

use hobel::tok::{self, radius, type_};
use hobel::{Cx, El, col, el, row, text};

#[derive(Default)]
pub(crate) struct HitOutsetDemo {
    pub(crate) show_areas: bool,
    pub(crate) last: Option<&'static str>,
    pub(crate) presses: u32,
}

impl HitOutsetDemo {
    fn pressed(&mut self, what: &'static str) {
        self.last = Some(what);
        self.presses += 1;
    }
}

const ICONS: [(&str, &str); 3] = [("copy", "C"), ("edit", "E"), ("more", "…")];

pub(crate) fn view(s: &HitOutsetDemo, cx: &mut Cx<HitOutsetDemo>) -> El {
    let t = tok::theme(cx.system_dark());
    let accent = tok::accent(0, cx.system_dark());

    // A 20 pt icon, 24 pt from the next: with a 12 pt outset the areas meet and do not overlap.
    let icon = |row_key: &'static str, (name, glyph): (&'static str, &'static str), outset: f32| {
        let area = (s.show_areas && outset > 0.0).then(|| {
            el().absolute(-outset, -outset).size(20.0 + 2.0 * outset, 20.0 + 2.0 * outset)
                .radius(radius::SM).fill(accent.alpha(0.12)).border(1.0, accent.alpha(0.6))
        });
        let icon = el().key(format!("{row_key}-{name}")).size(20.0, 20.0).center().radius(radius::SM)
            .fill(t.control_track).hover_fill(t.hover).focusable(true).role("button").label(format!("{name} ({row_key})"))
            .on_press(move |s: &mut HitOutsetDemo| s.pressed(name))
            .child(text(glyph).font(type_::LABEL).color(t.text));
        let icon = if outset > 0.0 { icon.hit_outset(outset) } else { icon };
        match area {
            Some(area) => icon.child(area),
            None => icon,
        }
    };
    let icons = |row_key: &'static str, outset: f32| {
        row().gap(24.0).center_y().children(ICONS.map(|i| icon(row_key, i, outset)))
    };
    let labelled = |label: &'static str, content: El| {
        row().w_full().gap(16.0).center_y().justify_between()
            .child(text(label).font(type_::LABEL).color(t.text_secondary))
            .child(content)
    };

    // A 28 pt row that only needs height: the outset is above and below, none at the sides.
    let disclosure = row().key("disclosure").w_full().h(28.0).px(10.0).center_y().justify_between().radius(radius::SM)
        .fill(t.control_track).hover_fill(t.hover).focusable(true).role("button").label("Details")
        .on_press(|s: &mut HitOutsetDemo| s.pressed("details"))
        .hit_outset_sides(0.0, 8.0, 0.0, 8.0)
        .child(text("Details").font(type_::LABEL).color(t.text))
        .child(text(if s.show_areas { "area 44 pt tall" } else { "28 pt tall" }).font(type_::LABEL).color(t.text_secondary));

    let status = match s.last {
        Some(what) => format!("{} presses · last: {what}", s.presses),
        None => "no presses yet".to_owned(),
    };

    col().w_full().h_full().center().padding(16.0).child(
        col().w_full().max_w(420.0).gap(14.0)
            .child(text("El::hit_outset: a 44 pt target on a 20 pt control").font(type_::LABEL).color(t.text_secondary))
            .child(
                col().w_full().padding(16.0).gap(18.0).radius(radius::MD).fill(t.card).border(1.0, t.card_border)
                    .child(labelled("hit_outset(12.0)", icons("reach", 12.0)))
                    .child(labelled("no outset", icons("plain", 0.0)))
                    .child(disclosure),
            )
            .child(text(status).key("hit-outset-status").font(type_::LABEL).color(t.text).instant_changes()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use hobel::{Env, Runtime};

    #[test]
    fn a_press_beside_an_icon_reaches_it_only_with_the_outset() {
        let mut rt = Runtime::new(HitOutsetDemo::default(), view, (520.0, 320.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let tap = |rt: &mut Runtime<HitOutsetDemo>, key: &str, dx: f32| {
            let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
            let (x, y) = (e.rect[0] - dx, e.rect[1] + e.rect[3] / 2.0);
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.0);
        };
        tap(&mut rt, "reach-copy", 8.0);
        assert_eq!((rt.state.last, rt.state.presses), (Some("copy"), 1), "8 pt beside it, inside its 12 pt outset");
        tap(&mut rt, "plain-copy", 8.0);
        assert_eq!(rt.state.presses, 1, "the same press beside a plain icon reaches nothing");
        tap(&mut rt, "reach-edit", 8.0);
        assert_eq!((rt.state.last, rt.state.presses), (Some("edit"), 2), "beside the next icon, in the gap");
    }
}
