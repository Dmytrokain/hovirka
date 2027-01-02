// The stage of "What's new": a conversation becomes text.

import AppKit
import SwiftUI
import TADCore

struct NewsRow: Decodable, Equatable {
    // 0 me, 1 the others, nil where nobody is named.
    let side: Int?
    let heading: Bool
    let name: String
    let text: String
    let lang: String
    // How far it has appeared: 0 to 1.
    let shown: Double
}

/// What the stage shows at one moment: `demo::talk::Picture`.
struct NewsPicture: Decodable, Equatable {
    let scene: Int
    // What the buttons of the scenes say.
    let names: [String]
    let clock: String
    // Mine and the others': 0 to 1.
    let loud: [Double]
    let rows: [NewsRow]
    let moving: Bool
}

/// Asks the app what to draw, while something moves and the window can be seen.
@MainActor
final class NewsPlayer: ObservableObject {
    static let shared = NewsPlayer()
    /// The last scene, which is a summary.
    static let summary = 2

    @Published private(set) var picture: NewsPicture?
    weak var host: NSWindow?
    private var timer: Timer?

    func start() {
        tad_news_open(NSWorkspace.shared.accessibilityDisplayShouldReduceMotion)
        look()
    }

    func play(_ scene: Int) {
        tad_news_play(Int32(scene))
        look()
    }

    func look() {
        picture = take(tad_news_view())
        if picture?.moving != true {
            timer?.invalidate()
            timer = nil
        } else if timer == nil {
            let t = Timer(timeInterval: 1.0 / 30, repeats: true) { _ in
                MainActor.assumeIsolated { self.tick() }
            }
            RunLoop.main.add(t, forMode: .common)
            timer = t
        }
    }

    private func tick() {
        // Closed: nothing to draw until it opens again, which starts over.
        if let w = host, !w.isVisible, !w.isMiniaturized, !NSApp.isHidden {
            timer?.invalidate()
            timer = nil
            return
        }
        if host?.occlusionState.contains(.visible) == false { return }
        look()
    }
}

struct NewsBoard: View {
    @ObservedObject var player: NewsPlayer
    /// The others' name, as in the conversations on a dark screen.
    private let others = Color(hex: "#ffb066")

    var body: some View {
        let p = player.picture
        let summary = p?.scene == NewsPlayer.summary
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: summary ? 5 : 8) {
                Group {
                    if summary { summaryHead } else { recordingHead(p) }
                }
                .frame(height: 24)
                VStack(spacing: 0) {
                    ForEach(Array((p?.rows ?? []).enumerated()), id: \.offset) { _, r in
                        line(r, summary: summary).frame(height: summary ? 27 : 33)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 14)
            .frame(width: 460, height: 196, alignment: .topLeading)
            .background(RoundedRectangle(cornerRadius: 10).fill(StageColor.chip))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(StageColor.line))
            .accessibilityHidden(true)
            Spacer(minLength: 0)
            Chips(playing: p?.scene, chips: (p?.names ?? []).enumerated().map { Chip(id: $0.offset, label: $0.element) }) { player.play($0) }
        }
        .padding(.top, 22)
        .padding(.bottom, 20)
        .frame(maxWidth: .infinity)
        .frame(height: 290)
        .foregroundStyle(StageColor.text)
        .background(StageColor.night)
    }

    private func recordingHead(_ p: NewsPicture?) -> some View {
        HStack(spacing: 10) {
            TalkDot(paused: false)
            Text(verbatim: p?.clock ?? "").font(.system(size: 15, weight: .semibold)).monospacedDigit()
            Spacer(minLength: 0)
            meter(tr("Me"), p?.loud.first ?? 0, StageColor.wave)
            meter(tr("Others"), p?.loud.last ?? 0, others)
        }
    }

    private var summaryHead: some View {
        HStack(spacing: 10) {
            Text(verbatim: tr("Mockups by Friday")).font(.system(size: 15, weight: .semibold))
            Spacer(minLength: 0)
            HStack(spacing: 5) {
                Image(systemName: "sparkle").font(.system(size: 10))
                Text(verbatim: tr("Made by AI")).font(.system(size: 12, weight: .semibold))
            }
            .foregroundStyle(others)
            .padding(.horizontal, 9)
            .frame(height: 20)
            .background(Capsule().fill(others.opacity(0.16)))
        }
    }

    private func meter(_ name: String, _ loud: Double, _ color: Color) -> some View {
        HStack(spacing: 7) {
            Text(verbatim: name).font(.system(size: 13, weight: .semibold)).foregroundStyle(color)
            HStack(spacing: 2) {
                ForEach(0..<8, id: \.self) { i in
                    RoundedRectangle(cornerRadius: 1.5)
                        .fill(loud * 8 > Double(i) + 0.5 ? color : StageColor.line)
                        .frame(width: 3, height: 12)
                }
            }
        }
    }

    private func line(_ r: NewsRow, summary: Bool) -> some View {
        HStack(spacing: 10) {
            if let side = r.side {
                if summary {
                    RoundedRectangle(cornerRadius: 4).strokeBorder(StageColor.pale, lineWidth: 1.5).frame(width: 14, height: 14)
                }
                Text(verbatim: r.name).fontWeight(.semibold)
                    .foregroundStyle(side == 0 ? StageColor.wave : others)
                    .lineLimit(1)
                    .frame(width: summary ? 48 : 52, alignment: .leading)
            }
            Text(verbatim: r.text)
                .font(.system(size: r.heading ? 12.5 : 15, weight: r.heading ? .semibold : .regular))
                .foregroundStyle(r.heading ? StageColor.pale : StageColor.text)
                .lineLimit(1)
            Spacer(minLength: 0)
            Text(verbatim: r.lang).font(.system(size: 11.5, weight: .semibold)).foregroundStyle(StageColor.pale)
        }
        .font(.system(size: 15))
        .opacity(r.shown)
    }
}
