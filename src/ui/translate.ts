import { type Card, type Row, cardFromText } from "../core/card";
import { gemNames, gemTexts, mapContents, passives, terms } from "../core/data";
import { termsFromScreen, withTerms, withoutTerms } from "../core/keywords";
import { mapFromScreen, passiveFromScreen } from "../core/passive";
import { type ScreenLine, cardFromScreen, linesNearCursor } from "../core/screen";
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
    ?? first(rests, (s) => linesNearCursor(s, cursor));
  return withTerms(card, found);
}

export function showCard(root: HTMLElement, card: Card) {
  const missing = language !== "en" && card.sections.flat().some((r) => !r.translated);
  root.replaceChildren(
    header(card),
    h("div", { className: "translation" }, ...card.sections.map((s) => h("ul", {}, ...s.map(row)))),
    missing ? h("p", { className: "note" }, t("untranslated")) : "");
}

function header({ name, base, rarity, chips, tier }: Card) {
  return h("header", { className: `item ${rarity}` },
    h("h1", {}, name ?? t("translateTitle"), badge(tier, "Tier ")),
    base && h("p", {}, base),
    chips.length > 0 && h("p", { className: "chips" }, ...chips.map((c) => h("span", {}, ...inLanguage(c.text, c.source)))));
}

function row({ source, text, translated, kind, tier }: Row) {
  if (!translated) return h("li", { className: language === "en" ? "stat" : "missing" }, badge(tier), ...inLanguage(source, source));
  if (kind === "tags") {
    const english = source.split(", ");
    return h("li", { className: "chips" }, ...text.split(", ").map((tag, i) => h("span", {}, ...inLanguage(tag, english[i] ?? tag))));
  }
  if (kind === "prop") {
    const [label, value] = split(text), [enLabel, enValue] = split(source);
    return h("li", { className: "prop" }, h("span", {}, ...inLanguage(label, enLabel)), h("strong", {}, ...inLanguage(value, enValue)));
  }
  return h("li", { className: kind === "name" ? "heading" : kind ?? "stat" }, badge(tier), h("span", {}, ...inLanguage(text, source)));
}

function split(line: string): [label: string, value: string] {
  const at = line.indexOf(":");
  return at < 0 ? [line, ""] : [line.slice(0, at), line.slice(at + 1).trim()];
}

export const badge = (tier: number | undefined, before = "T") => tier !== undefined && h("span", { className: "badge" }, `${before}${tier}`);
