// First-run setup: permissions, languages, a try.

import SwiftUI

struct SetupView: View {
    @EnvironmentObject var core: Core
    let done: () -> Void
    @Environment(\.themeColor) private var themeColor
    @State private var step = 0
    @State private var started = false
    @State private var why = false
    @State private var tryText = ""

    private let titles = ["Two permissions, then you’re ready", "Choose your languages", "Try it"]
    private let subtitles = [
        "macOS asks you to allow these once. Your voice never leaves this Mac.",
        "Each language has its own key. Hold it, speak, release.",
        "The words appear at the cursor, in any app.",
    ]

    var body: some View {
        let s = core.state
        VStack(spacing: 18) {
            AppMark(size: 64)
            VStack(spacing: 6) {
                Text(titles[step]).font(.system(size: 22, weight: .bold))
                Text(subtitles[step]).foregroundStyle(.secondary).multilineTextAlignment(.center)
            }
            HStack(spacing: 8) {
                ForEach(Array(["Permissions", "Languages", "Try it"].enumerated()), id: \.offset) { i, name in
                    Text("\(i + 1) · \(name)")
                        .font(.caption.weight(i == step ? .semibold : .regular))
                        .padding(.horizontal, 10).padding(.vertical, 4)
                        .foregroundStyle(i == step ? Color.white : Color.primary)
                        .background(Capsule().fill(i == step ? themeColor : Color.primary.opacity(0.08)))
                }
            }
            .accessibilityElement(children: .combine)
            .accessibilityLabel("Step \(step + 1) of 3")

            Group {
                switch step {
                case 0: permissions(s)
                case 1: languages(s)
                default: tryIt(s)
                }
            }
            .frame(maxWidth: .infinity)

            HStack {
                if step == 0 {
                    Button(why ? "Hide" : "Why does it need these?") { why.toggle() }.buttonStyle(.link)
                } else {
                    Button("Back") { step -= 1 }
                }
                Spacer()
                if step == 2 {
                    Button("Not now", action: done).buttonStyle(.link)
                }
                if step < 2 {
                    Button("Continue") { step += 1 }
                        .keyboardShortcut(.defaultAction)
                        .disabled(step == 0 ? !(s?.permitted ?? false) : !(s?.languagesReady ?? false) || (s?.binds.isEmpty ?? true))
                } else {
                    Button("See what else it can do") {
                        done()
                        Windows.openTour()
                    }
                    .keyboardShortcut(.defaultAction)
                }
            }
        }
        .padding(.horizontal, 40)
        .padding(.top, 36)
        .padding(.bottom, 28)
        .frame(width: 560)
        .onAppear {
            if !started {
                started = true
                if s?.permitted == true { step = 1 }
            }
        }
    }

    @ViewBuilder func permissions(_ s: AppState?) -> some View {
        VStack(spacing: 10) {
            ForEach(s?.permissions ?? []) { p in
                HStack(spacing: 14) {
                    RoundedRectangle(cornerRadius: 9, style: .continuous)
                        .fill(p.granted ? Color.green.opacity(0.15) : themeColor.opacity(0.14))
                        .frame(width: 36, height: 36)
                        .overlay(Image(systemName: p.granted ? "checkmark" : (p.need == 0 ? "accessibility" : "mic"))
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(p.granted ? Color.green : themeColor))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(p.name).fontWeight(.semibold)
                        Text(p.why).font(.callout).foregroundStyle(.secondary)
                    }
                    Spacer()
                    PermissionButton(p: p)
                }
                .padding(14)
                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Color(nsColor: .controlBackgroundColor)))
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(p.granted ? Color.primary.opacity(0.08) : themeColor, lineWidth: p.granted ? 1 : 1.5))
            }
            if why {
                Text("Accessibility lets the app notice when you hold a dictation key, and type the words as if on the keyboard. It doesn’t read the screen. The microphone is open only while you hold a key, and what it hears is recognized on this Mac.")
                    .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    @State private var adding = false

    @ViewBuilder func languages(_ s: AppState?) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Card {
                let binds = s?.binds ?? []
                if binds.isEmpty {
                    Text("No language yet").foregroundStyle(.secondary).padding(12)
                }
                ForEach(binds) { b in
                    LanguageRow(bind: b).padding(.horizontal, 12).frame(minHeight: 40)
                    if b.id != binds.last?.id { Divider().padding(.leading, 12) }
                }
            }
            Button("Add Language…") { adding = true }
                .disabled(s?.canAdd == false)
            Text(verbatim: keyHint).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .sheet(isPresented: $adding) { LanguagePicker().environmentObject(core).modifier(Themed()) }
        .onDisappear { core.stopRecording() }
    }

    @ViewBuilder func tryIt(_ s: AppState?) -> some View {
        let first = s?.binds.first
        VStack(alignment: .leading, spacing: 10) {
            if let first {
                (Text("Click in the box, then hold ") + Text(verbatim: first.spoken).fontWeight(.semibold) + Text(" and say something in \(first.langName)."))
                    .fixedSize(horizontal: false, vertical: true)
            }
            TextEditor(text: $tryText)
                .font(.body)
                .frame(height: 96)
                .padding(6)
                .background(RoundedRectangle(cornerRadius: 8).fill(Color(nsColor: .textBackgroundColor)))
                .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.primary.opacity(0.15)))
            if !tryText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                Label("It works. Hovirka stays in the menu bar.", systemImage: "checkmark.circle.fill").foregroundStyle(Color.ready)
            } else {
                Text("You can change keys and languages later in Settings.").font(.callout).foregroundStyle(.secondary)
            }
        }
    }
}
