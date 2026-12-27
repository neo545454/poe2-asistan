import { writeFileSync } from "node:fs";
import { expect, test } from "vitest";
import texts from "../public/data/client-tr.json";
import items from "../public/data/items.json";
import stats from "../public/data/stats.json";
import samples from "./items.json";
import { ClientTurkish, type ClientTexts } from "../src/core/client-tr";
import { type BaseItem, GameData, type Stat } from "../src/core/data";
import { parseItem } from "../src/core/parser";
import { type Passive, passiveFromScreen } from "../src/core/passive";
import type { ScreenLine } from "../src/core/screen";
import passives from "../public/data/passives.json";

const client = new ClientTurkish(texts as unknown as ClientTexts);
const data = new GameData(stats as unknown as ConstructorParameters<typeof GameData>[0], items as BaseItem[]);
const wrap = (body: string) => `Eşya Sınıfı: Yay\nNadirlik: Nadir\nBir Ad\nBinici Yayı\n--------\n${body}`;
const convert = (body: string) => client.item(wrap(body))!.split("\n").slice(5).join("\n");

test("Türkçe rare item İngilizcesine döner", () => {
  const english = client.item([
    "Eşya Sınıfı: Yüzük", "Nadirlik: Nadir", "Kasvet Halkası", "Prizmatik Yüzük", "--------", "Kalite: +%20 (augmented)", "--------", "Gerektirdiği: Seviye 45, 67 (augmented) Kuv", "--------", "Eşya Seviyesi: 79", "--------",
    '{ Son Ek Değiştirici "Güreşçi" (Kademe: 7) — Nitelik }', "Kuvvete +12(9-12)", "--------", "Bozulmuş",
  ].join("\r\n"))!;
  expect(english.split("\n")).toEqual([
    "Item Class: Rings", "Rarity: Rare", "Kasvet Halkası", "Prismatic Ring", "--------", "Quality: +20% (augmented)", "--------", "Requires: Level 45, 67 (augmented) Str", "--------", "Item Level: 79", "--------",
    '{ Suffix Modifier "Güreşçi" (Tier: 7) — Nitelik }', "+12(9-12) to Strength", "--------", "Corrupted",
  ]);
  const item = parseItem(english, data)!;
  expect(item).toMatchObject({ category: "Ring", base: "Prismatic Ring", rarity: "Rare" });
  expect(item.mods).toMatchObject([{ tier: 7, value: 12, stat: { ref: "# to Strength" } }]);
  expect(item.flags.has("Corrupted")).toBe(true);
});

test("İngilizce veya item olmayan metne dokunulmaz", () => {
  expect(client.item("Item Class: Bows\nRarity: Rare\nX\nRider Bow\n--------\nItem Level: 80")).toBeUndefined();
  expect(client.item("rastgele yazı")).toBeUndefined();
});

test("Sayı biçimleri", () => {
  expect(convert("Saniye Başına Saldırı: 1,20\nFiziksel Hasar: 414-1.043")).toBe("Attacks per Second: 1.20\nPhysical Damage: 414-1,043");
});

test("İçinde ad geçen özellik", () => {
  const [turkish, english] = Object.entries((texts as unknown as ClientTexts).passives).find(([, en]) => en === "Impair") ?? [];
  const line = (texts as unknown as ClientTexts).lines.find(([, en]) => en === "Allocates {@0}")![0];
  expect(convert(`${line.replace("{@0}", turkish!)} (enchant)`)).toBe(`Allocates ${english} (enchant)`);
});

