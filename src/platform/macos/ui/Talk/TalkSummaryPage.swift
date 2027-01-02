// The summary of a conversation: made by the user's AI service only when they ask, and always marked as made by AI.

import SwiftUI
import TADCore

struct SummaryPage: View {
    @ObservedObject private var talks = Talks.shared
    @Environment(\.themeColor) private var themeColor
    let talk: Talk

    var body: some View {
        if let now = talks.now {
            if let s = talk.summary {
                // Above it all, as the button is at the very end of what may be long.
                if talks.redoing {
                    Sure(question: tr("Make it again? Your ticks will be lost."), yes: tr("Yes, make it"), no: { talks.redoing = false }) { talks.sumUp(talk.id) }
                }
                ScrollView {
                    VStack(alignment: .leading, spacing: 6) {
                        read(s)
                        failure(now)
                        if now.making == talk.id {
                            waiting
                        } else if now.able {
                            Button(tr("Make it again")) {
                                if s.todo.contains(where: { $0.done }) { talks.redoing = true } else { talks.sumUp(talk.id) }
                            }
                                .disabled(!now.making.isEmpty || talk.lines.isEmpty)
                                .help(now.goesTo)
                                .padding(.top, 6)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                Text(verbatim: tr("A time leads to those words in the conversation. The note “Made by AI” stays in the copied text too."))
                    .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            } else {
                ScrollView {
                    offer(now)
                        .frame(maxWidth: 460)
                        .frame(maxWidth: .infinity)
                        .padding(.top, 60)
                }
            }
        }
    }

    /// Asks whether to make one, or says what is needed first.
    private func offer(_ now: TalkNow) -> some View {
        VStack(spacing: 12) {
            AppMark(size: 24)
            if !now.able {
                said(tr("A summary needs Claude, GPT or a server of your own, chosen in the AI settings."))
                Button(tr("Open the AI settings")) { Windows.openSettings(tab: .ai) }.buttonStyle(.borderedProminent)
            } else {
                Text(verbatim: "Hovirka + " + now.who).fontWeight(.semibold) // not translated
                Text(verbatim: tr("Make a summary?")).font(.title3.weight(.semibold))
                said(tr("What it was about, the key points, what was agreed, and who has to do what."))
                said(now.goesTo)
                failure(now)
                if now.making == talk.id {
                    waiting
                } else {
                    Button(tr("Make a summary")) { talks.sumUp(talk.id) }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.large)
                        .disabled(!now.making.isEmpty || talk.lines.isEmpty)
                }
            }
        }
    }

    private func said(_ text: String) -> some View {
        Text(verbatim: text).font(.callout).foregroundStyle(.secondary).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder private func failure(_ now: TalkNow) -> some View {
        if now.failedId == talk.id && !now.failed.isEmpty {
            Text(verbatim: sentence(now.failed)).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
        }
    }

    private var waiting: some View {
        VStack(spacing: 6) {
            ProgressView().controlSize(.small)
            said(tr("Making the summary, which may take some minutes…"))
        }
    }

    @ViewBuilder private func read(_ s: TalkSummary) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            AIChip(text: tr("Made by AI"), ink: Color.orangeText)
            Text(verbatim: s.note).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        block(tr("In short"))
        Text(verbatim: s.short).fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
        points(tr("Key points"), s.points)
        points(tr("Agreed"), s.agreed)
        if !s.todo.isEmpty {
            block(tr("To do"))
            ForEach(Array(s.todo.enumerated()), id: \.offset) { i, task in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Toggle(task.text, isOn: Binding(get: { task.done }, set: { talks.setDone(talk.id, i, $0) }))
                        .toggleStyle(.checkbox)
                        .labelsHidden()
                    if !task.who.isEmpty {
                        Text(verbatim: task.who).fontWeight(.semibold).foregroundStyle(color(task.side))
                    }
                    Text(verbatim: task.text)
                        .strikethrough(task.done)
                        .foregroundStyle(task.done ? Color.secondary : Color.primary)
                        .fixedSize(horizontal: false, vertical: true)
                    leads(task.at, task.time)
                }
            }
        }
    }

    @ViewBuilder private func points(_ title: String, _ all: [TalkPoint]) -> some View {
        if !all.isEmpty {
            block(title)
            ForEach(Array(all.enumerated()), id: \.offset) { _, p in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Text(verbatim: "•").foregroundStyle(.secondary).accessibilityHidden(true)
                    Text(verbatim: p.text).fixedSize(horizontal: false, vertical: true)
                    leads(p.at, p.time)
                }
            }
        }
    }

    private func color(_ side: Int32) -> Color {
        switch side {
        case 0: return themeColor
        case 1: return Color.others(beside: themeColor)
        default: return Color.primary
        }
    }

    private func block(_ title: String) -> some View {
        Text(verbatim: title).fontWeight(.semibold).padding(.top, 8).accessibilityAddTraits(.isHeader)
    }

    @ViewBuilder private func leads(_ at: Double?, _ time: String) -> some View {
        if let at {
            Button(time) { talks.lead(at) }.buttonStyle(.link).font(.caption).help(tr("Conversation"))
        }
    }
}
