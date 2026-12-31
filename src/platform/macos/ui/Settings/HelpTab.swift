// Settings: what the app can do, the tour, the news and the authors.

import SwiftUI

struct HelpTab: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Page {
            if core.state?.permitted == false { PermissionsBlock() }
            Text(verbatim: tr("What Hovirka can do")).font(.headline).accessibilityAddTraits(.isHeader)
            Tiles(features: core.state?.features ?? [], note: tr("Click one to go to its settings."))
                .found("What Hovirka can do")
            Block(title: tr("Help")) {
                line(tr("See it played, step by step"), tr("Take the tour")) { Windows.openTour() }
                    .found("See it played, step by step")
                Line()
                line(tr("What’s new in {version}", ["version": core.state?.news ?? ""]), tr("Show")) { Windows.openNews() }
                    .found("What’s new in 1.2")
                Line()
                line(tr("Write to us: @jstginger on Telegram"), tr("Open Telegram")) { browse("https://t.me/jstginger") }
                    .found("Write to us: @jstginger on Telegram")
            }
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

    func line(_ title: String, _ button: String, _ open: @escaping () -> Void) -> some View {
        HStack {
            Text(verbatim: title)
            Spacer()
            Button(button, action: open)
        }
        .cardRow()
    }
}
