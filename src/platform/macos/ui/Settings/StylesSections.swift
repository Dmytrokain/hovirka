// Settings: the user's own styles.

import SwiftUI
import TADCore

/// A style as it's being written.
struct StyleDraft: Identifiable {
    let id: Int
    var name: String
    var how: String

    /// As they are saved: one line each, and no "=" in a name, which parts it from the rest.
    var savedName: String { oneLine(name.replacingOccurrences(of: "=", with: " ")) }
    var savedHow: String { oneLine(how) }

    private func oneLine(_ text: String) -> String {
        text.components(separatedBy: .newlines).joined(separator: " ").trimmingCharacters(in: .whitespaces)
    }
}

struct StylesSections: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor
    @State private var drafts: [StyleDraft] = []
    @State private var chosen: Int?
    @State private var last = 0
    @State private var loaded = false

    var body: some View {
        Block(title: tr("Your styles")) {
            ForEach(drafts) { d in
                row(d).cardRow()
                Line()
            }
            Button(tr("+  Add a style"), action: add).buttonStyle(.link).cardRow()
        }
        .found("Your styles")
        .onAppear(perform: load)
        if chosen == nil { hint }
        if let d = drafts.first(where: { $0.id == chosen }) {
            editor(d)
        }
    }

    var hint: some View {
        Text(verbatim: tr("Say the name of a style after “Hovirka”. Works in every language: name it the way you’d say it.")).font(.caption).foregroundStyle(.secondary)
    }

    func row(_ d: StyleDraft) -> some View {
        Button {
            chosen = d.id
        } label: {
            HStack(spacing: 12) {
                Text(verbatim: d.name.isEmpty ? tr("New style") : d.name).fontWeight(.semibold)
                    .foregroundStyle(d.id == chosen ? themeColor : Color.primary)
                    .lineLimit(1)
                Spacer()
                Text(verbatim: d.how).foregroundStyle(.secondary).lineLimit(1)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(d.id == chosen ? .isSelected : [])
    }

    func editor(_ d: StyleDraft) -> some View {
        // An answer about another style, or about this one before it was changed, isn't shown.
        var trial = core.state?.trial
        if trial?.name != d.savedName || trial?.how != d.savedHow { trial = nil }
        let answered = trial?.busy == false ? trial : nil
        let busy = trial?.busy == true
        // Nothing to complain of before anything is typed.
        let untouched = d.name.isEmpty && d.how.isEmpty
        let problem = untouched ? "" : styleError(d)
        return VStack(alignment: .leading, spacing: 6) {
            Card {
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text(verbatim: tr("When I say")).frame(width: 90, alignment: .leading)
                        TextField(tr("When I say"), text: field(\.name))
                            .labelsHidden()
                            .textFieldStyle(.roundedBorder)
                    }
                    HStack(alignment: .top) {
                        Text(verbatim: tr("Write it")).frame(width: 90, alignment: .leading)
                        TextEditor(text: field(\.how))
                            .font(.body)
                            .frame(height: 56)
                            .accessibilityLabel(tr("Write it"))
                    }
                    if !problem.isEmpty {
                        Text(verbatim: problem).font(.caption).foregroundStyle(.red)
                    }
                    HStack {
                        Button(tr("Remove"), action: remove).buttonStyle(.link)
                        Spacer()
                        if busy { ProgressView().controlSize(.small) }
                        Button(tr("Try it")) {
                            let (name, how) = (d.savedName, d.savedHow)
                            core.then { name.withCString { n in how.withCString { h in tad_try_style(n, h) } } }
                        }
                        .buttonStyle(.borderedProminent)
                        .disabled(untouched || !problem.isEmpty || busy)
                    }
                    if let answered { result(answered) }
                }
                .padding(12)
            }
            hint
        }
    }

    /// The sample, what was asked, and the answer or why there is none.
    func result(_ t: Trial) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            (Text(verbatim: t.said + " ").foregroundColor(StageColor.text) + Text(verbatim: "Hovirka, " + t.name).foregroundColor(StageColor.wave)) // not translated
                .fontWeight(.semibold)
                .fixedSize(horizontal: false, vertical: true)
            Text(verbatim: t.error.isEmpty ? t.answer : t.error)
                .foregroundStyle(t.error.isEmpty ? StageColor.ink : Color.red)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 8).fill(StageColor.text))
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 9).fill(StageColor.night))
    }

    func styleError(_ d: StyleDraft) -> String {
        let text = d.name.withCString { n in d.how.withCString { h in tad_style_error(n, h) } }
        guard let text else { return "" }
        defer { tad_free(text) }
        return String(cString: text)
    }

    /// A binding to the chosen style, which saves what is typed.
    func field(_ path: WritableKeyPath<StyleDraft, String>) -> Binding<String> {
        Binding(
            get: { drafts.first(where: { $0.id == chosen })?[keyPath: path] ?? "" },
            set: { value in
                guard let i = drafts.firstIndex(where: { $0.id == chosen }) else { return }
                drafts[i][keyPath: path] = value
                save()
            }
        )
    }

    /// Once: a section's `onAppear` can run again for a new row, and what is being written isn't all saved.
    func load() {
        if loaded || core.state == nil { return }
        loaded = true
        drafts = (core.state?.styles ?? []).enumerated().map { StyleDraft(id: $0.offset, name: $0.element.name, how: $0.element.how) }
        last = drafts.count
        chosen = nil
    }

    func add() {
        last += 1
        drafts.append(StyleDraft(id: last, name: "", how: ""))
        chosen = last
    }

    func remove() {
        drafts.removeAll { $0.id == chosen }
        chosen = nil
        save()
    }

    func save() {
        let lines = drafts.filter { !$0.savedName.isEmpty || !$0.savedHow.isEmpty }.map { "\($0.savedName) = \($0.savedHow)" }
        let text = lines.joined(separator: "\n")
        core.then { text.withCString { tad_set_styles($0) } }
    }
}
