// The conversations as the window and the panel see them: what the app is doing, the saved ones, and what is asked of it.
// What is on screen is here and not in the views, which are made anew in another language.

import AppKit
import SwiftUI
import TADCore

/// What the app is doing about a conversation and a summary, as `bridge` gives it.
struct TalkNow: Decodable, Equatable {
    let id: String
    let recording: Bool
    let paused: Bool
    // Only the last words are still being written.
    let finishing: Bool
    let time: String
    // How loud each side is, 0 to 1.
    let mine: Double
    let others: Double
    let quiet: Bool
    let problem: String
    // Whether there is a service for a summary, and which.
    let able: Bool
    let server: Bool
    let unencrypted: Bool
    let who: String
    let making: String
    let failedId: String
    let failed: String
    // The same for tidying up, with how far it is.
    let tidying: String
    let tidyPart: String
    let untidiedId: String
    let untidied: String
}

extension TalkNow {
    /// What leaves the computer for a summary or for tidying up, and where to.
    var goesTo: String {
        if unencrypted { return tr("For this the text of the conversation goes to your own server, not encrypted: others in the same network could read it. No sound is sent.") }
        if server { return tr("For this the text of the conversation goes to your own server. No sound is sent.") }
        return tr("For this the text of the conversation goes to {who}, with your key. No sound is sent.", ["who": who])
    }
}

struct TalkEntry: Decodable, Equatable, Identifiable {
    let id: String
    let title: String
    // As the user gave it, empty for the usual one.
    let named: String
    let about: String
}

struct TalkLine: Decodable, Equatable, Identifiable {
    // 0 me, 1 the others.
    let side: Int32
    let from: Double
    let time: String
    let text: String
    // One side says one thing at a time, and a line written later may come before this one.
    var id: String { "\(side) \(from)" }
}

struct TalkPoint: Decodable, Equatable {
    let text: String
    let at: Double?
    let time: String
}

struct TalkTask: Decodable, Equatable {
    let text: String
    let at: Double?
    let time: String
    let who: String
    // -1 if it isn't clear.
    let side: Int32
    let done: Bool
}

struct TalkSummary: Decodable, Equatable {
    let note: String
    let short: String
    let points: [TalkPoint]
    let agreed: [TalkPoint]
    let todo: [TalkTask]
}

/// The words put in order by AI.
struct TalkTidy: Decodable, Equatable {
    let note: String
    let lines: [TalkLine]
}

struct Talk: Decodable, Equatable {
    let id: String
    let version: String
    // As the user gave them, empty for the usual ones.
    let title: String
    let me: String
    let others: String
    let meName: String
    let othersName: String
    // The name for its file.
    let file: String
    let lines: [TalkLine]
    let tidy: TalkTidy?
    // Whether the user has corrected those.
    let mended: Bool
    let summary: TalkSummary?
}

private struct TalkAnswer: Decodable {
    let gone: Bool
    let same: Bool
    let talk: Talk?
}

/// The bars before a recording.
struct HearState: Decodable, Equatable {
    var mine = 0.0
    var others = 0.0
    var heardMine = false
    var heardOthers = false
    var mineProblem = ""
    var othersProblem = ""
}

/// What is being typed over.
struct TalkEdit: Equatable {
    enum Kind: Equatable {
        case line(side: Int32, from: Double, tidied: Bool)
        case title
        case names
    }
    let id: String
    let kind: Kind
    var text: String
    // The others' name.
    var second = ""
    // As the boxes were when they opened, so that only what was changed is written.
    let was: String
    var wasSecond = ""
}

/// Where the text was saved, or why it couldn't be.
struct SaveNote: Equatable {
    let text: String
    let bad: Bool
}

/// A text the app gives, which is freed here.
func owned(_ text: UnsafeMutablePointer<CChar>?) -> String {
    guard let text else { return "" }
    defer { tad_free(text) }
    return String(cString: text)
}

@MainActor
final class Talks: ObservableObject {
    static let shared = Talks()

