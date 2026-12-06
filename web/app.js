import { KeyMy } from "./keymy-widget.js";

await KeyMy.init("./pkg/keymy_web.js");
KeyMy.attachAll("[data-keymy='true']");

// Layout & Theme controls
const layoutSelect = document.getElementById("bk-layout-select");
layoutSelect.addEventListener("change", (e) => {
  KeyMy.switchLayout(e.target.value);
});

document.getElementById("bk-theme-toggle").addEventListener("click", () => {
  KeyMy.toggleTheme();
});

const vkbToggleBtn = document.getElementById("bk-vkb-toggle");
function syncVkbButton(enabled) {
  vkbToggleBtn.textContent = enabled ? "Virtual Keyboard: On" : "Virtual Keyboard: Off";
  vkbToggleBtn.setAttribute("aria-pressed", String(enabled));
  vkbToggleBtn.classList.toggle("bk-btn-active", enabled);
}
vkbToggleBtn.addEventListener("click", () => {
  const enabled = KeyMy.toggleVirtualKeyboard();
  syncVkbButton(enabled);
});
window.addEventListener("keymy-vkb-change", (e) => {
  syncVkbButton(Boolean(e.detail?.enabled));
});

// Quick sample chips
document.querySelectorAll("[data-sample]").forEach((btn) => {
  btn.addEventListener("click", () => {
    layoutSelect.value = "avro-phonetic";
    KeyMy.switchLayout("avro-phonetic");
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

// Main workspace stats + Select All / Copy / Clear buttons
const workspace = document.getElementById("bk-textarea");
const editorStats = document.getElementById("bk-editor-stats");
const copyFeedback = document.getElementById("bk-copy-feedback");

function updateWorkspaceStats() {
  const val = workspace.value;
  const trimmed = val.trim();
  const words = trimmed ? trimmed.split(/\s+/).length : 0;
  const chars = [...val].length;
  const banglaChars = [...val].filter((c) => {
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
  updateWorkspaceStats();
  workspace.focus();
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

function renderPromptOverlay(typed) {
  const targetChars = [...PROMPTS[currentPromptIdx].text];
  const typedChars = [...typed];
  promptBox.textContent = "";
  for (let i = 0; i < targetChars.length; i++) {
    const span = document.createElement("span");
    span.textContent = targetChars[i];
    if (i < typedChars.length) {
      span.className = typedChars[i] === targetChars[i] ? "bk-char-ok" : "bk-char-err";
    } else if (i === typedChars.length) {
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
  const targetChars = [...PROMPTS[currentPromptIdx].text];
  const typedChars = [...arenaInput.value];

  let correct = 0;
  let errors = 0;
  for (let i = 0; i < typedChars.length; i++) {
    if (i < targetChars.length && typedChars[i] === targetChars[i]) {
      correct++;
    } else {
      errors++;
    }
  }

  const totalTyped = typedChars.length;
  const accuracy = totalTyped > 0 ? Math.round((correct * 100) / totalTyped) : 100;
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

  if (finished && wpm > personalBestWpm && totalTyped >= 10) {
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

  const targetLen = [...PROMPTS[currentPromptIdx].text].length;
  const typedLen = [...arenaInput.value].length;
  if (typedLen >= targetLen && arenaInput.value === PROMPTS[currentPromptIdx].text) {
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
