// The tour.

import AppKit
import SwiftUI
import TADCore

struct TourView: View {
    @EnvironmentObject var core: Core
    @ObservedObject private var player = StagePlayer.tour
    let close: () -> Void
    @Environment(\.themeColor) private var themeColor
    @State private var phrase = ""
    @State private var full = ""
    // What "Add" added last, so that it isn't added twice.
    @State private var added = ""
    @State private var callIt = Draft()

    private let titles = ["Hold, speak, let go", "Or keep your hands free", "Say the line breaks too", "Teach it your words", "Rewrite with AI"]

    var body: some View {
        let s = core.state
        let step = player.step
        VStack(spacing: 0) {
            StageBoard(player: player, keyName: stageKey(s)) {
                if step < 2 {
                    HStack(spacing: 8) {
                        StageKey(name: stageKey(s), lit: player.picture?.lit ?? false) { down in player.press(down) }
                        Text(verbatim: player.picture?.hint ?? "")
                            .font(.system(size: 13, weight: .medium))
                            .foregroundStyle(StageColor.pale)
                            .frame(width: 190, alignment: .leading)
                    }
                } else {
                    Chips(player: player, chips: chips(step))
                }
            }
            VStack(spacing: 14) {
                VStack(spacing: 8) {
                    Text(titles[min(max(step, 0), 4)]).font(.system(size: 20, weight: .bold))
                    Text(verbatim: subtitle(step, s)).foregroundStyle(.secondary).multilineTextAlignment(.center)
                        .frame(maxWidth: 380)
                        .fixedSize(horizontal: false, vertical: true)
                }
                card(step, s)
                Spacer(minLength: 0)
                footer(step)
            }
            .padding(24)
            .frame(height: 330)
        }
        .frame(width: 560)
        // What is switched or chosen here, or in the settings, is played.
        .onChange(of: s?.commands) { _ in
            if player.step == 2 { player.play(player.picture?.demo == 4 ? 4 : 2) }
        }
        .onChange(of: s?.fillers) { _ in
            if player.step == 2 { player.play(3) }
        }
        .onChange(of: s?.name) { _ in replay() }
        .onChange(of: s?.service) { _ in replay() }
        .onChange(of: phrase) { text in
            player.say = text
            if player.step == 3 { player.play(7) }
        }
        .onChange(of: full) { text in
            player.types = text
            if player.step == 3 { player.play(7) }
        }
        // The release of a held key goes elsewhere with the focus.
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResignKeyNotification)) { _ in player.press(false) }
    }

    func replay() {
        if player.step == 4, let demo = player.picture?.demo { player.play(demo) }
    }

    func chips(_ step: Int) -> [Chip] {
        switch step {
        case 2: return [Chip(id: 2, label: "New line"), Chip(id: 3, label: "Um"), Chip(id: 4, label: "Undo that")]
        case 3: return [Chip(id: 5, label: "A name"), Chip(id: 6, label: "A snippet"), Chip(id: 7, label: "Yours")]
        default: return [Chip(id: 8, label: "Friendlier"), Chip(id: 9, label: "Shorter"), Chip(id: 10, label: "In English")]
        }
    }

    func subtitle(_ step: Int, _ s: AppState?) -> String {
        switch step {
        case 0: return "Hold \(stageKey(s)) in any app and talk. Your words are typed at the cursor when you let go."
        case 1: return "Tap the key twice and talk without holding it. One more press finishes."
        case 2: return "“New line”, “new paragraph” and “undo that” do what they say. “Um” can be left out."
        case 3: return "Names it should know, and short phrases that stand for longer texts. Add one of yours."
        default: return "End with a request, and call it any name you like: Hovirka, Jarvis, Max."
        }
    }

    @ViewBuilder func card(_ step: Int, _ s: AppState?) -> some View {
        switch step {
        case 0:
            if let b = s?.binds.first {
                Card {
                    HStack(spacing: 10) {
                        KeyCap(bind: b)
                        Text(b.langName)
                        Spacer()
                        LanguageStatus(bind: b)
                    }
                    .padding(.horizontal, 12)
                    .frame(minHeight: 40)
                }
            }
        case 1:
            Card {
                SwitchRow(title: "Hands-free", isOn: Binding(
                    get: { s?.handsFree ?? false },
                    set: { on in core.then { tad_set_hands_free(on) } }
                ))
            }
        case 2:
            Card {
                SwitchRow(title: "Spoken commands", isOn: Binding(
                    get: { s?.commands ?? false },
                    set: { on in core.then { tad_set_commands(on) } }
                ))
                Divider().padding(.leading, 12)
                SwitchRow(title: "Leave out “um”", isOn: Binding(
                    get: { s?.fillers ?? false },
                    set: { on in core.then { tad_set_fillers(on) } }
                ))
            }
        case 3:
            snippetCard
        default:
            rewriteCard(s)
        }
    }

    var snippetCard: some View {
        Card {
            HStack(spacing: 8) {
                TextField("Phrase", text: $phrase, prompt: Text("my address"))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 140)
                Image(systemName: "arrow.right").foregroundStyle(.secondary).accessibilityHidden(true)
                TextField("Text", text: $full, prompt: Text("12 Garden Street, Kyiv"))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                Button("Add") {
                    let ok = phrase.withCString { p in full.withCString { f in tad_add_snippet(p, f) } }
                    if ok {
                        added = phrase + "\n" + full
                        core.refresh()
                        player.play(7)
                    }
                }
                .disabled(phrase.trimmingCharacters(in: .whitespaces).isEmpty || phrase.contains("=")
                    || full.trimmingCharacters(in: .whitespaces).isEmpty || added == phrase + "\n" + full)
            }
            .padding(12)
        }
    }

    func rewriteCard(_ s: AppState?) -> some View {
        let service = s?.service ?? 0
        let note: String
        if service == 2 {
            note = s?.staysHere == true
                ? "The text of that dictation stays on this Mac, and your voice too."
                : "Only the text of that dictation goes to your server, never your voice."
        } else {
            note = "Needs your own API key. Only the text of that dictation goes to \(service == 1 ? "OpenAI" : "Anthropic"), never your voice."
        }
        return Card {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    ServicePicker()
                    Spacer()
                    Button("Set it up…") { Windows.openSettings(tab: .ai) }
                }
                HStack {
                    Text("Call it")
                    Spacer()
                    SavedField(title: "Call it", prompt: "Hovirka", value: s?.name ?? "", draft: $callIt, save: { text in
                        core.then { text.withCString { tad_set_name($0) } }
                    })
                    .frame(width: 160)
                }
                Text(verbatim: note).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            .padding(12)
        }
    }

    func footer(_ step: Int) -> some View {
        ZStack {
            HStack(spacing: 7) {
                ForEach(0..<5, id: \.self) { i in
                    Capsule().fill(i == step ? themeColor : Color.primary.opacity(0.2)).frame(width: i == step ? 16 : 7, height: 7)
                }
            }
            .accessibilityElement()
            .accessibilityLabel("Step \(step + 1) of 5")
            HStack {
                if step < 4 {
                    Button("Skip", action: close).buttonStyle(.link)
                }
                Spacer()
                if step > 0 {
                    Button("Back") { player.go(step - 1) }
                }
                // Not the window's default button, as Return presses the key on the stage.
                Button(step < 4 ? "Next" : "Done") {
                    if step < 4 { player.go(step + 1) } else { close() }
                }
                .buttonStyle(.borderedProminent)
            }
        }
    }
}
