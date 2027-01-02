// Settings: the user's own text, a section for each kind: words, slang, snippets and rules for programs.

import SwiftUI
import TADCore

/// A word as `bridge` gives it: the entry of the settings, and its parts.
struct AppWord: Decodable, Equatable, Identifiable {
    let entry: String
    let word: String
    // Empty if it's written as it sounds.
    let sounds: String
    var id: String { entry }
    var name: String { sounds.isEmpty ? word : "\(word) · \(sounds)" }
}

/// Places its views in lines, one after another, as words on a page.
struct Flow: Layout {
    var spacing: CGFloat = 8

    /// Each view's own size, so that hundreds of words are measured once.
    func makeCache(subviews: Subviews) -> [CGSize] {
        subviews.map { $0.sizeThatFits(.unspecified) }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout [CGSize]) -> CGSize {
        let width = proposal.width ?? .infinity
        let all = places(width, cache)
        let used = all.map(\.maxX).max() ?? 0
        return CGSize(width: width.isFinite ? width : used, height: all.map(\.maxY).max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout [CGSize]) {
        for (view, r) in zip(subviews, places(bounds.width, cache)) {
            view.place(at: CGPoint(x: bounds.minX + r.minX, y: bounds.minY + r.minY), anchor: .topLeading, proposal: ProposedViewSize(r.size))
        }
    }

    private func places(_ width: CGFloat, _ sizes: [CGSize]) -> [CGRect] {
        var at = CGPoint.zero
        var line: CGFloat = 0
        return sizes.map { size in
            let wide = min(size.width, width)
            if at.x > 0 && at.x + wide > width {
                at = CGPoint(x: 0, y: at.y + line + spacing)
                line = 0
            }
            let r = CGRect(origin: at, size: CGSize(width: wide, height: size.height))
            at.x += wide + spacing
            line = max(line, size.height)
            return r
        }
    }
}

/// Every word with a × to remove it. Drawn anew only when the words change.
struct WordChips: View, Equatable {
    let words: [AppWord]
    let remove: (String) -> Void

    static func == (a: WordChips, b: WordChips) -> Bool { a.words == b.words }

    var body: some View {
        Flow {
            ForEach(words) { w in
                HStack(spacing: 6) {
                    (Text(verbatim: w.word) + Text(verbatim: w.sounds.isEmpty ? "" : " · \(w.sounds)").foregroundColor(.secondary))
                        .lineLimit(1)
                        .help(w.name)
                    Button {
                        remove(w.entry)
                    } label: {
                        Image(systemName: "xmark").font(.system(size: 10, weight: .semibold)).foregroundStyle(.secondary)
                            .frame(width: 18, height: 18)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(tr("Remove {what}", ["what": w.name]))
                }
                .padding(.leading, 12)
                .padding(.trailing, 6)
                .frame(height: 28)
                .background(Capsule().fill(Color.primary.opacity(0.06)))
                .overlay(Capsule().strokeBorder(Color.primary.opacity(0.12)))
            }
        }
    }
}

struct WordsTab: View {
    @EnvironmentObject var core: Core
    // As typed: saved only once it's finished, by Return or Add.
    @State private var word = ""
    @State private var sounds = ""
    // Those removed, each with its place, to be brought back while the section is open.
    @State private var gone: [(at: Int32, entry: String, word: String)] = []
    @FocusState private var typing: Bool

    var body: some View {
        let words = core.state?.words ?? []
        Page {
            if core.state?.permitted == false { PermissionsBlock() }
            Block(title: tr("Your words"), note: tr("Hovirka will listen for these words and write them just like this. “How it sounds” can be left empty.")) {
                HStack(spacing: 8) {
                    TextField(tr("Word or name"), text: $word)
                        .focused($typing)
                        .onSubmit(add)
                    TextField(tr("How it sounds"), text: $sounds)
                        .frame(width: 180)
                        .onSubmit(add)
                    Button(tr("Add"), action: add).buttonStyle(.borderedProminent)
                }
                .textFieldStyle(.roundedBorder)
                .cardRow()
                .onChange(of: word) { new in paste(new) { word = $0 } }
                .onChange(of: sounds) { new in paste(new) { sounds = $0 } }
                if !words.isEmpty {
                    WordChips(words: words, remove: remove).equatable()
                        .padding(.horizontal, 12)
                        .padding(.bottom, 10)
                }
                if let last = gone.last {
                    HStack {
                        Text(verbatim: tr("Removed: {word}", ["word": last.word])).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                        Spacer()
                        Button(tr("Bring back"), action: bringBack).buttonStyle(.link)
                    }
                    .padding(.horizontal, 12)
                    .padding(.bottom, 8)
                }
            }
            .found("Your words")
        }
    }

