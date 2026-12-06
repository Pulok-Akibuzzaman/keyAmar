/**
 * keyAmar Web Widget (100% Offline WASM + Virtual Keyboard)
 * Zero runtime network calls — operates strictly offline in WebAssembly.
 */

let wasmInitFn = null;
let engine = null;
let activeInput = null;
let preeditStart = null;
let preeditLen = 0;
let widgetRoot = null;
let darkMode = false;
let virtualKeyboardEnabled = false;
const localClipboard = [];

export const KeyMy = {
  /**
   * Loads the local WebAssembly binary and initializes the offline Rust engine.
   * @param {string} wasmModulePath Relative/self-hosted path to wasm-pack JS glue
   */
  async init(wasmModulePath = "./pkg/keymy_web.js") {
    if (engine) return engine;
    const mod = await import(wasmModulePath);
    wasmInitFn = mod.default;
    await wasmInitFn();
    engine = new mod.KeyMyWasm();
    ensureFloatingKeyboard();
    return engine;
  },

  processKey(key, shift = false, ctrl = false, alt = false) {
    if (!engine) throw new Error("KeyMy.init() must be called first");
    return engine.processKey(key, shift, ctrl, alt);
  },

  getSuggestions(partial = "") {
    if (!engine) return [];
    return engine.getSuggestions(partial);
  },

  switchLayout(layoutId) {
    if (!engine) return;
    engine.switchLayout(layoutId);
    renderSuggestionBar([]);
  },

  setBijoyAnsiMode(enabled) {
    if (engine) engine.setBijoyAnsiMode(Boolean(enabled));
    preeditStart = null;
    preeditLen = 0;
    renderSuggestionBar([]);
  },

  setAsciiDigits(enabled) {
    if (engine) engine.setAsciiDigits(Boolean(enabled));
  },

  setEnglishPassthrough(enabled) {
    if (engine) engine.setEnglishPassthrough(Boolean(enabled));
    preeditStart = null;
    preeditLen = 0;
    renderSuggestionBar([]);
  },

  setAutocorrectEnabled(enabled) {
    if (engine) engine.setAutocorrectEnabled(Boolean(enabled));
  },

  unicodeToBijoy(text) {
    if (!engine) return text;
    return engine.unicodeToBijoy(text);
  },

  bijoyToUnicode(text) {
    if (!engine) return text;
    return engine.bijoyToUnicode(text);
  },

  spellCheck(text, maxSuggestions = 4) {
    if (!engine) return [];
    return engine.spellCheck(text, maxSuggestions);
  },

  getStats() {
    if (!engine) return null;
    return engine.getStats();
  },

  getActiveLayoutMap() {
    if (!engine) return null;
    return engine.getActiveLayoutMap();
  },

  insertText(text, fallbackEl = null) {
    const el = activeInput || fallbackEl;
    if (!el) return;
    el.focus();
    const start = el.selectionStart ?? el.value.length;
    const end = el.selectionEnd ?? el.value.length;
    const val = el.value;
    el.value = val.slice(0, start) + text + val.slice(end);
    const cursor = start + text.length;
    el.setSelectionRange(cursor, cursor);
    preeditStart = null;
    preeditLen = 0;
    if (engine) engine.reset();
    renderSuggestionBar([]);
    el.dispatchEvent(new Event("input", { bubbles: true }));
  },

  reset() {
    if (engine) engine.reset();
    preeditStart = null;
    preeditLen = 0;
    renderSuggestionBar([]);
  },

  toggleTheme() {
    darkMode = !darkMode;
    document.body.classList.toggle("bk-dark", darkMode);
    if (widgetRoot) widgetRoot.classList.toggle("bk-dark", darkMode);
  },

  isVirtualKeyboardEnabled() {
    return virtualKeyboardEnabled;
  },

  setVirtualKeyboardEnabled(enabled) {
    virtualKeyboardEnabled = Boolean(enabled);
    if (virtualKeyboardEnabled) {
      if (!activeInput) {
        activeInput = document.querySelector("[data-keymy='true']");
      }
      showKeyboard(true);
    } else {
      showKeyboard(false);
    }
    if (typeof window !== "undefined") {
      window.dispatchEvent(
        new CustomEvent("keymy-vkb-change", { detail: { enabled: virtualKeyboardEnabled } })
      );
    }
    return virtualKeyboardEnabled;
  },

  toggleVirtualKeyboard() {
    return this.setVirtualKeyboardEnabled(!virtualKeyboardEnabled);
  },

  attachAll(selector = "input[type='text'], textarea") {
    document.querySelectorAll(selector).forEach((el) => this.attach(el));
  },

  attach(el) {
    if (!el || el.dataset.keymyBound === "1") return;
    el.dataset.keymyBound = "1";

    el.addEventListener("focus", () => {
      activeInput = el;
      if (virtualKeyboardEnabled) {
        showKeyboard(true);
      }
    });

    el.addEventListener("blur", () => {
      if (engine) {
        const flushed = engine.commit();
        if (flushed) replacePreedit(el, flushed, true);
      }
      this.reset();
    });

    el.addEventListener("mousedown", () => {
      if (engine && preeditStart !== null) {
        const flushed = engine.commit();
        if (flushed) replacePreedit(el, flushed, true);
        else this.reset();
        renderSuggestionBar([]);
      }
    });

    el.addEventListener("cut", () => {
      if (engine) engine.reset();
      preeditStart = null;
      preeditLen = 0;
      renderSuggestionBar([]);
    });

    el.addEventListener("paste", () => {
      if (engine) engine.reset();
      preeditStart = null;
      preeditLen = 0;
      renderSuggestionBar([]);
    });

    el.addEventListener("keydown", (ev) => {
      if (!engine || el.readOnly || el.disabled || ev.ctrlKey || ev.metaKey || (ev.altKey && !ev.getModifierState("AltGraph"))) {
        return;
      }

      const selStart = el.selectionStart ?? 0;
      const selEnd = el.selectionEnd ?? 0;
      const hasSelection = selStart !== selEnd;

      if (ev.key === "ArrowLeft" || ev.key === "ArrowRight" || ev.key === "ArrowUp" || ev.key === "ArrowDown" || ev.key === "Home" || ev.key === "End" || ev.key === "Tab") {
        if (preeditStart !== null) {
          const flushed = engine.commit();
          if (flushed) replacePreedit(el, flushed, true);
          else this.reset();
          renderSuggestionBar([]);
        }
        return;
      }

      if (ev.key === "Backspace" || ev.key === "Delete") {
        if (hasSelection) {
          engine.reset();
          preeditStart = null;
          preeditLen = 0;
          renderSuggestionBar([]);
          return;
        }
        if (ev.key === "Delete") {
          if (preeditStart !== null) {
            const flushed = engine.commit();
            if (flushed) replacePreedit(el, flushed, true);
            else this.reset();
            renderSuggestionBar([]);
          }
          return;
        }
        const res = engine.backspace();
        if (res.consumed) {
          ev.preventDefault();
          replacePreedit(el, res.preedit, false);
          renderSuggestionBar(res.suggestions || []);
        } else {
          preeditStart = null;
          preeditLen = 0;
        }
        return;
      }

      if (ev.key === "Enter" || ev.key === "Escape") {
        if (ev.key === "Escape") {
          engine.reset();
          if (preeditStart !== null) replacePreedit(el, "", true);
        } else {
          const flushed = engine.commit();
          if (flushed) replacePreedit(el, flushed, true);
        }
        renderSuggestionBar([]);
        return;
      }

      if (ev.key.length === 1) {
        if (hasSelection) {
          engine.reset();
          preeditStart = null;
          preeditLen = 0;
          renderSuggestionBar([]);
        }
        const res = engine.processKey(ev.key, ev.shiftKey, ev.ctrlKey, ev.altKey);
        if (!res.consumed) return;
        ev.preventDefault();
        if (hasSelection) {
          const v = el.value;
          el.value = v.slice(0, selStart) + v.slice(selEnd);
          el.setSelectionRange(selStart, selStart);
        }
        if (res.commit) {
          replacePreedit(el, res.commit, true);
          renderSuggestionBar([]);
        } else {
          replacePreedit(el, res.preedit, false);
          renderSuggestionBar(res.suggestions || []);
        }
      }
    });
  },
};

