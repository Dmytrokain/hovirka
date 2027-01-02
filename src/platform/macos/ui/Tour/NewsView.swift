// What's new.

import SwiftUI
import TADCore

struct NewsView: View {
    @EnvironmentObject var core: Core
    let close: () -> Void

    var body: some View {
        let s = core.state
        VStack(spacing: 0) {
            NewsBoard(player: NewsPlayer.shared)
            VStack(spacing: 12) {
                VStack(spacing: 8) {
                    Text(verbatim: tr("New in Hovirka {version}", ["version": s?.news ?? ""])).font(.system(size: 20, weight: .bold))
                    Text(verbatim: tr("Hovirka writes down conversations: a call in any program becomes text."))
                        .foregroundStyle(.secondary).multilineTextAlignment(.center)
                        .frame(maxWidth: 320)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Card {
                    row(tr("Conversations"), tr("You and the others, told apart. No internet needed."), tr("Open…")) { Windows.openTalks() }
                    Divider().padding(.leading, 12)
                    row(tr("Detects the language"), tr("For each phrase, among your languages."))
                    Divider().padding(.leading, 12)
                    row(tr("The texts stay with you"), tr("Only on this Mac. The sound isn’t kept."), tr("Set it up…")) { Windows.openSettings(tab: .talks) }
                    Divider().padding(.leading, 12)
                    row(tr("AI summary"), tr("Key points, agreements and tasks."), tr("Connect AI…")) { Windows.openSettings(tab: .ai) }
                    Divider().padding(.leading, 12)
                    row(tr("Tidy up the text"), tr("AI joins broken sentences. The original stays."))
                }
                HStack(spacing: 14) {
                    Button(tr("All changes")) { browse("https://github.com/Dmytrokain/hovirka/releases") }.buttonStyle(.link)
                    Button(tr("Take the tour")) {
                        Windows.openTour()
                        close()
                    }
                    .buttonStyle(.link)
                    Spacer()
                    Button(tr("Got it"), action: close).keyboardShortcut(.defaultAction)
                }
            }
            .padding(24)
        }
        .frame(width: 560)
    }

    /// Something new, with a button if it has a place of its own.
    func row(_ title: String, _ note: String, _ button: String? = nil, _ open: @escaping () -> Void = {}) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: title).fontWeight(.semibold)
                Text(verbatim: note).font(.callout).foregroundStyle(.secondary)
            }
            Spacer()
            if let button { Button(button, action: open) }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}
