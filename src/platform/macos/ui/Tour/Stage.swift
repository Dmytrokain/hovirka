// The stage of the tour and of "What's new".

import AppKit
import SwiftUI
import TADCore

struct StageWord: Decodable, Equatable {
    let text: String
    // 0 plain, 1 a command, 2 may still change, 3 won't be typed, 4 tells of a problem.
    let look: Int
}

struct StagePart: Decodable, Equatable {
    let text: String
    let slang: Bool
}

/// What the stage shows at one moment: `demo::View`.
struct StagePicture: Decodable, Equatable {
    let demo: Int
    // In parts, to mark the slang.
    let typed: [StagePart]
    let words: [StageWord]
    let lang: String
    let lit: Bool
    let loud: Double
    // In the news: the points of the line below the words, x and y in turn around its middle, as it becomes a sign.
    let line: [Double]
    let color: String
    // How far it's a spark, how far a check mark, and how far that one has drawn the words in: 0 to 1.
    let spark: Double
    let check: Double
    let pull: Double
    let hint: String
    let moving: Bool
}

/// Asks the app what to draw, about 30 times a second while something moves and the window can be seen.
@MainActor
final class StagePlayer: ObservableObject {
    static let tour = StagePlayer(window: 0)
    static let news = StagePlayer(window: 1)

    let window: Int32
    @Published private(set) var picture: StagePicture?
    /// For the wave.
    @Published private(set) var time = 0.0
    @Published private(set) var step = 0
    /// The user's own snippet, as they type it.
    var say = ""
    var types = ""
    weak var host: NSWindow?
    private var timer: Timer?
    private var keys: Any?

    init(window: Int32) {
        self.window = window
    }

    /// The tour's step, 5 being the list, or 7 for the news. `fresh` when the window opens, `english` for the slang
    /// step in that language.
    func go(_ to: Int, fresh: Bool = false, english: Bool = false) {
        step = to
        tad_stage_open(window, Int32(to == 3 && english ? 6 : to), NSWorkspace.shared.accessibilityDisplayShouldReduceMotion, fresh)
        look()
    }

    func play(_ demo: Int) {
        tad_stage_play(window, Int32(demo))
        look()
    }

    func press(_ down: Bool) {
        if down { tad_stage_press(window) } else { tad_stage_release(window) }
        look()
    }

    func look() {
        picture = take(say.withCString { s in types.withCString { t in tad_stage_view(window, s, t) } })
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
        time = Date.timeIntervalSinceReferenceDate
        look()
    }

    /// Space and Return press the key on the stage, in the step that has one.
    func watchKeys() {
        if keys != nil { return }
        keys = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .keyUp]) { event in
            let taken = MainActor.assumeIsolated { StagePlayer.tour.takes(event) }
            return taken ? nil : event
        }
    }

    private func takes(_ event: NSEvent) -> Bool {
        // Space, Return and Enter, without a shortcut's modifiers.
        guard let host, event.window === host, step == 0, [49, 36, 76].contains(Int(event.keyCode)),
              event.modifierFlags.intersection([.command, .control, .option]).isEmpty else { return false }
        if event.type == .keyUp {
            press(false)
        } else if !event.isARepeat {
            press(true)
        }
        return true
    }
}

/// The stage is dark in both themes.
enum StageColor {
    static let night = Color(red: 10 / 255, green: 22 / 255, blue: 48 / 255)
    static let text = Color(red: 250 / 255, green: 250 / 255, blue: 252 / 255)
    static let pale = Color(red: 170 / 255, green: 188 / 255, blue: 222 / 255)
    static let wave = Color(red: 90 / 255, green: 200 / 255, blue: 250 / 255)
    static let problem = Color(red: 1, green: 143 / 255, blue: 143 / 255)
    static let chip = Color(red: 23 / 255, green: 38 / 255, blue: 74 / 255)
    static let line = Color(red: 42 / 255, green: 59 / 255, blue: 99 / 255)
    static let ink = Color(red: 0.1, green: 0.1, blue: 0.1)
    static let caret = Color(red: 0, green: 0.4, blue: 0.75)
    static let slang = Color(red: 0, green: 88 / 255, blue: 168 / 255)
}

struct Wave: Shape {
    let loud: Double
    let time: Double

    func path(in rect: CGRect) -> Path {
        var path = Path()
        let t = time * 1000
        for k in 0...60 {
            let x = Double(k) / 60
            let envelope = pow(max(sin(Double.pi * x), 0), 1.6)
            let swing = 0.75 * sin(x * 21 - t / 90) + 0.25 * sin(x * 9 + t / 140)
            let point = CGPoint(x: rect.minX + CGFloat(x) * rect.width, y: rect.midY - CGFloat(envelope * loud * 10 * swing))
            if k == 0 { path.move(to: point) } else { path.addLine(to: point) }
        }
        return path
    }
}

/// A line through the points that the app gives, around the middle.
struct SignLine: Shape {
    let points: [Double]

    func path(in rect: CGRect) -> Path {
        var path = Path()
        for k in 0..<(points.count / 2) {
            let point = CGPoint(x: rect.midX + points[2 * k], y: rect.midY + points[2 * k + 1])
            if k == 0 { path.move(to: point) } else { path.addLine(to: point) }
        }
        return path
    }
}

/// The program's text box, the words and the wave, with the key or the choices under them.
struct StageBoard<Under: View>: View {
    @ObservedObject var player: StagePlayer
    let keyName: String
    @ViewBuilder var under: Under

