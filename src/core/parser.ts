import { type GameData, type Matcher, type Stat, isArmour, isItemText, isWeapon } from "./data";

import { plain, visible } from "./turkish";

export interface Mod {
  text: string;
  type: string;
  tier?: number;
  /** Veritabanında bulunamayan satırda boş kalır; arayüz bunu "eşleşmedi" diye gösterir. */
  stat?: Stat;
  matcher?: Matcher;
  value?: number;
  decimal?: boolean;
}

export interface Item {
  itemClass: string;
  rarity: string;
  name: string;
  /** Trade sitesindeki "type" alanı: temel item veya gem adı. */
  base: string;
  category?: string;
  tag?: string;
  disc?: string;
  isGem: boolean;
  isUnique: boolean;
  props: Partial<Record<PropName, number>>;
  flags: Set<string>;
  mods: Mod[];
  /** Çeviri görünümü için ham bölümler. */
  sections: string[][];
}

type PropName =
  | "quality" | "itemLevel" | "requiredLevel" | "gemLevel" | "mapTier" | "sockets" | "physical" | "elemental" | "chaos" | "aps" | "crit"
  | "armour" | "evasion" | "energyShield" | "ward" | "block" | "spirit";

const FLAGS = ["Corrupted", "Twice Corrupted", "Mirrored", "Unidentified", "Fractured Item", "Sanctified", "Unmodifiable"];
const SUFFIX_TYPES: Record<string, string> = {
  rune: "rune", "added rune": "rune", enchant: "enchant", implicit: "implicit",
  desecrated: "desecrated", crafted: "crafted", fractured: "fractured",
};
const OWN_TYPES = new Set(["explicit", "fractured", "desecrated", "crafted"]);
const NOT_MODS = /^(Requires|Requirements|Sockets|Item Level|Note|Stack Size|Quality|Level): ?/;
const NUMBER = /(?<!\d|\))[+-]?\d+(?:\.\d+)?(?:\((-?[^)-]*)(?:-([^)]+))?\))?/g;

const num = (text: string) => Number(text.replace(/,/g, ""));
const average = (text: string) => {
  const [min, max = min] = text.split("-").map(num);
  return (min + max) / 2;
};

export function parseItem(text: string, data: GameData): Item | undefined {
  text = visible(text);
  if (!isItemText(text)) return;
  const sections = text.replace(/\r/g, "").trim().split(/\n-{8}\n?/)
    .map((s) => s.split("\n").map((l) => l.trim()).filter(Boolean)).filter((s) => s.length);

  const head = sections[0].filter((l) => !l.startsWith("You cannot use this item"));
  const field = (name: string) => head.find((l) => l.startsWith(name))?.slice(name.length) ?? "";
  const itemClass = field("Item Class: ");
  const rarity = field("Rarity: ");
  const [first = "", second] = head.filter((l) => !/^(Item Class|Rarity): /.test(l));
  const clean = (n: string) => n.replace(/^(Superior|Exceptional) /, "");

  const isGem = rarity === "Gem" || /Gems$/.test(itemClass) && rarity !== "Currency";
  const isUnique = rarity === "Unique";
  const typeName = clean(second ?? first).replace(/ \((Tier|Level) \d+\)$/, "");
  const known = isGem ? data.item(typeName, "GEM") : data.item(typeName, "ITEM") ?? data.baseInside(typeName);
  const fullName = clean(second ?? first);
  // Waystone ve kesilmemiş gem'lerin seviyesi adının parçasıdır.
  const exact = isGem ? undefined : data.item(fullName, "ITEM");
  const base = exact ?? known;

  const item: Item = {
    itemClass, rarity, isGem, isUnique, sections,
    name: first,
    base: base?.name ?? typeName,
    category: base?.category,
    tag: isUnique ? undefined : base?.tag,
    disc: base?.disc,
    props: {}, flags: new Set(), mods: [],
  };
  const tier = /\(Tier (\d+)\)/.exec(fullName) ?? /Waystone Tier: (\d+)/.exec(text);
  if (tier) item.props.mapTier = Number(tier[1]);

  for (const lines of sections.slice(1)) readSection(item, lines, data);
  return item;
}

