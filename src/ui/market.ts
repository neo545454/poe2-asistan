import { getCurrentWindow } from "@tauri-apps/api/window";
import { type ExchangeResult, type KnownPrice, type Listing, type Settings, type TradeError, type Wanted, api } from "../api";
import { type GameData, englishItem, isForeignItem, loadData, loadDescriptions } from "../core/data";
import { type Item, type Mod, parseItem } from "../core/parser";
import { type Filter, type Search, buildExchange, buildQuery, createSearch, fitSearch, lightQuery, resultUrl, setPercent, siteUrl } from "../core/query";
import { toTurkish } from "../core/turkish";
import { type Key, both, language, t } from "../i18n";
import { slotName } from "../core/stats";
import { wantedSearch } from "../core/wanted";
import { type Choice, findStats, statChoices, toFilter } from "../core/stat-search";
import { showComparison } from "./compare";
import { h } from "./dom";
import { inLanguage } from "./language";
import { badge } from "./translate";

const PAGE = 10;
/** Windows daha uzun adresleri tarayıcıya eksik iletebilir. */
const MAX_URL = 2000;
const HAVE = ["exalted", "divine"];

/** Item metnini gösterir ve "Ara"ya basılana kadar siteye hiçbir istek göndermez. Dönen işlev, dil değişince pencereyi seçimleri bozmadan yeniden çizer. */
export async function showMarket(root: HTMLElement, copied: string, settings: Settings): Promise<() => void> {
  const [data, text] = await Promise.all([loadData(), englishItem(copied), loadDescriptions()]);
  const item = parseItem(text, data);
  if (!item) {
    const draw = () => root.replaceChildren(...(isForeignItem(text)
      ? [message(t("foreignItem")), h("p", { className: "note text" }, text)] : [message(t("notItem"))]));
    draw();
    return draw;
  }
  const { draw, focus } = openMarket(root, item, createSearch(item, settings.range_percent), data, settings, () => [header(item)], text);
  focus();
  return draw;
}

/** "En çok ne kazandırır?" listesindeki item özelliğini arar. Düğmeye basmak aramanın kendisidir, istek hemen gider. */
export async function showWanted(root: HTMLElement, wanted: Wanted, settings: Settings, buttons: () => HTMLElement[]): Promise<() => void> {
  const [data] = await Promise.all([loadData(), loadDescriptions()]);
  let draw = () => {};
  const open = (slot: string) => {
    const found = wantedSearch(wanted.equipped[slot] ?? "", wanted.lines, wanted.level, data, settings.range_percent);
    const top = () => {
      const select = h("select", { ariaLabel: t("slotChoice"), onchange: () => open(select.value) }, ...wanted.slots.map((s) => h("option", { value: s }, slotName(s))));
      select.value = slot;
      return [
        h("p", { className: "actions-inline" }, ...buttons()),
        h("header", { className: "item wanted" },
          wanted.slots.length > 1 ? h("p", {}, `${t("slotChoice")}: `, select) : h("p", {}, t("wantedFor", { s: slotName(slot) })),
          ...wanted.lines.map((line) => h("h1", {}, ...inLanguage(toTurkish(line), line)))),
        !!found?.missing.length && message(t("wantedMissing", { g: found.missing.join(", ") })),
        h("p", { className: "note" }, t("wantedHint")),
      ];
    };
    // Aranacak özellik yoksa istek gönderilmez; aksi hâlde o türdeki bütün item'lar gelir.
    if (!found || found.missing.length === wanted.lines.length) {
      draw = () => root.replaceChildren(...top().filter((x) => x !== false));
      return draw();
    }
    const market = openMarket(root, found.item, found.search, data, settings, top);
    draw = market.draw;
    void market.run();
  };
  open(wanted.slots[0]);
  return () => draw();
}

