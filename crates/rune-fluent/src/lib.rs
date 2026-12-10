//! Components for Rune apps using the Fluent 2 design language.
#![forbid(unsafe_code)]

mod button;
mod navigation;
mod panel;
mod search_box;
mod settings_row;
mod shell;
mod switch;
mod theme;
mod title_bar;

pub use button::Button;
pub use button::ButtonAppearance;
pub use navigation::NavigationItem;
pub use panel::Panel;
pub use search_box::SearchBox;
pub use settings_row::SettingsRow;
pub use shell::PaneMode;
pub use switch::Switch;
pub use theme::FluentTheme;
pub use title_bar::TitleBar;
