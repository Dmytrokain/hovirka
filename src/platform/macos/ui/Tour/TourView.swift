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
    // The language whose slang is played; empty for the first of the user's.
    @State private var language = ""

    var body: some View {
        let s = core.state
        let step = player.step
        VStack(spacing: 0) {
            // The list at the end has no stage, and takes its room.
            if step < 5 { board(step, s) }
            VStack(spacing: 14) {
                VStack(spacing: 8) {
                    Text(verbatim: title(step)).font(.system(size: 20, weight: .bold))
                    Text(verbatim: subtitle(step, s)).foregroundStyle(.secondary).multilineTextAlignment(.center)
                        .frame(maxWidth: 420)
                        .fixedSize(horizontal: false, vertical: true)
                }
                card(step, s)
                Spacer(minLength: 0)
                footer(step, steps(s))
            }
            .padding(24)
            .frame(height: step < 5 ? 330 : 692)
        }
        .frame(width: 560)
        // What is switched or chosen here, or in the settings, is played.
        .onChange(of: s?.handsFree) { on in
            if player.step == 0 { player.play(on == true ? 1 : 0) }
        }
        .onChange(of: s?.commands) { _ in
            if player.step == 1 { player.play(player.picture?.demo == 4 ? 4 : 2) }
        }
        .onChange(of: s?.fillers) { _ in
            if player.step == 1 { player.play(3) }
        }
        .onChange(of: s?.name) { _ in replay() }
        .onChange(of: s?.service) { _ in replay() }
        .onChange(of: phrase) { text in
            player.say = text
            if player.step == 2 { player.play(7) }
        }
        .onChange(of: full) { text in
            player.types = text
            if player.step == 2 { player.play(7) }
        }
        // The release of a held key goes elsewhere with the focus.
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResignKeyNotification)) { _ in player.press(false) }
    }

    func replay() {
        if player.step == 4, let demo = player.picture?.demo { player.play(demo) }
    }

    /// Slang only for who speaks a language that has sets.
    func steps(_ s: AppState?) -> [Int] {
        (s?.slang.isEmpty ?? true) ? [0, 1, 2, 4, 5] : [0, 1, 2, 3, 4, 5]
    }

    /// The languages that have sets, in the order of the user's.
    func slangLanguages(_ s: AppState?) -> [String] {
        (s?.slang ?? []).reduce(into: [String]()) { if !$0.contains($1.lang) { $0.append($1.lang) } }
    }

    func slangLanguage(_ s: AppState?) -> String {
        let all = slangLanguages(s)
        return all.contains(language) ? language : all.first ?? ""
    }

    func slangSets(_ s: AppState?) -> [SlangSet] {
        let chosen = slangLanguage(s)
        return (s?.slang ?? []).filter { $0.lang == chosen }
    }

    func go(_ step: Int) {
        player.go(step, english: slangLanguage(core.state) == "en")
    }

    func board(_ step: Int, _ s: AppState?) -> some View {
        StageBoard(player: player, keyName: stageKey(s)) {
            if step == 0 {
                HStack(spacing: 8) {
                    StageKey(name: stageKey(s), lit: player.picture?.lit ?? false) { down in player.press(down) }
                    Text(verbatim: player.picture?.hint ?? "")
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(StageColor.pale)
                        .frame(width: 190, alignment: .leading)
                }
            } else {
                Chips(playing: player.picture?.demo, chips: chips(step, s)) { player.play($0) }
            }
        }
    }

    func chips(_ step: Int, _ s: AppState?) -> [Chip] {
        switch step {
        case 1: return [Chip(id: 2, label: tr("New line")), Chip(id: 3, label: tr("Um")), Chip(id: 4, label: tr("Undo that"))]
        case 2: return [Chip(id: 5, label: tr("A name")), Chip(id: 6, label: tr("A snippet")), Chip(id: 7, label: tr("Yours"))]
        case 3: return slangSets(s).map { Chip(id: $0.demo, label: ($0.on ? "✓ " : "") + tr($0.name)) }
        default: return [Chip(id: 8, label: tr("Friendlier")), Chip(id: 9, label: tr("Shorter")), Chip(id: 10, label: tr("In English"))]
        }
    }

    func title(_ step: Int) -> String {
        switch step {
        case 0: return tr("Hold, speak, let go")
        case 1: return tr("Say the line breaks too")
        case 2: return tr("Teach it your words")
        case 3: return tr("It knows your slang")
        case 4: return tr("Rewrite with AI")
        default: return tr("Everything it can do")
        }
    }

    func subtitle(_ step: Int, _ s: AppState?) -> String {
        switch step {
        case 0: return tr("Hold {key} in any app and talk. Your words are typed when you let go. With hands-free on, two quick taps do it too.", ["key": stageKey(s)])
        case 1: return tr("“New line”, “new paragraph” and “undo that” do what they say. “Um” can be left out.")
        case 2: return tr("Names it should know, and short phrases that stand for longer texts. Add one of yours.")
        case 3: return tr("Ready lists for the way you talk, so that these words are heard and spelled right. Switch on the ones that are yours.")
        case 4: return tr("End with a request, and call it any name you like: Hovirka, Jarvis, Max.")
        default: return tr("Most of it is off until you want it. Click one to set it up.")
        }
    }

    @ViewBuilder func card(_ step: Int, _ s: AppState?) -> some View {
        switch step {
        case 0:
            Card {
                if let b = s?.binds.first {
                    HStack(spacing: 10) {
                        KeyCap(bind: b)
                        Text(verbatim: b.langName)
                        Spacer()
                        LanguageStatus(bind: b)
                    }
                    .padding(.horizontal, 12)
                    .frame(minHeight: 40)
                    Divider().padding(.leading, 12)
                }
                SwitchRow(title: tr("Hands-free"), isOn: Binding(
                    get: { s?.handsFree ?? false },
                    set: { on in core.then { tad_set_hands_free(on) } }
                ))
            }
        case 1:
            Card {
                SwitchRow(title: tr("Spoken commands"), isOn: Binding(
                    get: { s?.commands ?? false },
                    set: { on in core.then { tad_set_commands(on) } }
                ))
                Divider().padding(.leading, 12)
                SwitchRow(title: tr("Leave out “um”"), isOn: Binding(
                    get: { s?.fillers ?? false },
                    set: { on in core.then { tad_set_fillers(on) } }
                ))
            }
        case 2:
            snippetCard
        case 3:
            slangCard(s)
        case 4:
            rewriteCard(s)
        default:
            Tiles(features: s?.features ?? [], note: tr("You’ll find this list again in the settings, under Help."))
        }
    }

    var snippetCard: some View {
        Card {
            HStack(spacing: 8) {
                TextField(tr("Phrase"), text: $phrase, prompt: Text(verbatim: tr("my address")))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 140)
                Image(systemName: "arrow.right").foregroundStyle(.secondary).accessibilityHidden(true)
                TextField(tr("Text"), text: $full, prompt: Text(verbatim: tr("12 Garden Street, Kyiv")))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                Button(tr("Add")) {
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

    /// The set that is played, with its switch.
    @ViewBuilder func slangCard(_ s: AppState?) -> some View {
        let sets = slangSets(s)
        if let shown = sets.first(where: { $0.demo == player.picture?.demo }) ?? sets.first {
            Card {
                HStack(spacing: 14) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(verbatim: tr(shown.name)).fontWeight(.semibold)
                        Text(verbatim: shown.few).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer()
                    Toggle(tr("Use this set"), isOn: Binding(
                        get: { shown.on },
                        set: { on in
                            core.then { shown.id.withCString { tad_slang_switch($0, on) } }
                            player.play(shown.demo)
                        }
                    ))
                    .labelsHidden()
                    .toggleStyle(.switch)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                Divider().padding(.leading, 12)
                HStack {
                    slangPicker(s)
                    Spacer()
                    Button(tr("All the words…")) { Windows.openSettings(tab: .slang, slang: shown.id) }
                }
                .padding(12)
            }
        }
    }

    /// Only for who has two languages with sets.
    @ViewBuilder func slangPicker(_ s: AppState?) -> some View {
        let codes = slangLanguages(s)
        if codes.count > 1 {
            let names = codes.map { code in s?.slang.first { $0.lang == code }?.langName ?? code }
            Segments(label: tr("Language of the slang"), options: names, chosen: codes.firstIndex(of: slangLanguage(s)) ?? 0) { i in
                language = codes[i]
                player.go(3, english: codes[i] == "en")
                if let first = core.state?.slang.first(where: { $0.lang == codes[i] }) { player.play(first.demo) }
            }
        }
    }

    func rewriteCard(_ s: AppState?) -> some View {
        let service = s?.service ?? 0
        let note: String
        if service == 2 {
            note = s?.staysHere == true
                ? tr("The text of that dictation stays on this Mac, and your voice too.")
                : tr("Only the text of that dictation goes to your server, never your voice.")
        } else {
            let who = service == 1 ? "OpenAI" : "Anthropic" // not translated
            note = tr("Needs your own API key. Only the text of that dictation goes to {who}, never your voice.", ["who": who])
        }
        return Card {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    ServicePicker()
                    Spacer()
                    Button(tr("Set it up…")) { Windows.openSettings(tab: .ai) }
                }
                HStack {
                    let example = "Hovirka" // not translated
                    Text(verbatim: tr("Call it"))
                    Spacer()
                    SavedField(title: tr("Call it"), prompt: example, value: s?.name ?? "", draft: $callIt, save: { text in
                        core.then { text.withCString { tad_set_name($0) } }
                    })
                    .frame(width: 160)
                }
                Text(verbatim: note).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            .padding(12)
        }
    }

    func footer(_ step: Int, _ steps: [Int]) -> some View {
        let here = steps.firstIndex(of: step) ?? 0
        return ZStack {
            HStack(spacing: 7) {
                ForEach(Array(steps.enumerated()), id: \.offset) { i, to in
                    Button {
                        go(to)
                    } label: {
                        Capsule().fill(i == here ? themeColor : Color.primary.opacity(0.2))
                            .frame(width: i == here ? 16 : 7, height: 7)
                            .padding(.vertical, 8)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(tr("Step {n} of {all}", ["n": "\(i + 1)", "all": "\(steps.count)"]))
                    .accessibilityAddTraits(i == here ? .isSelected : [])
                }
            }
            HStack {
                if step < 5 {
                    Button(tr("Skip to the list")) { go(5) }.buttonStyle(.link)
                }
                Spacer()
                if here > 0 {
                    Button(tr("Back")) { go(steps[here - 1]) }
                }
                // Not the window's default button, as Return presses the key on the stage.
                Button(step < 5 ? tr("Next") : tr("Done")) {
                    if step < 5 && here + 1 < steps.count { go(steps[here + 1]) } else { close() }
                }
                .buttonStyle(.borderedProminent)
            }
        }
    }
}
