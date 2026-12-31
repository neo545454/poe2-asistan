import { ClientTurkish } from "./client-tr";
import { GameText } from "./game-text";
import type { Term } from "./keywords";
import type { Passive } from "./passive";
import type { GemName, ScreenLine } from "./screen";
import { addPatchLines } from "./patch-tr";
import { addDescriptions, addGemLines, addTemplates, visible } from "./turkish";

export interface Matcher { string: string; advanced?: string; negate?: true; value?: number }
export interface Stat {
  ref: string;
  better: -1 | 0 | 1;
  dp?: true;
  matchers: Matcher[];
  trade: { ids: Record<string, string[]> | null; option?: true; inverted?: true };
}
interface StatGroup {
  resolve: { strat: string; test?: Array<string | Record<string, string> | null> };
  stats: Stat[];
}
export interface BaseItem {
  name: string;
  ns: "ITEM" | "GEM" | "UNIQUE";
  category?: string;
  tag?: string;
  disc?: string;
  base?: string;
}

const WEAPONS = new Set([
  "Bow", "Crossbow", "TrapTool", "One Hand Axe", "One Hand Mace", "One Hand Sword", "Claw", "Dagger", "Spear", "Flail",
  "Two Hand Axe", "Two Hand Mace", "Two Hand Sword", "Warstaff", "Talisman", "Staff", "Fishing Rod", "Sceptre", "Wand",
]);
const ARMOURS = new Set(["Body Armour", "Boots", "Gloves", "Helmet", "Focus", "Buckler", "Shield", "Targe", "CrestShield"]);

export const isWeapon = (category?: string) => WEAPONS.has(category ?? "");
export const isArmour = (category?: string) => ARMOURS.has(category ?? "");

export interface MatchContext { type: string; category?: string; rarity?: string; name?: string }

export class GameData {
  private readonly byText = new Map<string, Array<Stat | StatGroup>>();
  /** Aramaya elle eklenebilen bütün özellikler */
  readonly stats: Stat[];
  private readonly byName = new Map<string, BaseItem[]>();

  constructor(stats: Array<Stat | StatGroup>, items: BaseItem[]) {
    this.stats = stats.flatMap((entry) => ("stats" in entry ? entry.stats : [entry]));
    for (const entry of stats) {
      const texts = new Set(
        ("stats" in entry ? entry.stats : [entry]).flatMap((s) => s.matchers.flatMap((m) => [m.string, m.advanced ?? m.string])),
      );
      for (const text of texts) push(this.byText, text, entry);
    }
    for (const item of items) push(this.byName, item.name, item);
  }

  item(name: string, ns?: BaseItem["ns"]): BaseItem | undefined {
    return this.byName.get(name)?.find((i) => !ns || i.ns === ns);
  }

  /** Büyülü item adının içindeki en uzun temel adı bulur: "Crackling Temple Maul of the Brute" → Temple Maul */
  baseInside(name: string): BaseItem | undefined {
    const words = name.split(" ");
    for (let size = words.length; size > 0; size--) {
      for (let at = 0; at + size <= words.length; at++) {
        const found = this.item(words.slice(at, at + size).join(" "), "ITEM");
        if (found) return found;
      }
    }
  }

  findStat(text: string, ctx: MatchContext): { stat: Stat; matcher: Matcher } | undefined {
    const candidates = (this.byText.get(text) ?? []).flatMap((entry) => {
      const stat = "stats" in entry ? resolve(entry, text, ctx) : entry;
      const matcher = stat?.matchers.find((m) => m.string === text || m.advanced === text);
      return stat && matcher ? [{ stat, matcher }] : [];
    });
    return candidates.find((c) => tradeIds(c.stat, ctx.type).length) ?? candidates[0];
  }
}

/** Fractured, desecrated ve crafted özellikler sitede "explicit" aramasıyla da bulunur; daha çok ilan çıkar. */
export function tradeIds(stat: Stat, type: string): string[] {
  const ids = stat.trade.ids ?? {};
  if (["fractured", "desecrated", "crafted"].includes(type) && ids.explicit) return ids.explicit;
  return ids[type] ?? [];
}

