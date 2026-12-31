// Settings: the ready sets of slang, and one of them opened.

import SwiftUI
import TADCore

/// A set as the list shows it.
struct SlangSet: Decodable, Equatable, Identifiable {
    let id: String
    let name: String
    let lang: String
    // What the stage plays for it.
    let demo: Int
    let langName: String
    let on: Bool
    let few: String
    let own: Int
    let missing: Int
}

/// A set with its words.
struct SlangPage: Decodable {
    struct Part: Decodable {
        let text: String
        let slang: Bool
    }

    struct Own: Decodable, Identifiable {
        let entry: String
        let cases: Bool
        var id: String { entry }
    }

    struct Word: Decodable, Identifiable {
        let word: String
        // As it's written now, and the other way, if there is one.
        let shown: String
        let other: String
        let meaning: String
        let on: Bool
        var id: String { word }
    }

    let example: [Part]
    // How a borrowed word is written, both ways; empty if the set has none.
    let ways: [String]
    let latin: Bool
    let own: [Own]
    let words: [Word]
}

/// The sets of the user's languages.
struct SlangSection: View {
    @EnvironmentObject var core: Core
    @Binding var opened: String?
    @Binding var language: String

    var body: some View {
        let all = core.state?.slang ?? []
        let codes = all.reduce(into: [String]()) { if !$0.contains($1.lang) { $0.append($1.lang) } }
        let chosen = codes.firstIndex(of: language) ?? 0
        let sets = all.filter { codes.indices.contains(chosen) && $0.lang == codes[chosen] }
        let names = codes.map { code in all.first { $0.lang == code }?.langName ?? code }
        if !sets.isEmpty {
            Section {
                ForEach(sets) { set in row(set) }
            } header: {
                HStack {
                    Text(verbatim: tr("Slang"))
                    Spacer()
                    if names.count > 1 {
                        Segments(label: tr("Language of the slang"), options: names, chosen: chosen) { language = codes[$0] }
                    }
                }
            } footer: {
                Text(sets.filter(\.on).count > 2
                    ? tr("The app listens closely for only about 60 words, yours first. One or two sets at a time work best.")
                    : tr("Ready lists for the way you talk. Open one to see its words, to leave some out or to add yours."))
                    .font(.caption).foregroundStyle(.secondary)
            }
        }
    }

    func row(_ set: SlangSet) -> some View {
        HStack(spacing: 12) {
            Button {
                opened = set.id
            } label: {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(verbatim: tr(set.name)).fontWeight(.semibold)
                        Text(verbatim: set.few).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer()
                    Image(systemName: "chevron.right").foregroundStyle(.secondary)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(tr("{set}: see its words", ["set": tr(set.name)]))
            Toggle(tr("Use {set}", ["set": tr(set.name)]), isOn: Binding(
                get: { set.on },
                set: { on in core.then { set.id.withCString { tad_slang_switch($0, on) } } }
            ))
            .labelsHidden()
            .toggleStyle(.switch)
        }
    }
}

/// One set, in place of the tab.
struct SlangSetView: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor
    let id: String
    let back: () -> Void
    @State private var page: SlangPage?
    @State private var typed = ""

    var body: some View {
        let set = core.state?.slang.first { $0.id == id }
        VStack(alignment: .leading, spacing: 10) {
            Button(action: back) { Label(tr("Words"), systemImage: "chevron.left") }.buttonStyle(.link)
            HStack {
                VStack(alignment: .leading, spacing: 1) {
                    Text(verbatim: tr(set?.name ?? "")).font(.system(size: 20, weight: .bold))
                    Text(verbatim: about(set)).font(.callout).foregroundStyle(.secondary)
                }
                Spacer()
                Toggle(tr("Use this set"), isOn: Binding(
                    get: { set?.on ?? false },
                    set: { on in change { tad_slang_switch($0, on) } }
                ))
                .labelsHidden()
                .toggleStyle(.switch)
            }
            if let page { content(page) }
            Spacer(minLength: 0)
        }
        .padding(20)
        .onAppear(perform: load)
    }

