// The settings window and its tabs.

import AppKit
import SwiftUI

enum SettingsTab: CaseIterable {
    case languages, dictation, words, ai, look, help

    var title: String {
        switch self {
        case .languages: return tr("Languages")
        case .dictation: return tr("Dictation")
        case .words: return tr("Words")
        case .ai: return tr("AI")
        case .look: return tr("Look")
        case .help: return tr("Help")
        }
    }

    /// As `features::Feature::tab` names it.
    init?(name: String) {
        switch name {
        case "languages": self = .languages
        case "dictation": self = .dictation
        case "words": self = .words
        case "ai": self = .ai
        case "look": self = .look
        default: return nil
        }
    }
}

/// The tab of the settings, which "What's new" and the tour can choose.
@MainActor
final class Tabs: ObservableObject {
    static let shared = Tabs()
    @Published var tab = SettingsTab.languages
    // The set of slang that is opened on the Words tab.
    @Published var slang: String?
}

struct TabBar: View {
    @ObservedObject var tabs: Tabs
    @Environment(\.themeColor) private var themeColor

    var body: some View {
        HStack(spacing: 6) {
            ForEach(SettingsTab.allCases, id: \.self) { t in
                let on = tabs.tab == t
                Button {
                    tabs.tab = t
                    tabs.slang = nil
                } label: {
                    Text(verbatim: t.title).fontWeight(on ? .semibold : .regular).foregroundStyle(on ? Color.primary : Color.secondary)
                        .padding(.bottom, 7)
                        .overlay(alignment: .bottom) { Rectangle().fill(on ? themeColor : Color.clear).frame(height: 2) }
                        .padding(.horizontal, 8)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
            Spacer()
        }
        .padding(.horizontal, 20)
        .padding(.top, 10)
    }
}

/// The permissions, which are in Dictation, and on every tab while one is missing.
struct PermissionsSection: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Section(tr("Permissions")) {
            ForEach(core.state?.permissions ?? []) { p in
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(p.name)
                        Text(p.why).font(.caption).foregroundStyle(.secondary)
                    }
                    Spacer()
                    PermissionButton(p: p)
                }
            }
        }
    }
}

struct SettingsView: View {
    @ObservedObject private var tabs = Tabs.shared

    var body: some View {
        VStack(spacing: 0) {
            TabBar(tabs: tabs)
            Divider()
            Group {
                switch tabs.tab {
                case .languages: LanguagesTab()
                case .dictation: DictationTab()
                case .words: WordsTab()
                case .ai: AITab()
                case .look: LookTab()
                case .help: HelpTab()
                }
            }
            .frame(maxHeight: .infinity)
        }
        // As tall as the Look tab likes, on a screen that has the room.
        .frame(width: 560, height: min(760, (NSScreen.main?.visibleFrame.height ?? 800) - 60))
    }
}
