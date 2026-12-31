// Settings: the tour, the news and the authors.

import SwiftUI

/// The tour, the news, and a way to reach the authors.
struct HelpSection: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Section("Help") {
            HStack {
                Text("What Hovirka can do")
                Spacer()
                Button("Take the tour") { Windows.openTour() }
            }
            HStack {
                Text(verbatim: "What’s new in \(core.state?.news ?? "")")
                Spacer()
                Button("Show") { Windows.openNews() }
            }
            Explained(note: "A question, an idea or a problem: @jstginger on Telegram. It opens in your browser, and nothing is sent by itself.") {
                HStack {
                    Text("Write to us")
                    Spacer()
                    Button("Open Telegram") { browse("https://t.me/jstginger") }
                }
            }
        }
    }
}

struct HelpTab: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Form {
            if core.state?.permitted == false { PermissionsSection() }
            HelpSection()
            Section {
                VStack(spacing: 4) {
                    Text("Changes are saved right away. Your voice never leaves this Mac.")
                    // Only the packaged app has a version.
                    if let v = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String {
                        Text("Hovirka \(v)").textSelection(.enabled)
                    }
                }
                .font(.caption).foregroundStyle(.secondary).frame(maxWidth: .infinity)
            }
        }
        .formStyle(.grouped)
    }
}
