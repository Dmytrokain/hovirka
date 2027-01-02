// The app's state, as `bridge` gives it.

import SwiftUI
import TADCore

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
    // As the settings file has it, to tell the key by, and as it's shown.
    let key: String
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
    // not translated: the keys' names in the settings file
    var glyph: String {
        switch key {
        case "Right Option", "Left Option": return "⌥"
        case "Right Command", "Left Command": return "⌘"
        case "Right Control", "Left Control": return "⌃"
        case "Right Shift", "Left Shift": return "⇧"
        default: return keyName
        }
    }
    var side: String { glyph == keyName ? "" : key.hasPrefix("Right ") ? "right" : "left" }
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

struct AppSnippet: Decodable, Equatable {
    // As the settings file has it, to remove it by.
    let entry: String
    let phrase: String
    let text: String
}

struct AppRule: Decodable, Equatable {
    let name: String
    // No full stop, no capital, in one line.
    let on: [Bool]
}

/// One of the list of what the app can do: `features::Feature`. Its texts are in English.
struct AppFeature: Decodable, Equatable, Identifiable {
    let id: String
    let name: String
    let about: String
    // Nil if it isn't in the settings.
    let tab: String?
    // Empty, "on", "off", "sets" or "key".
    let state: String
    let sets: Int
}

struct AppTip: Decodable, Equatable {
    let id: String
    let text: String
    let tab: String?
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
    let words: [AppWord]
    let mic: String
    let autostart: Bool
    // The language of the windows as chosen: empty for the system's.
    let uiChosen: String
    let greet: Bool
    // Which of the four sets of sounds, the icon that moves, and the cards of how much was dictated.
    let sounds: Int
    let moving: Bool
    let milestones: Bool
    // The last texts typed, the newest first. In memory only.
    let recent: [String]
    let unused: Int
    let handsFree: Bool
    let commands: Bool
    let fillers: Bool
    // Empty for none.
    let undoName: String
    let snippets: [AppSnippet]
    let rules: [AppRule]
    // The language of the windows: "en" or "uk".
    let ui: String
    let features: [AppFeature]
    let tip: AppTip?
    let cloud: Bool
    let styles: [Style]
    let trial: Trial?
    let slang: [SlangSet]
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
    let unencrypted: Bool
    let testing: Bool
    let testOk: Bool
    let testError: String
    let name: String
    let nameShort: Bool
    let names: [HeardName]
    // The language whose name is being listened for; empty for none.
    let saying: String
    let news: String
    // The conversations' language, empty to detect it; the reminder; the echo; how long the texts are kept.
    let talkLang: String
    let talkRemind: Bool
    let talkEcho: Bool
    let talkKeep: Int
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

/// The translations asked for so far; emptied when the language changes.
var translations: [String: String] = [:]

/// A text of the app in the language of the windows, with its "{places}" filled.
func tr(_ text: String, _ with: [String: String] = [:]) -> String {
    var out = translations[text] ?? ""
    if out.isEmpty {
        out = text
        if let t = text.withCString({ tad_tr($0) }) {
            out = String(cString: t)
            tad_free(t)
        }
        translations[text] = out
    }
    for (name, value) in with {
        out = out.replacingOccurrences(of: "{\(name)}", with: value)
    }
    return out
}

func take<T: Decodable>(_ text: UnsafeMutablePointer<CChar>?) -> T? {
    guard let text else { return nil }
    defer { tad_free(text) }
    return try? JSONDecoder().decode(T.self, from: Data(bytes: text, count: strlen(text)))
}