    @Published private(set) var now: TalkNow?
    @Published private(set) var all: [TalkEntry] = []
    // The one on screen; nil for a new one.
    @Published private(set) var chosen: String?
    @Published private(set) var talk: Talk?
    @Published var summaryTab = false
    // The words as they were said are on screen, though there are tidied ones.
    @Published var original = false { didSet { copied = false } }
    @Published var edit: TalkEdit?
    // Asked whether the one on screen is to be deleted.
    @Published var deleting = false
    // Asked whether AI's text on screen is to be made again, which loses what the user changed in it.
    @Published var redoing = false
    // The text was just copied, which its button says for a while.
    @Published private(set) var copied = false
    private var copies = 0
    // The app was asked to record and hasn't begun, and why it couldn't.
    @Published private(set) var waiting = false
    @Published private(set) var startProblem = ""
    // The app was asked to finish, and still writes the last words.
    @Published private(set) var finishing = false
    /// The same, whoever asked for it.
    var ending: Bool { finishing || now?.finishing == true }
    @Published private(set) var problem = ""
    @Published var saved: SaveNote?
    // The time whose words are to be scrolled to, and the one that was, which stays marked.
    @Published var jump: Double?
    @Published var marked: Double?
    @Published private(set) var hear = HearState()

    private(set) weak var window: NSWindow?
    // From the window's opening to its closing.
    private var shown = false
    private var timer: Timer?
    private var readAt = Date.distantPast
    private var listAt = Date.distantPast
    // What was wrong when the app was asked to record, and when that was.
    private var asked: (before: String, at: Date)?
    private var hearing = false
    // One after another, beside the main thread: an hour of talk takes a while to read.
    private let files = DispatchQueue(label: "talks", qos: .userInitiated)
    private var listing = false
    private var reading = false
    private var again = false

    func opened(_ w: NSWindow?) {
        window = w
        watch()
        if !shown {
            shown = true
            listAt = .distantPast
            // A recording that is going on is what to show.
            if let now, now.recording { go(now.id) }
            read()
        }
    }

    /// The next opening begins with a new conversation.
    func closed() {
        go(nil)
        shown = false
        asked = nil
        waiting = false
        startProblem = ""
        silence()
    }

    /// Looks while the window or the panel is there, and no longer.
    func watch() {
        readNow()
        if timer == nil {
            let t = Timer(timeInterval: 0.05, repeats: true) { _ in
                MainActor.assumeIsolated { Talks.shared.tick() }
            }
            RunLoop.main.add(t, forMode: .common)
            timer = t
        }
    }

    private func tick() {
        let panel = StatusBar.shared.panelShown
        if !shown && !panel {
            timer?.invalidate()
            timer = nil
            silence()
            return
        }
        // Five times a second only while recording and seen; else once.
        let seen = panel || window?.occlusionState.contains(.visible) == true
        let busy = now?.recording == true || waiting
        let every = seen && busy ? 0.2 : 1.0
        if Date().timeIntervalSince(readAt) >= every - 0.01 { read() }
        meters()
    }

    private func read() {
        readAt = Date()
        readNow()
        if shown {
            if Date().timeIntervalSince(listAt) >= 0.99 { readList() }
            readTalk()
        }
    }

    private func readNow() {
        guard let new: TalkNow = take(tad_talk_now()) else { return }
        let begins = new.recording && (now?.recording != true || new.id != now?.id)
        if new != now { now = new }
        if begins {
            asked = nil
            if shown { go(new.id) }
        }
        if !new.recording && finishing { finishing = false }
        checkStart()
    }

    private func checkStart() {
        var wait = false
        var why = ""
        if let asked, let now {
            if !now.problem.isEmpty && (now.problem != asked.before || Date().timeIntervalSince(asked.at) >= 3) {
                why = now.problem
            } else {
                wait = true
            }
        }
        if wait != waiting { waiting = wait }
        if why != startProblem { startProblem = why }
    }

    /// The microphone and the computer's sound are open only while their bars are seen in the window in use.
    private func meters() {
        let want = shown && chosen == nil && !waiting && now?.recording != true && window?.isKeyWindow == true
        guard want else { return silence() }
        hearing = true
        if let new: HearState = take(tad_hear(true)), new != hear { hear = new }
    }

    private func silence() {
        guard hearing else { return }
        hearing = false
        tad_free(tad_hear(false))
        hear = HearState()
    }

    func start() {
        asked = (now?.problem ?? "", Date())
        waiting = true
        startProblem = ""
        // It closes the bars' devices before the app is asked.
        tad_talk_start()
        hearing = false
        hear = HearState()
    }

    /// 1 pause, 2 resume, 3 finish.
    func order(_ order: Int32) {
        problem = owned(tad_talk_order(order))
        if order == 3 && problem.isEmpty { finishing = true }
    }

    /// Shows another thing. What was typed is kept.
    func go(_ to: String?) {
        commit()
        if chosen != to {
            chosen = to
            talk = nil
            summaryTab = false
            original = false
            jump = nil
            marked = nil
            saved = nil
            problem = ""
            copied = false
        }
        deleting = false
        redoing = false
        readTalk()
    }

