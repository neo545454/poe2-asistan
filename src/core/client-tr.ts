import type { ScreenLine } from "./screen";
import { distance } from "./turkish";

/** Türkçe oyunun kopyaladığı item metnini oyunun kendi metinleriyle İngilizceye çevirir; gerisi İngilizce metinle çalışır. */
type Names = Record<string, string | string[]>;
type Pair = [turkish: string, english: string];
export interface ClientTexts {
  labels: Names; classes: Names; rarities: Names; attributes: Names; bases: Names; uniques: Names; skills: Names; passives: Names;
  info: Pair[]; superior: Pair; exceptional: Pair; grants: Pair[]; unscalable: Pair;
  /** {0} yerine sayı, {@0} yerine ad gelir */
  lines: Pair[];
}

const DIVIDER = /^-{8}\s*$/;
/** Sayı ve varsa ardından gelen aralığı: +45(40-49) */
const VALUE = String.raw`[+-]?\d+(?:[.,]\d+)*(?:\([^()\n]*\d\))?`;
const TOKEN = new RegExp(String.raw`[+-]?\{\d+\}|${VALUE}`, "g");
const MAX_LINES = 5;
const SUFFIX = /( \((?:implicit|enchant|rune|added rune|desecrated|crafted|fractured)\))$/;

/** Ekrandan okunan yazının Türkçe harfleri sadeleşmiş, sayısız ve boşluksuz hâli */
const PLAIN: Record<string, string> = { ı: "i", ş: "s", ğ: "g", ç: "c", ö: "o", ü: "u", â: "a", î: "i", û: "u" };
const fold = (text: string) => text.toLocaleLowerCase("tr").replace(/[ışğçöüâîû]/g, (c) => PLAIN[c]).replace(/\{@?\d+\}/g, "").replace(/l/g, "i").replace(/[^a-z]/g, "");

interface Template { english: string; tokens: string[] }

/** "1,20" → "1.20"; "1.043" → "1,043". Oyunda üç ondalıklı sayı yoktur. */
const decimal = (value: string) => value.replace(/(\d),(\d{1,2})(?!\d)/g, "$1.$2").replace(/(\d)\.(\d{3})(?!\d)/g, "$1,$2");
const first = (names: Names, key: string) => {
  const found = Object.hasOwn(names, key) ? names[key] : undefined;
  return Array.isArray(found) ? found[0] : found;
};

export class ClientTurkish {
  private readonly templates = new Map<string, Template[]>();
  private readonly named: Array<{ pattern: RegExp; order: string[]; english: string }> = [];
  private readonly names: Array<Pair>;
  /** Ekrandan okunan satır için: sade hâli → adlar ve özellik kalıpları, uzunluğa göre */
  private folded?: Map<number, Array<{ key: string; english: string; template?: Template }>>;

  constructor(private readonly texts: ClientTexts) {
    for (const [turkish, english] of texts.lines) {
      if (turkish.includes("{@")) {
        const pattern = turkish.split(/\{@?\d\}/).map(escape);
        const order = [...turkish.matchAll(/\{(@?\d)\}/g)].map((m) => m[1]);
        this.named.push({ pattern: new RegExp(`^${pattern.map((part, i) => part + (order[i] ? (order[i][0] === "@" ? "(.+?)" : `(${VALUE})`) : "")).join("")}$`), order, english });
        continue;
      }
      const tokens: string[] = [];
      const key = turkish.replace(TOKEN, (token) => (tokens.push(token), "#"));
      const list = this.templates.get(key);
      if (list) list.push({ english, tokens });
      else this.templates.set(key, [{ english, tokens }]);
    }
    this.names = Object.keys(texts.bases).map((name): Pair => [name, first(texts.bases, name)!]).sort((a, b) => b[0].length - a[0].length);
  }

  /** Türkçe item metni değilse boş döner. */
  item(text: string): string | undefined {
    const lines = text.replace(/\r/g, "").trim().split("\n").map((line) => line.trim());
    const end = lines.findIndex((line) => DIVIDER.test(line));
    if (end < 0) return;
    const head = lines.slice(0, end);
    const field = (label: string) => head.map((line) => /^([^:]+): ?(.+)$/.exec(line)).find((m) => m && first(this.texts.labels, m[1]) === label)?.[2];
    const [itemClass, rarity] = [field("Item Class"), field("Rarity")];
    if (!itemClass && !rarity) return;
    const kind = (rarity && first(this.texts.rarities, rarity)) ?? rarity;
    const names = head.filter((line) => !/^([^:]+): /.test(line) || !first(this.texts.labels, /^([^:]+): /.exec(line)![1]));
    // "Bu eşyayı kullanamazsın" uyarısı adın üstünde durur.
    const notice = names.filter((line) => /^You cannot use/.test(this.line(line) ?? ""));
    const own = names.filter((line) => !notice.includes(line));
    return [
      ...(itemClass ? [`Item Class: ${first(this.texts.classes, itemClass) ?? itemClass}`] : []),
      ...(rarity ? [`Rarity: ${kind}`] : []),
      ...notice.map((line) => this.line(line)!),
      ...own.map((line, i) => (i < own.length - 1 ? first(this.texts.uniques, line) ?? line : this.name(line, kind))),
      ...this.body(lines.slice(end)),
    ].join("\n");
  }

