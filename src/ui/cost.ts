import { type Applied, type Goal, type ItemChange, type PassiveChange, type Settings, type SupportChange, type TradeError, api } from "../api";
import { cheapestCut, gain, keepingSearch, medianPrice, mostKept } from "../core/cost";
import { loadData } from "../core/data";
import { type Search, buildQuery, resultUrl } from "../core/query";
import { dps, slotName } from "../core/stats";
import { toTurkish } from "../core/turkish";
import { wantedSearch } from "../core/wanted";
import { language, t } from "../i18n";
import { buildError, verdict } from "./compare";
import { h } from "./dom";
import { inLanguage } from "./language";
import { errorText } from "./market";

export type Change = PassiveChange | SupportChange | ItemChange;
interface Input {
  result: Applied;
  changes: Change[];
  equipped: Record<string, string>;
  level: number;
  goal: Goal;
  settings: Settings;
  /** Seçim değiştiyse hesap bırakılır */
  alive: () => boolean;
}
/** Satın alınacak tek şey: bir yuvanın item'ı veya bir Lineage support */
interface Purchase {
  slot?: string;
  gem?: string;
  lines: string[];
  changes: Change[];
  state: "waiting" | "searching" | "priced" | "none" | "failed";
  error?: string;
  /** Divine cinsinden */
  price?: number;
  total?: number;
  keep?: number;
  own?: number;
  url?: string;
}
class Stopped extends Error {}

