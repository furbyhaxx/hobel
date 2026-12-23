# Recipes

Complete screens and data code to copy and rename. Every Rust block compiles in Hobel's test suite. `k` is the `Kit` from `BRAND.kit(..)`, `a` the `Adaptive` for the room the screen has. The starter from `hobel create` already shows navigation, an overview, list and detail, search and filters, a form, settings, saving and Undo.

- [Data from a server](#data-from-a-server)
- [Loading, failed, empty](#loading-failed-empty)
- [Covers and photos](#covers-and-photos)
- [Playing audio](#playing-audio)
- [Chat, log or terminal](#chat-log-or-terminal)
- [Long lists](#long-lists)
- [A form that checks its fields](#a-form-that-checks-its-fields)
- [Today, weeks and streaks](#today-weeks-and-streaks)
- [A ring with a number in it](#a-ring-with-a-number-in-it)
- [Something only the desktop can do](#something-only-the-desktop-can-do)

## Data from a server

Test against a local fixture first. Include connection, loading, populated, empty, expired session and retry scenes. Use invented account details. Keep real tokens out of scenes, screenshots, URLs, logs and source control.

`ehttp` is one client for desktop, Android and web. Add it with `cargo add ehttp --no-default-features --features rustls-ring`. Keep an `AppHandle<State>` in the state (from `app.handle()` in `start`, handed over in `on_ready`).

```rust
use hobel::AppHandle;
use serde::Deserialize;

#[derive(Clone, Deserialize)]
struct Book {
    id: String,
    title: String,
}

#[derive(Default)]
enum Load<T> {
    #[default]
    Waiting,
    Ready(T),
    Failed(String),
}

#[derive(Default)]
struct State {
    server: String,
    token: String,
    books: Load<Vec<Book>>,
    request: u64,
    handle: Option<AppHandle<State>>,
}

impl State {
    fn refresh(&mut self) {
        let Some(handle) = self.handle.clone() else { return };
        self.request += 1;
        let current = self.request;
        self.books = Load::Waiting;
        let mut request = ehttp::Request::get(format!("{}/api/books", self.server.trim_end_matches('/')));
        request.headers.insert("Authorization", format!("Bearer {}", self.token));
        ehttp::fetch(request, move |answer| {
            let books = parse(answer);
            handle.update_if(move |s, _| {
                if s.request != current {
                    return false; // a newer request is on its way
                }
                s.books = match books {
                    Ok(books) => Load::Ready(books),
                    Err(message) => Load::Failed(message),
                };
                true
            });
        });
    }
}

fn parse(answer: ehttp::Result<ehttp::Response>) -> Result<Vec<Book>, String> {
    let response = answer.map_err(|_| "Can't reach the server. Check the address and your connection.".to_owned())?;
    match response.status {
        200 => serde_json::from_slice(&response.bytes).map_err(|_| "The server sent something unexpected.".to_owned()),
        401 | 403 => Err("The server refused the login. Sign in again.".to_owned()),
        status => Err(format!("The server answered with error {status}. Try again in a moment.")),
    }
}
```

`Request::post(url, body)` sends bytes. A browser only talks to servers that allow it (CORS); say so on the connect screen of a web build.

## Loading, failed, empty

One function decides what a list area shows, so no state is forgotten.

```rust
use hobel::{col, row, El};
use hobel_icons as icons;
use hobel_kit::{EmptyState, Kit, ListGroup, ListTile, Skeleton};

enum Load<T> {
    Waiting,
    Ready(T),
    Failed(String),
}
struct State {
    books: Load<Vec<String>>,
}
impl State {
    fn refresh(&mut self) {}
}

fn books(s: &State, k: &Kit) -> El {
    match &s.books {
        Load::Waiting => {
            let bone = || {
                let lines = col().grow(1.0).gap(8.0);
                let lines = lines.child(Skeleton::line(0.6, 14.0).build(k)).child(Skeleton::line(0.35, 12.0).build(k));
                row().w_full().px(16.0).py(12.0).gap(12.0).child(Skeleton::rectangle(40.0, 8.0).build(k).w(40.0)).child(lines)
            };
            ListGroup::new().rows((0..6).map(|_| bone())).build(k).label("Loading books")
        }
        Load::Failed(message) => EmptyState::new("Couldn't load your books")
            .description(message)
            .icon(&icons::CLOUD_OFF)
            .action("Try again", State::refresh)
            .build(k),
        Load::Ready(books) if books.is_empty() => EmptyState::new("No books yet")
            .description("Books you add on the server show up here.")
            .icon(&icons::BOOK_OPEN)
            .build(k),
        Load::Ready(books) => {
            ListGroup::new().rows(books.iter().map(|title| ListTile::new(title).build(k))).build(k)
        }
    }
}
```

## Covers and photos

Load the bytes (with `ehttp` or `include_bytes!`), hand them to one `ImageCache` in the state, keep the `Image`. It decodes off the UI thread. Always draw something while it is missing.

```rust
use hobel::{col, icon, text, El, Image, SurfaceFit};
use hobel_icons as icons;
use hobel_kit::{Adaptive, Kit, Progress};

struct Book {
    id: u64,
    title: String,
    author: String,
    progress: f32,
    cover: Option<Image>, // cache.load_scaled(bytes, 200.0, 2.0)
}
struct State {
    open: Option<u64>,
}

fn cover(k: &Kit, book: &Book) -> El {
    let frame = col().w_full().aspect_ratio(1.0).radius(k.radius.md).clip_rounded(k.radius.md).center();
    match book.cover.as_ref().filter(|c| c.is_ready() && c.error().is_none()) {
        Some(image) => frame.pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => frame.fill(k.c.layer_02).child(icon(&icons::BOOK_HEADPHONES, 40.0).color(k.c.icon_muted).a11y_hidden()),
    }
}

fn shelf(books: &[Book], k: &Kit, a: &Adaptive) -> El {
    a.grid(150.0, books.iter().map(|book| {
        let id = book.id;
        let card = col()
            .w_full()
            .gap(8.0)
            .radius(k.radius.md)
            .child(cover(k, book))
            .child(text(&book.title).font(k.ty.body_medium).color(k.c.text_base).w_full().truncate())
            .child(text(&book.author).font(k.ty.small).color(k.c.text_muted).w_full().truncate())
            .child(Progress::new(Some(book.progress)).label(format!("{} progress", book.title)).build(k));
        k.focus_ring(k.interactive(card), 2.0, 2.0)
            .key(format!("book-{id}"))
            .role("button")
            .label(format!("{} by {}", book.title, book.author))
            .on_press(move |s: &mut State| s.open = Some(id))
    }))
}
```

Create the cache in `AppSpec::setup`, which hands you the waker: `setup: Some(|s, waker| s.covers = Some(ImageCache::new(waker)))`.

## Playing audio

Keep `Player::audio` in the state, show its time, and put the bar into `Scaffold::bottom_bar` so it stays while people browse. Desktop and Android have native playback. Web needs `web-video` (on by default), a user gesture and a same-origin or CORS-enabled URL without custom headers. iOS has no playback backend yet. Handle `PlayerState::Failed` and tell people when playback is unavailable.

```rust
use hobel::{col, row, text, El, Player, Tx};
use hobel_icons as icons;
use hobel_kit::{IconButton, IconButtonVariant, Kit, Slider};

struct State {
    title: String,
    player: Option<Player>,
}

impl State {
    fn play(&mut self, title: &str, url: &str, tx: &mut Tx) {
        let player = Player::audio(url);
        player.play();
        self.title = title.to_owned();
        self.player = Some(player);
        tx.wake_after(std::time::Duration::from_millis(500));
    }
    /// Call from `AppSpec::poll`: redraws the time twice a second, only while something plays.
    fn tick(&mut self, tx: &mut Tx) -> bool {
        let playing = self.player.as_ref().is_some_and(Player::is_playing);
        if playing {
            tx.wake_after(std::time::Duration::from_millis(500));
        }
        playing
    }
    fn toggle(&mut self, tx: &mut Tx) {
        let Some(player) = &self.player else { return };
        if player.is_playing() {
            player.pause();
        } else {
            player.play();
            tx.wake_after(std::time::Duration::from_millis(500));
        }
    }
    fn skip(&mut self, seconds: f64) {
        if let Some(player) = &self.player {
            player.seek((player.time() + seconds).max(0.0));
        }
    }
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn now_playing(s: &State, k: &Kit) -> Option<El> {
    let player = s.player.as_ref()?;
    let (time, length) = (player.time(), player.duration().unwrap_or(0.0));
    let (glyph, name) = if player.is_playing() { (&icons::PAUSE, "Pause") } else { (&icons::PLAY, "Play") };
    let back = IconButton::quiet(&icons::REWIND, "Back 15 seconds").on_press(|s: &mut State| s.skip(-15.0)).build(k);
    let play = IconButton::new(glyph).variant(IconButtonVariant::Submit).label(name).on_press_tx(State::toggle).build(k);
    let copy = col()
        .grow(1.0)
        .min_w(0.0)
        .child(text(&s.title).font(k.ty.body_medium).color(k.c.text_base).w_full().truncate())
        .child(text(format!("{} of {}", clock(time), clock(length))).font(k.ty.small).color(k.c.text_muted));
    let seek = Slider::new("seek", time as f32)
        .range(0.0..=length.max(1.0) as f32)
        .label("Position")
        .hide_label()
        .value_text(clock(time))
        .on_change(|s: &mut State, value, done| {
            if let (Some(player), true) = (&s.player, done) {
                player.seek(f64::from(value));
            }
        })
        .build(k);
    let controls = row().w_full().gap(8.0).center_y().child(copy).child(back).child(play);
    Some(col().w_full().px(16.0).py(8.0).gap(4.0).fill(k.c.layer_01).child(controls).child(seek))
}
```

## Chat, log or terminal

The content scrolls itself and follows the end, so the screen is `.fixed()`. For a log or terminal, use one `text(..).font(k.ty.mono).selectable(true)` per line on `k.c.bg_deep`, and `.wide()`.

```rust
use hobel::{col, row, text, El, ScrollSpec, TextEdit};
use hobel_icons as icons;
use hobel_kit::{Adaptive, IconButton, IconButtonVariant, Kit, Screen, TextInput};

struct Message {
    mine: bool,
    body: String,
    time: String,
}
struct State {
    messages: Vec<Message>,
    draft: TextEdit,
}
impl State {
    fn send(&mut self) {
        let body = self.draft.text.trim().to_owned();
        if !body.is_empty() {
            self.messages.push(Message { mine: true, body, time: "now".into() });
            self.draft.clear();
        }
    }
}

fn chat(s: &State, k: &Kit, a: &Adaptive) -> El {
    let bubbles = s.messages.iter().enumerate().map(|(i, m)| {
        let (fill, ink) = if m.mine { (k.c.bg_accent, k.c.submit_fg) } else { (k.c.layer_01, k.c.text_base) };
        let body = text(&m.body).font(k.ty.body).color(ink).wrap().selectable(true);
        let bubble = col().max_w_frac(0.8).px(14.0).py(10.0).radius(k.radius.lg).fill(fill).child(body);
        let stamp = text(&m.time).font(k.ty.small).color(k.c.text_muted);
        let line = col().key(format!("message-{i}")).w_full().gap(4.0).child(bubble).child(stamp);
        if m.mine { line.items_end() } else { line.items_start() }
    });
    let transcript = col()
        .key("transcript")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: true })
        .child(col().w_full().gap(12.0).py(12.0).children(bubbles));
    let field = TextInput::new(&s.draft)
        .label("Message")
        .placeholder("Message")
        .on_edit(|s: &mut State| &mut s.draft)
        .on_submit(|s: &mut State, _| s.send())
        .build(k);
    let send = IconButton::new(&icons::SEND).variant(IconButtonVariant::Submit).label("Send").on_press(State::send).build(k);
    let composer = row().w_full().gap(8.0).py(12.0).center_y().child(col().grow(1.0).min_w(0.0).child(field)).child(send);
    let body = col().w_full().grow(1.0).min_h(0.0).child(transcript).child(composer);
    Screen::new("chat", "Mara").subtitle("Online").fixed().child(body).build(k, a)
}
```

## Long lists

Past a few hundred rows, build only the visible ones. The closures read the state, so they stay correct after every change.

```rust
use hobel::{col, El, ScrollSpec};
use hobel_kit::{Adaptive, Kit, ListTile, Screen};

struct Track {
    id: u64,
    title: String,
}
struct State {
    tracks: Vec<Track>,
}

fn tracks(s: &State, k: &Kit, a: &Adaptive) -> El {
    let look = k.clone();
    let rows = col().key("tracks").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).virtual_rows(
        s.tracks.len(),
        48.0,
        |s: &State, i| format!("track-{}", s.tracks[i].id).into(),
        move |s: &State, i| ListTile::new(&s.tracks[i].title).divider(true).build(&look).w_full(),
    );
    Screen::new("tracks", "Tracks").subtitle(format!("{} tracks", s.tracks.len())).fixed().child(rows).build(k, a)
}
```

## A form that checks its fields

Check when people submit, then again while they fix it. The message says how to fix it.

```rust
use hobel::{El, TextEdit};
use hobel_kit::{Button, Field, Kit, TextInput};

#[derive(Default)]
struct State {
    address: TextEdit,
    address_error: Option<&'static str>,
}

impl State {
    fn check(&mut self) -> bool {
        let text = self.address.text.trim();
        self.address_error = match text {
            "" => Some("Enter the address of your server."),
            _ if text.contains(' ') => Some("An address has no spaces, for example nas.example.com."),
            _ => None,
        };
        self.address_error.is_none()
    }
    fn connect(&mut self) {
        if self.check() { /* start the request */ }
    }
}

fn address(s: &State, k: &Kit) -> [El; 2] {
    let input = TextInput::new(&s.address)
        .label("Server address")
        .placeholder("nas.example.com")
        .invalid(s.address_error.is_some())
        .on_edit(|s: &mut State| &mut s.address)
        .on_change(|s: &mut State, _| {
            if s.address_error.is_some() {
                s.check();
            }
        })
        .on_submit(|s: &mut State, _| s.connect())
        .build(k);
    let field = Field::new().label("Server address").error(s.address_error).control(input).build(k);
    [field, Button::new("Connect").primary().on_press(State::connect).build(k)]
}
```

## Today, weeks and streaks

`cargo add chrono --features serde` works on desktop, Android and in the browser. Store dates, not "3 days ago", and pass today in so scenes and tests are the same every day.

```rust
use chrono::{Datelike, Days, NaiveDate};
use std::collections::BTreeSet;

/// Read once in `on_ready` and after midnight; scenes and tests set a fixed date instead.
fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

fn streak(done: &BTreeSet<NaiveDate>, today: NaiveDate) -> usize {
    let start = if done.contains(&today) { today } else { today - Days::new(1) };
    start.iter_days().rev().take_while(|day| done.contains(day)).count()
}

/// Monday to Sunday of the week `today` is in.
fn week(today: NaiveDate) -> impl Iterator<Item = NaiveDate> {
    (today - Days::new(u64::from(today.weekday().num_days_from_monday()))).iter_days().take(7)
}

fn spoken(day: NaiveDate, today: NaiveDate) -> String {
    match (day - today).num_days() {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 => "Yesterday".into(),
        2..=6 => day.format("%A").to_string(),
        _ if day.year() == today.year() => day.format("%-d %B").to_string(),
        _ => day.format("%-d %B %Y").to_string(),
    }
}
```

## A ring with a number in it

For a goal of the day: the ring carries the share, the text says it in words.

```rust
use hobel::{col, text, El};
use hobel_kit::{Kit, ProgressCircle};

fn goal(done: usize, all: usize, k: &Kit) -> El {
    let share = if all == 0 { 0.0 } else { done as f32 / all as f32 };
    let ring = ProgressCircle::new(share).size(120.0).label(format!("{done} of {all} done today")).build(k);
    let words = col()
        .items_center()
        .child(text(format!("{done}/{all}")).font(k.ty.title()).color(k.c.text_base))
        .child(text("today").font(k.ty.small).color(k.c.text_muted))
        .a11y_hidden();
    col().size(120.0, 120.0).center().child(ring.absolute(0.0, 0.0)).child(words)
}
```

## Something only the desktop can do

Browsers have no sockets, processes or files, and phones have limits of their own. Split the work, not the screen: one module per target behind the same functions, and a screen that says what is missing.

```rust
#[cfg(not(target_arch = "wasm32"))]
mod link {
    pub const AVAILABLE: bool = true;
    pub fn open(host: &str, port: u16) -> Result<std::net::TcpStream, String> {
        std::net::TcpStream::connect((host, port)).map_err(|e| format!("Can't reach {host}: {e}"))
    }
}
#[cfg(target_arch = "wasm32")]
mod link {
    pub const AVAILABLE: bool = false;
}
```

When `!link::AVAILABLE`, show an `EmptyState` such as "Connections need the desktop or Android app" with the reason, and keep every other screen working. Run blocking calls in `hobel::task::spawn`; native-only crates go under `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]`.
