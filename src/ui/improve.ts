import { type Character, type Goal, type Improvements, type ItemChange, type PassiveChange, type PassiveNode, type SupportChange, api } from "../api";
import { loadDescriptions } from "../core/data";
import { dps, slotName } from "../core/stats";
import { toTurkish } from "../core/turkish";
import { type Key, t } from "../i18n";
import { buildError, details, verdict } from "./compare";
import { h } from "./dom";
import { inLanguage } from "./language";

const GOALS: Goal[] = ["balanced", "dps", "ehp"];
const PARTS = ["passives", "supports", "items"] as const;

interface Run { character: Character; goal: Goal; found: Partial<Improvements>; error?: unknown; busy: boolean }
/** Sekme veya dil değişince yeniden hesaplanmaz. */
let run: Run | undefined;
let goal: Goal = "balanced";
let redraw = () => {};

async function start(character: Character) {
  const mine: Run = (run = { character, goal, found: {}, busy: true });
  redraw();
  try {
    await loadDescriptions();
    for (const part of PARTS) {
      const found = await api.improve(part, mine.goal);
      if (run !== mine) return;
      Object.assign(mine.found, { [part]: found });
      redraw();
    }
  } catch (error) {
    mine.error = error;
  }
  mine.busy = false;
  if (run === mine) redraw();
}

/** Karakteri en çok güçlendirecek değişiklikler. Düğmeye basılınca hesaplanır, bölümler bittikçe görünür. */
export function showImprovements(character: Character): HTMLElement {
  const root = h("section", { className: "improve" });
  if (run?.character !== character) run = undefined;
  redraw = () => {
    const select = h("select", { ariaLabel: t("goal"), disabled: !!run?.busy, onchange: () => { goal = select.value as Goal; void start(character); } },
      ...GOALS.map((g) => h("option", { value: g }, t(`goal_${g}` as Key))));
    select.value = goal;
    root.replaceChildren(
      h("h2", {}, t("improve")),
      h("p", { className: "note" }, t(run ? "improveAlone" : "improveHint")),
      h("div", { className: "actions-inline" }, h("label", {}, `${t("goal")}: `, select),
        h("button", { type: "button", className: "primary", disabled: !!run?.busy, onclick: () => void start(character) }, t(run ? "improveAgain" : "improveRun"))),
      ...(run ? sections(run.found) : []),
      h("p", { className: "message", role: "status" }, run?.busy ? t("improving") : run?.error ? buildError(run.error) : ""));
  };
  redraw();
  return root;
}

function sections({ passives, supports, items }: Partial<Improvements>): HTMLElement[] {
  return [
    ...(passives ? [section("impPoints", "impPointsHint", passives.points.map(passive)), section("impSwaps", "impSwapsHint", passives.swaps.map(passive))] : []),
    ...(supports ? [section("impSupports", undefined, supports.supports.map(support), supports.kept?.length ? t("kept", { g: supports.kept.join(", ") }) : undefined)] : []),
    ...(items ? [section("impItems", "impItemsHint", items.items.map(item))] : []),
  ];
}

const section = (title: Key, hint: Key | undefined, rows: HTMLElement[], note?: string) =>
  h("section", {}, h("h3", {}, t(title)), hint && rows.length > 0 && h("p", { className: "note" }, t(hint)),
    rows.length ? h("ul", {}, ...rows) : h("p", { className: "note" }, t("nothingBetter")), note && h("p", { className: "note" }, note));

const line = (text: string) => inLanguage(toTurkish(text), text);

function row(change: PassiveChange | SupportChange | ItemChange, title: Array<Node | string | false>, ...more: Array<Node | false>) {
  return h("li", {}, h("details", {},
    h("summary", {}, h("span", { className: "what" }, ...title),
      h("span", { className: "gain" }, verdict(t("dpsLabel"), ...dps(change.before, change.after)), verdict(t("ehpLabel"), change.before.TotalEHP, change.after.TotalEHP))),
    ...more, h("div", { className: "comparison" }, details(change))));
}

function nodes(title: Key, list: PassiveNode[]) {
  return h("div", {}, h("p", { className: "sub" }, `${t(title)}:`), h("ul", {}, ...list.map((node) =>
    h("li", {}, h("strong", { className: node.notable ? "key" : "" }, node.name), ...node.lines.map((text) => h("div", { className: "sub" }, ...line(text)))))));
}

const passive = (change: PassiveChange) => row(change,
  [h("strong", {}, change.target.name), h("small", {}, t("points", { n: change.points }))],
  change.unmeasured === true && h("p", { className: "note" }, t("unmeasured")),
  !!change.remove?.length && nodes("remove", change.remove),
  nodes("take", change.add));

const support = (change: SupportChange) => row(change,
  [h("strong", {}, change.gem), h("small", {}, change.replaced ? t("insteadOf", { g: change.replaced }) : t("emptySocket")), !!change.lineage && h("span", { className: "badge" }, t("lineage"))],
  !!change.about && h("p", { className: "sub" }, ...line(change.about)));

const item = (change: ItemChange) => row(change,
  [h("strong", {}, ...change.lines.flatMap((text) => [h("span", {}, ...line(text))])), h("small", {}, `${change.slots.map(slotName).join(", ")} · ${change.affix}`)]);
