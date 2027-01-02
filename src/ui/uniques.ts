import type { UniqueMark, UniqueMarks } from "../api";
import { t } from "../i18n";
import { h } from "./dom";
import { rewardText } from "./rewards";

export function uniqueText({ divine, exalted, thin, more, choices, ground, name }: UniqueMark, language: string): string {
  const price = rewardText({ y: 0, amount: 1, exalted, divine, thin, pending: null }, language) + (more ? "+" : "");
  // Tanımlanmamış item'ın hangi unique olduğu yerden anlaşılmaz; en pahalı ihtimal yazılır.
  if (choices > 1) return t("uniqueMaybe", { p: price, n: name });
  return ground ? `${price} · ${name}` : price;
}

/** Değerli unique'lerin yanına yalnızca fiyatını yazar, çerçeve çizmez. Konumlar ekran pikselidir. */
export function showUniques(root: HTMLElement, { marks, font }: UniqueMarks, language: string) {
  const css = (pixels: number) => `${pixels / devicePixelRatio}px`;
  root.style.fontSize = css(font);
  root.replaceChildren(...marks.map((mark) => {
    const node = h("div", { className: `unique-mark ${mark.ground ? "ground" : ""} ${mark.coin ? "coin" : ""} ${mark.choices > 1 ? "maybe" : ""}` }, h("span", {}, uniqueText(mark, language)));
    Object.assign(node.style, { left: css(mark.x), top: css(mark.y), width: css(mark.w), height: css(mark.h) });
    return node;
  }));
}
