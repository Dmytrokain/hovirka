// A conversation: being recorded, or read, corrected and named by clicking, copied, saved or deleted.

import SwiftUI
import TADCore

/// The one being recorded: the time, both sides' loudness, and the words as they come.
struct LiveTalk: View {
    @ObservedObject private var talks = Talks.shared
    let talk: Talk

    var body: some View {
        if let now = talks.now {
            HStack(spacing: 10) {
                TalkDot(paused: now.paused || talks.ending)
                Text(verbatim: now.time).font(.title3.weight(.semibold)).monospacedDigit()
                Text(verbatim: talks.ending ? tr("Writing down the last words…") : now.paused ? tr("Paused") : tr("Recording")).foregroundStyle(.secondary)
                Spacer()
                if !talks.ending {
                    Button(now.paused ? tr("Resume") : tr("Pause")) { talks.order(now.paused ? 2 : 1) }
                    Button(tr("Finish")) { talks.order(3) }.buttonStyle(.borderedProminent)
                }
            }
            Card {
                HStack(spacing: 24) {
                    meter("mic", tr("Me"), now.mine, mine: true)
                    meter("speaker.wave.2", tr("Others"), now.others, mine: false)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
            }
            if now.quiet { quietCard }
            ForEach([now.problem, talks.problem].filter { !$0.isEmpty }, id: \.self) { e in
                Text(verbatim: e).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
            TalkLines(talk: talk, live: true)
            Text(verbatim: tr("The text comes a few seconds after the words. You can close the window: the recording goes on."))
                .font(.caption).foregroundStyle(.secondary)
        }
    }

    private func meter(_ symbol: String, _ name: String, _ level: Double, mine: Bool) -> some View {
        MeterRow(symbol: symbol, name: name, level: level, mine: mine)
    }

    private var quietCard: some View {
        Card {
            HStack(spacing: 16) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(verbatim: tr("The others weren't heard for a minute")).fontWeight(.semibold).foregroundStyle(Color.orangeText)
                    Text(verbatim: tr("Check that the call plays on the speakers or headphones chosen in the system."))
                        .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    // A refused permission may give only silence, with no error to show.
                    Text(verbatim: tr("It’s also silent if Hovirka wasn’t allowed to record the computer’s sound."))
                        .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    Button(tr("Open System Settings…")) { browse("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture") }
                        .buttonStyle(.link)
                }
                Spacer()
                Button(tr("Sound settings")) { browse("x-apple.systempreferences:com.apple.Sound-Settings.extension") }
            }
            .padding(12)
        }
    }
}

private struct MeterRow: View {
    @Environment(\.themeColor) private var themeColor
    let symbol: String
    let name: String
    let level: Double
    let mine: Bool

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: symbol).foregroundStyle(.secondary).accessibilityHidden(true)
            Text(verbatim: name).fontWeight(.semibold).foregroundStyle(mine ? themeColor : Color.others(beside: themeColor))
            Spacer()
            LevelBars(level: level, name: name)
        }
        .frame(maxWidth: .infinity)
    }
}

/// The words, each with its time and who said it; a click on them corrects them.
struct TalkLines: View {
    @ObservedObject private var talks = Talks.shared
    @Environment(\.themeColor) private var themeColor
    let talk: Talk
    // While recording, it follows the newest words, unless the user has scrolled up to read.
    let live: Bool

    private var tidied: Bool { talk.tidy != nil && !talks.original }
    private var lines: [TalkLine] { tidied ? talk.tidy?.lines ?? [] : talk.lines }

    var body: some View {
        ScrollViewReader { proxy in
            GeometryReader { area in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 4) {
                        ForEach(lines) { l in row(l).id(l.id) }
                    }
                    // A few lines begin at the top, though the view holds to the bottom.
                    .frame(maxWidth: .infinity, minHeight: area.size.height, alignment: .topLeading)
                }
                .defaultScrollAnchor(live ? .bottom : .top)
            }
            .onAppear { go(proxy) }
            .onChange(of: talks.jump) { _ in go(proxy) }
        }
    }

    /// To the words at the asked time: a tidied line may have begun earlier.
    private func go(_ proxy: ScrollViewProxy) {
        guard let at = talks.jump, let line = lines.last(where: { $0.from <= at }) ?? lines.first else { return }
        // Not before the rows are there.
        DispatchQueue.main.async {
            talks.jump = nil
            talks.marked = line.from
            proxy.scrollTo(line.id, anchor: .center)
        }
    }

    private func row(_ l: TalkLine) -> some View {
        let kind = TalkEdit.Kind.line(side: l.side, from: l.from, tidied: tidied)
        return HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(verbatim: l.time).font(.caption).monospacedDigit().foregroundStyle(.secondary).frame(width: 52, alignment: .leading)
            Text(verbatim: l.side == 0 ? talk.meName : talk.othersName)
                .fontWeight(.semibold).foregroundStyle(l.side == 0 ? themeColor : Color.others(beside: themeColor))
                .lineLimit(1).frame(width: 70, alignment: .leading)
            if talks.edit?.id == talk.id && talks.edit?.kind == kind {
                TypeOver(id: talk.id, kind: kind, prompt: "")
            } else {
                Button {
                    talks.typeOver(TalkEdit(id: talk.id, kind: kind, text: l.text, was: l.text))
                } label: {
                    Text(verbatim: l.text)
                        .multilineTextAlignment(.leading)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help(tr("A word was heard wrong? Click it to correct it."))
            }
        }
        .padding(.horizontal, 4)
        .padding(.vertical, 2)
        .background(RoundedRectangle(cornerRadius: 4).fill(talks.marked == l.from ? themeColor.opacity(0.18) : Color.clear))
    }
}

