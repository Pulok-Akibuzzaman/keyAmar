import { KeyMy } from "./keymy-widget.js";

await KeyMy.init("./pkg/keymy_web.js");
KeyMy.attachAll("[data-keymy='true']");

const layoutSelect = document.getElementById("bk-layout-select");
const workspace = document.getElementById("bk-textarea");
const editorStats = document.getElementById("bk-editor-stats");
const copyFeedback = document.getElementById("bk-copy-feedback");
const spellResults = document.getElementById("bk-spell-results");
const guidePanel = document.getElementById("bk-guide-panel");
const conjunctBar = document.getElementById("bk-conjunct-bar");
const keymapTitle = document.getElementById("bk-keymap-title");
const keymapGrid = document.getElementById("bk-keymap-grid");

// Apply selected mode/layout (supporting Bijoy Unicode vs Bijoy Classic ANSI)
function applyMode(mode) {
  if (mode === "bijoy-ansi") {
    KeyMy.switchLayout("bijoy-classic");
    KeyMy.setBijoyAnsiMode(true);
  } else if (mode === "bijoy-unicode") {
    KeyMy.setBijoyAnsiMode(false);
    KeyMy.switchLayout("bijoy-classic");
  } else {
    KeyMy.setBijoyAnsiMode(false);
    KeyMy.switchLayout(mode);
  }
  renderLayoutGuide(mode);
}

layoutSelect.addEventListener("change", (e) => {
  applyMode(e.target.value);
});

// Bangla / English passthrough toggle
let banglaActive = true;
const langToggleBtn = document.getElementById("bk-lang-toggle");
langToggleBtn.addEventListener("click", () => {
  banglaActive = !banglaActive;
  KeyMy.setEnglishPassthrough(!banglaActive);
  langToggleBtn.textContent = banglaActive ? "Bangla: On" : "English Mode";
  langToggleBtn.setAttribute("aria-pressed", String(banglaActive));
  langToggleBtn.classList.toggle("bk-btn-active", banglaActive);
});

// ASCII Digits toggle
let asciiDigits = false;
const digitsToggleBtn = document.getElementById("bk-digits-toggle");
digitsToggleBtn.addEventListener("click", () => {
  asciiDigits = !asciiDigits;
  KeyMy.setAsciiDigits(asciiDigits);
  digitsToggleBtn.textContent = asciiDigits ? "Digits: ASCII (0-9)" : "Digits: বাংলা (০-৯)";
  digitsToggleBtn.setAttribute("aria-pressed", String(asciiDigits));
  digitsToggleBtn.classList.toggle("bk-btn-active", asciiDigits);
});

// Theme selector (Light, Dark, Ocean Blue, Emerald Bangla, High Contrast)
const THEME_KEY = "keyamar_theme";
const themeSelect = document.getElementById("bk-theme-select");
const savedTheme = localStorage.getItem(THEME_KEY) || "light";
themeSelect.value = KeyMy.setTheme(savedTheme);
themeSelect.addEventListener("change", (e) => {
  const chosen = KeyMy.setTheme(e.target.value);
  localStorage.setItem(THEME_KEY, chosen);
});

// Opt-in Virtual Keyboard toggle
const vkbToggleBtn = document.getElementById("bk-vkb-toggle");
function syncVkbButton(enabled) {
  vkbToggleBtn.textContent = enabled ? "Virtual Keyboard: On" : "Virtual Keyboard: Off";
  vkbToggleBtn.setAttribute("aria-pressed", String(enabled));
  vkbToggleBtn.classList.toggle("bk-btn-active", enabled);
}
vkbToggleBtn.addEventListener("click", () => {
  syncVkbButton(KeyMy.toggleVirtualKeyboard());
});
window.addEventListener("keymy-vkb-change", (e) => {
  syncVkbButton(Boolean(e.detail?.enabled));
});
window.addEventListener("keymy-island-change", (e) => {
  const st = e.detail;
  if (!st) return;
  banglaActive = Boolean(st.banglaActive);
  langToggleBtn.textContent = banglaActive ? "Bangla: On" : "English Mode";
  langToggleBtn.setAttribute("aria-pressed", String(banglaActive));
  langToggleBtn.classList.toggle("bk-btn-active", banglaActive);

  asciiDigits = Boolean(st.asciiDigits);
  digitsToggleBtn.textContent = asciiDigits ? "Digits: ASCII (0-9)" : "Digits: বাংলা (০-৯)";
  digitsToggleBtn.setAttribute("aria-pressed", String(asciiDigits));
  digitsToggleBtn.classList.toggle("bk-btn-active", asciiDigits);

  const modeVal = st.bijoyAnsi
    ? "bijoy-ansi"
    : st.layout === "bijoy-classic"
      ? "bijoy-unicode"
      : st.layout;
  if (layoutSelect.value !== modeVal) {
    layoutSelect.value = modeVal;
    renderLayoutGuide(modeVal);
  }
});

