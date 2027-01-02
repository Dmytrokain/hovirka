// The system ends the app, as for a shutdown or an update: a conversation is finished first. The app's own "Quit"
// doesn't come through here: see `tad_quit`.

import AppKit
import TADCore

final class Quitting: NSObject, NSApplicationDelegate {
    @MainActor static let shared = Quitting()

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        Talks.shared.commit()
        DispatchQueue.global(qos: .userInitiated).async {
            tad_quit_talk()
            DispatchQueue.main.async {
                MainActor.assumeIsolated { NSApp.reply(toApplicationShouldTerminate: true) }
            }
        }
        return .terminateLater
    }
}
