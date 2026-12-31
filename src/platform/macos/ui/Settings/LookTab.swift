// Settings: how the words on screen look.

import SwiftUI
import TADCore

/// A line of a card: a name, and its control.
struct LookRow<Control: View>: View {
    let title: String
    @ViewBuilder var control: Control

    var body: some View {
        HStack(spacing: 10) {
            Text(title)
            Spacer()
            control
        }
        .padding(.horizontal, 14)
        .frame(minHeight: 40)
    }
}

struct LookTab: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor

    var body: some View {
        ScrollView {
            if let s = core.state, let looks = core.looks, looks.themes.indices.contains(s.look.theme) {
                VStack(alignment: .leading, spacing: 10) {
                    if !s.permitted {
                        Card {
                            ForEach(s.permissions) { p in
                                LookRow(title: p.name) { PermissionButton(p: p) }
                            }
                        }
                    }
                    LookPreview(look: s.look, theme: looks.themes[s.look.theme], sizes: looks.sizes, lang: lang(s), keyName: stageKey(s))
                    Text(verbatim: tr("Theme")).font(.headline)
                    themes(s.look, looks)
                    Text(verbatim: tr("Words on screen")).font(.headline)
                    onScreen(s.look, looks)
                    Text(verbatim: tr("Windows")).font(.headline)
                    Card {
                        languageRow(s.uiChosen)
                        Divider().padding(.leading, 14)
                        LookRow(title: tr("Light or dark")) {
                            Segments(label: tr("Light or dark"), options: [tr("As the system"), tr("Light"), tr("Dark")], chosen: s.look.windows) { i in
                                core.setLook("windows", ["", "light", "dark"][i])
                            }
                        }
                    }
                    HStack {
                        Text(verbatim: tr("The theme colours the buttons here too.")).font(.callout).foregroundStyle(.secondary)
                        Spacer()
                        Button(tr("Back to the original look")) { core.then { tad_reset_look() } }.buttonStyle(.link)
                    }
                }
                .padding(20)
            }
        }
    }

    /// The language of the windows: `chosen` is empty while the system's is taken.
    func languageRow(_ chosen: String) -> some View {
        let codes = ["", "en", "uk"]
        // Each language by its own name, so that it's found from the other one.
        let names = [
            tr("As the system"),
            "English", // not translated
            "Українська", // not translated
        ]
        return LookRow(title: tr("Language of the windows")) {
            Segments(label: tr("Language of the windows"), options: names, chosen: codes.firstIndex(of: chosen) ?? 0) { i in
                core.then { codes[i].withCString { tad_set_ui($0) } }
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

    func onScreen(_ look: LookState, _ looks: Looks) -> some View {
        Card {
            // In two parts, as a view builder takes at most ten views.
            sizes(look, looks)
            LookRow(title: tr("Place")) {
                Text(verbatim: looks.places.indices.contains(look.place) ? tr(looks.places[look.place]) : "").font(.callout).foregroundStyle(.secondary)
                places(look, looks)
            }
            Divider().padding(.leading, 14)
            SwitchRow(title: tr("Wave that moves with your voice"), isOn: Binding(
                get: { look.wave },
                set: { on in core.setLook("wave", on ? "1" : "0") }
            ))
            .padding(.horizontal, 2)
            Divider().padding(.leading, 14)
            SwitchRow(title: tr("Language and key beside it"), isOn: Binding(
                get: { look.tags },
                set: { on in core.setLook("tags", on ? "1" : "0") }
            ))
            .padding(.horizontal, 2)
        }
    }

    @ViewBuilder func sizes(_ look: LookState, _ looks: Looks) -> some View {
        LookRow(title: tr("Colour")) { colours(look, looks) }
        if look.color != look.accent {
            Text(verbatim: tr("Made a little easier to read on this background.")).font(.caption).foregroundStyle(.secondary)
                .padding(.horizontal, 14)
                .padding(.bottom, 8)
        }
        Divider().padding(.leading, 14)
        LookRow(title: tr("Size")) {
            Segments(label: tr("Size"), options: ["S", "M", "L", "XL"], chosen: look.size) { i in core.setLook("size", "\(i)") } // not translated
        }
        Divider().padding(.leading, 14)
        LookRow(title: tr("Lines")) {
            Segments(label: tr("Lines"), options: ["1", "2", "3"], chosen: look.lines - 1) { i in core.setLook("lines", "\(i + 1)") }
        }
        Divider().padding(.leading, 14)
        LookRow(title: tr("Background")) {
            Segments(label: tr("Background"), options: [tr("Soft"), tr("Solid")], chosen: look.solid ? 1 : 0) { i in core.setLook("solid", "\(i)") }
        }
        Divider().padding(.leading, 14)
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
