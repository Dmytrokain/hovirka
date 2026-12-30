// The native macOS windows: the menu bar icon and its panel, the first-run setup, and the settings.
// The app itself is Rust; it is asked for its state (JSON) and told what the user changed, through tad.h.

import AppKit
import SwiftUI
import TADCore

// MARK: - The app's state

struct Permission: Decodable, Equatable, Identifiable {
    let need: Int32
    let name: String
    let why: String
    let access: String
    var id: Int32 { need }
    var granted: Bool { access == "granted" }
}

struct Bind: Decodable, Equatable, Identifiable {
    let index: Int32
    let key: Int
    let keyName: String
    let lang: String
    let langName: String
    let status: String
    let progress: Double
    let error: String
    let mb: Int
    var id: String { lang }

    /// The key as it's printed on a Mac keyboard.
    var glyph: String {
        switch keyName {
        case "Right Option": return "⌥"
        case "Right Command": return "⌘"
        case "Right Control": return "⌃"
        default: return keyName
        }
    }
    var side: String { keyName.hasPrefix("Right ") ? "right" : "" }
}

struct AppState: Decodable, Equatable {
    let ready: Bool
    let listening: Bool
    let permitted: Bool
    let languagesReady: Bool
    let paused: Bool
    let permissions: [Permission]
    let binds: [Bind]
    let hotkeys: [String]
    let live: Bool
    let words: String
    let mic: String
    let autostart: Bool
    let lastText: String
    let unused: Int
    let handsFree: Bool
    let commands: Bool
    let fillers: Bool
    let undoKey: Int
    let snippets: String
    let rules: String
    let cloud: Bool
    // Nil until the Keychain has answered. The key itself is never sent here.
    let keySaved: Bool?
    let keyBusy: Bool
    let keyError: String
}

struct Language: Decodable, Identifiable {
    let code: String
    let name: String
    var id: String { code }
}

struct Microphone: Decodable, Identifiable {
    let id: String
    let name: String
}

func take<T: Decodable>(_ text: UnsafeMutablePointer<CChar>?) -> T? {
    guard let text else { return nil }
    defer { tad_free(text) }
    return try? JSONDecoder().decode(T.self, from: Data(bytes: text, count: strlen(text)))
}

@MainActor
final class Core: ObservableObject {
    static let shared = Core()
    @Published private(set) var state: AppState?
    @Published private(set) var microphones: [Microphone] = []
    lazy var languages: [Language] = take(tad_languages()) ?? []
    private var timer: Timer?

    func start() {
        refresh()
        // The permissions are given in System Settings, and downloads run: look again twice a second.
        let t = Timer(timeInterval: 0.5, repeats: true) { _ in
            MainActor.assumeIsolated { Core.shared.refresh() }
        }
        RunLoop.main.add(t, forMode: .common)
        timer = t
    }

    func refresh() {
        let new: AppState? = take(tad_state())
        if new != state {
            state = new
            StatusBar.shared.update()
        }
    }

    func loadMicrophones() {
        microphones = take(tad_microphones()) ?? []
    }

    func then(_ change: () -> Void) {
        change()
        refresh()
    }
}

// MARK: - The menu bar icon: a voice wave inside brackets

