import type { Card } from "./card";
import type { ScreenLine } from "./screen";
import { distance, shape, translateLine } from "./turkish";

type Read = ScreenLine & { shape: string; right: number };

/** Pasif ağacındaki düğüm. Tür: "k" keystone, "n" notable, yoksa küçük pasif. */
export type Passive = [name: string, stats: string[], kind?: "k" | "n"];

/** `key`in `text` içindeki en yakın parçasına uzaklığı (harf hatası sayısı) */
function within(key: string, text: string): number {
  const row = new Uint16Array(text.length + 1);
  for (let i = 0; i < key.length; i++) {
    let diagonal = row[0];
    row[0] = i + 1;
    for (let j = 0; j < text.length; j++) {
      const cost = Math.min(diagonal + (key[i] === text[j] ? 0 : 1), row[j] + 1, row[j + 1] + 1);
      diagonal = row[j + 1];
      row[j + 1] = cost;
    }
  }
  return Math.min(...row);
}

const numbers = (text: string): string[] => text.match(/\d+(?:\.\d+)?/g) ?? [];

/**
 * Pasif ağacında üstüne gelinen düğümü ekrandan okunan satırlarda bulur; oyun bu ekranda metin kopyalatmaz.
 * Düğüm, adı ve altındaki özellikleri birlikte tutarsa tanınır. Aynı adlı düğümler özelliklerinden ve sayılarından ayrılır.
 */
export function passiveFromScreen(lines: ScreenLine[], passives: Passive[]): Card | undefined {
  const sorted: Read[] = lines.map((l) => ({ ...l, shape: shape(l.text), right: 2 * l.x - l.left })).filter((l) => l.shape).sort((a, b) => a.y - b.y || a.left - b.left);
  const titles = new Map<string, Read[]>();
  let best: { score: number; passive: Passive; title: Read; body: Read[]; stats: string } | undefined;

  for (const passive of passives) {
    const [name, stats] = passive;
    const key = shape(name);
    if (!titles.has(key)) {
      const limit = key.length * 0.15;
      titles.set(key, sorted.filter((l) => Math.abs(l.shape.length - key.length) <= limit && distance(key, l.shape, limit) <= limit));
    }
    for (const title of titles.get(key)!) {
      const body = sorted.filter((l) => l.y > title.y + title.height * 0.5 && l.y - title.y < title.height * 40 && l.right > title.left - 0.15 && l.left < title.right + 0.15);
      const text = body.map((l) => l.shape).join("");
      const keys = stats.map(shape);
      const length = keys.reduce((sum, k) => sum + k.length, 0);
      let errors = distance(key, title.shape, key.length);
      for (const k of keys) {
        const e = within(k, text);
        // Bir özelliği hiç bulunmayan düğüm bu düğüm değildir.
        errors += e > k.length * 0.25 ? Infinity : e;
      }
      if (errors === Infinity) continue;
      const seen = numbers(body.map((l) => l.text).join(" "));
      // İnce "1" okunmayabilir: ekrandaki "0", 5'ten çok 10'a uyar.
      const wrong = stats.flatMap(numbers).reduce((sum, n) => sum + (seen.includes(n) ? 0 : seen.some((s) => n.endsWith(s)) ? 0.5 : 1), 0);
      // Uzun eşleşme kazanır: "10% increased Damage" başka bir özelliğin parçası da olabilir.
      const score = length - errors * 3 - wrong * 4;
      if (!best || score > best.score) best = { score, passive, title, body, stats: keys.join("") };
    }
  }
  if (!best) return;

  const { passive: [name, stats, kind], title, body, stats: all } = best as NonNullable<typeof best>;
  const own = [title, ...body.filter((l) => l.shape.length > 3 && within(l.shape, all) <= l.shape.length * 0.25)];
  return {
    name, rarity: "passive", tier: undefined,
    chips: [kind === "k" ? { source: "Keystone Passive", text: "Keystone Pasif" }
      : kind === "n" ? { source: "Notable Passive", text: "Önemli Pasif" } : { source: "Passive", text: "Pasif" }],
    area: [Math.min(...own.map((l) => l.left)), Math.min(...own.map((l) => l.y)), Math.max(...own.map((l) => l.right)), Math.max(...own.map((l) => l.y))],
    sections: [stats.map(translateLine)],
  };
}