/// A box to type over a text, or both names: Return or going elsewhere keeps it, Esc doesn't.
struct TypeOver: View {
    @ObservedObject private var talks = Talks.shared
    let id: String
    let kind: TalkEdit.Kind
    let prompt: String
    @FocusState private var focus: Int?

    var body: some View {
        HStack(spacing: 8) {
            if kind == .names {
                box(0, tr("Me")).frame(width: 130)
                box(1, tr("Others")).frame(width: 130)
            } else {
                box(0, prompt)
            }
        }
        .onAppear {
            // Not before the box is there. The others' name is the one more often given.
            DispatchQueue.main.async { focus = kind == .names ? 1 : 0 }
        }
        .onChange(of: focus) { new in
            guard new == nil else { return }
            // From one name to the other, there may be a moment with neither.
            DispatchQueue.main.async {
                if focus == nil && talks.edit?.id == id && talks.edit?.kind == kind { talks.commit() }
            }
        }
    }

    private func box(_ n: Int, _ prompt: String) -> some View {
        TextField(prompt, text: Binding(
            get: { (n == 1 && kind == .names ? talks.edit?.second : talks.edit?.text) ?? "" },
            set: { new in
                // A box that is going away mustn't write into the next one's text.
                guard talks.edit?.id == id && talks.edit?.kind == kind else { return }
                if n == 1 && kind == .names { talks.edit?.second = new } else { talks.edit?.text = new }
            }
        ), prompt: Text(verbatim: prompt))
        .labelsHidden()
        .textFieldStyle(.roundedBorder)
        .focused($focus, equals: n)
        .onSubmit { talks.commit() }
        .onExitCommand { talks.edit = nil }
    }
}

/// One that is saved: its text, or its summary.
struct SavedTalk: View {
    @ObservedObject private var talks = Talks.shared
    @Environment(\.themeColor) private var themeColor
    let talk: Talk

    var body: some View {
        header
        if let note = talks.saved {
            Text(verbatim: note.text).font(.caption).foregroundStyle(note.bad ? Color.red : Color.secondary).textSelection(.enabled)
        }
        if talks.deleting { confirm }
        tabs
        // What the app said went wrong as it ended.
        if talks.now?.id == talk.id, let e = talks.now?.problem, !e.isEmpty {
            Text(verbatim: e).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
        }
        if !talks.problem.isEmpty {
            Text(verbatim: talks.problem).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
        }
        if talks.summaryTab {
            SummaryPage(talk: talk)
        } else if talk.lines.isEmpty {
            Text(verbatim: tr("No words were heard in this conversation. Check the microphone and the computer’s sound before the next one."))
                .fixedSize(horizontal: false, vertical: true)
        } else {
            whoSpoke
            TidyRow(talk: talk)
            TalkLines(talk: talk, live: false)
            Text(verbatim: tr("A word was heard wrong? Click it to correct it.")).font(.caption).foregroundStyle(.secondary)
        }
    }

