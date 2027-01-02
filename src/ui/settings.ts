import { type Settings, api } from "../api";
import { type Key, t } from "../i18n";
import { h } from "./dom";
import { type HotkeyName, hotkeyButton } from "./hotkey";
import { LANGUAGES } from "./language";

/** Ayar satırları. */
function settingFields(settings: Settings) {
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

  const number = (key: "unique_least", min: number, max: number) => {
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

  return { status, save, select, field, hotkey, number };
}

/** NeverSink doğrudan kurulur; Fubgun'ınki yalnızca oyunun sitesinden alınabildiği için sayfası açılır. Çeşidi oyunda seçilir. */
function filterField({ status, select }: ReturnType<typeof settingFields>, installed: () => void) {
  const button = h("button", { type: "button" }, t("installFilter"));
  const node = select("neversink", [["neversink", "NeverSink"], ["fubgun", "Fubgun"]], (v) => (button.textContent = t(v === "fubgun" ? "openPage" : "installFilter")));
  button.onclick = async () => {
    if (node.value === "fubgun") {
      status.textContent = t("fubgunOpened");
      return api.openFubgun();
    }
    button.disabled = true;
    status.textContent = t("installingFilter");
    try {
      status.textContent = t("filterInstalled", { v: await api.installFilter() });
      installed();
    } catch (error) {
      status.textContent = error === "network" ? t("filterFailed") : error === "no_game" ? t(error) : String(error);
    }
    button.disabled = false;
  };
  return h("div", { className: "field" }, h("span", {}, t("itemFilter")), h("span", {}, node, button));
}

const COMMON = [
  "Divine Orb", "Mirror of Kalandra", "Hinekora's Lock", "Perfect Exalted Orb", "Greater Exalted Orb", "Exalted Orb", "Perfect Chaos Orb", "Greater Chaos Orb", "Chaos Orb",
  "Orb of Annulment", "Fracturing Orb", "Perfect Jeweller's Orb", "Vaal Orb", "Waystones",
];

/** Yazdıkça süzülen item listesi. Kutuya bir daha ya da boşluğa tıklanınca, Esc'ye basılınca kapanır. */
function itemPicker(items: () => string[], choose: (item: string) => void) {
  const list = h("div", { className: "picker-list", role: "listbox", id: "sound-items", hidden: true });
  let at = -1;
  const mark = (to: number) => {
    list.children[at]?.setAttribute("aria-selected", "false");
    at = to;
    list.children[at]?.setAttribute("aria-selected", "true");
    list.children[at]?.scrollIntoView({ block: "nearest" });
  };
  const show = (open: boolean) => {
    if (open) {
      const typed = input.value.trim().toLowerCase();
      const found = items().filter((i) => i.toLowerCase().includes(typed));
      list.replaceChildren(...found.map((item) => h("div", { role: "option" }, item)));
      if (!found.length) list.append(h("p", { className: "missing" }, t("notListed")));
      at = -1;
      if (typed && found.length) mark(0);
    }
    list.hidden = !open;
    input.ariaExpanded = String(open);
  };
  const take = (option?: Element | null) => {
    if (!option || option.role !== "option") return;
    input.value = "";
    show(false);
    choose(option.textContent!);
  };
  const input = h("input", {
    type: "text", placeholder: t("addItemHint"), ariaLabel: t("addItem"), autocomplete: "off", spellcheck: false, role: "combobox", ariaExpanded: "false",
    onclick: () => show(!!list.hidden),
    oninput: () => show(true),
    onblur: () => show(false),
    onkeydown: (e: KeyboardEvent) => {
      if (e.key === "Escape") show(false);
      else if (e.key === "Enter") {
        e.preventDefault();
        if (!list.hidden) take(list.children[at]);
      } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        if (list.hidden) show(true);
        const last = list.querySelectorAll("[role=option]").length - 1;
        mark(Math.min(last, Math.max(0, at + (e.key === "ArrowDown" ? 1 : -1))));
      }
    },
  });
  input.setAttribute("aria-controls", list.id);
  // Listeye basınca kutu odağı kaybedip listeyi kapatmasın.
  list.addEventListener("mousedown", (e) => e.preventDefault());
  list.addEventListener("click", (e) => take((e.target as Element).closest("[role=option]")));
  return h("span", { className: "picker" }, input, list);
}

