// The languages, and choosing them.

import SwiftUI
import TADCore

/// Ready, a download's progress, or a failure with a way to try again.
struct LanguageStatus: View {
    let bind: Bind
    var body: some View {
        switch bind.status {
        case "ready":
            HStack(spacing: 4) {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
                Text(verbatim: tr("Ready")).foregroundStyle(.secondary)
            }
            .font(.callout)
        case "downloading":
            HStack(spacing: 6) {
                ProgressView(value: bind.progress).frame(width: 60)
                Text("\(Int(bind.progress * 100))%").font(.callout).monospacedDigit().foregroundStyle(.secondary)
            }
            .help(tr("Downloading {size} MB, once", ["size": "\(bind.mb)"]))
        default:
            HStack(spacing: 6) {
                Text(verbatim: tr("Failed")).font(.callout).foregroundStyle(.red).help(bind.error)
                Button(tr("Try Again")) { Core.shared.then { tad_retry(bind.index) } }.controlSize(.small)
            }
        }
    }
}

/// One language: its status, its key, and a way to remove it.
struct LanguageRow: View {
    @EnvironmentObject var core: Core
    let bind: Bind
    // Says nothing of a language that is ready.
    var quiet = false
    @State private var hover = false
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                Text(verbatim: bind.langName)
                Spacer()
                if !quiet || bind.status != "ready" { LanguageStatus(bind: bind) }
                ResetLink(shown: hover || core.state?.recording == bind.index, changed: bind.custom) { core.then { tad_reset_key(bind.index) } }
                KeyButton(slot: bind.index, name: bind.keyName, label: bind.langName)
                Button {
                    core.then { tad_remove_language(bind.index) }
                } label: {
                    Image(systemName: "xmark").foregroundStyle(.secondary)
                }
                .buttonStyle(.borderless)
                .help(tr("Remove {what}", ["what": bind.langName]))
                .accessibilityLabel(tr("Remove {what}", ["what": bind.langName]))
            }
            KeyNote(slot: bind.index)
        }
        .contentShape(Rectangle())
        .onHover { hover = $0 }
    }
}

/// A searchable list of languages not chosen yet.
struct LanguagePicker: View {
    @EnvironmentObject var core: Core
    @Environment(\.dismiss) private var dismiss
    @State private var search = ""

    var body: some View {
        let used = Set(core.state?.binds.map(\.lang) ?? [])
        // Found by either name, and in the order of the one shown.
        let found = core.languages.filter { !used.contains($0.code) && (search.isEmpty || $0.name.localizedCaseInsensitiveContains(search) || tr($0.name).localizedCaseInsensitiveContains(search)) }
        let shown = found.sorted { tr($0.name).localizedStandardCompare(tr($1.name)) == .orderedAscending }
        VStack(alignment: .leading, spacing: 12) {
            Text(verbatim: tr("Add a Language")).font(.headline)
            TextField(tr("Search"), text: $search).textFieldStyle(.roundedBorder)
            List(shown) { lang in
                Button {
                    core.then { lang.code.withCString { tad_add_language($0) } }
                    dismiss()
                } label: {
                    Text(verbatim: tr(lang.name)).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            .frame(height: 300)
            Text(verbatim: tr("Each language is downloaded once, 30 to 40 MB.")).font(.caption).foregroundStyle(.secondary)
            HStack {
                Spacer()
                Button(tr("Cancel")) { dismiss() }.keyboardShortcut(.cancelAction)
            }
        }
        .padding(20)
        .frame(width: 340)
    }
}
