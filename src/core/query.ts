import type { Key } from "../i18n";
import { tradeIds } from "./data";
import { type Item, type Mod, isArmour, isWeapon } from "./parser";

export interface Filter {
  key: string;
  /** Çeviri anahtarı (prop) veya oyundaki İngilizce satır (stat). */
  label: string;
  kind: "prop" | "stat";
  tag?: string;
  tier?: number;
  on: boolean;
  /** Kullanıcının listeden eklediği özellik; item'da olmayabilir. */
  added?: true;
  /** Neden arandığı (çeviri anahtarı); rehberin önerilerinde yazar. */
  hint?: Key;
  /** Eklenen özelliğin Türkçesi (# yer tutucularıyla) */
  turkish?: string;
  value?: number;
  min?: number;
  max?: number;
  /** prop: "grup.alan" yolu */
  path?: string;
  ids?: string[];
  inverted?: boolean;
  option?: number;
}

export interface Search {
  name?: string;
  type?: string;
  category?: string;
  rarity?: string;
  corrupted?: boolean;
  mirrored?: boolean;
  /** Kullanıcı "tam bu temel item" ile "aynı türdeki tüm item'lar" arasında geçebilir. */
  exactBase: boolean;
  /** İşaretli özelliklerden en az kaçı bulunsun; boşsa hepsi. */
  atLeast?: number;
  /** Eklenen özellikler şart sayılır, işaretli diğerlerinden en az bu kadarı aranır. Maliyet hesabı kullanır. */
  keep?: number;
  filters: Filter[];
  unmatched: Mod[];
}

const CATEGORY: Record<string, string> = {
  "Body Armour": "armour.chest", Helmet: "armour.helmet", Gloves: "armour.gloves", Boots: "armour.boots",
  Quiver: "armour.quiver", Focus: "armour.focus", Buckler: "armour.buckler", Shield: "armour.towershield",
  Targe: "armour.targe", CrestShield: "armour.crestshield",
  Amulet: "accessory.amulet", Belt: "accessory.belt", Ring: "accessory.ring",
  Bow: "weapon.bow", Crossbow: "weapon.crossbow", TrapTool: "weapon.trap", Claw: "weapon.claw", Dagger: "weapon.dagger",
  "One Hand Axe": "weapon.oneaxe", "One Hand Mace": "weapon.onemace", "One Hand Sword": "weapon.onesword",
  "Two Hand Axe": "weapon.twoaxe", "Two Hand Mace": "weapon.twomace", "Two Hand Sword": "weapon.twosword",
  Spear: "weapon.spear", Flail: "weapon.flail", Warstaff: "weapon.warstaff", Talisman: "weapon.talisman",
  Staff: "weapon.staff", Wand: "weapon.wand", Sceptre: "weapon.sceptre", "Fishing Rod": "weapon.rod",
  Jewel: "jewel", Charm: "flask.charm", Relic: "sanctum.relic", TowerAugment: "map.tablet", Map: "map.waystone",
  ExpeditionLogbook: "map.logbook",
};

/** Dolu bir pencere: değerin yüzde `percent` kadar gevşetilmiş sınırı. */
export function limits(value: number, better: number, percent: number, decimal: boolean): { min?: number; max?: number } {
  const scale = decimal ? 100 : 1;
  const loose = (Math.abs(value) * percent) / 100;
  // Küçük tam sayılarda bir eksiği bambaşka bir item'dır (+7 seviye, 1 ek mermi); değerin kendisi aranır.
  const slack = !decimal && loose < 1 ? 0 : loose;
  // Kayan nokta hatası sınırı bir birim kaydırmasın.
  const down = (n: number) => Math.floor(n * scale + 1e-6) / scale;
  const up = (n: number) => Math.ceil(n * scale - 1e-6) / scale;
  return better < 0 ? { max: up(value + slack) } : { min: down(value - slack) };
}

