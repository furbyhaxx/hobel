---
document:
  type: "backlog-item"
  id: "B-0034"
  title: "Support IME rich content insertion (commitContent) on Android"
  description: "Wire Android InputConnection.commitContent so keyboards can insert stickers, GIFs, and images into Hobel editors that opt in"
  status: "open"
  revision: 1
  created_at: "2026-12-13T17:54:34+01:00"
  updated_at: "2026-12-13T17:54:34+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Created from RES-hobel-vs-flutter-mobile-android gap analysis"
      changes: ["Created"]
  kind: "feature"
  priority: "P3"
  scope: ["crates/hobel/android/src/main/java/dev/hobel/HobelInputConnection.kt", "crates/hobel/src/platform/android/editor.rs", "crates/hobel/src/el/input.rs"]
---

## Current behavior

`HobelInputConnection.commitContent` (`crates/hobel/android/src/main/java/dev/hobel/HobelInputConnection.kt` lines 167–171) unconditionally returns `false`, and `EditorInfo.contentMimeTypes` is never populated. Tapping a GIF, sticker, or clipboard image suggestion in Gboard fails silently or displays "This app does not support image insertion".

## Target behavior

- Allow text inputs (`El::text_input`) to declare accepted MIME types (e.g. `image/png`, `image/gif`, `image/webp`) and a callback receiving a `FileHandle` / bytes + MIME type.
- Populate `EditorInfo.contentMimeTypes` from the focused input and handle `InputConnection.commitContent` by requesting temporary read permission (`requestPermission`), reading via `ContentResolver` off the UI thread, releasing the grant, and delivering the payload to the app handler.

## Why it matters

Chat, messaging, and note-taking apps on Android rely on keyboard image/GIF/sticker insertion as a standard mobile input path.
