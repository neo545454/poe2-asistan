import type { Goal, Summary } from "../api";
import { type Search, fitSearch } from "./query";
import { dps, skillPairs } from "./stats";
import type { WantedSearch } from "./wanted";

/** Bir item'da en çok 3 prefix ve 3 suffix olur. */
const MAX_AFFIXES = 6;
/** Bu kadar ilan yoksa fiyat rastlantı olabilir; daha gevşek arama denenir. */
const ENOUGH = 3;
const OWN = ["explicit", "fractured", "desecrated", "crafted"];
const CASTER = ["Wand", "Staff", "Sceptre"];

/**
 * Yeni özelliği taşıyan en ucuz item çoğu zaman çöptür. Fiyat, takılı item'ın özelliklerini de koruyan ilanlardan alınır:
 * istenenler şarttır, kendi özelliklerinden en az `search.keep` tanesi bulunur.
 */
export function keepingSearch({ item, search }: WantedSearch, affixes: number): { search: Search; own: number; max: number } {
  const weapon = search.category?.startsWith("weapon") && !CASTER.includes(item.category ?? "");
  let own = 0;
  const filters = search.filters.map((f) => {
    if (f.added) return f;
    const mine = f.kind === "stat" && OWN.includes(f.tag ?? "");
    if (mine) own++;
    // Silahın asıl değeri DPS'idir; o olmadan benzer silah sayılmaz.
    const damage = weapon && f.path === "equipment_filters.dps";
    return { ...f, on: mine || !!damage };
  });
  const max = Math.min(own, Math.max(0, MAX_AFFIXES - affixes));
  // Site ağır aramayı geri çevirir; sığmayan özellikler sayılmadan aranır.
  const fitted = fitSearch({ ...search, filters, keep: max || undefined });
  const counted = fitted.search.filters.filter((f) => f.on && !f.added && f.kind === "stat").length;
  return { search: fitted.search, own, max: Math.min(max, counted) };
}

/** Yeterli ilan çıkan en yüksek "korunan özellik" sayısını ikiye bölerek arar; hiçbirinde yeterli ilan yoksa en çok ilanlısını verir. */
export async function mostKept<T extends { total: number }>(max: number, search: (keep: number) => Promise<T>): Promise<{ keep: number; found: T } | undefined> {
  let best: { keep: number; found: T } | undefined;
  let few: typeof best;
  for (let low = 0, high = max; low <= high; ) {
    const keep = Math.ceil((low + high) / 2);
    const found = await search(keep);
    if (found.total >= ENOUGH) {
      best = { keep, found };
      low = keep + 1;
    } else {
      if (found.total > (few?.found.total ?? 0)) few = { keep, found };
      high = keep - 1;
    }
  }
  return best ?? few;
}

/** Çift sayıda ilanda ortadakilerin ucuzu. Kuru bilinmeyen para birimleri sayılmaz. */
export function medianPrice(prices: Array<{ amount: number; currency: string }>, rates: Record<string, number>): number | undefined {
  const values = prices.filter((p) => rates[p.currency] > 0).map((p) => p.amount * rates[p.currency]).sort((a, b) => a - b);
  return values[Math.floor((values.length - 1) / 2)];
}

/** Motordaki sıralamayla aynı ölçü */
export function gain(goal: Goal, before: Summary, after: Summary): number {
  const [damage, life] = { balanced: [1, 1], dps: [1, 0.25], ehp: [0.25, 1] }[goal];
  const ratio = (old?: number | null, now?: number | null) => (old && now && old > 0 && now > 0 ? Math.log(now / old) : 0);
  const total = ratio(...dps(before, after));
  const each = skillPairs(before, after).map(([, old, now]) => ratio(old, now));
  const hits = each.length ? (total + each.reduce((a, b) => a + b, 0) / each.length) / 2 : total;
  return damage * hits + life * ratio(before.TotalEHP, after.TotalEHP);
}

/** Bütçeye sığmak için en az kayıpla bırakılacaklar. */
export function cheapestCut(items: Array<{ cost: number; loss: number }>, budget: number): number[] {
  let best: number[] = items.map((_, i) => i);
  let least = Infinity;
  for (let mask = 0; mask < 1 << items.length; mask++) {
    let cost = 0, loss = 0;
    items.forEach((item, i) => (mask & (1 << i) ? (loss += item.loss) : (cost += item.cost)));
    if (cost <= budget + 1e-9 && loss < least) {
      least = loss;
      best = items.flatMap((_, i) => (mask & (1 << i) ? [i] : []));
    }
  }
  return best;
}