function readSection(item: Item, lines: string[], data: GameData) {
  const flag = lines[0].replace(/ \(Tier \d+\)$/, "");
  if (lines.length === 1 && FLAGS.includes(flag)) {
    item.flags.add(flag === "Twice Corrupted" ? "Corrupted" : flag);
    return;
  }
  if (/^(Requires|Requirements):/.test(lines[0]) && !item.isGem) {
    const level = /\bLevel:? (\d+)/.exec(lines.join(" "));
    if (level) item.props.requiredLevel = Number(level[1]);
  }
  if (readProps(item, lines) || NOT_MODS.test(lines[0]) || item.isGem) return;

  if (lines[0].startsWith("Grants Skill: ")) {
    for (const line of lines) addMods(item, [line], "skill", undefined, data, true);
    return;
  }

  if (lines.some((l) => l.startsWith("{"))) {
    // Ctrl+Alt+C biçimi: her özelliğin üstünde { } içinde bilgi satırı vardır.
    let group: string[] = [];
    let info = "";
    const flush = () => {
      if (!group.length) return;
      const tier = /\(Tier: (\d+)\)/.exec(info);
      const boost = /(\d+)% Increased }$/.exec(info);
      addMods(item, group, typeFromInfo(info), tier ? Number(tier[1]) : undefined, data, true, boost ? Number(boost[1]) : 0);
      group = [];
    };
    for (const line of lines) {
      if (line.startsWith("{")) {
        flush();
        info = line;
      } else group.push(line);
    }
    flush();
    return;
  }

  // Bilgi satırı olmayan bölüm: özellik mi yoksa açıklama yazısı mı olduğu eşleşmeden anlaşılır.
  const marked = lines.some((l) => suffixType(l));
  addMods(item, lines, "explicit", undefined, data, marked);
}

function typeFromInfo(info: string): string {
  if (/Fractured/.test(info)) return "fractured";
  if (/Desecrated/.test(info)) return "desecrated";
  if (/Crafted/.test(info)) return "crafted";
  if (/Corruption Enhancement|Enhancement/.test(info)) return "enchant";
  if (/Implicit Modifier/.test(info)) return "implicit";
  return "explicit";
}

const suffixType = (line: string) => SUFFIX_TYPES[/ \(([a-z ]+)\)$/.exec(line)?.[1] ?? ""];

function addMods(
  item: Item, raw: string[], type: string, tier: number | undefined, data: GameData, sure: boolean, boost = 0,
) {
  // Parantezle başlayan satırlar oyunun verdiği hatırlatma notlarıdır.
  const lines: string[] = [];
  let note = false;
  for (const line of raw) {
    if (line.startsWith("(")) note = true;
    if (!note) lines.push(line);
    if (line.endsWith(")") && note) note = false;
  }

  // Relic'lerin özellikleri sitede kendi grubundadır.
  const group = (type: string) => (item.category === "Relic" && OWN_TYPES.has(type) ? "sanctum" : type);
  const found: Mod[] = [];
  for (let start = 0; start < lines.length; start++) {
    let mod: Mod | undefined;
    // Bazı özellikler birden fazla satıra yayılır.
    for (let end = lines.length; end > start && !mod; end--) {
      const part = lines.slice(start, end);
      const lineType = group(part.map(suffixType).find(Boolean) ?? type);
      const text = part.map((l) => (suffixType(l) ? l.replace(/ \([a-z ]+\)$/, "") : l)).map(plain).join("\n");
      const match = matchStat(text.replace(/ \(Max Level \d+\)$/, ""), item, lineType, data);
      if (match) {
        if (boost && match.value !== undefined) {
          const scale = match.decimal ? 100 : 1;
          match.value = Math.trunc((match.value * (1 + boost / 100) + 1e-9) * scale) / scale;
        }
        mod = { text, type: lineType, tier, ...match };
        start = end - 1;
      }
    }
    found.push(mod ?? { text: plain(lines[start]), type: group(suffixType(lines[start]) ?? type), tier });
  }
  if (sure || found.some((m) => m.stat)) item.mods.push(...found);
}

