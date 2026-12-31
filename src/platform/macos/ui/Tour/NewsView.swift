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
                Chips(player: StagePlayer.news, chips: chips)
            }
            VStack(spacing: 12) {
                VStack(spacing: 8) {
                    Text(verbatim: tr("New in Hovirka {version}", ["version": s?.news ?? ""])).font(.system(size: 20, weight: .bold))
                    Text(verbatim: tr("Settings are easier to find, and you can see that Hovirka hears you."))
                        .foregroundStyle(.secondary).multilineTextAlignment(.center)
                        .frame(maxWidth: 400)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Card {
                    row(tr("Search in the settings"), tr("Sections at the side, and any setting by a word."), tr("Open…")) { Windows.openSettings(tab: .languages) }
                    Divider().padding(.leading, 12)
                    row(tr("Microphone check"), tr("Say something and see if you’re heard well."), tr("Test…")) { Windows.openSettings(tab: .dictation, row: "Check: say something") }
                    Divider().padding(.leading, 12)
                    row(tr("Sounds of dictation"), tr("Short and quiet. Three sets, or none at all."), tr("Choose…")) { Windows.openSettings(tab: .dictation, row: "Sounds of dictation") }
                    Divider().padding(.leading, 12)
                    row(tr("The last three texts"), tr("In the panel by the icon: copy one, or fix a word."))
                    Divider().padding(.leading, 12)
                    row(tr("And more"), tr("Moving icon, greetings, milestones, programs from a list."), tr("See everything")) {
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
    }

    /// By the places in `DEMOS` of `bridge/stage.rs`.
    private var chips: [Chip] {
        [Chip(id: 19, label: tr("Typed")), Chip(id: 20, label: tr("AI at work")), Chip(id: 21, label: tr("Something’s wrong"))]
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
