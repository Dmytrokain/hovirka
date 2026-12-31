// Hotkeys, and choosing them.

import SwiftUI
import TADCore

/// A key cap, as printed on the keyboard.
struct KeyCap: View {
    let bind: Bind
    var body: some View {
        HStack(spacing: 3) {
            Text(bind.glyph).font(.system(size: 12, weight: .semibold))
            if !bind.side.isEmpty { Text(verbatim: tr(bind.side)).font(.system(size: 11, weight: .medium)) }
        }
        .padding(.horizontal, 7)
        .frame(minWidth: 30, minHeight: 22)
        .background(RoundedRectangle(cornerRadius: 6, style: .continuous).fill(Color.primary.opacity(0.07)))
        .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(Color.primary.opacity(0.12)))
        .accessibilityLabel(tr("Hold {key}", ["key": bind.keyName]))
    }
}

/// A hotkey as a button: click, then press the new one.
struct KeyButton: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor
    let slot: Int32
    let name: String
    let label: String

    var body: some View {
        let on = core.state?.recording == slot
        let held = core.state?.holding ?? ""
        Button {
            core.then { tad_record(slot) }
        } label: {
            Text(verbatim: on ? (held.isEmpty ? tr("Press a key…") : held) : name)
                .fontWeight(.semibold)
                .lineLimit(1)
                .minimumScaleFactor(0.6)
                .frame(width: 150)
        }
        .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(on ? themeColor : Color.clear, lineWidth: 2))
        .accessibilityLabel(tr("{label}: {name}. Click to change", ["label": label, "name": name]))
    }
}

/// Back to the key it began with. Pale, and only while its row is pointed at or a key is being chosen for it; its
/// place is kept, so that nothing jumps.
struct ResetLink: View {
    let shown: Bool
    // Whether there is anything to reset.
    let changed: Bool
    let reset: () -> Void

    var body: some View {
        Button(tr("Reset"), action: reset)
            .buttonStyle(.plain)
            .font(.callout)
            .foregroundStyle(.secondary)
            .opacity(changed && shown ? 1 : 0)
            .disabled(!changed)
            .accessibilityHidden(!changed)
    }
}

/// Why a key can't be used, or what to know about it.
struct KeyNote: View {
    @EnvironmentObject var core: Core
    let slot: Int32

    var body: some View {
        if let n = core.state?.note, n.slot == slot {
            HStack(spacing: 12) {
                Text(verbatim: n.text).font(.callout).foregroundStyle(n.bad ? Color.red : Color.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                if n.swap {
                    Button(tr("Swap them")) { core.then { tad_swap_keys() } }
                }
            }
        }
    }
}

/// How hotkeys are chosen.
var keyHint: String { tr("Click a key, then press the one you want, or several together, such as Control + Option + Space. Esc cancels.") }