// Interactive Layout & Conjunct Guide
const COMMON_CONJUNCTS = [
  "ক্ষ", "জ্ঞ", "ত্র", "ঞ্জ", "ঙ্ক", "ন্ত", "ন্দ", "ম্প", "ষ্ট", "স্থ", "হ্ম", "স্ব",
  "ৎ", "ং", "ঃ", "ঁ", "৳", "।", "॥"
];
for (const sym of COMMON_CONJUNCTS) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "bk-chip";
  b.textContent = sym;
  b.addEventListener("click", () => {
    KeyMy.insertText(sym, workspace);
  });
  conjunctBar.appendChild(b);
}

const AVRO_QUICK_GUIDE = [
  ["a / o", "আ / অ"], ["i / I", "ই / ঈ"], ["u / U", "উ / ঊ"], ["e / OI", "এ / ঐ"],
  ["O / OU", "ও / ঔ"], ["k / kh", "ক / খ"], ["g / gh", "গ / ঘ"], ["c / ch", "চ / ছ"],
  ["j / jh", "জ / ঝ"], ["T / Th", "ট / ঠ"], ["D / Dh", "ড / ঢ"], ["t / th", "ত / থ"],
  ["d / dh", "দ / ধ"], ["N / n", "ণ / ন"], ["p / ph", "প / ফ"], ["b / bh", "ব / ভ"],
  ["sh / S", "শ / ষ"], ["kSh / kkh", "ক্ষ"], ["gg / gGy", "জ্ঞ"], ["rri", "ঋ / ৃ"],
  ["ng", "ং"], ["^", "ঁ"], [":)", ":-)"], ["taka / .", "৳ / ।"]
];

function renderLayoutGuide(mode) {
  keymapGrid.textContent = "";
  if (mode === "avro-phonetic") {
    keymapTitle.textContent = "Avro Phonetic Quick Reference:";
    for (const [k, v] of AVRO_QUICK_GUIDE) {
      const pill = document.createElement("span");
      pill.className = "bk-keymap-pill";
      pill.textContent = `${k} → ${v}`;
      keymapGrid.appendChild(pill);
    }
    return;
  }

  const mapData = KeyMy.getActiveLayoutMap();
  if (!mapData) return;
  keymapTitle.textContent = `${mapData.name} (${mode === "bijoy-ansi" ? "Bijoy ANSI Output" : "Unicode Output"}) — Keymap:`;
  const letters = "abcdefghijklmnopqrstuvwxyz".split("");
  for (const ch of letters) {
    const nVal = mapData.normal?.[ch] || "";
    const sVal = mapData.shift?.[ch.toUpperCase()] || "";
    if (!nVal && !sVal) continue;
    const pill = document.createElement("span");
    pill.className = "bk-keymap-pill";
    pill.textContent = `${ch}: ${nVal || "—"} | ${ch.toUpperCase()}: ${sVal || "—"}`;
    keymapGrid.appendChild(pill);
  }
}

const guideToggleBtn = document.getElementById("bk-guide-toggle");
guideToggleBtn.addEventListener("click", () => {
  const hidden = guidePanel.classList.toggle("bk-hidden");
  guideToggleBtn.setAttribute("aria-pressed", String(!hidden));
  guideToggleBtn.classList.toggle("bk-btn-active", !hidden);
  if (!hidden) renderLayoutGuide(layoutSelect.value);
});

// Quick sample chips
document.querySelectorAll("[data-sample]").forEach((btn) => {
  btn.addEventListener("click", () => {
    layoutSelect.value = "avro-phonetic";
    applyMode("avro-phonetic");
    const input = document.getElementById("bk-input");
    input.value = "";
    input.focus();
    KeyMy.reset();
    let committed = "";
    let preedit = "";
    for (const ch of btn.dataset.sample) {
      const res = KeyMy.processKey(ch, false, false, false);
      if (res.commit) {
        committed += res.commit;
        preedit = "";
      } else if (res.preedit) {
        preedit = res.preedit;
      }
    }
    const tail = KeyMy.processKey(" ", false, false, false);
    if (tail.commit) {
      committed += tail.commit.trimEnd();
      preedit = "";
    }
    input.value = committed + preedit;
  });
});

