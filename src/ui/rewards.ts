import type { RewardPrices, RewardRow } from "../api";
import { t } from "../i18n";
import { h } from "./dom";

export function rewardText(row: Omit<RewardRow, "pick">, language: string): string {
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
  // Expedition'da öneri varsa yalnızca o öne çıkar; en pahalı olan her zaman en çok kazandıran değildir.
  // Fiyatı bilinmeyen satır daha değerli olabilir; o zaman hiçbiri "en değerli" diye gösterilmez.
  const picked = rows.some((row) => row.pick);
  const best = !picked && rows.length > 1 && rows.every((row) => row.exalted !== null) ? Math.max(...rows.map((row) => row.exalted!)) : undefined;
  root.style.fontSize = css(font);
  root.replaceChildren(...rows.map((row) => {
    const kind = row.pick ? "pick" : row.exalted === null ? "unknown" : row.exalted === best ? "best" : "";
    const node = h("div", { className: `reward ${left ? "left" : ""} ${kind}` }, row.pick ? t("rewardPick", { p: rewardText(row, language) }) : rewardText(row, language));
    node.style.top = css(row.y);
    return node;
  }));
}
