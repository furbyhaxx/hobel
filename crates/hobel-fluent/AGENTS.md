# AGENTS.md — hobel-fluent

Fluent 2-inspired app components above `hobel` and `hobel-kit`. Depends on Hobel Kit's headless behavior with kit default features off.

- `src/theme.rs`: semantic light, dark, and system contrast colors and typography.
- `src/button.rs`: action appearance using the shared headless button.
- `src/title_bar.rs`: app title and slots using Hobel's titlebar geometry and input. Host caption controls and platform hit testing stay in `hobel`.
- `src/navigation.rs`, `src/panel.rs`, `src/search_box.rs`, `src/switch.rs`: reusable shell, input and settings pieces.
- `src/field.rs` composes labels and validation with Kit `FieldBinding`. `src/text_box.rs` supplies Fluent field chrome for Kit editors.
- `src/tooltip.rs` styles Hobel help tooltips configured by `FluentTheme::for_window`.
- `src/popover.rs` and `src/drawer.rs` supply Fluent overlay chrome above Kit placement and Hobel focus handling.
- `src/collections.rs` supplies Fluent row and file-drop surfaces. Sorting and tree interaction use Kit.
- `src/calendar_view.rs`, `src/time_picker.rs`, and `src/color_picker.rs` compose Kit calendars, time drafts and color editors.
- `src/menu_bar.rs`, `src/command_bar.rs`, and `src/ribbon.rs` present Kit commands with Fluent interaction states and overflow.
- `src/notice.rs`, `src/info_badge.rs`, and `src/toast.rs` style inline notifications and badges and render Kit's window notification queue.
- `src/accordion.rs` binds settings rows to Kit disclosure. `src/card.rs` and `src/divider.rs` compose cards and semantic or decorative rules.
- `src/avatar.rs`, `src/persona.rs`, and `src/avatar_group.rs` style Kit identity and provide named presence and contributor overflow.
- `src/media.rs` supplies media and typography treatments. `src/carousel.rs` binds Kit's slide selection and rotation to accessible controls.
- `src/loading.rs` styles Kit placeholder shapes and uses the shared progress ring for spinning activity.
- `src/rating.rs` supplies star paint and a visible score for Kit's headless rating.
- `examples/gallery/`: Field Notes showcase and named headless scenes. Check with `cargo check -p hobel-fluent --all-targets` and `cargo test -p hobel-fluent`.
- Change public Fluent components, theme, or scope APIs -> update `.agents/skills/hobel-fluent/` (and `tests/skill_snippets.rs` if the starter snippet changes) and run `python3 scripts/check_skills.py .`.