// Main workspace stats + Select All / Copy / Clear / Spellcheck / Quick Convert
function updateWorkspaceStats() {
  const val = workspace.value;
  const trimmed = val.trim();
  const words = trimmed ? trimmed.split(/\s+/).length : 0;
  const chars = segmentGraphemes(val).length;
  const banglaChars = [...val.normalize("NFC")].filter((c) => {
    const cp = c.codePointAt(0) ?? 0;
    return cp >= 0x0980 && cp <= 0x09ff;
  }).length;
  editorStats.textContent = `Words: ${words} • Characters: ${chars} • Bangla chars: ${banglaChars}`;
}

workspace.addEventListener("input", updateWorkspaceStats);

document.getElementById("bk-select-all-btn").addEventListener("click", () => {
  workspace.focus();
  workspace.setSelectionRange(0, workspace.value.length);
});

document.getElementById("bk-clear-btn").addEventListener("click", () => {
  KeyMy.reset();
  workspace.value = "";
  spellResults.classList.add("bk-hidden");
  spellResults.textContent = "";
  updateWorkspaceStats();
  workspace.focus();
});

document.getElementById("bk-ws-to-bijoy").addEventListener("click", () => {
  if (!workspace.value) return;
  workspace.value = KeyMy.unicodeToBijoy(workspace.value);
  updateWorkspaceStats();
});

document.getElementById("bk-ws-to-unicode").addEventListener("click", () => {
  if (!workspace.value) return;
  workspace.value = KeyMy.bijoyToUnicode(workspace.value);
  updateWorkspaceStats();
});

document.getElementById("bk-spell-btn").addEventListener("click", () => {
  const text = workspace.value.trim();
  spellResults.textContent = "";
  spellResults.classList.remove("bk-hidden");
  if (!text) {
    spellResults.textContent = "Type some Bangla text in the workspace first to spell-check.";
    return;
  }
  const issues = KeyMy.spellCheck(workspace.value, 5) || [];
  if (!issues.length) {
    const ok = document.createElement("strong");
    ok.textContent = "✓ No Bangla spelling issues found (offline check).";
    spellResults.appendChild(ok);
    return;
  }
  const hdr = document.createElement("strong");
  hdr.textContent = `Found ${issues.length} word(s) to review (click a suggestion to replace):`;
  spellResults.appendChild(hdr);
  for (const issue of issues.slice(0, 8)) {
    const row = document.createElement("div");
    row.className = "bk-spell-row";
    const lbl = document.createElement("span");
    lbl.textContent = `"${issue.word}" → `;
    row.appendChild(lbl);
    if (issue.suggestions && issue.suggestions.length) {
      for (const sug of issue.suggestions) {
        const b = document.createElement("button");
        b.type = "button";
        b.className = "bk-chip";
        b.textContent = sug;
        b.addEventListener("click", () => {
          workspace.value = workspace.value.replace(issue.word, sug);
          updateWorkspaceStats();
          document.getElementById("bk-spell-btn").click();
        });
        row.appendChild(b);
      }
    } else {
      const none = document.createElement("span");
      none.className = "bk-muted";
      none.textContent = "(not in bundled offline dictionary)";
      row.appendChild(none);
    }
    spellResults.appendChild(row);
  }
});

document.getElementById("bk-copy-btn").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(workspace.value);
    copyFeedback.textContent = "Copied to clipboard!";
  } catch {
    workspace.select();
    copyFeedback.textContent = "Selected all — press Ctrl+C to copy";
  }
  setTimeout(() => {
    copyFeedback.textContent = "Tip: Ctrl+A + Backspace/Delete deletes everything cleanly";
  }, 2200);
});

// Dedicated Unicode <-> Bijoy ANSI Converter
const convUni = document.getElementById("bk-conv-unicode");
const convBij = document.getElementById("bk-conv-bijoy");
document.getElementById("bk-conv-u2b").addEventListener("click", () => {
  convBij.value = KeyMy.unicodeToBijoy(convUni.value);
});
document.getElementById("bk-conv-b2u").addEventListener("click", () => {
  convUni.value = KeyMy.bijoyToUnicode(convBij.value);
});
document.getElementById("bk-conv-clear").addEventListener("click", () => {
  convUni.value = "";
  convBij.value = "";
});
document.getElementById("bk-copy-u-btn").addEventListener("click", () => {
  navigator.clipboard?.writeText(convUni.value).catch(() => convUni.select());
});
document.getElementById("bk-copy-b-btn").addEventListener("click", () => {
  navigator.clipboard?.writeText(convBij.value).catch(() => convBij.select());
});