enum Icon {
    static func make(crossed: Bool) -> NSImage {
        let image = NSImage(size: NSSize(width: 18, height: 18), flipped: true) { _ in
            let s: CGFloat = 18 / 24
            let p = NSBezierPath()
            p.move(to: NSPoint(x: 7, y: 5)); p.line(to: NSPoint(x: 5, y: 5)); p.line(to: NSPoint(x: 5, y: 19)); p.line(to: NSPoint(x: 7, y: 19))
            p.move(to: NSPoint(x: 17, y: 5)); p.line(to: NSPoint(x: 19, y: 5)); p.line(to: NSPoint(x: 19, y: 19)); p.line(to: NSPoint(x: 17, y: 19))
            // Four half waves, each a quadratic curve written as a cubic one.
            p.move(to: NSPoint(x: 8, y: 12))
            for i in 0..<4 {
                let x = 8 + CGFloat(i) * 2
                let c = NSPoint(x: x + 1, y: i % 2 == 0 ? 9.2 : 14.8)
                let (a, b) = (NSPoint(x: x, y: 12), NSPoint(x: x + 2, y: 12))
                p.curve(to: b,
                        controlPoint1: NSPoint(x: a.x + (c.x - a.x) * 2 / 3, y: a.y + (c.y - a.y) * 2 / 3),
                        controlPoint2: NSPoint(x: b.x + (c.x - b.x) * 2 / 3, y: b.y + (c.y - b.y) * 2 / 3))
            }
            p.transform(using: AffineTransform(scaleByX: s, byY: s))
            p.lineWidth = 1.5
            p.lineCapStyle = .round
            p.lineJoinStyle = .round
            NSColor.black.setStroke()
            p.stroke()
            if crossed {
                let slash = NSBezierPath()
                slash.move(to: NSPoint(x: 2.5, y: 2.5)); slash.line(to: NSPoint(x: 15.5, y: 15.5))
                slash.lineCapStyle = .round
                NSGraphicsContext.current?.compositingOperation = .clear
                slash.lineWidth = 3.2
                slash.stroke()
                NSGraphicsContext.current?.compositingOperation = .sourceOver
                slash.lineWidth = 1.5
                slash.stroke()
            }
            return true
        }
        image.isTemplate = true
        image.accessibilityDescription = crossed ? "Hovirka: needs your attention" : "Hovirka"
        return image
    }
}

@MainActor
final class StatusBar: NSObject {
    static let shared = StatusBar()
    private var item: NSStatusItem?
    private let popover = NSPopover()
    private var shown: (Bool, Bool)?

    func setup() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        item.button?.target = self
        item.button?.action = #selector(toggle)
        self.item = item
        let host = NSHostingController(rootView: PopoverView().environmentObject(Core.shared))
        host.sizingOptions = .preferredContentSize
        popover.contentViewController = host
        popover.behavior = .transient
        update()
    }

    func update() {
        guard let button = item?.button, let s = Core.shared.state else { return }
        let look = (s.ready, s.paused)
        if shown.map({ $0 != look }) ?? true {
            shown = look
            button.image = Icon.make(crossed: !s.ready)
            button.appearsDisabled = s.paused
        }
    }

    @objc func toggle() {
        guard let button = item?.button else { return }
        if popover.isShown {
            popover.performClose(nil)
        } else {
            Core.shared.refresh()
            NSApp.activate(ignoringOtherApps: true)
            popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
            popover.contentViewController?.view.window?.makeKey()
        }
    }

    func close() {
        popover.performClose(nil)
    }
}

// MARK: - Windows

@MainActor
enum Windows {
    static var settings: NSWindow?
    static var setup: NSWindow?

    static func open(_ window: inout NSWindow?, title: String, plain: Bool, make: () -> AnyView) {
        StatusBar.shared.close()
        if window == nil {
            let host = NSHostingController(rootView: make())
            host.sizingOptions = .preferredContentSize
            let w = NSWindow(contentViewController: host)
            w.title = title
            w.styleMask = [.titled, .closable, .miniaturizable]
            if plain {
                w.styleMask.insert(.fullSizeContentView)
                w.titlebarAppearsTransparent = true
                w.titleVisibility = .hidden
                w.isMovableByWindowBackground = true
            }
            w.isReleasedWhenClosed = false
            w.center()
            NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: w, queue: .main) { _ in
                MainActor.assumeIsolated { Windows.closed() }
            }
            window = w
        }
        // In the Dock and app switcher while a window is open, like any app with one.
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        window?.makeKeyAndOrderFront(nil)
    }

    static func closed() {
        DispatchQueue.main.async {
            let open = [settings, setup].contains { $0?.isVisible == true }
            if !open { NSApp.setActivationPolicy(.accessory) }
        }
    }

    static func openSettings() {
        tad_read_key()
        open(&settings, title: "Hovirka Settings", plain: false) {
            AnyView(SettingsView().environmentObject(Core.shared))
        }
    }

    static func openSetup() {
        open(&setup, title: "Set Up Hovirka", plain: true) {
            AnyView(SetupView(done: { Windows.setup?.close() }).environmentObject(Core.shared))
        }
    }
}