function replacePreedit(el, text, finalize) {
  const val = el.value;
  if (preeditStart === null) {
    preeditStart = el.selectionStart ?? val.length;
    preeditLen = 0;
  }
  const before = val.slice(0, preeditStart);
  const after = val.slice(preeditStart + preeditLen);
  el.value = before + text + after;
  const cursor = before.length + text.length;
  el.setSelectionRange(cursor, cursor);

  if (finalize) {
    if (text.trim()) pushLocalClipboard(text.trim());
    preeditStart = null;
    preeditLen = 0;
  } else {
    preeditLen = text.length;
  }
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

function pushLocalClipboard(item) {
  const idx = localClipboard.indexOf(item);
  if (idx !== -1) localClipboard.splice(idx, 1);
  localClipboard.unshift(item);
  if (localClipboard.length > 15) localClipboard.pop();
}

function ensureFloatingKeyboard() {
  if (widgetRoot) return;
  widgetRoot = document.createElement("aside");
  widgetRoot.className = "bk-floating-kb bk-hidden";
  widgetRoot.innerHTML = `
    <div class="bk-kb-header">
      <span>keyAmar • Bangla Vasha (Offline)</span>
      <div class="bk-kb-tools">
        <button type="button" data-bk-act="emoji">😊</button>
        <button type="button" data-bk-act="clip">📋</button>
        <button type="button" data-bk-act="close">✕</button>
      </div>
    </div>
    <div class="bk-suggestion-bar" id="bk-suggestion-bar"></div>
    <div class="bk-subpanel bk-hidden" id="bk-emoji-panel">
      ${["।", "॥", "৳", "ং", "ঃ", "ঁ", "😊", "🇧🇩", "🙏", "👍"]
        .map((g) => `<button type="button" class="bk-key bk-symbol">${g}</button>`)
        .join("")}
    </div>
    <div class="bk-subpanel bk-hidden" id="bk-clip-panel"></div>
    <div class="bk-rows">
      ${[
        ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
        ["a", "s", "d", "f", "g", "h", "j", "k", "l"],
        ["z", "x", "c", "v", "b", "n", "m", "⌫"],
        [" ", "৳", "।"],
      ]
        .map(
          (row) =>
            `<div class="bk-row">${row
              .map(
                (k) =>
                  `<button type="button" class="bk-key ${k === " " ? "bk-space" : ""}" data-bk-key="${k}">${
                    k === " " ? "বাংলা (Space)" : k
                  }</button>`
              )
              .join("")}</div>`
        )
        .join("")}
    </div>
  `;

  widgetRoot.addEventListener("mousedown", (e) => e.preventDefault());
  widgetRoot.addEventListener("click", (e) => {
    const btn = e.target.closest("button");
    if (!btn) return;
    const act = btn.dataset.bkAct;
    if (act === "close") return KeyMy.setVirtualKeyboardEnabled(false);
    if (act === "emoji") {
      widgetRoot.querySelector("#bk-emoji-panel").classList.toggle("bk-hidden");
      widgetRoot.querySelector("#bk-clip-panel").classList.add("bk-hidden");
      return;
    }
    if (act === "clip") {
      const cp = widgetRoot.querySelector("#bk-clip-panel");
      cp.innerHTML = "";
      if (localClipboard.length) {
        for (const w of localClipboard) {
          const b = document.createElement("button");
          b.type = "button";
          b.className = "bk-key bk-symbol";
          b.textContent = w;
          cp.appendChild(b);
        }
      } else {
        const empty = document.createElement("span");
        empty.className = "bk-muted";
        empty.textContent = "Local clipboard history empty";
        cp.appendChild(empty);
      }
      cp.classList.toggle("bk-hidden");
      widgetRoot.querySelector("#bk-emoji-panel").classList.add("bk-hidden");
      return;
    }
    if (btn.classList.contains("bk-symbol") && activeInput) {
      replacePreedit(activeInput, btn.textContent, true);
      return;
    }
    const key = btn.dataset.bkKey;
    if (key && activeInput && engine) {
      const res = key === "⌫" ? engine.backspace() : engine.processKey(key, false, false, false);
      if (res.commit) {
        replacePreedit(activeInput, res.commit, true);
        renderSuggestionBar([]);
      } else if (res.consumed) {
        replacePreedit(activeInput, res.preedit, false);
        renderSuggestionBar(res.suggestions || []);
      }
    }
  });

  document.body.appendChild(widgetRoot);
}

function showKeyboard(visible) {
  if (!widgetRoot) return;
  widgetRoot.classList.toggle("bk-hidden", !visible);
}

function renderSuggestionBar(words) {
  const bar = widgetRoot?.querySelector("#bk-suggestion-bar");
  if (!bar) return;
  bar.innerHTML = "";
  for (const word of words) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "bk-suggestion-chip";
    b.textContent = word;
    b.addEventListener("click", () => {
      if (!activeInput || !engine) return;
      const chosen = engine.selectSuggestion(word);
      replacePreedit(activeInput, `${chosen} `, true);
      renderSuggestionBar([]);
    });
    bar.appendChild(b);
  }
}

if (typeof window !== "undefined") {
  window.KeyMy = KeyMy;
}