const PAGE = 10;
/** Ctrl+D'ye istek hakkı kalsın diye beklenir; bu süreden sonra yine de denenir. */
const PATIENCE = 90_000;
const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** Seçilen item'ların ve Lineage support'ların yaklaşık fiyatı. Satın alınacak bir şey yoksa boş döner. */
export function costView(input: Input): { root: HTMLElement; draw: () => void } | undefined {
  const { result, changes, settings, alive, goal } = input;
  const list = purchases(input);
  if (!list.length) return;
  const crafted = changes.some((c, i) => "gem" in c && !c.lineage && !result.skipped.includes(i + 1));

  let phase: "idle" | "busy" | "done" = "idle";
  let stopped = false;
  let rates: Record<string, number> = {};
  let failure = "";
  let advice: Array<HTMLElement> = [];
  let asked = 0;
  const losses = new Map<Purchase, number>();

  const title = h("h3", {}), hint = h("p", { className: "note" }), label = h("span", {});
  const budget = h("input", { type: "number", min: "0", step: "any", onchange: () => void advise() });
  const unit = h("select", { onchange: () => void advise() }, h("option", { value: "divine" }, "divine"), h("option", { value: "exalted" }, "exalted"));
  const button = h("button", { type: "button", className: "primary", onclick: () => (phase === "busy" ? (stopped = true) : void run()) });
  const body = h("div", {});
  const root = h("section", { className: "cost" }, title, hint, h("div", { className: "actions-inline" }, h("label", {}, label, budget, " ", unit), button), body);

  /** İstek hakkı dolunca bekler, hata verip durmaz. */
  async function polite<T>(request: () => Promise<T>): Promise<T> {
    const check = () => { if (stopped || !alive()) throw new Stopped(); };
    for (;;) {
      for (const begin = Date.now(); Date.now() - begin < PATIENCE && !(await api.tradeSpare()); await sleep(1000)) check();
      check();
      try {
        return await request();
      } catch (error) {
        const { kind, seconds = 0 } = error as TradeError & { seconds?: number };
        if (kind !== "rate_limit") throw error;
        for (let left = seconds + 1; left > 0; left--) {
          check();
          await sleep(1000);
        }
      }
    }
  }

  async function price(purchase: Purchase) {
    const { league, listing_status, range_percent } = settings;
    let query = (_keep: number): unknown => gemQuery(purchase.gem!, listing_status);
    let max = 0;
    if (purchase.slot) {
      const wanted = wantedSearch(input.equipped[purchase.slot] ?? "", purchase.lines, input.level, await loadData(), range_percent);
      if (!wanted || wanted.missing.length) {
        purchase.state = "failed";
        purchase.error = t("wantedMissing", { g: (wanted?.missing ?? purchase.lines).join(", ") });
        return;
      }
      const keeping = keepingSearch(wanted, purchase.changes.length);
      const search: Search = keeping.search;
      [max, purchase.own] = [keeping.max, keeping.own];
      query = (keep) => buildQuery({ ...search, keep }, listing_status);
    }
    const best = await mostKept(max, (keep) => polite(() => api.search(league, query(keep))));
    if (!best) return void (purchase.state = "none");
    const { result: listings } = await polite(() => api.fetch(best.found.result.slice(0, PAGE), best.found.id));
    purchase.price = medianPrice(listings.flatMap((l) => (l?.listing.price ? [l.listing.price] : [])), rates);
    purchase.state = purchase.price === undefined ? "none" : "priced";
    [purchase.total, purchase.keep, purchase.url] = [best.found.total, best.keep, resultUrl("search", league, best.found.id)];
  }

  async function run() {
    [phase, stopped, failure, advice] = ["busy", false, "", []];
    losses.clear();
    for (const purchase of list) Object.assign(purchase, { state: "waiting", price: undefined, total: undefined, url: undefined, error: undefined });
    draw();
    try {
      rates = await api.currencyRates(settings.league);
      for (const purchase of list) {
        purchase.state = "searching";
        drawBody();
        try {
          await price(purchase);
        } catch (error) {
          if (error instanceof Stopped) throw error;
          purchase.state = "failed";
          purchase.error = errorText(error);
        }
        drawBody();
      }
    } catch (error) {
      if (!(error instanceof Stopped)) failure = t("noRates");
      for (const purchase of list) if (purchase.state === "searching") purchase.state = "waiting";
    }
    phase = "done";
    draw();
    void advise();
  }

  const priced = () => list.filter((p) => p.price !== undefined);
  const sum = (items: Purchase[]) => items.reduce((total, p) => total + p.price!, 0);

  /** Bütçe aşılıyorsa en az kayıpla bırakılacakları bulur; sonuç motorda baştan hesaplanır. */
  async function advise() {
    const mine = ++asked;
    const current = () => mine === asked && alive();
    const show = (...nodes: HTMLElement[]) => { advice = nodes; drawBody(); };
    const limit = Number(budget.value) * (rates[unit.value] ?? 0);
    const items = priced();
    if (phase !== "done" || !items.length || !(limit > 0)) return show();
    if (sum(items) <= limit) return show(h("p", { className: "up" }, t(items.length === list.length ? "fitsBudget" : "fitsBudgetPart")));
    show(h("p", { className: "note" }, t("improving")));
    try {
      // Fiyatı bulunamayanlar alınamayacağı için hesaba katılmaz.
      const bought = changes.filter((c) => !list.some((p) => p.price === undefined && p.changes.includes(c)));
      const without = async (drop: Purchase[]) => api.applyChanges(bought.filter((c) => !drop.some((p) => p.changes.includes(c))).map((c) => c.apply), goal);
      const all = await without([]);
      for (const item of items) {
        if (!current()) return;
        if (!losses.has(item)) losses.set(item, gain(goal, (await without([item])).after, all.after));
      }
      const drop = cheapestCut(items.map((p) => ({ cost: p.price!, loss: losses.get(p)! })), limit).map((i) => items[i]);
      const rest = items.filter((p) => !drop.includes(p));
      const left = await without(drop);
      if (!current()) return;
      show(
        h("p", { className: "down" }, t("overBudget", { p: money(sum(items) - limit, rates) })),
        ...(rest.length ? [h("p", {}, t("dropThese", { g: drop.map(name).join(", ") }))] : []),
        h("p", { className: "note" }, rest.length ? t("dropLeaves", { p: money(sum(rest), rates) }) : t("dropAll")),
        h("div", { className: "verdict" }, verdict(t("dpsLabel"), ...dps(left.before, left.after)), verdict(t("ehpLabel"), left.before.TotalEHP, left.after.TotalEHP)));
    } catch (error) {
      if (current()) show(h("p", { className: "message" }, buildError(error)));
    }
  }

  const row = (p: Purchase) => h("tr", {},
    h("td", {}, h("strong", {}, name(p)), ...p.lines.map((line) => h("small", {}, ...inLanguage(toTurkish(line), line)))),
    h("td", {},
      p.state === "priced" ? h("span", { className: "price" }, `~${money(p.price!, rates)}`) : t(p.state === "searching" ? "searching" : p.state === "none" ? "costNone" : p.state === "failed" ? "costFailed" : "costWaiting"),
      !!p.error && h("small", {}, p.error),
      p.state === "priced" && h("small", {}, t("results", { n: p.total! }), !!p.own && ` · ${t("costKeeps", { k: p.keep!, n: p.own })}`)),
    h("td", {}, !!p.url && h("button", { type: "button", className: "link", onclick: () => void api.openSite(p.url!) }, `${t("openSite")} ↗`)));

  const drawBody = () => {
    if (phase === "idle") return body.replaceChildren();
    const items = priced();
    body.replaceChildren(
      h("table", {}, h("tbody", {}, ...list.map(row),
        items.length > 0 && h("tr", {}, h("td", {}, h("strong", {}, t("costTotal"))), h("td", { colSpan: 2 }, h("span", { className: "price" }, `~${money(sum(items), rates)}`),
          items.length < list.length && h("small", {}, t("costPart", { n: list.length - items.length })))))),
      failure ? h("p", { className: "message", role: "alert" }, failure) : "",
      ...advice,
      h("p", { className: "note" }, t("costNote"), crafted && ` ${t("costSupports")}`));
  };
  const draw = () => {
    title.textContent = t("cost");
    hint.textContent = t("costHint");
    label.textContent = `${t("budget")}: `;
    button.textContent = t(phase === "busy" ? "stop" : phase === "done" ? "improveAgain" : "costRun");
    drawBody();
  };
  draw();
  return { root, draw };
}

