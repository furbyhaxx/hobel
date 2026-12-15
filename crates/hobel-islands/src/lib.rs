//! Islands design system and desktop/mobile workbench skins for Hobel.

#![forbid(unsafe_code)]

mod controls;
mod dock_card;
mod editor_tabs;
pub mod icons;
mod island;
pub mod mobile;
mod motion;
mod shell;
mod skin;
mod status_bar;
mod theme;
mod theme_scope;
mod tool_stripe;
mod toolbar;

pub use dock_card::PermissionDock;
pub use dock_card::QuestionnaireDock;
pub use editor_tabs::EditorTab;
pub use editor_tabs::EditorTabs;
pub use island::IslandHeader;
pub use motion::IslandsTransition;
pub use shell::IslandsShell;
pub use shell::IslandsWorkspace;
pub use status_bar::StatusBar;
pub use theme::IslandsDensity;
pub use theme::IslandsMetrics;
pub use theme::IslandsPalette;
pub use theme::IslandsTheme;
pub use theme::IslandsTokens;
pub use theme::SidebarSurface;
pub use theme_scope::IslandsScope;
pub use tool_stripe::ToolStripe;
pub use toolbar::MainToolbar;
