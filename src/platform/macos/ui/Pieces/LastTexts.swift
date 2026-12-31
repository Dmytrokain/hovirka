// The last texts in the panel. They are in memory only, here as in the app.

import AppKit
import SwiftUI
import TADCore

/// An entry that a correction suggests for the user's words.
private struct Suggestion: Decodable {
    let entry: String
    // It's among the words already.
    let known: Bool
    // Its other cases that aren't.
    let cases: [String]
}

/// Each to be copied; in the newest a word can be corrected, and remembered.
struct LastTexts: View {
    @EnvironmentObject var core: Core
    /// The newest first; never empty.
    let texts: [String]

    /// The newest as the user corrects it. Gone once another text is the newest.
    private struct Fix {
        let of: String
        var now: String
    }

    /// Which was copied, and what it said then.
    private struct Copied: Equatable {
        let index: Int
        let text: String
    }

    @State private var fix: Fix?
    @State private var copied: Copied?
    @FocusState private var typing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Card {
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text(verbatim: tr("LAST TEXTS")).font(.caption2.weight(.semibold)).foregroundStyle(.secondary)
                        Spacer()
                        // Said here, so that no text moves.
                        if let c = copied, c.index < texts.count, c.text == current(c.index) {
                            Text(verbatim: tr("Copied")).font(.caption).foregroundStyle(Color.ready)
                        }
                    }
                    ForEach(Array(texts.indices), id: \.self) { i in
                        if i > 0 { Divider() }
                        row(i)
                        if i == 0 { correction }
                    }
                }
                .padding(12)
            }
            Text(verbatim: tr("The texts are gone when you quit Hovirka. They are never saved to disk."))
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
    }

    private var editing: Bool { fix?.of == texts.first }

    private func current(_ i: Int) -> String {
        if i == 0, let fix, editing { return fix.now }
        return texts[i]
    }

    @ViewBuilder private func row(_ i: Int) -> some View {
        let text = current(i)
        let done = copied == Copied(index: i, text: text)
        let name = done ? tr("Copied") : tr("Copy this text")
        HStack(alignment: .top, spacing: 8) {
            if i == 0 && editing {
                TextEditor(text: Binding(get: { current(0) }, set: { fix = Fix(of: texts[0], now: $0) }))
                    .font(.body)
                    .frame(height: 64)
                    .focused($typing)
                    // Not before the box is there.
                    .onAppear { DispatchQueue.main.async { typing = true } }
            } else {
                // An empty line would take one of the lines shown.
                Text(verbatim: text.split(whereSeparator: \.isNewline).filter { !$0.allSatisfy(\.isWhitespace) }.joined(separator: "\n"))
                    .lineLimit(i == 0 ? 2 : 1)
                    .foregroundStyle(i == 0 ? Color.primary : Color.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            Button {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(text, forType: .string)
                copied = Copied(index: i, text: text)
            } label: {
                Image(systemName: done ? "checkmark" : "doc.on.doc")
                    .foregroundStyle(done ? Color.ready : Color.primary)
                    .frame(width: 22, height: 20)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.borderless)
            .help(name)
            .accessibilityLabel(name)
        }
    }

    /// Under the newest: the way to correct it, or what the correction suggests.
    @ViewBuilder private var correction: some View {
        if editing {
            let found = suggestions(texts[0], current(0))
            if found.isEmpty {
                Text(verbatim: tr("Correct a word here, and it can be remembered."))
                    .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            ForEach(found, id: \.entry) { s in
                Text(verbatim: tr("Remember: {entry}", ["entry": s.entry])).fixedSize(horizontal: false, vertical: true)
                HStack {
                    if s.known {
                        Text(verbatim: tr("In your words")).font(.callout).foregroundStyle(.secondary)
                    } else {
                        Button(tr("Remember")) { add([s.entry]) }
                    }
                    if !s.cases.isEmpty {
                        Button(tr("Add other cases")) { add(s.cases) }.help(s.cases.joined(separator: "\n"))
                    }
                }
                .controlSize(.small)
            }
        } else {
            Button(tr("Fix a word")) { fix = Fix(of: texts[0], now: texts[0]) }.buttonStyle(.link)
        }
    }

    private func suggestions(_ typed: String, _ corrected: String) -> [Suggestion] {
        typed.withCString { a in
            corrected.withCString { b in
                let found: [Suggestion]? = take(tad_suggest(a, b))
                return found ?? []
            }
        }
    }

    // Nothing is added without a click.
    private func add(_ entries: [String]) {
        core.then { entries.joined(separator: "\n").withCString { tad_add_words($0) } }
    }
}
