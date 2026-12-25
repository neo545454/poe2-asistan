import { type Applied, type Character, type Goal, type Improvements, type ItemChange, type PassiveChange, type PassiveNode, type Settings, type SupportChange, type Wanted, api } from "../api";
import { loadDescriptions } from "../core/data";
import { dps, slotName } from "../core/stats";
import { toTurkish } from "../core/turkish";
import { type Key, t } from "../i18n";
import { buildError, details, verdict } from "./compare";
import { type Change, costView } from "./cost";
import { h } from "./dom";
import { inLanguage } from "./language";

const GOALS: Goal[] = ["balanced", "dps", "ehp"];
const PARTS = ["passives", "supports", "items"] as const;

type Work = (task: () => Promise<Character | null>) => Promise<void>;
interface Run {
  character: Character; goal: Goal; found: Partial<Improvements>; error?: unknown; busy: boolean;
  /** Seçilen öneriler ve ekranda görünen adları */
  chosen: Map<Change, string>;
  together?: { result?: Applied; names: string[]; error?: unknown; cost?: ReturnType<typeof costView> };
}
/** Sekme veya dil değişince yeniden hesaplanmaz. */
let run: Run | undefined;
let goal: Goal = "balanced";
let redraw = () => {};
/** Yalnızca seçim çubuğunu ve birlikte sonucu çizer; listede açık ayrıntılar ve kaydırma yeri korunur. */
let drawBar = () => {};