@_cdecl("tad_ui_start")
public func uiStart() {
    MainActor.assumeIsolated {
        Core.shared.start()
        StatusBar.shared.setup()
        Updates.start()
    }
}

/// Updates of the app itself, with Sparkle from the app's Frameworks folder. It's loaded while the app runs,
/// so a build without it (`cargo run`) simply has no updates. What to check and how is in Info.plist.
@MainActor
enum Updates {
    private static var controller: NSObject?
    private static let driver = Driver()
    static var available: Bool { controller != nil }

    /// Lets Sparkle ask about an update without pushing in front of what the user is doing.
    final class Driver: NSObject {
        @objc var supportsGentleScheduledUpdateReminders: Bool { true }
    }

    static func start() {
        guard let url = Bundle.main.privateFrameworksURL?.appendingPathComponent("Sparkle.framework"),
              let bundle = Bundle(url: url), bundle.load(),
              let cls = NSClassFromString("SPUStandardUpdaterController") else { return }
        // [[SPUStandardUpdaterController alloc] initWithUpdaterDelegate:nil userDriverDelegate:driver], which also starts it.
        typealias Init = @convention(c) (AnyObject, Selector, AnyObject?, AnyObject?) -> Unmanaged<NSObject>?
        let sel = NSSelectorFromString("initWithUpdaterDelegate:userDriverDelegate:")
        guard let imp = class_getMethodImplementation(cls, sel),
              let blank = (cls as AnyObject).perform(NSSelectorFromString("alloc")) else { return }
        controller = unsafeBitCast(imp, to: Init.self)(blank.takeUnretainedValue(), sel, nil, driver)?.takeRetainedValue()
    }

    static func check() {
        NSApp.activate(ignoringOtherApps: true)
        _ = controller?.perform(NSSelectorFromString("checkForUpdates:"), with: nil)
    }
}

@_cdecl("tad_ui_open_settings")
public func uiOpenSettings() {
    MainActor.assumeIsolated { Windows.openSettings() }
}

@_cdecl("tad_ui_open_setup")
public func uiOpenSetup() {
    MainActor.assumeIsolated { Windows.openSetup() }
}

// MARK: - Pieces

/// The app's mark: the icon on a dark rounded square.
struct AppMark: View {
    var size: CGFloat
    var body: some View {
        RoundedRectangle(cornerRadius: size * 0.23, style: .continuous)
            .fill(Color(red: 0.11, green: 0.11, blue: 0.12))
            .frame(width: size, height: size)
            .overlay(Image(nsImage: Icon.make(crossed: false)).renderingMode(.template).resizable().foregroundStyle(.white).frame(width: size * 0.62, height: size * 0.62))
            .accessibilityHidden(true)
    }
}

/// A key cap, as printed on the keyboard.
struct KeyCap: View {
    let bind: Bind
    var body: some View {
        HStack(spacing: 3) {
            Text(bind.glyph).font(.system(size: 12, weight: .semibold))
            if !bind.side.isEmpty { Text(bind.side).font(.system(size: 11, weight: .medium)) }
        }
        .padding(.horizontal, 7)
        .frame(minWidth: 30, minHeight: 22)
        .background(RoundedRectangle(cornerRadius: 6, style: .continuous).fill(Color.primary.opacity(0.07)))
        .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(Color.primary.opacity(0.12)))
        .accessibilityLabel("Hold \(bind.keyName)")
    }
}

