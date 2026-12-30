import { type TranslatedLine, distance, shape } from "./turkish";

/** Yazının tamamı ekranda değilse (kaydırılmış diyalog) en az bu kadar harfi okunmuş olmalı. */
const PARTIAL = 45;
/** Bundan kısa yazılar (düğme, başlık) yalnızca harfi harfine tanınır. */
const SHORT = 10;
const GRAM = 4;
const MOST_LINES = 14;

const bare = (text: string) => shape(text.replace(/\{\d*\}/g, " ").replace(/\d[\d.,]*/g, " "));

/**
 * Oyunun görev, diyalog, menü ve yer adlarının resmî Türkçesi. Ekrandan harf hatasıyla ve satırlara
 * bölünmüş okunan yazının hangi metin olduğunu, ortak dörtlü harf gruplarını sayarak bulur.
 */
export class GameText {
  private readonly shapes: string[];
  private readonly exact = new Map<string, number>();
  /** Her dörtlünün geçtiği metinler: from[g]..from[g + 1] arası */
  private readonly from = new Int32Array(26 ** GRAM + 1);
  private readonly list: Int32Array;
  private readonly votes: Uint16Array;

  constructor(private readonly texts: Array<[english: string, turkish: string]>) {
    this.shapes = texts.map(([english]) => bare(english));
    this.shapes.forEach((s, i) => { if (s.length > 1 && !this.exact.has(s)) this.exact.set(s, i); });
    this.votes = new Uint16Array(texts.length);
    const last = new Int32Array(26 ** GRAM).fill(-1);
    this.shapes.forEach((s, i) => { for (const g of grams(s)) if (last[g] !== i) { last[g] = i; this.from[g + 1]++; } });
    for (let g = 0; g < last.length; g++) this.from[g + 1] += this.from[g];
    this.list = new Int32Array(this.from[last.length]);
    const next = this.from.slice();
    last.fill(-1);
    this.shapes.forEach((s, i) => { for (const g of grams(s)) if (last[g] !== i) { last[g] = i; this.list[next[g]++] = i; } });
  }

  /** `at` satırından başlayan metin ve kapladığı satır sayısı */
  find(lines: string[], at: number): { size: number; row: TranslatedLine } | undefined {
    const read: string[] = [];
    for (let i = at; i < Math.min(lines.length, at + MOST_LINES); i++) read.push(bare(lines[i]));
    if (!read[0]) return;
    let best: { score: number; size: number; text: number } | undefined;
    const offer = (text: number, size: number, letters: number, errors: number) => {
      const score = letters - errors * 3;
      if (!best || score > best.score) best = { score, size, text };
    };
    const same = this.exact.get(read[0]);
    if (same !== undefined) offer(same, 1, read[0].length, 0);
    if (read[0].length >= SHORT) {
      for (const text of this.like(read[0], 40)) {
        this.cover(read, text, offer);
        // "{0} has joined the party.": araya giren ad harf sayısını bozar, kalıbın kendisi aranır.
        const pattern = this.texts[text][0].includes("{") && template(this.texts[text][0]);
        for (let size = 1; pattern && size <= Math.min(3, read.length); size++) {
          if (pattern.test(lines.slice(at, at + size).join(" "))) offer(text, size, this.shapes[text].length, 0);
        }
      }
    }
    // Paragrafın ilk satırı çok kısaysa ("Ah,") ikinci satırla birlikte aranır.
    else if (read[1]) {
      for (const text of this.like(read[0] + read[1], 20)) this.cover(read, text, offer);
    }
    if (!best) return;
    const source = lines.slice(at, at + best.size).join(" ");
    const [english, turkish] = this.texts[best.text];
    return { size: best.size, row: { source, text: fill(english, turkish, source), translated: true, kind: "text" } };
  }

  /** Yazının dörtlülerinin en az yarısını taşıyan metinler; çok ortak olan önce. */
  private like(read: string, most: number): number[] {
    const own = new Set(grams(read)), touched: number[] = [];
    for (const g of own) {
      for (let i = this.from[g]; i < this.from[g + 1]; i++) {
        const text = this.list[i];
        if (!this.votes[text]++) touched.push(text);
      }
    }
    const least = own.size * 0.45;
    const found = touched.filter((text) => this.votes[text] >= least)
      // Oy eşitse uzunluğu yakın olan önce gelir.
      .sort((a, b) => this.votes[b] - this.votes[a] || Math.abs(this.shapes[a].length - read.length) - Math.abs(this.shapes[b].length - read.length))
      .slice(0, most);
    for (const text of touched) this.votes[text] = 0;
    return found;
  }

  private cover(read: string[], text: number, offer: (text: number, size: number, letters: number, errors: number) => void) {
    const whole = this.shapes[text];
    let joined = "";
    for (let size = 1; size <= read.length; size++) {
      joined += read[size - 1];
      if (joined.length > whole.length * 1.15) break;
      const limit = Math.floor(whole.length * 0.15);
      if (whole.length - joined.length <= limit) {
        const errors = distance(whole, joined, limit);
        if (errors <= limit) offer(text, size, joined.length, errors);
      } else if (joined.length >= PARTIAL && (size === read.length || !inside(whole, read[size]))) {
        // Metnin bir parçası: okunan her satır metinde geçmeli, sonraki satır geçmemeli.
        const parts = read.slice(0, size);
        if (parts.every((part) => part.length < GRAM || inside(whole, part))) offer(text, size, joined.length, joined.length * 0.1);
      }
    }
  }
}

function* grams(s: string) {
  for (let i = 0; i + GRAM <= s.length; i++) {
    let g = 0;
    for (let k = 0; k < GRAM; k++) g = g * 26 + s.charCodeAt(i + k) - 97;
    yield g;
  }
}

/** Satır, metnin içinde (harf hatalarıyla) geçiyor mu? */
function inside(whole: string, part: string): boolean {
  if (whole.includes(part)) return true;
  if (part.length < SHORT) return false;
  let hits = 0;
  const all = part.length - GRAM + 1;
  for (let i = 0; i < all; i++) if (whole.includes(part.slice(i, i + GRAM))) hits++;
  return hits >= all * 0.6;
}

const template = (english: string) =>
  new RegExp(`^${english.split(/\{\d*\}/).map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/\s+/g, "\\s+")).join("(.+?)")}$`, "i");

/** {0} yerlerine ekrandaki sayı ya da ad gelir; bulunamazsa … kalır. */
function fill(english: string, turkish: string, source: string): string {
  if (!turkish.includes("{")) return turkish;
  let next = 0;
  const order = [...english.matchAll(/\{(\d*)\}/g)].map(([, id]) => (id === "" ? String(next++) : id));
  const values = template(english).exec(source)?.slice(1) ?? source.match(/\d[\d.,]*/g) ?? [];
  const known = values.length === order.length ? new Map(order.map((id, i) => [id, values[i]])) : new Map<string, string>();
  next = 0;
  return turkish.replace(/\{(\d*)\}/g, (_, id) => known.get(id === "" ? String(next++) : id) ?? "…");
}
