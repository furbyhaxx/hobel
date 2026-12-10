#if os(iOS)
import Foundation
import UIKit

/// UIKit view controller hosting a `CAMetalLayer`-backed `HobelView` created by an app-supplied
/// Rust C factory (such as `ios_hello_create_view`).
@MainActor
public final class HobelViewController: UIViewController {
    /// Closure returning a +1 retained `HobelView *` (`UIView *`) created via `hobel::ios::view` or
    /// `hobel::ios::view_app`.
    public typealias ViewFactory = () -> UnsafeMutableRawPointer?

    /// Handle for waking, pausing, resuming, or updating keyboard insets from Swift.
    public let handle: HobelViewHandle

    private let factory: ViewFactory
    private var keyboardObservers: [NSObjectProtocol] = []

    public init(factory: @escaping ViewFactory, handle: HobelViewHandle = HobelViewHandle()) {
        self.factory = factory
        self.handle = handle
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    public required init?(coder: NSCoder) {
        fatalError("HobelViewController must be initialized in code with a Hobel view factory")
    }

    deinit {
        for observer in keyboardObservers {
            NotificationCenter.default.removeObserver(observer)
        }
    }

    public override func loadView() {
        guard let raw = factory() else {
            assertionFailure("HobelViewController factory returned nil")
            self.view = UIView()
            return
        }
        let hobelView = Unmanaged<UIView>.fromOpaque(raw).takeRetainedValue()
        handle.attach(hobelView)
        self.view = hobelView
    }

    public override func viewDidLoad() {
        super.viewDidLoad()
        installKeyboardObservers()
    }

    public override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        handle.resume()
    }

    public override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        handle.pause()
    }

    public override func didReceiveMemoryWarning() {
        super.didReceiveMemoryWarning()
        handle.memoryWarning()
    }

    private func installKeyboardObservers() {
        let center = NotificationCenter.default
        let changeObserver = center.addObserver(
            forName: UIResponder.keyboardWillChangeFrameNotification,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            Task { @MainActor [weak self] in
                self?.updateKeyboardOverlap(from: notification)
            }
        }
        let hideObserver = center.addObserver(
            forName: UIResponder.keyboardWillHideNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.handle.setKeyboardInset(0)
            }
        }
        keyboardObservers = [changeObserver, hideObserver]
    }

    private func updateKeyboardOverlap(from notification: Notification) {
        guard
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
#endif