/** `compare` verilirse item'ın karaktere etkisi, `details` verilirse ilanlardaki item'ların özellikleri de gösterilir ve arama sayfayı kaydırmaz. */
export function openMarket(root: HTMLElement, item: Item, search: Search, data: GameData, settings: Settings, top: () => Array<HTMLElement | false>, compare?: string, details = false) {
  const results = h("section", { className: "results", ariaLive: "polite" });
  const currency = !!item.tag && !item.isGem;
  const button = h("button", { className: "primary", onclick: () => run() }, t("search"));
  const site = h("button", { onclick: () => visit() }, t("openSite"));
  let busy = false;

  const have = HAVE.filter((c) => c !== item.tag);

  /** Aramayı sitede açar; satıcı verilirse yalnızca onun ilanlarını gösterir. */
  async function visit(seller?: string) {
    try {
      const { league, listing_status } = settings;
      const kind = currency ? "exchange" : "search";
      const body = currency ? buildExchange(item!.tag!, have, seller) : buildQuery(search, listing_status, seller);
      let url = siteUrl(kind, league, body);
      if (url.length > MAX_URL) url = resultUrl(kind, league, (await api[kind](league, currency || seller ? body : lightQuery(fitSearch(search).search, listing_status))).id);
      await api.openSite(url);
    } catch (error) {
      results.prepend(message(errorText(error)));
    }
  }

  async function run() {
    if (busy) return;
    busy = button.disabled = site.disabled = true;
    button.textContent = t("searching");
    let wait = 0;
    try {
      if (currency) {
        const found = await api.exchange(settings.league, buildExchange(item!.tag!, have));
        showExchange(results, found, visit);
      } else {
        const { found, dropped } = await lightSearch(search, settings);
        if (found.result.length) await showListings(results, found.id, found.total, found.result, visit, details);
        else results.replaceChildren(...nothing(search, () => { draw(); void run(); }));
        if (dropped.length) results.prepend(message(t("tooComplex", { g: dropped.map(filterName).join(", ") })));
      }
    } catch (error) {
      wait = waitSeconds(error);
      results.replaceChildren(message(wait > 0 ? t("rateLimitAuto", { n: duration(wait) }) : errorText(error)));
    }
    busy = site.disabled = false;
    // Rehberde özellikler değiştirilip yeniden aranır; sayfa yerinden oynamaz.
    if (!details) results.scrollIntoView({ block: "start" });
    countdown(button, wait, t("search"), async () => {
      // Pencere kapandıysa ya da başka item açıldıysa istek harcanmaz.
      if (button.isConnected && await getCurrentWindow().isVisible().catch(() => false)) void run();
    });
  }

  // Fiyatı poe.ninja'da duran item'da siteye sormaya gerek kalmaz; site sınırlıyken de görünür.
  const known = h("p", { className: "known", hidden: true });
  let price: KnownPrice | null = null;
  const drawKnown = () => {
    known.hidden = !price;
    // Site, para birimi değişimini girişsiz vermiyor; fiyat biliniyorsa arama düğmesi gösterilmez.
    button.hidden = currency && !!price;
    if (price) known.replaceChildren(h("strong", {}, knownText(price)), h("small", {}, t("knownFrom", { n: age(new Date(price.at * 1000).toISOString()) })));
  };
  if (item.rarity === "Unique" ? search.name : currency || item.isGem) {
    void api.knownPrice(settings.league, search.name ?? item.base, search.name && item.base, item.isGem ? item.props.gemLevel : undefined)
      .then((found) => { price = found; drawKnown(); }, () => {});
  }

  const comparison = h("section", { className: "comparison", hidden: true });
  const drawComparison = !compare || currency || item.isGem ? () => {} : showComparison(comparison, compare, item.name, item.mods.map((m) => m.text));

  const draw = () => {
    drawComparison();
    drawKnown();
    if (!button.disabled) button.textContent = t("search");
    site.textContent = t("openSite");
    root.replaceChildren(
      ...top().filter((x) => x !== false),
      known,
      comparison,
      h("p", { className: "note league" }, leagueText(settings)),
      currency ? "" : filters(search, item, data, settings),
      h("div", { className: "actions" }, button, site),
      results,
    );
  };
  draw();
  return { draw, run, focus: () => button.focus() };
}

/** Site aramayı ağır bulursa hafifletip aynı aramayı bir kez daha yapar. */
async function lightSearch(search: Search, settings: Settings) {
  const ask = async (most?: number) => {
    const { search: light, dropped } = fitSearch(search, most);
    return { found: await api.search(settings.league, lightQuery(light, settings.listing_status, most)), dropped };
  };
  try {
    return await ask();
  } catch (error) {
    if (!isTooComplex(error)) throw error;
    return ask(75);
  }
}

