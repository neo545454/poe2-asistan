import { type Settings, api } from "../api";
import { highlightParts } from "../core/highlight";
import { type Language, language, t } from "../i18n";
import { h } from "./dom";

export const LANGUAGES: Array<[Language, short: string, name: string]> = [["tr", "TR", "Türkçe"], ["en", "EN", "English"], ["both", "TR+EN", "Türkçe + English"]];

/** Kaydedilen dil "settings" olayıyla iki pencereye de gider; ikisi de kendini o anda yeniler. */
export function languageSwitch(settings: Settings) {
  return h("div", { className: "languages", role: "group", ariaLabel: t("language") }, ...LANGUAGES.map(([value, short, name]) =>
    h("button", {
      type: "button", title: name, ariaPressed: String(value === settings.language), className: value === settings.language ? "active" : "",
      onclick: () => void api.save({ ...settings, language: value }),
    }, short)));
}

export const marked = (text: string, lang: "tr" | "en") =>
  highlightParts(text, lang).map((p) => (typeof p === "string" ? p : h("b", { className: p[0] }, p[1])));

/** Seçilen dildeki metin; ikisi de seçiliyse Türkçenin altında İngilizcesi durur. */
export function inLanguage(turkish: string, english: string): Array<Node | string> {
  if (language === "en" || turkish === english) return marked(english, "en");
  return language === "tr" ? marked(turkish, "tr") : [...marked(turkish, "tr"), h("small", {}, ...marked(english, "en"))];
}
