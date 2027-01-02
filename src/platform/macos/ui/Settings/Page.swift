// What the sections of the settings are made of. A row that the search can find is marked with its title as `search`
// has it, which also says what the row's switch or choice is.

import SwiftUI
import TADCore

/// A row to be shown in its section.
struct Found: Equatable {
    let title: String
    // So that an earlier one's time doesn't end this one's.
    let id = UUID()
}

/// A section, which scrolls. It goes to the row that was found.
struct Page<Content: View>: View {
    @ObservedObject private var tabs = Tabs.shared
    @ViewBuilder var content: Content

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 10) { content }
                    .padding(.horizontal, 24)
                    .padding(.vertical, 16)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .onAppear {
                guard let found = tabs.found else { return }
                // Not before the rows are there.
                DispatchQueue.main.async { proxy.scrollTo(found.title, anchor: .center) }
                DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) {
                    if tabs.found == found { tabs.found = nil }
                }
            }
        }
    }
}

/// A heading, a card of rows, and a word about them.
struct Block<Content: View, Trailing: View>: View {
    let title: String
    let note: String
    let trailing: Trailing
    let content: Content

    init(title: String, note: String = "", @ViewBuilder trailing: () -> Trailing, @ViewBuilder content: () -> Content) {
        self.title = title
        self.note = note
        self.trailing = trailing()
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(verbatim: title).font(.headline).accessibilityAddTraits(.isHeader)
                Spacer()
                trailing
            }
            .padding(.top, 4)
            Card { content }
            if !note.isEmpty {
                Text(verbatim: note).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, 4)
            }
        }
    }
}

extension Block where Trailing == EmptyView {
    init(title: String, note: String = "", @ViewBuilder content: () -> Content) {
        self.init(title: title, note: note, trailing: { EmptyView() }, content: content)
    }
}

/// Between the rows of a card.
struct Line: View {
    var body: some View { Divider().padding(.leading, 12) }
}

/// Makes the found row stand out for a while.
struct FoundMark: ViewModifier {
    let title: String
    @ObservedObject private var tabs = Tabs.shared
    @Environment(\.themeColor) private var themeColor

    func body(content: Content) -> some View {
        let on = tabs.found?.title == title
        content
            .background(RoundedRectangle(cornerRadius: 8).fill(on ? themeColor.opacity(0.16) : Color.clear))
            .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(on ? themeColor : Color.clear, lineWidth: 1.5))
            .id(title)
    }
}

extension View {
    func found(_ title: String) -> some View { modifier(FoundMark(title: title)) }

    /// The room a row of a card has around it.
    func cardRow() -> some View {
        padding(.horizontal, 12).padding(.vertical, 8).frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
    }
}

/// A setting's name and what changes it, with a line on what it does.
struct SettingRow: View {
    let title: String
    // Where the row says other than the search does.
    var label = ""
    var note = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 10) {
                Text(verbatim: label.isEmpty ? tr(title) : label).fixedSize(horizontal: false, vertical: true)
                Spacer()
                SettingControl(title: title)
            }
            if !note.isEmpty {
                Text(verbatim: note).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
        .cardRow()
        .found(title)
    }
}

/// The switch or choice of a setting, by its title: the same in its section and among the results of a search.
struct SettingControl: View {
    @EnvironmentObject var core: Core
    let title: String

    /// Whether this setting has one that is simple enough to be among the results. How long texts are kept is chosen only
    /// where it says what that would delete.
    static func has(_ title: String, _ s: AppState?) -> Bool {
        switch title {
        case "Hands-free", "Spoken commands", "Leave out \"um\"", "Show live words while speaking", "Say hello when it starts",
             "Moving icon", "Milestones", "Sounds of dictation", "Start when you sign in", "Microphone", "Rewrite with AI",
             "Wave that moves with your voice", "Language and key beside it", "Size", "Lines", "Background",
             "Language of the windows", "Light or dark",
             "Conversation language", "Remind me to tell the others", "Remove the echo":
            return true
        case "Languages you no longer use": return (s?.unused ?? 0) > 0
        default: return false
        }
    }

