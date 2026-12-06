import { KeyMy } from "./keymy-widget.js";

await KeyMy.init("./pkg/keymy_web.js");
KeyMy.attachAll("[data-keymy='true']");

document.getElementById("bk-layout-select").addEventListener("change", (e) => {
  KeyMy.switchLayout(e.target.value);
});

document.getElementById("bk-theme-toggle").addEventListener("click", () => {
  KeyMy.toggleTheme();
});

document.querySelectorAll("[data-sample]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const select = document.getElementById("bk-layout-select");
    select.value = "avro-phonetic";
    KeyMy.switchLayout("avro-phonetic");
    const input = document.getElementById("bk-input");
    input.value = "";
    input.focus();
    for (const ch of btn.dataset.sample) {
      const res = KeyMy.processKey(ch, false, false, false);
      if (res.commit) {
        input.value += res.commit;
      } else if (res.preedit) {
        const idx = input.value.lastIndexOf(" ");
        input.value = (idx === -1 ? "" : input.value.slice(0, idx + 1)) + res.preedit;
      }
    }
    const tail = KeyMy.processKey(" ", false, false, false);
    if (tail.commit) {
      const idx = input.value.lastIndexOf(" ");
      input.value = (idx === -1 ? "" : input.value.slice(0, idx + 1)) + tail.commit.trim();
    }
  });
});

if ("serviceWorker" in navigator) {
  navigator.serviceWorker.register("./sw.js").catch(() => {});
}
