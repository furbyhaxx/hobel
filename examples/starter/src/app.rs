//! The app's state and everything a user can do to it. Screens only call these methods.

use hobel::{ColorScheme, Key, KeyEvent, TextEdit, Tx};
use hobel_kit::{NoticeIntent, ToastNotice, ToastQueue};

use crate::model::{Appearance, Area, Data, Plan};
use crate::store::Saver;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Today,
    Plans,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Today, Tab::Plans, Tab::Settings];

    pub fn id(self) -> &'static str {
        match self {
            Tab::Today => "today",
            Tab::Plans => "plans",
            Tab::Settings => "settings",
        }
    }
}

/// The one thing open over the screens.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Sheet {
    #[default]
    None,
    NewPlan,
    ConfirmReset,
}

#[derive(Default)]
pub struct State {
    pub data: Data,
    pub ready: bool,
    pub tab: Tab,
    pub open_plan: Option<u64>,
    pub search: TextEdit,
    pub area: Option<Area>,
    pub sheet: Sheet,
    pub draft_title: TextEdit,
    pub draft_note: TextEdit,
    pub draft_area: Area,
    pub toasts: ToastQueue<State>,
    saver: Option<Saver>,
}

impl State {
    pub fn loaded(&mut self, data: Data, saver: Option<Saver>) {
        self.data = data;
        self.saver = saver;
        self.ready = true;
    }

    fn save(&self) {
        if let Some(saver) = &self.saver {
            saver.save(&self.data);
        }
    }

    pub fn go(&mut self, id: &str) {
        if let Some(tab) = Tab::ALL.into_iter().find(|t| t.id() == id) {
            self.tab = tab;
            self.open_plan = None;
        }
    }

    pub fn show_plan(&mut self, id: u64) {
        self.tab = Tab::Plans;
        self.open_plan = Some(id);
    }

    /// Opens the form with new fields, so neither the last plan's text nor its undo steps come back.
    pub fn start_plan(&mut self) {
        self.draft_title = TextEdit::default();
        self.draft_note = TextEdit::default();
        self.draft_area = self.area.unwrap_or_default();
        self.sheet = Sheet::NewPlan;
    }

    pub fn can_add(&self) -> bool {
        !self.draft_title.text.trim().is_empty()
    }

    pub fn add_plan(&mut self, tx: &mut Tx) {
        if !self.can_add() {
            return;
        }
        let (title, note) = (self.draft_title.text.trim().to_owned(), self.draft_note.text.trim().to_owned());
        self.data.add(title, note, self.draft_area);
        self.sheet = Sheet::None;
        self.save();
        self.toast("Plan added", NoticeIntent::Success, tx);
    }

    pub fn toggle_done(&mut self, id: u64) {
        if let Some(plan) = self.data.plan_mut(id) {
            plan.done = !plan.done;
            self.save();
        }
    }

    /// Deletes at once and offers to undo, which beats asking first.
    pub fn delete_plan(&mut self, id: u64, tx: &mut Tx) {
        let Some(at) = self.data.plans.iter().position(|p| p.id == id) else { return };
        let plan: Plan = self.data.plans.remove(at);
        self.open_plan = None;
        self.save();
        let notice = ToastNotice::new(format!("Deleted “{}”", plan.title))
            .action("Undo", move |s: &mut State, _| {
                let at = at.min(s.data.plans.len());
                s.data.plans.insert(at, plan.clone());
                s.save();
            })
            .duration(Some(8.0));
        self.toasts.show("deleted", notice, tx);
    }

    pub fn set_appearance(&mut self, appearance: Appearance, tx: &mut Tx) {
        self.data.appearance = appearance;
        tx.set_color_scheme(self.color_scheme());
        self.save();
    }

    pub fn color_scheme(&self) -> ColorScheme {
        match self.data.appearance {
            Appearance::System => ColorScheme::System,
            Appearance::Light => ColorScheme::Light,
            Appearance::Dark => ColorScheme::Dark,
        }
    }

    pub fn reset(&mut self, tx: &mut Tx) {
        self.data = Data { appearance: self.data.appearance, ..Data::default() };
        self.open_plan = None;
        self.sheet = Sheet::None;
        self.save();
        self.toast("Everything deleted", NoticeIntent::Info, tx);
    }

    fn toast(&mut self, text: &str, intent: NoticeIntent, tx: &mut Tx) {
        self.toasts.show("status", ToastNotice::new(text).intent(intent).duration(Some(4.0)), tx);
    }

    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        self.toasts.poll(now, tx)
    }

    /// Shortcuts, and the system's back button or gesture (it arrives as Escape).
    pub fn on_key(&mut self, event: &KeyEvent, _: &mut Tx) -> bool {
        if event.key == Key::Escape && self.open_plan.is_some() {
            self.open_plan = None;
            return true;
        }
        if event.is_command('n') {
            self.start_plan();
            return true;
        }
        false
    }
}