  /**
   * Ekrandan okunan satırlardaki pasif adlarını ve özellikleri İngilizceye çevirir. Kartta birkaç satıra bölünen özellik
   * ilk satırın yerinde tek satır olur.
   */
  screen(lines: ScreenLine[]): ScreenLine[] {
    const rest = [...lines].sort((a, b) => a.y - b.y);
    const result: ScreenLine[] = [];
    while (rest.length) {
      const line = rest.shift()!;
      const group = [line];
      for (const next of rest) {
        const last = group[group.length - 1];
        if (group.length === 3 || next.y - last.y > last.height * 3) break;
        if (next.y - last.y > last.height * 0.6 && Math.abs(next.x - line.x) < 0.015) group.push(next);
      }
      let done = false;
      for (let size = group.length; size > 0 && !done; size--) {
        const own = group.slice(0, size);
        const english = this.read(own.map((l) => l.text).join(" "));
        if (!english) continue;
        done = true;
        const left = Math.min(...own.map((l) => l.left)), right = Math.max(...own.map((l) => 2 * l.x - l.left));
        result.push({ ...line, text: english.replace(/\n/g, " "), left, x: (left + right) / 2 });
        for (const used of own.slice(1)) rest.splice(rest.indexOf(used), 1);
      }
      if (!done) result.push(line);
    }
    return result;
  }

  private read(text: string): string | undefined {
    if (!this.folded) {
      this.folded = new Map();
      const add = (turkish: string, english: string, template?: Template) => {
        const key = fold(turkish);
        if (key.length < 5) return;
        const list = this.folded!.get(key.length);
        if (list) list.push({ key, english, template });
        else this.folded!.set(key.length, [{ key, english, template }]);
      };
      for (const names of [this.texts.passives, this.texts.skills]) for (const name of Object.keys(names)) add(name, first(names, name)!);
      for (const [turkish, templates] of this.templates) add(turkish, "", templates[0]);
    }
    const key = fold(text);
    if (key.length < 5) return;
    const limit = Math.floor(key.length * 0.1);
    const values = text.match(new RegExp(VALUE, "g")) ?? [];
    let best: { errors: number; english: string } | undefined;
    for (let length = key.length - limit; length <= key.length + limit; length++) {
      for (const { key: known, english, template } of this.folded.get(length) ?? []) {
        if (template && template.tokens.length !== values.length) continue;
        const most = best ? best.errors - 1 : limit;
        if (most < 0) return best!.english;
        const errors = known === key ? 0 : distance(known, key, most);
        if (errors <= most) best = { errors, english: template ? fill(template, values.map((v, i) => (/^[+-]/.test(template.tokens[i]) && !/^[+-]/.test(v) ? template.tokens[i][0] + v : v))) : english };
      }
    }
    return best?.english;
  }

  private name(line: string, rarity?: string): string {
    const exact = first(this.texts.bases, line) ?? (rarity === "Unique" ? first(this.texts.uniques, line) : undefined);
    if (exact) return exact;
    for (const [turkish, english] of [this.texts.superior, this.texts.exceptional]) {
      const [before, after] = turkish.split("{0}");
      if (line.startsWith(before) && line.endsWith(after) && line.length > turkish.length - 3) {
        return english.replace("{0}", () => this.name(line.slice(before.length, line.length - after.length), rarity));
      }
    }
    // Büyülü item'da ön ve son ek adın önüne gelir; aramada yalnızca temel ad kullanılır.
    const words = ` ${line} `;
    return this.names.find(([turkish]) => words.includes(` ${turkish} `))?.[1] ?? line;
  }

  private body(lines: string[]): string[] {
    const result: string[] = [];
    for (let at = 0; at < lines.length; at++) {
      let found: string | undefined;
      let size = Math.min(MAX_LINES, lines.length - at);
      for (; size > 1 && !found; size--) {
        const part = lines.slice(at, at + size);
        if (part.some((line) => DIVIDER.test(line) || line.startsWith("{"))) continue;
        found = this.line(part.join("\n"));
        if (found) break;
      }
      if (!found) size = 1;
      result.push(found ?? this.single(lines[at]));
      at += size - 1;
    }
    return result;
  }

