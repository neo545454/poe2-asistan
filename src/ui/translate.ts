import { type Card, type Row, cardFromText } from "../core/card";
import { gameText, gemNames, gemTexts, mapContents, passives, terms } from "../core/data";
import { isTranslatable, machineTranslate } from "../core/machine";
import { termsFromScreen, withTerms, withoutTerms } from "../core/keywords";
import { mapFromScreen, passiveFromScreen } from "../core/passive";
import { type ScreenLine, cardFromScreen, linesNearCursor, textUnderCursor } from "../core/screen";
import { language, t } from "../i18n";
import { h } from "./dom";
import { inLanguage } from "./language";

/** Metin oyundan alınamadıysa ekrandan okunan satırlar kullanılır. Tanınan bir şey yoksa undefined döner. */
export function readCard(text: string | null, screens: ScreenLine[][], cursor: [x: number, y: number]): Card | undefined {
  const all = screens.map((s) => termsFromScreen(s, terms));
  const found = all.reduce((most, t) => (t.length > most.length ? t : most), []);
  if (text) return withTerms(cardFromText(text, gemNames), found);
  const rests = screens.map((s, i) => withoutTerms(s, all[i]));
  const first = (screens: ScreenLine[][], find: (screen: ScreenLine[]) => Card | undefined) => {
    for (const screen of screens) {
      const card = find(screen);
      if (card) return card;
    }
  };
  const card = first(screens, (s) => passiveFromScreen(s, passives) ?? mapFromScreen(s, mapContents))
    ?? first(rests, (s) => cardFromScreen(s, gemNames, gemTexts))
    ?? first(rests, (s) => linesNearCursor(s, cursor, gameText))
    ?? (found.length ? undefined : first(rests, (s) => textUnderCursor(s, cursor)));
  return withTerms(card, found);
}

/** Resmî Türkçesi bulunamayan satırları motora çevirtir; art arda gelenler bir cümlenin parçası olabileceği için birleştirilir. Değişen olduysa true döner. */
export async function fillWithMachine(card: Card): Promise<boolean> {
  const groups: Array<{ section: number; at: number; size: number; source: string }> = [];
  card.sections.forEach((rows, section) => rows.forEach((r, at) => {
    if (r.translated || !isTranslatable(r.source)) return;
    const last = groups.at(-1);
    if (last?.section === section && last.at + last.size === at && !/[.!?:]$/.test(last.source)) {
      last.size++;
      last.source += ` ${r.source}`;
    } else groups.push({ section, at, size: 1, source: r.source });
  }));
  if (!groups.length) return false;
  const texts = await machineTranslate(groups.map((g) => g.source));
  // Sondan başlanır ki öndekilerin yeri kaymasın.
  groups.map((g, i) => ({ ...g, text: texts[i] })).reverse().forEach(({ section, at, size, source, text }) => {
    if (text.trim()) card.sections[section].splice(at, size, { source, text, translated: true, kind: "text", machine: true });
  });
  return true;
}

export function showCard(root: HTMLElement, card: Card) {
  const rows = card.sections.flat();
  const missing = language !== "en" && rows.some((r) => !r.translated), machine = language !== "en" && rows.some((r) => r.machine);
  root.replaceChildren(
    header(card),
    h("div", { className: "translation" }, ...card.sections.map((s) => h("ul", {}, ...s.map(row)))),
    machine ? h("p", { className: "note" }, t("machineNote")) : "",
    missing ? h("p", { className: "note" }, t("untranslated")) : "");
}

function header({ name, base, rarity, chips, tier }: Card) {
  return h("header", { className: `item ${rarity}` },
    h("h1", {}, name ?? t("translateTitle"), badge(tier, "Tier ")),
    base && h("p", {}, base),
    chips.length > 0 && h("p", { className: "chips" }, ...chips.map((c) => h("span", {}, ...inLanguage(c.text, c.source)))));
}

function row({ source, text, translated, kind, tier, machine }: Row) {
  if (!translated) return h("li", { className: language === "en" ? "stat" : "missing" }, badge(tier), ...inLanguage(source, source));
  if (kind === "tags") {
    const english = source.split(", ");
    return h("li", { className: "chips" }, ...text.split(", ").map((tag, i) => h("span", {}, ...inLanguage(tag, english[i] ?? tag))));
  }
  if (kind === "prop") {
    const [label, value] = split(text), [enLabel, enValue] = split(source);
    return h("li", { className: "prop" }, h("span", {}, ...inLanguage(label, enLabel)), h("strong", {}, ...inLanguage(value, enValue)));
  }
  return h("li", { className: `${kind === "name" ? "heading" : kind ?? "stat"}${machine ? " machine" : ""}` }, badge(tier), h("span", {}, ...inLanguage(text, source)));
}

function split(line: string): [label: string, value: string] {
  const at = line.indexOf(":");
  return at < 0 ? [line, ""] : [line.slice(0, at), line.slice(at + 1).trim()];
}

export const badge = (tier: number | undefined, before = "T") => tier !== undefined && h("span", { className: "badge" }, `${before}${tier}`);
