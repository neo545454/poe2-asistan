// Türkçe oyunun kopyaladığı item metnini İngilizceye çevirmek için sözlük üretir (public/data/client-tr.json).
// Metinler oyunun kendi veri dosyalarındandır, elle çeviri yoktur.
// Önce boş bir klasörde pathofexile-dat (MIT, 16.1.1) çalıştırılır; config.json:
//   patch: güncel PoE2 sürümü, translations: English ve Turkish,
//   files: Data/StatDescriptions/stat_descriptions.csd,
//   tables: BaseItemTypes(Id,Name) ItemClasses(Id,Name) ClientStrings(Id,Text) Words(Wordlist,Text,Text2) ActiveSkills(Id,DisplayedName) PassiveSkills(Id,Name)
// Kullanım: node tools/build-client-tr.mjs <o klasör>
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = process.argv[2];
if (!root) throw new Error("Çıkarılan verinin klasörünü verin");
const table = (language, name) => JSON.parse(readFileSync(join(root, "tables", language, `${name}.json`), "utf8"));
const pairs = (name) => {
  const turkish = table("Turkish", name);
  return table("English", name).map((row, i) => [row, turkish[i]]);
};
/** [Physical|Fiziksel] → Fiziksel, <bold>{{x}} → x */
const clean = (text) => text.replace(/\[(?:[^\]|]*\|)?([^\]]*)\]/g, "$1").replace(/<[^>]+>/g, "").replace(/\r/g, "");
const LETTER = /\p{L}/u;