    var body: some View {
        let s = core.state
        let look = s?.look
        switch title {
        case "Hands-free": toggle(s?.handsFree ?? false) { tad_set_hands_free($0) }
        case "Spoken commands": toggle(s?.commands ?? false) { tad_set_commands($0) }
        case "Leave out \"um\"": toggle(s?.fillers ?? false) { tad_set_fillers($0) }
        case "Show live words while speaking": toggle(s?.live ?? true) { tad_set_live($0) }
        case "Say hello when it starts": toggle(s?.greet ?? true) { tad_set_greet($0) }
        case "Moving icon": toggle(s?.moving ?? true) { tad_set_moving($0) }
        case "Milestones": toggle(s?.milestones ?? true) { tad_set_milestones($0) }
        case "Start when you sign in": toggle(s?.autostart ?? false) { _ = tad_set_autostart($0) }
        case "Rewrite with AI": toggle(s?.cloud ?? false) { tad_set_cloud($0) }
        case "Wave that moves with your voice": toggle(look?.wave ?? true) { core.setLook("wave", $0 ? "1" : "0") }
        case "Language and key beside it": toggle(look?.tags ?? true) { core.setLook("tags", $0 ? "1" : "0") }
        case "Sounds of dictation":
            choice([tr("Off"), tr("Drops"), tr("Gentle"), tr("Wood")], s?.sounds ?? 0) { i in core.then { tad_set_sounds(Int32(i)) } }
        case "Size":
            choice(["S", "M", "L", "XL"], look?.size ?? 0) { i in core.setLook("size", "\(i)") } // not translated
        case "Lines":
            choice(["1", "2", "3"], (look?.lines ?? 1) - 1) { i in core.setLook("lines", "\(i + 1)") }
        case "Background":
            choice([tr("Soft"), tr("Solid")], look?.solid == true ? 1 : 0) { i in core.setLook("solid", "\(i)") }
        case "Light or dark":
            choice([tr("As the system"), tr("Light"), tr("Dark")], look?.windows ?? 0) { i in core.setLook("windows", ["", "light", "dark"][i]) }
        case "Language of the windows":
            // Empty while the system's is taken.
            let codes = ["", "en", "uk"]
            // Each language by its own name, so that it's found from the other one.
            let names = [
                tr("As the system"),
                "English", // not translated
                "Українська", // not translated
            ]
            choice(names, codes.firstIndex(of: s?.uiChosen ?? "") ?? 0) { i in core.then { codes[i].withCString { tad_set_ui($0) } } }
        case "Microphone": MicrophonePicker().labelsHidden().frame(width: 240)
        case "Conversation language": TalkLanguagePicker()
        case "Remind me to tell the others": toggle(s?.talkRemind ?? true) { tad_set_talk_remind($0) }
        case "Remove the echo": toggle(s?.talkEcho ?? true) { tad_set_talk_echo($0) }
        case "Keep the texts":
            Picker(tr(title), selection: Binding(get: { s?.talkKeep ?? 0 }, set: { i in core.then { tad_set_talk_keep(Int32(i)) } })) {
                Text(verbatim: tr("Until I delete them")).tag(0)
                Text(verbatim: tr("30 days")).tag(1)
                Text(verbatim: tr("Until Hovirka quits")).tag(2)
            }
            .pickerStyle(.menu)
            .labelsHidden()
            .frame(width: 220)
        case "Languages you no longer use":
            if let n = s?.unused, n > 0 {
                Button(tr(n == 1 ? "Delete {count} download" : "Delete {count} downloads", ["count": "\(n)"])) { core.then { tad_delete_unused() } }
            }
        default: EmptyView()
        }
    }

    private func toggle(_ on: Bool, _ set: @escaping (Bool) -> Void) -> some View {
        Toggle(tr(title), isOn: Binding(get: { on }, set: { new in core.then { set(new) } }))
            .labelsHidden()
            .toggleStyle(.switch)
    }

    private func choice(_ options: [String], _ chosen: Int, _ pick: @escaping (Int) -> Void) -> some View {
        Segments(label: tr(title), options: options, chosen: chosen, pick: pick).fixedSize()
    }
}