/// Ready, a download's progress, or a failure with a way to try again.
struct LanguageStatus: View {
    let bind: Bind
    var body: some View {
        switch bind.status {
        case "ready":
            HStack(spacing: 4) {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
                Text("Ready").foregroundStyle(.secondary)
            }
            .font(.callout)
        case "downloading":
            HStack(spacing: 6) {
                ProgressView(value: bind.progress).frame(width: 60)
                Text("\(Int(bind.progress * 100))%").font(.callout).monospacedDigit().foregroundStyle(.secondary)
            }
            .help("Downloading \(bind.mb) MB, once")
        default:
            HStack(spacing: 6) {
                Text("Failed").font(.callout).foregroundStyle(.red).help(bind.error)
                Button("Try Again") { Core.shared.then { tad_retry(bind.index) } }.controlSize(.small)
            }
        }
    }
}

/// One language: its status, its key, and a way to remove it.
struct LanguageRow: View {
    @EnvironmentObject var core: Core
    let bind: Bind
    var body: some View {
        HStack(spacing: 10) {
            Text(bind.langName)
            Spacer()
            LanguageStatus(bind: bind)
            Picker("Key for \(bind.langName)", selection: Binding(
                get: { bind.key },
                set: { key in core.then { tad_set_key(bind.index, Int32(key)) } }
            )) {
                ForEach(Array((core.state?.hotkeys ?? []).enumerated()).filter { $0.offset != core.state?.undoKey }, id: \.offset) { i, name in
                    Text(name).tag(i)
                }
            }
            .labelsHidden()
            .frame(width: 160)
            Button {
                core.then { tad_remove_language(bind.index) }
            } label: {
                Image(systemName: "minus.circle.fill").foregroundStyle(.secondary)
            }
            .buttonStyle(.borderless)
            .help("Remove \(bind.langName)")
            .accessibilityLabel("Remove \(bind.langName)")
        }
    }
}

/// A searchable list of languages not chosen yet.
struct LanguagePicker: View {
    @EnvironmentObject var core: Core
    @Environment(\.dismiss) private var dismiss
    @State private var search = ""

    var body: some View {
        let used = Set(core.state?.binds.map(\.lang) ?? [])
        let shown = core.languages.filter { !used.contains($0.code) && (search.isEmpty || $0.name.localizedCaseInsensitiveContains(search)) }
        VStack(alignment: .leading, spacing: 12) {
            Text("Add a Language").font(.headline)
            TextField("Search", text: $search).textFieldStyle(.roundedBorder)
            List(shown) { lang in
                Button {
                    core.then { lang.code.withCString { tad_add_language($0) } }
                    dismiss()
                } label: {
                    Text(lang.name).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            .frame(height: 300)
            Text("Each language is downloaded once, 30 to 40 MB.").font(.caption).foregroundStyle(.secondary)
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
            }
        }
        .padding(20)
        .frame(width: 340)
    }
}

/// A permission's state, with the way to give it.
struct PermissionButton: View {
    let p: Permission
    var body: some View {
        if p.granted {
            HStack(spacing: 4) {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
                Text("Allowed").foregroundStyle(.secondary)
            }
            .font(.callout)
        } else {
            Button(p.access == "notAsked" ? "Allow…" : "Open System Settings…") { tad_ask_permission(p.need) }
                .buttonStyle(.borderedProminent)
        }
    }
}

/// Whether every key already dictates or undoes.
func noFreeKey(_ s: AppState?) -> Bool {
    guard let s else { return false }
    return s.binds.count + (s.undoKey >= 0 ? 1 : 0) >= s.hotkeys.count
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

// MARK: - The menu bar panel

struct PopoverView: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 10) {
                AppMark(size: 32)
                VStack(alignment: .leading, spacing: 1) {
                    Text("Hovirka").font(.headline)
                    Text(status(s)).font(.caption).foregroundStyle(s?.ready == true && s?.paused == false ? .green : .secondary)
                }
                Spacer()
                Toggle("Dictation", isOn: Binding(
                    get: { !(s?.paused ?? false) },
                    set: { on in core.then { tad_set_paused(!on) } }
                ))
                .toggleStyle(.switch)
                .labelsHidden()
                .help("Turn the dictation keys on or off")
            }

