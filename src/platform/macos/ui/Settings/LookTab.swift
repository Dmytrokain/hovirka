// Settings: how the words on screen look.

import SwiftUI
import TADCore

struct LookTab: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor

    var body: some View {
        Page {
            if let s = core.state, let looks = core.looks, looks.themes.indices.contains(s.look.theme) {
                if !s.permitted { PermissionsBlock() }
                LookPreview(look: s.look, theme: looks.themes[s.look.theme], sizes: looks.sizes, lang: lang(s), keyName: stageKey(s))
                Text(verbatim: tr("Theme")).font(.headline).accessibilityAddTraits(.isHeader)
                themes(s.look, looks).found("Theme")
                Block(title: tr("Windows")) {
                    SettingRow(title: "Language of the windows")
                    Line()
                    SettingRow(title: "Light or dark")
                }
                Block(title: tr("Words on screen")) {
                    colourRow(s.look, looks)
                    Line()
                    sizeRows
                    Line()
                    placeRow(s.look, looks)
                    Line()
                    SettingRow(title: "Wave that moves with your voice")
                    Line()
                    SettingRow(title: "Language and key beside it")
                }
                HStack {
                    Text(verbatim: tr("The theme colours the buttons here too.")).font(.callout).foregroundStyle(.secondary)
                    Spacer()
                    Button(tr("Back to the original look")) { core.then { tad_reset_look() } }.buttonStyle(.link)
                }
                .found("Back to the original look")
            }
        }
    }

    /// The first language, as it's shown beside the wave.
    func lang(_ s: AppState) -> String {
        String((s.binds.first?.lang ?? "en").prefix { $0 != "-" }).uppercased()
    }

    func themes(_ look: LookState, _ looks: Looks) -> some View {
        HStack(spacing: 8) {
            ForEach(Array(looks.themes.enumerated()), id: \.element.id) { i, t in
                themeCard(t, on: i == look.theme)
            }
        }
        .frame(maxWidth: .infinity)
    }

    func themeCard(_ t: ThemeInfo, on: Bool) -> some View {
        Button {
            core.setLook("theme", t.id)
        } label: {
            VStack(spacing: 5) {
                VStack(spacing: 5) {
                    Text(verbatim: "Aa").font(.system(size: 16, weight: .semibold)).foregroundStyle(Color(hex: t.text)) // not translated
                    RoundedRectangle(cornerRadius: 2).fill(Color(hex: t.accent)).frame(width: 32, height: 3)
                }
                .frame(width: 86, height: 52)
                .background(RoundedRectangle(cornerRadius: 8).fill(Color(hex: t.back)))
                .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.primary.opacity(0.15)))
                Text(verbatim: tr(t.name)).font(.caption.weight(on ? .semibold : .regular))
            }
            .padding(4)
            .overlay(RoundedRectangle(cornerRadius: 11).strokeBorder(on ? themeColor : Color.clear, lineWidth: 2))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    func colourRow(_ look: LookState, _ looks: Looks) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                Text(verbatim: tr("Colour"))
                Spacer()
                colours(look, looks)
            }
            .cardRow()
            if look.color != look.accent {
                Text(verbatim: tr("Made a little easier to read on this background.")).font(.caption).foregroundStyle(.secondary)
                    .padding(.horizontal, 12)
                    .padding(.bottom, 8)
            }
        }
        .found("Colour")
    }

    // In parts, as a view builder takes at most ten views.
    @ViewBuilder var sizeRows: some View {
        SettingRow(title: "Size")
        Line()
        SettingRow(title: "Lines")
        Line()
        SettingRow(title: "Background")
    }

    func placeRow(_ look: LookState, _ looks: Looks) -> some View {
        HStack(spacing: 10) {
            Text(verbatim: tr("Place"))
            Spacer()
            Text(verbatim: looks.places.indices.contains(look.place) ? tr(looks.places[look.place]) : "").font(.callout).foregroundStyle(.secondary)
            places(look, looks)
        }
        .cardRow()
        .found("Place")
    }

    func colours(_ look: LookState, _ looks: Looks) -> some View {
        HStack(spacing: 10) {
            ForEach(looks.swatches) { c in
                let on = look.color == c.color
                Button {
                    core.setLook("color", c.color)
                } label: {
                    Circle().fill(Color(hex: c.color))
                        .frame(width: 22, height: 22)
                        .padding(3)
                        .overlay(Circle().strokeBorder(on ? themeColor : Color.clear, lineWidth: 2))
                }
                .buttonStyle(.plain)
                .help(tr(c.name))
                .accessibilityLabel(tr(c.name))
                .accessibilityAddTraits(on ? .isSelected : [])
            }
            ColorPicker(tr("Own colour"), selection: Binding(
                get: { Color(hex: look.color) },
                set: { c in
                    let hex = c.hex
                    if hex != core.state?.look.color { core.setLook("color", hex) }
                }
            ), supportsOpacity: false)
            .labelsHidden()
        }
    }

    func places(_ look: LookState, _ looks: Looks) -> some View {
        VStack(spacing: 3) {
            ForEach(0..<2, id: \.self) { row in
                HStack(spacing: 3) {
                    ForEach(0..<3, id: \.self) { column in
                        placeButton(row * 3 + column, look, looks)
                    }
                }
            }
        }
    }

    func placeButton(_ i: Int, _ look: LookState, _ looks: Looks) -> some View {
        let name = looks.places.indices.contains(i) ? looks.places[i] : ""
        return Button {
            core.setLook("place", name)
        } label: {
            RoundedRectangle(cornerRadius: 3)
                .fill(i == look.place ? themeColor : Color.primary.opacity(0.25))
                .frame(width: 22, height: 14)
        }
        .buttonStyle(.plain)
        .help(tr(name))
        .accessibilityLabel(tr(name))
        .accessibilityAddTraits(i == look.place ? .isSelected : [])
    }
}
