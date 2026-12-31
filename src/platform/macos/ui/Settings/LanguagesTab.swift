// Settings: the languages.

import SwiftUI
import TADCore

struct LanguagesTab: View {
    @EnvironmentObject var core: Core
    @State private var adding = false

    var body: some View {
        let s = core.state
        Form {
            if s?.permitted == false { PermissionsSection() }
            Section {
                ForEach(s?.binds ?? []) { b in LanguageRow(bind: b) }
                Button(tr("Add Language…")) { adding = true }
                    .disabled(s?.canAdd == false)
            } header: {
                Text(verbatim: tr("Languages and their keys"))
            } footer: {
                Text(verbatim: keyHint).font(.caption).foregroundStyle(.secondary)
            }
            Section {
                undoRow(s?.undoName ?? "")
            } header: {
                Text(verbatim: tr("Undo key"))
            } footer: {
                Text(verbatim: tr("Hold a language’s key, or all keys of its combination, while you speak. Hands-free: tap them twice.")).font(.caption).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .sheet(isPresented: $adding) { LanguagePicker().environmentObject(core).modifier(Themed()) }
        .onDisappear { core.stopRecording() }
    }

    func undoRow(_ name: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                Text(verbatim: tr("Takes back what was just dictated"))
                Spacer()
                if !name.isEmpty {
                    Button(tr("None")) { core.then { tad_reset_key(-1) } }.buttonStyle(.link)
                }
                KeyButton(slot: -1, name: name.isEmpty ? tr("None") : name, label: tr("Undo key"))
            }
            KeyNote(slot: -1)
        }
        .help(tr("Press it to delete what was just dictated, if you haven’t typed or clicked since. Option, Command or Control acts when let go by itself."))
    }
}