const isTooComplex = (error: unknown) => /too complex/i.test((error as { message?: string })?.message ?? "");

/** Sonuç yoksa sebebi çoğunlukla bütün işaretlilerin birden aranmasıdır; tek tıkla gevşetilir. */
function nothing(search: Search, again: () => void) {
  const on = search.filters.filter((f) => f.on), stats = on.filter((f) => f.kind === "stat"), added = on.filter((f) => f.added);
  const action = (label: string, change: () => void) => h("button", { type: "button", onclick: () => { change(); again(); } }, label);
  const required = Math.min(search.atLeast ?? Infinity, stats.length);
  return [
    message(on.length > 1 ? t("noResultsAll", { n: on.length }) : t("noResults")),
    h("p", { className: "actions-inline" },
      added.length > 0 && added.length < on.length && action(t("onlyAdded"), () => search.filters.forEach((f) => (f.on = !!f.added && f.on))),
      required > 1 && action(t("matchSome", { n: required - 1 }), () => (search.atLeast = required - 1))),
  ];
}

const leagueText = (settings: Settings) => `${t("league")}: ${settings.league}`;

/** Lig ekrandan okununca açık penceredeki yazıyı yeniler. */
export function updateLeague(settings: Settings) {
  for (const node of document.querySelectorAll(".league")) node.textContent = leagueText(settings);
}

const message = (text: string) => h("p", { className: "message" }, text);

function header(item: Item) {
  return h("header", { className: `item ${item.rarity.toLowerCase()}` },
    h("h1", {}, item.name),
    item.name !== item.base && h("p", {}, item.base));
}

function filters(search: Search, item: Item, data: GameData, settings: Settings) {
  const root = h("form", { className: "search", onsubmit: (e: Event) => e.preventDefault() });
  /** Satırlardaki min/max kutularını yeniler */
  let sync: Array<() => void> = [];
  const draw = () => root.replaceChildren(...content());
  const content = () => {
  sync = [];
  const prop = search.filters.filter((f) => f.kind === "prop" || f.tag === "pseudo");
  const stat = search.filters.filter((f) => f.kind === "stat" && f.tag !== "pseudo");
  const list = (items: Filter[], fixed: Mod[] = []) => !items.length && !fixed.length ? "" : h("ul", { className: "filters" }, ...items.map((f) => row(f, () => {
    search.filters = search.filters.filter((x) => x !== f);
    draw();
  }, drawMatch, sync)),
    // Sitede araması olmayan özellik kutusuz, düz satır olarak durur.
    ...fixed.map((m) => h("li", { className: "fixed", title: t("notSearchable") }, h("span", { className: "text" }, ...inLanguage(toTurkish(m.text), m.text)))));
  const match = h("span", {});
  // "En az N" seçeneği işaretli özellik sayısına bağlıdır.
  const drawMatch = () => {
    const count = search.filters.filter((f) => f.on && f.kind === "stat").length;
    if (search.atLeast && search.atLeast >= count) search.atLeast = undefined;
    match.replaceChildren(count > 1 ? matchSelect(search, count) : "");
  };
  drawMatch();

  return [
    h("div", { className: "options" },
      search.category && search.type && item.rarity !== "Unique" && check(t("exactBase", { b: search.type }), search.exactBase, (on) => (search.exactBase = on)),
      triple(t("corrupted"), search.corrupted, (v) => (search.corrupted = v), t("corruptedHint")), match,
      search.filters.some((f) => f.loosen) && percentBox(settings, (percent) => {
        setPercent(search, percent);
        sync.forEach((update) => update());
      })),
    list(prop), list(stat, search.unmatched.filter((m) => !/^Desecrated (Prefix|Suffix)$/.test(m.text))),
    picker(data, item.category, (choice) => {
      const filter = toFilter(choice, data, { category: item.category, rarity: item.rarity, name: item.name });
      const same = search.filters.find((f) => f.key === filter.key);
      if (same) same.on = true;
      else search.filters.push(filter);
      draw();
      root.querySelector<HTMLInputElement>(".picker input")?.focus();
    }),
  ];
  };
  draw();
  return root;
}