function matchStat(text: string, item: Item, type: string, data: GameData) {
  const values: Array<{ roll: string; decimal: boolean }> = [];
  const pattern = text.replace(NUMBER, (all, min?: string) => {
    const roll = /^[+-]?[\d.]+/.exec(all)![0];
    values.push({ roll, decimal: /\./.test(roll) || /\./.test(min ?? "") });
    return "#";
  });

  // Bazı sayılar özelliğin sabit parçasıdır ("for 4 seconds"); bütün kombinasyonlar denenir.
  const masks = values.length > 6 ? [0] : Array.from({ length: 1 << values.length }, (_, i) => i).sort((a, b) => bits(a) - bits(b));
  let backup: ReturnType<typeof build> | undefined;
  for (const mask of masks) {
    let i = -1;
    const candidate = pattern.replace(/#/g, () => (++i, mask & (1 << i) ? values[i].roll : "#"));
    const hit = data.findStat(candidate, { type, category: item.category, rarity: item.rarity, name: item.name });
    if (!hit) continue;
    const result = build(hit.stat, hit.matcher, values.filter((_, n) => !(mask & (1 << n))));
    if (hit.stat.trade.ids?.[type] || (hit.stat.trade.ids?.explicit && type !== "implicit" && type !== "rune" && type !== "enchant")) return result;
    backup ??= result;
  }
  return backup;
}

function build(stat: Stat, matcher: Matcher, values: Array<{ roll: string; decimal: boolean }>) {
  const sign = matcher.negate ? -1 : 1;
  const rolls = values.map((v) => Number(v.roll) * sign);
  const value = rolls.length ? rolls.reduce((a, b) => a + b, 0) / rolls.length : matcher.value;
  return { stat, matcher, value, decimal: !!stat.dp || values.some((v) => v.decimal) };
}

const bits = (n: number) => n.toString(2).replace(/0/g, "").length;

function readProps(item: Item, lines: string[]): boolean {
  const p = item.props;
  let used = false;
  for (const line of lines) {
    const [, label, raw] = /^([A-Z][A-Za-z ]+): (.+)$/.exec(line) ?? [];
    if (!label) continue;
    const value = raw.replace(/ \((augmented|unmet|Max)\)/g, "").trim();
    const list = () => value.replace(/ \([a-z]+\)/g, "").split(", ").reduce((sum, r) => sum + average(r), 0);
    const simple = parseFloat(value.replace(/[+%,]/g, ""));
    switch (label) {
      case "Quality": p.quality = simple; break;
      case "Item Level": p.itemLevel = simple; break;
      case "Level": if (item.isGem) p.gemLevel = simple; break;
      case "Sockets": p.sockets = value.split(" ").length; break;
      case "Physical Damage": p.physical = list(); break;
      case "Elemental Damage": case "Fire Damage": case "Cold Damage": case "Lightning Damage":
        p.elemental = (p.elemental ?? 0) + list(); break;
      case "Chaos Damage": p.chaos = list(); break;
      case "Attacks per Second": p.aps = simple; break;
      case "Critical Hit Chance": p.crit = simple; break;
      case "Armour": p.armour = simple; break;
      case "Evasion Rating": case "Evasion": p.evasion = simple; break;
      case "Energy Shield": p.energyShield = simple; break;
      case "Runic Ward": p.ward = simple; break;
      case "Block chance": case "Block Chance": p.block = simple; break;
      case "Spirit": p.spirit = simple; break;
      default: continue;
    }
    used = true;
  }
  return used;
}

export { isArmour, isWeapon };
