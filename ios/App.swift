import UIKit
import os

private let startupLogger = Logger(subsystem: "com.nicomua.guessgame", category: "startup")

/// Launch failure whose message is shown on the error screen.
private struct StartupFailure: Error {
    let message: String
}

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?
    ) -> Bool {
        return true
    }

    func application(
        _ application: UIApplication,
        configurationForConnecting connectingSceneSession: UISceneSession,
        options: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        let config = UISceneConfiguration(
            name: "Default Configuration",
            sessionRole: connectingSceneSession.role
        )
        config.delegateClass = SceneDelegate.self
        return config
    }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(
        _ scene: UIScene,
        willConnectTo session: UISceneSession,
        options connectionOptions: UIScene.ConnectionOptions
    ) {
        guard let windowScene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: windowScene)
        window.rootViewController = GameViewController()
        window.makeKeyAndVisible()
        self.window = window
    }

    func sceneDidBecomeActive(_ scene: UIScene) {
        gpui_ios_did_become_active(nil)
    }

    func sceneWillResignActive(_ scene: UIScene) {
        gpui_ios_will_resign_active(nil)
    }
}

private final class GPUIEmbeddedView: UIView {
    private let gpuiWindow: UnsafeMutableRawPointer
    private let contentController: UIViewController
    private var lastPublishedSize: CGSize = .zero

    /// Starts GPUI and builds the embedded view.
    ///
    /// The Rust side catches launch failures and exposes them via
    /// `guess_game_ios_startup_error` instead of aborting, so we can log the
    /// message and show an error screen instead of crashing.
    static func start(frame: CGRect) -> Result<GPUIEmbeddedView, StartupFailure> {
        gpui_ios_set_embedded()
        guess_game_ios_register_app()
        gpui_ios_run_demo()

        if let ptr = guess_game_ios_startup_error() {
            let message = String(cString: ptr)
            guess_game_ios_free_string(ptr)
            startupLogger.error("\(message, privacy: .public)")
            return .failure(StartupFailure(message: message))
        }

        guard let window = gpui_ios_get_window(),
              let controllerPointer = gpui_ios_view_controller(window) else {
            let message = "Could not create the GPUI game view"
            startupLogger.error("\(message, privacy: .public)")
            return .failure(StartupFailure(message: message))
        }

        return .success(GPUIEmbeddedView(
            frame: frame,
            window: window,
            controllerPointer: controllerPointer
        ))
    }

    private init(
        frame: CGRect,
        window: UnsafeMutableRawPointer,
        controllerPointer: UnsafeMutableRawPointer
    ) {
        gpuiWindow = window
        contentController = Unmanaged<UIViewController>
            .fromOpaque(controllerPointer)
            .takeUnretainedValue()
        super.init(frame: frame)
        clipsToBounds = true
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) is unsupported")
    }

    func attach(to parent: UIViewController) {
        parent.addChild(contentController)
        // The host owns the GPUI view's frame (see layoutSubviews). Clearing the
        // autoresizing mask keeps UIKit from resizing the view before it can
        // publish the new geometry to GPUI.
        contentController.view.autoresizingMask = []
        addSubview(contentController.view)
        contentController.view.frame = bounds
        contentController.didMove(toParent: parent)
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        setNeedsLayout()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard bounds.width > 0, bounds.height > 0 else {
            return
        }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        contentController.view.frame = bounds
        // Always publish the host's geometry. UIKit may have resized the child
        // view through its autoresizing mask before this runs, so comparing the
        // frames here used to hide the change from GPUI. GPUI starts with
        // `UIScreen.main.bounds`; when the app is shown in a smaller window
        // (iPad windowing, Stage Manager, Split View) or is letterboxed, the
        // content would otherwise be laid out for the full screen and end up
        // outside the visible view. `gpui_ios_layout_view` is a no-op when the
        // size already matches.
        gpui_ios_layout_view(gpuiWindow)
        drawFrame()
        CATransaction.commit()

        if lastPublishedSize != bounds.size {
            lastPublishedSize = bounds.size
            startupLogger.info(
                "GPUI host=\(self.bounds.width, privacy: .public)x\(self.bounds.height, privacy: .public) screen=\(UIScreen.main.bounds.width, privacy: .public)x\(UIScreen.main.bounds.height, privacy: .public)"
            )
        }
    }

    @discardableResult
    func drawFrame() -> Bool {
        gpui_ios_request_frame(gpuiWindow)
    }

    func setFrameWaker(
        _ waker: (@convention(c) (UnsafeMutableRawPointer?) -> Void)?,
        context: UnsafeMutableRawPointer?
    ) {
        gpui_ios_set_frame_waker(gpuiWindow, waker, context)
    }
}

