// Settings: how dictation works.

import SwiftUI
import TADCore

/// The switches for how dictation works.
struct DictationSection: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
        Section("Dictation") {
            Explained(note: "Tap a language’s key twice quickly, then speak without holding it. Press it once more to finish.") {
                Toggle("Hands-free", isOn: Binding(
                    get: { s?.handsFree ?? false },
                    set: { on in core.then { tad_set_hands_free(on) } }
                ))
            }
            Explained(note: "Say “new line” or “new paragraph” with a short pause around it, or only “undo that”. Ukrainian, English, Russian, Polish, German, Spanish and French.") {
                Toggle("Spoken commands", isOn: Binding(
                    get: { s?.commands ?? false },
                    set: { on in core.then { tad_set_commands(on) } }
                ))
            }
            Explained(note: "Sounds of hesitation aren’t typed: “Um, yes” becomes “Yes”.") {
                Toggle("Leave out “um”", isOn: Binding(
                    get: { s?.fillers ?? false },
                    set: { on in core.then { tad_set_fillers(on) } }
                ))
            }
        }
    }
}

struct DictationTab: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
        Form {
            if s?.permitted == false { PermissionsSection() }
            DictationSection()
            Section("Options") {
                Picker("Microphone", selection: Binding(
                    get: { s?.mic ?? "" },
                    set: { id in core.then { id.withCString { tad_set_mic($0) } } }
                )) {
                    Text("System Default").tag("")
                    ForEach(core.microphones) { m in Text(m.name).tag(m.id) }
                    if let id = s?.mic, !id.isEmpty, !core.microphones.contains(where: { $0.id == id }) {
                        Text("Chosen microphone (not connected)").tag(id)
                    }
                }
                Toggle("Show live words while speaking", isOn: Binding(
                    get: { s?.live ?? true },
                    set: { on in core.then { tad_set_live(on) } }
                ))
                Toggle("Open at login", isOn: Binding(
                    get: { s?.autostart ?? false },
                    set: { on in core.then { _ = tad_set_autostart(on) } }
                ))
                Toggle("Show that it’s on when it starts", isOn: Binding(
                    get: { s?.greet ?? true },
                    set: { on in core.then { tad_set_greet(on) } }
                ))
            }
            if s?.permitted != false { PermissionsSection() }
            if let n = s?.unused, n > 0 {
                Section("Storage") {
                    HStack {
                        Text("Languages you no longer use")
                        Spacer()
                        Button("Delete \(n) Download\(n == 1 ? "" : "s")") { core.then { tad_delete_unused() } }
                    }
                }
            }
        }
        .formStyle(.grouped)
        .onAppear { core.loadMicrophones() }
    }
}
