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
    // 0 Claude, 1 GPT, 2 the user's own server.
    let service: Int
    let server: String
    let model: String
    let urlError: String
    let staysHere: Bool
    let testing: Bool
    let testOk: Bool
    let testError: String
    let name: String
    let nameShort: Bool
    let names: [HeardName]
    // The language whose name is being listened for; empty for none.
    let saying: String
    let news: String
    let fresh: Bool
    let added: Int
}

/// How the name is heard in one language.
struct HeardName: Decodable, Equatable, Identifiable {
    let lang: String
    let langName: String
    let heard: String
    let problem: String
    var id: String { lang }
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
    static var tour: NSWindow?
    static var news: NSWindow?

    /// Without `activate` the window shows, but the keyboard stays where the user is.
    static func open(_ window: inout NSWindow?, title: String, plain: Bool, activate: Bool = true, make: () -> AnyView) {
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
        if activate {
            NSApp.activate(ignoringOtherApps: true)
            window?.makeKeyAndOrderFront(nil)
        } else {
            window?.orderFrontRegardless()
        }
    }

    static func closed() {
        DispatchQueue.main.async {
            let open = [settings, setup, tour, news].contains { $0?.isVisible == true }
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

    static func openTour() {
        // From the start, unless it's only brought to the front.
        if tour?.isVisible != true && tour?.isMiniaturized != true { StagePlayer.tour.go(0, fresh: true) }
        open(&tour, title: "Hovirka", plain: false) {
            AnyView(TourView(close: { Windows.tour?.close() }).environmentObject(Core.shared))
        }
        StagePlayer.tour.host = tour
        StagePlayer.tour.watchKeys()
    }

    static func openNews(activate: Bool = true) {
        if activate { Core.shared.then { tad_news_seen() } }
        if news?.isVisible != true && news?.isMiniaturized != true { StagePlayer.news.go(5, fresh: true) }
        open(&news, title: "Hovirka", plain: false, activate: activate) {
            AnyView(NewsView(close: { Windows.news?.close() }).environmentObject(Core.shared))
        }
        StagePlayer.news.host = news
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

/// After an update, by itself.
@_cdecl("tad_ui_open_news")
public func uiOpenNews() {
    MainActor.assumeIsolated { Windows.openNews(activate: false) }
}

// MARK: - Pieces

extension Color {
    /// One color for the light theme and another for the dark one.
    static func themed(light: NSColor, dark: NSColor) -> Color {
        Color(nsColor: NSColor(name: nil) { $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light })
    }

    // The system's green is too pale to read on a light background.
    static let ready = themed(light: NSColor(srgbRed: 0.07, green: 0.48, blue: 0.18, alpha: 1), dark: .systemGreen)
}

/// Opens a page in the user's browser.
func browse(_ address: String) {
    if let url = URL(string: address) { NSWorkspace.shared.open(url) }
}

/// The app's mark: the icon on a dark rounded square.
struct AppMark: View {
    var size: CGFloat
    var body: some View {
        RoundedRectangle(cornerRadius: size * 0.23, style: .continuous)
            // Lighter in the dark theme, where the square would be lost in the background.
            .fill(Color.themed(light: NSColor(srgbRed: 0.11, green: 0.11, blue: 0.12, alpha: 1), dark: NSColor(srgbRed: 0.23, green: 0.23, blue: 0.24, alpha: 1)))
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
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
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
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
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
                    Text(status(s)).font(.caption).foregroundStyle(s?.ready == true && s?.paused == false ? Color.ready : Color.secondary)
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
                MenuRow(title: "What’s new in \(s?.news ?? "")", shortcut: "", badge: s?.fresh ?? false) { Windows.openNews() }
                MenuRow(title: "Take the tour", shortcut: "") { Windows.openTour() }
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
    var badge = false
    let action: () -> Void
    @State private var hover = false

    var body: some View {
        Button(action: action) {
            HStack {
                Text(title)
                if badge {
                    Text("New").font(.caption2.weight(.semibold)).foregroundStyle(.white)
                        .padding(.horizontal, 7).padding(.vertical, 2)
                        .background(Capsule().fill(Color.accentColor))
                }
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
                Label("It works. Hovirka stays in the menu bar.", systemImage: "checkmark.circle.fill").foregroundStyle(Color.ready)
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

/// A field's text, and what of it has been saved.
struct Draft {
    var text = ""
    var saved = ""

    /// Takes the app's value, unless something else is being typed.
    mutating func take(_ value: String) {
        if text == saved { (text, saved) = (value, value) }
    }

    mutating func commit(_ save: (String) -> Void) {
        if text != saved {
            saved = text
            save(text)
        }
    }
}

/// A field that is saved when the user has finished: on Return, or on going elsewhere.
struct SavedField: View {
    let title: String
    var prompt = ""
    let value: String
    @Binding var draft: Draft
    let save: (String) -> Void
    @FocusState private var focused: Bool

    var body: some View {
        TextField(title, text: $draft.text, prompt: Text(verbatim: prompt))
            .labelsHidden()
            .textFieldStyle(.roundedBorder)
            .focused($focused)
            .onSubmit { draft.commit(save) }
            .onChange(of: focused) { on in if !on { draft.commit(save) } }
            // A click elsewhere in the window doesn't end the typing on a Mac, and neither does closing it.
            .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResignKeyNotification)) { _ in draft.commit(save) }
            .onReceive(NotificationCenter.default.publisher(for: NSWindow.willCloseNotification)) { _ in draft.commit(save) }
            .onAppear { draft.take(value) }
            .onChange(of: value) { new in draft.take(new) }
    }
}

/// Who rewrites.
struct ServicePicker: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Picker("Service", selection: Binding(
            get: { core.state?.service ?? 0 },
            set: { i in core.then { tad_set_service(Int32(i)) } }
        )) {
            Text("Claude").tag(0)
            Text("GPT").tag(1)
            Text("Other server").tag(2)
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .fixedSize()
    }
}

/// The app's messages are written to follow other words.
func sentence(_ text: String) -> String {
    text.prefix(1).uppercased() + text.dropFirst()
}

/// Rewriting with Claude, GPT or a server of the user's own, and what the user calls the app.
struct RewritingSection: View {
    @EnvironmentObject var core: Core
    @State private var key = ""
    @State private var address = Draft()
    @State private var model = Draft()
    @State private var name = Draft()

    var body: some View {
        let s = core.state
        let service = s?.service ?? 0
        Section {
            Explained(note: "End what you dictate with “Hovirka, make it friendlier”, or shorter, or in English. Everything else you say stays on this Mac.") {
                Toggle("Rewrite with AI", isOn: Binding(
                    get: { s?.cloud ?? false },
                    set: { on in core.then { tad_set_cloud(on) } }
                ))
            }
            HStack(spacing: 8) {
                AppMark(size: 24)
                Text(verbatim: "Hovirka + \(["Claude", "GPT", "your server"][min(max(service, 0), 2)])").fontWeight(.semibold)
                Spacer()
                ServicePicker()
            }
            if service == 2 {
                field("Address", prompt: "http://localhost:11434/v1", value: s?.server ?? "", draft: $address, save: setAddress)
                field("Model", prompt: "llama3.2", value: s?.model ?? "", draft: $model, save: setModel)
                if let e = s?.urlError, !e.isEmpty {
                    Text(verbatim: sentence(e)).font(.caption).foregroundStyle(.red)
                }
            }
            keyRow(s, service)
            if service == 2 { testRow(s) }
            nameRows(s)
        } header: {
            Text("Rewriting")
        } footer: {
            Text(verbatim: footer(s, service)).font(.caption).foregroundStyle(.secondary)
        }
        // A key typed for one service must not go to another.
        .onChange(of: service) { _ in key = "" }
        // Kept while it isn't saved, so that it can be tried again.
        .onChange(of: s?.keySaved) { saved in
            if saved == true { key = "" }
        }
    }

    func field(_ title: String, prompt: String, value: String, draft: Binding<Draft>, save: @escaping (String) -> Void) -> some View {
        HStack {
            Text(title)
            Spacer()
            SavedField(title: title, prompt: prompt, value: value, draft: draft, save: save).frame(width: 280)
        }
    }

    @ViewBuilder func keyRow(_ s: AppState?, _ service: Int) -> some View {
        let empty = key.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        HStack {
            Text("API key")
            Spacer()
            if s?.keySaved == true {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
                Text("Saved").foregroundStyle(.secondary)
                Button("Remove") { core.then { tad_remove_key(Int32(service)) } }
            } else {
                SecureField("API key", text: $key, prompt: Text(verbatim: service == 2 ? "Only if the server asks for one" : "sk-..."))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 240)
                    .onSubmit { saveKey(service) }
                // A server of one's own mostly needs none.
                if service != 2 || !empty {
                    Button("Save") { saveKey(service) }
                        .buttonStyle(.borderedProminent)
                        .disabled(empty)
                }
            }
        }
        .disabled(s?.keyBusy ?? false)
        if let problem = s?.keyError, !problem.isEmpty {
            Text(verbatim: problem).font(.caption).foregroundStyle(.red)
        }
    }

    @ViewBuilder func testRow(_ s: AppState?) -> some View {
        HStack {
            if s?.testing == true {
                ProgressView().controlSize(.small)
                Text("Testing…").foregroundStyle(.secondary)
            } else if s?.testOk == true {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
                Text("It answers").foregroundStyle(.secondary)
            } else if let e = s?.testError, !e.isEmpty {
                Text(verbatim: sentence(e)).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
            Spacer()
            Button("Test") {
                // What is still being typed counts too.
                address.commit(setAddress)
                model.commit(setModel)
                let typed = key
                if !typed.isEmpty { saveKey(2) }
                core.then { typed.withCString { tad_test($0) } }
            }
            .disabled(s?.testing == true || s?.keyBusy == true || address.text.isEmpty)
        }
    }

    @ViewBuilder func nameRows(_ s: AppState?) -> some View {
        Explained(note: "What you call it when you ask. “Hovirka” always works too.") {
            HStack {
                Text("Its name")
                Spacer()
                SavedField(title: "Its name", prompt: "Hovirka", value: s?.name ?? "", draft: $name, save: setName).frame(width: 150)
            }
        }
        if s?.nameShort == true {
            Text("At least three letters, or it would be heard by chance.").font(.caption).foregroundStyle(.secondary)
        }
        ForEach(s?.names ?? []) { n in
            HStack {
                Text(n.langName)
                Spacer()
                if s?.saying == n.lang {
                    ProgressView().controlSize(.small)
                    Text("Listening…").foregroundStyle(.secondary)
                } else {
                    if !n.problem.isEmpty {
                        Text(verbatim: n.problem).font(.caption).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
                    }
                    Group {
                        if n.heard.isEmpty {
                            Button("Say it") { say(n.lang) }
                        } else {
                            Button { say(n.lang) } label: {
                                HStack(spacing: 6) {
                                    Circle().fill(Color.ready).frame(width: 8, height: 8)
                                    Text(verbatim: "Heard “\(n.heard)”").foregroundStyle(.secondary)
                                }
                            }
                            .buttonStyle(.plain)
                            .help("Say it again")
                        }
                    }
                    .disabled(s?.saying.isEmpty == false)
                }
            }
        }
        if s?.names.isEmpty == false {
            Text("Say the name once in each of your languages, and Hovirka learns how it’s heard.").font(.caption).foregroundStyle(.secondary)
        }
    }

    /// Where the text goes, honestly.
    func footer(_ s: AppState?, _ service: Int) -> String {
        if service == 0 { return "The text of that dictation goes to Anthropic, with your API key and at your cost. Get a key at platform.claude.com." }
        if service == 1 { return "The text of that dictation goes to OpenAI, with your API key and at your cost. Get a key at platform.openai.com." }
        let what = "For any server that understands OpenAI’s format, such as Ollama."
        guard let s, !s.server.isEmpty else { return what }
        if s.staysHere { return what + " This address is on your Mac, so the text stays there." }
        return s.urlError.isEmpty ? what + " The text of that dictation goes to the server at this address." : what
    }

    func saveKey(_ service: Int) {
        core.then { key.withCString { tad_save_key(Int32(service), $0) } }
    }

    func setAddress(_ text: String) {
        core.then { text.withCString { tad_set_server($0) } }
    }

    func setModel(_ text: String) {
        core.then { text.withCString { tad_set_model($0) } }
    }

    func setName(_ text: String) {
        core.then { text.withCString { tad_set_name($0) } }
    }

    func say(_ lang: String) {
        name.commit(setName)
        core.then { lang.withCString { tad_say_name($0) } }
    }
}

/// The tour, the news, and a way to reach the authors.
struct HelpSection: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Section("Help") {
            HStack {
                Text("What Hovirka can do")
                Spacer()
                Button("Take the tour") { Windows.openTour() }
            }
            HStack {
                Text(verbatim: "What’s new in \(core.state?.news ?? "")")
                Spacer()
                Button("Show") { Windows.openNews() }
            }
            Explained(note: "A question, an idea or a problem: @jstginger on Telegram. It opens in your browser, and nothing is sent by itself.") {
                HStack {
                    Text("Write to us")
                    Spacer()
                    Button("Open Telegram") { browse("https://t.me/jstginger") }
                }
            }
        }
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
                    // One added in the tour, which the text here would otherwise overwrite.
                    .onChange(of: s?.added) { _ in snippets = core.state?.snippets ?? "" }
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

            HelpSection()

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

// MARK: - The stage of the tour and of "What's new"

struct StageWord: Decodable, Equatable {
    let text: String
    // 0 plain, 1 a command, 2 may still change, 3 won't be typed.
    let look: Int
}

/// What the stage shows at one moment: `demo::View`.
struct StagePicture: Decodable, Equatable {
    let demo: Int
    let typed: String
    let words: [StageWord]
    let lang: String
    let lit: Bool
    let loud: Double
    let hint: String
    let moving: Bool
}

/// Asks the app what to draw, about 30 times a second while something moves and the window can be seen.
@MainActor
final class StagePlayer: ObservableObject {
    static let tour = StagePlayer(window: 0)
    static let news = StagePlayer(window: 1)

    let window: Int32
    @Published private(set) var picture: StagePicture?
    /// For the wave.
    @Published private(set) var time = 0.0
    @Published private(set) var step = 0
    /// The user's own snippet, as they type it.
    var say = ""
    var types = ""
    weak var host: NSWindow?
    private var timer: Timer?
    private var keys: Any?

    init(window: Int32) {
        self.window = window
    }

    /// The tour's step, or 5 for the news. `fresh` when the window opens.
    func go(_ to: Int, fresh: Bool = false) {
        step = to
        tad_stage_open(window, Int32(to), NSWorkspace.shared.accessibilityDisplayShouldReduceMotion, fresh)
        look()
    }

    func play(_ demo: Int) {
        tad_stage_play(window, Int32(demo))
        look()
    }

    func press(_ down: Bool) {
        if down { tad_stage_press(window) } else { tad_stage_release(window) }
        look()
    }

    func look() {
        picture = take(say.withCString { s in types.withCString { t in tad_stage_view(window, s, t) } })
        if picture?.moving != true {
            timer?.invalidate()
            timer = nil
        } else if timer == nil {
            let t = Timer(timeInterval: 1.0 / 30, repeats: true) { _ in
                MainActor.assumeIsolated { self.tick() }
            }
            RunLoop.main.add(t, forMode: .common)
            timer = t
        }
    }

    private func tick() {
        // Closed: nothing to draw until it opens again, which starts over.
        if let w = host, !w.isVisible, !w.isMiniaturized, !NSApp.isHidden {
            timer?.invalidate()
            timer = nil
            return
        }
        if host?.occlusionState.contains(.visible) == false { return }
        time = Date.timeIntervalSinceReferenceDate
        look()
    }

    /// Space and Return press the key on the stage, in the steps that have one.
    func watchKeys() {
        if keys != nil { return }
        keys = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .keyUp]) { event in
            let taken = MainActor.assumeIsolated { StagePlayer.tour.takes(event) }
            return taken ? nil : event
        }
    }

    private func takes(_ event: NSEvent) -> Bool {
        // Space, Return and Enter, without a shortcut's modifiers.
        guard let host, event.window === host, step < 2, [49, 36, 76].contains(Int(event.keyCode)),
              event.modifierFlags.intersection([.command, .control, .option]).isEmpty else { return false }
        if event.type == .keyUp {
            press(false)
        } else if !event.isARepeat {
            press(true)
        }
        return true
    }
}

/// The stage is dark in both themes.
enum StageColor {
    static let night = Color(red: 10 / 255, green: 22 / 255, blue: 48 / 255)
    static let text = Color(red: 250 / 255, green: 250 / 255, blue: 252 / 255)
    static let pale = Color(red: 170 / 255, green: 188 / 255, blue: 222 / 255)
    static let wave = Color(red: 90 / 255, green: 200 / 255, blue: 250 / 255)
    static let chip = Color(red: 23 / 255, green: 38 / 255, blue: 74 / 255)
    static let line = Color(red: 42 / 255, green: 59 / 255, blue: 99 / 255)
    static let ink = Color(red: 0.1, green: 0.1, blue: 0.1)
    static let caret = Color(red: 0, green: 0.4, blue: 0.75)
}

struct Wave: Shape {
    let loud: Double
    let time: Double

    func path(in rect: CGRect) -> Path {
        var path = Path()
        let t = time * 1000
        for k in 0...60 {
            let x = Double(k) / 60
            let envelope = pow(max(sin(Double.pi * x), 0), 1.6)
            let swing = 0.75 * sin(x * 21 - t / 90) + 0.25 * sin(x * 9 + t / 140)
            let point = CGPoint(x: rect.minX + CGFloat(x) * rect.width, y: rect.midY - CGFloat(envelope * loud * 10 * swing))
            if k == 0 { path.move(to: point) } else { path.addLine(to: point) }
        }
        return path
    }
}

/// The program's text box, the words and the wave, with the key or the choices under them.
struct StageBoard<Under: View>: View {
    @ObservedObject var player: StagePlayer
    let keyName: String
    @ViewBuilder var under: Under

    var body: some View {
        let p = player.picture
        VStack(spacing: 0) {
            (Text(verbatim: p?.typed ?? "") + Text(verbatim: "|").foregroundColor(StageColor.caret))
                .font(.system(size: 15))
                .foregroundStyle(StageColor.ink)
                .lineLimit(4)
                .frame(width: 332, alignment: .topLeading)
                .frame(minHeight: 44, alignment: .topLeading)
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .background(RoundedRectangle(cornerRadius: 9).fill(StageColor.text))
                .accessibilityHidden(true)
            Spacer(minLength: 0)
            VStack(spacing: 6) {
                line(p?.words ?? [])
                    .font(.system(size: 19, weight: .medium))
                    .multilineTextAlignment(.center)
                    .lineLimit(2)
                    .frame(minHeight: 26)
                HStack(spacing: 12) {
                    Text(verbatim: p?.lang ?? "")
                    Wave(loud: p?.loud ?? 0, time: player.time)
                        .stroke(LinearGradient(stops: [
                            .init(color: StageColor.wave.opacity(0), location: 0),
                            .init(color: StageColor.wave, location: 0.2),
                            .init(color: StageColor.wave, location: 0.8),
                            .init(color: StageColor.wave.opacity(0), location: 1),
                        ], startPoint: .leading, endPoint: .trailing), style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
                        .frame(width: 200, height: 24)
                    Text(verbatim: keyName).foregroundStyle((p?.loud ?? 0) >= 0.2 ? StageColor.wave : StageColor.pale)
                }
                .font(.system(size: 13))
                .foregroundStyle(StageColor.pale)
            }
            .foregroundStyle(StageColor.text)
            .accessibilityHidden(true)
            Spacer(minLength: 0)
            under.frame(height: 44)
        }
        .padding(.horizontal, 22)
        .padding(.top, 24)
        .padding(.bottom, 20)
        .frame(maxWidth: .infinity)
        .frame(height: 300)
        .background(StageColor.night)
    }

    func line(_ words: [StageWord]) -> Text {
        var all = Text(verbatim: "")
        for (i, w) in words.enumerated() {
            let color = w.look == 1 ? StageColor.wave : w.look == 0 ? StageColor.text : StageColor.pale
            all = all + Text(verbatim: i == 0 ? w.text : " " + w.text).foregroundColor(color).strikethrough(w.look == 3)
        }
        return all
    }
}

/// The key drawn on the stage, held with the mouse.
struct StageKey: View {
    let name: String
    let lit: Bool
    let press: (Bool) -> Void
    @State private var held = false

    var body: some View {
        Text(verbatim: name)
            .font(.system(size: 15, weight: .semibold))
            .foregroundStyle(lit ? StageColor.night : StageColor.text)
            .padding(.horizontal, 16)
            .frame(minWidth: 120, minHeight: 44)
            .background(RoundedRectangle(cornerRadius: 9).fill(lit ? StageColor.wave : StageColor.chip))
            .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(lit ? StageColor.wave : StageColor.line))
            .offset(y: lit ? 2 : 0)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { _ in
                    if !held {
                        held = true
                        press(true)
                    }
                }
                .onEnded { _ in
                    held = false
                    press(false)
                })
            .accessibilityAddTraits(.isButton)
            .accessibilityAction {
                press(true)
                press(false)
            }
    }
}

struct Chip: Identifiable {
    let id: Int
    let label: String
}

/// The choice of what the stage plays.
struct Chips: View {
    @ObservedObject var player: StagePlayer
    let chips: [Chip]

    var body: some View {
        HStack(spacing: 8) {
            ForEach(chips) { c in
                let on = player.picture?.demo == c.id
                Button {
                    player.play(c.id)
                } label: {
                    Text(c.label)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(on ? StageColor.night : StageColor.text)
                        .padding(.horizontal, 13)
                        .frame(height: 32)
                        .background(Capsule().fill(on ? StageColor.wave : StageColor.chip))
                        .overlay(Capsule().strokeBorder(on ? StageColor.wave : StageColor.line))
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
    }
}

/// A switch of the app's, with its name and what it does.
struct SwitchRow: View {
    let title: String
    var note = ""
    let isOn: Binding<Bool>

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).fontWeight(note.isEmpty ? .regular : .semibold)
                if !note.isEmpty { Text(note).font(.callout).foregroundStyle(.secondary) }
            }
            Spacer()
            Toggle(title, isOn: isOn).labelsHidden().toggleStyle(.switch)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(minHeight: 40)
    }
}

/// The key of the user's first language, which the stage shows.
func stageKey(_ s: AppState?) -> String {
    s?.binds.first?.keyName ?? "Right Option"
}

// MARK: - The tour

struct TourView: View {
    @EnvironmentObject var core: Core
    @ObservedObject private var player = StagePlayer.tour
    let close: () -> Void
    @State private var phrase = ""
    @State private var full = ""
    // What "Add" added last, so that it isn't added twice.
    @State private var added = ""
    @State private var callIt = Draft()

    private let titles = ["Hold, speak, let go", "Or keep your hands free", "Say the line breaks too", "Teach it your words", "Rewrite with AI"]

    var body: some View {
        let s = core.state
        let step = player.step
        VStack(spacing: 0) {
            StageBoard(player: player, keyName: stageKey(s)) {
                if step < 2 {
                    HStack(spacing: 8) {
                        StageKey(name: stageKey(s), lit: player.picture?.lit ?? false) { down in player.press(down) }
                        Text(verbatim: player.picture?.hint ?? "")
                            .font(.system(size: 13, weight: .medium))
                            .foregroundStyle(StageColor.pale)
                            .frame(width: 190, alignment: .leading)
                    }
                } else {
                    Chips(player: player, chips: chips(step))
                }
            }
            VStack(spacing: 14) {
                VStack(spacing: 8) {
                    Text(titles[min(max(step, 0), 4)]).font(.system(size: 20, weight: .bold))
                    Text(verbatim: subtitle(step, s)).foregroundStyle(.secondary).multilineTextAlignment(.center)
                        .frame(maxWidth: 380)
                        .fixedSize(horizontal: false, vertical: true)
                }
                card(step, s)
                Spacer(minLength: 0)
                footer(step)
            }
            .padding(24)
            .frame(height: 330)
        }
        .frame(width: 560)
        // What is switched or chosen here, or in the settings, is played.
        .onChange(of: s?.commands) { _ in
            if player.step == 2 { player.play(player.picture?.demo == 4 ? 4 : 2) }
        }
        .onChange(of: s?.fillers) { _ in
            if player.step == 2 { player.play(3) }
        }
        .onChange(of: s?.name) { _ in replay() }
        .onChange(of: s?.service) { _ in replay() }
        .onChange(of: phrase) { text in
            player.say = text
            if player.step == 3 { player.play(7) }
        }
        .onChange(of: full) { text in
            player.types = text
            if player.step == 3 { player.play(7) }
        }
        // The release of a held key goes elsewhere with the focus.
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResignKeyNotification)) { _ in player.press(false) }
    }

    func replay() {
        if player.step == 4, let demo = player.picture?.demo { player.play(demo) }
    }

    func chips(_ step: Int) -> [Chip] {
        switch step {
        case 2: return [Chip(id: 2, label: "New line"), Chip(id: 3, label: "Um"), Chip(id: 4, label: "Undo that")]
        case 3: return [Chip(id: 5, label: "A name"), Chip(id: 6, label: "A snippet"), Chip(id: 7, label: "Yours")]
        default: return [Chip(id: 8, label: "Friendlier"), Chip(id: 9, label: "Shorter"), Chip(id: 10, label: "In English")]
        }
    }

    func subtitle(_ step: Int, _ s: AppState?) -> String {
        switch step {
        case 0: return "Hold \(stageKey(s)) in any app and talk. Your words are typed at the cursor when you let go."
        case 1: return "Tap the key twice and talk without holding it. One more press finishes."
        case 2: return "“New line”, “new paragraph” and “undo that” do what they say. “Um” can be left out."
        case 3: return "Names it should know, and short phrases that stand for longer texts. Add one of yours."
        default: return "End with a request, and call it any name you like: Hovirka, Jarvis, Max."
        }
    }

    @ViewBuilder func card(_ step: Int, _ s: AppState?) -> some View {
        switch step {
        case 0:
            if let b = s?.binds.first {
                Card {
                    HStack(spacing: 10) {
                        KeyCap(bind: b)
                        Text(b.langName)
                        Spacer()
                        LanguageStatus(bind: b)
                    }
                    .padding(.horizontal, 12)
                    .frame(minHeight: 40)
                }
            }
        case 1:
            Card {
                SwitchRow(title: "Hands-free", isOn: Binding(
                    get: { s?.handsFree ?? false },
                    set: { on in core.then { tad_set_hands_free(on) } }
                ))
            }
        case 2:
            Card {
                SwitchRow(title: "Spoken commands", isOn: Binding(
                    get: { s?.commands ?? false },
                    set: { on in core.then { tad_set_commands(on) } }
                ))
                Divider().padding(.leading, 12)
                SwitchRow(title: "Leave out “um”", isOn: Binding(
                    get: { s?.fillers ?? false },
                    set: { on in core.then { tad_set_fillers(on) } }
                ))
            }
        case 3:
            snippetCard
        default:
            rewriteCard(s)
        }
    }

    var snippetCard: some View {
        Card {
            HStack(spacing: 8) {
                TextField("Phrase", text: $phrase, prompt: Text("my address"))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 140)
                Image(systemName: "arrow.right").foregroundStyle(.secondary).accessibilityHidden(true)
                TextField("Text", text: $full, prompt: Text("12 Garden Street, Kyiv"))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                Button("Add") {
                    let ok = phrase.withCString { p in full.withCString { f in tad_add_snippet(p, f) } }
                    if ok {
                        added = phrase + "\n" + full
                        core.refresh()
                        player.play(7)
                    }
                }
                .disabled(phrase.trimmingCharacters(in: .whitespaces).isEmpty || phrase.contains("=")
                    || full.trimmingCharacters(in: .whitespaces).isEmpty || added == phrase + "\n" + full)
            }
            .padding(12)
        }
    }