/// C callback GPUI invokes on the main thread when it wants frames again.
private func gpuiFrameWaker(_ context: UnsafeMutableRawPointer?) {
    guard let context else { return }
    let controller = Unmanaged<GameViewController>.fromOpaque(context).takeUnretainedValue()
    controller.resumeRendering()
}

private final class GameViewController: UIViewController {
    private var gameView: GPUIEmbeddedView?
    private var displayLink: CADisplayLink?
    private var errorLabel: UILabel?
    private var retryButton: UIButton?
    private var hasRetried = false
    private var hasAppeared = false

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        NotificationCenter.default.addObserver(
            self, selector: #selector(queuePreferencesSync),
            name: UIAccessibility.reduceMotionStatusDidChangeNotification, object: nil
        )
        NotificationCenter.default.addObserver(
            self, selector: #selector(queuePreferencesSync),
            name: UIApplication.didBecomeActiveNotification, object: nil
        )
        startGame()
    }

    private func syncSystemPreferences() {
        guess_game_ios_set_preferences(
            traitCollection.userInterfaceStyle == .dark,
            UIAccessibility.isReduceMotionEnabled
        )
    }

    @objc private func queuePreferencesSync() {
        // Avoid re-entering GPUI if UIKit changes traits during a GPUI update.
        DispatchQueue.main.async { [weak self] in
            self?.syncSystemPreferences()
        }
    }

    override func traitCollectionDidChange(_ previousTraitCollection: UITraitCollection?) {
        super.traitCollectionDidChange(previousTraitCollection)
        if traitCollection.hasDifferentColorAppearance(comparedTo: previousTraitCollection) {
            queuePreferencesSync()
        }
    }

    private func startGame() {
        syncSystemPreferences()
        switch GPUIEmbeddedView.start(frame: .zero) {
        case .success(let gameView):
            self.gameView = gameView
            gameView.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(gameView)
            gameView.attach(to: self)
            NSLayoutConstraint.activate([
                gameView.topAnchor.constraint(equalTo: view.topAnchor),
                gameView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
                gameView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
                gameView.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            ])
            if hasAppeared {
                startRendering()
            }
        case .failure(let failure):
            showError(message: failure.message)
        }
    }

    private func showError(message: String) {
        gameView?.removeFromSuperview()
        gameView = nil

        let label = UILabel()
        label.numberOfLines = 0
        label.textAlignment = .center
        label.textColor = .label
        label.font = .systemFont(ofSize: 15)
        label.text = "Failed to start the game\n\n\(message)"
        label.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(label)
        errorLabel = label

        let button = UIButton(type: .system)
        button.setTitle("Retry", for: .normal)
        button.addTarget(self, action: #selector(retryStartup), for: .touchUpInside)
        button.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(button)
        retryButton = button

        NSLayoutConstraint.activate([
            label.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            label.centerYAnchor.constraint(equalTo: view.centerYAnchor, constant: -20),
            label.leadingAnchor.constraint(greaterThanOrEqualTo: view.leadingAnchor, constant: 24),
            label.trailingAnchor.constraint(lessThanOrEqualTo: view.trailingAnchor, constant: -24),
            button.topAnchor.constraint(equalTo: label.bottomAnchor, constant: 16),
            button.centerXAnchor.constraint(equalTo: view.centerXAnchor),
        ])
    }

    @objc private func retryStartup() {
        // GPUI's platform state is single-shot, so we only retry once.
        guard !hasRetried else {
            retryButton?.isEnabled = false
            return
        }
        hasRetried = true
        errorLabel?.removeFromSuperview()
        errorLabel = nil
        retryButton?.removeFromSuperview()
        retryButton = nil
        startGame()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        hasAppeared = true
        syncSystemPreferences()
        startRendering()
    }

    private func startRendering() {
        guard let gameView else { return }
        // Publish the final geometry before the first display-link tick in case
        // no layout pass ran after the view was attached.
        gameView.setNeedsLayout()
        gameView.layoutIfNeeded()
        if displayLink == nil {
            let link = CADisplayLink(target: self, selector: #selector(renderFrame))
            link.add(to: .main, forMode: .common)
            displayLink = link
        }
        displayLink?.isPaused = false
        gameView.setFrameWaker(gpuiFrameWaker, context: Unmanaged.passUnretained(self).toOpaque())
    }

    fileprivate func resumeRendering() {
        guard hasAppeared, gameView != nil else { return }
        if displayLink == nil {
            startRendering()
        } else {
            displayLink?.isPaused = false
        }
    }

    override func viewWillDisappear(_ animated: Bool) {
        hasAppeared = false
        gameView?.setFrameWaker(nil, context: nil)
        displayLink?.invalidate()
        displayLink = nil
        super.viewWillDisappear(animated)
    }

    @objc private func renderFrame() {
        guard let gameView else { return }
        if !gameView.drawFrame() {
            displayLink?.isPaused = true
        }
    }
}
