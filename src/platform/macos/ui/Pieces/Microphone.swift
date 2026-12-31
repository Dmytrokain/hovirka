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

/// A picture of what the check has heard: a wave, or a flat line, which is red once nothing was. It doesn't move, as the
/// bar below shows the voice.
struct HeardWave: View {
    let heard: String

    var body: some View {
        Canvas { context, size in
            let loud: Double = heard == "well" ? 26 : 0
            let width = size.width * 0.8
            var line = Path()
            for k in 0...80 {
                let x = Double(k) / 80
                let swell = pow(max(sin(Double.pi * x), 0), 1.6)
                let p = CGPoint(x: size.width / 2 + (x - 0.5) * width, y: size.height / 2 - loud * swell * sin(x * 21))
                if k == 0 { line.move(to: p) } else { line.addLine(to: p) }
            }
            context.stroke(line, with: .color(Color(hex: heard == "nothing" ? "#ff6b6b" : "#5ac8fa")), lineWidth: 2)
        }
        .frame(height: 86)
        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(Color(hex: "#0a1630")))
        .accessibilityHidden(true)
    }
}
