// The colors of the windows.

import AppKit
import SwiftUI

extension Color {
    /// From "#rrggbb".
    init(hex: String) {
        let n = Int(hex.dropFirst(), radix: 16) ?? 0
        self.init(.sRGB, red: Double(n >> 16 & 255) / 255, green: Double(n >> 8 & 255) / 255, blue: Double(n & 255) / 255, opacity: 1)
    }

    var hex: String {
        guard let c = NSColor(self).usingColorSpace(.sRGB) else { return "" }
        let byte = { (v: CGFloat) -> Int in min(max(Int((v * 255).rounded()), 0), 255) }
        return String(format: "#%02x%02x%02x", byte(c.redComponent), byte(c.greenComponent), byte(c.blueComponent))
    }
}

private struct ThemeColorKey: EnvironmentKey {
    static let defaultValue = Color.accentColor
}

extension EnvironmentValues {
    /// The theme's color for buttons, switches and what is chosen.
    var themeColor: Color {
        get { self[ThemeColorKey.self] }
        set { self[ThemeColorKey.self] = newValue }
    }
}

/// Paints a window with the theme.
struct Themed: ViewModifier {
    @ObservedObject private var core = Core.shared

    func body(content: Content) -> some View {
        let color = core.state.map { Color(hex: $0.look.button) } ?? Color.accentColor
        // Made anew in another language: many of its views have nothing else that would draw them again.
        content.id(core.state?.ui).tint(color).environment(\.themeColor, color)
    }
}

extension Color {
    /// One color for the light theme and another for the dark one.
    static func themed(light: NSColor, dark: NSColor) -> Color {
        Color(nsColor: NSColor(name: nil) { $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light })
    }

    // The system's green is too pale to read on a light background.
    static let ready = themed(light: NSColor(srgbRed: 0.07, green: 0.48, blue: 0.18, alpha: 1), dark: .systemGreen)
}
