import { type Key, both } from "../i18n";
import { type GameData, type MatchContext, type Stat, isArmour, isWeapon, tradeIds } from "./data";
import type { Filter } from "./query";
import { translateStat } from "./turkish";

/** Aramaya eklenebilecek bir özellik */
export interface Choice {
  english: string;
  turkish: string;
  tag?: string;
  filter: Filter;
  words: string;
}

const PROPS: Array<[Key, path: string]> = [
  ["dps", "equipment_filters.dps"], ["pdps", "equipment_filters.pdps"], ["edps", "equipment_filters.edps"], ["aps", "equipment_filters.aps"], ["crit", "equipment_filters.crit"],
  ["armour", "equipment_filters.ar"], ["evasion", "equipment_filters.ev"], ["energyShield", "equipment_filters.es"], ["ward", "equipment_filters.ward"], ["block", "equipment_filters.block"],
  ["spirit", "equipment_filters.spirit"], ["sockets", "equipment_filters.rune_sockets"], ["quality", "type_filters.quality"], ["itemLevel", "type_filters.ilvl"], ["requiredLevel", "req_filters.lvl"],
  ["mapTier", "map_filters.map_tier"], ["mapEffectiveness", "map_filters.map_magic_monsters"], ["mapMonsterRarity", "map_filters.map_rare_monsters"], ["mapItemRarity", "map_filters.map_iir"],
  ["mapPackSize", "map_filters.map_packsize"], ["mapRevives", "map_filters.map_revives"], ["mapDrop", "map_filters.map_bonus"],
];
/** Aynı özellik önce toplam, sonra item'ın kendi özelliği olarak listelenir. */
const TYPES = ["pseudo", "explicit", "implicit", "rune", "enchant", "skill", "crafted", "desecrated", "fractured", "sanctum"];

/** Türkçe harfsiz yazılsa da bulunsun: "saldiri hizi" → Saldırı Hızı */
const fold = (text: string) => text.toLocaleLowerCase("tr").replace(/ı/g, "i").normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9%+#]+/g, " ").trim();

/** Kalıptaki # işaretleri, çeviri kuralları sayı beklediği için geçici sayılarla değiştirilir. */
function translateTemplate(english: string): string {
  const level = /^# to Level of all (.+) Skills$/.exec(english);
  if (/^[+]?#%? total /.test(english)) {
    const rest = translateTemplate(english.replace("total ", "").replace(/^\+?(#%?) (?!to |increased )/, "$1 to "));
    return /^#|^\+/.test(rest) ? english : `Toplam ${rest}`;
  }
  let n = 0;
  const filled = english.replace(/#/g, () => String(9001 + n++));
  const turkish = translateStat(filled);
  return turkish?.replace(/900\d/g, "#") ?? (level ? `Tüm ${level[1]} Yeteneklerinin Seviyesi +#` : english);
}

function choices(stat: Stat): Choice[] {
  const ids = stat.trade.ids ?? {};
  // Kırıklı, desecrated ve crafted özellikler "explicit" aramasında zaten bulunur.
  const types = TYPES.filter((type) => ids[type]?.length && !(ids.explicit && ["crafted", "desecrated", "fractured"].includes(type)));
  const matchers = stat.trade.option
    ? stat.matchers.filter((m) => m.value !== undefined)
    : [stat.matchers.find((m) => !m.negate && m.value === undefined) ?? stat.matchers[0]];
  return matchers.flatMap((matcher) => {
    const english = matcher.string.trim();
    const turkish = translateTemplate(english);
    return types.map((type) => {
      const list = tradeIds(stat, type);
      const option = stat.trade.option ? matcher.value : undefined;
      const filter: Filter = {
        key: `${list.join()}|${option ?? ""}`, label: english, turkish, kind: "stat", tag: type, on: true, added: true, ids: list, option, inverted: stat.trade.inverted,
      };
      return { english, turkish, tag: type, filter, words: fold(`${turkish} ${english}`) };
    });
  });
}

let index: Choice[] | undefined;
export function statChoices(data: GameData): Choice[] {
  const seen = new Set<string>();
  return (index ??= [
    ...PROPS.map(([key, path]): Choice => {
      const [turkish, english] = both(key);
      return { turkish, english, filter: { key: path, label: key, kind: "prop", path, on: true, added: true }, words: fold(`${turkish} ${english}`) };
    }),
    // Silahtaki ve diğer item'lardaki "Attack Speed" ayrı aramalardır; listede bir kez görünür, doğrusu seçilince bulunur.
    ...data.stats.flatMap(choices).filter((c) => {
      const key = `${c.tag}|${c.english}|${c.filter.option ?? ""}`;
      return !seen.has(key) && !!seen.add(key);
    }),
  ]);
}

/** Seçilen özelliğin bu item türündeki aramasını verir. */
export function toFilter(choice: Choice, data: GameData, item: Omit<MatchContext, "type">): Filter {
  const { filter } = choice;
  if (filter.kind === "prop" || filter.option !== undefined) return { ...filter };
  const stat = data.findStat(filter.label, { ...item, type: filter.tag! })?.stat;
  const ids = stat ? tradeIds(stat, filter.tag!) : [];
  return stat && ids.length ? { ...filter, ids, key: `${ids.join()}|`, inverted: stat.trade.inverted } : { ...filter };
}

/** Item'ın kendi değerleri yalnızca o değeri olabilen türlerde aranır: kolyede "Spirit" değeri yoktur, "+# to Spirit" özelliği vardır. */
function fits(choice: Choice, category = ""): boolean {
  const path = choice.filter.path?.split(".")[1];
  // Relic'te yalnızca relic özellikleri olur, başka item'da hiç olmaz.
  if (!path) return (choice.tag === "sanctum") === (category === "Relic");
  if (path === "quality" || path === "ilvl" || path === "lvl") return true;
  if (path.startsWith("map_")) return category === "Map";
  if (path === "spirit") return category === "Sceptre";
  if (path === "rune_sockets") return isWeapon(category) || isArmour(category);
  return ["dps", "pdps", "edps", "aps", "crit"].includes(path) ? isWeapon(category) : isArmour(category);
}

/** Yazılan her kelime özelliğin Türkçesinde veya İngilizcesinde geçmelidir. Kısa ve başı uyan sonuçlar önce gelir. */
export function findStats(all: Choice[], query: string, category?: string, limit = 30): Choice[] {
  const words = fold(query).split(" ").filter(Boolean);
  if (!words.length) return [];
  const score = (c: Choice) => {
    let total = 0;
    for (const word of words) {
      const text = ` ${c.words} `;
      if (!text.includes(word)) return Infinity;
      total += text.includes(` ${word} `) ? 0 : text.includes(` ${word}`) ? 15 : 40;
    }
    return total + Math.min(c.english.length, c.turkish.length) + (!c.tag ? -30 : c.tag === "pseudo" ? -10 : c.tag === "explicit" ? 0 : 25);
  };
  return all.filter((c) => fits(c, category)).map((c) => [score(c), c] as const).filter(([s]) => s < Infinity).sort((a, b) => a[0] - b[0]).slice(0, limit).map(([, c]) => c);
}