    func add() {
        if word.withCString({ w in sounds.withCString { s in tad_add_word(w, s) } }) {
            word = ""
            sounds = ""
            core.refresh()
        }
        typing = true
    }

    /// A pasted list is added whole, as a box for one line would run it together.
    func paste(_ text: String, _ set: (String) -> Void) {
        guard text.contains(where: \.isNewline) else { return }
        if text.withCString({ tad_paste_words($0) }) {
            set("")
            core.refresh()
        } else {
            set(text.filter { !$0.isNewline })
        }
    }

    func remove(_ entry: String) {
        let shown = core.state?.words.first { $0.entry == entry }?.word ?? entry
        let at = entry.withCString { tad_remove_word($0) }
        if at >= 0 { gone.append((at, entry, shown)) }
        core.refresh()
    }

    func bringBack() {
        guard let last = gone.popLast() else { return }
        core.then { last.entry.withCString { tad_restore_word($0, last.at) } }
    }
}

/// The ready sets of slang, or the one that is opened in their place.
struct SlangTab: View {
    @EnvironmentObject var core: Core
    // Which set is opened, which the tour can choose too, and the language whose sets are shown.
    @ObservedObject private var tabs = Tabs.shared
    @State private var language = ""

    var body: some View {
        if let opened = tabs.slang {
            SlangSetView(id: opened) { tabs.slang = nil }.id(opened)
        } else {
            Page {
                if core.state?.permitted == false { PermissionsBlock() }
                Group {
                    if core.state?.slang.isEmpty == false {
                        SlangSection(opened: $tabs.slang, language: $language)
                    } else {
                        VStack(alignment: .leading, spacing: 6) {
                            Text(verbatim: tr("Slang")).font(.headline)
                            Text(verbatim: tr("There are no ready sets for your languages yet.")).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                }
                .found("Slang")
            }
        }
    }
}

/// The × at the end of a row.
private struct RemoveButton: View {
    let what: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "xmark").foregroundStyle(.secondary).frame(width: 20, height: 20).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(tr("Remove {what}", ["what": what]))
    }
}

struct SnippetsTab: View {
    @EnvironmentObject var core: Core
    @ObservedObject private var tabs = Tabs.shared
    private enum Field { case phrase, full }
    @FocusState private var focus: Field?

    var body: some View {
        let all = core.state?.snippets ?? []
        Page {
            if core.state?.permitted == false { PermissionsBlock() }
            Block(title: tr("Snippets"), note: tr("Say the phrase, and the longer text is typed.")) {
                ForEach(Array(all.enumerated()), id: \.offset) { _, snippet in
                    HStack(spacing: 12) {
                        Text(verbatim: snippet.phrase).fontWeight(.semibold).frame(width: 130, alignment: .leading)
                        Image(systemName: "arrow.right").foregroundStyle(.secondary).accessibilityHidden(true)
                        Text(verbatim: snippet.text).fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        RemoveButton(what: snippet.phrase) {
                            core.then { snippet.entry.withCString { tad_remove_snippet($0) } }
                        }
                    }
                    .cardRow()
                    Line()
                }
                HStack(spacing: 10) {
                    TextField(tr("When I say"), text: $tabs.phrase, prompt: Text(verbatim: tr("When I say")))
                        .frame(width: 140)
                        .focused($focus, equals: .phrase)
                        .onSubmit {
                            if tabs.full.trimmingCharacters(in: .whitespaces).isEmpty { focus = .full } else { add() }
                        }
                    // Option and Return start a new line in it.
                    TextField(tr("Type this"), text: $tabs.full, prompt: Text(verbatim: tr("type this")), axis: .vertical)
                        .lineLimit(1...4)
                        .focused($focus, equals: .full)
                        .onSubmit(add)
                    Button(tr("Add"), action: add)
                        .disabled(tabs.phrase.trimmingCharacters(in: .whitespaces).isEmpty || tabs.phrase.contains("=")
                            || tabs.full.trimmingCharacters(in: .whitespaces).isEmpty)
                }
                .labelsHidden()
                .textFieldStyle(.roundedBorder)
                .cardRow()
            }
            .found("Snippets")
        }
    }

