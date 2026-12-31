// What the search of the settings found, in place of the section.

import SwiftUI
import TADCore

/// A setting that was found, as `bridge` gives it: its title in English, its section, and the heading there.
private struct Hit: Decodable {
    let title: String
    let tab: String
    let part: String
}

/// Every setting with these words, where it is, and its switch or choice if it's simple.
struct SearchResults: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor
    @ObservedObject private var tabs = Tabs.shared

    var body: some View {
        let hits: [Hit] = tabs.query.withCString { typed -> [Hit]? in take(tad_find(typed)) } ?? []
        Page {
            Block(title: tr("Found: {n}", ["n": "\(hits.count)"]), note: hits.isEmpty ? "" : tr("Simple switches and choices work right here.")) {
                if hits.isEmpty {
                    Text(verbatim: tr("Nothing by these words. Try another one.")).foregroundStyle(.secondary).cardRow()
                }
                ForEach(hits, id: \.title) { hit in
                    result(hit)
                    if hit.title != hits.last?.title { Line() }
                }
            }
        }
    }

    private func result(_ hit: Hit) -> some View {
        let section = SettingsTab(name: hit.tab)
        var path = section?.title ?? ""
        if !hit.part.isEmpty && tr(hit.part) != path { path += " → " + tr(hit.part) }
        let simple = SettingControl.has(hit.title, core.state)
        return HStack(spacing: 14) {
            Button {
                open(hit)
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    marked(tr(hit.title)).fixedSize(horizontal: false, vertical: true)
                    Text(verbatim: path).font(.caption).foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if simple {
                SettingControl(title: hit.title)
            } else {
                Button(tr("Open")) { open(hit) }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .frame(minHeight: 56)
    }

    private func open(_ hit: Hit) {
        guard let section = SettingsTab(name: hit.tab) else { return }
        tabs.go(section)
        tabs.found = Found(title: hit.title)
    }

    /// The title with what was typed of it in color.
    private func marked(_ title: String) -> Text {
        // Letter by letter, so that the places are those of the title itself.
        let small = { (text: String) in text.map { $0.lowercased() } }
        let letters = small(title)
        var on = [Bool](repeating: false, count: letters.count)
        for word in tabs.query.split(whereSeparator: \.isWhitespace).map({ small(String($0)) }) where word.count <= letters.count {
            if let at = (0...(letters.count - word.count)).first(where: { Array(letters[$0..<($0 + word.count)]) == word }) {
                for i in at..<(at + word.count) { on[i] = true }
            }
        }
        return title.enumerated().reduce(Text(verbatim: "")) { (out: Text, letter) -> Text in
            let part = Text(verbatim: String(letter.element))
            return out + (on[letter.offset] ? part.bold().foregroundColor(themeColor) : part)
        }
    }
}
