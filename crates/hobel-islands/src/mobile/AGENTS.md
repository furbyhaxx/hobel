# AGENTS.md — hobel-islands/mobile

One-thumb mobile workspace skins (`PhoneAppBar` `52 pt`, `IslandsDrawer` `100vw - 20 pt`, `IslandsToolDock` `56 pt` + safe area, `ComposerBox` `<= 96 pt` idle, `MobileQuestionnaireDock` `<= 70%` viewport, and `14 pt`-radius bottom sheets) composing `hobel_kit::NavigationDrawer`, `hobel_kit::ToolDock`, `hobel_kit::BottomSheet`, and `hobel_kit::headless::questionnaire`.

- Respect `Cx::safe_area()` and `Cx::keyboard_inset()` (`bottom = safe_area[2].max(cx.keyboard_inset())` without double-adding, and auto-hide `IslandsToolDock` when `cx.keyboard_inset() > 0.0`).
- Touch targets `>= 44 pt`; honor `SystemContrast` forced-colors and `IslandsTransition` reduced-motion collapsing.
