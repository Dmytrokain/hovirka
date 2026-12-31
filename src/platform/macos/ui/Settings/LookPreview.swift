// The picture in the Look tab.

import SwiftUI

/// The words on screen, on a light and a dark background, as `label` draws them.
struct LookPreview: View {
    let look: LookState
    let theme: ThemeInfo
    let sizes: [Double]
    let lang: String
    let keyName: String

    var body: some View {
        let top = look.place < 3
        let side = look.place % 3
        let horizontal: HorizontalAlignment = side == 0 ? .leading : side == 2 ? .trailing : .center
        let place = Alignment(horizontal: horizontal, vertical: top ? .top : .bottom)
        ZStack(alignment: place) {
            HStack(spacing: 0) {
                Color(hex: "#eceef2")
                Color(hex: "#30353e")
            }
            words(look.solid ? horizontal : .center)
        }
        .frame(height: 216)
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.primary.opacity(0.12)))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(tr("Preview of the words on screen"))
    }

    var size: CGFloat {
        CGFloat((sizes.indices.contains(look.size) ? sizes[look.size] : 1) * 17)
    }

    func words(_ alignment: HorizontalAlignment) -> some View {
        let back = Color(hex: theme.back)
        let top = look.place < 3
        let box = VStack(alignment: alignment, spacing: 3) {
            if look.lines > 2 {
                older(tr("We can confirm the launch date")).opacity(0.75)
                older(tr("once legal signs off, and"))
            } else if look.lines > 1 {
                older(tr("We can confirm the launch date once legal signs off, and"))
            }
            newest
            if look.wave || look.tags { foot }
        }
        return Group {
            if look.solid {
                box
                    .padding(.horizontal, 20)
                    .padding(.vertical, 12)
                    .background(RoundedRectangle(cornerRadius: 14).fill(back.opacity(0.97)))
                    .padding(14)
            } else {
                box
                    .padding(.horizontal, 40)
                    .padding(.top, top ? 18 : 44)
                    .padding(.bottom, top ? 44 : 18)
                    .background(cloud(back, top: top))
            }
        }
    }

    /// A soft half of an ellipse, from the edge of the screen.
    func cloud(_ back: Color, top: Bool) -> some View {
        GeometryReader { g in
            EllipticalGradient(stops: [
                .init(color: back.opacity(0.97), location: 0),
                .init(color: back.opacity(0.95), location: 0.62),
                .init(color: back.opacity(0), location: 1),
            ], center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5)
                .frame(width: g.size.width, height: g.size.height * 2)
                .offset(y: top ? -g.size.height : 0)
        }
    }

    func older(_ text: String) -> some View {
        Text(verbatim: text)
            .font(.system(size: size * 0.8, weight: .medium))
            .foregroundStyle(Color(hex: theme.pale))
            .lineLimit(1)
            .minimumScaleFactor(0.5)
    }

    var newest: some View {
        let plain = Text(verbatim: tr("I’ll send the notes to everyone,") + " ").foregroundColor(Color(hex: theme.text))
        let command = Text(verbatim: tr("new line,")).foregroundColor(Color(hex: look.accent))
        let unsure = Text(verbatim: " " + tr("see")).foregroundColor(Color(hex: theme.pale))
        return (plain + command + unsure)
            .font(.system(size: size, weight: .medium))
            .lineLimit(1)
            .minimumScaleFactor(0.5)
    }

    var foot: some View {
        let accent = Color(hex: look.accent)
        return HStack(spacing: 10) {
            if look.tags { Text(verbatim: lang) }
            if look.wave {
                Wave(loud: 0.7, time: 0.3)
                    .stroke(accent, style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
                    .frame(width: 150, height: 20)
            }
            if look.tags { Text(verbatim: keyName).lineLimit(1) }
        }
        .font(.system(size: 12))
        .foregroundStyle(Color(hex: theme.pale))
    }
}