// Monkeytype-style Bangla Typing Speed Arena
const PROMPTS = [
  {
    id: "vasha",
    title: "বাংলা ভাষা (Bangla Language)",
    text: "ভাষা মানুষের মনের কথা প্রকাশের সবচেয়ে সুন্দর মাধ্যম।",
    hint: "bhasha manusher moner kotha prokasher shobcheye shundor madhyom.",
  },
  {
    id: "sonar",
    title: "আমার সোনার বাংলা",
    text: "আমার সোনার বাংলা আমি তোমায় ভালোবাসি।",
    hint: "amar sOnar bangla ami tOmay bhalobashi.",
  },
  {
    id: "practice",
    title: "দৈনিক অনুশীলন (Motivation)",
    text: "প্রতিদিন একটু অনুশীলন করলে বাংলা লেখার গতি ও শুদ্ধতা দ্রুত বেড়ে যায়।",
    hint: "protidin ekTu onushilon korle bangla lekhar goti O shuddhota druto beRe jay.",
  },
  {
    id: "dream",
    title: "স্বপ্ন ও চেষ্টা (Perseverance)",
    text: "চেষ্টা আর ধৈর্য থাকলে অসম্ভবকেও সম্ভব করা যায়, স্বপ্ন দেখতে কখনো ভয় পেয়ো না।",
    hint: "cheshTa ar dhoirjo thakle oshombhobkeO shombhob kora jay, shopno dekhte kokhono bhoy peyo na.",
  },
  {
    id: "privacy",
    title: "গোপনীয়তা ও নিরাপত্তা (Privacy)",
    text: "নিরাপদ ও স্বাধীন বাংলা কিবোর্ড আপনার প্রতিটি অক্ষর রাখে কেবল আপনার যন্ত্রে।",
    hint: "nirapod O swadhin bangla kibOrD apnar protiti okkhor rakhe kebol apnar jontre.",
  },
  {
    id: "ekushey",
    title: "একুশের চেতনা (Heritage)",
    text: "বাংলা ভাষা আমাদের গর্ব, আমাদের পরিচয় এবং আমাদের হৃদয়ের স্পন্দন।",
    hint: "bangla bhasha amader gorbo, amader porichoy ebong amader hridoyer spondon.",
  },
];

const BEST_STORAGE_KEY = "keyamar_best_wpm";
let arenaDurationSec = 30;
let currentPromptIdx = 0;
let arenaStartTime = null;
let arenaTimerId = null;
let arenaFinished = false;
let personalBestWpm = Number(localStorage.getItem(BEST_STORAGE_KEY) || "0") || 0;

const promptSelect = document.getElementById("bk-prompt-select");
const promptBox = document.getElementById("bk-arena-prompt");
const hintBox = document.getElementById("bk-arena-hint");
const arenaInput = document.getElementById("bk-arena-input");
const statWpm = document.getElementById("bk-stat-wpm");
const statCpm = document.getElementById("bk-stat-cpm");
const statAcc = document.getElementById("bk-stat-acc");
const statTime = document.getElementById("bk-stat-time");
const statChars = document.getElementById("bk-stat-chars");
const statBest = document.getElementById("bk-stat-best");
const motivationBox = document.getElementById("bk-motivation-box");

for (const [idx, item] of PROMPTS.entries()) {
  const opt = document.createElement("option");
  opt.value = String(idx);
  opt.textContent = item.title;
  promptSelect.appendChild(opt);
}
statBest.textContent = `${personalBestWpm} WPM`;

const bnGraphemeSegmenter =
  typeof Intl !== "undefined" && typeof Intl.Segmenter === "function"
    ? new Intl.Segmenter("bn", { granularity: "grapheme" })
    : null;

function segmentGraphemes(text) {
  const normalized = String(text || "").normalize("NFC");
  if (!normalized) return [];
  if (bnGraphemeSegmenter) {
    return Array.from(bnGraphemeSegmenter.segment(normalized), (s) => s.segment);
  }
  return [...normalized];
}