function resolve(group: StatGroup, text: string, ctx: MatchContext): Stat | undefined {
  const { strat, test = [] } = group.resolve;
  const options = group.stats
    .map((stat, i) => ({ stat, test: test[i] ?? null }))
    .filter(({ stat }) => tradeIds(stat, ctx.type).length);
  if (options.length <= 1) return options[0]?.stat;

  const hasText = (s: Stat) => s.matchers.some((m) => m.string === text || m.advanced === text);
  const isCategory = (expected: unknown) =>
    expected === "WEAPON" ? isWeapon(ctx.category)
      : expected === "ARMOUR" ? isArmour(ctx.category)
        : expected != null && expected === ctx.category;
  const fallback = options.find((o) => o.test === null)?.stat;

  switch (strat) {
    case "select":
      return (options.find((o) => isCategory(o.test)) ?? options.find((o) => o.test && o.test === ctx.rarity))?.stat ?? fallback;
    case "filter": {
      const exact = options.filter((o) => isCategory(o.test));
      return (exact.length ? exact : options.filter((o) => o.test === null)).find((o) => hasText(o.stat))?.stat;
    }
    case "only-type":
      return options.find((o) => o.test && typeof o.test === "object" && isCategory(o.test[ctx.type]))?.stat ?? fallback;
    case "with-ref":
      return options.find((o) => o.test && o.test === ctx.name)?.stat ?? fallback;
    default: {
      // Aynı metni paylaşan özellikler: hepsinin kimliği birlikte aranır.
      const same = options.filter((o) => hasText(o.stat)).map((o) => o.stat);
      if (same.length < 2) return same[0];
      const ids = [...new Set(same.flatMap((s) => tradeIds(s, ctx.type)))];
      return { ...same[0], trade: { ...same[0].trade, ids: { [ctx.type]: ids } } };
    }
  }
}

function push<K, V>(map: Map<K, V[]>, key: K, value: V) {
  const list = map.get(key);
  if (list) list.push(value);
  else map.set(key, [value]);
}

export const isItemText = (text: string) => /^(Item Class|Rarity): /.test(text.trimStart());
/** Oyunun İngilizce dışındaki dilde kopyaladığı item: bölüm çizgileri var, başlığı tanınmıyor. */
export const isForeignItem = (text: string) => !isItemText(text) && /^-{8}\s*$/m.test(text);

const get = (name: string) => fetch(`/data/${name}.json`).then((r) => r.json());

export let gemNames: GemName[] = [];
export let passives: Passive[] = [];
/** Atlas haritalarındaki simgelerin adları ve açıklamaları */
export let mapContents: Array<[name: string, stats: string[]]> = [];
/** Alt tuşuyla açılan terim kutuları */
export let terms: Term[] = [];
export let gemTexts: Array<[english: string, turkish: string]> = [];

let describing: Promise<void> | undefined;
/** Gem metinlerinin, unique ve pasif özelliklerinin Türkçesi */
export function loadDescriptions(): Promise<void> {
  return (describing ??= Promise.all([get("gems-tr"), get("gem-lines-tr"), get("unique-lines-tr"), get("gem-names"), get("passives"), get("passive-lines-tr"), get("patch-tr"), get("map-tr"), get("atlas-tr"), get("terms-tr"), get("trials-tr")]).then(([texts, lines, uniques, names, nodes, passiveLines, patchLines, maps, atlas, keywords, trials]) => {
    addPatchLines(patchLines);
    addTemplates(maps.lines);
    addTemplates(atlas.lines);
    addTemplates(trials.lines);
    addDescriptions(keywords.lines);
    terms = keywords.terms;
    mapContents = maps.contents;
    passives = [...nodes, ...atlas.nodes, ...trials.nodes];
    addGemLines(passiveLines);
    gemNames = names;
    gemTexts = Object.entries(texts);
    addDescriptions(texts);
    addGemLines(uniques);
    addGemLines(lines);
  }));
}

/** Görev, diyalog, menü ve yer adları */
export let gameText: GameText | undefined;
let reading: Promise<void> | undefined;
export function loadGameText(): Promise<void> {
  return (reading ??= get("game-tr").then((texts) => { gameText = new GameText(texts); }));
}

let client: Promise<ClientTurkish> | undefined;
/** Türkçe oyundan kopyalanan item'ın İngilizcesi; başka metinler olduğu gibi döner. Sözlük yalnızca gerekince okunur. */
export async function englishItem(text: string): Promise<string> {
  text = visible(text);
  if (!isForeignItem(text)) return text;
  client ??= get("client-tr").then((texts) => new ClientTurkish(texts));
  return (await client).item(text) ?? text;
}

/** Türkçe oyunun ekranından okunan pasif adları ve özelliklerinin İngilizcesi; tanınmayan satırlar olduğu gibi kalır. */
export async function englishScreens(screens: ScreenLine[][]): Promise<ScreenLine[][]> {
  const turkish = /[ığşİĞŞ]/;
  // Birkaç Türkçe harf sohbetten de gelebilir.
  if (!screens.some((lines) => lines.filter((l) => turkish.test(l.text)).length >= 2)) return screens;
  client ??= get("client-tr").then((texts) => new ClientTurkish(texts));
  const texts = await client;
  return screens.map((lines) => texts.screen(lines));
}

let loading: Promise<GameData> | undefined;
export function loadData(): Promise<GameData> {
  return (loading ??= Promise.all([get("stats"), get("items")]).then(([stats, items]) => new GameData(stats, items)));
}
