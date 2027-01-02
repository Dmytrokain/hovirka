// Settings: rewriting.

import SwiftUI
import TADCore

/// Who rewrites.
struct ServicePicker: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Picker(tr("Service"), selection: Binding(
            get: { core.state?.service ?? 0 },
            set: { i in core.then { tad_set_service(Int32(i)) } }
        )) {
            Text(verbatim: "Claude").tag(0) // not translated
            Text(verbatim: "GPT").tag(1) // not translated
            Text(verbatim: tr("Other server")).tag(2)
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .fixedSize()
    }
}

/// Rewriting with Claude, GPT or a server of the user's own, and what the user calls the app.
struct RewritingSection: View {
    @EnvironmentObject var core: Core
    @State private var key = ""
    // Whether a new key is being typed in place of the saved one.
    @State private var changing = false
    @State private var address = Draft()
    @State private var model = Draft()
    @State private var name = Draft()

    var body: some View {
        let s = core.state
        let service = s?.service ?? 0
        Block(title: tr("Rewriting"), note: footer(s, service) + "\n" + tr("The same service makes summaries of conversations and tidies up their text, only when you ask. The switch above doesn’t affect that.")) {
            SettingRow(title: "Rewrite with AI", note: tr("End what you dictate with “Hovirka, make it friendlier”, or shorter, or in English. Everything else you dictate stays on this Mac."))
            Line()
            HStack(spacing: 8) {
                AppMark(size: 24)
                let names = ["Claude", "GPT"] // not translated
                let who = service == 2 ? tr("your server") : names[service == 1 ? 1 : 0]
                Text(verbatim: "Hovirka + " + who).fontWeight(.semibold) // not translated
                Spacer()
                ServicePicker()
            }
            .cardRow()
            Line()
            if service == 2 {
                field(tr("Address"), prompt: "http://localhost:11434/v1", value: s?.server ?? "", draft: $address, save: setAddress)
                field(tr("Model"), prompt: "llama3.2", value: s?.model ?? "", draft: $model, save: setModel)
                if let e = s?.urlError, !e.isEmpty {
                    Text(verbatim: sentence(e)).font(.caption).foregroundStyle(.red).cardRow()
                }
                Line()
            }
            VStack(alignment: .leading, spacing: 4) { keyRow(s, service) }.cardRow().found("API key")
            if service == 2 {
                Line()
                testRow(s).cardRow()
            }
            Line()
            VStack(alignment: .leading, spacing: 8) { nameRows(s) }.cardRow().found("Its name")
        }
        // A key typed for one service must not go to another.
        .onChange(of: service) { _ in (key, changing) = ("", false) }
        // Kept while it isn't saved, so that it can be tried again.
        .onChange(of: s?.keySaved) { saved in
            if saved == true { key = "" }
        }
        .onChange(of: s?.keyBusy) { busy in
            if busy == false && core.state?.keyError.isEmpty == true && changing { (key, changing) = ("", false) }
        }
    }

    func field(_ title: String, prompt: String, value: String, draft: Binding<Draft>, save: @escaping (String) -> Void) -> some View {
        HStack {
            Text(title)
            Spacer()
            SavedField(title: title, prompt: prompt, value: value, draft: draft, save: save).frame(width: 280)
        }
        .cardRow()
    }

