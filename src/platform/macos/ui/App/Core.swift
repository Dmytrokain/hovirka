// What every window watches, and changes the app through.

import AppKit
import SwiftUI
import TADCore

@MainActor
final class Core: ObservableObject {
    static let shared = Core()
    @Published private(set) var state: AppState?
    @Published private(set) var microphones: [Microphone] = []
    lazy var languages: [Language] = take(tad_languages()) ?? []
    lazy var looks: Looks? = take(tad_looks())
    // The tip the panel was opened with, so that the next one waits until it's opened again.
    @Published var tip: String?
    // Counts the openings of the panel: what was done with the texts is forgotten with each.
    @Published var opening = 0
    private var timer: Timer?

    func start() {
        refresh()
        // The keys go back as soon as the window is left or closed.
        for name in [NSWindow.didResignKeyNotification, NSWindow.willCloseNotification] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { _ in
                MainActor.assumeIsolated { Core.shared.stopRecording() }
            }
        }
        // The permissions are given in System Settings, and downloads run: look again twice a second.
        let t = Timer(timeInterval: 0.5, repeats: true) { _ in
            MainActor.assumeIsolated { Core.shared.refresh() }
        }
        RunLoop.main.add(t, forMode: .common)
        timer = t
    }

    func refresh() {
        let new: AppState? = take(tad_state())
        if new != state {
            let language = new?.ui != state?.ui
            // Before the windows draw again.
            if language { translations = [:] }
            state = new
            StatusBar.shared.update()
            appearance()
            if language {
                Windows.retitle()
                // A stage that stands still would keep its old words.
                if StagePlayer.tour.picture != nil { StagePlayer.tour.look() }
                if NewsPlayer.shared.picture != nil { NewsPlayer.shared.look() }
            }
        }
    }

    /// "Light or dark" is for all the windows.
    private func appearance() {
        let windows = state?.look.windows ?? 0
        let want: NSAppearance.Name? = windows == 1 ? .aqua : windows == 2 ? .darkAqua : nil
        if NSApp.appearance?.name != want {
            NSApp.appearance = want.flatMap { NSAppearance(named: $0) }
        }
    }

    func stopRecording() {
        if state?.recording != nil { then { tad_record_stop() } }
    }

    func setLook(_ name: String, _ value: String) {
        then { name.withCString { n in value.withCString { v in tad_set_look(n, v) } } }
    }

    func loadMicrophones() {
        microphones = take(tad_microphones()) ?? []
    }

    func then(_ change: () -> Void) {
        change()
        refresh()
    }
}
