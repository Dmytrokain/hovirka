// Small pieces that several windows use.

import AppKit
import SwiftUI
import TADCore

/// Opens a page in the user's browser.
func browse(_ address: String) {
    if let url = URL(string: address) { NSWorkspace.shared.open(url) }
}

/// The app's messages are written to follow other words.
func sentence(_ text: String) -> String {
    text.prefix(1).uppercased() + text.dropFirst()
}

/// The app's mark: the icon on a dark rounded square.
struct AppMark: View {
    var size: CGFloat
    var body: some View {
        RoundedRectangle(cornerRadius: size * 0.23, style: .continuous)
            // Lighter in the dark theme, where the square would be lost in the background.
            .fill(Color.themed(light: NSColor(srgbRed: 0.11, green: 0.11, blue: 0.12, alpha: 1), dark: NSColor(srgbRed: 0.23, green: 0.23, blue: 0.24, alpha: 1)))
            .frame(width: size, height: size)
            .overlay(Image(nsImage: Icon.make(crossed: false)).renderingMode(.template).resizable().foregroundStyle(.white).frame(width: size * 0.62, height: size * 0.62))
            .accessibilityHidden(true)
    }
}

/// A permission's state, with the way to give it.
struct PermissionButton: View {
    let p: Permission
    var body: some View {
        if p.granted {
            HStack(spacing: 4) {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
                Text("Allowed").foregroundStyle(.secondary)
            }
            .font(.callout)
        } else {
            Button(p.access == "notAsked" ? "Allow…" : "Open System Settings…") { tad_ask_permission(p.need) }
                .buttonStyle(.borderedProminent)
        }
    }
}

/// A switch or a choice with a line or two on what it does.
struct Explained<Content: View>: View {
    let note: String
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            content
            // As it is: no Markdown.
            Text(verbatim: note).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// A rounded box, like a grouped list's.
struct Card<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 0) { content }
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(Color(nsColor: .controlBackgroundColor)))
            .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(Color.primary.opacity(0.08)))
    }
}

/// A line that acts like a menu item.
struct MenuRow: View {
    let title: String
    let shortcut: String
    var badge = false
    let action: () -> Void
    @Environment(\.themeColor) private var themeColor
    @State private var hover = false

    var body: some View {
        Button(action: action) {
            HStack {
                Text(title)
                if badge {
                    Text("New").font(.caption2.weight(.semibold)).foregroundStyle(.white)
                        .padding(.horizontal, 7).padding(.vertical, 2)
                        .background(Capsule().fill(themeColor))
                }
                Spacer()
                Text(shortcut).foregroundStyle(hover ? .white.opacity(0.85) : .secondary)
            }
            .foregroundStyle(hover ? .white : .primary)
            .padding(.horizontal, 8)
            .frame(height: 26)
            .background(RoundedRectangle(cornerRadius: 5).fill(hover ? themeColor : .clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hover = $0 }
    }
}

/// A choice among a few, painted with the theme.
struct Segments: View {
    @Environment(\.themeColor) private var themeColor
    let label: String
    let options: [String]
    let chosen: Int
    let pick: (Int) -> Void

    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(options.enumerated()), id: \.offset) { i, name in
                let on = i == chosen
                Button {
                    pick(i)
                } label: {
                    Text(name)
                        .fontWeight(on ? .semibold : .regular)
                        .foregroundStyle(on ? Color.white : Color.primary)
                        .padding(.horizontal, 12)
                        .frame(height: 22)
                        .background(RoundedRectangle(cornerRadius: 5).fill(on ? themeColor : Color.clear))
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .padding(2)
        .background(RoundedRectangle(cornerRadius: 7).fill(Color.primary.opacity(0.08)))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
    }
}

/// A switch of the app's, with its name and what it does.
struct SwitchRow: View {
    let title: String
    var note = ""
    let isOn: Binding<Bool>

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).fontWeight(note.isEmpty ? .regular : .semibold)
                if !note.isEmpty { Text(note).font(.callout).foregroundStyle(.secondary) }
            }
            Spacer()
            Toggle(title, isOn: isOn).labelsHidden().toggleStyle(.switch)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(minHeight: 40)
    }
}
