import type { Key } from "../i18n";
import type { GameData } from "./data";
import { type Item, parseItem } from "./parser";
import type { Filter, Search } from "./query";
import { statChoices, toFilter } from "./stat-search";

export type GuideKind = "waystone" | "tablet";

/** Önerilen bir özellik ve neden arandığı */
interface Want { find: string; why: Key; min?: number; max?: number }

const map = (field: string) => `map_filters.${field}`;
const explicit = (id: number) => `explicit.stat_${id}`;

/**
 * Önem sırasıyla. Kaynaklar (27 Aralık 2026'da karşılaştırıldı): 0.5.5, 1.0 ve 1.0.1 yama notları, Maxroll'un 1.0 Expedition ve tablet rehberleri,
 * AOEAH ile MMOSO'nun 0.5.5 Expedition rehberleri ve trade sitesindeki ilanlar.
 */
const WANTS: Record<GuideKind, Want[]> = {
  waystone: [
    { find: map("map_tier"), why: "whyTier", min: 15, max: 15 },
    { find: map("map_magic_monsters"), why: "whyEffectiveness" },
    { find: map("map_rare_monsters"), why: "whyMonsterRarity" },
    { find: map("map_iir"), why: "whyItemRarity" },
    { find: map("map_revives"), why: "whyRevives", min: 1 },
    { find: map("map_packsize"), why: "whyPackSize" },
    { find: map("map_bonus"), why: "whyDrop" },
  ],
  tablet: [
    { find: "implicit.stat_1714888636", why: "whyUses", min: 10 },
    { find: explicit(3653794255), why: "whyRemnant" },
    { find: explicit(3871299443), why: "whyRune" },
    { find: explicit(1083387327), why: "whyLogbook" },
    { find: explicit(1640965354), why: "whyMarkers" },
    { find: explicit(2065500219), why: "whyEffectiveness" },
    { find: explicit(2306002879), why: "whyItemRarity" },
    { find: explicit(4142653832), why: "whyMonsterRarity" },
    { find: explicit(3793155082), why: "whyRares" },
    { find: explicit(588512487), why: "whyMapMods" },
    { find: explicit(1183698646), why: "whyBoss" },
    { find: explicit(3371085671), why: "whyBossMods" },
    { find: explicit(3039133122), why: "whyBlast" },
  ],
};

/** Hazır seçimler: işaretlenecek özellikler ve en az değerleri. İlki önerilendir. */
export const GOALS: Record<GuideKind, Array<{ name: Key; on: Record<string, number | undefined> }>> = {
  waystone: [
    { name: "goalBudget", on: { [map("map_tier")]: 15, [map("map_magic_monsters")]: 30, [map("map_rare_monsters")]: 30, [map("map_iir")]: 20 } },
    { name: "goalStrong", on: { [map("map_tier")]: 15, [map("map_magic_monsters")]: 40, [map("map_rare_monsters")]: 40, [map("map_iir")]: 30 } },
  ],
  tablet: [
    { name: "goalRemnant", on: { "implicit.stat_1714888636": 10, [explicit(3653794255)]: undefined } },
    { name: "goalJackpot", on: { "implicit.stat_1714888636": 10, [explicit(3653794255)]: undefined, [explicit(3871299443)]: undefined } },
    { name: "goalLogbook", on: { "implicit.stat_1714888636": 10, [explicit(1083387327)]: undefined, [explicit(1640965354)]: undefined } },
  ],
};

const TEXT: Record<GuideKind, string> = {
  waystone: "Item Class: Waystones\nRarity: Rare\nWaystone\nWaystone (Tier 15)",
  tablet: "Item Class: Tablet\nRarity: Rare\nTablet\nExpedition Tablet",
};

/** Expedition için önerilen waystone ya da tabletin araması. Önerilmeyen özellikler de listede işaretsiz durur. */
export function guideSearch(kind: GuideKind, goal: number, data: GameData): { item: Item; search: Search } {
  const item = parseItem(TEXT[kind], data)!;
  const { on } = GOALS[kind][goal];
  const filters = WANTS[kind].flatMap(({ find, why, min, max }): Filter[] => {
    const choice = statChoices(data).find((c) => c.filter.path === find || !!c.filter.ids?.includes(find) && c.tag === find.split(".")[0]);
    if (!choice) return [];
    return [{ ...toFilter(choice, data, item), hint: why, on: find in on, min: on[find] ?? min, max }];
  });
  return {
    item,
    search: {
      // Kademe, listede değiştirilebilsin diye temel item adıyla değil özellik olarak aranır.
      type: kind === "tablet" ? item.base : undefined,
      category: `map.${kind}`,
      rarity: "nonunique",
      exactBase: kind === "tablet",
      filters,
      unmatched: [],
    },
  };
}
