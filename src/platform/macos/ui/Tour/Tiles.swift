// Everything the app can do, at the end of the tour and on the Help tab.

import SwiftUI

/// A tile for each, which opens it in the settings. The first has a row of its own.
@MainActor
struct Tiles: View {
    let features: [AppFeature]
    /// What to say under them, until a tile has something to say.
    let note: String
    @State private var hint = ""

    var body: some View {
        VStack(spacing: 10) {
            VStack(spacing: 8) {
                if let first = features.first { tile(first) }
                LazyVGrid(columns: [GridItem(.flexible(), spacing: 8), GridItem(.flexible())], spacing: 8) {
                    ForEach(features.dropFirst()) { f in tile(f) }
                }
            }
            Text(verbatim: hint.isEmpty ? note : hint)
                .font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity)
        }
    }

    func tile(_ f: AppFeature) -> some View {
        Button {
            if let tab = f.tab.flatMap({ SettingsTab(name: $0) }) {
                Windows.openSettings(tab: tab)
            } else {
                // Learning from corrections is in the panel.
                hint = tr("It’s in the menu bar panel, under the last text.")
            }
        } label: {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(verbatim: tr(f.name)).fontWeight(.semibold).lineLimit(1)
                    Spacer(minLength: 0)
                    Text(verbatim: state(f)).font(.caption).lineLimit(1)
                        .foregroundStyle(f.state == "on" || f.state == "sets" ? Color.ready : Color.secondary)
                }
                Text(verbatim: tr(f.about)).font(.caption).foregroundStyle(.secondary).lineLimit(2)
                    .multilineTextAlignment(.leading)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 7)
            .frame(maxWidth: .infinity, minHeight: 54, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(Color.primary.opacity(0.04)))
            .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(Color.primary.opacity(0.08)))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    func state(_ f: AppFeature) -> String {
        switch f.state {
        case "on": return tr("On")
        case "off": return tr("Off")
        case "key": return tr("Needs a key")
        case "sets": return f.sets == 1 ? tr("1 set on") : tr("{n} sets on", ["n": "\(f.sets)"])
        default: return ""
        }
    }
}
