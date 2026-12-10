#if os(iOS) && canImport(SwiftUI)
import Foundation
import SwiftUI
import UIKit

/// SwiftUI view embedding a `CAMetalLayer`-backed `HobelView` created by an app-supplied Rust C
/// factory (such as `ios_hello_create_view`).
///
/// Automatically pauses rendering when `scenePhase` moves to `.background`, resumes on `.active`,
/// and forwards UIKit software-keyboard overlap into `Cx::keyboard_inset()`.
public struct HobelHostView: View {
    public typealias ViewFactory = () -> UnsafeMutableRawPointer?

    @Environment(\.scenePhase) private var scenePhase

    private let factory: ViewFactory
    private let handle: HobelViewHandle

    public init(factory: @escaping ViewFactory, handle: HobelViewHandle = HobelViewHandle()) {
        self.factory = factory
        self.handle = handle
    }

    public var body: some View {
        HobelViewRepresentable(
            factory: factory,
            handle: handle,
            isActive: scenePhase != .background
        )
    }
}

private struct HobelViewRepresentable: UIViewRepresentable {
    let factory: HobelHostView.ViewFactory
    let handle: HobelViewHandle
    let isActive: Bool

    final class Coordinator {
        let handle: HobelViewHandle
        weak var view: UIView?
        private var observers: [NSObjectProtocol] = []

        init(handle: HobelViewHandle) {
            self.handle = handle
        }

        deinit {
            removeObservers()
        }

        @MainActor
        func startObserving(view: UIView) {
            self.view = view
            removeObservers()
            let center = NotificationCenter.default
            let change = center.addObserver(
                forName: UIResponder.keyboardWillChangeFrameNotification,
                object: nil,
                queue: .main
            ) { [weak self] notification in
                Task { @MainActor [weak self] in
                    self?.handleKeyboardChange(notification)
                }
            }
            let hide = center.addObserver(
                forName: UIResponder.keyboardWillHideNotification,
                object: nil,
                queue: .main
            ) { [weak self] _ in
                Task { @MainActor [weak self] in
                    self?.handle.setKeyboardInset(0)
                }
            }
            observers = [change, hide]
        }

        func removeObservers() {
            for observer in observers {
                NotificationCenter.default.removeObserver(observer)
            }
            observers.removeAll()
        }

        @MainActor
        private func handleKeyboardChange(_ notification: Notification) {
            guard
                let view,
                let window = view.window,
                let endFrame = notification.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect
            else {
                handle.setKeyboardInset(0)
                return
            }
            let frameInWindow = view.convert(view.bounds, to: window)
            let frameInScreen = window.convert(frameInWindow, to: nil)
            let overlap = HobelKeyboardInset.overlapPoints(
                viewFrameInScreen: frameInScreen,
                keyboardEndFrame: endFrame
            )
            handle.setKeyboardInset(overlap)
        }
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(handle: handle)
    }

    func makeUIView(context: Context) -> UIView {
        guard let raw = factory() else {
            assertionFailure("HobelHostView factory returned nil")
            return UIView()
        }
        let hobelView = Unmanaged<UIView>.fromOpaque(raw).takeRetainedValue()
        handle.attach(hobelView)
        context.coordinator.startObserving(view: hobelView)
        if !isActive {
            handle.pause()
        }
        return hobelView
    }

    func updateUIView(_ uiView: UIView, context: Context) {
        if isActive {
            handle.resume()
        } else {
            handle.pause()
        }
    }

    static func dismantleUIView(_ uiView: UIView, coordinator: Coordinator) {
        coordinator.removeObservers()
        coordinator.handle.pause()
        coordinator.handle.detach()
    }
}
#endif