    var body: some View {
        let p = player.picture
        // What is beside the check mark is drawn into it, and fades only at the end.
        let left = 1 - (p?.pull ?? 0)
        let seen = min(1, left / 0.4)
        VStack(spacing: 0) {
            (text(p?.typed ?? []) + Text(verbatim: "|").foregroundColor(StageColor.caret))
                .font(.system(size: 15))
                .lineLimit(4)
                .frame(width: 332, alignment: .topLeading)
                .frame(minHeight: 44, alignment: .topLeading)
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .background(RoundedRectangle(cornerRadius: 9).fill(StageColor.text))
                .accessibilityHidden(true)
            Spacer(minLength: 0)
            VStack(spacing: 6) {
                line(p?.words ?? [])
                    .font(.system(size: 19, weight: .medium))
                    .multilineTextAlignment(.center)
                    .lineLimit(2)
                    .frame(minHeight: 26)
                    // Around the middle of the line below: 6 points, and half of its 24.
                    .scaleEffect(max(left, 0.01), anchor: .bottom)
                    .offset(y: 18 * (1 - left))
                    .opacity(seen)
                HStack(spacing: 12) {
                    beside(Text(verbatim: p?.lang ?? ""), x: 1, left: left, seen: seen)
                    if let p, !p.line.isEmpty {
                        sign(p)
                    } else {
                        Wave(loud: p?.loud ?? 0, time: player.time)
                            .stroke(LinearGradient(stops: [
                                .init(color: StageColor.wave.opacity(0), location: 0),
                                .init(color: StageColor.wave, location: 0.2),
                                .init(color: StageColor.wave, location: 0.8),
                                .init(color: StageColor.wave.opacity(0), location: 1),
                            ], startPoint: .leading, endPoint: .trailing), style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
                            .frame(width: 200, height: 24)
                    }
                    beside(Text(verbatim: keyName).foregroundColor((p?.loud ?? 0) >= 0.2 ? StageColor.wave : StageColor.pale), x: -1, left: left, seen: seen)
                }
                .font(.system(size: 13))
                .foregroundStyle(StageColor.pale)
            }
            .foregroundStyle(StageColor.text)
            .accessibilityHidden(true)
            Spacer(minLength: 0)
            under.frame(height: 44)
        }
        .padding(.horizontal, 22)
        .padding(.top, 24)
        .padding(.bottom, 20)
        .frame(maxWidth: .infinity)
        .frame(height: 300)
        .background(StageColor.night)
    }

    /// The language or the key, on its way to the middle, which is about 120 points away. `x` says on which side that is.
    func beside(_ text: Text, x: Double, left: Double, seen: Double) -> some View {
        text.scaleEffect(max(left, 0.01))
            .offset(x: x * 120 * (1 - left))
            .opacity(seen * (1 - (player.picture?.spark ?? 0)))
    }

    /// The line as it becomes a sign; its ends are faint only while it's a wave.
    func sign(_ p: StagePicture) -> some View {
        let color = Color(hex: p.color)
        let ends = color.opacity(max(p.spark, p.check))
        return SignLine(points: p.line)
            .stroke(LinearGradient(stops: [
                .init(color: ends, location: 0),
                .init(color: color, location: 0.2),
                .init(color: color, location: 0.8),
                .init(color: ends, location: 1),
            ], startPoint: .leading, endPoint: .trailing), style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
            .frame(width: 200, height: 24)
    }

    func text(_ parts: [StagePart]) -> Text {
        var all = Text(verbatim: "")
        for part in parts {
            let color = part.slang ? StageColor.slang : StageColor.ink
            all = all + Text(verbatim: part.text).fontWeight(part.slang ? .semibold : .regular).foregroundColor(color)
        }
        return all
    }

    func line(_ words: [StageWord]) -> Text {
        var all = Text(verbatim: "")
        for (i, w) in words.enumerated() {
            let color = w.look == 4 ? StageColor.problem : w.look == 1 ? StageColor.wave : w.look == 0 ? StageColor.text : StageColor.pale
            all = all + Text(verbatim: i == 0 ? w.text : " " + w.text).foregroundColor(color).strikethrough(w.look == 3)
        }
        return all
    }
}

/// The key drawn on the stage, held with the mouse.
struct StageKey: View {
    let name: String
    let lit: Bool
    let press: (Bool) -> Void
    @State private var held = false

    var body: some View {
        Text(verbatim: name)
            .font(.system(size: 15, weight: .semibold))
            .foregroundStyle(lit ? StageColor.night : StageColor.text)
            .padding(.horizontal, 16)
            .frame(minWidth: 120, minHeight: 44)
            .background(RoundedRectangle(cornerRadius: 9).fill(lit ? StageColor.wave : StageColor.chip))
            .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(lit ? StageColor.wave : StageColor.line))
            .offset(y: lit ? 2 : 0)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { _ in
                    if !held {
                        held = true
                        press(true)
                    }
                }
                .onEnded { _ in
                    held = false
                    press(false)
                })
            .accessibilityAddTraits(.isButton)
            .accessibilityAction {
                press(true)
                press(false)
            }
    }
}

struct Chip: Identifiable {
    let id: Int
    let label: String
}

/// The choice of what the stage plays.
struct Chips: View {
    @ObservedObject var player: StagePlayer
    let chips: [Chip]

    var body: some View {
        HStack(spacing: 8) {
            ForEach(chips) { c in
                let on = player.picture?.demo == c.id
                Button {
                    player.play(c.id)
                } label: {
                    Text(c.label)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(on ? StageColor.night : StageColor.text)
                        .padding(.horizontal, 13)
                        .frame(height: 32)
                        .background(Capsule().fill(on ? StageColor.wave : StageColor.chip))
                        .overlay(Capsule().strokeBorder(on ? StageColor.wave : StageColor.line))
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
    }
}

/// The key of the user's first language, which the stage shows.
func stageKey(_ s: AppState?) -> String {
    s?.binds.first?.keyName ?? tr("Right Option")
}