const read = (name) => JSON.parse(readFileSync(`public/data/${name}.json`, "utf8"));
const known = {
  names: new Set(read("items").map((item) => item.name)),
  stats: new Set(read("stats").flatMap((s) => s.stats ?? [s]).flatMap((s) => s.matchers.flatMap((m) => [m.string, m.advanced ?? m.string]))),
};
const shape = (line) => line.replace(/\{\d+\}|\d+(\.\d+)?/g, "#").replace(/[+-]#/g, "#");
known.shapes = new Set([...known.stats].map(shape));

/** Aynı Türkçe ad birden fazla İngilizce ada karşılık gelirse hepsi yazılır. */
function dictionary(entries) {
  const found = {};
  for (const [turkish, english] of entries) {
    const en = clean(english ?? "").trim();
    // Oyun bazı adların iki hâlini saklar: "{Kil Tuzağı}{Kil Tuzak}"
    const forms = clean(turkish ?? "").trim();
    for (const tr of /^\{[^{}]+\}\{[^{}]+\}$/.test(forms) ? forms.slice(1, -1).split("}{") : [forms]) {
      if (!tr || !en || tr === en || /DNT|UNUSED/.test(en)) continue;
      const list = (found[tr] ??= []);
      if (!list.includes(en)) list.push(en);
    }
  }
  return Object.fromEntries(Object.entries(found).map(([tr, list]) => [tr, list.length > 1 ? list.sort((a, b) => known.names.has(b) - known.names.has(a)) : list[0]]));
}

const strings = new Map(pairs("ClientStrings").map(([en, tr]) => [en.Id, [clean(en.Text), clean(tr.Text)]]));
const string = (id) => {
  if (!strings.has(id)) throw new Error(`ClientStrings içinde yok: ${id}`);
  return strings.get(id);
};
const LABELS = [
  "ItemDisplayStringClass", "ItemDisplayStringRarity", "Quality", "Level", "ItemDisplayStringItemLevel", "ItemDisplayStringSockets", "ItemDisplayStringNote",
  "ItemDisplayMapTier", "ItemDisplayMapItemRarity", "ItemDisplayMapPack", "ItemDisplayMapMonsterRarity", "ItemDisplayMapMonsterEffectiveness", "ItemDisplayStackSize", "JewelRadiusLabel", "JewelItemLimit",
  "ItemDisplayWeaponPhysicalDamage", "ItemDisplayWeaponElementalDamage", "ItemDisplayWeaponFireDamage", "ItemDisplayWeaponColdDamage", "ItemDisplayWeaponLightningDamage",
  "ItemDisplayWeaponChaosDamage", "ItemDisplayWeaponCriticalStrikeChance", "ItemDisplayWeaponAttacksPerSecond", "ItemDisplayWeaponReloadTime", "ItemDisplayShieldBlockChance",
  "ItemDisplayArmourArmour", "ItemDisplayArmourEvasionRating", "ItemDisplayArmourEnergyShield", "ItemDisplayArmourWard", "ItemDisplaySpiritValue", "ItemDisplayBeltCharmSlots",
  "ItemRequirementsLabel", "ItemPopupRequirements", "ItemDisplayGrantsSkill",
  "ItemPopupCorrupted", "ItemPopupDoubleCorrupted", "ItemPopupMirrored", "ItemPopupUnidentified", "ItemPopupFracturedItem", "ItemPopupSanctified", "ItemPopupUnmodifiable",
];
const RARITIES = ["Normal", "Magic", "Rare", "Unique", "Gem", "Currency", "DivinationCard", "Quest"].map((name) => string(`ItemDisplayString${name}`));
const INFO = ["Implicit", "EnchantmentImplicit", "CorruptedImplicit", "Unique", "Prefix", "Suffix", "Crafted", "Fractured", "Desecrated", "Tier", "TierLevel"].map((name) => string(`ModDescriptionLine${name}`));

// Item üstündeki iksir ve tılsım satırları da özellik gibi çevrilir.
const lines = [...strings].filter(([id]) => /^ItemDisplay(Flask|Charges)|^ItemPopupCannotUseItem$/.test(id)).map(([, [en, tr]]) => [tr, en]);

const text = readFileSync(join(root, "files/Data@StatDescriptions@stat_descriptions.csd")).toString("utf16le").replace(/\r/g, "");
/** Sayı değil ad yazılan yerler {@0} olur: "Allocates {@0}" */
const NAMED = /\b(?:passive_hash|passive_keystone_index|specific_skill|display_indexable_skill|display_indexable_support|mages_legacy_index|mod_value_to_item_class) (\d)/g;
const rowsOf = (part) => {
  const rows = [];
  for (const line of part.split("\n")) {
    const m = /^\t+([^"\n]*?)\s*"((?:[^"\\]|\\.)*)"(.*)$/.exec(line);
    if (!m) continue;
    let text = numbered(clean(m[2].replace(/\\n/g, "\n").replace(/\\"/g, '"')));
    for (const [, place] of m[3].matchAll(NAMED)) text = text.replaceAll(`{${place - 1}}`, `{@${place - 1}}`);
    rows.push({ when: m[1].trim(), text });
  }
  return rows;
};
let missing = 0;
for (const block of text.split(/^description\b.*$/m).slice(1)) {
  const [head, ...rest] = block.split(/^\t*lang "/m);
  const other = rest.find((part) => part.startsWith('Turkish"'));
  if (!other) continue;
  const english = rowsOf(head);
  const turkish = rowsOf(other.slice(other.indexOf("\n")));
  turkish.forEach((row, i) => {
    // Türkçede satır sayısı farklı olabilir; önce aynı koşul, yoksa aynı sıra.
    const match = english[i]?.when === row.when ? english[i] : english.find((e) => e.when === row.when) ?? (english.length === 1 ? english[0] : undefined);
    if (!match) missing++;
    else lines.push([row.text, match.text]);
  });
}
function numbered(line) {
  let next = 0;
  return line.replace(/\{(@?\d*)(?::[^}]*)?\}/g, (_, i) => `{${i === "" ? next++ : i}}`);
}
const unique = new Map();
for (const [turkish, english] of lines) {
  const [tr, en] = [numbered(turkish).trim(), numbered(english).trim()];
  if (tr === en || !LETTER.test(tr) || /DNT|UNUSED/.test(en)) continue;
  unique.set(`${tr}\u0000${en}`, [tr, en]);
}
const skills = pairs("ActiveSkills").map(([en, tr]) => [tr.DisplayedName, en.DisplayedName]);
const data = {
  labels: dictionary(LABELS.map((id) => string(id).toReversed()).map(([tr, en]) => [tr.replace(/:\s*$/, ""), en.replace(/:\s*$/, "")])),
  classes: dictionary(pairs("ItemClasses").map(([en, tr]) => [tr.Name, en.Name])),
  rarities: dictionary(RARITIES.map(([en, tr]) => [tr, en])),
  attributes: dictionary(["Strength", "Dexterity", "Intelligence", "StrengthShort", "DexterityShort", "IntelligenceShort", "Level"].map((id) => string(id).toReversed())),
  info: INFO.map(([en, tr]) => [tr, en]),
  superior: string("QualityItem").toReversed(),
  exceptional: string("ExceptionalItem").toReversed().map((x) => x.replace("{}", "{0}")),
  grants: ["ItemDisplayGrantedSkill", "ItemDisplayGrantedSkillNoScaling"].map((id) => string(id).toReversed().map((x) => x.replace(/^(.*?: )\{+(?:(.*\{1\}) )?\{0\}\}+$/, (_, label, level) => `${label}${level ? `${level} ` : ""}{0}`))),
  unscalable: string("DescriptionLabelFixedValueStat").toReversed().map((x) => x.replace(/^\{+|\}+$/g, "")),
  bases: dictionary(pairs("BaseItemTypes").map(([en, tr]) => [tr.Name, en.Name])),
  passives: dictionary(pairs("PassiveSkills").map(([en, tr]) => [tr.Name, en.Name])),
  uniques: dictionary(pairs("Words").filter(([en]) => en.Wordlist === 6).map(([en, tr]) => [tr.Text2, en.Text2])),
  skills: dictionary(skills),
  // Aynı Türkçe satır iki İngilizce satıra uyuyorsa aramada bilinen önce gelir (PoE1'den kalan satırlar sona).
  lines: [...unique.values()].sort((a, b) => known.shapes.has(shape(b[1])) - known.shapes.has(shape(a[1]))),
};
writeFileSync("public/data/client-tr.json", JSON.stringify(data));
// Ekrandan okunan adlar için Rust tarafına yalnızca adlar gider.
const names = (part) => Object.entries(part).map(([tr, en]) => [tr, Array.isArray(en) ? en[0] : en]);
writeFileSync("src-tauri/src/names-tr.json", JSON.stringify({ items: names(data.bases), uniques: names(data.uniques), skills: names(data.skills) }));
const many = (d) => Object.values(d).filter(Array.isArray).length;
console.log(`${data.lines.length} satır (${missing} koşulu eşleşmeyen), ${Object.keys(data.bases).length} ad (${many(data.bases)} çok anlamlı), ${Object.keys(data.uniques).length} unique (${many(data.uniques)}), ${many(data.classes)} sınıf çok anlamlı`);