const name = (p: Purchase) => (p.slot ? slotName(p.slot) : p.gem!);

/** Aynı yuvaya eklenen özellikler tek item'dır. En çok kazandıran önce aranır. */
function purchases({ result, changes, goal }: Input): Purchase[] {
  const bySlot = new Map<string, Purchase>();
  const list: Purchase[] = [];
  for (const { number, slot } of result.placed) {
    const change = changes[number - 1] as ItemChange;
    let purchase = bySlot.get(slot);
    if (!purchase) bySlot.set(slot, (purchase = { slot, lines: [], changes: [], state: "waiting" }));
    purchase.lines.push(...change.lines);
    purchase.changes.push(change);
  }
  list.push(...bySlot.values());
  changes.forEach((change, i) => {
    if ("gem" in change && change.lineage && !result.skipped.includes(i + 1)) list.push({ gem: change.gem, lines: [], changes: [change], state: "waiting" });
  });
  const worth = (p: Purchase) => p.changes.reduce((total, c) => total + gain(goal, c.before, c.after), 0);
  return list.sort((a, b) => worth(b) - worth(a));
}

const gemQuery = (gem: string, status: string) => ({
  query: { status: { option: status }, type: gem, stats: [{ type: "and", filters: [] }], filters: { trade_filters: { filters: { collapse: { option: "true" } } } } },
  sort: { price: "asc" },
});

/** 1 divine'dan ucuzsa exalted olarak yazılır. */
function money(divine: number, rates: Record<string, number>): string {
  const small = divine < 1 && rates.exalted > 0;
  const value = small ? divine / rates.exalted : divine;
  return `${value.toLocaleString(language === "en" ? "en" : "tr", { maximumFractionDigits: value < 0.1 ? 2 : value < 10 ? 1 : 0 })} ${small ? "ex" : "div"}`;
}