    func add() {
        if tabs.phrase.withCString({ p in tabs.full.withCString { f in tad_add_snippet(p, f) } }) {
            tabs.phrase = ""
            tabs.full = ""
            focus = .phrase
            core.refresh()
        }
    }
}

struct AppsTab: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor
    @ObservedObject private var tabs = Tabs.shared
    // The list of the open programs, which is nil while they're asked for.
    @State private var choosing = false
    @State private var apps: [String]?
    @State private var search = ""
    // A name is typed instead, until the section is left.
    @State private var byName = false
    @FocusState private var naming: Bool
    @FocusState private var searching: Bool

    var body: some View {
        let all = core.state?.rules ?? []
        Page {
            if core.state?.permitted == false { PermissionsBlock() }
            Block(title: tr("App rules"), note: tr("For a chosen program the text can go without a full stop, without a capital, or in one line.") + "\n" + tr("Choose from the programs that are open: there’s no need to know a file’s name.")) {
                ForEach(Array(all.enumerated()), id: \.offset) { _, app in
                    HStack(spacing: 8) {
                        Text(verbatim: app.name).fontWeight(.semibold).lineLimit(1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        rule(app, 0, tr("No full stop"))
                        rule(app, 1, tr("No capital"))
                        rule(app, 2, tr("In one line"))
                        RemoveButton(what: app.name) {
                            core.then { app.name.withCString { tad_remove_rule($0) } }
                        }
                    }
                    .cardRow()
                    Line()
                }
                if byName {
                    nameRow
                } else {
                    Button(tr("+  Choose a program…"), action: choose)
                        .buttonStyle(.link)
                        .popover(isPresented: $choosing, arrowEdge: .bottom) { programs }
                        .cardRow()
                }
            }
            .found("App rules")
        }
    }

    var nameRow: some View {
        // Programs go by their own names on a Mac.
        let example = "Telegram" // not translated
        return HStack(spacing: 10) {
            TextField(tr("Program"), text: $tabs.program, prompt: Text(verbatim: tr("Program, such as {name}", ["name": example])))
                .labelsHidden()
                .textFieldStyle(.roundedBorder)
                .focused($naming)
                .onSubmit(addByName)
            Button(tr("Add"), action: addByName)
                .disabled(tabs.program.trimmingCharacters(in: .whitespaces).isEmpty || tabs.program.contains("="))
        }
        .cardRow()
    }

    var programs: some View {
        let typed = search.lowercased()
        return VStack(alignment: .leading, spacing: 8) {
            TextField(tr("Search"), text: $search)
                .textFieldStyle(.roundedBorder)
                .focused($searching)
                .onAppear { DispatchQueue.main.async { searching = true } }
            if let apps {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(apps.filter { typed.isEmpty || $0.lowercased().contains(typed) }, id: \.self) { name in
                            Button {
                                choosing = false
                                core.then { _ = name.withCString { tad_add_rule($0) } }
                            } label: {
                                Text(verbatim: name).frame(maxWidth: .infinity, alignment: .leading).frame(height: 24).contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .frame(height: 200)
                Divider()
                Button(tr("Not in the list: type its name")) {
                    choosing = false
                    byName = true
                    DispatchQueue.main.async { naming = true }
                }
                .buttonStyle(.link)
            } else {
                Text(verbatim: tr("Looking…")).foregroundStyle(.secondary)
            }
        }
        .padding(12)
        .frame(width: 280)
    }

    /// Opens the list. Asking the system may take a while.
    func choose() {
        search = ""
        apps = nil
        choosing = true
        DispatchQueue.global(qos: .userInitiated).async {
            let all: [String] = take(tad_open_apps()) ?? []
            DispatchQueue.main.async { apps = all }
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
        .accessibilityLabel("\(app.name): \(label)")
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    func addByName() {
        if tabs.program.withCString({ tad_add_rule($0) }) {
            tabs.program = ""
            naming = true
            core.refresh()
        }
    }
}
