import Foundation
import KeyMyCore

#if os(macOS)
import Cocoa
import InputMethodKit
#elseif os(iOS)
import UIKit
#endif

public struct KeyMyAction {
    public let consumed: Bool
    public let preedit: String
    public let commit: String
    public let auxiliary: String
    public let suggestions: [String]
    public let selectedIndex: Int
}

/// Safe Swift wrapper around the zero-network `KeyMyCore` C-ABI static library.
public final class KeyMyAppleEngine {
    private var handle: OpaquePointer?

    public init(layoutId: String = "avro-phonetic") {
        self.handle = layoutId.withCString { keymy_apple_create($0) }
    }

    deinit {
        if let h = handle {
            keymy_apple_destroy(h)
            handle = nil
        }
    }

    @discardableResult
    public func switchLayout(_ layoutId: String) -> Bool {
        guard let h = handle else { return false }
        return layoutId.withCString { keymy_apple_switch_layout(h, $0) }
    }

    public func processKey(_ key: String, shift: Bool = false, ctrl: Bool = false, alt: Bool = false) -> KeyMyAction {
        guard let h = handle else {
            return KeyMyAction(consumed: false, preedit: "", commit: "", auxiliary: "", suggestions: [], selectedIndex: 0)
        }
        let raw = key.withCString { keymy_apple_process_key(h, $0, shift, ctrl, alt) }
        defer { keymy_apple_free_result(raw) }
        return Self.decode(raw)
    }

    public func backspace() -> KeyMyAction {
        guard let h = handle else {
            return KeyMyAction(consumed: false, preedit: "", commit: "", auxiliary: "", suggestions: [], selectedIndex: 0)
        }
        let raw = keymy_apple_backspace(h)
        defer { keymy_apple_free_result(raw) }
        return Self.decode(raw)
    }

    public static func smartBackspaceUtf16Length(textBeforeCursor: String) -> Int {
        Int(textBeforeCursor.withCString { keymy_apple_smart_backspace_committed_utf16($0) })
    }

    public func moveSelection(delta: Int32) -> KeyMyAction {
        guard let h = handle else {
            return KeyMyAction(consumed: false, preedit: "", commit: "", auxiliary: "", suggestions: [], selectedIndex: 0)
        }
        let raw = keymy_apple_move_selection(h, delta)
        defer { keymy_apple_free_result(raw) }
        return Self.decode(raw)
    }

    public func selectCandidate(at index: Int) -> KeyMyAction {
        guard let h = handle else {
            return KeyMyAction(consumed: false, preedit: "", commit: "", auxiliary: "", suggestions: [], selectedIndex: 0)
        }
        let raw = keymy_apple_select_candidate(h, index)
        defer { keymy_apple_free_result(raw) }
        return Self.decode(raw)
    }

    public func commit() -> String {
        guard let h = handle, let ptr = keymy_apple_commit(h) else { return "" }
        defer { keymy_apple_free_string(ptr) }
        return String(cString: ptr)
    }

    public func reset() {
        if let h = handle {
            keymy_apple_reset(h)
        }
    }

    public func predictNext(limit: Int = 5) -> [String] {
        guard let h = handle, let ptr = keymy_apple_predict_next_tsv(h, limit) else { return [] }
        defer { keymy_apple_free_string(ptr) }
        let raw = String(cString: ptr)
        return raw.isEmpty ? [] : raw.components(separatedBy: "\t")
    }

    @discardableResult
    public func addMacro(trigger: String, expansion: String) -> Bool {
        guard let h = handle else { return false }
        return trigger.withCString { tPtr in
            expansion.withCString { ePtr in
                keymy_apple_add_macro(h, tPtr, ePtr)
            }
        }
    }

    public func exportVocabJson() -> String {
        guard let h = handle, let ptr = keymy_apple_export_vocab_json(h) else { return "{}" }
        defer { keymy_apple_free_string(ptr) }
        return String(cString: ptr)
    }