function isPartialGraphemeMatch(targetGrapheme, typedGrapheme, isTrailingGrapheme, inActivePreedit) {
  if (!isTrailingGrapheme || !typedGrapheme || targetGrapheme === typedGrapheme) {
    return false;
  }
  if (targetGrapheme.startsWith(typedGrapheme)) {
    return true;
  }
  return Boolean(inActivePreedit);
}

function renderPromptOverlay(typed) {
  const targetGraphemes = segmentGraphemes(PROMPTS[currentPromptIdx].text);
  const typedGraphemes = segmentGraphemes(typed);
  const inActivePreedit =
    arenaInput.dataset.keymyPreedit === "1" &&
    segmentGraphemes(typed.slice(Number(arenaInput.dataset.keymyPreeditStart || "0"))).length <= 1;

  let cursorIndex = typedGraphemes.length;
  if (typedGraphemes.length > 0 && typedGraphemes.length <= targetGraphemes.length) {
    const lastIdx = typedGraphemes.length - 1;
    if (
      isPartialGraphemeMatch(
        targetGraphemes[lastIdx],
        typedGraphemes[lastIdx],
        true,
        inActivePreedit
      )
    ) {
      cursorIndex = lastIdx;
    }
  }

  promptBox.textContent = "";
  for (let i = 0; i < targetGraphemes.length; i++) {
    const span = document.createElement("span");
    span.textContent = targetGraphemes[i];
    if (i < typedGraphemes.length) {
      if (typedGraphemes[i] === targetGraphemes[i]) {
        span.className = "bk-char-ok";
      } else if (
        isPartialGraphemeMatch(
          targetGraphemes[i],
          typedGraphemes[i],
          i === typedGraphemes.length - 1,
          inActivePreedit
        )
      ) {
        span.className = "bk-char-cur bk-char-partial";
      } else {
        span.className = "bk-char-err";
      }
    } else if (i === cursorIndex) {
      span.className = "bk-char-cur";
    }
    promptBox.appendChild(span);
  }
}

function updateMotivation(wpm, acc, finished) {
  motivationBox.textContent = "";
  const title = document.createElement("strong");
  const body = document.createTextNode("");
  if (!finished) {
    title.textContent = "Keep going! ";
    body.textContent = "Focus on clean rhythm first — accuracy naturally builds lasting speed.";
  } else if (wpm >= 45 && acc >= 92) {
    title.textContent = `অসাধারণ! ${wpm} WPM (${acc}% accuracy) — `;
    body.textContent = "You're flying in Bangla! Share a quote or try a harder passage next.";
  } else if (wpm >= 25 && acc >= 85) {
    title.textContent = `দারুণ গতি! ${wpm} WPM (${acc}% accuracy) — `;
    body.textContent = "Great flow! Keep practicing daily and your Bangla typing will feel effortless.";
  } else {
    title.textContent = `চমৎকার শুরু! ${wpm} WPM (${acc}% accuracy) — `;
    body.textContent = "Every keystroke makes you faster. Try the phonetic hint if you want a quick guide!";
  }
  motivationBox.appendChild(title);
  motivationBox.appendChild(body);
}

function computeAndRenderMetrics(finished = false) {
  const targetGraphemes = segmentGraphemes(PROMPTS[currentPromptIdx].text);
  const typedGraphemes = segmentGraphemes(arenaInput.value);
  const inActivePreedit =
    !finished &&
    arenaInput.dataset.keymyPreedit === "1" &&
    segmentGraphemes(arenaInput.value.slice(Number(arenaInput.dataset.keymyPreeditStart || "0"))).length <= 1;

  let correct = 0;
  let errors = 0;
  for (let i = 0; i < typedGraphemes.length; i++) {
    if (i < targetGraphemes.length && typedGraphemes[i] === targetGraphemes[i]) {
      correct++;
    } else if (
      !finished &&
      i < targetGraphemes.length &&
      isPartialGraphemeMatch(
        targetGraphemes[i],
        typedGraphemes[i],
        i === typedGraphemes.length - 1,
        inActivePreedit
      )
    ) {
      // Mid-grapheme composition in progress; do not count as an error prematurely.
    } else {
      errors++;
    }
  }

  const totalCompleted = correct + errors;
  const accuracy = totalCompleted > 0 ? Math.round((correct * 100) / totalCompleted) : 100;
  const elapsedSec = arenaStartTime ? Math.max(0.5, (Date.now() - arenaStartTime) / 1000) : 0;
  const elapsedMin = elapsedSec / 60;
  const cpm = elapsedSec > 0 ? Math.round(correct / elapsedMin) : 0;
  const wpm = elapsedSec > 0 ? Math.round((correct / 5) / elapsedMin) : 0;

  statWpm.textContent = String(wpm);
  statCpm.textContent = String(cpm);
  statAcc.textContent = `${accuracy}%`;
  statChars.textContent = `${correct} / ${errors}`;

  if (arenaDurationSec > 0) {
    const remaining = Math.max(0, Math.ceil(arenaDurationSec - elapsedSec));
    statTime.textContent = arenaStartTime ? `${remaining}s` : `${arenaDurationSec}s`;
  } else {
    statTime.textContent = `${Math.floor(elapsedSec)}s`;
  }

  if (finished && wpm > personalBestWpm && totalCompleted >= 10) {
    personalBestWpm = wpm;
    localStorage.setItem(BEST_STORAGE_KEY, String(personalBestWpm));
    statBest.textContent = `${personalBestWpm} WPM`;
  }

  if (arenaStartTime) {
    updateMotivation(wpm, accuracy, finished);
  }
}

