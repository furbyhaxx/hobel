# ios-hello

Minimal iOS Hobel app demonstrating both standalone `hobel::run` launch and SwiftUI / UIKit embedding via `hobel::ios::view_app`.

## Desktop preview

```sh
cargo run -p ios-hello
```

## Bundling for iOS Simulator (`scripts/ios-app`)

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
scripts/ios-app examples/ios-hello --target sim --install
```

Pass `--ipa` to also package a `.ipa` archive, or `--target device --sign "<identity>"` for device signing.

## Packaging `HobelView.xcframework` (`scripts/ios-lib`)

```sh
scripts/ios-lib examples/ios-hello --target sim --debug --out ios/HobelView
```

Then add the local Swift package at `ios/HobelView/` to your Xcode project and embed with `HobelHostView` (SwiftUI) or `HobelViewController` (UIKit):

```swift
import HobelView
import SwiftUI

struct ContentView: View {
    var body: some View {
        HobelHostView(factory: { ios_hello_create_view() })
            .ignoresSafeArea()
    }
}
```

See `IOS.md` for full setup, device signing, and ownership notes.
