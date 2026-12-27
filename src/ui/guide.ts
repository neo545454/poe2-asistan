import type { Settings } from "../api";
import { type GuideKind, GOALS, guideSearch } from "../core/expedition-guide";
import { loadData, loadDescriptions } from "../core/data";
import { type Key, t } from "../i18n";
import { h } from "./dom";
import { openMarket } from "./market";

/** Açık aramalar; sekme değişince seçimler ve sonuçlar kaybolmaz. */
const open: Partial<Record<GuideKind, { root: HTMLElement; draw: () => void }>> = {};

const TIPS: Record<GuideKind, Key[]> = {
  waystone: ["guideWaystone1", "guideWaystone2", "guideWaystone3", "guidePlay2", "guidePlay3"],
  tablet: ["guideTablet1", "guideTablet2", "guideTablet3", "guideTablet4", "guidePlay3"],
};

/** Expedition için hangi waystone ya da tabletin alınacağını anlatır, aramasını programın içinde açar. */
export function showGuide(root: HTMLElement, settings: Settings, kind: GuideKind) {
  const now = open[kind];
  if (now) {
    now.draw();
    return root.replaceChildren(now.root);
  }
  const goals = (chosen = 0) => GOALS[kind].map(({ name }, i) =>
    h("button", { type: "button", className: chosen === i ? "primary" : "", onclick: () => void search(i) }, t(name)));

  async function search(goal: number) {
    const place = h("div", {});
    const mine = (open[kind] = { root: place, draw: () => {} });
    root.replaceChildren(place);
    const [data] = await Promise.all([loadData(), loadDescriptions()]);
    if (open[kind] !== mine) return;
    const found = guideSearch(kind, goal, data);
    const market = openMarket(place, found.item, found.search, data, settings, () => [
      h("p", { className: "actions-inline" }, h("button", { type: "button", onclick: () => { delete open[kind]; showGuide(root, settings, kind); } }, t("backToGuide")), ...goals(goal)),
      h("p", { className: "note" }, t("guideSearchHint")),
    ], undefined, true);
    mine.draw = market.draw;
    void market.run();
  }

  root.replaceChildren(
    h("h3", {}, t(`${kind}Title` as Key)),
    h("ul", { className: "guide" }, ...TIPS[kind].map((key) => h("li", {}, t(key)))),
    h("p", { className: "actions-inline" }, ...goals()),
    h("p", { className: "note" }, t("guideSources")));
}
