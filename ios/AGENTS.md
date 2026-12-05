# AGENTS.md — ios

Swift package (`ios/RuneView/`) wrapping Rune's C FFI (`CRuneView`) and `RuneHostView` SwiftUI bridge for iOS 15+.

## Layout
- `RuneView/Package.swift`: SwiftPM manifest; auto-attaches `RuneView.xcframework` when built by `scripts/ios-lib --out ios/RuneView`.
- `RuneView/Sources/CRuneView/include/RuneView.h`: C header matching `crates/rune/src/platform/ios/ffi.rs`.
- `RuneView/Sources/RuneView/`: `RuneHostView` (`scenePhase`, keyboard inset, `RuneViewHandle.openURL`).
- `RuneView/Tests/`: Swift package tests.

## Cross-updates
- Change any C FFI symbol in `crates/rune/src/platform/ios/ffi.rs` -> update `RuneView.h`, `RuneView/Sources/RuneView/`, `scripts/ios-lib`, and `IOS.md`.
- Don't commit generated `RuneView.xcframework` binaries.