async function start(character: Character) {
  const mine: Run = (run = { character, goal, found: {}, busy: true, chosen: new Map() });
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

async function combine(mine: Run, settings: Settings) {
  const changes = [...mine.chosen.keys()];
  const names = [...mine.chosen.values()];
  const together: Run["together"] = (mine.together = { names });
  drawBar();
  try {
    const result = (together.result = await api.applyChanges(changes.map((c) => c.apply), mine.goal));
    together.cost = costView({ result, changes, settings, goal: mine.goal, level: mine.character.level, equipped: mine.found.items?.equipped ?? {},
      alive: () => run === mine && mine.together === together });
  } catch (error) {
    together.error = error;
  }
  // Hesap sürerken seçim değiştiyse sonuç artık geçerli değildir.
  if (run === mine && mine.together === together) {
    drawBar();
    document.querySelector(".together")?.scrollIntoView({ block: "center" });
  }
}

/** Karakteri en çok güçlendirecek değişiklikler. Düğmeye basılınca hesaplanır, bölümler bittikçe görünür. */
export function showImprovements(character: Character, work: Work, find: (wanted: Wanted) => void, settings: Settings): HTMLElement {
  const root = h("section", { className: "improve" });
  if (run?.character !== character) run = undefined;
  const bar = h("div", { className: "bar" });
  drawBar = () => bar.replaceChildren(...(run ? togetherView(run, work, () => redraw(), settings) : []));
  choose = (change, name, on) => {
    if (!run) return;
    if (on) run.chosen.set(change, name);
    else run.chosen.delete(change);
    run.together = undefined;
    drawBar();
  };
  redraw = () => {
    const select = h("select", { ariaLabel: t("goal"), disabled: !!run?.busy, onchange: () => { goal = select.value as Goal; void start(character); } },
      ...GOALS.map((g) => h("option", { value: g }, t(`goal_${g}` as Key))));
    select.value = goal;
    root.replaceChildren(
      h("h2", {}, t("improve")),
      h("p", { className: "note" }, t(run ? "improveAlone" : "improveHint")),
      h("div", { className: "actions-inline" }, h("label", {}, `${t("goal")}: `, select),
        h("button", { type: "button", className: "primary", disabled: !!run?.busy, onclick: () => void start(character) }, t(run ? "improveAgain" : "improveRun"))),
      ...(run ? sections(run.found, (change) => find({ lines: change.lines, slots: change.slots, equipped: run?.found.items?.equipped ?? {}, level: character.level })) : []),
      bar,
      h("p", { className: "message", role: "status" }, run?.busy ? t("improving") : run?.error ? buildError(run.error) : ""));
    drawBar();
  };
  redraw();
  return root;
}

let choose: (change: Change, name: string, on: boolean) => void = () => {};

function togetherView(run: Run, work: Work, clear: () => void, settings: Settings): Array<HTMLElement> {
  if (!run.chosen.size) return [];
  const { together } = run;
  const result = together?.result;
  const waiting = !!together && !result && !together.error;
  together?.cost?.draw();
  return [
    ...(result ? [combined(result, together!.names, work)] : []),
    ...(together?.cost ? [together.cost.root] : []),
    ...(together?.error ? [h("p", { className: "message", role: "alert" }, buildError(together.error))] : []),
    h("div", { className: "actions" },
      h("span", { className: "count", role: "status" }, waiting ? t("improving") : t("selected", { n: run.chosen.size })),
      h("button", { type: "button", onclick: () => { run.chosen.clear(); run.together = undefined; clear(); } }, t("clearChoice")),
      !result && h("button", { type: "button", className: "primary", disabled: waiting || run.busy, onclick: () => void combine(run, settings) }, t("together"))),
  ];
}

function combined(result: Applied, names: string[], work: Work) {
  const skipped = result.skipped.map((number) => names[number - 1]).join(", ");
  const code = h("textarea", { rows: 3, readOnly: true, hidden: true, ariaLabel: t("copyCode") });
  const copy = h("button", { type: "button", onclick: async () => {
    try {
      await navigator.clipboard.writeText(result.code);
      copy.textContent = t("copied");
    } catch {
      // Pano kapalıysa kod elle kopyalanabilsin.
      code.value = result.code;
      code.hidden = false;
      code.select();
    }
  } }, t("copyCode"));
  return h("section", { className: "together" }, h("h3", {}, t("togetherTitle")),
    h("div", { className: "comparison" },
      h("div", { className: "verdict" }, verdict(t("dpsLabel"), ...dps(result.before, result.after)), verdict(t("ehpLabel"), result.before.TotalEHP, result.after.TotalEHP)),
      ...result.problems.map((problem) => h("p", { className: "down" }, t(`p_${problem}`))),
      result.points !== 0 && h("p", {}, result.points > 0 ? t("needPoints", { n: result.points }) : t("freePoints", { n: -result.points })),
      !!result.attributes && h("p", { className: "note" }, t("attributeNodes", { n: result.attributes.count, a: result.attributes.name })),
      !!skipped && h("p", { className: "note" }, t("skipped", { g: skipped })),
      details(result)),
    h("p", { className: "note" }, t("adoptHint")),
    h("div", { className: "actions-inline" },
      h("button", { type: "button", className: "primary", onclick: () => work(() => api.adoptBuild(result.code)) }, t("adopt")), copy),
    code);
}

function sections({ passives, supports, items }: Partial<Improvements>, find: (change: ItemChange) => void): HTMLElement[] {
  return [
    ...(passives ? [section("impPoints", "impPointsHint", passives.points.map(passive)), section("impSwaps", "impSwapsHint", passives.swaps.map(passive))] : []),
    ...(supports ? [section("impSupports", undefined, supports.supports.map(support), supports.kept?.length ? t("kept", { g: supports.kept.join(", ") }) : undefined)] : []),
    ...(items ? [section("impItems", "impItemsHint", items.items.map((change) => item(change, find)))] : []),
  ];
}

const section = (title: Key, hint: Key | undefined, rows: HTMLElement[], note?: string) =>
  h("section", {}, h("h3", {}, t(title)), hint && rows.length > 0 && h("p", { className: "note" }, t(hint)),
    rows.length ? h("ul", {}, ...rows) : h("p", { className: "note" }, t("nothingBetter")), note && h("p", { className: "note" }, note));

const line = (text: string) => inLanguage(toTurkish(text), text);

function row(change: Change, name: string, title: Array<Node | string | false>, ...more: Array<Node | false>) {
  const box = h("input", { type: "checkbox", ariaLabel: t("select", { g: name }), checked: !!run?.chosen.has(change), onchange: () => choose(change, name, box.checked) });
  return h("li", { className: "choice" }, box, h("details", {},
    h("summary", {}, h("span", { className: "what" }, ...title),
      h("span", { className: "gain" }, verdict(t("dpsLabel"), ...dps(change.before, change.after)), verdict(t("ehpLabel"), change.before.TotalEHP, change.after.TotalEHP))),
    ...more, h("div", { className: "comparison" }, details(change))));
}

function nodes(title: Key, list: PassiveNode[]) {
  return h("div", {}, h("p", { className: "sub" }, `${t(title)}:`), h("ul", {}, ...list.map((node) =>
    h("li", {}, h("strong", { className: node.notable ? "key" : "" }, node.name), ...node.lines.map((text) => h("div", { className: "sub" }, ...line(text)))))));
}

const passive = (change: PassiveChange) => row(change, change.target.name,
  [h("strong", {}, change.target.name), h("small", {}, t("points", { n: change.points }))],
  change.unmeasured === true && h("p", { className: "note" }, t("unmeasured")),
  !!change.remove?.length && nodes("remove", change.remove),
  nodes("take", change.add));

const support = (change: SupportChange) => row(change, change.gem,
  [h("strong", {}, change.gem), h("small", {}, change.replaced ? t("insteadOf", { g: change.replaced }) : t("emptySocket")), !!change.lineage && h("span", { className: "badge" }, t("lineage"))],
  !!change.about && h("p", { className: "sub" }, ...line(change.about)));

const item = (change: ItemChange, find: (change: ItemChange) => void) => row(change, change.lines.join(" / "),
  [h("strong", {}, ...change.lines.flatMap((text) => [h("span", {}, ...line(text))])), h("small", {}, `${change.slots.map(slotName).join(", ")} · ${change.affix}`),
    h("button", { type: "button", className: "link", onclick: () => find(change) }, t("findOnMarket"))]);