/** Yere düşen item'ların sesleri: işaretlenen item seçilen dosyayı çalar, işaretsiz olan filtrenin kendi sesinde kalır. */
function soundSection(settings: Settings, { status }: ReturnType<typeof settingFields>) {
  let names: string[] = [];
  let items: string[] = [];
  const extra = new Set<string>();
  const fail = (error: unknown) => {
    status.textContent = ["no_filter", "sound_missing", "sound_type"].includes(error as string) ? t(error as Key) : String(error);
  };

  let player: HTMLAudioElement | undefined;
  const play = async (name: string) => {
    player?.pause();
    try {
      const url = URL.createObjectURL(new Blob([await api.readSound(name)]));
      player = new Audio(url);
      player.onended = player.onpause = () => URL.revokeObjectURL(url);
      await player.play();
    } catch (error) {
      fail(error);
    }
  };

  // Arka arkaya yapılan seçimler sırayla yazılır.
  let queue = Promise.resolve();
  const choose = (item: string, name?: string) => {
    const chosen = { ...settings.drop_sounds };
    if (name) chosen[item] = name;
    else delete chosen[item];
    settings.drop_sounds = chosen;
    draw();
    queue = queue.then(async () => {
      try {
        const left = await api.setDropSounds(chosen);
        status.textContent = left.length ? t("soundLeft", { n: left.join(", ") }) : t("soundSet");
      } catch (error) {
        fail(error);
      }
    });
  };

  const rows = h("div", { className: "sounds" });
  const row = (item: string) => {
    const name = settings.drop_sounds[item];
    const pick = h("select", { ariaLabel: item, onchange: () => choose(item, pick.value) },
      ...[...new Set([...names, ...(name ? [name] : [])])].map((n) => h("option", { value: n }, n.replace(/\.[^.]+$/, ""))));
    if (name) pick.value = name;
    const box = h("input", {
      type: "checkbox", checked: !!name,
      onchange: () => {
        if (!box.checked) return choose(item);
        if (names.length) return choose(item, names[0]);
        box.checked = false;
        status.textContent = t("noSounds");
      },
    });
    return h("div", { className: "field" }, h("label", {}, box, " ", item), name && h("span", {}, pick, h("button", { type: "button", onclick: () => void play(pick.value) }, t("playSound"))));
  };
  const draw = () => rows.replaceChildren(...[...new Set([...COMMON, ...Object.keys(settings.drop_sounds), ...extra])].map(row));

  const refresh = async () => {
    ({ names, items } = await api.dropSounds());
    draw();
  };
  const other = itemPicker(() => items, (item) => {
    extra.add(item);
    draw();
    status.textContent = "";
    [...rows.children].at(-1)?.scrollIntoView({ block: "nearest" });
  });

  const file = h("input", {
    type: "file", accept: ".wav,.mp3,.ogg", hidden: true,
    onchange: async () => {
      const chosen = file.files?.[0];
      file.value = "";
      if (!chosen) return;
      try {
        const name = chosen.size > 20 << 20 ? Promise.reject("sound_type") : api.addSound(chosen);
        status.textContent = t("soundAdded", { n: await name });
        await refresh();
      } catch (error) {
        fail(error);
      }
    },
  });
  const focus = () => (rows.isConnected ? void refresh() : window.removeEventListener("focus", focus));
  window.addEventListener("focus", focus);
  draw();
  void refresh();
  const root = h("section", {},
    h("h2", {}, t("dropSounds")),
    h("p", {}, h("button", { type: "button", className: "primary", onclick: () => file.click() }, t("addSound")), " ",
      h("button", { type: "button", onclick: () => void api.openSounds() }, t("soundFolder")), file),
    rows,
    h("div", { className: "field other" }, h("span", {}, t("addItem")), other));
  return { root, refresh };
}

export function showSettings(root: HTMLElement, settings: Settings) {
  const fields = settingFields(settings);
  const { status, save, select, field, hotkey, number } = fields;

  const sound = soundSection(settings, fields);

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
      field(t("coinPrices"), select(settings.coin_prices ? "on" : "off", [["on", t("on")], ["off", t("off")]], (v) => save({ coin_prices: v === "on" }))),
      filterField(fields, () => void sound.refresh()),
      h("div", { className: "field" }, h("span", {}, t("update")), h("span", {}, updateText, " ", update)),
      sound.root),
    status,
    h("p", { className: "note" }, t("leagueHint", { l: settings.league, p: settings.price_hotkey, t: settings.translate_hotkey })),
    h("p", { className: "note" }, t("rewardHint")),
    h("p", { className: "note" }, t("pickHint")),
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