    private func readList() {
        guard !listing else { return }
        listing = true
        listAt = Date()
        files.async {
            let found: [TalkEntry]? = take(tad_talks())
            DispatchQueue.main.async {
                MainActor.assumeIsolated { Talks.shared.listed(found) }
            }
        }
    }

    private func listed(_ found: [TalkEntry]?) {
        listing = false
        if let found, found != all { all = found }
    }

    /// The one on screen, if its file changed.
    private func readTalk() {
        guard let id = chosen else { return }
        if reading {
            again = true
            return
        }
        reading = true
        let have = talk?.version ?? ""
        files.async {
            let answer: TalkAnswer? = id.withCString { i in have.withCString { h in take(tad_talk(i, h)) } }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { Talks.shared.took(answer, of: id) }
            }
        }
    }

    private func took(_ answer: TalkAnswer?, of id: String) {
        reading = false
        let more = again || chosen != id
        again = false
        if chosen == id, let answer {
            if answer.gone {
                // Deleted elsewhere, or no longer kept.
                edit = nil
                go(nil)
                readList()
                return
            }
            if !answer.same { talk = answer.talk }
        }
        if more { readTalk() }
    }

    func typeOver(_ new: TalkEdit) {
        commit()
        edit = new
    }

    /// Shows one of the list with its name to type over.
    func rename(_ e: TalkEntry) {
        go(e.id)
        edit = TalkEdit(id: e.id, kind: .title, text: e.named, was: e.named)
    }

    /// Writes what was typed, if it changed anything.
    func commit() {
        guard let e = edit else { return }
        edit = nil
        e.id.withCString { id in
            switch e.kind {
            case .line(let side, let from, let tidied):
                // The app finds the line again in the file as it is now.
                e.was.withCString { was in
                    e.text.withCString { text in problem = owned(tad_talk_fix(id, tidied, side, Float(from), was, text)) }
                }
            case .title:
                if e.text != e.was {
                    e.text.withCString { problem = owned(tad_talk_title(id, $0)) }
                }
            case .names:
                if e.text != e.was {
                    e.text.withCString { problem = owned(tad_talk_name(id, 0, $0)) }
                }
                if e.second != e.wasSecond {
                    e.second.withCString { problem = owned(tad_talk_name(id, 1, $0)) }
                }
            }
        }
        readTalk()
        listAt = .distantPast
    }

    func delete(_ id: String) {
        edit = nil
        problem = id.withCString { owned(tad_talk_delete($0)) }
        if problem.isEmpty {
            go(nil)
            readList()
        }
    }

    func show(summary: Bool) {
        commit()
        summaryTab = summary
        copied = false
        redoing = false
    }

    func setDone(_ id: String, _ index: Int, _ done: Bool) {
        problem = id.withCString { owned(tad_talk_done($0, Int32(index), done)) }
        readTalk()
    }

    func sumUp(_ id: String) {
        redoing = false
        id.withCString { tad_sum_make($0) }
        readNow()
    }

    func tidyUp(_ id: String) {
        // With what was just typed.
        commit()
        original = false
        redoing = false
        id.withCString { tad_tidy_make($0) }
        readNow()
    }

    /// The time of a point leads to the words said then.
    func lead(_ at: Double) {
        show(summary: false)
        jump = at
    }

    func copy(_ id: String) {
        // With what was just typed.
        commit()
        // On the summary's tab only that: it may be for someone who isn't to read the whole conversation.
        let summary = summaryTab && talk?.summary != nil
        let text = id.withCString { owned(summary ? tad_talk_summary_text($0) : tad_talk_text($0, original)) }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        copied = true
        copies += 1
        let mine = copies
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
            MainActor.assumeIsolated {
                if Talks.shared.copies == mine { Talks.shared.copied = false }
            }
        }
    }

    func saveAs(_ talk: Talk) {
        commit()
        guard let window else { return }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = talk.file
        panel.canCreateDirectories = true
        let id = talk.id
        let original = self.original
        panel.beginSheetModal(for: window) { response in
            MainActor.assumeIsolated {
                guard response == .OK, let url = panel.url else { return }
                let text = id.withCString { owned(tad_talk_text($0, original)) }
                do {
                    try text.write(to: url, atomically: true, encoding: .utf8)
                    Talks.shared.saved = SaveNote(text: tr("Saved: {path}", ["path": url.path]), bad: false)
                } catch {
                    Talks.shared.saved = SaveNote(text: tr("Can't save the text: {error}", ["error": error.localizedDescription]), bad: true)
                }
            }
        }
    }
}
