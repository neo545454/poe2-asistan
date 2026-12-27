import { type Settings, api } from "../api";
import { type Key, t } from "../i18n";
import { h } from "./dom";
import { type HotkeyName, hotkeyButton } from "./hotkey";
import { LANGUAGES } from "./language";

/** Ayar satırları; Ayarlar ve Expedition sekmeleri kullanır. */
export function settingFields(settings: Settings) {
  const status = h("p", { className: "message", role: "status" });
  const save = async (change: Partial<Settings>) => {
    try {
      await api.save({ ...settings, ...change });
      Object.assign(settings, change);
      status.textContent = t("saved");
      return true;
    } catch (error) {
      status.textContent = error === "hotkey_invalid" || error === "hotkey_same" ? t(error) : String(error);
      return false;
    }
  };

  const select = (value: string, options: Array<[string, string]>, change: (value: string) => void) => {
    const node = h("select", { onchange: () => change(node.value) }, ...options.map(([v, text]) => h("option", { value: v }, text)));
    node.value = value;
    return node;
  };
  const field = (label: string, ...controls: Node[]) => h("label", { className: "field" }, h("span", {}, label), h("span", {}, ...controls));

  const hotkey = (key: HotkeyName) => hotkeyButton(settings, key, save, () => (status.textContent = t("hotkey_invalid")));

  const number = (key: "range_percent" | "unique_least" | "route_bonus" | "route_radius_bonus", min: number, max: number) => {
    const node = h("input", {
      type: "number", min: String(min), max: String(max), value: String(settings[key]),
      onchange: () => {
        const value = Math.min(max, Math.max(min, Math.round(Number(node.value) || 0)));
        node.value = String(value);
        void save({ [key]: value });
      },
    });
    return node;
  };

  /** Sürgü; oynatırken kaydeder ki çizili rota hemen yenilensin. */
  const slider = (key: "route_reach", min: number, max: number) => {
    let timer: number | undefined;
    const shown = h("output", {}, `%${settings[key]}`);
    const node = h("input", {
      type: "range", min: String(min), max: String(max), value: String(settings[key]),
      oninput: () => {
        shown.textContent = `%${node.value}`;
        clearTimeout(timer);
        timer = window.setTimeout(() => void save({ [key]: Number(node.value) }), 150);
      },
    });
    return [node, new Text(" "), shown];
  };
  return { status, save, select, field, hotkey, number, slider };
}

export function showSettings(root: HTMLElement, settings: Settings) {
  const { status, save, select, field, hotkey, number } = settingFields(settings);

  const updateText = h("span", {});
  const update = h("button", {
    type: "button",
    onclick: async () => {
      update.disabled = true;
      try {
        const version = await api.update(false);
        updateText.textContent = version ? t("updateReady", { v: version }) : t("upToDate");
        if (version) {
          update.replaceWith(h("button", {
            type: "button", className: "primary",
            onclick: () => {
              updateText.textContent = t("installing");
              api.update(true).catch(() => (updateText.textContent = t("updateFailed")));
            },
          }, t("install")));
        }
      } catch (error) {
        updateText.textContent = t(error === "not_configured" ? "not_configured" : "updateFailed");
      }
      update.disabled = false;
    },
  }, t("checkUpdate"));

  root.replaceChildren(
    h("form", { className: "settings", onsubmit: (e: Event) => e.preventDefault() },
      field(t("language"), select(settings.language, LANGUAGES.map(([value, , name]) => [value, name]), (v) => save({ language: v }))),
      field(t("priceHotkey"), hotkey("price_hotkey")),
      field(t("translateHotkey"), hotkey("translate_hotkey")),
      field(t("appHotkey"), hotkey("app_hotkey")),
      field(t("popupSize"), select(String(settings.popup_size), ["70", "80", "90", "100"].map((v) => [v, t(`size_${v}` as Key)]), (v) => save({ popup_size: Number(v) }))),
      field(t("rewardPrices"), select(settings.reward_prices ? "on" : "off", [["on", t("on")], ["off", t("off")]], (v) => save({ reward_prices: v === "on" }))),
      field(t("uniquePrices"), select(settings.unique_prices ? "on" : "off", [["on", t("on")], ["off", t("off")]], (v) => save({ unique_prices: v === "on" }))),
      field(t("uniqueLeast"), number("unique_least", 1, 100000), new Text(" ex")),
      field(t("range"), number("range_percent", 0, 90), new Text(" %")),
      field(t("listing"), select(settings.listing_status,
        ["securable", "available", "online", "any"].map((v) => [v, t(`l_${v}` as Key)]), (v) => save({ listing_status: v }))),
      h("div", { className: "field" }, h("span", {}, t("update")), h("span", {}, updateText, " ", update))),
    status,
    h("p", { className: "note" }, t("leagueHint", { l: settings.league, p: settings.price_hotkey, t: settings.translate_hotkey })),
    h("p", { className: "note" }, t("rewardHint")),
    h("p", { className: "note" }, t("uniqueHint")),
    h("p", { className: "note" }, t("risk")));
}

/** Lig listesini alır; son okunan lig kapandıysa güncel lige geçer. */
export async function refreshLeagues(settings: Settings): Promise<boolean> {
  try {
    const { result } = await api.leagues();
    const leagues = result.filter((l) => l.realm === "poe2").map((l) => l.id);
    if (!leagues.length) return false;
    const league = leagues.includes(settings.league) ? settings.league : leagues[0];
    await api.save({ ...settings, leagues, league });
    Object.assign(settings, { leagues, league });
    return true;
  } catch {
    return false;
  }
}
