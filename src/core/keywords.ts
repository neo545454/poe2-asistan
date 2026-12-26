import type { Card, Row } from "./card";
import { type Read, inOrder, reads, within } from "./passive";
import type { ScreenLine } from "./screen";
import { distance, shape, translateLine } from "./turkish";

/** Oyunun Alt tuşuyla açtığı terim kutusu: adı ve paragrafları */
export type Term = [name: string, texts: string[]];

type Found = { name: string; rows: Row[]; score: number; own: Read[] };

const known = new WeakMap<Term[], Array<{ name: string; title: string; texts: Array<[source: string, key: string]> }>>();
const prepare = (terms: Term[]) => {
  let all = known.get(terms);
  if (!all) known.set(terms, (all = terms.map(([name, texts]) => ({ name, title: shape(name), texts: texts.map((t): [string, string] => [t, shape(t)]) }))));
  return all;
};

/**
 * Ekrandaki terim kutularını bulur; bir kartın altında birkaç tane olabilir. Kutu, adı ve altındaki açıklaması
 * birlikte tutarsa tanınır: terim adları başka yerlerde de geçer.
 */
export function termsFromScreen(lines: ScreenLine[], terms: Term[]): Found[] {
  const sorted = reads(lines);
  const found: Found[] = [];
  for (const { name, title, texts } of prepare(terms)) {
    const length = texts.reduce((sum, [, key]) => sum + key.length, 0);
    // Kısa açıklama başka bir kartın satırı olabilir.
    if (length < 15) continue;
    const limit = title.length * 0.15;
    for (const head of sorted.filter((l) => Math.abs(l.shape.length - title.length) <= limit && distance(title, l.shape, limit) <= limit)) {
      // Kutular yan yana olabilir: önce yalnızca başlığın altındaki sütuna, sonra daha genişine bakılır.
      for (const margin of [0.01, 0.12]) {
        const body = sorted.filter((l) => l.y > head.y + head.height * 0.5 && l.y - head.y < head.height * 40 && l.right > head.left - margin && l.left < head.right + margin);
        const text = body.map((l) => l.shape).join("");
        const seen = texts.filter(([, key]) => within(key, text) <= key.length * 0.2);
        const read = seen.reduce((sum, [, key]) => sum + key.length, 0);
        // Kutunun sonu ekranın dışında kalmış olabilir.
        if (read < length * 0.6) continue;
        const all = texts.map(([, key]) => key).join("");
        const own = [head, ...body.filter((l) => l.shape.length > 3 && within(l.shape, all) <= l.shape.length * 0.25)];
        found.push({ name, score: read, own, rows: texts.map(([source]) => ({ ...translateLine(source), kind: "text" })) });
        break;
      }
    }
  }
  // Aynı adlı terimlerden ekrandakine en çok uyanı kalır.
  found.sort((a, b) => b.score - a.score);
  const kept = found.filter((f, i) => !found.slice(0, i).some((o) => o.name === f.name || o.own[0] === f.own[0]));
  const order = inOrder(kept.map((f) => f.own[0]));
  return kept.sort((a, b) => order.indexOf(a.own[0]) - order.indexOf(b.own[0]));
}

export const areaOf = (lines: Read[]): NonNullable<Card["area"]> =>
  [Math.min(...lines.map((l) => l.left)), Math.min(...lines.map((l) => l.y)), Math.max(...lines.map((l) => l.right)), Math.max(...lines.map((l) => l.y))];

/** Terim kutularının yazılarını çıkarır; asıl kart onlarla karışmaz. */
export function withoutTerms(lines: ScreenLine[], terms: Found[]): ScreenLine[] {
  const own = new Set(terms.flatMap((t) => t.own.map((l) => l.line)));
  return lines.filter((l) => !own.has(l));
}

/** Terimleri kartın altına ekler; kart yoksa yalnızca terimlerden bir kart yapar. */
export function withTerms(card: Card | undefined, terms: Found[]): Card | undefined {
  const added = terms.filter((t) => t.name !== card?.name);
  if (!added.length) return card;
  const area = areaOf(added.flatMap((t) => t.own));
  const heading = (name: string): Row => ({ source: name, text: name, translated: true, kind: "name" });
  if (!card) {
    const [first, ...rest] = added;
    return { name: first.name, rarity: "passive", chips: [{ source: "Keyword", text: "Terim" }], area, sections: [first.rows, ...rest.map((t) => [heading(t.name), ...t.rows])] };
  }
  return {
    ...card,
    area: card.area && [Math.min(card.area[0], area[0]), Math.min(card.area[1], area[1]), Math.max(card.area[2], area[2]), Math.max(card.area[3], area[3])],
    sections: [...card.sections, ...added.map((t) => [heading(t.name), ...t.rows])],
  };
}
