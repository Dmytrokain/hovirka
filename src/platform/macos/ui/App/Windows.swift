// The windows, and what the app calls to open them.

import AppKit
import SwiftUI
import TADCore

@MainActor
enum Windows {
    static var settings: NSWindow?
    static var setup: NSWindow?
    static var tour: NSWindow?
    static var news: NSWindow?

    /// Without `activate` the window shows, but the keyboard stays where the user is.
    /// A `tall` window keeps its width, and its height is the user's.
    static func open(_ window: inout NSWindow?, title: String, plain: Bool, tall: Bool = false, activate: Bool = true, make: () -> AnyView) {
        StatusBar.shared.close()
        if window == nil {
            let host = NSHostingController(rootView: make().modifier(Themed()))
            host.sizingOptions = tall ? [] : .preferredContentSize
            let w = NSWindow(contentViewController: host)
            w.title = title
            w.styleMask = [.titled, .closable, .miniaturizable]
            if plain {
                w.styleMask.insert(.fullSizeContentView)
                w.titlebarAppearsTransparent = true
                w.titleVisibility = .hidden
                w.isMovableByWindowBackground = true
            }
            if tall {
                w.styleMask.insert(.resizable)
                w.contentMinSize = NSSize(width: 860, height: 560)
                w.contentMaxSize = NSSize(width: 860, height: CGFloat.greatestFiniteMagnitude)
                let room = (NSScreen.main?.visibleFrame.height ?? 800) - 60
                w.setContentSize(NSSize(width: 860, height: max(560, min(720, room))))
            }
            w.isReleasedWhenClosed = false
            w.center()
            NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: w, queue: .main) { _ in
                MainActor.assumeIsolated { Windows.closed() }
            }
            window = w
        }
        // In the Dock and app switcher while a window is open, like any app with one.
        NSApp.setActivationPolicy(.regular)
        if activate {
            NSApp.activate(ignoringOtherApps: true)
            window?.makeKeyAndOrderFront(nil)
        } else {
            window?.orderFrontRegardless()
        }
    }

    static func closed() {
        // A check of the microphone ends with its window.
        MicCheck.shared.forget()
        DispatchQueue.main.async {
            let open = [settings, setup, tour, news].contains { $0?.isVisible == true }
            if !open { NSApp.setActivationPolicy(.accessory) }
        }
    }

    /// A window's title stays as it was made: the language may have changed since.
    static func retitle() {
        settings?.title = tr("Hovirka Settings")
        setup?.title = tr("Set Up Hovirka")
    }

    /// `slang` opens that set in its section.
    /// `row` is one of that section to go to, by its title for the search.
    static func openSettings(tab: SettingsTab? = nil, slang: String? = nil, row: String? = nil) {
        if let tab {
            Tabs.shared.go(tab, slang: slang)
            if let row { Tabs.shared.found = Found(title: row) }
        }
        tad_read_key()
        open(&settings, title: tr("Hovirka Settings"), plain: false, tall: true) {
            AnyView(SettingsView().environmentObject(Core.shared))
        }
    }

    static func openSetup() {
        open(&setup, title: tr("Set Up Hovirka"), plain: true) {
            AnyView(SetupView(done: { Windows.setup?.close() }).environmentObject(Core.shared))
        }
    }

    static func openTour(step: Int? = nil) {
        // From the start, unless it's only brought to the front.
        if tour?.isVisible != true && tour?.isMiniaturized != true {
            StagePlayer.tour.go(step ?? 0, fresh: true)
        } else if let step {
            StagePlayer.tour.go(step)
        }
        // So that the list knows whether rewriting needs a key.
        tad_read_key()
        open(&tour, title: "Hovirka", plain: false) { // not translated
            AnyView(TourView(close: { Windows.tour?.close() }).environmentObject(Core.shared))
        }
        StagePlayer.tour.host = tour
        StagePlayer.tour.watchKeys()
    }

    static func openNews(activate: Bool = true) {
        if news?.isVisible != true && news?.isMiniaturized != true { StagePlayer.news.go(7, fresh: true) }
        open(&news, title: "Hovirka", plain: false, activate: activate) { // not translated
            AnyView(NewsView(close: { Windows.news?.close() }).environmentObject(Core.shared))
        }
        StagePlayer.news.host = news
    }
}

@_cdecl("tad_ui_start")
public func uiStart() {
    MainActor.assumeIsolated {
        Core.shared.start()
        StatusBar.shared.setup()
        Updates.start()
    }
}

@_cdecl("tad_ui_open_settings")
public func uiOpenSettings() {
    MainActor.assumeIsolated { Windows.openSettings() }
}

@_cdecl("tad_ui_open_setup")
public func uiOpenSetup() {
    MainActor.assumeIsolated { Windows.openSetup() }
}

/// After an update, by itself.
@_cdecl("tad_ui_open_news")
public func uiOpenNews() {
    MainActor.assumeIsolated { Windows.openNews(activate: false) }
}

@_cdecl("tad_ui_refresh")
public func uiRefresh() {
    MainActor.assumeIsolated { Core.shared.refresh() }
}

@_cdecl("tad_ui_icon")
public func uiIcon() {
    MainActor.assumeIsolated { StatusBar.shared.update() }
}
