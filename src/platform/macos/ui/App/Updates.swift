// Updates of the app itself.

import AppKit
import SwiftUI

/// Updates of the app itself, with Sparkle from the app's Frameworks folder. It's loaded while the app runs,
/// so a build without it (`cargo run`) simply has no updates. What to check and how is in Info.plist.
@MainActor
enum Updates {
    private static var controller: NSObject?
    private static let driver = Driver()
    static var available: Bool { controller != nil }

    /// Lets Sparkle ask about an update without pushing in front of what the user is doing.
    final class Driver: NSObject {
        @objc var supportsGentleScheduledUpdateReminders: Bool { true }
    }

    static func start() {
        guard let url = Bundle.main.privateFrameworksURL?.appendingPathComponent("Sparkle.framework"), // not translated
              let bundle = Bundle(url: url), bundle.load(),
              let cls = NSClassFromString("SPUStandardUpdaterController") else { return } // not translated
        // [[SPUStandardUpdaterController alloc] initWithUpdaterDelegate:nil userDriverDelegate:driver], which also starts it.
        typealias Init = @convention(c) (AnyObject, Selector, AnyObject?, AnyObject?) -> Unmanaged<NSObject>?
        let sel = NSSelectorFromString("initWithUpdaterDelegate:userDriverDelegate:")
        guard let imp = class_getMethodImplementation(cls, sel),
              let blank = (cls as AnyObject).perform(NSSelectorFromString("alloc")) else { return }
        controller = unsafeBitCast(imp, to: Init.self)(blank.takeUnretainedValue(), sel, nil, driver)?.takeRetainedValue()
    }

    static func check() {
        NSApp.activate(ignoringOtherApps: true)
        _ = controller?.perform(NSSelectorFromString("checkForUpdates:"), with: nil)
    }
}
