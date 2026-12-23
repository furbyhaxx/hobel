//! What the app is about: plain data and the questions screens ask of it. No UI in here.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Area {
    #[default]
    Home,
    Work,
    Health,
    Fun,
}

impl Area {
    pub const ALL: [Area; 4] = [Area::Home, Area::Work, Area::Health, Area::Fun];

    pub fn label(self) -> &'static str {
        match self {
            Area::Home => "Home",
            Area::Work => "Work",
            Area::Health => "Health",
            Area::Fun => "Fun",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub id: u64,
    pub title: String,
    pub note: String,
    pub area: Area,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

/// Everything that is saved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub plans: Vec<Plan>,
    pub appearance: Appearance,
    /// Finished plans per day of this week, Monday first.
    pub week: [u32; 7],
}

impl Data {
    pub fn plan(&self, id: u64) -> Option<&Plan> {
        self.plans.iter().find(|p| p.id == id)
    }

    pub fn plan_mut(&mut self, id: u64) -> Option<&mut Plan> {
        self.plans.iter_mut().find(|p| p.id == id)
    }

    pub fn open(&self) -> impl Iterator<Item = &Plan> {
        self.plans.iter().filter(|p| !p.done)
    }

    pub fn done_count(&self) -> usize {
        self.plans.iter().filter(|p| p.done).count()
    }

    pub fn add(&mut self, title: String, note: String, area: Area) -> u64 {
        let id = self.plans.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        self.plans.insert(0, Plan { id, title, note, area, done: false });
        id
    }

    /// Plans matching a search and an area, in the order the list shows them.
    pub fn filtered(&self, query: &str, area: Option<Area>) -> Vec<&Plan> {
        let query = query.trim().to_lowercase();
        let hit = |p: &&Plan| {
            area.is_none_or(|a| a == p.area)
                && (query.is_empty()
                    || p.title.to_lowercase().contains(&query)
                    || p.note.to_lowercase().contains(&query))
        };
        let mut plans: Vec<&Plan> = self.plans.iter().filter(hit).collect();
        plans.sort_by_key(|p| p.done);
        plans
    }

    /// Realistic content for first launch, scenes and tests.
    pub fn sample() -> Self {
        let mut data = Data { week: [3, 5, 2, 6, 4, 1, 0], ..Data::default() };
        for (title, note, area, done) in [
            ("Book the dentist", "Ask for a morning slot in January.", Area::Health, false),
            ("Send Mara the offer", "She needs the final numbers before the call on Thursday.", Area::Work, false),
            ("Fix the dripping tap", "The seal is a 12 mm one. The shop closes at 18:30.", Area::Home, false),
            ("Pick a film for Friday", "Something short, everyone is tired.", Area::Fun, false),
            ("Run 5 km", "Along the river and back over the bridge.", Area::Health, true),
            ("Clean out the inbox", "", Area::Work, true),
        ]
        .into_iter()
        .rev()
        {
            let id = data.add(title.into(), note.into(), area);
            if let Some(plan) = data.plan_mut(id) {
                plan.done = done;
            }
        }
        data
    }
}