    func rewriteCard(_ s: AppState?) -> some View {
        let service = s?.service ?? 0
        let note: String
        if service == 2 {
            note = s?.staysHere == true
                ? "The text of that dictation stays on this Mac, and your voice too."
                : "Only the text of that dictation goes to your server, never your voice."
        } else {
            note = "Needs your own API key. Only the text of that dictation goes to \(service == 1 ? "OpenAI" : "Anthropic"), never your voice."
        }
        return Card {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    ServicePicker()
                    Spacer()
                    Button("Set it up…") { Windows.openSettings() }
                }
                HStack {
                    Text("Call it")
                    Spacer()
                    SavedField(title: "Call it", prompt: "Hovirka", value: s?.name ?? "", draft: $callIt, save: { text in
                        core.then { text.withCString { tad_set_name($0) } }
                    })
                    .frame(width: 160)
                }
                Text(verbatim: note).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            .padding(12)
        }
    }

    func footer(_ step: Int) -> some View {
        ZStack {
            HStack(spacing: 7) {
                ForEach(0..<5, id: \.self) { i in
                    Capsule().fill(i == step ? Color.accentColor : Color.primary.opacity(0.2)).frame(width: i == step ? 16 : 7, height: 7)
                }
            }
            .accessibilityElement()
            .accessibilityLabel("Step \(step + 1) of 5")
            HStack {
                if step < 4 {
                    Button("Skip", action: close).buttonStyle(.link)
                }
                Spacer()
                if step > 0 {
                    Button("Back") { player.go(step - 1) }
                }
                // Not the window's default button, as Return presses the key on the stage.
                Button(step < 4 ? "Next" : "Done") {
                    if step < 4 { player.go(step + 1) } else { close() }
                }
                .buttonStyle(.borderedProminent)
            }
        }
    }
}

