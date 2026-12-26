import type { Card } from "./card";
import type { ScreenLine } from "./screen";
import { distance, shape, translateLine } from "./turkish";

export type Read = ScreenLine & { shape: string; right: number; line: ScreenLine };

/** Pasif ağacındaki düğüm. Tür: "k" keystone, "n" notable, yoksa küçük pasif. Aynı biçimde: Atlas'taki harita içerikleri "m", denemelerin Boon'ları "b", Affliction'ları "a", özellikleri "t". */
export type Passive = [name: string, stats: string[], kind?: keyof typeof KINDS];
const KINDS = {
  k: ["Keystone Passive", "Keystone Pasif"], n: ["Notable Passive", "Önemli Pasif"], m: ["Map Content", "Harita İçeriği"],
  b: ["Boon", "Boon"], a: ["Affliction", "Affliction"], t: ["Trial Modifier", "Deneme Özelliği"],
};

/** `key`in `text` içindeki en yakın parçasına uzaklığı (harf hatası sayısı) */
export function within(key: string, text: string): number {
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

/** Satırları okuma sırasına koyar. OCR'ın böldüğü bir satırın parçaları aynı yükseklikte değil, birkaç piksel farklı olabilir. */
export function inOrder(lines: Read[]): Read[] {
  const rows: Read[][] = [];
  for (const line of [...lines].sort((a, b) => a.y - b.y)) {
    const row = rows[rows.length - 1];
    if (row && line.y - row[0].y < Math.min(line.height, row[0].height) * 0.5) row.push(line);
    else rows.push([line]);
  }
  return rows.flatMap((row) => row.sort((a, b) => a.left - b.left));
}

export const reads = (lines: ScreenLine[]): Read[] =>
  inOrder(lines.map((line) => ({ ...line, line, shape: shape(line.text), right: 2 * line.x - line.left })).filter((l) => l.shape));

const numbers = (text: string): string[] => text.match(/\d+(?:\.\d+)?/g) ?? [];

/**
 * Pasif ağacında üstüne gelinen düğümü ekrandan okunan satırlarda bulur; oyun bu ekranda metin kopyalatmaz.
 * Düğüm, adı ve altındaki özellikleri birlikte tutarsa tanınır. Aynı adlı düğümler özelliklerinden ve sayılarından ayrılır.
 */
export function passiveFromScreen(lines: ScreenLine[], passives: Passive[]): Card | undefined {
  const sorted = reads(lines);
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
  const [source, text] = kind ? KINDS[kind] : ["Passive", "Pasif"];
  const own = [title, ...body.filter((l) => l.shape.length > 3 && within(l.shape, all) <= l.shape.length * 0.25)];
  return {
    name, rarity: "passive", tier: undefined,
    chips: [{ source, text }],
    area: [Math.min(...own.map((l) => l.left)), Math.min(...own.map((l) => l.y)), Math.max(...own.map((l) => l.right)), Math.max(...own.map((l) => l.y))],
    sections: [stats.map(translateLine)],
  };
}

/**
 * Atlas'ta üstüne gelinen harita simgesinin kartı. Kartta birkaç içerik alt alta yazıyorsa hepsi gösterilir.
 */
export function mapFromScreen(lines: ScreenLine[], contents: Array<[name: string, stats: string[]]>): Card | undefined {
  const known = contents.map(([name, stats]): Passive => [name, stats, "m"]);
  const found: Card[] = [];
  let rest = lines;
  while (found.length < 6) {
    const card = passiveFromScreen(rest, known);
    if (!card?.area) break;
    const [left, top, right, bottom] = card.area;
    if (found.some((f) => f.area![2] < left || f.area![0] > right)) break;
    found.push(card);
    rest = rest.filter((l) => l.y < top || l.y > bottom || 2 * l.x - l.left < left || l.left > right);
  }
  if (found.length < 2) return found[0];
  found.sort((a, b) => a.area![1] - b.area![1]);
  const edge = (at: 0 | 1 | 2 | 3) => (at < 2 ? Math.min : Math.max)(...found.map((f) => f.area![at]));
  return {
    ...found[0],
    area: [edge(0), edge(1), edge(2), edge(3)],
    sections: found.map((f, i) => (i ? [{ source: f.name!, text: f.name!, translated: true, kind: "name" as const }, ...f.sections[0]] : f.sections[0])),
  };
}
