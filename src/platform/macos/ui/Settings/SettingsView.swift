// The settings window: the menu at the side, and beside it the chosen section.

import AppKit
import SwiftUI

/// The sections, each by the name `search` and `features::Feature::section` give it.
enum SettingsTab: String, CaseIterable {
    case languages, dictation, words, slang, snippets, apps, ai, look, help // not translated

    var title: String {
        switch self {
        case .languages: return tr("Languages")
        case .dictation: return tr("Dictation")
        case .words: return tr("Words")
        case .slang: return tr("Slang")
        case .snippets: return tr("Snippets")
        case .apps: return tr("Apps")
        case .ai: return tr("AI")
        case .look: return tr("Look")
        case .help: return tr("Help")
        }
    }

    /// The heading above the group of the menu that begins with this one.
    var group: String? {
        switch self {
        case .words: return tr("MY TEXT")
        case .ai: return tr("MORE")
        default: return nil
        }
    }

    // not translated: the names of the system's pictures
    var symbol: String {
        switch self {
        case .languages: return "globe"
        case .dictation: return "mic"
        case .words: return "textformat"
        case .slang: return "bubble.left"
        case .snippets: return "text.alignleft"
        case .apps: return "macwindow"
        case .ai: return "sparkles"
        case .look: return "circle.lefthalf.filled"
        case .help: return "questionmark.circle"
        }
    }

    init?(name: String) {
        self.init(rawValue: name)
    }
}

/// Where the settings are, which "What's new" and the tour can choose. Here, as the views are made anew in another
/// language, and what is typed is to stay.
@MainActor
final class Tabs: ObservableObject {
    static let shared = Tabs()
    @Published var tab = SettingsTab.languages
    // The set of slang that is opened in its section.
    @Published var slang: String?
    @Published var query = ""
    @Published var found: Found?
    // A new snippet and a new program, as typed.
    @Published var phrase = ""
    @Published var full = ""
    @Published var program = ""

    var searching: Bool { !query.trimmingCharacters(in: .whitespaces).isEmpty }

    /// To a section from its start: an opened set of slang is closed, and a search is over.
    func go(_ to: SettingsTab, slang set: String? = nil) {
        tab = to
        slang = set
        found = nil
        query = ""
    }
}

/// The permissions, which are in Dictation, and in every section while one is missing.
struct PermissionsBlock: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let all = core.state?.permissions ?? []
        Block(title: tr("Permissions")) {
            ForEach(all) { p in
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(p.name)
                        Text(p.why).font(.caption).foregroundStyle(.secondary)
                    }
                    Spacer()
                    PermissionButton(p: p)
                }
                .cardRow()
                if p.id != all.last?.id { Line() }
            }
        }
        .found("Permissions")
    }
}

/// Lets the arrows choose, with no ring around the menu: the chosen section shows well enough where one is. Before
/// macOS 14 the ring can't be left out, so there the arrows are.
private struct Arrows: ViewModifier {
    let focused: FocusState<Bool>.Binding
    let move: (MoveCommandDirection) -> Void

    func body(content: Content) -> some View {
        if #available(macOS 14, *) {
            content.focusable().focusEffectDisabled().focused(focused).onMoveCommand(perform: move)
        } else {
            content
        }
    }
}

/// The sections, one under another, with the search above them. The arrows choose the next one.
struct SideMenu: View {
    @ObservedObject private var tabs = Tabs.shared
    @ObservedObject private var core = Core.shared
    @Environment(\.themeColor) private var themeColor
    @FocusState private var finding: Bool
    @FocusState private var inMenu: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            searchBox
            VStack(alignment: .leading, spacing: 2) {
                ForEach(SettingsTab.allCases, id: \.self) { t in
                    if let group = t.group {
                        Text(verbatim: group).font(.system(size: 11, weight: .semibold)).foregroundStyle(.secondary)
                            .padding(.horizontal, 10).padding(.top, 10).padding(.bottom, 2)
                    }
                    item(t)
                }
            }
            .modifier(Arrows(focused: $inMenu, move: move))
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 12)
        .frame(width: 210)
        .frame(maxHeight: .infinity)
        .background(Color(nsColor: .controlBackgroundColor))
        .background(shortcuts)
    }

    var searchBox: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary).accessibilityHidden(true)
            TextField(tr("Find"), text: $tabs.query)
                .textFieldStyle(.plain)
                .focused($finding)
                .onExitCommand { tabs.query = "" }
        }
        .padding(.horizontal, 10)
        .frame(height: 30)
        .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: .textBackgroundColor)))
        .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(tabs.query.isEmpty ? Color.primary.opacity(0.12) : themeColor))
        .padding(.bottom, 6)
    }

    /// ⌘F goes to the search, and Esc empties it, unless a key is being chosen, which Esc is about then.
    var shortcuts: some View {
        ZStack {
            Button(tr("Find")) { finding = true }.keyboardShortcut("f", modifiers: .command)
            if !tabs.query.isEmpty && core.state?.recording == nil {
                Button(tr("Cancel")) { tabs.query = "" }.keyboardShortcut(.cancelAction)
            }
        }
        .opacity(0)
        .frame(width: 0, height: 0)
        .accessibilityHidden(true)
    }

    func item(_ t: SettingsTab) -> some View {
        let on = tabs.tab == t && !tabs.searching
        return Button {
            tabs.go(t)
            // So that the arrows work right after a click.
            inMenu = true
        } label: {
            HStack(spacing: 10) {
                Image(systemName: t.symbol).frame(width: 16).accessibilityHidden(true)
                Text(verbatim: t.title).fontWeight(on ? .semibold : .regular)
                Spacer(minLength: 0)
            }
            .foregroundStyle(on ? Color.white : Color.primary)
            .padding(.horizontal, 10)
            .frame(height: 30)
            .background(RoundedRectangle(cornerRadius: 6).fill(on ? themeColor : Color.clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    func move(_ direction: MoveCommandDirection) {
        let all = SettingsTab.allCases
        guard direction == .up || direction == .down, let i = all.firstIndex(of: tabs.tab) else { return }
        tabs.go(all[(i + (direction == .down ? 1 : all.count - 1)) % all.count])
    }
}

struct SettingsView: View {
    @ObservedObject private var tabs = Tabs.shared

    var body: some View {
        HStack(spacing: 0) {
            SideMenu()
            Divider()
            Group {
                if tabs.searching {
                    SearchResults()
                } else {
                    switch tabs.tab {
                    case .languages: LanguagesTab()
                    case .dictation: DictationTab()
                    case .words: WordsTab()
                    case .slang: SlangTab()
                    case .snippets: SnippetsTab()
                    case .apps: AppsTab()
                    case .ai: AITab()
                    case .look: LookTab()
                    case .help: HelpTab()
                    }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        // The window keeps the width; the height is the user's.
        .frame(minWidth: 860, maxWidth: .infinity, minHeight: 560, maxHeight: .infinity)
    }
}
