import { type BuildError, type Comparison, type SlotComparison, api } from "../api";
import { change, dps, formatStat, skillPairs, slotName, statName } from "../core/stats";
import { toTurkish } from "../core/turkish";
import { type Key, t } from "../i18n";
import { h } from "./dom";
import { inLanguage } from "./language";

export function buildError(error: unknown): string {
  const { code, message } = (error ?? {}) as Partial<BuildError>;
  const key = `b_${code}` as Key;
  const known = ["bad_code", "poe1_code", "old_tree", "bad_link", "network", "save", "no_file"].includes(code ?? "");
  return t(known ? key : "b_engine", { m: message ?? code ?? String(error) });
}

/** Item'ın karaktere etkisini hesaplatıp gösterir. Karakter eklenmemişse bölüm gizli kalır. Dönen işlev dil değişince yeniden çizer. */
export function showComparison(root: HTMLElement, item: string, name: string, mods: string[]): () => void {
  let result: Comparison | undefined;
  let failed: unknown;
  let done = false;
  let chosen = 0;

  const draw = () => {
    if (!done) return root.replaceChildren(h("p", { className: "note" }, t("comparing")));
    if (failed) return root.replaceChildren(h("p", { className: "note" }, buildError(failed)));
    if (!result) return;
    const slot = result.slots[chosen];
    if (!slot) return root.replaceChildren(h("p", { className: "note" }, t("noSlot")));
    const skipped = uncalculated(result, mods);
    root.replaceChildren(
      heading(result, slot, chosen, (index) => { chosen = index; draw(); }),
      h("div", { className: "verdict" },
        verdict(t("dpsLabel"), ...dps(slot.before, slot.after)),
        verdict(t("ehpLabel"), slot.before.TotalEHP, slot.after.TotalEHP)),
      skillGains(slot) || "",
      slot.stats.length ? details(slot) : h("p", { className: "note" }, t(slot.replaced?.startsWith(name) ? "sameItem" : "noDifference")),
      skipped.length > 0 && h("details", {}, h("summary", {}, t("notCalculated", { n: skipped.length })),
        h("ul", {}, ...skipped.map((line) => h("li", {}, ...inLanguage(toTurkish(line), line))))) || "");
  };

  // Karakter yoksa yazı bir an görünüp kaybolmasın.
  const waiting = setTimeout(() => (root.hidden = false), 150);
  api.compare(item).then((found) => {
    result = found ?? undefined;
    root.hidden = !result;
  }, (error) => {
    // PoB2'nin tanımadığı item (harita, orb) karşılaştırılmaz.
    if ((error as BuildError)?.code === "bad_item") return;
    failed = error;
    root.hidden = false;
  }).finally(() => {
    clearTimeout(waiting);
    done = true;
    if (result || failed) draw();
  });
  return draw;
}

/** PoB2, hikâye ve not satırlarını da "hesaplanmadı" sayar; yalnızca item'ın gerçek özellikleri gösterilir. */
export function uncalculated(result: Pick<Comparison, "unsupported" | "active">, mods: string[]): string[] {
  const letters = (text: string) => text.replace(/\([^)]*\)/g, "").replace(/[^a-z%]/gi, "").toLowerCase();
  const missing = new Set(result.unsupported.map(letters));
  // PoB2 iki satırlık özelliği ayrı ayrı bildirir; bütün hâli gösterilir ki çevrilebilsin.
  return result.active ? [] : mods.filter((m) => m.split("\n").some((line) => missing.has(letters(line))));
}

function heading(result: Comparison, slot: SlotComparison, chosen: number, choose: (index: number) => void) {
  const current = result.active ? t("activeHint") : slot.replaced ? t("equipped", { i: slot.replaced }) : t("emptySlot");
  if (result.slots.length < 2) return h("p", { className: "note" }, current);
  const select = h("select", { ariaLabel: t("slotChoice"), onchange: () => choose(Number(select.value)) },
    ...result.slots.map((s, i) => h("option", { value: String(i) }, slotName(s.label ?? s.slot))));
  select.value = String(chosen);
  return h("p", { className: "note slot" }, select, " ", current);
}

export function verdict(label: string, before: number | null | undefined, after: number | null | undefined) {
  const { text, direction } = change(before, after);
  return h("div", {}, h("span", {}, label), h("strong", { className: direction }, text || t("noChange")));
}

/** Birkaç yetenek seçiliyse her birinin kendi DPS değişimi; tek yetenekte boş. */
export function skillGains({ before, after }: Pick<SlotComparison, "before" | "after">): HTMLElement | false {
  const pairs = skillPairs(before, after);
  return pairs.length > 0 && h("div", { className: "skill-gains" }, ...pairs.map(([name, old, now]) => {
    const { text, direction } = change(old, now);
    return h("span", {}, `${name} `, h("strong", { className: direction }, text || t("noChange")));
  }));
}

export function details(slot: Pick<SlotComparison, "stats">) {
  const main = slot.stats.filter((s) => MAIN.has(s.stat) && !s.minion);
  const row = (s: SlotComparison["stats"][number]) => {
    const [turkish, english] = statName(s.label);
    return h("li", { className: "prop" },
      h("span", {}, s.minion && `${t("minions")}: `, ...inLanguage(turkish, english)),
      h("span", {}, `${formatStat(s.before, s.format)} → `, h("strong", { className: s.better ? "up" : "down" }, formatStat(s.after, s.format))));
  };
  return h("div", {},
    main.length > 0 && h("ul", {}, ...main.map(row)),
    slot.stats.length > main.length && h("details", {}, h("summary", {}, t("allChanges", { n: slot.stats.length })), h("ul", {}, ...slot.stats.map(row))));
}

const MAIN = new Set(["Life", "EnergyShield", "Mana", "Spirit", "Armour", "Evasion", "FireResist", "ColdResist", "LightningResist", "ChaosResist", "EffectiveMovementSpeedMod"]);
