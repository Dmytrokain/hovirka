// Settings: the user's own words, the slang, snippets and rules.

import SwiftUI
import TADCore

struct WordsTab: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor
    // As typed: the app leaves out empty lines, which would be in the way while typing.
    @State private var words = ""
    // A new snippet and a new program, as typed.
    @State private var phrase = ""
    @State private var full = ""
    @State private var program = ""
    // Which set of slang is opened, which the tour can choose too, and the language whose sets are shown.
    @ObservedObject private var tabs = Tabs.shared
    @State private var language = ""

    var body: some View {
        if let opened = tabs.slang {
            SlangSetView(id: opened) { tabs.slang = nil }.id(opened)
        } else {
            form
        }
    }

    @ViewBuilder
    var form: some View {
        let s = core.state
        Form {
            if s?.permitted == false { PermissionsSection() }
            Section {
                TextEditor(text: $words)
                    .font(.body)
                    .frame(height: 84)
                    .onChange(of: words) { text in core.then { text.withCString { tad_set_words($0) } } }
            } header: {
                Text(verbatim: tr("Your Words"))
            } footer: {
                Text(verbatim: tr("Names and terms to listen for, one per line. Or how it sounds = how to write it, like: гітхаб = GitHub")).font(.caption).foregroundStyle(.secondary)
            }

            SlangSection(opened: $tabs.slang, language: $language)

            snippetSection(s?.snippets ?? [])
            ruleSection(s?.rules ?? [])
        }
        .formStyle(.grouped)
        .onAppear {
            words = core.state?.words ?? ""
        }
    }

    func snippetSection(_ all: [AppSnippet]) -> some View {
        Section {
            ForEach(Array(all.enumerated()), id: \.offset) { _, snippet in
                HStack(spacing: 12) {
                    Text(verbatim: snippet.phrase).fontWeight(.semibold).frame(width: 130, alignment: .leading)
                    Image(systemName: "arrow.right").foregroundStyle(.secondary).accessibilityHidden(true)
                    Text(verbatim: snippet.text).fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    remove(snippet.phrase) { snippet.entry.withCString { tad_remove_snippet($0) } }
                }
            }
            HStack(spacing: 10) {
                TextField(tr("When I say"), text: $phrase, prompt: Text(verbatim: tr("When I say")))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 140)
                    .onSubmit(addSnippet)
                // Option and Return start a new line in it.
                TextField(tr("Type this"), text: $full, prompt: Text(verbatim: tr("type this")), axis: .vertical)
                    .lineLimit(1...4)
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .onSubmit(addSnippet)
                Button(tr("Add"), action: addSnippet)
                    .disabled(phrase.trimmingCharacters(in: .whitespaces).isEmpty || phrase.contains("=")
                        || full.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        } header: {
            Text(verbatim: tr("Snippets"))
        } footer: {
            Text(verbatim: tr("Say the phrase, and the longer text is typed.")).font(.caption).foregroundStyle(.secondary)
        }
    }

    func ruleSection(_ all: [AppRule]) -> some View {
        Section {
            ForEach(Array(all.enumerated()), id: \.offset) { _, app in
                HStack(spacing: 8) {
                    Text(verbatim: app.name).fontWeight(.semibold).lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    rule(app, 0, tr("No full stop"))
                    rule(app, 1, tr("No capital"))
                    rule(app, 2, tr("In one line"))
                    remove(app.name) { app.name.withCString { tad_remove_rule($0) } }
                }
            }
            HStack(spacing: 10) {
                TextField(tr("Program"), text: $program, prompt: Text(verbatim: tr("Program, such as Telegram")))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .onSubmit(addProgram)
                Button(tr("Add"), action: addProgram)
                    .disabled(program.trimmingCharacters(in: .whitespaces).isEmpty || program.contains("="))
            }
        } header: {
            Text(verbatim: tr("App rules"))
        } footer: {
            Text(verbatim: tr("How to type in one program. Nothing changes in the others.")).font(.caption).foregroundStyle(.secondary)
        }
    }

    /// One rule of a program, switched on or off.
    func rule(_ app: AppRule, _ i: Int, _ label: String) -> some View {
        let on = app.on.indices.contains(i) && app.on[i]
        return Button {
            core.then { app.name.withCString { tad_switch_rule($0, Int32(i), !on) } }
        } label: {
            Text(verbatim: label)
                .font(.callout.weight(on ? .semibold : .regular))
                .foregroundStyle(on ? Color.white : Color.secondary)
                .lineLimit(1)
                .fixedSize()
                .padding(.horizontal, 10)
                .frame(height: 24)
                .background(Capsule().fill(on ? themeColor : Color.clear))
                .overlay(Capsule().strokeBorder(on ? themeColor : Color.primary.opacity(0.15)))
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    func remove(_ what: String, _ change: @escaping () -> Void) -> some View {
        Button {
            core.then(change)
        } label: {
            Image(systemName: "minus.circle.fill").foregroundStyle(.secondary)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(tr("Remove {what}", ["what": what]))
    }

    func addSnippet() {
        if phrase.withCString({ p in full.withCString { f in tad_add_snippet(p, f) } }) {
            phrase = ""
            full = ""
            core.refresh()
        }
    }

    func addProgram() {
        if program.withCString({ tad_add_rule($0) }) {
            program = ""
            core.refresh()
        }
    }
}