/** Her Türkçe satır oyunun yazacağı gibi doldurulur; çevirisi İngilizce oyunun satırıyla aynı olmalı. */
test("Aranabilen özelliklerin Türkçesi tanınır", () => {
  const shape = (s: string) => s.replace(/\{\d+\}|\d+(\.\d+)?/g, "#").replace(/[+-]#/g, "#");
  const known = new Set((stats as unknown as Array<Stat & { stats?: Stat[] }>).flatMap((s) => s.stats ?? [s]).flatMap((s) => s.matchers.map((m) => shape(m.string))));
  const fill = (s: string) => s.replace(/\{(\d)\}/g, (_, i) => String(17 + Number(i)));
  const lines = (texts as unknown as ClientTexts).lines.filter(([, english]) => known.has(shape(english)));
  // Aynı Türkçe satır iki İngilizce satıra uyabilir; ikisinden biri yeter.
  const answers = new Map<string, Set<string>>();
  for (const [turkish, english] of lines) answers.set(fill(turkish), (answers.get(fill(turkish)) ?? new Set()).add(fill(english)));
  const wrong = [...answers].filter(([turkish, english]) => !english.has(convert(turkish))).map(([turkish, english]) => `${turkish} => ${convert(turkish)} (${[...english]})`);
  if (process.env.SHOW) console.log(answers.size, "belirsiz", [...answers].filter(([, e]) => e.size > 1).map(([t, e]) => `${t} => ${[...e].join(" | ")}`).join("\n"));
  expect(answers.size).toBeGreaterThan(1000);
  expect(wrong).toEqual([]);
});

/** İngilizce örneği oyunun Türkçe yazacağı hâle getirir; yalnızca test için. */
function toClient(text: string): string {
  const t = texts as unknown as ClientTexts;
  const back = (names: Record<string, string | string[]>, english: string) => Object.keys(names).find((k) => [names[k]].flat()[0] === english) ?? english;
  const NUMBER = /[+-]?\d+(?:[.,]\d+)*(?:\([^()\n]*\d\))?/g;
  const shape = (s: string) => s.replace(/[+-]?\{\d\}|[+-]?\d+(\.\d+)?/g, "#");
  const line = (english: string) => {
    if (english === "--------") return english;
    if (english.startsWith("{")) return english.replace(/Prefix Modifier/, "Ön Ek Değiştirici").replace(/Suffix Modifier/, "Son Ek Değiştirici").replace(/Implicit Modifier/, "Yerleşik Değiştirici").replace(/Unique Modifier/, "Eşsiz Değiştirici").replace(/\(Tier: /, "(Kademe: ").replace(/(\d+)% Increased/, "%$1 Artırılmış");
    const [, label, value] = /^([A-Z][A-Za-z ]+): (.+)$/.exec(english) ?? [];
    if (label === "Requires") return `Gerektirdiği: ${value.replace(/Level/, "Seviye").replace(/Str/, "Kuv").replace(/Dex/, "Çvk").replace(/Int/, "Zek")}`;
    if (label && back(t.labels, label) !== label) return `${back(t.labels, label)}: ${value.replace(/([+-]?)([\d.]+)%/, "$1%$2")}`;
    const [, plain, suffix = ""] = /^(.*?)( \([a-z ]+\))?$/.exec(english)!;
    const values = plain.match(NUMBER) ?? [];
    const pair = t.lines.find(([, en]) => shape(en) === plain.replace(NUMBER, "#") && (en.match(/[+-]?\{\d\}|\d+(\.\d+)?/g) ?? []).every((token, i) => token.includes("{") || token === values[i]));
    if (!pair) return back(t.labels, english);
    const byPlace = new Map((pair[1].match(/[+-]?\{\d\}|\d+(\.\d+)?/g) ?? []).map((token, i) => [token.slice(-3), /^[+-]/.test(token) ? values[i].slice(1) : values[i]]));
    return pair[0].replace(/\{\d\}/g, (token) => byPlace.get(token) ?? token) + suffix;
  };
  const [head, ...rest] = text.replace(/\r/g, "").trim().split("\n--------\n");
  const names = head.split("\n").map((l, i, all) => l.startsWith("Item Class: ") ? `Eşya Sınıfı: ${back(t.classes, l.slice(12))}` : l.startsWith("Rarity: ") ? `Nadirlik: ${back(t.rarities, l.slice(8))}`
    : i === all.length - 1 ? back(t.bases, l) : back(t.uniques, l));
  return [names.join("\n"), ...rest.map((s) => s.split("\n").map(line).join("\n"))].join("\n--------\n");
}

test("Örnek item'lar Türkçeden aynı okunur", () => {
  const turkish: string[] = [];
  for (const [name, text] of Object.entries(samples as Record<string, string>)) {
    const source = toClient(text);
    turkish.push(source);
    const [own, other] = [parseItem(text, data)!, parseItem(client.item(source) ?? "", data)!];
    const facts = (item: typeof own) => ({ class: item.itemClass, rarity: item.rarity, name: item.rarity === "Unique" ? item.name : "", category: item.category, props: item.props, flags: [...item.flags], mods: item.mods.filter((m) => m.stat).map((m) => [m.stat!.ref, m.value, m.tier, m.type]) });
    expect(facts(other), `${name}\n${source}`).toEqual(facts(own));
    if (item(own)) expect(other.base, name).toBe(own.base);
  }
  if (process.env.SHOW) writeFileSync(process.env.SHOW, turkish.join("\n\n"));
});
/** Büyülü ve kaliteli adların Türkçe dizilişi başka; temel adı ayrıca denenir. */
const item = (own: { rarity: string; name: string }) => own.rarity !== "Magic" && !own.name.startsWith("Superior");

test("Büyülü ve kaliteli item'ın temel adı bulunur", () => {
  const base = (name: string, rarity: string) => parseItem(client.item(`Eşya Sınıfı: Yay\nNadirlik: ${rarity}\n${name}\n--------\nEşya Seviyesi: 5`)!, data)!.base;
  const [bow] = Object.entries((texts as unknown as ClientTexts).bases).find(([, en]) => en === "Rider Bow")!;
  expect(base(`Güreşçi Kavurucu ${bow}`, "Büyülü")).toBe("Rider Bow");
  expect(base(`Üstün ${bow}`, "Normal")).toBe("Rider Bow");
});

test("Türkçe pasif ağacından okunan kart tanınır", () => {
  const names = new Map(Object.entries((texts as unknown as ClientTexts).passives).map(([tr, en]) => [Array.isArray(en) ? en[0] : en, tr]));
  const lines = new Map((texts as unknown as ClientTexts).lines.map(([tr, en]) => [en.replace(/[+-]?\{\d+\}/g, "#"), tr]));
  const turkish = (stat: string) => {
    const values = stat.match(/[+-]?\d+(?:\.\d+)?/g) ?? [];
    const found = lines.get(stat.replace(/[+-]?\d+(?:\.\d+)?/g, "#"));
    return found?.replace(/\{(\d+)\}/g, (_, i) => (values[Number(i)] ?? "").replace("+", "").replace(".", ","));
  };
  /** Oyunun kartı: uzun satır ortadan ikiye bölünür. OCR Türkçe harflerin noktalarını kaçırabilir. */
  const card = (name: string, stats: string[]) => [name, ...stats.flatMap((s) => {
    const words = s.split(" "), half = Math.ceil(words.length / 2);
    return s.length > 45 ? [words.slice(0, half).join(" "), words.slice(half).join(" ")] : [s];
  })].map((text, i): ScreenLine => ({ text, x: 0.5, y: 0.3 + i * 0.02, left: 0.5 - text.length * 0.003, height: 0.015 }));
  const noise: ScreenLine[] = [{ text: "Pasif Yetenek Ağacı", x: 0.1, y: 0.05, left: 0.05, height: 0.02 }, { text: "Yükseliş", x: 0.9, y: 0.1, left: 0.88, height: 0.02 }];
  const known = passives as unknown as Passive[];
  const usable = known.filter(([name, stats, kind]) => kind && names.has(name) && stats.length > 0 && stats.every((s) => turkish(s)));
  const wrong = usable.filter((_, i) => i % 9 === 0).filter(([name, stats], i) => {
    const text = (s: string) => (i % 2 ? s.replace(/ı/g, "i").replace(/ğ/g, "g") : s);
    const screen = client.screen([...noise, ...card(text(names.get(name)!), stats.map((s) => text(turkish(s)!)))]);
    return passiveFromScreen(screen, known)?.name !== name;
  });
  expect(usable.length).toBeGreaterThan(250);
  expect(wrong.length).toBeLessThan(3);
}, 60000);

test("Tanınmayan Türkçe satır olduğu gibi kalır", () => {
  const line = { text: "Merhaba nasılsın kanka", x: 0.5, y: 0.5, left: 0.4, height: 0.01 };
  expect(client.screen([line])).toEqual([line]);
});
