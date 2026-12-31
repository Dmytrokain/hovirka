// Settings: how dictation works, the microphone, and what the system must allow.

import SwiftUI
import TADCore

struct DictationTab: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
        Page {
            if s?.permitted == false { PermissionsBlock() }
            Block(title: tr("Microphone")) {
                SettingRow(title: "Microphone", label: tr("Hear through"))
                Line()
                MicCheckRow().found("Check: say something")
                // Takes no room while there is nothing to say.
                MicNotes().padding(.horizontal, 12).padding(.bottom, 8)
            }
            Block(title: tr("How to dictate")) {
                SettingRow(title: "Hands-free", note: tr("Tap the key twice and speak without holding it. Press it once more to finish."))
                Line()
                SettingRow(title: "Spoken commands", note: tr("“New line”, “new paragraph”, “undo that”."))
                Line()
                SettingRow(title: "Leave out \"um\"", note: tr("“Um, yes” becomes “Yes”."))
                Line()
                SettingRow(title: "Show live words while speaking")
            }
            Block(title: tr("Startup")) {
                SettingRow(title: "Start when you sign in")
            }
            Block(title: tr("Presence")) {
                SettingRow(title: "Say hello when it starts", note: tr("A short card as the app starts, to show that it’s on."))
                Line()
                SettingRow(title: "Moving icon", note: tr("The icon by the clock moves while it listens and works."))
                Line()
                SettingRow(title: "Sounds of dictation", note: tr("Short and quiet: as you start, when the text is typed, and if something is wrong."))
                Line()
                SettingRow(title: "Milestones", note: tr("Now and then a card tells how much you have dictated."))
            }
            if s?.permitted != false { PermissionsBlock() }
        }
        // The microphone closes with the section.
        .onDisappear { MicCheck.shared.forget() }
    }
}
