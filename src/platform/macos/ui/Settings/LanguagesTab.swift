// Settings: the languages, the undo key, and the downloads to delete.

import SwiftUI
import TADCore

struct LanguagesTab: View {
    @EnvironmentObject var core: Core
    @State private var adding = false

    var body: some View {
        let s = core.state
        let binds = s?.binds ?? []
        Page {
            if s?.permitted == false { PermissionsBlock() }
            Block(title: tr("Languages and their keys"), note: keyHint + "\n" + tr("Hold a language’s key, or all keys of its combination, while you speak. Hands-free: tap them twice.")) {
                if binds.isEmpty {
                    Text(verbatim: tr("No language yet. Add one to start.")).foregroundStyle(.secondary).cardRow()
                    Line()
                }
                ForEach(binds) { b in
                    LanguageRow(bind: b, quiet: true).cardRow()
                    Line()
                }
                HStack {
                    Button(tr("+  Add a language")) { adding = true }
                        .buttonStyle(.link)
                        .disabled(s?.canAdd == false)
                    Spacer()
                    Text(verbatim: tr("94 languages · 30 to 40 MB each")).font(.caption).foregroundStyle(.secondary)
                }
                .cardRow()
            }
            .found("Languages and their keys")
            Block(title: tr("Undo key"), note: tr("One press takes the last text back.")) {
                UndoRow(name: s?.undoName ?? "")
            }
            .found("Undo key")
            if (s?.unused ?? 0) > 0 {
                Block(title: tr("Storage")) {
                    SettingRow(title: "Languages you no longer use")
                }
            }
        }
        .sheet(isPresented: $adding) { LanguagePicker().environmentObject(core).modifier(Themed()) }
        .onDisappear { core.stopRecording() }
    }
}

/// The key that takes back what was just dictated.
struct UndoRow: View {
    @EnvironmentObject var core: Core
    let name: String
    @State private var hover = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                Text(verbatim: tr("Take back what was just dictated"))
                Spacer()
                ResetLink(shown: hover || core.state?.recording == -1, changed: !name.isEmpty) { core.then { tad_reset_key(-1) } }
                KeyButton(slot: -1, name: name.isEmpty ? tr("None") : name, label: tr("Undo key"))
            }
            KeyNote(slot: -1)
        }
        .cardRow()
        .contentShape(Rectangle())
        .onHover { hover = $0 }
        .help(tr("Press it to delete what was just dictated, if you haven’t typed or clicked since. Option, Command or Control acts when let go by itself."))
    }
}