    private var header: some View {
        HStack(spacing: 8) {
            let usual = tr("Conversation")
            if talks.edit?.id == talk.id && talks.edit?.kind == .title {
                TypeOver(id: talk.id, kind: .title, prompt: usual)
            } else {
                Button(action: rename) {
                    Text(verbatim: talk.title.isEmpty ? usual : talk.title).font(.title3.weight(.semibold)).lineLimit(1)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(.isHeader)
                Button(action: rename) { Image(systemName: "pencil").foregroundStyle(.secondary) }
                    .buttonStyle(.plain)
                    .help(tr("Rename"))
                    .accessibilityLabel(tr("Rename"))
                Spacer()
            }
            Button(talks.copied ? tr("Copied") : tr("Copy")) { talks.copy(talk.id) }
            Button(tr("Save as…")) { talks.saveAs(talk) }
            if !talks.deleting {
                Button(tr("Delete")) {
                    talks.commit()
                    talks.deleting = true
                }
            }
        }
    }

    private func rename() {
        talks.typeOver(TalkEdit(id: talk.id, kind: .title, text: talk.title, was: talk.title))
    }

    private var confirm: some View {
        Sure(question: tr("Delete this conversation for good?"), yes: tr("Delete it"), no: { talks.deleting = false }) { talks.delete(talk.id) }
    }

    /// The summary's says already that AI makes it.
    private var tabs: some View {
        HStack(spacing: 2) {
            tab(false)
            tab(true)
        }
        .padding(2)
        .background(RoundedRectangle(cornerRadius: 7).fill(Color.primary.opacity(0.08)))
    }

    private func tab(_ summary: Bool) -> some View {
        let on = talks.summaryTab == summary
        let name = summary ? tr("Summary") : tr("Conversation")
        return Button {
            talks.show(summary: summary)
        } label: {
            HStack(spacing: 7) {
                Text(verbatim: name).fontWeight(on ? .semibold : .regular)
                if summary { AIChip(text: tr("AI"), ink: on ? Color.white : Color.orangeText) }
            }
            .foregroundStyle(on ? Color.white : Color.primary)
            .padding(.horizontal, 12)
            .frame(height: 24)
            .background(RoundedRectangle(cornerRadius: 5).fill(on ? themeColor : Color.clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(summary ? name + " (" + tr("AI") + ")" : name)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private var whoSpoke: some View {
        HStack(spacing: 8) {
            Text(verbatim: tr("Who spoke:")).foregroundStyle(.secondary)
            if talks.edit?.id == talk.id && talks.edit?.kind == .names {
                TypeOver(id: talk.id, kind: .names, prompt: "")
            } else {
                Text(verbatim: talk.meName).fontWeight(.semibold).foregroundStyle(themeColor)
                Text(verbatim: "·").foregroundStyle(.secondary).accessibilityHidden(true)
                Text(verbatim: talk.othersName).fontWeight(.semibold).foregroundStyle(Color.others(beside: themeColor))
                Button(tr("Change a name")) {
                    talks.typeOver(TalkEdit(id: talk.id, kind: .names, text: talk.me, second: talk.others, was: talk.me, wasSecond: talk.others))
                }
                .buttonStyle(.link)
            }
        }
    }
}

/// The choice between the tidied words and those that were said, or the button that tidies them up.
private struct TidyRow: View {
    @ObservedObject private var talks = Talks.shared
    let talk: Talk

    var body: some View {
        if let now = talks.now {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 10) {
                    if talk.tidy != nil {
                        Picker("", selection: Binding(get: { talks.original }, set: { new in
                            talks.commit()
                            talks.original = new
                        })) {
                            Text(verbatim: tr("Tidied up")).tag(false)
                            Text(verbatim: tr("Original")).tag(true)
                        }
                        .pickerStyle(.segmented)
                        .labelsHidden()
                        .fixedSize()
                    }
                    if now.tidying == talk.id {
                        ProgressView().controlSize(.small)
                        Text(verbatim: now.tidyPart).font(.callout).foregroundStyle(.secondary)
                    } else {
                        Button(talk.tidy == nil ? tr("Tidy up the text") : tr("Make it again")) {
                            if talk.mended { talks.redoing = true } else { talks.tidyUp(talk.id) }
                        }
                            .disabled(!now.able || !now.tidying.isEmpty || talk.lines.isEmpty)
                            .help(why(now))
                        if talk.tidy == nil { AIChip(text: tr("AI"), ink: Color.orangeText) }
                    }
                }
                if talks.redoing && now.tidying != talk.id {
                    Sure(question: tr("Make it again? Your corrections in this text will be lost."), yes: tr("Yes, make it"), no: { talks.redoing = false }) { talks.tidyUp(talk.id) }
                }
                if let t = talk.tidy {
                    if !talks.original { note(t.note) }
                } else {
                    if now.able { note(tr("AI joins broken sentences and mends the punctuation. What was written down stays too.")) }
                    note(why(now))
                }
                if !now.able {
                    Button(tr("Open the AI settings")) { Windows.openSettings(tab: .ai) }.buttonStyle(.link)
                }
                if now.untidiedId == talk.id && !now.untidied.isEmpty {
                    Text(verbatim: sentence(now.untidied)).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }

    private func note(_ text: String) -> some View {
        Text(verbatim: text).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
    }

    private func why(_ now: TalkNow) -> String {
        now.able ? now.goesTo : tr("This needs Claude, GPT or a server of your own, chosen in the AI settings.")
    }
}

/// Asks before what can't be undone.
struct Sure: View {
    let question: String
    let yes: String
    let no: () -> Void
    let go: () -> Void

    var body: some View {
        Card {
            HStack(spacing: 8) {
                Text(verbatim: question).fixedSize(horizontal: false, vertical: true)
                Spacer()
                Button(tr("Keep it"), action: no).keyboardShortcut(.cancelAction)
                Button(yes, action: go).buttonStyle(.borderedProminent)
            }
            .padding(12)
        }
    }
}

/// The mark of what AI makes.
struct AIChip: View {
    let text: String
    let ink: Color

    var body: some View {
        HStack(spacing: 4) {
            Image(systemName: "sparkles").accessibilityHidden(true)
            Text(verbatim: text)
        }
        .font(.caption.weight(.semibold))
        .foregroundStyle(ink)
        .padding(.horizontal, 7)
        .frame(height: 18)
        .background(Capsule().fill(ink.opacity(0.18)))
    }
}
