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
let currentTheme = "light";
let virtualKeyboardEnabled = false;
let vkbShift = false;
let vkbSymbols = false;
const localClipboard = [];

const IDB_DB_NAME = "keymy_offline_store";
const IDB_STORE_NAME = "vocab";

function openLocalVocabDb() {
  return new Promise((resolve, reject) => {
    if (typeof indexedDB === "undefined") return resolve(null);
    const req = indexedDB.open(IDB_DB_NAME, 1);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(IDB_STORE_NAME)) {
        db.createObjectStore(IDB_STORE_NAME);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function loadVocabFromIndexedDb() {
  try {
    const db = await openLocalVocabDb();
    if (!db) return null;
    return await new Promise((resolve) => {
      const tx = db.transaction(IDB_STORE_NAME, "readonly");
      const getReq = tx.objectStore(IDB_STORE_NAME).get("user_vocab_v1");
      getReq.onsuccess = () => resolve(getReq.result || null);
      getReq.onerror = () => resolve(null);
    });
  } catch {
    return null;
  }
}

async function saveVocabToIndexedDb(json) {
  try {
    const db = await openLocalVocabDb();
    if (!db) return;
    await new Promise((resolve) => {
      const tx = db.transaction(IDB_STORE_NAME, "readwrite");
      tx.objectStore(IDB_STORE_NAME).put(json, "user_vocab_v1");
      tx.oncomplete = () => resolve();
      tx.onerror = () => resolve();
    });
  } catch {
    // Best-effort offline persistence
  }
}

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
    const savedVocab = await loadVocabFromIndexedDb();
    if (savedVocab && typeof engine.importVocabJson === "function") {
      try { engine.importVocabJson(savedVocab); } catch {}
    }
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

  smartBackspaceCommitted(textBeforeCursor) {
    if (!engine || typeof engine.smartBackspaceCommitted !== "function") return 1;
    return engine.smartBackspaceCommitted(textBeforeCursor);
  },

  predictNextWords(limit = 5) {
    if (!engine || typeof engine.predictNextWords !== "function") return [];
    return engine.predictNextWords(limit);
  },

  addMacro(trigger, expansion) {
    if (engine && typeof engine.addMacro === "function") {
      engine.addMacro(trigger, expansion);
    }
  },

  removeMacro(trigger) {
    if (engine && typeof engine.removeMacro === "function") {
      return engine.removeMacro(trigger);
    }
    return false;
  },

  listMacros() {
    if (!engine || typeof engine.listMacros !== "function") return [];
    return engine.listMacros();
  },

  reloadLayoutToml(tomlStr) {
    if (!engine || typeof engine.reloadLayoutToml !== "function") return null;
    return engine.reloadLayoutToml(tomlStr);
  },

  async saveLocalVocab() {
    if (!engine || typeof engine.exportVocabJson !== "function") return;
    await saveVocabToIndexedDb(engine.exportVocabJson());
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

  setTheme(themeName) {
    const valid = ["light", "dark", "blue", "emerald", "high-contrast"];
    currentTheme = valid.includes(themeName) ? themeName : "light";
    darkMode = currentTheme === "dark" || currentTheme === "high-contrast";
    const themeClasses = ["bk-dark", "bk-theme-blue", "bk-theme-emerald", "bk-theme-high-contrast"];
    for (const cls of themeClasses) {
      document.body.classList.remove(cls);
      if (widgetRoot) widgetRoot.classList.remove(cls);
    }
    if (currentTheme === "dark") {
      document.body.classList.add("bk-dark");
      if (widgetRoot) widgetRoot.classList.add("bk-dark");
    } else if (currentTheme !== "light") {
      const cls = `bk-theme-${currentTheme}`;
      document.body.classList.add(cls);
      if (widgetRoot) widgetRoot.classList.add(cls);
    }
    return currentTheme;
  },

  toggleTheme() {
    return this.setTheme(darkMode ? "light" : "dark");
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
          if (typeof engine.smartBackspaceCommitted === "function" && selStart > 0) {
            const delLen = engine.smartBackspaceCommitted(el.value.slice(0, selStart));
            if (delLen > 1) {
              ev.preventDefault();
              el.value = el.value.slice(0, selStart - delLen) + el.value.slice(selStart);
              const nextPos = selStart - delLen;
              el.setSelectionRange(nextPos, nextPos);
              el.dispatchEvent(new Event("input", { bubbles: true }));
            }
          }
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

function renderVirtualRows() {
  const rowsRoot = widgetRoot?.querySelector("#bk-vkb-rows");
  if (!rowsRoot) return;
  rowsRoot.textContent = "";

  const rows = vkbSymbols
    ? [
        ["১", "২", "৩", "৪", "৫", "৬", "৭", "৮", "৯", "০"],
        ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
        ["?", "!", "(", ")", "-", "_", "@", "/", ":", "⌫"],
        ["ABC", " ", ".com", ".bd", "৳", "।"],
      ]
    : [
        ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
        ["a", "s", "d", "f", "g", "h", "j", "k", "l"],
        ["⇧", "z", "x", "c", "v", "b", "n", "m", "⌫"],
        ["123", " ", "৳", "।", "⏎"],
      ];

  for (const row of rows) {
    const rowEl = document.createElement("div");
    rowEl.className = "bk-row";
    for (const rawKey of row) {
      const btn = document.createElement("button");
      btn.type = "button";
      const isSpace = rawKey === " ";
      const isAlpha = rawKey.length === 1 && rawKey >= "a" && rawKey <= "z";
      const labelKey = isAlpha && vkbShift ? rawKey.toUpperCase() : rawKey;

      btn.className = "bk-key";
      if (isSpace) btn.classList.add("bk-space");
      if (rawKey === "⇧" && vkbShift) btn.classList.add("bk-key-active");
      if (rawKey === "123" || rawKey === "ABC" || rawKey === "⇧" || rawKey === "⌫" || rawKey === "⏎") {
        btn.classList.add("bk-key-mod");
      }

      if (rawKey === "⇧") {
        btn.dataset.bkAct = "shift";
        btn.textContent = "⇧";
      } else if (rawKey === "123" || rawKey === "ABC") {
        btn.dataset.bkAct = "symbols";
        btn.textContent = rawKey;
      } else if (rawKey === "⏎") {
        btn.dataset.bkAct = "enter";
        btn.textContent = "⏎";
      } else if (rawKey === ".com" || rawKey === ".bd") {
        btn.classList.add("bk-symbol");
        btn.textContent = rawKey;
      } else {
        btn.dataset.bkKey = labelKey;
        btn.textContent = isSpace ? "বাংলা (Space)" : labelKey;
      }
      rowEl.appendChild(btn);
    }
    rowsRoot.appendChild(rowEl);
  }
}

function flashKeyPreview(label) {
  const badge = widgetRoot?.querySelector("#bk-key-preview");
  if (!badge) return;
  badge.textContent = label;
  badge.classList.remove("bk-hidden");
}

function ensureFloatingKeyboard() {
  if (widgetRoot) return;
  widgetRoot = document.createElement("aside");
  widgetRoot.className = "bk-floating-kb bk-hidden";
  widgetRoot.innerHTML = `
    <div class="bk-kb-header">
      <span>keyAmar • Bangla Vasha (Offline) <span id="bk-key-preview" class="bk-key-preview bk-hidden"></span></span>
      <div class="bk-kb-tools">
        <button type="button" data-bk-act="emoji">😊</button>
        <button type="button" data-bk-act="clip">📋</button>
        <button type="button" data-bk-act="close">✕</button>
      </div>
    </div>
    <div class="bk-suggestion-bar" id="bk-suggestion-bar"></div>
    <div class="bk-subpanel bk-hidden" id="bk-emoji-panel">
      ${["।", "॥", "৳", "ং", "ঃ", "ঁ", "😊", "😂", "❤️", "🇧🇩", "🙏", "👍", "🎉", "✨", ":)", ":D", "<3"]
        .map((g) => `<button type="button" class="bk-key bk-symbol">${g}</button>`)
        .join("")}
    </div>
    <div class="bk-subpanel bk-hidden" id="bk-clip-panel"></div>
    <div class="bk-rows" id="bk-vkb-rows"></div>
  `;
  renderVirtualRows();

  widgetRoot.addEventListener("mousedown", (e) => e.preventDefault());
  widgetRoot.addEventListener("click", (e) => {
    const btn = e.target.closest("button");
    if (!btn) return;
    const act = btn.dataset.bkAct;
    if (act === "close") return KeyMy.setVirtualKeyboardEnabled(false);
    if (act === "shift") {
      vkbShift = !vkbShift;
      renderVirtualRows();
      return;
    }
    if (act === "symbols") {
      vkbSymbols = !vkbSymbols;
      renderVirtualRows();
      return;
    }
    if (act === "enter" && activeInput && engine) {
      const flushed = engine.commit();
      if (flushed) replacePreedit(activeInput, flushed, true);
      KeyMy.insertText("\n", activeInput);
      renderSuggestionBar([]);
      return;
    }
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
      flashKeyPreview(btn.textContent);
      KeyMy.insertText(btn.textContent, activeInput);
      return;
    }
    const key = btn.dataset.bkKey;
    if (key && activeInput && engine) {
      flashKeyPreview(key === " " ? "Space" : key);
      const isUpper = key.length === 1 && key >= "A" && key <= "Z";
      const res = key === "⌫" ? engine.backspace() : engine.processKey(key, vkbShift || isUpper, false, false);
      if (key !== "⌫" && vkbShift) {
        vkbShift = false;
        renderVirtualRows();
      }
      if (res.commit) {
        replacePreedit(activeInput, res.commit, true);
        renderSuggestionBar([]);
      } else if (res.consumed) {
        replacePreedit(activeInput, res.preedit, false);
        renderSuggestionBar(res.suggestions || []);
      } else if (key !== "⌫") {
        KeyMy.insertText(key, activeInput);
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
