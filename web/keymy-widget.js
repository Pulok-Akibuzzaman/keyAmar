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
let islandRoot = null;
let islandRestoreBtn = null;
let islandState = {
  layout: "avro-phonetic",
  banglaActive: true,
  bijoyAnsi: false,
  autoHide: false,
  darkUi: true,
  previewEnabled: true,
  autocorrectEnabled: true,
  asciiDigits: false,
  visible: true,
  toast: "",
};
let islandToastTimer = null;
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
    ensureDynamicIsland();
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
    islandState.layout = layoutId;
    renderSuggestionBar([]);
    renderDynamicIsland();
  },

  setBijoyAnsiMode(enabled) {
    if (engine) engine.setBijoyAnsiMode(Boolean(enabled));
    islandState.bijoyAnsi = Boolean(enabled);
    if (islandState.bijoyAnsi) islandState.layout = "bijoy-classic";
    preeditStart = null;
    preeditLen = 0;
    renderSuggestionBar([]);
    renderDynamicIsland();
  },

  setAsciiDigits(enabled) {
    if (engine) engine.setAsciiDigits(Boolean(enabled));
    islandState.asciiDigits = Boolean(enabled);
    renderDynamicIsland();
  },

  setEnglishPassthrough(enabled) {
    if (engine) engine.setEnglishPassthrough(Boolean(enabled));
    islandState.banglaActive = !Boolean(enabled);
    preeditStart = null;
    preeditLen = 0;
    renderSuggestionBar([]);
    renderDynamicIsland();
  },

  setAutocorrectEnabled(enabled) {
    if (engine) engine.setAutocorrectEnabled(Boolean(enabled));
    islandState.autocorrectEnabled = Boolean(enabled);
    renderDynamicIsland();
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
        renderDynamicIsland();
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
    el.dataset.keymyPreedit = "0";
    delete el.dataset.keymyPreeditStart;
    preeditStart = null;
    preeditLen = 0;
  } else {
    el.dataset.keymyPreedit = "1";
    el.dataset.keymyPreeditStart = String(preeditStart);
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

function islandModeLabel() {
  if (!islandState.banglaActive) return "English • EN";
  if (islandState.bijoyAnsi) return "বিজয় ANSI";
  switch (islandState.layout) {
    case "bijoy-classic": return "বিজয় • BN";
    case "unijoy": return "ইউনিজয় • BN";
    case "probhat": return "প্রভাত • BN";
    case "national-jatiya": return "জাতীয় • BN";
    default: return "অভ্র • BN";
  }
}

function setIslandToast(msg) {
  islandState.toast = msg;
  if (islandToastTimer) clearTimeout(islandToastTimer);
  islandToastTimer = setTimeout(() => {
    islandState.toast = "";
    renderDynamicIsland();
  }, 3000);
  renderDynamicIsland();
}

function notifyIslandSync() {
  if (typeof window !== "undefined") {
    window.dispatchEvent(
      new CustomEvent("keymy-island-change", { detail: { ...islandState } })
    );
  }
}

function renderDynamicIsland() {
  if (!islandRoot) return;
  islandRoot.classList.toggle("bk-island-light", !islandState.darkUi);
  islandRoot.classList.toggle("bk-island-autohide", islandState.autoHide);
  islandRoot.classList.toggle("bk-island-hidden", !islandState.visible);
  if (islandRestoreBtn) {
    islandRestoreBtn.classList.toggle("bk-hidden", islandState.visible);
  }

  const badge = islandRoot.querySelector("#bk-island-badge");
  if (badge) {
    badge.textContent = islandModeLabel();
    badge.classList.toggle("bk-island-badge-en", !islandState.banglaActive);
  }

  const setBtn = (act, label, active) => {
    const b = islandRoot.querySelector(`[data-island-act="${act}"]`);
    if (!b) return;
    if (label !== null) b.textContent = label;
    b.classList.toggle("bk-island-pill-active", Boolean(active));
  };

  setBtn("bangla", islandState.banglaActive ? "Bangla ON" : "English", islandState.banglaActive);
  setBtn("autohide", islandState.autoHide ? "Auto-Hide: ON" : "Auto-Hide: OFF", islandState.autoHide);
  setBtn("theme", islandState.darkUi ? "Dark UI" : "Light UI", false);
  setBtn("avro", null, islandState.layout === "avro-phonetic" && !islandState.bijoyAnsi);
  setBtn("bijoy", null, islandState.layout === "bijoy-classic" && !islandState.bijoyAnsi);
  setBtn("bijoy-ansi", null, islandState.bijoyAnsi);
  setBtn("unijoy", null, islandState.layout === "unijoy" && !islandState.bijoyAnsi);
  setBtn("probhat", null, islandState.layout === "probhat" && !islandState.bijoyAnsi);
  setBtn("national", null, islandState.layout === "national-jatiya" && !islandState.bijoyAnsi);
  setBtn("preview", islandState.previewEnabled ? "Preview: ON" : "Preview: OFF", islandState.previewEnabled);
  setBtn("autocorrect", islandState.autocorrectEnabled ? "Autocorrect" : "Auto: OFF", islandState.autocorrectEnabled);
  setBtn("digits", islandState.asciiDigits ? "Digits: 0-9" : "Digits: ০-৯", islandState.asciiDigits);

  const statsEl = islandRoot.querySelector("#bk-island-stats");
  if (statsEl) {
    if (islandState.toast) {
      statsEl.textContent = islandState.toast;
    } else {
      const s = engine?.getStats?.() || { words_committed: 0, bangla_chars_committed: 0, autocorrects_applied: 0 };
      statsEl.textContent =
        `Words: ${s.words_committed || 0}  |  Bangla chars: ${s.bangla_chars_committed || 0}  |  Autocorrects: ${s.autocorrects_applied || 0}`;
    }
  }
}

async function runIslandTextTool(kind) {
  if (!engine) return;
  const target = activeInput || document.querySelector("#bk-textarea, [data-keymy='true']");
  let text = "";
  let fromClipboard = false;
  if (target && target.value.trim()) {
    const start = target.selectionStart ?? 0;
    const end = target.selectionEnd ?? 0;
    text = start !== end ? target.value.slice(start, end) : target.value;
  } else if (navigator.clipboard?.readText) {
    try {
      text = await navigator.clipboard.readText();
      fromClipboard = true;
    } catch {}
  }
  if (!text.trim()) {
    setIslandToast("Type or copy Bangla/Bijoy text first");
    return;
  }
  if (kind === "u2b") {
    const converted = engine.unicodeToBijoy(text);
    if (!fromClipboard && target) {
      target.value = converted;
      target.dispatchEvent(new Event("input", { bubbles: true }));
    }
    try { await navigator.clipboard?.writeText(converted); } catch {}
    setIslandToast("Converted: Unicode -> Bijoy ANSI");
  } else if (kind === "b2u") {
    const converted = engine.bijoyToUnicode(text);
    if (!fromClipboard && target) {
      target.value = converted;
      target.dispatchEvent(new Event("input", { bubbles: true }));
    }
    try { await navigator.clipboard?.writeText(converted); } catch {}
    setIslandToast("Converted: Bijoy ANSI -> Unicode");
  } else if (kind === "spell") {
    const issues = engine.spellCheck(text, 3) || [];
    if (!issues.length) {
      setIslandToast("Spell check: all words valid!");
    } else {
      const first = issues[0];
      const sugg = (first.suggestions || []).join(", ") || "—";
      setIslandToast(`${issues.length} issue(s): '${first.word}' -> ${sugg}`);
    }
  }
}

function ensureDynamicIsland() {
  if (islandRoot || typeof document === "undefined") return;
  islandRoot = document.createElement("aside");
  islandRoot.className = "bk-island";
  islandRoot.setAttribute("aria-label", "keyAmar Dynamic Island");
  islandRoot.innerHTML = `
    <div class="bk-island-notch" aria-hidden="true"></div>
    <div class="bk-island-compact">
      <img src="./icon.png" alt="" width="20" height="20" style="border-radius:4px" />
      <span class="bk-island-brand">keyAmar</span>
      <span class="bk-island-badge" id="bk-island-badge">অভ্র • BN</span>
      <span class="bk-island-hint">Hover ▾</span>
    </div>
    <div class="bk-island-full">
      <div class="bk-island-row">
        <span class="bk-island-title">
          <img src="./icon.png" alt="" width="18" height="18" style="border-radius:4px" />
          keyAmar • Bangla Vasha
        </span>
        <button type="button" class="bk-island-pill" data-island-act="bangla">Bangla ON</button>
        <button type="button" class="bk-island-pill" data-island-act="autohide">Auto-Hide: OFF</button>
        <button type="button" class="bk-island-pill" data-island-act="theme">Dark UI</button>
        <button type="button" class="bk-island-pill bk-island-pill-min" data-island-act="minimize">–</button>
      </div>
      <div class="bk-island-row">
        <button type="button" class="bk-island-pill" data-island-act="avro">অভ্র Avro</button>
        <button type="button" class="bk-island-pill" data-island-act="bijoy">বিজয় Uni</button>
        <button type="button" class="bk-island-pill" data-island-act="bijoy-ansi">বিজয় ANSI</button>
        <button type="button" class="bk-island-pill" data-island-act="unijoy">ইউনিজয়</button>
        <button type="button" class="bk-island-pill" data-island-act="probhat">প্রভাত</button>
        <button type="button" class="bk-island-pill" data-island-act="national">জাতীয়</button>
      </div>
      <div class="bk-island-row">
        <button type="button" class="bk-island-pill" data-island-act="preview">Preview: ON</button>
        <button type="button" class="bk-island-pill" data-island-act="autocorrect">Autocorrect</button>
        <button type="button" class="bk-island-pill" data-island-act="digits">Digits: ০-৯</button>
        <button type="button" class="bk-island-pill" data-island-act="u2b">Uni→Bijoy</button>
        <button type="button" class="bk-island-pill" data-island-act="b2u">Bijoy→Uni</button>
        <button type="button" class="bk-island-pill" data-island-act="spell">Spell</button>
      </div>
      <div class="bk-island-stats" id="bk-island-stats">Words: 0 | Bangla chars: 0 | Autocorrects: 0</div>
    </div>
  `;

  islandRestoreBtn = document.createElement("button");
  islandRestoreBtn.type = "button";
  islandRestoreBtn.className = "bk-island-restore bk-hidden";
  islandRestoreBtn.textContent = "keyAmar Island";
  islandRestoreBtn.addEventListener("click", () => {
    islandState.visible = true;
    renderDynamicIsland();
  });

  let collapseTimer = null;
  islandRoot.addEventListener("mouseenter", () => {
    if (collapseTimer) clearTimeout(collapseTimer);
    islandRoot.classList.add("bk-island-expanded");
  });
  islandRoot.addEventListener("mouseleave", () => {
    collapseTimer = setTimeout(() => {
      islandRoot.classList.remove("bk-island-expanded");
    }, 240);
  });

  islandRoot.addEventListener("mousedown", (e) => e.preventDefault());
  islandRoot.querySelector(".bk-island-compact")?.addEventListener("click", () => {
    islandState.banglaActive = !islandState.banglaActive;
    KeyMy.setEnglishPassthrough(!islandState.banglaActive);
    notifyIslandSync();
  });

  islandRoot.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-island-act]");
    if (!btn) return;
    const act = btn.dataset.islandAct;
    switch (act) {
      case "bangla":
        islandState.banglaActive = !islandState.banglaActive;
        KeyMy.setEnglishPassthrough(!islandState.banglaActive);
        break;
      case "autohide":
        islandState.autoHide = !islandState.autoHide;
        break;
      case "theme":
        islandState.darkUi = !islandState.darkUi;
        break;
      case "minimize":
        islandState.visible = false;
        islandRoot.classList.remove("bk-island-expanded");
        break;
      case "avro":
        islandState.banglaActive = true;
        KeyMy.setEnglishPassthrough(false);
        KeyMy.setBijoyAnsiMode(false);
        KeyMy.switchLayout("avro-phonetic");
        break;
      case "bijoy":
        islandState.banglaActive = true;
        KeyMy.setEnglishPassthrough(false);
        KeyMy.setBijoyAnsiMode(false);
        KeyMy.switchLayout("bijoy-classic");
        break;
      case "bijoy-ansi":
        islandState.banglaActive = true;
        KeyMy.setEnglishPassthrough(false);
        KeyMy.switchLayout("bijoy-classic");
        KeyMy.setBijoyAnsiMode(!islandState.bijoyAnsi);
        break;
      case "unijoy":
        islandState.banglaActive = true;
        KeyMy.setEnglishPassthrough(false);
        KeyMy.setBijoyAnsiMode(false);
        KeyMy.switchLayout("unijoy");
        break;
      case "probhat":
        islandState.banglaActive = true;
        KeyMy.setEnglishPassthrough(false);
        KeyMy.setBijoyAnsiMode(false);
        KeyMy.switchLayout("probhat");
        break;
      case "national":
        islandState.banglaActive = true;
        KeyMy.setEnglishPassthrough(false);
        KeyMy.setBijoyAnsiMode(false);
        KeyMy.switchLayout("national-jatiya");
        break;
      case "preview":
        islandState.previewEnabled = !islandState.previewEnabled;
        if (!islandState.previewEnabled) renderSuggestionBar([]);
        break;
      case "autocorrect":
        KeyMy.setAutocorrectEnabled(!islandState.autocorrectEnabled);
        break;
      case "digits":
        KeyMy.setAsciiDigits(!islandState.asciiDigits);
        break;
      case "u2b":
      case "b2u":
      case "spell":
        void runIslandTextTool(act);
        break;
    }
    renderDynamicIsland();
    notifyIslandSync();
  });

  document.body.appendChild(islandRoot);
  document.body.appendChild(islandRestoreBtn);
  renderDynamicIsland();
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