            if let s, !s.permitted || !s.languagesReady || s.binds.isEmpty {
                Button {
                    Windows.openSetup()
                } label: {
                    Label(s.permitted ? "Finish setting up…" : "Allow access to start dictating…", systemImage: "exclamationmark.triangle.fill")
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
                            Text(b.langName)
                            Spacer()
                            if b.status == "ready" {
                                Text("Ready").font(.callout).foregroundStyle(.secondary)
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
                            Text("LAST TEXT").font(.caption2.weight(.semibold)).foregroundStyle(.secondary)
                            Spacer()
                            Button("Copy") {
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

            VStack(spacing: 0) {
                Divider().padding(.horizontal, -14).padding(.bottom, 6)
                MenuRow(title: "Settings…", shortcut: "⌘,") { Windows.openSettings() }
                if Updates.available {
                    MenuRow(title: "Check for Updates…", shortcut: "") { Updates.check() }
                }
                MenuRow(title: "Quit Hovirka", shortcut: "⌘Q") { tad_quit() }
            }
        }
        .padding(14)
        .frame(width: 320)
    }

    func status(_ s: AppState?) -> String {
        guard let s else { return "" }
        if !s.permitted { return "Needs your permission" }
        if s.binds.isEmpty { return "Choose a language" }
        if !s.languagesReady { return "Getting languages ready…" }
        if !s.listening { return "Starting…" }
        return s.paused ? "Paused" : "Ready · hold a key to dictate"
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
    let action: () -> Void
    @State private var hover = false

    var body: some View {
        Button(action: action) {
            HStack {
                Text(title)
                Spacer()
                Text(shortcut).foregroundStyle(hover ? .white.opacity(0.85) : .secondary)
            }
            .foregroundStyle(hover ? .white : .primary)
            .padding(.horizontal, 8)
            .frame(height: 26)
            .background(RoundedRectangle(cornerRadius: 5).fill(hover ? Color.accentColor : .clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hover = $0 }
    }
}

// MARK: - First-run setup: permissions, languages, a try

struct SetupView: View {
    @EnvironmentObject var core: Core
    let done: () -> Void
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
                        .background(Capsule().fill(i == step ? Color.accentColor : Color.primary.opacity(0.08)))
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
                if step < 2 {
                    Button("Continue") { step += 1 }
                        .keyboardShortcut(.defaultAction)
                        .disabled(step == 0 ? !(s?.permitted ?? false) : !(s?.languagesReady ?? false) || (s?.binds.isEmpty ?? true))
                } else {
                    Button("Done", action: done).keyboardShortcut(.defaultAction)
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
                        .fill(p.granted ? Color.green.opacity(0.15) : Color.accentColor.opacity(0.14))
                        .frame(width: 36, height: 36)
                        .overlay(Image(systemName: p.granted ? "checkmark" : (p.need == 0 ? "accessibility" : "mic"))
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(p.granted ? Color.green : Color.accentColor))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(p.name).fontWeight(.semibold)
                        Text(p.why).font(.callout).foregroundStyle(.secondary)
                    }
                    Spacer()
                    PermissionButton(p: p)
                }
                .padding(14)
                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Color(nsColor: .controlBackgroundColor)))
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(p.granted ? Color.primary.opacity(0.08) : Color.accentColor, lineWidth: p.granted ? 1 : 1.5))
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
                .disabled(noFreeKey(s))
        }
        .sheet(isPresented: $adding) { LanguagePicker().environmentObject(core) }
    }

    @ViewBuilder func tryIt(_ s: AppState?) -> some View {
        let first = s?.binds.first
        VStack(alignment: .leading, spacing: 10) {
            if let first {
                (Text("Click in the box, then hold ") + Text("\(first.glyph) \(first.keyName)").fontWeight(.semibold) + Text(" and say something in \(first.langName)."))
                    .fixedSize(horizontal: false, vertical: true)
            }
            TextEditor(text: $tryText)
                .font(.body)
                .frame(height: 96)
                .padding(6)
                .background(RoundedRectangle(cornerRadius: 8).fill(Color(nsColor: .textBackgroundColor)))
                .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.primary.opacity(0.15)))
            if !tryText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                Label("It works. Hovirka stays in the menu bar.", systemImage: "checkmark.circle.fill").foregroundStyle(.green)
            } else {
                Text("You can change keys and languages later in Settings.").font(.callout).foregroundStyle(.secondary)
            }
        }
    }
}

