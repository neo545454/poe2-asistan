import { type Character, type Settings, type Summary, type Wanted, api } from "../api";
import { formatStat, mainDps, slotName, statName } from "../core/stats";
import { language, t } from "../i18n";
import { buildError } from "./compare";
import { h } from "./dom";
import { showImprovements } from "./improve";
import { inLanguage } from "./language";
import { toast } from "./toast";

const SHOWN: Array<[Exclude<keyof Summary, "skills">, label: string, format: string]> = [
  ["FullDPS", "Full DPS", ".0f"], ["CombinedDPS", "Combined DPS", ".0f"], ["TotalEHP", "Effective Hit Pool", ".0f"],
  ["Life", "Total Life", "d"], ["EnergyShield", "Energy Shield", "d"], ["Mana", "Total Mana", "d"], ["Spirit", "Total Spirit", "d"], ["Armour", "Armour", "d"], ["Evasion", "Evasion rating", "d"],
  ["FireResist", "Fire Resistance", "d%%"], ["ColdResist", "Cold Resistance", "d%%"], ["LightningResist", "Lightning Resistance", "d%%"], ["ChaosResist", "Chaos Resistance", "d%%"],
];

/** Sekmeler arasında gezinince karakter yeniden hesaplanmaz. */
let character: Character | null | undefined;

/** "Karakterimi güncelle"ye basıldıktan sonra: adımlar gösterilir, PoB2'deki yeni kayıt beklenir. */
let refresh: { found: boolean; since: number } | undefined;

const downloadPob = () => h("button", { type: "button", onclick: () => void api.downloadPob2() }, t("downloadPob"));

/** İzlenen PoB2 kaydı değişince motor karakteri yeniler. */
export function updateCharacter(info: Character) {
  character = info;
  announce(info);
}

function announce(info: Character) {
  refresh = undefined;
  toast(t("refreshDone", { c: info.ascendancy && info.ascendancy !== "None" ? info.ascendancy : info.class, n: info.level }));
}

/**
 * PoB2 karakteri oyun hesabından kendi izniyle alır; bu izin başka programa verilemez.
 * Bu yüzden düğme PoB2'yi açar, ne yapılacağını yazar ve kaydı bekler.
 */
function refresher(info: Character, work: (task: () => Promise<Character | null>) => Promise<void>) {
  const root = h("section", { className: "refresh" });
  const start = async () => {
    const since = Date.now();
    refresh = { since, found: await api.openPob2().catch(() => false) };
    draw();
    if (!info.follow) void firstSave(since);
  };
  // Henüz izlenen kayıt yoksa düğmeden sonra PoB2'ye kaydedilen ilk build izlenmeye başlar.
  const firstSave = async (since: number) => {
    while (root.isConnected && refresh?.since === since) {
      const saved = (await api.savedBuilds().catch(() => []))[0];
      if (saved && saved.time > since && root.isConnected) {
        return work(async () => {
          const followed = await api.followBuild(saved.path);
          announce(followed);
          return followed;
        });
      }
      await new Promise((resolve) => setTimeout(resolve, 3000));
    }
  };
  const draw = () => {
    const steps = [info.follow ? t("refreshOpen", { b: info.follow.name }) : t("refreshNew"), t("refreshPick"), t("refreshImport"), t("refreshSave")];
    root.replaceChildren(
      h("button", { type: "button", className: "primary", onclick: () => void start() }, t(refresh ? "refreshAgain" : "refreshCharacter")),
      refresh ? h("div", {},
        h("p", {}, t(refresh.found ? "refreshSteps" : "refreshNoPob")),
        !refresh.found && downloadPob(),
        h("ol", {}, ...steps.map((s) => h("li", {}, s))),
        h("p", { className: "note", role: "status" }, t("refreshWaiting"))) : "");
  };
  draw();
  if (refresh && !info.follow) queueMicrotask(() => refresh && void firstSave(refresh.since));
  return root;
}

