import type { Settings } from "../api";
import { t } from "../i18n";
import { h } from "./dom";

export type HotkeyName = "price_hotkey" | "translate_hotkey" | "app_hotkey" | "mark_hotkey" | "route_hotkey" | "detonator_hotkey" | "reset_hotkey";

/** Tıklanınca yeni tuş bekleyen düğme. Esc veya başka yere tıklamak vazgeçer. */
export function hotkeyButton(settings: Settings, key: HotkeyName, save: (change: Partial<Settings>) => Promise<unknown>, invalid: () => void) {
  let waiting = false;
  const stop = () => {
    waiting = false;
    button.textContent = settings[key];
  };
  const button = h("button", {
    type: "button", className: "hotkey", title: t("changeKey"),
    onclick: () => {
      waiting = true;
      button.textContent = t("pressKey");
    },
    onblur: stop,
    onkeydown: async (e: KeyboardEvent) => {
      if (!waiting) return;
      e.preventDefault();
      if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
      if (e.key !== "Escape") {
        const name = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.code.replace(/^(Key|Digit)/, "")].filter(Boolean).join("+");
        // Tek başına harf, oyunda yazı yazmayı ve yetenek tuşlarını bozar.
        if (!e.ctrlKey && !e.altKey && !/^F\d+$/.test(e.code)) invalid();
        else await save({ [key]: name });
      }
      stop();
    },
  }, settings[key]);
  return button;
}