export function createSearch(item: Item, percent: number): Search {
  const category = CATEGORY[item.category ?? ""] ?? (/^(Life|Mana) Flasks$/.test(item.itemClass) ? "flask" : undefined);
  const rollable = ["Normal", "Magic", "Rare"].includes(item.rarity) && !!category;
  const unidentified = item.flags.has("Unidentified");
  const search: Search = {
    name: item.isUnique && !unidentified ? item.name : undefined,
    type: item.base,
    category,
    rarity: item.isUnique ? "unique" : rollable ? "nonunique" : undefined,
    mirrored: item.flags.has("Mirrored") || undefined,
    exactBase: !rollable || item.rarity === "Normal" || category!.startsWith("flask") || category === "map.waystone",
    filters: [],
    unmatched: [],
  };

  addProps(search, item, percent);
  addTotals(search, item, percent);
  addStats(search, item, percent);
  chooseDefaults(search, item);
  return search;
}

function addProps(search: Search, item: Item, percent: number) {
  const p = item.props;
  const add = (label: string, path: string, value: number | undefined, on = false, decimal = false, exact = false) => {
    if (value === undefined || Number.isNaN(value)) return;
    const rounded = Math.round(value * 100) / 100;
    search.filters.push({
      key: path, label, kind: "prop", path, on, value: decimal ? rounded : Math.round(rounded),
      ...(exact ? { min: value } : limits(value, 1, percent, decimal)),
    });
  };

  // Site, kaliteyi %20'ye tamamlanmış değerle arar.
  const fixed = item.flags.has("Corrupted") || item.flags.has("Mirrored");
  const quality = p.quality ?? 0;
  const q20 = fixed ? 1 : (100 + Math.max(20, quality)) / (100 + quality);

  if (isWeapon(item.category) && p.aps) {
    const physical = (p.physical ?? 0) * q20 * p.aps;
    const elemental = (p.elemental ?? 0) * p.aps;
    const total = physical + elemental + (p.chaos ?? 0) * p.aps;
    add("dps", "equipment_filters.dps", total || undefined);
    add("pdps", "equipment_filters.pdps", physical || undefined);
    add("edps", "equipment_filters.edps", elemental || undefined);
    add("aps", "equipment_filters.aps", p.aps, false, true);
    add("crit", "equipment_filters.crit", p.crit, false, true);
  }
  if (isArmour(item.category)) {
    add("armour", "equipment_filters.ar", p.armour && p.armour * q20);
    add("evasion", "equipment_filters.ev", p.evasion && p.evasion * q20);
    add("energyShield", "equipment_filters.es", p.energyShield && p.energyShield * q20);
    add("ward", "equipment_filters.ward", p.ward && p.ward * q20);
    add("block", "equipment_filters.block", p.block);
  }
  add("spirit", "equipment_filters.spirit", p.spirit);
  add("gemLevel", "misc_filters.gem_level", p.gemLevel, true, false, true);
  if (item.isGem) {
    add("gemSockets", "misc_filters.gem_sockets", p.sockets, false, false, true);
    add("quality", "type_filters.quality", p.quality, (p.quality ?? 0) >= 15);
  } else if (p.sockets) {
    add("sockets", "equipment_filters.rune_sockets", p.sockets, false, false, true);
  }
  add("mapTier", "map_filters.map_tier", p.mapTier, true, false, true);
  add("itemLevel", "type_filters.ilvl", p.itemLevel, item.rarity === "Normal" && !!search.rarity, false, true);
}

