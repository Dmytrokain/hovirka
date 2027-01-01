// The menu bar panel.

import AppKit
import SwiftUI
import TADCore

struct PopoverView: View {
    @EnvironmentObject var core: Core
    @ObservedObject private var talks = Talks.shared

    var body: some View {
        let s = core.state
        let recording = talks.now?.recording == true
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 10) {
                AppMark(size: 32)
                VStack(alignment: .leading, spacing: 1) {
                    Text(verbatim: "Hovirka").font(.headline) // not translated
                    Text(status(s)).font(.caption).foregroundStyle(s?.ready == true && s?.paused == false ? Color.ready : Color.secondary)
                }
                Spacer()
                Toggle(tr("Dictation"), isOn: Binding(
                    get: { !(s?.paused ?? false) },
                    set: { on in core.then { tad_set_paused(!on) } }
                ))
                .toggleStyle(.switch)
                .labelsHidden()
                .help(tr("Turn the dictation keys on or off"))
            }

            if let s, !s.permitted || !s.languagesReady || s.binds.isEmpty {
                Button {
                    Windows.openSetup()
                } label: {
                    Label(s.permitted ? tr("Finish setting up…") : tr("Allow access to start dictating…"), systemImage: "exclamationmark.triangle.fill")
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
            }

            // First while it goes on; the offer to begin one waits below the keys.
            if recording, let now = talks.now {
                RecordingCard(now: now)
            }

            keys(s?.binds ?? [])

            if !recording { StartTalkCard() }

            if let texts = s?.recent, !texts.isEmpty {
                // While a conversation is recorded there is room for the newest only.
                LastTexts(texts: recording ? Array(texts.prefix(1)) : texts).id(core.opening)
            }

            // Not while the setting up isn't finished.
            // Nor with several texts on a low screen, where it would push the top of the panel off.
            if !recording, let tip = s?.tip, tip.id == core.tip, s?.permitted == true, s?.languagesReady == true, s?.binds.isEmpty == false,
               (NSScreen.main?.frame.height ?? 900) >= 900 || (s?.recent.count ?? 0) <= 1 {
                tipCard(tip)
            }

            VStack(spacing: 0) {
                Divider().padding(.horizontal, -14).padding(.bottom, 6)
                MenuRow(title: tr("Conversations…"), shortcut: "") { Windows.openTalks() }
                MenuRow(title: tr("Settings…"), shortcut: "⌘,") { Windows.openSettings() }
                if Updates.available {
                    MenuRow(title: tr("Check for Updates…"), shortcut: "") { Updates.check() }
                }
                MenuRow(title: tr("Quit Hovirka"), shortcut: "⌘Q") { tad_quit() }
            }
        }
        .padding(14)
        .frame(width: 320)
    }

    /// The key of each language, and the microphone. Only its choice: the panel never opens it.
    func keys(_ binds: [Bind]) -> some View {
        Card {
            ForEach(binds) { b in
                HStack(spacing: 10) {
                    Text(verbatim: b.langName).lineLimit(1)
                    Spacer()
                    // Only what stands in the way is said.
                    if b.status != "ready" { LanguageStatus(bind: b) }
                    KeyCap(bind: b)
                }
                .padding(.horizontal, 12)
                .frame(minHeight: 36)
            }
            if !binds.isEmpty { Divider().padding(.horizontal, 12) }
            HStack(spacing: 8) {
                Image(systemName: "mic").foregroundStyle(.secondary).accessibilityHidden(true)
                MicrophonePicker().labelsHidden()
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 40)
        }
    }

    /// One thing the user doesn't use yet.
    func tipCard(_ tip: AppTip) -> some View {
        Card {
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text(verbatim: tr("DID YOU KNOW")).font(.caption2.weight(.semibold)).foregroundStyle(.secondary)
                    Spacer()
                    Button {
                        closeTip(tip)
                    } label: {
                        Image(systemName: "minus.circle.fill").foregroundStyle(.secondary)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(tr("Close this tip"))
                }
                Text(verbatim: tr(tip.text)).fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 16) {
                    Button(tr("Try it")) {
                        closeTip(tip)
                        Windows.openSettings(tab: tip.tab.flatMap { SettingsTab(name: $0) })
                    }
                    .buttonStyle(.link)
                    Button(tr("All it can do")) { Windows.openTour(step: 5) }
                        .buttonStyle(.link)
                }
            }
            .padding(12)
        }
    }

    func closeTip(_ tip: AppTip) {
        core.tip = nil
        core.then { tip.id.withCString { tad_close_tip($0) } }
    }

    func status(_ s: AppState?) -> String {
        guard let s else { return "" }
        if !s.permitted { return tr("Needs your permission") }
        if s.binds.isEmpty { return tr("Choose a language") }
        if !s.languagesReady { return tr("Getting languages ready…") }
        if !s.listening { return tr("Starting…") }
        return s.paused ? tr("Paused") : tr("Ready · hold a key to dictate")
    }
}
