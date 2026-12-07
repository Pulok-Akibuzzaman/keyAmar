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

    public func setConfig(
        previewEnabled: Bool,
        autocorrectEnabled: Bool,
        asciiDigits: Bool,
        englishPassthrough: Bool,
        bijoyAnsiOutput: Bool
    ) {
        guard let h = handle else { return }
        keymy_apple_set_config(h, previewEnabled, autocorrectEnabled, asciiDigits, englishPassthrough, bijoyAnsiOutput)
    }

    public func stats() -> (words: UInt64, chars: UInt64, autocorrects: UInt64) {
        guard let h = handle else { return (0, 0, 0) }
        let s = keymy_apple_get_stats(h)
        return (s.words_committed, s.bangla_chars_committed, s.autocorrects_applied)
    }

    public static func unicodeToBijoy(_ text: String) -> String {
        guard let ptr = text.withCString({ keymy_apple_unicode_to_bijoy($0) }) else { return text }
        defer { keymy_apple_free_string(ptr) }
        return String(cString: ptr)
    }

    public static func bijoyToUnicode(_ text: String) -> String {
        guard let ptr = text.withCString({ keymy_apple_bijoy_to_unicode($0) }) else { return text }
        defer { keymy_apple_free_string(ptr) }
        return String(cString: ptr)
    }

    public static func spellcheckSummary(_ text: String) -> String {
        guard let ptr = text.withCString({ keymy_apple_spellcheck_summary($0) }) else { return "Spell check unavailable" }
        defer { keymy_apple_free_string(ptr) }
        return String(cString: ptr)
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
/// Shared macOS Dynamic Island floating toolbar (`NSPanel`) mirroring the Windows/Linux Dynamic Island.
public final class KeyMyMacDynamicIsland: NSObject {
    public static let shared = KeyMyMacDynamicIsland()

    private let compactSize = NSSize(width: 318, height: 38)
    private let expandedSize = NSSize(width: 560, height: 154)
    private let peekSize = NSSize(width: 160, height: 12)

    private var panel: NSPanel?
    private var statusItem: NSStatusItem?
    private var trackingTimer: Timer?
    private var isExpanded = false
    private var isVisible = true

    public var activeLayout = "avro-phonetic"
    public var banglaActive = true
    public var bijoyAnsi = false
    public var autoHide = false
    public var darkTheme = true
    public var previewEnabled = true
    public var autocorrectEnabled = true
    public var asciiDigits = false
    public weak var activeEngine: KeyMyAppleEngine?

    public func start(with engine: KeyMyAppleEngine) {
        activeEngine = engine
        guard panel == nil else {
            refreshPanelFrame(animated: true)
            return
        }

        let p = NSPanel(
            contentRect: NSRect(origin: .zero, size: compactSize),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        p.level = .statusBar
        p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = true
        p.hidesOnDeactivate = false

        let host = NSView(frame: NSRect(origin: .zero, size: compactSize))
        host.wantsLayer = true
        host.layer?.cornerRadius = 19
        host.layer?.borderWidth = 1
        p.contentView = host
        panel = p

        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        item.button?.title = "keyAmar"
        item.button?.target = self
        item.button?.action = #selector(toggleVisibilityFromTray)
        statusItem = item

        refreshPanelFrame(animated: false)
        p.orderFrontRegardless()

        trackingTimer = Timer.scheduledTimer(withTimeInterval: 1.0 / 30.0, repeats: true) { [weak self] _ in
            self?.tickHoverAndRedraw()
        }
    }

    @objc private func toggleVisibilityFromTray() {
        isVisible.toggle()
        if isVisible {
            panel?.orderFrontRegardless()
            refreshPanelFrame(animated: true)
        } else {
            panel?.orderOut(nil)
        }
    }

    private func tickHoverAndRedraw() {
        guard isVisible, let screen = NSScreen.main else { return }
        let loc = NSEvent.mouseLocation
        let centerX = screen.frame.midX
        let topY = screen.frame.maxY
        let zoneW: CGFloat = isExpanded ? expandedSize.width + 36 : (autoHide ? 340 : compactSize.width + 20)
        let zoneH: CGFloat = isExpanded ? expandedSize.height + 24 : (autoHide ? 22 : compactSize.height + 16)
        let hovered = abs(loc.x - centerX) <= zoneW / 2 && loc.y >= topY - zoneH && loc.y <= topY
        if hovered != isExpanded {
            isExpanded = hovered
            refreshPanelFrame(animated: true)
        }
    }

    private func applyToEngine() {
        activeEngine?.switchLayout(activeLayout)
        activeEngine?.setConfig(
            previewEnabled: previewEnabled,
            autocorrectEnabled: autocorrectEnabled,
            asciiDigits: asciiDigits,
            englishPassthrough: !banglaActive,
            bijoyAnsiOutput: bijoyAnsi
        )
        refreshUI()
    }

    private func refreshPanelFrame(animated: Bool) {
        guard let p = panel, let screen = NSScreen.main else { return }
        let size = isExpanded ? expandedSize : (autoHide ? peekSize : compactSize)
        let x = screen.frame.midX - size.width / 2
        let yOffset: CGFloat = (!isExpanded && autoHide) ? 0 : 6
        let y = screen.frame.maxY - size.height - yOffset
        let target = NSRect(x: x, y: y, width: size.width, height: size.height)
        if animated {
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.16
                p.animator().setFrame(target, display: true)
            }
        } else {
            p.setFrame(target, display: true)
        }
        refreshUI()
    }

    private func refreshUI() {
        guard let host = panel?.contentView else { return }
        host.subviews.forEach { $0.removeFromSuperview() }
        let bg = darkTheme ? NSColor(red: 0.063, green: 0.082, blue: 0.106, alpha: 0.98) : NSColor(red: 0.965, green: 0.973, blue: 0.98, alpha: 0.98)
        let border = darkTheme ? NSColor(red: 0.176, green: 0.224, blue: 0.278, alpha: 1) : NSColor(red: 0.769, green: 0.808, blue: 0.839, alpha: 1)
        let fg = darkTheme ? NSColor(red: 0.96, green: 0.973, blue: 0.98, alpha: 1) : NSColor(red: 0.094, green: 0.106, blue: 0.118, alpha: 1)
        let accent = darkTheme ? NSColor(red: 0.086, green: 0.639, blue: 0.29, alpha: 1) : NSColor(red: 0.196, green: 0.49, blue: 0.18, alpha: 1)
        let card = darkTheme ? NSColor(red: 0.118, green: 0.141, blue: 0.169, alpha: 1) : NSColor(red: 0.894, green: 0.914, blue: 0.929, alpha: 1)

        host.layer?.backgroundColor = bg.cgColor
        host.layer?.borderColor = border.cgColor
        host.layer?.cornerRadius = isExpanded ? 16 : (autoHide ? 6 : 19)

        if !isExpanded && autoHide {
            let notch = NSView(frame: NSRect(x: (host.bounds.width - 56) / 2, y: 4, width: 56, height: 4))
            notch.wantsLayer = true
            notch.layer?.cornerRadius = 2
            notch.layer?.backgroundColor = (banglaActive ? accent : border).cgColor
            host.addSubview(notch)
            return
        }

        if !isExpanded {
            let label = NSTextField(labelWithString: "keyAmar • " + modeLabel())
            label.frame = NSRect(x: 14, y: 9, width: host.bounds.width - 28, height: 20)
            label.alignment = .center
            label.font = .boldSystemFont(ofSize: 12.5)
            label.textColor = fg
            host.addSubview(label)
            return
        }

        let title = NSTextField(labelWithString: "keyAmar • Bangla Vasha")
        title.frame = NSRect(x: 14, y: 122, width: 185, height: 22)
        title.font = .boldSystemFont(ofSize: 12.5)
        title.textColor = fg
        host.addSubview(title)

        let addPill: (NSRect, String, Bool, Selector) -> Void = { rect, text, active, sel in
            let btn = NSButton(frame: rect)
            btn.title = text
            btn.isBordered = false
            btn.wantsLayer = true
            btn.layer?.cornerRadius = 7
            btn.layer?.borderWidth = 1
            btn.layer?.borderColor = border.cgColor
            btn.layer?.backgroundColor = (active ? accent : card).cgColor
            btn.contentTintColor = active ? .white : fg
            btn.font = .systemFont(ofSize: 11, weight: .semibold)
            btn.target = self
            btn.action = sel
            host.addSubview(btn)
        }

        addPill(NSRect(x: 204, y: 120, width: 88, height: 26), banglaActive ? "Bangla ON" : "English", banglaActive, #selector(onToggleBangla))
        addPill(NSRect(x: 298, y: 120, width: 110, height: 26), autoHide ? "Auto-Hide: ON" : "Auto-Hide: OFF", autoHide, #selector(onToggleAutoHide))
        addPill(NSRect(x: 414, y: 120, width: 86, height: 26), darkTheme ? "Dark UI" : "Light UI", false, #selector(onToggleTheme))
        addPill(NSRect(x: 506, y: 120, width: 40, height: 26), "–", false, #selector(toggleVisibilityFromTray))

        addPill(NSRect(x: 14, y: 84, width: 86, height: 28), "অভ্র Avro", activeLayout == "avro-phonetic" && !bijoyAnsi, #selector(onLayoutAvro))
        addPill(NSRect(x: 106, y: 84, width: 86, height: 28), "বিজয় Uni", activeLayout == "bijoy-classic" && !bijoyAnsi, #selector(onLayoutBijoy))
        addPill(NSRect(x: 198, y: 84, width: 94, height: 28), "বিজয় ANSI", bijoyAnsi, #selector(onLayoutBijoyAnsi))
        addPill(NSRect(x: 298, y: 84, width: 84, height: 28), "ইউনিজয়", activeLayout == "unijoy" && !bijoyAnsi, #selector(onLayoutUnijoy))
        addPill(NSRect(x: 388, y: 84, width: 76, height: 28), "প্রভাত", activeLayout == "probhat" && !bijoyAnsi, #selector(onLayoutProbhat))
        addPill(NSRect(x: 470, y: 84, width: 76, height: 28), "জাতীয়", activeLayout == "national-jatiya" && !bijoyAnsi, #selector(onLayoutNational))

        addPill(NSRect(x: 14, y: 48, width: 98, height: 28), previewEnabled ? "Preview: ON" : "Preview: OFF", previewEnabled, #selector(onTogglePreview))
        addPill(NSRect(x: 118, y: 48, width: 104, height: 28), autocorrectEnabled ? "Autocorrect" : "Auto: OFF", autocorrectEnabled, #selector(onToggleAutocorrect))
        addPill(NSRect(x: 228, y: 48, width: 84, height: 28), asciiDigits ? "Digits: 0-9" : "Digits: ০-৯", asciiDigits, #selector(onToggleDigits))
        addPill(NSRect(x: 318, y: 48, width: 82, height: 28), "Uni→Bijoy", false, #selector(onClipU2B))
        addPill(NSRect(x: 406, y: 48, width: 80, height: 28), "Bijoy→Uni", false, #selector(onClipB2U))
        addPill(NSRect(x: 492, y: 48, width: 54, height: 28), "Spell", false, #selector(onClipSpell))

        let s = activeEngine?.stats() ?? (0, 0, 0)
        let statsLabel = NSTextField(labelWithString: "Words: \(s.words)  |  Bangla chars: \(s.chars)  |  Autocorrects: \(s.autocorrects)")
        statsLabel.frame = NSRect(x: 14, y: 12, width: 532, height: 26)
        statsLabel.alignment = .center
        statsLabel.font = .systemFont(ofSize: 11)
        statsLabel.textColor = fg.withAlphaComponent(0.75)
        host.addSubview(statsLabel)
    }

    private func modeLabel() -> String {
        if !banglaActive { return "English • EN" }
        if bijoyAnsi { return "বিজয় ANSI" }
        switch activeLayout {
        case "bijoy-classic": return "বিজয় • BN"
        case "unijoy": return "ইউনিজয় • BN"
        case "probhat": return "প্রভাত • BN"
        case "national-jatiya": return "জাতীয় • BN"
        default: return "অভ্র • BN"
        }
    }

    @objc private func onToggleBangla() { banglaActive.toggle(); applyToEngine() }
    @objc private func onToggleAutoHide() { autoHide.toggle(); refreshPanelFrame(animated: true) }
    @objc private func onToggleTheme() { darkTheme.toggle(); refreshUI() }
    @objc private func onLayoutAvro() { activeLayout = "avro-phonetic"; bijoyAnsi = false; banglaActive = true; applyToEngine() }
    @objc private func onLayoutBijoy() { activeLayout = "bijoy-classic"; bijoyAnsi = false; banglaActive = true; applyToEngine() }
    @objc private func onLayoutBijoyAnsi() { activeLayout = "bijoy-classic"; bijoyAnsi.toggle(); banglaActive = true; applyToEngine() }
    @objc private func onLayoutUnijoy() { activeLayout = "unijoy"; bijoyAnsi = false; banglaActive = true; applyToEngine() }
    @objc private func onLayoutProbhat() { activeLayout = "probhat"; bijoyAnsi = false; banglaActive = true; applyToEngine() }
    @objc private func onLayoutNational() { activeLayout = "national-jatiya"; bijoyAnsi = false; banglaActive = true; applyToEngine() }
    @objc private func onTogglePreview() { previewEnabled.toggle(); applyToEngine() }
    @objc private func onToggleAutocorrect() { autocorrectEnabled.toggle(); applyToEngine() }
    @objc private func onToggleDigits() { asciiDigits.toggle(); applyToEngine() }

    @objc private func onClipU2B() {
        guard let s = NSPasteboard.general.string(forType: .string) else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(KeyMyAppleEngine.unicodeToBijoy(s), forType: .string)
    }

    @objc private func onClipB2U() {
        guard let s = NSPasteboard.general.string(forType: .string) else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(KeyMyAppleEngine.bijoyToUnicode(s), forType: .string)
    }

    @objc private func onClipSpell() {
        guard let s = NSPasteboard.general.string(forType: .string) else { return }
        statusItem?.button?.toolTip = KeyMyAppleEngine.spellcheckSummary(s)
    }
}

/// macOS InputMethodKit controller powered by keyAmar offline Rust core.
@objc(KeyMyIMKController)
public final class KeyMyIMKController: IMKInputController {
    private let engine = KeyMyAppleEngine(layoutId: "avro-phonetic")

    public override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        KeyMyMacDynamicIsland.shared.start(with: engine)
    }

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
