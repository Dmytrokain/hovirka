// The window with the conversations: the saved ones at the side, and beside them a new one or the chosen one.

import AppKit
import SwiftUI
import TADCore

struct TalksView: View {
    @ObservedObject private var talks = Talks.shared

    var body: some View {
        HStack(spacing: 0) {
            TalkList()
            Divider()
            VStack(alignment: .leading, spacing: 12) {
                if let id = talks.chosen {
                    if let talk = talks.talk, talk.id == id {
                        if talks.now?.recording == true && talks.now?.id == id {
                            LiveTalk(talk: talk)
                        } else {
                            SavedTalk(talk: talk)
                        }
                    }
                } else {
                    NewTalk()
                }
            }
            .padding(.horizontal, 24)
            .padding(.vertical, 18)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            // A click elsewhere doesn't end the typing on a Mac by itself.
            .background(Color(nsColor: .textBackgroundColor).onTapGesture { talks.commit() })
        }
        .frame(minWidth: 760, maxWidth: .infinity, minHeight: 480, maxHeight: .infinity)
    }
}

private struct TalkList: View {
    @ObservedObject private var talks = Talks.shared

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button {
                talks.go(talks.now?.recording == true ? talks.now?.id : nil)
            } label: {
                // While recording there is no new one to start, only the one going on.
                let elsewhere = talks.now?.recording == true && talks.chosen != talks.now?.id
                Text(verbatim: elsewhere ? tr("Back to the recording") : tr("New conversation")).frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            Text(verbatim: tr("SAVED")).font(.system(size: 11, weight: .semibold)).foregroundStyle(.secondary)
                .padding(.horizontal, 10).padding(.top, 10)
                .accessibilityAddTraits(.isHeader)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 2) {
                    ForEach(talks.all) { e in row(e) }
                    if talks.all.isEmpty {
                        Text(verbatim: tr("Nothing yet")).foregroundStyle(.secondary).padding(.horizontal, 10)
                    }
                }
            }
            Text(verbatim: tr("The texts stay on this computer only. No sound is kept."))
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, 8)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 14)
        .frame(width: 236)
        .frame(maxHeight: .infinity)
        .background(Color(nsColor: .controlBackgroundColor))
    }

    private func row(_ e: TalkEntry) -> some View {
        let on = talks.chosen == e.id
        return Button {
            talks.go(e.id)
        } label: {
            VStack(alignment: .leading, spacing: 1) {
                Text(verbatim: e.title).fontWeight(on ? .semibold : .regular).lineLimit(1)
                if let now = talks.now, now.recording, now.id == e.id {
                    let still = now.paused || talks.ending
                    HStack(spacing: 6) {
                        TalkDot(paused: still, size: 8)
                        Text(verbatim: talks.ending ? tr("Writing down the last words…") : tr(now.paused ? "{time} · paused" : "{time} · recording", ["time": now.time]))
                            .font(.caption).monospacedDigit().foregroundStyle(still ? Color.secondary : Color.primary).lineLimit(1)
                    }
                } else {
                    Text(verbatim: e.about).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 10)
            .padding(.vertical, 7)
            .background(RoundedRectangle(cornerRadius: 6).fill(on ? Color.primary.opacity(0.1) : Color.clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
        .contextMenu {
            // While it's being recorded there is no place to type the name.
            if talks.now?.recording != true || talks.now?.id != e.id {
                Button(tr("Rename")) { talks.rename(e) }
            }
        }
    }
}

/// The screen of a new one: its language, how loud both sides are, the reminder to tell the others, and the button.
private struct NewTalk: View {
    @EnvironmentObject var core: Core
    @ObservedObject private var talks = Talks.shared

    var body: some View {
        let s = core.state
        Text(verbatim: tr("New conversation")).font(.title3.weight(.semibold)).accessibilityAddTraits(.isHeader)
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Text(verbatim: tr("Hovirka will listen to you and to the computer’s sound, and write down who said what. It works with any program for calls, without the internet."))
                    .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                Card {
                    language(s)
                    Line()
                    side("mic", tr("Me: microphone"), talks.hear.mine, talks.hear.heardMine)
                    mineProblem
                    Line()
                    side("speaker.wave.2", tr("Others: computer sound"), talks.hear.others, talks.hear.heardOthers)
                    othersProblem
                }
                if s?.talkRemind != false { reminder }
                startRow
                if !talks.problem.isEmpty {
                    Text(verbatim: talks.problem).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }

    private func language(_ s: AppState?) -> some View {
        var names = talkLanguages(s).map { $0.langName }
        // Ukrainian writes the names of languages small.
        if s?.ui == "uk" { names = names.map { $0.lowercased() } }
        return VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 10) {
                Text(verbatim: tr("Conversation language"))
                Spacer()
                TalkLanguagePicker()
            }
            if (s?.talkLang ?? "").isEmpty {
                Text(verbatim: tr("Among your languages: {languages}. They can be mixed.", ["languages": names.joined(separator: ", ")]))
                    .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
        .cardRow()
    }

    private func side(_ symbol: String, _ name: String, _ level: Double, _ heard: Bool) -> some View {
        HStack(spacing: 10) {
            Image(systemName: symbol).foregroundStyle(.secondary).frame(width: 18).accessibilityHidden(true)
            Text(verbatim: name)
            Spacer()
            LevelBars(level: level, name: name)
            if heard {
                Circle().fill(Color.ready).frame(width: 8, height: 8).accessibilityHidden(true)
            }
            Text(verbatim: heard ? tr("Heard") : tr("Quiet so far")).font(.caption).foregroundStyle(.secondary)
        }
        .cardRow()
    }

    @ViewBuilder private var mineProblem: some View {
        let e = talks.hear.mineProblem
        if !e.isEmpty {
            problem(tr("Microphone: {error}", ["error": e]), pane: "Privacy_Microphone") // not translated
        }
    }

    @ViewBuilder private var othersProblem: some View {
        let e = talks.hear.othersProblem
        if !e.isEmpty {
            problem(sentence(e), pane: "Privacy_ScreenCapture") // not translated
        }
    }

    /// Why a side couldn't be opened, and where it's allowed.
    private func problem(_ text: String, pane: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(verbatim: text).font(.callout).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            Button(tr("Open System Settings…")) { browse("x-apple.systempreferences:com.apple.preference.security?" + pane) }
                .buttonStyle(.link)
        }
        .padding(.horizontal, 12)
        .padding(.bottom, 8)
    }

    private var reminder: some View {
        Card {
            HStack(spacing: 16) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(verbatim: tr("Tell the others that you record")).fontWeight(.semibold)
                    Text(verbatim: tr("In many countries the law asks for it. And it’s more polite."))
                        .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                Spacer()
                Button(tr("Copy a message")) {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(tr("I’m writing this conversation down as text with Hovirka. No sound is kept. Is that all right with you?"), forType: .string)
                }
            }
            .padding(12)
        }
    }

    private var startRow: some View {
        HStack(spacing: 14) {
            Button(tr("Start recording")) { talks.start() }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .keyboardShortcut(.defaultAction)
                .disabled(talks.waiting)
            if talks.waiting {
                Text(verbatim: tr("Opening the microphone…")).font(.callout).foregroundStyle(.secondary)
            } else if !talks.startProblem.isEmpty {
                Text(verbatim: talks.startProblem).font(.callout).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            } else {
                Text(verbatim: tr("You can dictate with your key during a conversation, as always."))
                    .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}