    @ViewBuilder func keyRow(_ s: AppState?, _ service: Int) -> some View {
        let empty = key.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        HStack {
            Text(verbatim: tr("API key"))
            Spacer()
            if s?.keySaved == true && !changing {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
                Text(verbatim: tr("Saved")).foregroundStyle(.secondary)
                Button(tr("Change…")) { changing = true }
            } else {
                SecureField(tr("API key"), text: $key, prompt: Text(verbatim: service == 2 ? tr("Only if the server asks for one") : "sk-..."))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 240)
                    .onSubmit { saveKey(service) }
                // A server of one's own mostly needs none.
                if service != 2 || !empty {
                    Button(tr("Save")) { saveKey(service) }
                        .buttonStyle(.borderedProminent)
                        .disabled(empty)
                }
                if changing {
                    Button(tr("Remove")) {
                        changing = false
                        core.then { tad_remove_key(Int32(service)) }
                    }
                    Button(tr("Cancel")) { (key, changing) = ("", false) }
                }
            }
        }
        .disabled(s?.keyBusy ?? false)
        if let problem = s?.keyError, !problem.isEmpty {
            Text(verbatim: problem).font(.caption).foregroundStyle(.red)
        }
    }

    @ViewBuilder func testRow(_ s: AppState?) -> some View {
        HStack {
            if s?.testing == true {
                ProgressView().controlSize(.small)
                Text(verbatim: tr("Testing…")).foregroundStyle(.secondary)
            } else if s?.testOk == true {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
                Text(verbatim: tr("It answers")).foregroundStyle(.secondary)
            } else if let e = s?.testError, !e.isEmpty {
                Text(verbatim: sentence(e)).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
            Spacer()
            Button(tr("Test")) {
                // What is still being typed counts too.
                address.commit(setAddress)
                model.commit(setModel)
                let typed = key
                if !typed.isEmpty { saveKey(2) }
                core.then { typed.withCString { tad_test($0) } }
            }
            .disabled(s?.testing == true || s?.keyBusy == true || address.text.isEmpty)
        }
    }

    @ViewBuilder func nameRows(_ s: AppState?) -> some View {
        Explained(note: tr("What you call it when you ask. “Hovirka” always works too.")) {
            HStack {
                Text(verbatim: tr("Its name"))
                Spacer()
                let example = "Hovirka" // not translated
                SavedField(title: tr("Its name"), prompt: example, value: s?.name ?? "", draft: $name, save: setName).frame(width: 150)
            }
        }
        if s?.nameShort == true {
            Text(verbatim: tr("At least three letters, or it would be heard by chance.")).font(.caption).foregroundStyle(.secondary)
        }
        ForEach(s?.names ?? []) { n in
            HStack {
                Text(n.langName)
                Spacer()
                if s?.saying == n.lang {
                    ProgressView().controlSize(.small)
                    Text(verbatim: tr("Listening…")).foregroundStyle(.secondary)
                } else {
                    if !n.problem.isEmpty {
                        Text(verbatim: n.problem).font(.caption).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
                    }
                    Group {
                        if n.heard.isEmpty {
                            Button(tr("Say it")) { say(n.lang) }
                        } else {
                            Button { say(n.lang) } label: {
                                HStack(spacing: 6) {
                                    Circle().fill(Color.ready).frame(width: 8, height: 8)
                                    Text(verbatim: tr("Heard “{name}”", ["name": n.heard])).foregroundStyle(.secondary)
                                }
                            }
                            .buttonStyle(.plain)
                            .help(tr("Say it again"))
                        }
                    }
                    .disabled(s?.saying.isEmpty == false)
                }
            }
        }
        if s?.names.isEmpty == false {
            Text(verbatim: tr("Say the name once in each of your languages, and Hovirka learns how it’s heard.")).font(.caption).foregroundStyle(.secondary)
        }
    }

    /// What is said of a server of one's own, with where the text goes from this address.
    func ollama(_ place: String) -> String {
        tr("For any server that understands OpenAI’s format, such as Ollama. {where}", ["where": place]).trimmingCharacters(in: .whitespaces)
    }

    /// Where the text goes, honestly.
    func footer(_ s: AppState?, _ service: Int) -> String {
        if service == 0 { return tr("The text of that dictation goes to Anthropic, with your API key and at your cost. Get a key at platform.claude.com.") }
        if service == 1 { return tr("The text of that dictation goes to OpenAI, with your API key and at your cost. Get a key at platform.openai.com.") }
        guard let s, !s.server.isEmpty else { return ollama("") }
        if s.staysHere { return ollama(tr("This address is on your Mac, so the text stays there.")) }
        if s.unencrypted { return ollama(tr("The text of that dictation goes to the server at this address, and the key too, but not encrypted: others in the same network could read them. If your server can, use https://.")) }
        return ollama(s.urlError.isEmpty ? tr("The text of that dictation goes to the server at this address.") : "")
    }

    func saveKey(_ service: Int) {
        // The key is kept for the address, which may still be in its field.
        if service == 2 { address.commit(setAddress) }
        core.then { key.withCString { tad_save_key(Int32(service), $0) } }
    }

    func setAddress(_ text: String) {
        core.then { text.withCString { tad_set_server($0) } }
    }

    func setModel(_ text: String) {
        core.then { text.withCString { tad_set_model($0) } }
    }

    func setName(_ text: String) {
        core.then { text.withCString { tad_set_name($0) } }
    }

    func say(_ lang: String) {
        name.commit(setName)
        core.then { lang.withCString { tad_say_name($0) } }
    }
}

struct AITab: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Page {
            if core.state?.permitted == false { PermissionsBlock() }
            RewritingSection()
            StylesSections()
        }
    }
}
