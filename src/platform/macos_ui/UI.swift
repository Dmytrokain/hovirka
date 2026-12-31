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
    let keyName: String
    // Not the key this place gets at first.
    let custom: Bool
    let lang: String
    let langName: String
    let status: String
    let progress: Double
    let error: String
    let mb: Int
    var id: String { lang }

    /// The key as it's printed on a Mac keyboard. A combination, and most keys, are their names.
    var glyph: String {
        switch keyName {
        case "Right Option", "Left Option": return "⌥"
        case "Right Command", "Left Command": return "⌘"
        case "Right Control", "Left Control": return "⌃"
        case "Right Shift", "Left Shift": return "⇧"
        default: return keyName
        }
    }
    var side: String { glyph == keyName ? "" : keyName.hasPrefix("Right ") ? "right" : "left" }
    /// As said in a sentence.
    var spoken: String { glyph == keyName ? keyName : "\(glyph) \(keyName)" }
}

/// What the window says under a hotkey.
struct KeyNoteState: Decodable, Equatable {
    let slot: Int32
    let text: String
    let bad: Bool
    let swap: Bool
}

struct Style: Decodable, Equatable {
    let name: String
    let how: String
}

/// The last "Try it".
struct Trial: Decodable, Equatable {
    let name: String
    let how: String
    let said: String
    let busy: Bool
    let answer: String
    let error: String
}

/// How the words on screen look: `Look`. Colors are "#rrggbb".
struct LookState: Decodable, Equatable {
    let theme: Int
    // The one chosen, and the one shown, which can be read on the theme.
    let color: String
    let accent: String
    let button: String
    let size: Int
    let lines: Int
    let solid: Bool
    let place: Int
    let wave: Bool
    let tags: Bool
    // 0 like the system, 1 light, 2 dark.
    let windows: Int
}

struct ThemeInfo: Decodable, Identifiable {
    let id: String
    let name: String
    let back: String
    let text: String
    let pale: String
    let accent: String
    let button: String
}

struct Swatch: Decodable, Identifiable {
    let name: String
    let color: String
    var id: String { color }
}

struct Looks: Decodable {
    let themes: [ThemeInfo]
    let swatches: [Swatch]
    let places: [String]
    let sizes: [Double]
}

struct AppState: Decodable, Equatable {
    let ready: Bool
    let listening: Bool
    let permitted: Bool
    let languagesReady: Bool
    let paused: Bool
    let permissions: [Permission]
    let binds: [Bind]
    // Whether there is a key left for another language.
    let canAdd: Bool
    let live: Bool
    let words: String
    let mic: String
    let autostart: Bool
    let lastText: String
    let unused: Int
    let handsFree: Bool
    let commands: Bool
    let fillers: Bool
    // Empty for none.
    let undoName: String
    let snippets: String
    let rules: String
    let cloud: Bool
    let styles: [Style]
    let trial: Trial?
    // The slot whose key is being chosen, what is held so far, and what there is to say.
    let recording: Int32?
    let holding: String
    let note: KeyNoteState?
    let look: LookState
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
    lazy var looks: Looks? = take(tad_looks())
    private var timer: Timer?

