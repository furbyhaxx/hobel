# Hobel Desktop Patterns (macOS, Windows, Linux)

Read this reference when building desktop shells, multi-window apps, title bars, native menus, system trays, global shortcuts, native glass/Mica/Wayland blur, drag-and-drop, or floating overlays.

## Desktop app shells (`hobel-kit::shell`)

- **`Page` + `WindowTitlebar`:** full-window layout that reserves OS window controls (macOS traffic lights, Windows caption buttons, Linux CSD corners) and defines draggable title-bar regions (`El::window_drag`).
- **`SplitView` / `SplitPane`:** `SplitView` pairs a collapsible/peekable `Sidebar` (`SidebarSection`, `SidebarHeader`, `SidebarRow` with inline rename, spring `Reorder`, `Sidebar::virtual_rows`) with main content; `SplitPane` supports arbitrary nested horizontal/vertical splits.
- **`TabStrip`:** shrinking/scrollable tabs, `TabGroup` collapse, drag reorder, and tear-out into new windows (`TearOutSpec`).
- **`Toolbar` + `CommandSet` + `OverflowGroup`:** register commands and keyboard shortcuts once in `CommandSet`, call `CommandSet::handle_shortcut` in the window key handler, and let narrow toolbars spill gracefully into an overflow menu.
- **Fluent 2 desktop workspaces:** load the `hobel-fluent` skill for `TitleBar`, `NavigationView`, `MenuBar`, `CommandBar`, `Ribbon`, `DataGrid`, and `FluentScope`.

## Multi-window & app lifetime

- **Independent windows:** `hobel::run_windows` and `hobel::open_window(WindowSpec::new(..))` run multiple typed windows in one process.
- **Shared-state secondary windows:** `App::shared_window`, `Tx::open_shared_window`, and `AppHandle::open_shared_window` (`SharedWindowSpec<S>`) share the primary app's state `S` with automatic cross-window dirty/wake sync.
- **Close & quit confirmation:** handle unsaved drafts cleanly with `App::on_close_request` (`CloseResponse`) and `App::on_quit_request` (`QuitResponse`).
- **Background & single-instance apps:** use `App::windowless` / `App::keep_running` for tray/launcher apps, `App::single_instance` to focus an existing process, and `App::on_open_url` / `App::on_open_files` for deep links and OS document opens.
- **macOS document ergonomics:** `MacWindowOptions` supports represented file proxy icons (`Tx::set_represented_file`), dirty dot (`Tx::set_document_edited`), `color_space`, and `App::color_scheme(ColorScheme::System | Light | Dark)`.

## Native OS chrome and backdrops

- **`El::system_material(SystemMaterial::Glass | Popover | Sidebar)`:**
  - macOS: `NSGlassEffectView` (macOS 26+) / `NSVisualEffectView` synchronized in the drawable's `CATransaction`.
  - Windows 11: Mica/Acrylic (enable Hobel feature `windows-system-material`).
  - Linux Wayland: compositor blur region.
  - Drop opaque background fills on the window/container (or use translucent alpha) so the native backdrop shows through, and always respect `cx.system_reduced_transparency()` by falling back to a solid surface.
- **`El::backdrop_blur(sigma)`:** in-window dual-filter pyramid blur behind floating bars, sheets, or popovers (capped at `MAX_BACKDROP_BLURS`).
- **Overlays & panels (`App::overlay`, `OverlaySpec`):** non-activating always-on-top HUDs and launchers backed by macOS `NSPanel`, Wayland `wlr-layer-shell`, X11 override-redirect, and Windows `WS_EX_NOACTIVATE` tool windows.

## Desktop OS integrations

- **Native menus & popups:** `App::menu` (macOS/desktop menu bar with `MenuItem::about`, `submenu`, `with_action`) and `Tx::popup_menu` for native OS context menus (or `hobel-kit::Menu` / `context_menu` for themed menus).
- **System tray & global shortcuts:** `App::tray` (`Tray`, `TrayIcon::template`, `TrayItem::check`) and `App::global_shortcut`.
- **Drag & drop:** outbound drags via `El::drag_out` (`DragItem::data`, custom MIME, `DragImage::hotspot`); inbound file drops via `El::on_drop_files`, `El::accepts_drag`, `El::on_drop_hover`, `Tx::drag_paths`.
- **Native dialogs & files:** `Tx::open_file` / `open_files` / `open_folder` / `save_file` (feature `native-file-dialog`), `MessageDialog::warning(..).ok_cancel(..).show_then(..)`, `Tx::open_path`, `Tx::reveal_path`.
- **Notifications & startup:** `hobel-notify` (macOS `UNUserNotificationCenter`, Windows toasts, Linux freedesktop notifications) and `hobel::login_item`.

## Desktop startup & packaging notes

- Call `hobel::prewarm_gpu()` first in `main` on macOS.
- On Windows and Linux, `CpuFirst::Auto` paints frame 1 immediately on CPU and swaps in the GPU asynchronously.
- When launching a Windows app from an installer, strip `__COMPAT_LAYER` so `apphelp.dll` shims do not slow startup.
- Use `hobel build macos --release` (or `scripts/mac-app` + `hobel-mac`) for macOS `.app` bundles.

## Windows pen contacts

`WM_POINTER` pen contacts report `TouchTool::Stylus` and normalized pressure when supplied by winit. The host uses a 4-point movement threshold. The winit contact carries no eraser flag, tilt or orientation. Ordinary mouse messages and unidentified contacts keep the existing paths.