    @ViewBuilder
    func content(_ page: SlangPage) -> some View {
        page.example.reduce(Text(verbatim: "")) { $0 + Text(verbatim: $1.text).foregroundColor($1.slang ? StageColor.wave : StageColor.text) }
            .fontWeight(.semibold)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 16)
            .padding(.vertical, 13)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 9).fill(StageColor.night))
        if page.ways.count == 2 {
            Card {
                HStack {
                    Text(verbatim: tr("Borrowed words"))
                    Spacer()
                    Segments(label: tr("How to write borrowed words"), options: page.ways, chosen: page.latin ? 1 : 0) { way in
                        change { tad_slang_latin($0, way == 1) }
                    }
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
            }
        }
        HStack {
            TextField(tr("Find or add a word"), text: $typed)
                .textFieldStyle(.roundedBorder)
                .onSubmit(add)
            if canAdd { Button(tr("Add"), action: add).buttonStyle(.borderedProminent) }
        }
        Card {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    let own = page.own.filter { found([$0.entry]) }
                    let words = page.words.filter { found([$0.shown, $0.other, $0.meaning]) }
                    ForEach(own) { ownRow($0) }
                    ForEach(words) { wordRow($0) }
                    if own.isEmpty && words.isEmpty {
                        Text(verbatim: tr("Not in this set yet. Press Add, or write how it sounds = how to write it."))
                            .foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.vertical, 10)
                    }
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 4)
            }
        }
        HStack {
            Text(verbatim: page.own.isEmpty ? tr("Other forms of a word come with it. Add your own, too.") : tr("What you add works while this set is on."))
                .font(.caption).foregroundStyle(.secondary)
            Spacer()
            if page.words.contains(where: { !$0.on }) {
                Button(tr("Turn all on")) { change { tad_slang_all_back($0) } }.buttonStyle(.link)
            }
        }
    }

    func ownRow(_ own: SlangPage.Own) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "person").foregroundStyle(themeColor).frame(width: 18)
            Text(verbatim: own.entry).fontWeight(.semibold).lineLimit(1).frame(width: 160, alignment: .leading)
            Text(verbatim: own.cases ? tr("Yours, with its cases") : tr("Yours")).font(.callout).foregroundStyle(.secondary)
            Spacer()
            Button {
                own.entry.withCString { e in change { tad_slang_remove($0, e) } }
            } label: {
                Image(systemName: "minus.circle.fill").foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(tr("Remove {what}", ["what": own.entry]))
        }
        .frame(minHeight: 34)
    }

    func wordRow(_ w: SlangPage.Word) -> some View {
        Toggle(isOn: Binding(
            get: { w.on },
            set: { on in w.word.withCString { word in change { tad_slang_leave_out($0, word, !on) } } }
        )) {
            HStack(spacing: 10) {
                Text(verbatim: w.shown).fontWeight(.semibold).foregroundStyle(w.on ? Color.primary : Color.secondary)
                    .lineLimit(1).frame(width: 160, alignment: .leading)
                Text(verbatim: w.meaning).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                Spacer()
            }
            .padding(.leading, 4)
        }
        .toggleStyle(.checkbox)
        .frame(minHeight: 34)
    }

    func about(_ set: SlangSet?) -> String {
        guard let set else { return "" }
        var out = set.langName
        if set.own > 0 { out += " · " + tr("{count} of yours", ["count": "\(set.own)"]) }
        if set.missing > 0 { out += " · " + tr("{count} left out", ["count": "\(set.missing)"]) }
        return out
    }

    func found(_ parts: [String]) -> Bool {
        let find = typed.trimmingCharacters(in: .whitespaces).lowercased()
        return find.isEmpty || parts.contains { $0.lowercased().contains(find) }
    }

    var canAdd: Bool {
        id.withCString { i in typed.withCString { tad_slang_can_add(i, $0) } }
    }

    func add() {
        guard canAdd else { return }
        typed.withCString { t in change { tad_slang_add($0, t) } }
        typed = ""
    }

    func load() {
        page = id.withCString { take(tad_slang_set($0)) }
    }

    /// Changes this set, and reads it again.
    func change(_ f: (UnsafePointer<CChar>) -> Void) {
        core.then { id.withCString { f($0) } }
        load()
    }
}