/** Min değerlerin item'dakinden yüzde kaç düşük olacağı. Hemen uygulanır ve sonraki aramalar için saklanır. */
function percentBox(settings: Settings, change: (percent: number) => void) {
  const input = h("input", {
    type: "number", min: "0", max: "90", step: "5", className: "percent", value: String(settings.range_percent),
    oninput: () => {
      const percent = Math.round(Number(input.value));
      if (input.value === "" || !(percent >= 0 && percent <= 90)) return;
      settings.range_percent = percent;
      change(percent);
    },
    onchange: () => {
      input.value = String(settings.range_percent);
      void api.save({ ...settings }).catch(() => {});
    },
  });
  return h("label", { title: t("loosenHint") }, t("loosen"), " ", input, " %");
}

function matchSelect(search: Search, count: number) {
  const select = h("select", { onchange: () => (search.atLeast = Number(select.value) || undefined) },
    h("option", { value: "" }, t("matchAll")),
    ...Array.from({ length: count - 1 }, (_, i) => h("option", { value: String(count - 1 - i) }, t("matchSome", { n: count - 1 - i }))));
  select.value = String(search.atLeast ?? "");
  return h("label", { title: t("matchHint") }, t("match"), " ", select);
}

/** Trade sitesindeki gibi: yazdıkça bütün özelliklerde Türkçe ve İngilizce arar, seçileni aramaya ekler. */
function picker(data: GameData, category: string | undefined, add: (choice: Choice) => void) {
  const list = h("ul", { className: "choices", hidden: true });
  let found: Choice[] = [];
  let active = 0;
  const mark = () => [...list.children].forEach((li, i) => {
    li.classList.toggle("active", i === active);
    if (i === active) li.scrollIntoView({ block: "nearest" });
  });
  const input = h("input", {
    type: "text", placeholder: t("addStat"), ariaLabel: t("addStat"), autocomplete: "off", spellcheck: false,
    oninput: () => {
      found = findStats(statChoices(data), input.value, category);
      active = 0;
      list.replaceChildren(...found.map((c) => h("li", { onclick: () => add(c) },
        h("span", { className: "text" }, ...inLanguage(c.turkish, c.english)),
        h("span", { className: `tag ${c.tag ?? ""}` }, t(c.tag ? (`tag_${c.tag}` as Key) : "tag_prop")))));
      if (!found.length) list.replaceChildren(h("li", { className: "none" }, t("noStat")));
      list.hidden = !input.value.trim();
      mark();
    },
    onkeydown: (e: KeyboardEvent) => {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        active = Math.max(0, Math.min(found.length - 1, active + (e.key === "ArrowDown" ? 1 : -1)));
        mark();
      } else if (e.key === "Enter") {
        e.preventDefault();
        if (found[active]) add(found[active]);
      } else if (e.key === "Escape" && input.value) {
        // Dolu kutuda Esc pencereyi kapatmaz, yazılanı siler.
        e.stopPropagation();
        input.value = "";
        list.hidden = true;
      }
    },
  });
  return h("div", { className: "picker" }, input, list);
}

function check(label: string, on: boolean, change: (on: boolean) => void) {
  return h("label", { className: "check" },
    h("input", { type: "checkbox", checked: on, onchange: (e: Event) => change((e.target as HTMLInputElement).checked) }), label);
}

function triple(label: string, value: boolean | undefined, change: (value: boolean | undefined) => void, hint: string) {
  const options: Array<[string, string]> = [["", t("any")], ["true", t("yes")], ["false", t("no")]];
  const select = h("select", {
    onchange: () => change(select.value === "" ? undefined : select.value === "true"),
  }, ...options.map(([v, text]) => h("option", { value: v }, text)));
  select.value = String(value ?? "");
  return h("label", { title: hint }, label, " ", select);
}

function filterName(filter: Filter): string {
  const isName = filter.kind === "prop" || (filter.tag === "pseudo" && !filter.added);
  const [turkish, english] = isName ? both(filter.label as Key) : [filter.turkish ?? toTurkish(filter.label), filter.label];
  return (language === "en" ? english : turkish || english).replace(/\n/g, " / ");
}

