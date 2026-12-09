---
document:
  type: "plan"
  id: "PLAN-0004"
  title: "Fluent components and window integration"
  description: "Microsoft Fluent 2 research, Rune capability audit, and delivery plan."
  status: "published"
  revision: 2
  created_at: "2026-12-09T13:33:50+01:00"
  updated_at: "2026-12-09T14:01:00+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 2
      reason: "Build a full showcase around desktop Fluent patterns"
      changes: ["Adaptive Field Notes workspace", "Centered title-bar content, navigation items, panels, search and switches", "Flutter community reference"]
---

# Fluent components and window integration

## Microsoft guidance checked December 9, 2026

Microsoft publishes **Fluent 2** as its current cross-platform design system. Its libraries implement the design for different hosts. Microsoft lists React v9 and Web Components v3 for web, Fluent UI libraries for Android and Apple platforms, and WinUI for Windows. Microsoft Learn lists Windows App SDK **2.7.0** as the current stable release, shipped November 17, with **2.7.1-experimental** listed separately. Use Fluent 2 for shared design decisions and Windows title-bar guidance for native desktop behavior. [Fluent 2 changes](https://fluent2.microsoft.design/get-started/whatisnew/) · [Fluent platforms](https://fluent2.microsoft.design/get-started/develop) · [Web library versions](https://fluent2.microsoft.design/components/web/react) · [Windows developer release notes](https://learn.microsoft.com/en-us/windows/apps/whats-new/whats-new-for-developers)

| Area | Microsoft guidance | Rune direction |
| --- | --- | --- |
| Tokens and typography | Global values feed semantic aliases for color, spacing, shape, type and elevation. Fluent provides platform-specific type ramps and allows native fonts. Windows uses Segoe UI Variable. | Keep component semantics in `rune-fluent`. Start with Fluent sizing, Rune's app sans slot, and an explicit palette. Add brand ramps, platform font selection and a larger type ramp when controls need them. [Design tokens](https://fluent2.microsoft.design/design-tokens/) · [Typography](https://fluent2.microsoft.design/typography/) |
| Components | The Fluent catalog includes actions, form controls, navigation, overlays, feedback, and data display. Button emphasis communicates hierarchy. Microsoft specifies 4.5:1 button text and 3:1 button icons in interactive states. | Start with a labelled action, stable key and shared keyboard semantics. Grow through forms and navigation before data-heavy controls. [Component catalog](https://fluent2.microsoft.design/components/web/react) · [Button guidance](https://fluent2.microsoft.design/components/web/react/core/button/usage/) |
| Accessibility and motion | Predictable focus, keyboard navigation, assistive names, contrast, and motion that conveys changes are foundational. | Use Rune's focus, AccessKit and web semantics. Read host appearance preferences and add motion with the framework's reduced-motion path. [Accessibility](https://fluent2.microsoft.design/accessibility/) · [Motion](https://fluent2.microsoft.design/motion/) |
| Window chrome | A title bar can contain app identity, navigation, search, commands, and custom content. Leave room for caption buttons, separate drag from interactive regions, preserve activation and RTL behavior, and offer a usable narrow layout. Win32 custom maximize/restore needs `HTMAXBUTTON` for the Windows Snap Layouts flyout. Microsoft recommends a minimum supported width of 330 effective pixels where practical. | Extend `App::titlebar` and `WindowSpec::titlebar`. Reuse Rune's non-client behavior, caption reservations and window actions for every window. [Windows title-bar control](https://learn.microsoft.com/en-us/windows/apps/design/controls/title-bar) · [Title-bar customization](https://learn.microsoft.com/en-us/windows/apps/develop/title-bar) · [Snap Layouts](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu) |
| Material | Mica is a window-level base, Mica Alt is suited to more layered chrome, and Acrylic gives transient surfaces separation. Material availability depends on compositor, contrast, transparency preferences and other system policy. | Default to solid semantic colors. Use the confirmed Rune backdrop and choose fallback surfaces based on current preferences and host capability. [Windows materials](https://learn.microsoft.com/en-us/windows/apps/develop/ui/materials) |

Windows 11 Settings illustrates how the pieces work together. Its title-bar search sits between the app identity and caption controls. Selection indicators anchor the navigation pane, while a separate page hierarchy groups commands, settings rows, and supporting text. Use this as a composition reference for a distinct Field Notes workspace with its own content, icons, layout, and navigation destinations.

The independent Flutter package `fluent_ui` (pub.dev listed 4.18.1 on December 9) is a useful integration reference. Its `NavigationView` adapts the pane while allowing the application to own routing and selected-page state. Its `ScaffoldPage` defines page geometry and leaves scrolling to the content. Its `AutoSuggestBox` pairs editable text with a keyboard-driven results overlay. Rune's showcase uses app-owned navigation state, compact top navigation at narrow widths, a scrollable content region, and a searchable workspace. A reusable suggestion overlay is a later slice. [Flutter package](https://pub.dev/packages/fluent_ui) · [Source](https://github.com/bdlukaa/fluent_ui) · [Interactive gallery](https://bdlukaa.github.io/fluent_ui/) · [NavigationView](https://pub.dev/documentation/fluent_ui/latest/fluent_ui/NavigationView-class.html) · [ScaffoldPage](https://pub.dev/documentation/fluent_ui/latest/fluent_ui/ScaffoldPage-class.html) · [AutoSuggestBox](https://pub.dev/documentation/fluent_ui/latest/fluent_ui/AutoSuggestBox-class.html)

## What Rune already provides

- Window integration lives in `crates/rune/src/window/titlebar.rs`, `platform/win32/frame.rs` and `runtime/input/titlebar.rs`. Rune already keeps the Windows non-client resize frame, maximize/restore hit testing, Alt+Space system menu, and drag/double-click behavior. Custom chrome uses AppKit controls on macOS and Rune controls on eligible Wayland client frames. X11 and server-decorated Wayland keep their frame.
- `Cx::chrome_insets` provides physical left and right reservations, current band height, and macOS full-screen reveal inset, in view points. `El::window_drag` and `El::no_window_drag` distinguish the free band from controls and gaps in their groups. The Windows frame already synchronizes these regions from layout.
- Runtime appearance includes `Cx::system_dark`, `system_contrast`, `system_increased_contrast`, `system_text_scale`, reduced motion and transparency, and accent. The backdrop APIs expose eligibility and native acceptance. Windows DWM can still render an inactive solid fallback after accepting a material request.
- `rune-kit::headless` supplies button, toggle, checkbox and switch behavior, along with shared overlay and selection patterns. Rune owns text editing, IME, focus, hit testing, and semantic trees. Retain one behavior owner as the Fluent catalog grows.

## Current implementation

- `rune-fluent` is an opt-in dependency for apps and a workspace default check target. It uses Rune Kit's headless behavior with default kit features off.
- `FluentTheme` resolves light, dark, increased contrast, and forced palette colors and uses Rune's app sans slot for its type ramp. The crate provides `Button`, `Switch`, `NavigationItem`, `Panel`, and `SearchBox` for application shells and pages.
- `TitleBar` accepts leading, center, and trailing content, truncates the title ahead of host controls, and accounts for the macOS reveal area. Windows caption commands, resize, Snap Layouts, and the system menu continue through Rune's existing host integration.
- Rune provides `ChromeInsets::inline_padding` for direction-aware reservations, shared with Rune Kit. Rune-drawn Windows caption controls use system contrast colors in rest, hover, press and disabled states.
- The gallery demonstrates a working note editor, virtualized notebook and archive, live search, preferences, and interactive button appearances. It keeps demo data in memory for the session. The optional `--mica` launch flag asks Rune for the Windows backdrop. The gallery uses its solid canvas during inactive, unsupported, or accessibility fallback states.

## Next slices

1. **Complete window activation and adaptive chrome.** Add a tracked `Cx` window activation read sourced from the existing host focus event in `runtime/frame/wakes.rs`. Carry the read through retyped contexts and memo scopes. Verify that unrelated views continue idle when focus changes. Add inactive header and caption styling and make the gallery's responsive behavior reusable for other apps. Keep captions, active content, non-client hit testing and DPI geometry in sync through maximize, full screen, monitor changes, and RTL. Verify compact layouts with long translations and large text.
2. **Integrate native material and appearance.** Build on existing `window_backdrop`, `window_backdrop_supported`, and system preference reads. Expose material configuration when the compositor and user preferences permit it, with an opaque fallback on unsupported, software, or contrast paths. Use the activation read to handle inactive Windows materials. If a host cannot report effective material state, expose only the verified capability and retain conservative fallback behavior. Add accent ramps with foreground contrast tested for every interactive state.
3. **Grow the component catalog as vertical slices.** Start with Field, TextInput, Checkbox, Switch, and RadioGroup, including visible errors and native IME. Add NavigationView, tabs and toolbars with shared selection, keyboard navigation and overflow rules. Add Menu, Dialog, Flyout, InfoBar and progress feedback with focus return, live announcements, placement and safe-area rules. Then add virtualized tables and trees through Rune's existing virtualization and accessibility APIs. Extend shared primitives when a second style needs the same behavior.

## Acceptance and evidence

| Surface | Check |
| --- | --- |
| Headless | Five component tests passed for keyboard activation, disabled actions, drag exclusions, centered search and Escape, LTR and RTL caption clearance, reveal insets, and button contrast. Inspected desktop dark, compact light, search results, the component gallery, and Desert contrast with the Mica request falling back to solid colors. Scripts verified note creation and editing, archive and restore, search and clear, the compact list, and the editor word-count setting. |
| Windows desktop | Pending live OS checks. Run the gallery at 100%, 150%, and mixed-monitor DPI. Check narrow sizes, maximize/restore, Snap Layouts from hover and Win+Z, resize borders, Alt+Space, title and slot gaps, high contrast, inactive window treatment, native Mica, and Narrator. |
| macOS and Linux desktop | Check traffic-light and full-screen reveal reservations on macOS. Check client-side Wayland, server-side Wayland and X11 for drag, resize, and retained native decoration. Use platform screen readers and keyboard focus. |
| Web and mobile | Check theme and controls on web and mobile as coverage expands, using header layout without native desktop chrome. Check system color changes, RTL, larger text and touch input. |
| Performance | The gallery uses Rune's existing app sans slot to avoid the synchronous installed-font lookup seen in a local headless diagnostic. An initial scripted transition still produced an outlier, so native input latency remains open. Check with `--profile perf` while resizing and while optional material and interaction motion run. Run `scripts/motion-audit` with a new scenario when a slice changes motion. |
