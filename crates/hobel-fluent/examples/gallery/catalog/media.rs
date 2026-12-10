//! Original notebook covers with static, rotating and failed preview states.

use hobel::{Cx, Direction, El, ImageCache, SurfaceFit, Tx, col};
use hobel_fluent::{
    Carousel, CarouselSlide, CarouselState, FluentTheme, Image, Link, SettingsRow, Switch, Text,
    TextRole,
};
use hobel_icons as glyphs;

use super::{Page, State, card};

const SLIDES: usize = 3;

#[derive(Default)]
pub(super) struct Showcase {
    carousel: CarouselState,
    rtl: bool,
    failed_image: Option<hobel::Image>,
}

impl Showcase {
    pub(super) fn prepare(&mut self, cache: &ImageCache) {
        self.failed_image =
            Some(cache.load(&b"field notes preview fixture without image data"[..]));
    }

    pub(super) fn dismiss(&mut self) {
        self.carousel.pause();
    }

    pub(super) fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        self.carousel.poll(now, SLIDES, tx)
    }
}

pub(super) fn view(s: &State, cx: &Cx<State>, theme: &FluentTheme) -> El {
    let demo = &s.catalog.media;
    let first = s.covers.as_ref().map(|images| &images[0]);
    let second = s.covers.as_ref().map(|images| &images[1]);
    let carousel = Carousel::new("cover-gallery", "Notebook covers")
        .direction(if demo.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .rotation_every(5.0)
        .slide(CarouselSlide::new("river-preview", "River walk", || {
            slide(
                Image::new(first, 214.0).alt("A pale river line follows dark green contour curves"),
                "River walk",
                "Open river walk observations and the route notes from the eastern bank.",
                Page::Note(0),
                theme,
            )
        }))
        .slide(CarouselSlide::new("ridge-preview", "Ridge trail", || {
            slide(
                Image::new(second, 214.0)
                    .fit(SurfaceFit::Fit)
                    .alt("Layered contour curves cross the ridge trail sketch"),
                "Ridge trail",
                "Open the trail kit checklist to prepare for the ridge outing.",
                Page::Note(1),
                theme,
            )
        }))
        .slide(CarouselSlide::new(
            "archive-preview",
            "Spring route sketch",
            || {
                slide(
                    Image::new(demo.failed_image.as_ref(), 214.0)
                        .alt("Spring route sketch preview unavailable")
                        .fallback(
                            Text::new("Preview unavailable", TextRole::Body)
                                .secondary(true)
                                .build(theme)
                                .key("missing-cover"),
                        ),
                    "Spring route sketch",
                    "Open the archived spring route sketch to read the original draft.",
                    Page::Note(3),
                    theme,
                )
            },
        ))
        .build(&demo.carousel, cx, theme, |s: &mut State| {
            &mut s.catalog.media.carousel
        });
    let direction = SettingsRow::new(
        &glyphs::ARROW_UP_DOWN,
        "Right-to-left navigation",
        "Reverse the slide keyboard and chevron directions.",
    )
    .content(
        theme,
        Switch::new("rtl-carousel", "Right-to-left navigation", demo.rtl).build(
            theme,
            |s: &mut State, rtl, _| {
                s.catalog.media.rtl = rtl;
                s.catalog.media.carousel.pause();
            },
        ),
    );
    card("Notebook covers", theme)
        .child(carousel)
        .child(direction)
}

fn slide(image: Image<'_>, title: &str, destination: &str, page: Page, theme: &FluentTheme) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(image.build(theme))
        .child(Text::new(title, TextRole::Subtitle).heading(3).build(theme))
        .child(
            Link::new("cover-destination", destination)
                .build(theme, move |s: &mut State, tx| s.go(page, tx)),
        )
}