// MARK: - Settings

/// The switches for how dictation works, and the undo key.
struct DictationSection: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
        // A key that dictates can't undo.
        let taken = Set(s?.binds.map(\.key) ?? [])
        Section("Dictation") {
            Explained(note: "Tap a language’s key twice quickly, then speak without holding it. Press it once more to finish.") {
                Toggle("Hands-free", isOn: Binding(
                    get: { s?.handsFree ?? false },
                    set: { on in core.then { tad_set_hands_free(on) } }
                ))
            }
            Explained(note: "Say “new line” or “new paragraph” with a short pause around it, or only “undo that”. Ukrainian, English, Russian, Polish, German, Spanish and French.") {
                Toggle("Spoken commands", isOn: Binding(
                    get: { s?.commands ?? false },
                    set: { on in core.then { tad_set_commands(on) } }
                ))
            }
            Explained(note: "Sounds of hesitation aren’t typed: “Um, yes” becomes “Yes”.") {
                Toggle("Leave out “um”", isOn: Binding(
                    get: { s?.fillers ?? false },
                    set: { on in core.then { tad_set_fillers(on) } }
                ))
            }
            Explained(note: "Press it to delete what was just dictated, if you haven’t typed or clicked since. Option, Command or Control acts when let go by itself.") {
                Picker("Undo key", selection: Binding(
                    get: { s?.undoKey ?? -1 },
                    set: { key in core.then { tad_set_undo_key(Int32(key)) } }
                )) {
                    Text("None").tag(-1)
                    ForEach(Array((s?.hotkeys ?? []).enumerated()).filter { !taken.contains($0.offset) }, id: \.offset) { i, name in
                        Text(name).tag(i)
                    }
                }
            }
        }
    }
}

/// The switch for rewriting with Claude, and the user's API key.
struct RewritingSection: View {
    @EnvironmentObject var core: Core
    @State private var key = ""

