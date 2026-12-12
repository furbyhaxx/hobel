//! A Fluent carousel with manual navigation and optional rotation.

use std::rc::Rc;

use hobel::{Cx, Direction, El, Key, LiveRegion, Tx, col, row};
use hobel_icons as glyphs;

use crate::{Button, ButtonAppearance, CarouselState, FluentTheme, Icon, Text, TextRole};

/// A named slide whose content only builds while it is selected.
pub struct CarouselSlide<'a> {
    id: &'a str,
    title: &'a str,
    body: Box<dyn FnOnce() -> El + 'a>,
}

impl<'a> CarouselSlide<'a> {
    pub fn new(id: &'a str, title: &'a str, content: impl FnOnce() -> El + 'a) -> Self {
        Self {
            id,
            title,
            body: Box::new(content),
        }
    }
}

type Access<S> = dyn for<'s> Fn(&'s mut S) -> &'s mut CarouselState;

pub struct Carousel<'a> {
    key: String,
    label: String,
    direction: Direction,
    period: Option<f64>,
    slides: Vec<CarouselSlide<'a>>,
}

impl<'a> Carousel<'a> {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            direction: Direction::Ltr,
            period: None,
            slides: Vec::new(),
        }
    }

    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    /// Offers an explicit play control. Hover and focus pause rotation until restarted.
    pub fn rotation_every(mut self, seconds: f64) -> Self {
        self.period = (seconds.is_finite() && seconds > 0.0).then_some(seconds);
        self
    }

    pub fn slide(mut self, slide: CarouselSlide<'a>) -> Self {
        self.slides.push(slide);
        self
    }

    pub fn build<S: 'static>(
        self,
        state: &CarouselState,
        cx: &Cx<S>,
        theme: &FluentTheme,
        read: impl for<'s> Fn(&'s mut S) -> &'s mut CarouselState + 'static,
    ) -> El {
        let count = self.slides.len();
        let direction = if self.direction == Direction::Auto {
            Direction::of(&self.label).unwrap_or_default()
        } else {
            self.direction
        };
        let mut root = col()
            .key(&self.key)
            .w_full()
            .min_w(0.0)
            .gap(10.0)
            .role("region")
            .role_description_static("carousel")
            .label(self.label);
        if count == 0 {
            return root;
        }
        let access: Rc<Access<S>> = Rc::new(read);
        let index = state.selected(count);
        let rtl = direction.is_rtl();
        let titles: Rc<[String]> = self
            .slides
            .iter()
            .map(|slide| slide.title.to_owned())
            .collect();
        let mut controls = row()
            .dir(direction)
            .w_full()
            .items_center()
            .gap(6.0)
            .flex_wrap();
        if let Some(period) = self.period.filter(|_| count > 1) {
            let playing = state.playing() && !cx.system_reduced_motion();
            let (label, glyph) = if playing {
                ("Pause rotation", &glyphs::PAUSE)
            } else {
                ("Play slideshow", &glyphs::PLAY)
            };
            let playback = Rc::clone(&access);
            controls = controls.child(
                Button::new(format!("{}-play", self.key), label)
                    .appearance(ButtonAppearance::Subtle)
                    .icon(glyph)
                    .disabled(cx.system_reduced_motion())
                    .build(theme, move |s, tx| {
                        let state = playback(s);
                        if state.playing() {
                            state.pause();
                        } else {
                            state.play(period, tx);
                        }
                    }),
            );
        }
        if count > 1 {
            let (prev, next) = if rtl {
                (&glyphs::CHEVRON_RIGHT, &glyphs::CHEVRON_LEFT)
            } else {
                (&glyphs::CHEVRON_LEFT, &glyphs::CHEVRON_RIGHT)
            };
            let commands = [
                (false, "prev", "Previous slide", prev),
                (true, "next", "Next slide", next),
            ];
            controls =
                controls.children(commands.into_iter().map(|(forward, id, label, glyph)| {
                    let access = Rc::clone(&access);
                    let titles = Rc::clone(&titles);
                    Icon::new(glyph, 16.0).button(
                        format!("{}-{id}", self.key),
                        label,
                        theme,
                        move |s, tx| {
                            advance(access(s), forward, &titles, tx);
                        },
                    )
                }));
        }
        controls = controls.child(
            Text::new(format!("{} of {count}", index + 1), TextRole::Caption)
                .secondary(true)
                .build(theme)
                .dir(Direction::Auto)
                .key(format!("{}-position", self.key)),
        );
        if count > 1 {
            let keys = Rc::clone(&access);
            controls = controls.on_key(move |s, event, tx| {
                let forward = match event.key {
                    Key::Left => rtl,
                    Key::Right => !rtl,
                    _ => return false,
                };
                advance(keys(s), forward, &titles, tx);
                true
            });
        }
        if self.period.is_some() {
            let focus = Rc::clone(&access);
            root = root
                .on_hover_change(move |s, over, tx| pause_on_entry(access(s), over, tx))
                .on_focus_within_change(move |s, within, tx| pause_on_entry(focus(s), within, tx));
        }
        let slide = self.slides.into_iter().nth(index);
        root.child(controls).children(slide.map(|slide| {
            col()
                .key(slide.id)
                .w_full()
                .role("group")
                .role_description_static("slide")
                .label(slide.title)
                .child((slide.body)())
        }))
    }
}

fn advance(state: &mut CarouselState, forward: bool, titles: &[String], tx: &mut Tx) {
    if state.advance(forward, titles.len()) {
        let index = state.selected(titles.len());
        tx.announce(
            format!("{}, {} of {}", titles[index], index + 1, titles.len()),
            LiveRegion::Polite,
        );
    }
}

fn pause_on_entry(state: &mut CarouselState, entered: bool, tx: &mut Tx) {
    if entered && state.playing() {
        state.pause();
    } else {
        tx.live_only();
    }
}