    func start() {
        refresh()
        // The keys go back as soon as the window is left or closed.
        for name in [NSWindow.didResignKeyNotification, NSWindow.willCloseNotification] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { _ in
                MainActor.assumeIsolated { Core.shared.stopRecording() }
            }
        }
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
            appearance()
        }
    }

    /// "Light or dark" is for all the windows.
    private func appearance() {
        let windows = state?.look.windows ?? 0
        let want: NSAppearance.Name? = windows == 1 ? .aqua : windows == 2 ? .darkAqua : nil
        if NSApp.appearance?.name != want {
            NSApp.appearance = want.flatMap { NSAppearance(named: $0) }
        }
    }

    func stopRecording() {
        if state?.recording != nil { then { tad_record_stop() } }
    }

    func setLook(_ name: String, _ value: String) {
        then { name.withCString { n in value.withCString { v in tad_set_look(n, v) } } }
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
        let host = NSHostingController(rootView: PopoverView().environmentObject(Core.shared).modifier(Themed()))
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
            let host = NSHostingController(rootView: make().modifier(Themed()))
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

    static func openSettings(tab: SettingsTab? = nil) {
        if let tab { Tabs.shared.tab = tab }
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

@_cdecl("tad_ui_refresh")
public func uiRefresh() {
    MainActor.assumeIsolated { Core.shared.refresh() }
}

// MARK: - Pieces

extension Color {
    /// From "#rrggbb".
    init(hex: String) {
        let n = Int(hex.dropFirst(), radix: 16) ?? 0
        self.init(.sRGB, red: Double(n >> 16 & 255) / 255, green: Double(n >> 8 & 255) / 255, blue: Double(n & 255) / 255, opacity: 1)
    }

    var hex: String {
        guard let c = NSColor(self).usingColorSpace(.sRGB) else { return "" }
        let byte = { (v: CGFloat) -> Int in min(max(Int((v * 255).rounded()), 0), 255) }
        return String(format: "#%02x%02x%02x", byte(c.redComponent), byte(c.greenComponent), byte(c.blueComponent))
    }
}

private struct ThemeColorKey: EnvironmentKey {
    static let defaultValue = Color.accentColor
}

extension EnvironmentValues {
    /// The theme's color for buttons, switches and what is chosen.
    var themeColor: Color {
        get { self[ThemeColorKey.self] }
        set { self[ThemeColorKey.self] = newValue }
    }
}

/// Paints a window with the theme.
struct Themed: ViewModifier {
    @ObservedObject private var core = Core.shared

    func body(content: Content) -> some View {
        let color = core.state.map { Color(hex: $0.look.button) } ?? Color.accentColor
        content.tint(color).environment(\.themeColor, color)
    }
}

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

/// A hotkey as a button: click, then press the new one.
struct KeyButton: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor
    let slot: Int32
    let name: String
    let label: String

    var body: some View {
        let on = core.state?.recording == slot
        let held = core.state?.holding ?? ""
        Button {
            core.then { tad_record(slot) }
        } label: {
            Text(verbatim: on ? (held.isEmpty ? "Press a key…" : held) : name)
                .fontWeight(.semibold)
                .lineLimit(1)
                .minimumScaleFactor(0.6)
                .frame(width: 150)
        }
        .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(on ? themeColor : Color.clear, lineWidth: 2))
        .accessibilityLabel("\(label): \(name). Click to change")
    }
}

/// Why a key can't be used, or what to know about it.
struct KeyNote: View {
    @EnvironmentObject var core: Core
    let slot: Int32

    var body: some View {
        if let n = core.state?.note, n.slot == slot {
            HStack(spacing: 12) {
                Text(verbatim: n.text).font(.callout).foregroundStyle(n.bad ? Color.red : Color.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                if n.swap {
                    Button("Swap them") { core.then { tad_swap_keys() } }
                }
            }
        }
    }
}

/// One language: its status, its key, and a way to remove it.
struct LanguageRow: View {
    @EnvironmentObject var core: Core
    let bind: Bind
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                Text(bind.langName)
                Spacer()
                LanguageStatus(bind: bind)
                if bind.custom {
                    Button("Reset") { core.then { tad_reset_key(bind.index) } }.buttonStyle(.link)
                }
                KeyButton(slot: bind.index, name: bind.keyName, label: bind.langName)
                Button {
                    core.then { tad_remove_language(bind.index) }
                } label: {
                    Image(systemName: "xmark").foregroundStyle(.secondary)
                }
                .buttonStyle(.borderless)
                .help("Remove \(bind.langName)")
                .accessibilityLabel("Remove \(bind.langName)")
            }
            KeyNote(slot: bind.index)
        }
    }
}