// MARK: - What's new

struct NewsView: View {
    @EnvironmentObject var core: Core
    let close: () -> Void

    var body: some View {
        let s = core.state
        VStack(spacing: 0) {
            StageBoard(player: StagePlayer.news, keyName: stageKey(s)) {
                Chips(player: StagePlayer.news, chips: [
                    Chip(id: 8, label: "Rewrite"), Chip(id: 1, label: "Hands-free"), Chip(id: 2, label: "New line"),
                    Chip(id: 4, label: "Undo"), Chip(id: 6, label: "Snippet"),
                ])
            }
            VStack(spacing: 16) {
                VStack(spacing: 8) {
                    Text(verbatim: "New in Hovirka \(s?.news ?? "")").font(.system(size: 20, weight: .bold))
                    Text("End a dictation with a request, and it’s rewritten or translated. Everything here is off until you want it.")
                        .foregroundStyle(.secondary).multilineTextAlignment(.center)
                        .frame(maxWidth: 400)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Card {
                    row("Rewrite with AI", "With Claude, GPT or a server of your own.", "Set it up…")
                    Divider().padding(.leading, 12)
                    SwitchRow(title: "Hands-free", note: "Tap the key twice, then speak without holding it.", isOn: Binding(
                        get: { s?.handsFree ?? false },
                        set: { on in core.then { tad_set_hands_free(on) } }
                    ))
                    Divider().padding(.leading, 12)
                    SwitchRow(title: "Spoken commands", note: "Say “new line”, “new paragraph” or “undo that”.", isOn: Binding(
                        get: { s?.commands ?? false },
                        set: { on in core.then { tad_set_commands(on) } }
                    ))
                    Divider().padding(.leading, 12)
                    row("Undo key", "One press takes back what was just dictated.", "Choose a key…")
                    Divider().padding(.leading, 12)
                    row("Snippets and app rules", "A phrase for a longer text; a style for each app.", "Add some…")
                }
                HStack(spacing: 14) {
                    Button("All changes") { browse("https://github.com/Dmytrokain/hovirka/releases") }.buttonStyle(.link)
                    Button("Take the tour") {
                        Windows.openTour()
                        close()
                    }
                    .buttonStyle(.link)
                    Spacer()
                    Button("Got it", action: close).keyboardShortcut(.defaultAction)
                }
            }
            .padding(24)
        }
        .frame(width: 560)
        .onChange(of: s?.commands) { _ in
            if let demo = StagePlayer.news.picture?.demo, demo == 2 || demo == 4 { StagePlayer.news.play(demo) }
        }
    }

    /// Something that is set up in the settings.
    func row(_ title: String, _ note: String, _ button: String) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).fontWeight(.semibold)
                Text(note).font(.callout).foregroundStyle(.secondary)
            }
            Spacer()
            Button(button) { Windows.openSettings() }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}