    @discardableResult
    public func importVocabJson(_ json: String) -> Bool {
        guard let h = handle else { return false }
        return json.withCString { keymy_apple_import_vocab_json(h, $0) }
    }

    private static func decode(_ raw: KeyMyAppleResult) -> KeyMyAction {
        let preedit = raw.preedit_utf8.map { String(cString: $0) } ?? ""
        let commit = raw.commit_utf8.map { String(cString: $0) } ?? ""
        let auxiliary = raw.auxiliary_utf8.map { String(cString: $0) } ?? ""
        let suggestionsRaw = raw.suggestions_tsv_utf8.map { String(cString: $0) } ?? ""
        let suggestions = suggestionsRaw.isEmpty ? [] : suggestionsRaw.components(separatedBy: "\t")
        return KeyMyAction(
            consumed: raw.consumed,
            preedit: preedit,
            commit: commit,
            auxiliary: auxiliary,
            suggestions: suggestions,
            selectedIndex: Int(raw.selected_index)
        )
    }
}

#if os(macOS)
/// macOS InputMethodKit controller powered by keyAmar offline Rust core.
@objc(KeyMyIMKController)
public final class KeyMyIMKController: IMKInputController {
    private let engine = KeyMyAppleEngine(layoutId: "avro-phonetic")

    public override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event = event, event.type == .keyDown,
              let client = sender as? IMKTextInput else {
            return false
        }

        let mods = event.modifierFlags
        let shift = mods.contains(.shift)
        let ctrl = mods.contains(.control)
        let alt = mods.contains(.option)

        if event.keyCode == 51 { // Backspace
            let action = engine.backspace()
            if action.consumed {
                apply(action, to: client)
                return true
            }
            return false
        }

        guard let chars = event.charactersIgnoringModifiers, !chars.isEmpty else {
            return false
        }
        let action = engine.processKey(chars, shift: shift, ctrl: ctrl, alt: alt)
        if action.consumed {
            apply(action, to: client)
        }
        return action.consumed
    }

    public override func commitComposition(_ sender: Any!) {
        guard let client = sender as? IMKTextInput else { return }
        let committed = engine.commit()
        if !committed.isEmpty {
            client.insertText(committed, replacementRange: NSRange(location: NSNotFound, length: NSNotFound))
        }
    }

    private func apply(_ action: KeyMyAction, to client: IMKTextInput) {
        if !action.commit.isEmpty {
            client.insertText(action.commit, replacementRange: NSRange(location: NSNotFound, length: NSNotFound))
        } else {
            client.setMarkedText(
                action.preedit,
                selectionRange: NSRange(location: action.preedit.utf16.count, length: 0),
                replacementRange: NSRange(location: NSNotFound, length: NSNotFound)
            )
        }
    }
}
#endif

#if os(iOS)
/// iOS custom keyboard `UIInputViewController` bridge powered by keyAmar offline Rust core.
open class KeyMyIOSInputViewController: UIInputViewController {
    public let engine = KeyMyAppleEngine(layoutId: "avro-phonetic")

    public func handleSoftKey(_ label: String, shift: Bool = false) {
        let action = engine.processKey(label, shift: shift)
        if !action.commit.isEmpty {
            textDocumentProxy.insertText(action.commit)
        } else if !action.preedit.isEmpty {
            textDocumentProxy.setMarkedText(
                action.preedit,
                selectedRange: NSRange(location: action.preedit.utf16.count, length: 0)
            )
        }
    }

    public func handleSmartBackspace() {
        let action = engine.backspace()
        if action.consumed {
            textDocumentProxy.setMarkedText(
                action.preedit,
                selectedRange: NSRange(location: action.preedit.utf16.count, length: 0)
            )
            return
        }
        let before = textDocumentProxy.documentContextBeforeInput ?? ""
        let utf16Len = KeyMyAppleEngine.smartBackspaceUtf16Length(textBeforeCursor: before)
        for _ in 0..<max(1, utf16Len) {
            textDocumentProxy.deleteBackward()
        }
    }
}
#endif