  private single(line: string): string {
    if (DIVIDER.test(line)) return "--------";
    if (line.startsWith("{")) return this.info(line);
    const label = first(this.texts.labels, line);
    return label ?? this.grants(line) ?? this.line(line) ?? this.property(line) ?? line;
  }

  /** { Ön Ek Değiştirici "…" (Kademe: 2) — … } */
  private info(line: string): string {
    let text = line;
    for (const [turkish, english] of this.texts.info) {
      const pattern = turkish.split(/\{\d\}/).map(escape).join("(.*?)");
      // "Üretilmiş {0}" gibi kalıplarda gerisi öteki kalıplarla çevrilir.
      const open = /\{0\}$/.test(turkish);
      text = text.replace(new RegExp(open ? `${pattern}$` : pattern), (_, ...values: string[]) => english.replace(/\{(\d)\}/g, (_, i) => values[Number(i)] ?? ""));
    }
    return text.replace(/%(\d+)\s+[^—{}]+\}$/, "$1% Increased }");
  }

  private grants(line: string): string | undefined {
    for (const [turkish, english] of this.texts.grants) {
      const values: Record<string, string> = {};
      const order = [...turkish.matchAll(/\{(\d)\}/g)].map((m) => m[1]);
      const match = new RegExp(`^${turkish.split(/\{\d\}/).map(escape).join("(.+)")}$`).exec(line);
      if (!match) continue;
      order.forEach((name, i) => (values[name] = match[i + 1]));
      values[0] = first(this.texts.bases, values[0]) ?? first(this.texts.skills, values[0]) ?? values[0];
      return english.replace(/\{(\d)\}/g, (_, i) => values[i]);
    }
  }

  private property(line: string): string | undefined {
    const [, name, rest] = /^([^:]+): ?(.*)$/.exec(line) ?? [];
    const label = name && first(this.texts.labels, name);
    if (!label) return;
    const value = rest.replace(/([+-]?)%([+-]?)(\d[\d.,]*)/g, (_, a, b, n) => `${a || b}${n}%`);
    if (label !== "Requires") return `${label}: ${decimal(value)}`;
    return `${label}: ${value.split(" ").map((word) => (first(this.texts.attributes, word.replace(/,$/, "")) ?? word.replace(/,$/, "")) + (word.endsWith(",") ? "," : "")).join(" ")}`;
  }

  /** Bir özelliğin (gerekirse birkaç satırı) */
  private line(text: string): string | undefined {
    const suffixes: string[] = [];
    const plain = text.split("\n").map((line) => {
      let ending = "";
      if (line.endsWith(this.texts.unscalable[0])) [line, ending] = [line.slice(0, -this.texts.unscalable[0].length), this.texts.unscalable[1]];
      const suffix = SUFFIX.exec(line);
      if (suffix) [line, ending] = [line.slice(0, -suffix[0].length), suffix[0] + ending];
      suffixes.push(ending);
      return line;
    }).join("\n");
    const values: string[] = [];
    const key = plain.replace(new RegExp(VALUE, "g"), (value) => (values.push(value), "#"));
    const match = this.templates.get(key)?.find(({ tokens }) => tokens.length === values.length && tokens.every((token, i) => token.includes("{") ? !/^[+-]/.test(token) || values[i][0] === token[0] : token === values[i]));
    const english = match ? fill(match, values) : this.withName(plain);
    if (!english) return;
    return english.split("\n").map((line, i) => line + (suffixes[i] ?? suffixes[0])).join("\n");
  }

  /** İçinde pasif, yetenek veya item sınıfı adı geçen satır: "Allocates …" */
  private withName(line: string): string | undefined {
    const { passives, skills, bases, classes } = this.texts;
    for (const { pattern, order, english } of this.named) {
      const match = pattern.exec(line);
      if (!match) continue;
      const values = new Map(order.map((place, i) => {
        const text = match[i + 1];
        return [place, place[0] === "@" ? [passives, skills, bases, classes].map((names) => first(names, text)).find(Boolean) : decimal(text)];
      }));
      // Tanınmayan ad: satırın tamamı addan ibaretse bu özellik değildir.
      if ([...values.values()].every((v) => v === undefined)) if (/^\{@\d\}$/.test(english)) continue;
      return english.replace(/\{(@?\d)\}/g, (_, place) => values.get(place) ?? match[order.indexOf(place) + 1] ?? "");
    }
  }
}

/** Satırda sabit yazılı işaret ("+{0}") sayının parçası olarak okunur; iki kez yazılmaz. */
function fill({ english, tokens }: Template, values: string[]) {
  const found = new Map(tokens.flatMap((token, i): Array<[string, string]> => {
    const place = /^([+-]?)(\{\d+\})$/.exec(token);
    return place ? [[place[2], decimal(place[1] ? values[i].slice(1) : values[i])]] : [];
  }));
  return english.replace(/\{\d+\}/g, (token) => found.get(token) ?? token);
}

const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
