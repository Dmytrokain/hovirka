// What's new.

import SwiftUI
import TADCore

struct NewsView: View {
    @EnvironmentObject var core: Core
    let close: () -> Void

    var body: some View {
        let s = core.state
        VStack(spacing: 0) {
            StageBoard(player: StagePlayer.news, keyName: stageKey(s)) {
                Chips(player: StagePlayer.news, chips: [
                    Chip(id: 8, label: "Rewrite"), Chip(id: 1, label: "Hands-free"), Chip(id: 2, label: "New line"),
                    Chip(id: 4, label: "Undo"), Chip(id: 6, label: "Snippet"),
                ])
            }
            VStack(spacing: 12) {
                VStack(spacing: 8) {
                    Text(verbatim: "New in Hovirka \(s?.news ?? "")").font(.system(size: 20, weight: .bold))
                    Text("End a dictation with a request, and it’s rewritten or translated. Everything here is off until you want it.")
                        .foregroundStyle(.secondary).multilineTextAlignment(.center)
                        .frame(maxWidth: 400)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Card {
                    // A view builder takes at most ten views.
                    Group {
                        row("Rewrite with AI", "With Claude, GPT or a server of your own.", "Set it up…", .ai)
                        Divider().padding(.leading, 12)
                        SwitchRow(title: "Hands-free", note: "Tap the key twice, then speak without holding it.", isOn: Binding(
                            get: { s?.handsFree ?? false },
                            set: { on in core.then { tad_set_hands_free(on) } }
                        ))
                        Divider().padding(.leading, 12)
                        SwitchRow(title: "Spoken commands", note: "Say “new line”, “new paragraph” or “undo that”.", isOn: Binding(
                            get: { s?.commands ?? false },
                            set: { on in core.then { tad_set_commands(on) } }
                        ))
                    }
                    Divider().padding(.leading, 12)
                    row("Undo key", "One press takes back what was just dictated.", "Choose a key…", .languages)
                    Group {
                        Divider().padding(.leading, 12)
                        row("Slang", "Ready words for IT, games, friends and more.", "Choose…", .words)
                        Divider().padding(.leading, 12)
                        row("Snippets and app rules", "A phrase for a longer text; a style for each app.", "Add some…", .words)
                        Divider().padding(.leading, 12)
                        row("Make it yours", "Themes, colours and keys of your own.", "Choose…", .look)
                    }
                }
                HStack(spacing: 14) {
                    Button("All changes") { browse("https://github.com/Dmytrokain/hovirka/releases") }.buttonStyle(.link)
                    Button("Take the tour") {
                        Windows.openTour()
                        close()
                    }
                    .buttonStyle(.link)
                    Spacer()
                    Button("Got it", action: close).keyboardShortcut(.defaultAction)
                }
            }
            .padding(24)
        }
        .frame(width: 560)
        .onChange(of: s?.commands) { _ in
            if let demo = StagePlayer.news.picture?.demo, demo == 2 || demo == 4 { StagePlayer.news.play(demo) }
        }
    }

    /// Something that is set up in the settings.
    func row(_ title: String, _ note: String, _ button: String, _ tab: SettingsTab) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).fontWeight(.semibold)
                Text(note).font(.callout).foregroundStyle(.secondary)
            }
            Spacer()
            Button(button) { Windows.openSettings(tab: tab) }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}
