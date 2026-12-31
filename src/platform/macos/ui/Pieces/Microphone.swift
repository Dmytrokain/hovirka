// The microphone: which one to hear through, and a check of how it hears.

import SwiftUI
import TADCore

/// Chooses the microphone. It never opens it.
struct MicrophonePicker: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
        Picker(tr("Microphone"), selection: Binding(
            get: { s?.mic ?? "" },
            set: { id in core.then { id.withCString { tad_set_mic($0) } } }
        )) {
            Text(verbatim: tr("System Default")).tag("")
            ForEach(core.microphones) { m in Text(verbatim: m.name).tag(m.id) }
            if let id = s?.mic, !id.isEmpty, !core.microphones.contains(where: { $0.id == id }) {
                Text(verbatim: tr("Chosen microphone (not connected)")).tag(id)
            }
        }
        .pickerStyle(.menu)
        .onAppear { core.loadMicrophones() }
    }
}

/// How a check goes, as `bridge` gives it.
struct MicState: Decodable, Equatable {
    let on: Bool
    // 0 to 1.
    let level: Double
    // Empty before a check, "waiting", "well" or "nothing".
    let heard: String
    let problem: String
}

/// The check that the app runs. The microphone is open only after `start`; whoever shows the check calls `forget`.
@MainActor
final class MicCheck: ObservableObject {
    static let shared = MicCheck()
    @Published private(set) var now = MicState(on: false, level: 0, heard: "", problem: "")
    private var timer: Timer?

    func start() {
        tad_mic_start()
        read()
        if timer == nil {
            let t = Timer(timeInterval: 0.05, repeats: true) { _ in
                MainActor.assumeIsolated { MicCheck.shared.read() }
            }
            RunLoop.main.add(t, forMode: .common)
            timer = t
        }
    }

    func stop() {
        tad_mic_stop()
        read()
    }

    func forget() {
        tad_mic_forget()
        read()
    }

    private func read() {
        if let new: MicState = take(tad_mic()), new != now { now = new }
        // It also ends by itself, after a while.
        if !now.on {
            timer?.invalidate()
            timer = nil
        }
    }
}

/// The row that checks it: the button, a bar that moves with the voice, and what to tell from it.
struct MicCheckRow: View {
    @ObservedObject private var check = MicCheck.shared
    private let parts = 16

    var body: some View {
        let now = check.now
        HStack(spacing: 10) {
            Text(verbatim: tr("Check: say something")).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            if now.on {
                HStack(spacing: 2) {
                    ForEach(0..<parts, id: \.self) { i in
                        RoundedRectangle(cornerRadius: 1.5)
                            .fill(i < Int((now.level * Double(parts)).rounded()) ? Color.ready : Color.primary.opacity(0.12))
                            .frame(width: 4, height: 14)
                    }
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(tr("Voice loudness"))
            }
            if now.heard == "well" {
                Text(verbatim: tr("You’re heard well")).font(.callout).foregroundStyle(Color.ready)
            } else if now.heard == "nothing" {
                Text(verbatim: tr("You can’t be heard")).font(.callout).foregroundStyle(.red)
            }
            Button(tr(now.on ? "Stop" : "Test")) {
                if now.on { check.stop() } else { check.start() }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 4)
        .frame(minHeight: 40)
    }
}

/// What to do when nothing is heard, or why the microphone didn't open.
struct MicNotes: View {
    @ObservedObject private var check = MicCheck.shared

    var body: some View {
        if check.now.heard == "nothing" {
            Text(verbatim: tr("Check that the microphone isn’t muted, on the headset itself or in the privacy settings."))
                .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        if !check.now.problem.isEmpty {
            Text(verbatim: tr("Microphone: {error}", ["error": check.now.problem]))
                .font(.callout).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// The voice as a wave, for the setup: it grows and settles with what is heard, and is a flat line in silence, red once
/// nothing was heard for long.
struct HeardWave: View {
    let now: MicState
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var moving = false
    @State private var swell = Swell()

    /// The loudness as it's drawn, which glides between what the app measures. Not observed: each frame reads it.
    private final class Swell {
        private var level = 0.0
        private var last: Date?

        /// Quickly up, slowly down, so that it neither jumps nor stops dead.
        func glide(to: Double, at date: Date) -> Double {
            let dt = min(max(date.timeIntervalSince(last ?? date), 0), 0.1)
            last = date
            level += (to - level) * (1 - exp(-dt / (to > level ? 0.06 : 0.22)))
            if to == 0 && level < 0.004 { level = 0 }
            return level
        }
    }

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 60, paused: !moving)) { frame in
            Canvas { context, size in
                // Paused, it may be drawn once more much later, and then it's flat.
                let high = moving ? 30 * swell.glide(to: now.on ? now.level : 0, at: frame.date) : 0
                // Whole turns are left out, as the clock's number is large.
                let time = still ? 0 : frame.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 2 * Double.pi)
                let width = size.width * 0.8
                var line = Path()
                for k in 0...80 {
                    let x = Double(k) / 80
                    let envelope = pow(max(sin(Double.pi * x), 0), 1.6)
                    let swing = 0.75 * sin(x * 21 - time * 9) + 0.25 * sin(x * 9 + time * 5)
                    let p = CGPoint(x: size.width / 2 + (x - 0.5) * width, y: size.height / 2 - high * envelope * swing)
                    if k == 0 { line.move(to: p) } else { line.addLine(to: p) }
                }
                context.stroke(line, with: .color(Color(hex: now.heard == "nothing" ? "#ff6b6b" : "#5ac8fa")), lineWidth: 2)
            }
        }
        .frame(height: 86)
        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(Color(hex: "#0a1630")))
        .accessibilityHidden(true)
        .task(id: now.on) {
            if now.on {
                moving = true
            } else {
                // Until it has settled.
                try? await Task.sleep(nanoseconds: 1_500_000_000)
                if !Task.isCancelled { moving = false }
            }
        }
    }
}
