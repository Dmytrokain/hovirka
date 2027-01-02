// Settings: the language of a conversation, what happens as one is recorded, and how long the texts are kept.

import SwiftUI
import TADCore

struct TalksTab: View {
    @EnvironmentObject var core: Core
    // How many saved ones the chosen time to keep them would delete.
    @State private var doomed = 0

    var body: some View {
        let s = core.state
        let auto = (s?.talkLang ?? "").isEmpty
        Page {
            Block(title: tr("Conversations"), note: tr("The sound is never kept.")) {
                SettingRow(title: "Conversation language", note: auto ? tr("Hovirka detects it for each phrase, among your languages.") : tr("The whole conversation is written down in this language."))
                Line()
                SettingRow(title: "Remind me to tell the others", note: tr("Before each recording, with a message ready for the chat."))
                Line()
                SettingRow(title: "Remove the echo", note: tr("Without headphones the microphone hears the others too. Hovirka doesn’t write their words down twice."))
                Line()
                SettingRow(title: "Keep the texts")
                // Said before they are gone.
                if doomed > 0 {
                    Text(verbatim: warning(s?.talkKeep ?? 0)).font(.caption).foregroundStyle(.red)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.horizontal, 12).padding(.bottom, 8)
                }
            }
        }
        // Counted again now and then, beside the main thread, and only while the window is seen.
        .task(id: s?.talkKeep) {
            while !Task.isCancelled {
                if await MainActor.run(body: { Windows.settings?.isVisible == true }) {
                    let n = await Task.detached { tad_talks_doomed() }.value
                    doomed = Int(n)
                }
                try? await Task.sleep(nanoseconds: 5_000_000_000)
            }
        }
    }

    private func warning(_ keep: Int) -> String {
        let n = ["n": "\(doomed)"]
        if keep == 1 { return tr("Conversations older than 30 days will be deleted: {n}", n) }
        return tr("Saved conversations will be deleted when Hovirka quits: {n}", n)
    }
}
