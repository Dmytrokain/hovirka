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
                Chips(player: StagePlayer.news, chips: chips(s))
            }
            VStack(spacing: 12) {
                VStack(spacing: 8) {
                    Text(verbatim: tr("New in Hovirka {version}", ["version": s?.news ?? ""])).font(.system(size: 20, weight: .bold))
                    Text(verbatim: tr("Rewriting, slang and hands-free dictation. Everything here is off until you want it."))
                        .foregroundStyle(.secondary).multilineTextAlignment(.center)
                        .frame(maxWidth: 400)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Card {
                    row(tr("Rewrite with AI"), tr("With Claude, GPT or a server of your own."), tr("Set it up…")) { Windows.openSettings(tab: .ai) }
                    Divider().padding(.leading, 12)
                    row(tr("Slang"), tr("Ready words for IT, games, friends and more."), tr("Choose…")) { Windows.openSettings(tab: .words) }
                    Divider().padding(.leading, 12)
                    SwitchRow(title: tr("Hands-free"), note: tr("Tap the key twice, then speak without holding it."), isOn: Binding(
                        get: { s?.handsFree ?? false },
                        set: { on in core.then { tad_set_hands_free(on) } }
                    ))
                    Divider().padding(.leading, 12)
                    SwitchRow(title: tr("Spoken commands"), note: tr("Say “new line”, “new paragraph” or “undo that”."), isOn: Binding(
                        get: { s?.commands ?? false },
                        set: { on in core.then { tad_set_commands(on) } }
                    ))
                    Divider().padding(.leading, 12)
                    row(tr("And more"), tr("Undo key, snippets, app rules, themes."), tr("See everything")) {
                        Windows.openTour(step: 5)
                        close()
                    }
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
        .onChange(of: s?.handsFree) { _ in StagePlayer.news.play(1) }
        .onChange(of: s?.commands) { _ in
            StagePlayer.news.play(StagePlayer.news.picture?.demo == 4 ? 4 : 2)
        }
    }

    /// The slang is that of the user's first language that has any.
    func chips(_ s: AppState?) -> [Chip] {
        let slang = (s?.slang ?? []).prefix(1).map { Chip(id: $0.demo, label: tr("Slang")) }
        let rest = [Chip(id: 1, label: tr("Hands-free")), Chip(id: 2, label: tr("New line")), Chip(id: 6, label: tr("Snippet"))]
        return [Chip(id: 8, label: tr("Rewrite"))] + slang + rest
    }

    /// Something with a place of its own.
    func row(_ title: String, _ note: String, _ button: String, _ open: @escaping () -> Void) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: title).fontWeight(.semibold)
                Text(verbatim: note).font(.callout).foregroundStyle(.secondary)
            }
            Spacer()
            Button(button, action: open)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}
