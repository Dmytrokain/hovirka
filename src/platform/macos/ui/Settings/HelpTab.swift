// Settings: the tour, the news and the authors.

import SwiftUI

/// The tour, the news, and a way to reach the authors.
struct HelpSection: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Section(tr("Help")) {
            HStack {
                Text(verbatim: tr("See it played, step by step"))
                Spacer()
                Button(tr("Take the tour")) { Windows.openTour() }
            }
            HStack {
                Text(verbatim: tr("What’s new in {version}", ["version": core.state?.news ?? ""]))
                Spacer()
                Button(tr("Show")) { Windows.openNews() }
            }
            HStack {
                Text(verbatim: tr("Write to us: @jstginger on Telegram"))
                Spacer()
                Button(tr("Open Telegram")) { browse("https://t.me/jstginger") }
            }
        }
    }
}

struct HelpTab: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Form {
            if core.state?.permitted == false { PermissionsSection() }
            Section(tr("What Hovirka can do")) {
                Tiles(features: core.state?.features ?? [], note: tr("Click one to go to its settings."))
            }
            HelpSection()
            Section {
                VStack(spacing: 4) {
                    Text(verbatim: tr("Changes are saved right away. Your voice never leaves this Mac."))
                    // Only the packaged app has a version.
                    if let v = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String { // not translated
                        Text(verbatim: "Hovirka \(v)").textSelection(.enabled) // not translated
                    }
                }
                .font(.caption).foregroundStyle(.secondary).frame(maxWidth: .infinity)
            }
        }
        .formStyle(.grouped)
    }
}
