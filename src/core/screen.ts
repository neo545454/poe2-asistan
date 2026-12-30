import type { Card, Row } from "./card";
import type { GameText } from "./game-text";
import { distance, nearestLine, shape, translateLine } from "./turkish";

/** Ekrandan okunan satır. Konumlar ekranın oranıdır (0–1). */
export interface ScreenLine { text: string; x: number; y: number; left: number; height: number }
/** [ad, açıklama sırası (yoksa -1), kademe (yoksa 0)] */
export type GemName = [name: string, description: number, tier: number];

const TITLE_SMALL = /\b(Of|From|The|To|And|On|In|By|For|With|Per|Is|Has|Have)\b/g;
const titleCase = (s: string) =>
  s.toLowerCase().replace(/(^|[\s(+\-:,\d])([a-z])/g, (_, before, c) => before + c.toUpperCase())
    .replace(TITLE_SMALL, (w, _x, at) => (at ? w.toLowerCase() : w));

const sentenceCase = (s: string) =>
  s.toLowerCase().replace(/ '(?=s\b)/g, "'").replace(/(^|\. )([a-z])/g, (_, before, c) => before + c.toUpperCase());

const count = (s: string) => {
  const letters = new Uint16Array(26);
  for (let i = 0; i < s.length; i++) letters[s.charCodeAt(i) - 97]++;
  return letters;
};
/** Harf sayıları farkı, iki yazı arasındaki hata sayısından büyük olamaz; uzun karşılaştırmadan önce ucuz elemedir. */
const difference = (a: Uint16Array, b: Uint16Array) => {
  let more = 0, less = 0;
  for (let i = 0; i < 26; i++) a[i] > b[i] ? (more += a[i] - b[i]) : (less += b[i] - a[i]);
  return Math.max(more, less);
};

/**
 * Yetenek panelindeki kartı ekrandan okunan satırlarda bulur. Oyun bu panelde metin kopyalatmaz.
 * Kart, bilinen gem açıklamalarından biriyle eşleşen satırlardan tanınır; ekrandaki diğer yazılar elenir.
 */
export function cardFromScreen(lines: ScreenLine[], names: GemName[], texts: Array<[english: string, turkish: string]>): Card | undefined {
  const sorted = lines.map((l) => ({ ...l, shape: shape(l.text) })).sort((a, b) => a.y - b.y);
  type Read = (typeof sorted)[number];
  // Açıklama ve özellikler kartta ortalanmıştır; aynı ortayı paylaşan satırlar bir sütundur.
  const column = (from: Read) => {
    const out = [from];
    for (const line of sorted) {
      const last = out[out.length - 1];
      if (line.y > last.y + last.height * 0.4 && line.y - last.y < last.height * 5 && Math.abs(line.x - from.x) < 0.015) out.push(line);
    }
    return out;
  };
  const near = (key: string, line: Read, limit: number) => distance(key, line.shape, key.length * limit) / key.length;
  const known = names.map(([name, at, tier]) => {
    const nameKey = shape(name), key = at < 0 ? "" : shape(texts[at][0]);
    return { name, at, tier, key, letters: count(key), titles: sorted.filter((l) => near(nameKey, l, 0.15) <= 0.15), nameKey };
  });

  type Found = { score: number; gem: (typeof known)[number]; title?: Read; start: Read; rest: Read[]; loose?: boolean };
  let best: Found | undefined;
  for (const start of sorted) {
    if (start.shape.length < 12) continue;
    const below = column(start);
    const above = (l: Read) => l.y < start.y && start.y - l.y < start.height * 25;
    let read = "";
    for (let size = 1; size <= Math.min(10, below.length); size++) {
      read += below[size - 1].shape;
      const letters = count(read);
      for (const gem of known) {
        // Adı da ekranda duran gem'in açıklamasında daha çok okuma hatasına izin verilir.
        const limit = gem.titles.some(above) ? 0.25 : 0.1;
        if (!gem.key || Math.abs(gem.key.length - read.length) > gem.key.length * limit) continue;
        if (difference(gem.letters, letters) > gem.key.length * limit) continue;
        const errors = distance(gem.key, read, gem.key.length * limit) / gem.key.length;
        if (errors > limit) continue;
        // I, II, III kademelerinin açıklaması aynı ya da çok yakın olabilir; adı da uyan kazanır.
        let title: Read | undefined, nameErrors = 0.4;
        for (const line of sorted.filter(above)) {
          const e = near(gem.nameKey, line, 0.4);
          if (e < nameErrors) [title, nameErrors] = [line, e];
        }
        const score = errors + nameErrors / 2;
        if (!best || score < best.score) best = { score, gem, title, start, rest: below.slice(size) };
      }
    }
  }
  best ??= byTitle();
  if (!best) return;

  /** Açıklama tutmadıysa gem, adından ve altındaki kategori ya da gereksinim satırından tanınır. */
  function byTitle(): Found | undefined {
    let found: Found | undefined;
    for (const gem of known) {
      for (const title of gem.titles) {
        const head = sorted.filter((l) => l.y > title.y && l.y - title.y < title.height * 12 && Math.abs(l.left - title.left) < 0.03);
        const last = head.filter((l) => /^(category|supportrequirement|require)/.test(l.shape)).pop();
        const start = last && sorted.find((l) => l.y > last.y + last.height * 0.6 && l.x > title.left && l.x - title.left < 0.45 && l.shape.length > 12);
        if (!start) continue;
        const score = near(gem.nameKey, title, 0.15);
        if (!found || score < found.score) found = { score, gem, title, start, rest: column(start), loose: true };
      }
    }
    return found;
  }

  const { gem, title, start, rest, loose } = best;
  const head: Row[] = title
    ? sorted.filter((l) => l.y > title.y && l.y < start.y && Math.abs(l.left - title.left) < 0.03)
      .map((l) => translateLine(titleCase(l.text)))
      // Kart yarı saydamdır; arkadan sızan yazılar burada elenir.
      .filter((r) => r.translated && r.kind && r.kind !== "stat" && r.kind !== "name")
    : [];

  // Panelde etiketler alt alta yazılır; tek sırada gösterilir.
  const isTag = (r: Row) => r.kind === "heading" || r.kind === "tags";
  const tags = head.filter(isTag);
  const intro: Row[] = head.filter((r) => !isTag(r));
  if (tags.length) intro.unshift({ source: tags.map((r) => r.source).join(", "), text: tags.map((r) => r.text).join(", "), translated: true, kind: "tags" });

  const stats: Row[] = [];
  const own: Read[] = title ? [title, start] : [start];
  for (let at = 0; at < rest.length;) {
    let size = Math.min(4, rest.length - at), row: Row | undefined;
    for (; size > 0 && !row; size--) row = nearestLine(rest.slice(at, at + size).map((l) => l.text).join(" "));
    if (row) {
      size++;
      own.push(...rest.slice(at, at + size));
    }
    // Açıklaması tanınmayan kartta açıklamanın kendi satırları özellik sayılmaz.
    else if (!loose && /[a-z]{4}/i.test(rest[at].text)) row = { source: rest[at].text, text: rest[at].text, translated: false };
    // Oyun bu satırları büyük harfle çizer.
    if (row) stats.push({ ...row, source: row.kind === "hint" ? sentenceCase(row.source) : titleCase(row.source) });
    at += Math.max(1, size);
  }
  const right = (l: Read) => 2 * l.x - l.left;
  const hints = stats.filter((r) => r.kind === "hint");
  return {
    name: gem.name, rarity: "gem", chips: [], tier: gem.tier || undefined,
    area: [Math.min(...own.map((l) => l.left)), Math.min(...own.map((l) => l.y)), Math.max(...own.map(right)), Math.max(...own.map((l) => l.y))],
    sections: [
      intro,
      gem.at < 0 ? [] : [{ source: texts[gem.at][0], text: texts[gem.at][1], translated: true, kind: "text" as const }],
      stats.filter((r) => r.kind !== "hint"), hints,
    ].filter((s) => s.length),
  };
}

interface Block { own: ScreenLine[]; area: [left: number, top: number, right: number, bottom: number]; far: number }

/** Ekrandaki yazıları alt alta duran öbeklere ayırır. `far`: öbeğin fareye uzaklığı, üstündeyse 0. */
function blocks(lines: ScreenLine[], [x, y]: [x: number, y: number], least: RegExp): Block[] {
  const right = (l: ScreenLine) => 2 * l.x - l.left;
  const outside = (from: number, to: number, at: number) => Math.max(from - at, at - to, 0);
  const rest = lines.filter((l) => least.test(l.text)).sort((a, b) => a.y - b.y);
  const out: Block[] = [];
  while (rest.length) {
    // Kartın satırları ortalı ya da soldan hizalıdır.
    const own = [rest.shift()!];
    for (let i = 0; i < rest.length;) {
      const last = own[own.length - 1], line = rest[i];
      const near = line.y - last.y > last.height * 0.4 && line.y - last.y < last.height * 5;
      if (near && (Math.abs(line.x - own[0].x) < 0.015 || Math.abs(line.left - own[0].left) < 0.006)) own.push(...rest.splice(i, 1));
      else i++;
    }
    const area: Block["area"] = [Math.min(...own.map((l) => l.left)), own[0].y, Math.max(...own.map(right)), own[own.length - 1].y];
    // Satırın yeri ortasıdır; harflerin üstü ve altı da yazının içi sayılır.
    const half = own[0].height * 0.7;
    out.push({ own, area, far: outside(area[0], area[2], x) + outside(area[1] - half, area[3] + half, y) });
  }
  return out;
}

/** Tanınmayan kartta, farenin yakınındaki satırlardan çevrilebilenleri gösterir; aralarındaki çevrilemeyen satır İngilizce kalır. */
export function linesNearCursor(lines: ScreenLine[], cursor: [x: number, y: number], game?: GameText): Card | undefined {
  let best: { score: number; card: Card } | undefined;
  for (const { own, area, far } of blocks(lines, cursor, /[a-z]{3}/i)) {
    if (far > 0.25) continue;
    const texts = own.map((l) => l.text);

    const rows: Row[] = [];
    let letters = 0;
    for (let at = 0; at < own.length;) {
      let size = Math.min(4, own.length - at), row: Row | undefined;
      for (; size > 0 && !row; size--) row = nearestLine(texts.slice(at, at + size).join(" "));
      // Diyalog ve görev yazısı daha çok satır kaplıyorsa o geçerlidir.
      const text = game?.find(texts, at);
      if (text && (!row || text.size > size + 1)) [row, size] = [text.row, text.size - 1];
      if (row) letters += shape(row.source).length;
      rows.push(row ?? { source: own[at].text, text: own[at].text, translated: false });
      at += row ? size + 1 : 1;
    }
    // Farenin tam üstündeki kısa yazı (düğme, başlık) da çevrilir.
    if (letters < (far ? 10 : 3)) continue;
    const start = rows.findIndex((r) => r.translated), end = rows.length - [...rows].reverse().findIndex((r) => r.translated);
    const score = letters * (1 - far * 3) * (far ? 1 : 3);
    if (!best || score > best.score) {
      best = { score, card: { name: start && /^[^.]{3,40}$/.test(rows[0].source) ? titleCase(rows[0].source) : undefined, rarity: "gem", chips: [], area, sections: [rows.slice(start, end)] } };
    }
  }
  return best?.card;
}

/** Hiçbir şey tanınmadıysa farenin altındaki yazı olduğu gibi alınır; çevirisini motor yapar. */
export function textUnderCursor(lines: ScreenLine[], cursor: [x: number, y: number]): Card | undefined {
  const near = blocks(lines, cursor, /[a-z]{2}/i).filter((b) => b.far < 0.02).sort((a, b) => a.far - b.far)[0];
  return near && { rarity: "gem", chips: [], area: near.area, sections: [near.own.map((l) => ({ source: l.text, text: l.text, translated: false }))] };
}