function row(filter: Filter, remove: () => void, changed: () => void, sync: Array<() => void>) {
  const isName = filter.kind === "prop" || (filter.tag === "pseudo" && !filter.added);
  const [turkish, english] = isName ? both(filter.label as Key) : [filter.turkish ?? toTurkish(filter.label), filter.label];
  const text = language === "en" ? english : turkish;

  const box = h("input", { type: "checkbox", checked: filter.on, onchange: () => setOn(box.checked) });
  const node = h("li", { className: filter.on ? "on" : "" });
  const setOn = (on: boolean) => {
    filter.on = box.checked = on;
    node.className = on ? "on" : "";
    changed();
  };
  const input = (side: "min" | "max") => {
    const field = h("input", {
    type: "number", step: "any", placeholder: t(side), ariaLabel: `${text} ${t(side)}`, value: filter[side] ?? "",
    oninput: (e: Event) => {
      const raw = (e.target as HTMLInputElement).value;
      filter[side] = raw === "" ? undefined : Number(raw);
      filter.typed = true;
      setOn(true);
    },
    });
    sync.push(() => (field.value = String(filter[side] ?? "")));
    return field;
  };

  node.append(
    h("label", {}, box, badge(filter.tier),
      h("span", { className: "text" }, ...inLanguage(turkish, english), filter.hint && h("small", {}, t(filter.hint))),
      filter.tag && filter.tag !== "explicit" && h("span", { className: `tag ${filter.tag}` }, t(`tag_${filter.tag}` as Key))),
    filter.value !== undefined || (filter.added && filter.option === undefined && (isName || filter.label.includes("#")))
      ? h("span", { className: "range" }, input("min"), input("max")) : "",
    h("button", { type: "button", className: "remove", title: t("removeStat"), ariaLabel: `${t("removeStat")}: ${text}`, onclick: remove }, "×"));
  return node;
}

type Visit = (seller: string) => void;
const sellerCell = (name: string, visit: Visit) => h("td", { className: "seller" },
  h("button", { type: "button", className: "link", title: t("sellerSite", { s: name }), onclick: (e: Event) => { e.stopPropagation(); visit(name); } }, `${name} ↗`));

async function showListings(root: HTMLElement, query: string, total: number, ids: string[], visit: Visit, details: boolean) {
  const body = h("tbody");
  const more = h("button", { onclick: () => load() }, t("more"));
  let shown = 0;

  const load = async () => {
    more.disabled = true;
    let wait = 0;
    try {
      const page = ids.slice(shown, shown + PAGE);
      const { result } = await api.fetch(page, query);
      shown += page.length;
      body.append(...result.filter((l): l is Listing => !!l).flatMap((l) => listingRow(l, visit, details)));
    } catch (error) {
      wait = waitSeconds(error);
      if (!shown) throw error;
      body.append(h("tr", {}, h("td", { colSpan: 3 }, errorText(error))));
    }
    more.hidden = shown >= ids.length;
    countdown(more, wait, t("more"));
  };
  await load();
  root.replaceChildren(
    h("p", { className: "count" }, t(total >= 10000 ? "manyResults" : "results", { n: total })),
    table([t("price"), t("listed"), t("seller")], body), more);
}

/** İlandaki item'ın değerleri ve özellikleri. Site, oyun terimlerini [Anahtar|Görünen] diye yazar. */
export function listingLines(item: Listing["item"]): string[] {
  const plain = (text: string) => text.replace(/\[(?:[^\]|]*\|)?([^\]]*)\]/g, "$1");
  const mods = [...(item.implicitMods ?? []), ...(item.explicitMods ?? [])].map((m) => plain(typeof m === "string" ? m : m.description));
  const props = (item.properties ?? []).filter((p) => p.values.length).map((p) => `${plain(p.name)}: ${p.values.map((v) => v[0]).join(", ")}`);
  return [...props, ...mods];
}