function finishArena() {
  if (arenaFinished) return;
  arenaFinished = true;
  if (arenaTimerId) {
    clearInterval(arenaTimerId);
    arenaTimerId = null;
  }
  arenaInput.readOnly = true;
  computeAndRenderMetrics(true);
}

function resetArena() {
  if (arenaTimerId) {
    clearInterval(arenaTimerId);
    arenaTimerId = null;
  }
  arenaStartTime = null;
  arenaFinished = false;
  arenaInput.readOnly = false;
  arenaInput.value = "";
  delete arenaInput.dataset.keymyPreedit;
  delete arenaInput.dataset.keymyPreeditStart;
  KeyMy.reset();
  hintBox.textContent = `Phonetic guide: ${PROMPTS[currentPromptIdx].hint}`;
  renderPromptOverlay("");
  statWpm.textContent = "0";
  statCpm.textContent = "0";
  statAcc.textContent = "100%";
  statChars.textContent = "0 / 0";
  statTime.textContent = arenaDurationSec > 0 ? `${arenaDurationSec}s` : "0s";
  motivationBox.textContent = "";
  const title = document.createElement("strong");
  title.textContent = "Ready to practice! ";
  motivationBox.appendChild(title);
  motivationBox.appendChild(
    document.createTextNode("Type the Bangla text above using your selected layout. Consistent daily practice builds effortless speed and accuracy.")
  );
}

arenaInput.addEventListener("input", () => {
  if (arenaFinished) return;
  if (!arenaStartTime && arenaInput.value.length > 0) {
    arenaStartTime = Date.now();
    arenaTimerId = setInterval(() => {
      if (arenaDurationSec > 0 && (Date.now() - arenaStartTime) / 1000 >= arenaDurationSec) {
        finishArena();
      } else {
        computeAndRenderMetrics(false);
      }
    }, 200);
  }
  renderPromptOverlay(arenaInput.value);
  computeAndRenderMetrics(false);

  const targetNorm = PROMPTS[currentPromptIdx].text.normalize("NFC");
  const typedNorm = arenaInput.value.normalize("NFC");
  if (typedNorm === targetNorm) {
    finishArena();
  }
});

document.querySelectorAll(".bk-pill[data-duration]").forEach((pill) => {
  pill.addEventListener("click", () => {
    document.querySelectorAll(".bk-pill[data-duration]").forEach((p) => p.classList.remove("bk-pill-active"));
    pill.classList.add("bk-pill-active");
    arenaDurationSec = Number(pill.dataset.duration || "30");
    resetArena();
    arenaInput.focus();
  });
});

promptSelect.addEventListener("change", () => {
  currentPromptIdx = Number(promptSelect.value) || 0;
  resetArena();
  arenaInput.focus();
});

document.getElementById("bk-next-prompt").addEventListener("click", () => {
  currentPromptIdx = (currentPromptIdx + 1) % PROMPTS.length;
  promptSelect.value = String(currentPromptIdx);
  resetArena();
  arenaInput.focus();
});

document.getElementById("bk-restart-arena").addEventListener("click", () => {
  resetArena();
  arenaInput.focus();
});

document.getElementById("bk-toggle-hint").addEventListener("click", (e) => {
  const hidden = hintBox.classList.toggle("bk-hidden");
  e.target.textContent = hidden ? "Show Phonetic Hint" : "Hide Phonetic Hint";
});

resetArena();

if ("serviceWorker" in navigator) {
  navigator.serviceWorker.register("./sw.js").catch(() => {});
}