/** Takı ve zırhta tek tek dirençler yerine toplam arandığında çok daha fazla benzer ilan bulunur. */
function addTotals(search: Search, item: Item, percent: number) {
  if (item.isUnique || !/^(armour|accessory)/.test(search.category ?? "")) return;
  const sum = (weights: Record<string, number>) =>
    item.mods.reduce((total, m) => total + (m.value ?? 0) * (weights[m.stat?.ref ?? ""] ?? 0), 0);
  const count = (weights: Record<string, number>) => item.mods.filter((m) => weights[m.stat?.ref ?? ""]).length;

  const resistances = {
    "#% to Fire Resistance": 1, "#% to Cold Resistance": 1, "#% to Lightning Resistance": 1,
    "#% to Fire and Cold Resistances": 2, "#% to Fire and Lightning Resistances": 2, "#% to Cold and Lightning Resistances": 2,
    "#% to Fire and Chaos Resistances": 1, "#% to Cold and Chaos Resistances": 1, "#% to Lightning and Chaos Resistances": 1,
    "#% to all Elemental Resistances": 3,
  };
  const life = { "# to maximum Life": 1, "# to Strength": 2, "# to all Attributes": 2, "# to Strength and Dexterity": 2, "# to Strength and Intelligence": 2 };
  const add = (label: string, id: string, value: number) =>
    search.filters.push({ key: id, label, kind: "stat", tag: "pseudo", ids: [id], on: false, value, ...limits(value, 1, percent, false) });

  if (count(resistances)) add("totalResistance", "pseudo.pseudo_total_elemental_resistance", sum(resistances));
  if (count({ "# to maximum Life": 1 }) && count(life) > 1) add("totalLife", "pseudo.pseudo_total_life", sum(life));
}

function addStats(search: Search, item: Item, percent: number) {
  const groups = new Map<string, Filter & { better: number; decimal: boolean }>();
  for (const mod of item.mods) {
    const ids = mod.stat ? tradeIds(mod.stat, mod.type) : [];
    if (!mod.stat || !ids.length) {
      search.unmatched.push(mod);
      continue;
    }
    const option = mod.stat.trade.option ? mod.matcher?.value : undefined;
    const key = `${ids.join()}|${option ?? ""}`;
    const same = groups.get(key);
    if (same) {
      // Aynı özellik iki satırda varsa site toplamını arar.
      same.value = (same.value ?? 0) + (mod.value ?? 0);
      same.label += `\n${mod.text}`;
      same.tier = Math.min(same.tier ?? 99, mod.tier ?? 99);
      continue;
    }
    groups.set(key, {
      key, label: mod.text, kind: "stat", tag: mod.type, tier: mod.tier, on: false, ids, option,
      value: option === undefined ? mod.value : undefined,
      inverted: mod.stat.trade.inverted, better: mod.stat.better, decimal: !!mod.decimal,
    });
  }
  for (const { better, decimal, ...filter } of groups.values()) {
    if (filter.tier === 99) filter.tier = undefined;
    if (filter.value !== undefined) Object.assign(filter, limits(filter.value, better, percent, decimal));
    search.filters.push(filter);
  }
}

const ROLLED = /\d\(-?[\d.]+-+[\d.]+\)/;

/** Hepsi birden seçilirse neredeyse hiç ilan çıkmaz; fiyatı belirleyen birkaç özellikle başlanır. */
function chooseDefaults(search: Search, item: Item) {
  if (item.isUnique) {
    // Aynı unique'in fiyatını, kopyadan kopyaya değişen değerleri belirler: 17(13-18)
    for (const f of search.filters) f.on ||= f.value !== undefined && f.tag !== "rune" && ROLLED.test(f.label);
    return;
  }
  if (!["Magic", "Rare"].includes(item.rarity) || search.exactBase) return;
  const find = (key: string) => search.filters.find((f) => f.key.endsWith(key));
  const covered = new Set<string>();

  if (isWeapon(item.category) && find(".dps")) {
    const [dps, pdps, edps] = [find(".dps")!, find(".pdps"), find(".edps")];
    const share = (f?: Filter) => (f?.value ?? 0) / (dps.value || 1);
    (share(pdps) > 0.8 ? pdps! : share(edps) > 0.8 ? edps! : dps).on = true;
    for (const ref of ["Physical Damage", "Fire Damage", "Cold Damage", "Lightning Damage", "Attack Speed", "Accuracy Rating"]) covered.add(ref);
  }
  if (isArmour(item.category)) {
    for (const key of [".ar", ".ev", ".es", ".ward"]) {
      const filter = find(key);
      if (filter) filter.on = true;
    }
    for (const ref of ["Armour", "Evasion", "Energy Shield"]) covered.add(ref);
  }
  const resistance = find("pseudo_total_elemental_resistance");
  if (resistance && resistance.value! >= 30) {
    resistance.on = true;
    covered.add("Resistance");
  }

  const words = [...covered];
  search.filters
    .filter((f) => f.kind === "stat" && f.tag !== "pseudo" && !["implicit", "rune", "enchant", "skill"].includes(f.tag!))
    .filter((f) => !words.some((w) => f.label.includes(w)) || /Movement|Level of|Skill|Chaos Resistance/.test(f.label))
    .filter((f) => (f.tier ?? 1) <= 3)
    .sort((a, b) => (a.tier ?? 9) - (b.tier ?? 9))
    .slice(0, 3)
    .forEach((f) => (f.on = true));
}

