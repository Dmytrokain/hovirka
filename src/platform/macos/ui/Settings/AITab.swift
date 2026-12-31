// Settings: rewriting.

import SwiftUI
import TADCore

/// Who rewrites.
struct ServicePicker: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Picker("Service", selection: Binding(
            get: { core.state?.service ?? 0 },
            set: { i in core.then { tad_set_service(Int32(i)) } }
        )) {
            Text("Claude").tag(0)
            Text("GPT").tag(1)
            Text("Other server").tag(2)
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
        Section {
            Explained(note: "End what you dictate with “Hovirka, make it friendlier”, or shorter, or in English. Everything else you say stays on this Mac.") {
                Toggle("Rewrite with AI", isOn: Binding(
                    get: { s?.cloud ?? false },
                    set: { on in core.then { tad_set_cloud(on) } }
                ))
            }
            HStack(spacing: 8) {
                AppMark(size: 24)
                Text(verbatim: "Hovirka + \(["Claude", "GPT", "your server"][min(max(service, 0), 2)])").fontWeight(.semibold)
                Spacer()
                ServicePicker()
            }
            if service == 2 {
                field("Address", prompt: "http://localhost:11434/v1", value: s?.server ?? "", draft: $address, save: setAddress)
                field("Model", prompt: "llama3.2", value: s?.model ?? "", draft: $model, save: setModel)
                if let e = s?.urlError, !e.isEmpty {
                    Text(verbatim: sentence(e)).font(.caption).foregroundStyle(.red)
                }
            }
            keyRow(s, service)
            if service == 2 { testRow(s) }
            nameRows(s)
        } header: {
            Text("Rewriting")
        } footer: {
            Text(verbatim: footer(s, service)).font(.caption).foregroundStyle(.secondary)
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
    }

    @ViewBuilder func keyRow(_ s: AppState?, _ service: Int) -> some View {
        let empty = key.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        HStack {
            Text("API key")
            Spacer()
            if s?.keySaved == true && !changing {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
                Text("Saved").foregroundStyle(.secondary)
                Button("Change…") { changing = true }
            } else {
                SecureField("API key", text: $key, prompt: Text(verbatim: service == 2 ? "Only if the server asks for one" : "sk-..."))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 240)
                    .onSubmit { saveKey(service) }
                // A server of one's own mostly needs none.
                if service != 2 || !empty {
                    Button("Save") { saveKey(service) }
                        .buttonStyle(.borderedProminent)
                        .disabled(empty)
                }
                if changing {
                    Button("Remove") {
                        changing = false
                        core.then { tad_remove_key(Int32(service)) }
                    }
                    Button("Cancel") { (key, changing) = ("", false) }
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
                Text("Testing…").foregroundStyle(.secondary)
            } else if s?.testOk == true {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
                Text("It answers").foregroundStyle(.secondary)
            } else if let e = s?.testError, !e.isEmpty {
                Text(verbatim: sentence(e)).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
            Spacer()
            Button("Test") {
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
        Explained(note: "What you call it when you ask. “Hovirka” always works too.") {
            HStack {
                Text("Its name")
                Spacer()
                SavedField(title: "Its name", prompt: "Hovirka", value: s?.name ?? "", draft: $name, save: setName).frame(width: 150)
            }
        }
        if s?.nameShort == true {
            Text("At least three letters, or it would be heard by chance.").font(.caption).foregroundStyle(.secondary)
        }
        ForEach(s?.names ?? []) { n in
            HStack {
                Text(n.langName)
                Spacer()
                if s?.saying == n.lang {
                    ProgressView().controlSize(.small)
                    Text("Listening…").foregroundStyle(.secondary)
                } else {
                    if !n.problem.isEmpty {
                        Text(verbatim: n.problem).font(.caption).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
                    }
                    Group {
                        if n.heard.isEmpty {
                            Button("Say it") { say(n.lang) }
                        } else {
                            Button { say(n.lang) } label: {
                                HStack(spacing: 6) {
                                    Circle().fill(Color.ready).frame(width: 8, height: 8)
                                    Text(verbatim: "Heard “\(n.heard)”").foregroundStyle(.secondary)
                                }
                            }
                            .buttonStyle(.plain)
                            .help("Say it again")
                        }
                    }
                    .disabled(s?.saying.isEmpty == false)
                }
            }
        }
        if s?.names.isEmpty == false {
            Text("Say the name once in each of your languages, and Hovirka learns how it’s heard.").font(.caption).foregroundStyle(.secondary)
        }
    }

    /// Where the text goes, honestly.
    func footer(_ s: AppState?, _ service: Int) -> String {
        if service == 0 { return "The text of that dictation goes to Anthropic, with your API key and at your cost. Get a key at platform.claude.com." }
        if service == 1 { return "The text of that dictation goes to OpenAI, with your API key and at your cost. Get a key at platform.openai.com." }
        let what = "For any server that understands OpenAI’s format, such as Ollama."
        guard let s, !s.server.isEmpty else { return what }
        if s.staysHere { return what + " This address is on your Mac, so the text stays there." }
        return s.urlError.isEmpty ? what + " The text of that dictation goes to the server at this address." : what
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
        Form {
            if core.state?.permitted == false { PermissionsSection() }
            RewritingSection()
            StylesSections()
        }
        .formStyle(.grouped)
    }
}
