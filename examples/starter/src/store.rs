//! Saves [`Data`] off the UI thread, in order, in the app's settings folder or the browser.

use std::ops::ControlFlow;
use std::sync::mpsc::{channel, Sender};

use hobel::prefs::Prefs;
use hobel::{task, AppHandle};

use crate::app::State;
use crate::model::Data;
use crate::theme::APP_ID;

const KEY: &str = "data";

/// Reads the saved data after the first frame and starts the writer.
pub fn load(handle: AppHandle<State>) {
    let (writer, queue) = channel::<Data>();
    let started = task::serve("save", queue, |data| {
        if let Err(error) = Prefs::open(APP_ID).set(KEY, &data) {
            eprintln!("could not save: {error}");
        }
        ControlFlow::Continue(())
    });
    let writer = started.is_ok().then_some(writer);
    let read = task::spawn("load", move || {
        let saved = Prefs::open(APP_ID).get::<Data>(KEY);
        handle.update(move |s, tx| {
            s.loaded(saved.unwrap_or_else(Data::sample), writer.map(Saver));
            tx.set_color_scheme(s.color_scheme());
            tx.instant();
        });
    });
    if let Err(error) = read {
        eprintln!("could not load: {error}");
    }
}

/// Queues whole snapshots for the writer.
#[derive(Clone)]
pub struct Saver(Sender<Data>);

impl Saver {
    pub fn save(&self, data: &Data) {
        self.0.send(data.clone()).ok();
    }
}
