import { type Character, type Settings, type Summary, type Wanted, api } from "../api";
import { formatStat, slotName, statName } from "../core/stats";
import { t } from "../i18n";
import { buildError } from "./compare";
import { h } from "./dom";
import { showImprovements } from "./improve";
import { inLanguage } from "./language";

const SHOWN: Array<[keyof Summary, label: string, format: string]> = [
  ["FullDPS", "Full DPS", ".0f"], ["CombinedDPS", "Combined DPS", ".0f"], ["TotalEHP", "Effective Hit Pool", ".0f"],
  ["Life", "Total Life", "d"], ["EnergyShield", "Energy Shield", "d"], ["Mana", "Total Mana", "d"], ["Spirit", "Total Spirit", "d"], ["Armour", "Armour", "d"], ["Evasion", "Evasion rating", "d"],
  ["FireResist", "Fire Resistance", "d%%"], ["ColdResist", "Cold Resistance", "d%%"], ["LightningResist", "Lightning Resistance", "d%%"], ["ChaosResist", "Chaos Resistance", "d%%"],
];

/** Sekmeler arasında gezinince karakter yeniden hesaplanmaz. */
let character: Character | null | undefined;

export async function showBuild(root: HTMLElement, settings: Settings, find: (wanted: Wanted) => void) {
  const view = h("div", {});
  root.replaceChildren(view);
  const status = h("p", { className: "message", role: "status" });

  const work = async (task: () => Promise<Character | null>) => {
    for (const control of view.querySelectorAll<HTMLButtonElement>("button, select, textarea")) control.disabled = true;
    status.textContent = t("buildLoading");
    try {
      character = await task();
      status.textContent = "";
      draw();
    } catch (error) {
      status.textContent = buildError(error);
      for (const control of view.querySelectorAll<HTMLButtonElement>("button, select, textarea")) control.disabled = false;
    }
  };

  const form = () => {
    const input = h("textarea", { rows: 4, placeholder: t("buildPlaceholder"), ariaLabel: t("buildPlaceholder"), spellcheck: false });
    return h("div", {},
      h("p", {}, t("buildPaste", { p: settings.price_hotkey })),
      h("p", { className: "note" }, t("buildPasteHint")),
      input,
      h("button", { type: "button", className: "primary", onclick: () => input.value.trim() && work(() => api.loadBuild(input.value)) }, t("buildLoad")));
  };

  const draw = () => view.replaceChildren(
    ...(character ? [summary(character, work), showImprovements(character, work, find, settings), h("details", { className: "renew" }, h("summary", {}, t("buildChange")), form())] : [form()]),
    status, h("p", { className: "note" }, t("buildCredit")));

  if (character !== undefined) return draw();
  view.replaceChildren(status);
  await work(api.build);
  if (character === undefined) {
    // Kayıtlı karakter açılamadı; hata görünür kalır, yeni kod yüklenebilir.
    view.replaceChildren(form(), status);
  }
}

function summary(info: Character, work: (task: () => Promise<Character | null>) => Promise<void>) {
  const skill = h("select", { onchange: () => work(() => api.buildSkill(Number(skill.value))) },
    ...info.skills.map((s) => h("option", { value: String(s.index) }, s.label)));
  skill.value = String(info.skill);
  return h("section", { className: "character" },
    h("header", { className: "item unique" },
      h("h1", {}, info.ascendancy && info.ascendancy !== "None" ? info.ascendancy : info.class),
      h("p", {}, `${info.class}, ${t("buildLevel", { n: info.level })}`)),
    !!info.planned && h("div", { className: "plan" }, h("span", {}, t("planned")), h("button", { type: "button", onclick: () => work(api.revertBuild) }, t("revert"))),
    h("label", { className: "field" }, h("span", {}, t("buildSkill")), h("span", {}, skill)),
    h("ul", { className: "totals" }, ...SHOWN.filter(([key]) => info.stats[key] !== undefined && !(key === "FullDPS" && !info.stats.FullDPS)).map(([key, label, format]) =>
      h("li", { className: "prop" }, h("span", {}, ...inLanguage(...statName(label))), h("strong", {}, formatStat(info.stats[key], format))))),
    h("details", {}, h("summary", {}, t("buildItems")),
      h("ul", {}, ...info.items.map((i) => h("li", { className: "prop" }, h("span", {}, slotName(i.slot)), h("span", { className: `name ${i.rarity.toLowerCase()}` }, i.name))))),
    h("button", { type: "button", onclick: () => work(async () => { await api.removeBuild(); return null; }) }, t("buildRemove")));
}
