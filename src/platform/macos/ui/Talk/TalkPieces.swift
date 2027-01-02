// What the window with the conversations, the panel and the settings share.

import AppKit
import SwiftUI
import TADCore

extension Color {
    private static let blueText = themed(light: NSColor(srgbRed: 0.12, green: 0.37, blue: 0.66, alpha: 1), dark: NSColor(srgbRed: 0.55, green: 0.78, blue: 1, alpha: 1))

    /// The others' name; mine has the theme's color. Beside a warm one the usual orange would look the same.
    static func others(beside mine: Color) -> Color {
        guard let c = NSColor(mine).usingColorSpace(.sRGB) else { return orangeText }
        return c.redComponent > c.blueComponent ? blueText : orangeText
    }

    // For what AI makes, and for warnings.
    static let orangeText = themed(light: NSColor(srgbRed: 0.70, green: 0.31, blue: 0, alpha: 1), dark: NSColor(srgbRed: 1, green: 0.69, blue: 0.40, alpha: 1))
}

/// The red dot: it's recording. Gray on a pause. The words beside it say which.
struct TalkDot: View {
    let paused: Bool
    var size: CGFloat = 10

    var body: some View {
        Circle()
            .fill(paused ? Color.secondary : Color(hex: "#ff5c5c"))
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

/// How loud a side is, as a row of small bars.
struct LevelBars: View {
    // 0 to 1.
    let level: Double
    // Whose they are, for VoiceOver.
    let name: String
    private let parts = 14

    var body: some View {
        HStack(spacing: 3) {
            ForEach(0..<parts, id: \.self) { i in
                RoundedRectangle(cornerRadius: 2)
                    .fill(level * Double(parts) > Double(i) + 0.5 ? Color(nsColor: .systemGreen) : Color.primary.opacity(0.12))
                    .frame(width: 5, height: 14)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(name + ", " + tr("Voice loudness"))
        .accessibilityValue(Text(verbatim: "\(Int(level * 100))%"))
    }
}

/// Two keys may be for one language.
func talkLanguages(_ s: AppState?) -> [Bind] {
    var seen = Set<String>()
    return (s?.binds ?? []).filter { seen.insert($0.lang).inserted }
}

/// Automatically, or one of the languages that have keys.
struct TalkLanguagePicker: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
        let all = talkLanguages(s)
        let chosen = s?.talkLang ?? ""
        Picker(tr("Conversation language"), selection: Binding(
            get: { chosen },
            set: { code in core.then { code.withCString { tad_set_talk_lang($0) } } }
        )) {
            Text(verbatim: tr("Detect automatically")).tag("")
            ForEach(all) { b in Text(verbatim: b.langName).tag(b.lang) }
            // One that was since removed from the languages is still shown by its name.
            if !chosen.isEmpty && !all.contains(where: { $0.lang == chosen }) {
                Text(verbatim: tr(core.languages.first { $0.code == chosen }?.name ?? chosen)).tag(chosen)
            }
        }
        .pickerStyle(.menu)
        .labelsHidden()
        .frame(width: 220)
    }
}
