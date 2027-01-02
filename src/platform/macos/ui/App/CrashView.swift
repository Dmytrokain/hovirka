// The window after a crash, in a process of its own: what happened, the report, and starting again.

import AppKit
import SwiftUI
import TADCore

struct CrashState: Decodable {
    var title: String
    var about: String
    var text: String
    var address: String
    var again: Bool
    var button: String
    var windows: Int
}

struct CrashView: View {
    let crash: CrashState
    @State private var open = false
    @State private var copied = false
    @State private var problem = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(alignment: .top, spacing: 14) {
                AppMark(size: 44)
                VStack(alignment: .leading, spacing: 4) {
                    Text(verbatim: crash.title).font(.title3.weight(.semibold))
                    Text(verbatim: crash.about).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
            }
            Card {
                VStack(alignment: .leading, spacing: 3) {
                    Text(verbatim: tr("Help fix it")).fontWeight(.semibold)
                    Text(verbatim: tr("A ready message opens on GitHub. You see all of it, and send it yourself. It needs a GitHub account, and everyone can see the message."))
                        .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                .padding(12)
            }
            if open {
                report
            } else {
                Button(tr("Show the report")) { open = true }.buttonStyle(.link)
            }
            if !problem.isEmpty {
                Text(verbatim: problem).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 8) {
                Button(tr("Report on GitHub…")) { browse(crash.address) }
                if open {
                    Button(copied ? tr("Copied") : tr("Copy the report")) { copy() }
                }
                Spacer()
                Button(crash.again ? tr("Start again") : tr("Close")) { finish() }
                    .keyboardShortcut(.defaultAction)
            }
        }
        .padding(24)
        .frame(width: 560)
        .tint(Color(hex: crash.button))
    }

    private var report: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: tr("What the report has")).fontWeight(.semibold)
            Card {
                ScrollView {
                    Text(verbatim: crash.text).font(.system(size: 12, design: .monospaced)).textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(12)
                }
                .frame(height: 200)
            }
            Text(verbatim: tr("What you said, your words, names and keys aren’t in the report.")).font(.callout).foregroundStyle(.secondary)
        }
    }

    private func copy() {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(crash.text, forType: .string)
        copied = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { copied = false }
    }

    private func finish() {
        if crash.again, let p = tad_crash_again() {
            problem = String(cString: p)
            tad_free(p)
        }
        if problem.isEmpty { exit(0) }
    }
}

@_cdecl("tad_ui_open_crash")
public func uiOpenCrash() {
    MainActor.assumeIsolated {
        guard let crash: CrashState = take(tad_crash()) else { exit(0) }
        NSApp.appearance = crash.windows == 1 ? NSAppearance(named: .aqua) : crash.windows == 2 ? NSAppearance(named: .darkAqua) : nil
        let host = NSHostingController(rootView: CrashView(crash: crash))
        host.sizingOptions = .preferredContentSize
        let w = NSWindow(contentViewController: host)
        w.title = "Hovirka" // not translated
        w.styleMask = [.titled, .closable, .miniaturizable]
        w.isReleasedWhenClosed = false
        w.center()
        NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: w, queue: .main) { _ in exit(0) }
        NSApp.activate(ignoringOtherApps: true)
        w.makeKeyAndOrderFront(nil)
        crashWindow = w
    }
}

/// Kept, or it would be gone at once.
@MainActor private var crashWindow: NSWindow?