    var body: some View {
        let s = core.state
        Section {
            Explained(note: "End what you dictate with “Hovirka, make it friendlier”. The text of that dictation is then sent to Anthropic, with your API key and at your cost. Everything else stays on this Mac.") {
                Toggle("Ask Claude to rewrite", isOn: Binding(
                    get: { s?.cloud ?? false },
                    set: { on in core.then { tad_set_cloud(on) } }
                ))
            }
            HStack {
                Text("API key")
                Spacer()
                if s?.keySaved == true {
                    Text("Saved").foregroundStyle(.secondary)
                    Button("Remove") { core.then { tad_remove_key() } }
                } else {
                    SecureField("API key", text: $key)
                        .labelsHidden()
                        .frame(width: 220)
                        .onSubmit(save)
                    Button("Save", action: save)
                        .disabled(key.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
            .disabled(s?.keyBusy ?? false)
            if let problem = s?.keyError, !problem.isEmpty {
                Text(verbatim: problem).font(.caption).foregroundStyle(.red)
            }
        } header: {
            Text("Rewriting")
        } footer: {
            Text(verbatim: "Get a key at platform.claude.com. You can ask in English, Ukrainian, Russian, Polish, German, Spanish or French, as “Говірка, коротше”.").font(.caption).foregroundStyle(.secondary)
        }
        // Kept while it isn't saved, so that it can be tried again.
        .onChange(of: s?.keySaved) { saved in
            if saved == true { key = "" }
        }
    }

    func save() {
        core.then { key.withCString { tad_save_key($0) } }
    }
}

struct SettingsView: View {
    @EnvironmentObject var core: Core
    @State private var adding = false
    // As typed: the app leaves out empty lines, which would be in the way while typing.
    @State private var words = ""
    @State private var snippets = ""
    @State private var rules = ""

    var body: some View {
        let s = core.state
        Form {
            Section {
                ForEach(s?.binds ?? []) { b in LanguageRow(bind: b) }
                Button("Add Language…") { adding = true }
                    .disabled(noFreeKey(s))
            } header: {
                Text("Languages")
            } footer: {
                Text("Hold the key, speak, release. The words are typed at the cursor.").font(.caption).foregroundStyle(.secondary)
            }

            DictationSection()

            Section {
                TextEditor(text: $words)
                    .font(.body)
                    .frame(height: 84)
                    .onChange(of: words) { text in core.then { text.withCString { tad_set_words($0) } } }
            } header: {
                Text("Your Words")
            } footer: {
                Text("Names and terms to listen for, one per line. Or how it sounds = how to write it, like: гітхаб = GitHub").font(.caption).foregroundStyle(.secondary)
            }

            Section {
                TextEditor(text: $snippets)
                    .font(.body)
                    .frame(height: 84)
                    .onChange(of: snippets) { text in core.then { text.withCString { tad_set_snippets($0) } } }
            } header: {
                Text("Snippets")
            } footer: {
                Text(verbatim: "Say the phrase, and the longer text is typed. One per line; \\n starts a new line, like: my signature = Best regards,\\nOlena").font(.caption).foregroundStyle(.secondary)
            }

            Section {
                TextEditor(text: $rules)
                    .font(.body)
                    .frame(height: 84)
                    .onChange(of: rules) { text in core.then { text.withCString { tad_set_rules($0) } } }
            } header: {
                Text("App Rules")
            } footer: {
                Text(verbatim: "How to type in one program, by its name, like: Telegram = no-period, lowercase. The rules are no-period (no full stop at the end), lowercase (no capital at the start) and no-breaks (spaces instead of line breaks).").font(.caption).foregroundStyle(.secondary)
            }

            RewritingSection()

            Section("Options") {
                Picker("Microphone", selection: Binding(
                    get: { s?.mic ?? "" },
                    set: { id in core.then { id.withCString { tad_set_mic($0) } } }
                )) {
                    Text("System Default").tag("")
                    ForEach(core.microphones) { m in Text(m.name).tag(m.id) }
                    if let id = s?.mic, !id.isEmpty, !core.microphones.contains(where: { $0.id == id }) {
                        Text("Chosen microphone (not connected)").tag(id)
                    }
                }
                Toggle("Show live words while speaking", isOn: Binding(
                    get: { s?.live ?? true },
                    set: { on in core.then { tad_set_live(on) } }
                ))
                Toggle("Open at login", isOn: Binding(
                    get: { s?.autostart ?? false },
                    set: { on in core.then { _ = tad_set_autostart(on) } }
                ))
            }

            Section("Permissions") {
                ForEach(s?.permissions ?? []) { p in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(p.name)
                            Text(p.why).font(.caption).foregroundStyle(.secondary)
                        }
                        Spacer()
                        PermissionButton(p: p)
                    }
                }
            }

            if let n = s?.unused, n > 0 {
                Section("Storage") {
                    HStack {
                        Text("Languages you no longer use")
                        Spacer()
                        Button("Delete \(n) Download\(n == 1 ? "" : "s")") { core.then { tad_delete_unused() } }
                    }
                }
            }

            Section {
                VStack(spacing: 4) {
                    Text("Changes are saved right away. Your voice never leaves this Mac.")
                    // Only the packaged app has a version.
                    if let v = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String {
                        Text("Hovirka \(v)").textSelection(.enabled)
                    }
                }
                .font(.caption).foregroundStyle(.secondary).frame(maxWidth: .infinity)
            }
        }
        .formStyle(.grouped)
        .frame(width: 520)
        .frame(minHeight: 560)
        .onAppear {
            core.loadMicrophones()
            words = core.state?.words ?? ""
            snippets = core.state?.snippets ?? ""
            rules = core.state?.rules ?? ""
        }
        .sheet(isPresented: $adding) { LanguagePicker().environmentObject(core) }
    }
}