/** PoB2'de kayıtlı build'i seçtirir; seçilen dosya bundan sonra izlenir. */
function savedBuilds(work: (task: () => Promise<Character | null>) => Promise<void>) {
  const root = h("section", {});
  const load = async () => {
    const list = await api.savedBuilds().catch(() => []);
    const select = h("select", { ariaLabel: t("savedBuilds") }, ...list.map((b) => h("option", { value: b.path }, `${b.name} (${when(b.time)})`)));
    root.replaceChildren(
      h("h3", {}, t("savedBuilds")),
      h("p", { className: "note" }, t(list.length ? "savedHint" : "savedNone")),
      h("p", { className: "actions-inline" }, list.length > 0 && select,
        list.length > 0 && h("button", { type: "button", className: "primary", onclick: () => work(() => api.followBuild(select.value)) }, t("follow")),
        h("button", { type: "button", onclick: () => void load() }, t("refreshList")),
        !list.length && downloadPob()));
  };
  void load();
  return root;
}

const when = (time: number) => new Date(time).toLocaleString(language === "en" ? "en" : "tr", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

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
      savedBuilds(work),
      h("h3", {}, t("buildByCode")),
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

/** Birlikte kullanılan yetenekler işaretlenir; hesap düğmeye basınca bir kez yapılır. */
function skillPicker(info: Character, work: (task: () => Promise<Character | null>) => Promise<void>) {
  const chosen = new Set(info.chosen);
  const run = h("button", { type: "button", className: "primary", hidden: true, onclick: () => work(() => api.buildSkills([...chosen].sort((a, b) => a - b))) }, t("buildSkillRun"));
  const chips = info.skills.map(({ index, label }) => {
    const chip = h("button", { type: "button", className: "chip", ariaPressed: String(chosen.has(index)), onclick: () => {
      if (!chosen.delete(index)) chosen.add(index);
      chip.ariaPressed = String(chosen.has(index));
      run.hidden = !chosen.size || (chosen.size === info.chosen.length && info.chosen.every((i) => chosen.has(i)));
    } }, label);
    return chip;
  });
  return h("section", { className: "skills" }, h("h3", {}, t("buildSkill")), h("p", { className: "note" }, t("buildSkillHint")),
    h("div", { className: "chips" }, ...chips), run);
}

function summary(info: Character, work: (task: () => Promise<Character | null>) => Promise<void>) {
  const together = info.stats.skills;
  return h("section", { className: "character" },
    h("header", { className: "item unique" },
      h("h1", {}, info.ascendancy && info.ascendancy !== "None" ? info.ascendancy : info.class),
      h("p", {}, `${info.class}, ${t("buildLevel", { n: info.level })}`)),
    !!info.follow && h("p", { className: "note" }, t("following", { b: info.follow.name, d: when(info.follow.time) })),
    !info.follow && !info.planned && h("p", { className: "note" }, t("fromCode")),
    refresher(info, work),
    !!info.planned && h("div", { className: "plan" }, h("span", {}, t("planned")), h("button", { type: "button", onclick: () => work(api.revertBuild) }, t("revert"))),
    skillPicker(info, work),
    h("ul", { className: "totals" }, ...SHOWN.filter(([key]) => info.stats[key] !== undefined && !(key === "FullDPS" && !info.stats.FullDPS) && !(key === "CombinedDPS" && together)).map(([key, label, format]) =>
      h("li", { className: "prop" }, h("span", {}, ...inLanguage(...statName(label))), h("strong", {}, formatStat(key === "CombinedDPS" ? mainDps(info.stats) : info.stats[key], format)))),
      ...(together ?? []).map((s) => h("li", { className: "prop" }, h("span", {}, s.name), h("strong", {}, formatStat(s.dps, ".0f"))))),
    h("details", {}, h("summary", {}, t("buildItems")),
      h("ul", {}, ...info.items.map((i) => h("li", { className: "prop" }, h("span", {}, slotName(i.slot)), h("span", { className: `name ${i.rarity.toLowerCase()}` }, i.name))))),
    h("button", { type: "button", onclick: () => work(async () => { await api.removeBuild(); refresh = undefined; return null; }) }, t("buildRemove")));
}
