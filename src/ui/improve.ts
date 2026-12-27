import { type Applied, type Character, type Goal, type Improvements, type ItemChange, type PassiveChange, type PassiveNode, type Settings, type SupportChange, type TreeData, type Wanted, api } from "../api";
import { loadDescriptions } from "../core/data";
import { dps, slotName } from "../core/stats";
import { toTurkish } from "../core/turkish";
import { type Key, t } from "../i18n";
import { buildError, details, skillGains, verdict } from "./compare";
import { type Change, costView } from "./cost";
import { h } from "./dom";
import { inLanguage } from "./language";
import { type Camera, treeView } from "./tree";

const GOALS: Goal[] = ["balanced", "dps", "ehp"];
const PARTS = ["passives", "supports", "items"] as const;

type Work = (task: () => Promise<Character | null>) => Promise<void>;
interface Run {
  character: Character; goal: Goal; found: Partial<Improvements>; error?: unknown; busy: boolean;
  /** Başladığı an (ms); süren hesabın takılmadığı düğmedeki süreden anlaşılır. */
  since: number;
  /** Seçilen öneriler ve ekranda görünen adları */
  chosen: Map<Change, string>;
  /** Önerilerde olmayan, ağaca tıklanarak eklenen pasifler */
  own: PassiveChange[];
  together?: { result?: Applied; names: string[]; error?: unknown; cost?: ReturnType<typeof costView> };
}
/** Sekme veya dil değişince yeniden hesaplanmaz. */
let run: Run | undefined;
let goal: Goal = "balanced";
let redraw = () => {};
/** Düğmenin yazısı; hesap sürerken her saniye yenilenir. */
let label = () => {};

function progress({ found, since }: Run) {
  const part = PARTS.findIndex((p) => !found[p]);
  const seconds = Math.floor((Date.now() - since) / 1000);
  return t("improveStep", { p: t(`part_${PARTS[Math.max(part, 0)]}` as Key), i: Math.max(part, 0) + 1, n: PARTS.length, s: `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}` });
}
/** Ağaç karakter başına bir kez alınır; bakılan yer sekme veya dil değişince korunur. */
let tree: { character: Character; data: Promise<TreeData>; camera: Partial<Camera> } | undefined;
/** Haritadan seçilince listedeki kutucuk da işaretlenir. */
const boxes = new Map<Change, HTMLInputElement>();
/** Yalnızca seçim çubuğunu ve birlikte sonucu çizer; listede açık ayrıntılar ve kaydırma yeri korunur. */
let drawBar = () => {};

