import type { RewardPrices, RewardRow } from "../api";
import { t } from "../i18n";
import { h } from "./dom";

export function rewardText(row: RewardRow, language: string): string {
  if (row.pending !== null) return row.pending === 0 ? t("rewardPending") : t("rewardQueued", { n: row.pending });
  if (row.exalted === null || row.divine === null) return t("rewardUnknown");
  const [value, unit] = row.divine >= 1 ? [row.divine, "div"] : [row.exalted, "ex"];
  const digits = value >= 100 ? 0 : value >= 0.1 ? 1 : 2;
  const number = value.toLocaleString(language === "en" ? "en" : "tr", { maximumFractionDigits: digits });
  const price = `${row.thin ? "~" : ""}${number} ${unit}`;
  return row.amount === null ? t("rewardEach", { p: price }) : price;
}

/** Fiyatları ödül satırlarının hizasına yazar. Konumlar ekran pikselidir. */
export function showRewards(root: HTMLElement, { rows, font, left }: RewardPrices, language: string) {
  const css = (pixels: number) => `${pixels / devicePixelRatio}px`;
  // Fiyatı bilinmeyen satır daha değerli olabilir; o zaman hiçbiri "en değerli" diye gösterilmez.
  const best = rows.length > 1 && rows.every((row) => row.exalted !== null) ? Math.max(...rows.map((row) => row.exalted!)) : undefined;
  root.style.fontSize = css(font);
  root.replaceChildren(...rows.map((row) => {
    const kind = row.exalted === null ? "unknown" : row.exalted === best ? "best" : "";
    const node = h("div", { className: `reward ${left ? "left" : ""} ${kind}` }, rewardText(row, language));
    node.style.top = css(row.y);
    return node;
  }));
}
