// A field that saves itself.

import AppKit
import SwiftUI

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
