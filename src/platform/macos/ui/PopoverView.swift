// The menu bar panel.

import AppKit
import SwiftUI
import TADCore

struct PopoverView: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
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

            if let binds = s?.binds, !binds.isEmpty {
                Card {
                    ForEach(binds) { b in
                        HStack(spacing: 10) {
                            KeyCap(bind: b)
                            Text(verbatim: b.langName)
                            Spacer()
                            if b.status == "ready" {
                                Text(verbatim: tr("Ready")).font(.callout).foregroundStyle(.secondary)
                            } else {
                                LanguageStatus(bind: b)
                            }
                        }
                        .padding(.horizontal, 12)
                        .frame(minHeight: 40)
                        if b.id != binds.last?.id { Divider().padding(.leading, 12) }
                    }
                }
            }

            if let text = s?.lastText, !text.isEmpty {
                Card {
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text(verbatim: tr("LAST TEXT")).font(.caption2.weight(.semibold)).foregroundStyle(.secondary)
                            Spacer()
                            Button(tr("Copy")) {
                                NSPasteboard.general.clearContents()
                                NSPasteboard.general.setString(text, forType: .string)
                            }
                            .controlSize(.small)
                        }
                        Text(text).lineLimit(4).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
                    }
                    .padding(12)
                }
            }

            // Not while the setting up isn't finished.
            if let tip = s?.tip, tip.id == core.tip, s?.permitted == true, s?.languagesReady == true, s?.binds.isEmpty == false {
                tipCard(tip)
            }

            VStack(spacing: 0) {
                Divider().padding(.horizontal, -14).padding(.bottom, 6)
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
