// The panel's cards for a conversation: the offer to record one, and the one being recorded.

import SwiftUI
import TADCore

struct RecordingCard: View {
    @ObservedObject private var talks = Talks.shared
    @Environment(\.themeColor) private var themeColor
    let now: TalkNow

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 10) {
                    TalkDot(paused: now.paused)
                    Text(verbatim: now.time).fontWeight(.semibold).monospacedDigit()
                    Text(verbatim: now.paused ? tr("Paused") : tr("Recording a conversation")).foregroundStyle(.secondary)
                }
                Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 6) {
                    level(tr("Me"), now.mine, themeColor)
                    level(tr("Others"), now.others, Color.others)
                }
                // One line, whatever there is to say; the whole of it on hover.
                if !said.isEmpty {
                    Text(verbatim: said).font(.caption).foregroundStyle(.red).lineLimit(1).help(said)
                }
                HStack(spacing: 8) {
                    if talks.finishing {
                        Text(verbatim: tr("Writing down the last words…")).font(.callout).foregroundStyle(.secondary)
                    } else {
                        Button(tr("Finish")) { talks.order(3) }.buttonStyle(.borderedProminent)
                        Button(now.paused ? tr("Resume") : tr("Pause")) { talks.order(now.paused ? 2 : 1) }
                    }
                    Spacer()
                    Button(tr("Open")) { Windows.openTalks() }.buttonStyle(.link)
                }
            }
            .padding(12)
        }
    }

    private var said: String {
        if !talks.problem.isEmpty { return talks.problem }
        if !now.problem.isEmpty { return now.problem }
        return now.quiet ? tr("The others weren't heard for a minute") : ""
    }

    private func level(_ name: String, _ level: Double, _ color: Color) -> some View {
        GridRow {
            Text(verbatim: name).fontWeight(.semibold).foregroundStyle(color)
            LevelBars(level: level, name: name)
        }
    }
}

/// It begins in the conversations' window.
struct StartTalkCard: View {
    var body: some View {
        Card {
            HStack(spacing: 10) {
                Image(systemName: "bubble.left.and.bubble.right").foregroundStyle(.secondary).accessibilityHidden(true)
                Text(verbatim: tr("Record a conversation")).lineLimit(1)
                Spacer()
                Button(tr("Start…")) { Windows.openTalks() }
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 44)
        }
    }
}
