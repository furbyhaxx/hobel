# AGENTS.md — ios

Swift package (`ios/HobelView/`) wrapping Hobel's C FFI (`CHobelView`) and `HobelHostView` SwiftUI bridge for iOS 15+.

## Layout
- `HobelView/Package.swift`: SwiftPM manifest; auto-attaches `HobelView.xcframework` when built by `scripts/ios-lib --out ios/HobelView`.
- `HobelView/Sources/CHobelView/include/HobelView.h`: C header matching `crates/hobel/src/platform/ios/ffi.rs`.
- `HobelView/Sources/HobelView/`: `HobelHostView` (`scenePhase`, keyboard inset, `HobelViewHandle.openURL`).
- `HobelView/Tests/`: Swift package tests.

## Cross-updates
- Change any C FFI symbol in `crates/hobel/src/platform/ios/ffi.rs` -> update `HobelView.h`, `HobelView/Sources/HobelView/`, `scripts/ios-lib`, and `IOS.md`.
- Don't commit generated `HobelView.xcframework` binaries.