/// How hotkeys are chosen.
let keyHint = "Click a key, then press the one you want, or several together, such as Control + Option + Space. Esc cancels."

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
    @Environment(\.themeColor) private var themeColor
    @State private var hover = false

    var body: some View {
        Button(action: action) {
            HStack {
                Text(title)
                if badge {
                    Text("New").font(.caption2.weight(.semibold)).foregroundStyle(.white)
                        .padding(.horizontal, 7).padding(.vertical, 2)
                        .background(Capsule().fill(themeColor))
                }
                Spacer()
                Text(shortcut).foregroundStyle(hover ? .white.opacity(0.85) : .secondary)
            }
            .foregroundStyle(hover ? .white : .primary)
            .padding(.horizontal, 8)
            .frame(height: 26)
            .background(RoundedRectangle(cornerRadius: 5).fill(hover ? themeColor : .clear))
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

// MARK: - Settings

/// The switches for how dictation works.
struct DictationSection: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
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
            // Nor does going to another tab.
            .onDisappear { draft.commit(save) }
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
    // Whether a new key is being typed in place of the saved one.
    @State private var changing = false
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
        .onChange(of: service) { _ in (key, changing) = ("", false) }
        // Kept while it isn't saved, so that it can be tried again.
        .onChange(of: s?.keySaved) { saved in
            if saved == true { key = "" }
        }
        .onChange(of: s?.keyBusy) { busy in
            if busy == false && core.state?.keyError.isEmpty == true && changing { (key, changing) = ("", false) }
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
            if s?.keySaved == true && !changing {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.ready)
                Text("Saved").foregroundStyle(.secondary)
                Button("Change…") { changing = true }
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
                if changing {
                    Button("Remove") {
                        changing = false
                        core.then { tad_remove_key(Int32(service)) }
                    }
                    Button("Cancel") { (key, changing) = ("", false) }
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
        // The key is kept for the address, which may still be in its field.
        if service == 2 { address.commit(setAddress) }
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

enum SettingsTab: CaseIterable {
    case languages, dictation, words, ai, look, help

    var title: String {
        switch self {
        case .languages: return "Languages"
        case .dictation: return "Dictation"
        case .words: return "Words"
        case .ai: return "AI"
        case .look: return "Look"
        case .help: return "Help"
        }
    }
}

/// The tab of the settings, which "What's new" and the tour can choose.
@MainActor
final class Tabs: ObservableObject {
    static let shared = Tabs()
    @Published var tab = SettingsTab.languages
}

struct TabBar: View {
    @ObservedObject var tabs: Tabs
    @Environment(\.themeColor) private var themeColor

    var body: some View {
        HStack(spacing: 6) {
            ForEach(SettingsTab.allCases, id: \.self) { t in
                let on = tabs.tab == t
                Button {
                    tabs.tab = t
                } label: {
                    Text(t.title).fontWeight(on ? .semibold : .regular).foregroundStyle(on ? Color.primary : Color.secondary)
                        .padding(.bottom, 7)
                        .overlay(alignment: .bottom) { Rectangle().fill(on ? themeColor : Color.clear).frame(height: 2) }
                        .padding(.horizontal, 8)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
            Spacer()
        }
        .padding(.horizontal, 20)
        .padding(.top, 10)
    }
}

/// The permissions, which are in Dictation, and on every tab while one is missing.
struct PermissionsSection: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Section("Permissions") {
            ForEach(core.state?.permissions ?? []) { p in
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
    }
}

struct LanguagesTab: View {
    @EnvironmentObject var core: Core
    @State private var adding = false

    var body: some View {
        let s = core.state
        Form {
            if s?.permitted == false { PermissionsSection() }
            Section {
                ForEach(s?.binds ?? []) { b in LanguageRow(bind: b) }
                Button("Add Language…") { adding = true }
                    .disabled(s?.canAdd == false)
            } header: {
                Text("Languages and their keys")
            } footer: {
                Text(verbatim: keyHint).font(.caption).foregroundStyle(.secondary)
            }
            Section {
                undoRow(s?.undoName ?? "")
            } header: {
                Text("Undo key")
            } footer: {
                Text("Hold a language’s key, or all keys of its combination, while you speak. Hands-free: tap them twice.").font(.caption).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .sheet(isPresented: $adding) { LanguagePicker().environmentObject(core).modifier(Themed()) }
        .onDisappear { core.stopRecording() }
    }

    func undoRow(_ name: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                Text("Takes back what was just dictated")
                Spacer()
                if !name.isEmpty {
                    Button("None") { core.then { tad_reset_key(-1) } }.buttonStyle(.link)
                }
                KeyButton(slot: -1, name: name.isEmpty ? "None" : name, label: "Undo key")
            }
            KeyNote(slot: -1)
        }
        .help("Press it to delete what was just dictated, if you haven’t typed or clicked since. Option, Command or Control acts when let go by itself.")
    }
}

struct DictationTab: View {
    @EnvironmentObject var core: Core

    var body: some View {
        let s = core.state
        Form {
            if s?.permitted == false { PermissionsSection() }
            DictationSection()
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
            if s?.permitted != false { PermissionsSection() }
            if let n = s?.unused, n > 0 {
                Section("Storage") {
                    HStack {
                        Text("Languages you no longer use")
                        Spacer()
                        Button("Delete \(n) Download\(n == 1 ? "" : "s")") { core.then { tad_delete_unused() } }
                    }
                }
            }
        }
        .formStyle(.grouped)
        .onAppear { core.loadMicrophones() }
    }
}

struct WordsTab: View {
    @EnvironmentObject var core: Core
    // As typed: the app leaves out empty lines, which would be in the way while typing.
    @State private var words = ""
    @State private var snippets = ""
    @State private var rules = ""

    var body: some View {
        let s = core.state
        Form {
            if s?.permitted == false { PermissionsSection() }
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
        }
        .formStyle(.grouped)
        .onAppear {
            words = core.state?.words ?? ""
            snippets = core.state?.snippets ?? ""
            rules = core.state?.rules ?? ""
        }
    }
}

// MARK: - Own styles

/// A style as it's being written.
struct StyleDraft: Identifiable {
    let id: Int
    var name: String
    var how: String

    /// As they are saved: one line each, and no "=" in a name, which parts it from the rest.
    var savedName: String { oneLine(name.replacingOccurrences(of: "=", with: " ")) }
    var savedHow: String { oneLine(how) }

    private func oneLine(_ text: String) -> String {
        text.components(separatedBy: .newlines).joined(separator: " ").trimmingCharacters(in: .whitespaces)
    }
}

struct StylesSections: View {
    @EnvironmentObject var core: Core
    @Environment(\.themeColor) private var themeColor
    @State private var drafts: [StyleDraft] = []
    @State private var chosen: Int?
    @State private var last = 0
    @State private var loaded = false

    var body: some View {
        Section {
            ForEach(drafts) { d in row(d) }
            Button("+ Add a style", action: add).buttonStyle(.link)
        } header: {
            Text("Your styles")
        } footer: {
            if chosen == nil { hint }
        }
        .onAppear(perform: load)
        if let d = drafts.first(where: { $0.id == chosen }) {
            editor(d)
        }
    }

    var hint: some View {
        Text("Say the name of a style after “Hovirka”. Works in every language: name it the way you’d say it.").font(.caption).foregroundStyle(.secondary)
    }

    func row(_ d: StyleDraft) -> some View {
        Button {
            chosen = d.id
        } label: {
            HStack(spacing: 12) {
                Text(verbatim: d.name.isEmpty ? "New style" : d.name).fontWeight(.semibold)
                    .foregroundStyle(d.id == chosen ? themeColor : Color.primary)
                    .lineLimit(1)
                Spacer()
                Text(verbatim: d.how).foregroundStyle(.secondary).lineLimit(1)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(d.id == chosen ? .isSelected : [])
    }

    func editor(_ d: StyleDraft) -> some View {
        // An answer about another style, or about this one before it was changed, isn't shown.
        var trial = core.state?.trial
        if trial?.name != d.savedName || trial?.how != d.savedHow { trial = nil }
        let answered = trial?.busy == false ? trial : nil
        let busy = trial?.busy == true
        // Nothing to complain of before anything is typed.
        let untouched = d.name.isEmpty && d.how.isEmpty
        let problem = untouched ? "" : styleError(d)
        return Section {
            HStack {
                Text("When I say").frame(width: 90, alignment: .leading)
                TextField("When I say", text: field(\.name))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
            }
            HStack(alignment: .top) {
                Text("Write it").frame(width: 90, alignment: .leading)
                TextEditor(text: field(\.how))
                    .font(.body)
                    .frame(height: 56)
                    .accessibilityLabel("Write it")
            }
            if !problem.isEmpty {
                Text(verbatim: problem).font(.caption).foregroundStyle(.red)
            }
            HStack {
                Button("Remove", action: remove).buttonStyle(.link)
                Spacer()
                if busy { ProgressView().controlSize(.small) }
                Button("Try it") {
                    let (name, how) = (d.savedName, d.savedHow)
                    core.then { name.withCString { n in how.withCString { h in tad_try_style(n, h) } } }
                }
                .buttonStyle(.borderedProminent)
                .disabled(untouched || !problem.isEmpty || busy)
            }
            if let answered { result(answered) }
        } footer: {
            hint
        }
    }

    /// The sample, what was asked, and the answer or why there is none.
    func result(_ t: Trial) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            (Text(verbatim: t.said + " ").foregroundColor(StageColor.text) + Text(verbatim: "Hovirka, " + t.name).foregroundColor(StageColor.wave))
                .fontWeight(.semibold)
                .fixedSize(horizontal: false, vertical: true)
            Text(verbatim: t.error.isEmpty ? t.answer : t.error)
                .foregroundStyle(t.error.isEmpty ? StageColor.ink : Color.red)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 8).fill(StageColor.text))
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 9).fill(StageColor.night))
    }

    func styleError(_ d: StyleDraft) -> String {
        let text = d.name.withCString { n in d.how.withCString { h in tad_style_error(n, h) } }
        guard let text else { return "" }
        defer { tad_free(text) }
        return String(cString: text)
    }

    /// A binding to the chosen style, which saves what is typed.
    func field(_ path: WritableKeyPath<StyleDraft, String>) -> Binding<String> {
        Binding(
            get: { drafts.first(where: { $0.id == chosen })?[keyPath: path] ?? "" },
            set: { value in
                guard let i = drafts.firstIndex(where: { $0.id == chosen }) else { return }
                drafts[i][keyPath: path] = value
                save()
            }
        )
    }

    /// Once: a section's `onAppear` can run again for a new row, and what is being written isn't all saved.
    func load() {
        if loaded || core.state == nil { return }
        loaded = true
        drafts = (core.state?.styles ?? []).enumerated().map { StyleDraft(id: $0.offset, name: $0.element.name, how: $0.element.how) }
        last = drafts.count
        chosen = nil
    }

    func add() {
        last += 1
        drafts.append(StyleDraft(id: last, name: "", how: ""))
        chosen = last
    }

    func remove() {
        drafts.removeAll { $0.id == chosen }
        chosen = nil
        save()
    }

    func save() {
        let lines = drafts.filter { !$0.savedName.isEmpty || !$0.savedHow.isEmpty }.map { "\($0.savedName) = \($0.savedHow)" }
        let text = lines.joined(separator: "\n")
        core.then { text.withCString { tad_set_styles($0) } }
    }
}

struct AITab: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Form {
            if core.state?.permitted == false { PermissionsSection() }
            RewritingSection()
            StylesSections()
        }
        .formStyle(.grouped)
    }
}

// MARK: - Look

/// A choice among a few, painted with the theme.
struct Segments: View {
    @Environment(\.themeColor) private var themeColor
    let label: String
    let options: [String]
    let chosen: Int
    let pick: (Int) -> Void

    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(options.enumerated()), id: \.offset) { i, name in
                let on = i == chosen
                Button {
                    pick(i)
                } label: {
                    Text(name)
                        .fontWeight(on ? .semibold : .regular)
                        .foregroundStyle(on ? Color.white : Color.primary)
                        .padding(.horizontal, 12)
                        .frame(height: 22)
                        .background(RoundedRectangle(cornerRadius: 5).fill(on ? themeColor : Color.clear))
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .padding(2)
        .background(RoundedRectangle(cornerRadius: 7).fill(Color.primary.opacity(0.08)))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
    }
}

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
        .accessibilityLabel("Preview of the words on screen")
    }

    var size: CGFloat {
        CGFloat((sizes.indices.contains(look.size) ? sizes[look.size] : 1) * 17)
    }

    func words(_ alignment: HorizontalAlignment) -> some View {
        let back = Color(hex: theme.back)
        let top = look.place < 3
        let box = VStack(alignment: alignment, spacing: 3) {
            if look.lines > 2 {
                older("We can confirm the launch date").opacity(0.75)
                older("once legal signs off, and")
            } else if look.lines > 1 {
                older("We can confirm the launch date once legal signs off, and")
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
        let plain = Text(verbatim: "I’ll send the notes to everyone, ").foregroundColor(Color(hex: theme.text))
        let command = Text(verbatim: "new line,").foregroundColor(Color(hex: look.accent))
        let unsure = Text(verbatim: " see").foregroundColor(Color(hex: theme.pale))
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
                    Text("Theme").font(.headline)
                    themes(s.look, looks)
                    Text("Words on screen").font(.headline)
                    onScreen(s.look, looks)
                    Text("Windows").font(.headline)
                    Card {
                        LookRow(title: "Light or dark") {
                            Segments(label: "Light or dark", options: ["Like the system", "Light", "Dark"], chosen: s.look.windows) { i in
                                core.setLook("windows", ["", "light", "dark"][i])
                            }
                        }
                    }
                    HStack {
                        Text("The theme colours the buttons here too.").font(.callout).foregroundStyle(.secondary)
                        Spacer()
                        Button("Back to the original look") { core.then { tad_reset_look() } }.buttonStyle(.link)
                    }
                }
                .padding(20)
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
                    Text("Aa").font(.system(size: 16, weight: .semibold)).foregroundStyle(Color(hex: t.text))
                    RoundedRectangle(cornerRadius: 2).fill(Color(hex: t.accent)).frame(width: 32, height: 3)
                }
                .frame(width: 86, height: 52)
                .background(RoundedRectangle(cornerRadius: 8).fill(Color(hex: t.back)))
                .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.primary.opacity(0.15)))
                Text(t.name).font(.caption.weight(on ? .semibold : .regular))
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
            LookRow(title: "Place") {
                Text(verbatim: looks.places.indices.contains(look.place) ? looks.places[look.place] : "").font(.callout).foregroundStyle(.secondary)
                places(look, looks)
            }
            Divider().padding(.leading, 14)
            SwitchRow(title: "Wave that moves with your voice", isOn: Binding(
                get: { look.wave },
                set: { on in core.setLook("wave", on ? "1" : "0") }
            ))
            .padding(.horizontal, 2)
            Divider().padding(.leading, 14)
            SwitchRow(title: "Language and key beside it", isOn: Binding(
                get: { look.tags },
                set: { on in core.setLook("tags", on ? "1" : "0") }
            ))
            .padding(.horizontal, 2)
        }
    }

    @ViewBuilder func sizes(_ look: LookState, _ looks: Looks) -> some View {
        LookRow(title: "Colour") { colours(look, looks) }
        if look.color != look.accent {
            Text("Made a little easier to read on this background.").font(.caption).foregroundStyle(.secondary)
                .padding(.horizontal, 14)
                .padding(.bottom, 8)
        }
        Divider().padding(.leading, 14)
        LookRow(title: "Size") {
            Segments(label: "Size", options: ["S", "M", "L", "XL"], chosen: look.size) { i in core.setLook("size", "\(i)") }
        }
        Divider().padding(.leading, 14)
        LookRow(title: "Lines") {
            Segments(label: "Lines", options: ["1", "2", "3"], chosen: look.lines - 1) { i in core.setLook("lines", "\(i + 1)") }
        }
        Divider().padding(.leading, 14)
        LookRow(title: "Background") {
            Segments(label: "Background", options: ["Soft", "Solid"], chosen: look.solid ? 1 : 0) { i in core.setLook("solid", "\(i)") }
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
                .help(c.name)
                .accessibilityLabel(c.name)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
            ColorPicker("Own colour", selection: Binding(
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
        .help(name)
        .accessibilityLabel(name)
        .accessibilityAddTraits(i == look.place ? .isSelected : [])
    }
}

struct HelpTab: View {
    @EnvironmentObject var core: Core

    var body: some View {
        Form {
            if core.state?.permitted == false { PermissionsSection() }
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
    }
}

struct SettingsView: View {
    @ObservedObject private var tabs = Tabs.shared

    var body: some View {
        VStack(spacing: 0) {
            TabBar(tabs: tabs)
            Divider()
            Group {
                switch tabs.tab {
                case .languages: LanguagesTab()
                case .dictation: DictationTab()
                case .words: WordsTab()
                case .ai: AITab()
                case .look: LookTab()
                case .help: HelpTab()
                }
            }
            .frame(maxHeight: .infinity)
        }
        // As tall as the Look tab likes, on a screen that has the room.
        .frame(width: 560, height: min(760, (NSScreen.main?.visibleFrame.height ?? 800) - 60))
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
    @Environment(\.themeColor) private var themeColor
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
                    Button("Set it up…") { Windows.openSettings(tab: .ai) }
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
                    Capsule().fill(i == step ? themeColor : Color.primary.opacity(0.2)).frame(width: i == step ? 16 : 7, height: 7)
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
            VStack(spacing: 12) {
                VStack(spacing: 8) {
                    Text(verbatim: "New in Hovirka \(s?.news ?? "")").font(.system(size: 20, weight: .bold))
                    Text("End a dictation with a request, and it’s rewritten or translated. Everything here is off until you want it.")
                        .foregroundStyle(.secondary).multilineTextAlignment(.center)
                        .frame(maxWidth: 400)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Card {
                    // A view builder takes at most ten views.
                    Group {
                        row("Rewrite with AI", "With Claude, GPT or a server of your own.", "Set it up…", .ai)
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
                    }
                    Divider().padding(.leading, 12)
                    row("Undo key", "One press takes back what was just dictated.", "Choose a key…", .languages)
                    Divider().padding(.leading, 12)
                    row("Snippets and app rules", "A phrase for a longer text; a style for each app.", "Add some…", .words)
                    Divider().padding(.leading, 12)
                    row("Make it yours", "Themes, colours and keys of your own.", "Choose…", .look)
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
    func row(_ title: String, _ note: String, _ button: String, _ tab: SettingsTab) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).fontWeight(.semibold)
                Text(note).font(.callout).foregroundStyle(.secondary)
            }
            Spacer()
            Button(button) { Windows.openSettings(tab: tab) }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}