function listingRow({ listing, item }: Listing, visit: Visit, details: boolean) {
  const price = listing.price;
  const go = details ? { className: "listing", onclick: () => visit(listing.account.name) } : {};
  const row = h("tr", { ...go, title: details ? t("sellerSite", { s: listing.account.name }) : [item.name, item.typeLine].filter(Boolean).join(" ") },
    h("td", { className: "price" }, price ? `${price.amount} ${price.currency}` : t("noPrice")),
    h("td", {}, age(listing.indexed)),
    sellerCell(listing.account.name, visit));
  if (!details) return [row];
  const lines = listingLines(item).map((line) => h("div", {}, ...inLanguage(toTurkish(line), line)));
  return [row, h("tr", { ...go, className: "listing detail" }, h("td", { colSpan: 3 }, ...lines))];
}

function showExchange(root: HTMLElement, found: ExchangeResult, visit: Visit) {
  const offers = Object.values(found.result).flatMap(({ listing }) => listing.offers.map((o) => ({ ...o, listing })));
  if (!offers.length) return void root.replaceChildren(message(t("noResults")));
  const unit = (o: (typeof offers)[number]) => o.exchange.amount / o.item.amount;
  const tables = HAVE.flatMap((currency) => {
    const list = offers.filter((o) => o.exchange.currency === currency).sort((a, b) => unit(a) - unit(b)).slice(0, 8);
    if (!list.length) return [];
    return table([t("price"), t("stock"), t("seller")], h("tbody", {}, ...list.map((o) =>
      h("tr", {},
        h("td", { className: "price" }, `${round(unit(o))} ${currency}`, h("small", {}, `${o.exchange.amount} : ${o.item.amount}`)),
        h("td", {}, String(o.item.stock)),
        sellerCell(o.listing.account.name, visit)))));
  });
  root.replaceChildren(h("p", { className: "count" }, t("results", { n: found.total })), ...tables);
}

const round = (n: number) => Number(n.toPrecision(3));
const table = (heads: string[], body: HTMLElement) =>
  h("table", {}, h("thead", {}, h("tr", {}, ...heads.map((x) => h("th", {}, x)))), body);

function age(iso: string) {
  const minutes = Math.max(1, Math.round((Date.now() - Date.parse(iso)) / 60000));
  if (minutes < 60) return t("ago_m", { n: minutes });
  return minutes < 1440 ? t("ago_h", { n: Math.round(minutes / 60) }) : t("ago_d", { n: Math.round(minutes / 1440) });
}

/** 1 divine'dan ucuzsa exalted yazılır. */
export function knownText({ divine, exalted, thin, more }: KnownPrice): string {
  const [value, unit] = divine >= 1 ? [divine, "div"] : [exalted, "ex"];
  const digits = value < 0.1 ? 2 : value < 100 ? 1 : 0;
  return `${thin ? "~" : ""}${value.toLocaleString(language === "en" ? "en" : "tr", { maximumFractionDigits: digits })} ${unit}${more ? "+" : ""}`;
}

const waitSeconds = (error: unknown) => {
  const e = error as Partial<TradeError> & { seconds?: number };
  return e?.kind === "rate_limit" ? e.seconds ?? 0 : 0;
};

export function errorText(error: unknown): string {
  const e = error as TradeError;
  if (e?.kind === "rate_limit") return t("rateLimit", { n: duration(e.seconds) });
  if (e?.kind === "network") return t("network");
  if (/unauthorized/i.test(e?.message ?? "")) return t("needsLogin");
  if (isTooComplex(error)) return t("tooComplexAlways");
  if (/^HTTP 5/.test(e?.message ?? "")) return t("siteDown");
  return t("site", { m: e?.message ?? String(error) });
}

export function duration(seconds: number): string {
  const minutes = Math.floor(seconds / 60), rest = seconds % 60;
  return [minutes && t("minutes", { n: minutes }), (rest || !minutes) && t("seconds", { n: rest })].filter(Boolean).join(" ");
}

function countdown(button: HTMLButtonElement, seconds: number, label: string, done?: () => void) {
  button.disabled = seconds > 0;
  button.textContent = seconds > 0 ? t("wait", { n: duration(seconds) }) : label;
  if (seconds > 0) setTimeout(() => {
    countdown(button, seconds - 1, label, done);
    if (seconds <= 1) done?.();
  }, 1000);
}
