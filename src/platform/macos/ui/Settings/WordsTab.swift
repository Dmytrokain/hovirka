// Settings: the user's own words, the slang, snippets and rules.

import SwiftUI
import TADCore

struct WordsTab: View {
    @EnvironmentObject var core: Core
    // As typed: the app leaves out empty lines, which would be in the way while typing.
    @State private var words = ""
    @State private var snippets = ""
    @State private var rules = ""
    // The set of slang that is opened, and the language whose sets are shown.
    @State private var opened: String?
    @State private var language = ""

    var body: some View {
        if let opened {
            SlangSetView(id: opened) { self.opened = nil }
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
                Text("Your Words")
            } footer: {
                Text("Names and terms to listen for, one per line. Or how it sounds = how to write it, like: гітхаб = GitHub").font(.caption).foregroundStyle(.secondary)
            }

            SlangSection(opened: $opened, language: $language)

            Section {
                TextEditor(text: $snippets)
                    .font(.body)
                    .frame(height: 84)
                    .onChange(of: snippets) { text in core.then { text.withCString { tad_set_snippets($0) } } }
                    // One added in the tour, which the text here would otherwise overwrite.
                    .onChange(of: s?.added) { _ in snippets = core.state?.snippets ?? "" }
            } header: {
                Text("Snippets")
            } footer: {
                Text(verbatim: "Say the phrase, and the longer text is typed. One per line; \\n starts a new line, like: my signature = Best regards,\\nOlena").font(.caption).foregroundStyle(.secondary)
            }

            Section {
                TextEditor(text: $rules)
                    .font(.body)
                    .frame(height: 84)
                    .onChange(of: rules) { text in core.then { text.withCString { tad_set_rules($0) } } }
            } header: {
                Text("App Rules")
            } footer: {
                Text(verbatim: "How to type in one program, by its name, like: Telegram = no-period, lowercase. The rules are no-period (no full stop at the end), lowercase (no capital at the start) and no-breaks (spaces instead of line breaks).").font(.caption).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .onAppear {
            words = core.state?.words ?? ""
            snippets = core.state?.snippets ?? ""
            rules = core.state?.rules ?? ""
        }
    }
}