const range = (f: Filter) => {
  const { min, max } = f.inverted ? { min: negate(f.max), max: negate(f.min) } : f;
  return min === undefined && max === undefined ? undefined : { min, max };
};
const negate = (n?: number) => (n === undefined ? undefined : -n);

/** Satıcı verilirse yalnızca onun bu aramaya uyan bütün ilanları istenir. */
export function buildQuery(search: Search, status: string, seller?: string) {
  const filters: Record<string, { filters: Record<string, unknown> }> = {};
  const set = (path: string, value: unknown) => {
    const [group, field] = path.split(".");
    (filters[group] ??= { filters: {} }).filters[field] = value;
  };
  const option = (value: string | boolean) => ({ option: String(value) });

  if (search.category) set("type_filters.category", option(search.category));
  if (search.rarity) set("type_filters.rarity", option(search.rarity));
  if (search.corrupted !== undefined) set("misc_filters.corrupted", option(search.corrupted));
  if (search.mirrored) set("misc_filters.mirrored", option(true));
  if (seller) set("trade_filters.account", { input: seller });
  else set("trade_filters.collapse", option(true));

  const and: unknown[] = [];
  const groups: unknown[] = [];
  const own: unknown[] = [];
  for (const f of search.filters.filter((f) => f.on)) {
    if (f.kind === "prop") {
      const value = range(f);
      if (value) set(f.path!, value);
      continue;
    }
    const value = f.option !== undefined ? { option: f.option } : range(f);
    const entries = f.ids!.map((id) => ({ id, ...(value && { value }) }));
    if (search.keep !== undefined && !f.added) own.push(...entries);
    else if (entries.length === 1) and.push(entries[0]);
    else groups.push({ type: "count", value: { min: 1 }, filters: entries });
  }

  if (search.keep) groups.push({ type: "count", value: { min: search.keep }, filters: own });

  // "En az N tanesi": bütün özellikler tek grupta sayılır.
  if (search.atLeast && search.atLeast < and.length) {
    groups.push({ type: "count", value: { min: search.atLeast }, filters: and.splice(0) });
  }

  return {
    query: {
      status: { option: status },
      ...(search.name && { name: search.name }),
      ...(search.type && search.exactBase && { type: search.type }),
      stats: [{ type: "and", filters: and }, ...groups],
      filters,
    },
    sort: { price: "asc" },
  };
}

export const buildExchange = (tag: string, have: string[], seller?: string) => ({
  engine: "new",
  query: { status: { option: "online" }, have, want: [tag], ...(seller && { account: seller }) },
  sort: { have: "asc" },
});

type Kind = "search" | "exchange";
const site = (kind: Kind, league: string) => `https://www.pathofexile.com/trade2/${kind}/poe2/${encodeURIComponent(league)}`;
export const resultUrl = (kind: Kind, league: string, id: string) => `${site(kind, league)}/${id}`;

/** Aramayı adresin içinde taşır: site aramayı kendisi yapar, programın istek limitinden düşmez. */
export function siteUrl(kind: Kind, league: string, body: { query: unknown }) {
  const q = JSON.stringify(kind === "exchange" ? { exchange: body.query } : body);
  return `${site(kind, league)}?q=${encodeURIComponent(q)}`;
}