async function start(character: Character) {
  const mine: Run = (run = { character, goal, found: {}, busy: true, since: Date.now(), chosen: new Map(), own: [] });
  redraw();
  const timer = setInterval(() => (run === mine ? label() : clearInterval(timer)), 1000);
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
  clearInterval(timer);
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
    map?.draw();
  };
  let map: ReturnType<typeof treeView> | undefined;
  const place = h("div", { className: "tree-place" });
  const own = h("ul", {});
  const ownSection = h("section", {}, h("h3", {}, t("treeOwn")), own);
  const toggle = (change: PassiveChange) => {
    const on = !run?.chosen.has(change);
    choose(change, change.target.name, on);
    const box = boxes.get(change);
    if (box) box.checked = on;
  };
  const openTree = async () => {
    if (tree?.character !== character) tree = { character, data: api.tree(), camera: {} };
    const { data, camera } = tree;
    try {
      const passives = (list: Iterable<Change>) => [...list].filter((c): c is PassiveChange => "target" in c);
      map = treeView({
        data: await data, camera, toggle,
        suggested: () => run?.found.passives?.points ?? [],
        own: () => run?.own ?? [],
        chosen: () => passives(run?.chosen.keys() ?? []),
        pick: async (id) => {
          const mine = run;
          const change = await api.treeNode(id);
          // Hesap sürerken hedef veya karakter değiştiyse seçim artık geçersizdir.
          if (!mine || run !== mine) return;
          mine.own.push(change);
          mine.chosen.set(change, change.target.name);
          own.append(passive(change));
          ownSection.hidden = false;
          choose(change, change.target.name, true);
        },
      });
      place.replaceChildren(map.root);
    } catch {
      if (tree?.data === data) tree = undefined;
      place.replaceChildren(h("p", { className: "note" }, t("treeFailed")));
    }
  };
  let opened = false;
  // Hedef hesap sürerken de değiştirilebilir; hesap yeni hedefle baştan başlar.
  // Bölümler bittikçe açık liste kapanmasın diye bu satır yeniden çizilmez.
  const select = h("select", { ariaLabel: t("goal"), onchange: () => { goal = select.value as Goal; void start(character); } },
    ...GOALS.map((g) => h("option", { value: g }, t(`goal_${g}` as Key))));
  select.value = goal;
  const hint = h("p", { className: "note" });
  const button = h("button", { type: "button", className: "primary", onclick: () => void start(character) });
  const controls = h("div", { className: "actions-inline" }, h("label", {}, `${t("goal")}: `, select), button);
  root.append(h("h2", {}, t("improve")), hint, controls);
  label = () => { button.textContent = run?.busy ? progress(run) : t(run ? "improveAgain" : "improveRun"); };
  redraw = () => {
    hint.textContent = t(run?.busy ? "improveWait" : run ? "improveAlone" : "improveHint");
    label();
    button.disabled = !!run?.busy;
    while (controls.nextSibling) controls.nextSibling.remove();
    boxes.clear();
    own.replaceChildren(...(run?.own ?? []).map((change) => passive(change)));
    ownSection.hidden = !run?.own.length;
    if (run?.found.passives && !opened) {
      opened = true;
      void openTree();
    }
    root.append(
      ...(run ? sections(run.found, (change) => find({ lines: change.lines, slots: change.slots, equipped: run?.found.items?.equipped ?? {}, level: character.level }), [place, ownSection]) : []),
      bar,
      h("p", { className: "message", role: "status" }, run?.busy ? t("improving") : run?.error ? buildError(run.error) : ""));
    drawBar();
    map?.draw();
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
      skillGains(result),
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

function sections({ passives, supports, items }: Partial<Improvements>, find: (change: ItemChange) => void, map: HTMLElement[]): HTMLElement[] {
  return [
    ...(passives ? [
      h("section", {}, h("h3", {}, t("impPoints")), h("p", { className: "note" }, t("impPointsHint")), map[0],
        passives.points.length ? h("ul", {}, ...passives.points.map((change, i) => passive(change, i + 1))) : h("p", { className: "note" }, t("nothingBetter"))),
      map[1], section("impSwaps", "impSwapsHint", passives.swaps.map((change) => passive(change)))] : []),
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
  boxes.set(change, box);
  return h("li", { className: "choice" }, box, h("details", {},
    h("summary", {}, h("span", { className: "what" }, ...title, skillGains(change)),
      h("span", { className: "gain" }, verdict(t("dpsLabel"), ...dps(change.before, change.after)), verdict(t("ehpLabel"), change.before.TotalEHP, change.after.TotalEHP))),
    ...more, h("div", { className: "comparison" }, details(change))));
}

function nodes(title: Key, list: PassiveNode[]) {
  return h("div", {}, h("p", { className: "sub" }, `${t(title)}:`), h("ul", {}, ...list.map((node) =>
    h("li", {}, h("strong", { className: node.notable ? "key" : "" }, node.name), ...node.lines.map((text) => h("div", { className: "sub" }, ...line(text)))))));
}

const passive = (change: PassiveChange, number?: number) => row(change, change.target.name,
  [h("strong", {}, number ? `${number}. ${change.target.name}` : change.target.name), h("small", {}, t("points", { n: change.points }))],
  change.unmeasured === true && h("p", { className: "note" }, t("unmeasured")),
  !!change.remove?.length && nodes("remove", change.remove),
  change.add.length > 0 && nodes("take", change.add));

const support = (change: SupportChange) => row(change, change.gem,
  [h("strong", {}, change.gem), !!change.skill && h("small", {}, t("forSkill", { s: change.skill })), h("small", {}, change.replaced ? t("insteadOf", { g: change.replaced }) : t("emptySocket")), !!change.lineage && h("span", { className: "badge" }, t("lineage"))],
  !!change.about && h("p", { className: "sub" }, ...line(change.about)));

const item = (change: ItemChange, find: (change: ItemChange) => void) => row(change, change.lines.join(" / "),
  [h("strong", {}, ...change.lines.flatMap((text) => [h("span", {}, ...line(text))])), h("small", {}, `${change.slots.map(slotName).join(", ")} · ${change.affix}`),
    h("button", { type: "button", className: "link", onclick: () => find(change) }, t("findOnMarket"))]);
