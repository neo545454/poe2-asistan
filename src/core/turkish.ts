import { itemText, joinedText } from "./item-text";
import { AREAS, CONDITIONS, COUNTS, HEADINGS, LEVEL_SOURCES, LABELS, NOUNS, SENTENCES, SKILLS, SUBJECTS, TAGS, WORDS } from "./terms";

/** Satırın pencerede nasıl gösterileceği */
export type LineKind = "text" | "heading" | "name" | "sub" | "prop" | "tags" | "stat" | "hint";
/** `machine`: resmî metin değil, motorun çevirisi */
export interface TranslatedLine { source: string; text: string; translated: boolean; kind?: LineKind; machine?: true }

// Yuvarlanma aralığı sayının parçasıdır: 71(65-74)
const N = String.raw`([+-]?\d[\d.,]*(?:\([^)]*\))?)`;
const re = (pattern: string) => new RegExp(`^${pattern.replaceAll("N", N)}$`, "i");
const capital = (s: string) => s.charAt(0).toLocaleUpperCase("tr") + s.slice(1);
const lower = (s: string) => s.toLowerCase();
const plus = (n: string) => (/^[+-]/.test(n) ? n : `+${n}`);
const percent = (n: string) => n.replace(/^([+-]?)/, "$1%");

const sentences = new Map(Object.entries(SENTENCES).map(([k, v]) => [lower(k), v]));

const descriptions = new Map<string, string>();
const flat = (s: string) => lower(s).replace(/\s+/g, " ").trim();

/** Gem açıklamaları tam metin olarak eşleşir. Çok satırlı olanlar satır satır da aranır. */
export function addDescriptions(list: Record<string, string>) {
  for (const [en, tr] of Object.entries(list)) {
    const from = en.split("\n"), to = tr.split("\n");
    from.forEach((line, i) => descriptions.set(flat(line), to[i].trim()));
    descriptions.set(flat(en), tr.replace(/\s+/g, " "));
  }
}

type GemLine = string | [text: string, fixed: string[]];
const gemLines = new Map<string, GemLine>();
export function addGemLines(list: Record<string, GemLine>) {
  for (const [key, line] of Object.entries(list)) gemLines.set(key, line);
}

const singular = (key: string) => key.replace(/\b([a-z]{3,}?)s+\b/g, "$1");
const PLACES = ["in map", "in your maps", "in area", "in this area"];
const SUBJECTS_OF: Array<[RegExp, string[]]> = [
  [/^(?:map|area) contains /, ["map contains ", "area contains ", "your maps contain "]],
  [/^(?:map|area) has /, ["map has ", "area has ", "your maps have "]],
  [/^(?:map|area) is /, ["map is ", "area is ", "your maps are "]],
];

/**
 * Harita, waystone ve tablet cümleleri: İngilizcesinde ve Türkçesinde sayılar # ile yazılır.
 * Oyun aynı cümleyi yerine göre "in Map", "in your Maps" veya "in Area" diye yazar; hepsi tanınır.
 */
export function addTemplates(list: Record<string, string>) {
  for (const [en, tr] of Object.entries(list)) {
    let at = 0;
    const line = /#\d+;/.test(tr) ? tr : tr.replace(/#/g, () => `#${++at};`);
    const key = flat(en.replace(/\+#/g, "#"));
    const place = PLACES.find((p) => new RegExp(`\\b${p}\\b`).test(key));
    const inPlaces = place ? PLACES.map((p) => key.replace(place, p)) : [key];
    const starts = SUBJECTS_OF.find(([pattern]) => pattern.test(key));
    const all = starts ? inPlaces.flatMap((k) => starts[1].map((s) => k.replace(starts[0], s))) : inPlaces;
    for (const k of [key, ...all]) if (k === key || !gemLines.has(singular(k))) gemLines.set(singular(k), line);
  }
}

const NUMBER = /[+-]?\d(?:[\d.,]*\d)?(?:\([^)]*\))?/g;

/** Gem ve unique satırları sayıları ve çoğul ekleri atılmış anahtarla aranır; #2; satırdaki ikinci sayıdır. */
function gemLine(text: string): string | undefined {
  const numbers: string[] = [];
  const key = singular(flat(text.replace(NUMBER, (n) => (numbers.push(n), "#"))));
  const found = gemLines.get(key);
  return found && fill(found, numbers);
}

function fill(found: GemLine, numbers: string[]): string | undefined {
  const [line, fixed] = typeof found === "string" ? [found, []] : found;
  if (fixed.some((n, i) => n && n !== numbers[i])) return;
  return line.replace(/(%?)#(\d+);(?:'([a-zçğıöşü]+))?/g, (_, sign: string, at: string, ending?: string) => {
    const n = numbers[+at - 1];
    return (sign ? percent(n) : n) + (ending ? `'${harmony(n, ending)}` : "");
  });
}

// Sayının okunuşundaki son ünlü ve okunuşun ünlüyle bitip bitmediği: 20 (yirmi) → i, ünlüyle biter
const DIGITS = ["ı", "i", "i*", "ü", "ü", "i", "ı*", "i*", "i", "u"];
const TENS = ["", "u", "i*", "u", "ı", "i*", "ı", "i", "i", "ı"];

/** 'i ekini sayının okunuşuna uydurur: %40'ı, %20'si, %3'ünü */
function harmony(n: string, ending: string): string {
  const digits = n.replace(/\(.*/, "").replace(/^[+-]/, "");
  const [, ten, one] = /(\d?)[.,]?(\d)$/.exec(digits) ?? ["", "", "0"];
  const sound = one !== "0" || digits === "0" || /[.,]\d+$/.test(digits) ? DIGITS[+one] : ten !== "0" ? TENS[+ten] : /000$/.test(digits) ? "i" : "ü";
  const vowel = sound[0], open = sound.endsWith("*");
  const buffer = open ? (ending[0] === "e" ? "y" : "s") : "";
  return buffer + ending.replace(/i/g, vowel).replace(/e/g, "iü".includes(vowel) ? "e" : "a");
}

function noun(text: string): string | undefined {
  const key = lower(text);
  if (NOUNS[key]) return NOUNS[key];
  let m = /^level of all (.+?) (?:skills|skill gems)$/.exec(key);
  if (m) return SKILLS[m[1]] && `Tüm ${SKILLS[m[1]]} Yeteneklerinin Seviyesi`;
  if (key === "level of all skills") return "Tüm Yeteneklerin Seviyesi";
  m = /^explicit (.+?) modifier magnitudes$/.exec(key);
  if (m) {
    const kind = NOUNS[m[1]] ?? SKILLS[m[1]] ?? ({ speed: "Hız", resistance: "Direnç", mana: "Mana", life: "Can", critical: "Kritik" } as Record<string, string>)[m[1]];
    return kind && `Açık ${kind} Özelliklerinin Büyüklüğü`;
  }
}

/** Koşuldaki sayılar sözlükte # ile durur: "per 10 Strength" → "Her 10 Güç için" */
function findCondition(text: string): string | undefined {
  const numbers: string[] = [];
  return CONDITIONS[lower(text)] ?? CONDITIONS[lower(text.replace(/\d+(?:\.\d+)?/g, (n) => (numbers.push(n), "#")))]?.replace(/#/g, () => numbers.shift() ?? "#");
}

/** Sondaki koşulu ayırır: "Damage while Surrounded" → [Damage, "Kuşatılmışken"] */
function splitCondition(text: string): Array<[rest: string, condition: string]> {
  const found: Array<[string, string]> = [];
  for (const m of text.matchAll(/ (?=(?:while|when|if|during|against|with|from|on|for|to|per|in|after) )/gi)) {
    const condition = findCondition(text.slice(m.index + 1));
    if (condition) found.push([text.slice(0, m.index), condition]);
  }
  return found;
}

const DAMAGE: Record<string, string> = {
  fire: "Ateş", cold: "Soğuk", lightning: "Yıldırım", chaos: "Kaos", physical: "Fiziksel", elemental: "Element",
};
const AS_EXTRA: Record<string, string> = {
  ...DAMAGE, "damage of a random element": "rastgele bir Element", "damage of all elements": "tüm Elementlerin",
};

const SIZES: Record<string, string> = { radius: "yarıçapı", duration: "süresi", length: "uzunluğu", width: "genişliği" };
const UNITS = { m: "metre", s: "saniye" } as Record<string, string>;
const area = (x: string, size: string) => join(AREAS[lower(x)], SIZES[lower(size)]);

type Rule = [RegExp, (...groups: string[]) => string | undefined];
const RULES: Rule[] = [
  [re("(.+?) (radius|duration|length|width) is N (m|s)(?:etre|econd)s?"), (x, size, n, unit) => join(area(x, size), `${n} ${UNITS[lower(unit)]}`)],
  [re("N (m|s)(?:etre|econd)s? to (.+?) (radius|duration|length|width)"), (n, unit, x, size) => join(area(x, size), `${plus(n)} ${UNITS[lower(unit)]}`)],
  [re("(?:Limit|Maximum) N (.+?)s?"), (n, x) => join(`En fazla ${n}`, COUNTS[lower(x)])],
  [re("N% increased (.+)"), (n, x) => join(noun(x), `${percent(n)} artar`)],
  [re("N% reduced (.+)"), (n, x) => join(noun(x), `${percent(n)} azalır`)],
  [re("N% more (.+)"), (n, x) => join(noun(x), `${percent(n)} daha fazla (çarpan)`)],
  [re("N% less (.+)"), (n, x) => join(noun(x), `${percent(n)} daha az (çarpan)`)],
  [re("N% faster (.+)"), (n, x) => join(noun(x), `${percent(n)} hızlanır`)],
  [re("N% slower (.+)"), (n, x) => join(noun(x), `${percent(n)} yavaşlar`)],
  [re("N% to (.+)"), (n, x) => join(noun(x), percent(plus(n)))],
  [re("N to (.+)"), (n, x) => join(noun(x), plus(n))],
  [re("N% additional Physical Damage Reduction"), (n) => `Ek Fiziksel Hasar Azaltma ${percent(n)}`],
  [re("Adds N to N (\\w+) Damage"), (a, b, t) => join(DAMAGE[lower(t)], `Hasarına ${a} – ${b} ekler`)],
  [re("N to N (?:added )?(?:Attack )?(\\w+) (Thorns )?damage"), (a, b, t, thorns) => join(DAMAGE[lower(t)], `${thorns ? "Diken " : ""}Hasarı ${a} – ${b}`)],
  [re("Gain N% of (Physical |Elemental )?Damage as Extra (.+?)(?: Damage)?"), (n, from, t) => extra(n, from, t)],
  [re("(?:deal )?N% of Damage as Extra (.+?)(?: Damage)?"), (n, t) => extra(n, "", t)],
  [re("Gain N% of (.+) as Extra (.+)"), (n, a, b) => {
    const [from, to] = [noun(a), noun(b)];
    return from && to && `${from} değerinin ${percent(n)} kadarı ek ${to} olarak kazanılır`;
  }],
  [re("Damage Penetrates N% (.+?)s?"), (n, x) => {
    const target = /^elemental resistance$/i.test(x) ? "Element Direnci" : noun(x);
    return target && `Hasar, ${target} değerinin ${percent(n)} kadarını deler`;
  }],
  [re("(?:Monster )?Hits with this Weapon Penetrate N% (.+)"), (n, x) => noun(x) && `Bu silahla vuruşlar ${noun(x)} değerinin ${percent(n)} kadarını deler`],
  [re("N (Life|Mana) Regeneration"), (n, x) => `${plus(n)} ${WORDS[capital(lower(x))]} yenilenir`],
  [re("Regenerate N% of (?:your )?maximum (Life|Mana)"), (n, x) => `Maksimum ${WORDS[capital(lower(x))]} değerinin ${percent(n)} kadarı yenilenir`],
  [re("Regenerate N (Life|Mana|Runic Ward)"), (n, x) => `${n} ${WORDS[capital(lower(x))] ?? "Runik Koruma"} yenilenir`],
  [re("Recover N% of maximum (Life|Mana) on Kill"), (n, x) => `Öldürünce Maksimum ${WORDS[capital(lower(x))]} değerinin ${percent(n)} kadarını geri kazanırsın`],
  [re("(Gain|Lose|Grants) N (Life|Mana)"), (v, n, x) => `${n} ${WORDS[capital(lower(x))]} ${/lose/i.test(v) ? "kaybedersin" : "kazanırsın"}`],
  [re("N% (?:Surpassing )?chance to (.+)"), (n, x) => join(percent(n), CHANCES[lower(x)] && `şansla ${CHANCES[lower(x)]}`)],
  [re("N% (?:Surpassing )?Critical Damage Bonus"), (n) => `Kritik Hasar Bonusu ${percent(plus(n))}`],
  [re("N% Monster Elemental Resistances"), (n) => `Canavarların Element Dirençleri ${percent(plus(n))}`],
  [re("N% of (.+?) Damage taken Recouped as (Life|Mana|Energy Shield)"), (n, t, x) => join(DAMAGE[lower(t)] && `Alınan ${DAMAGE[lower(t)]} Hasarının`, `${percent(n)} kadarı ${noun(x) ?? WORDS[capital(lower(x))]} olarak telafi edilir`)],
  [re("N% of (.+?) Damage Converted to (.+?) Damage"), (n, a, b) => join(DAMAGE[lower(a)] && DAMAGE[lower(b)] && `${DAMAGE[lower(a)]} Hasarının`, `${percent(n)} kadarı ${DAMAGE[lower(b)]} Hasarına dönüşür`)],
  [re("Recover N% of (?:your )?maximum (Life|Mana) (when you Block|when a Charm is used|on Killing Blow)"), (n, x, w) => `${EVENTS[lower(w)]} Maksimum ${WORDS[capital(lower(x))]} değerinin ${percent(n)} kadarını geri kazanırsın`],
  [re("Recover N (Life|Mana) when you Block"), (n, x) => `Blokladığında ${n} ${WORDS[capital(lower(x))]} geri kazanırsın`],
  [re("Add N% of maximum Energy Shield to your (.+)"), (n, x) => noun(x) && `Maksimum Enerji Kalkanının ${percent(n)} kadarı ${noun(x)} değerine eklenir`],
  [re("(Minions Revive|Debuffs on you expire|Leech Life) N% (faster|slower)"), (a, n, w) => `${FASTER[lower(a)]} ${percent(n)} ${lower(w) === "faster" ? "hızlanır" : "yavaşlar"}`],
  [re("(Damaging Ailments|Ignites you inflict|Bleeding you inflict|Poisons you inflict) deals? damage N% (faster|slower)"), (x, n, w) => `${AILMENT[lower(x)]} hasarı ${percent(n)} ${lower(w) === "faster" ? "hızlanır" : "yavaşlar"}`],
  [re("Causes N% (increased|reduced) Stun Buildup"), (n, w) => `Sersemletme Birikimi ${percent(n)} ${lower(w) === "increased" ? "artar" : "azalır"}`],
  [re("Allies in your Presence Regenerate N (Life|Mana)"), (n, x) => `Varlık alanındaki müttefikler: ${n} ${WORDS[capital(lower(x))]} yenilenir`],
  [re("Your Hits treat (.+) as N% higher than actual value"), (x, n) => noun(x) && `Vuruşların ${noun(x)} değerini gerçekte olduğundan ${percent(n)} yüksek sayar`],
  [re("N% chance for (Charms|Flasks) you use to not consume Charges"), (n, x) => `Kullandığın ${/charm/i.test(x) ? "Tılsımların" : "Şişelerin"} Yük harcamama şansı ${percent(n)}`],
  [re("N% chance when you gain an? (?:(Power|Frenzy|Endurance) )?Charge to gain an additional (?:\\w+ )?Charge"), (n, x) => `${CHARGE[lower(x ?? "")]} kazandığında ${percent(n)} şansla bir tane daha kazanırsın`],
  [re("(?:Has )?N (Prefix|Suffix) Modifiers? allowed"), (n, x) => `İzin verilen ${/pre/i.test(x) ? "Ön Ek" : "Son Ek"} sayısı ${plus(n)}`],
  [/^Lasts ([\d.]+)(?: \(augmented\))? Seconds$/, (n) => `${n} saniye sürer`],
  [/^Consumes (\d+) of (\d+)(?: \(augmented\))? Charges on use$/, (n, max) => `Kullanınca ${max} Yükün ${n} tanesini harcar`],
  [/^Currently has (\d+) Charges$/, (n) => `Şu an ${n} Yükü var`],
  [/^Recovers? (.+?) (Life|Mana)(?: \(augmented\))? (?:over (.+?)(?: \(augmented\))? Seconds|when Used)$/i, (n, x, sec) => `${sec ? `${sec} saniyede` : "Kullanınca"} ${n} ${WORDS[x]} geri kazandırır`],
  [/^Unidentified \(Tier (\d+)\)$/, (n) => `Tanımlanmamış (Kademe ${n})`],
  [/^Limited to: (\d+)$/, (n) => `En fazla ${n} tane`],
  [/^Grants (Lesser|Moderate|Greater) (.+ Affinity)$/, (size, x) => `${({ Lesser: "Küçük", Moderate: "Orta", Greater: "Büyük" })[size]} ${x} verir`],
  [re("Allocates (.+)"), (x) => `Şu pasifi açar: ${x}`],
  [re("Legacy of (.+)"), (x) => `${x} mirası`],
  [re("N additional Projectiles"), (n) => `${n} ek Mermi`],
  [re("Fire(?:s)? N additional Projectiles"), (n) => `${n} Mermi daha fırlatır`],
];

const EVENTS: Record<string, string> = {
  "when you block": "Blokladığında", "when a charm is used": "Tılsım kullanıldığında", "on killing blow": "Öldürdüğünde",
};
const AILMENT: Record<string, string> = {
  "damaging ailments": "Hasar Veren Rahatsızlıkların", "ignites you inflict": "Verdiğin Tutuşturmaların",
  "bleeding you inflict": "Verdiğin Kanamanın", "poisons you inflict": "Verdiğin Zehirlerin",
};
const FASTER: Record<string, string> = {
  "minions revive": "Minyonların Dirilmesi", "debuffs on you expire": "Üzerindeki zayıflatmaların bitmesi", "leech life": "Can Emme",
};
const CHARGE: Record<string, string> = { "": "Yük", power: "Güç Yükü", frenzy: "Çılgınlık Yükü", endurance: "Dayanıklılık Yükü" };
const CHANCES: Record<string, string> = {
  "poison on hit": "vuruşta zehirler", "inflict bleeding": "kanama verir", "inflict bleeding on hit": "vuruşta kanama verir", "blind enemies on hit": "vuruşta düşmanı kör eder",
  "maim on hit": "vuruşta sakatlar", "gain onslaught on killing hits": "öldüren vuruşta Onslaught kazanırsın", "pierce a target": "bir hedefi deler",
  "fire an additional projectile": "bir Mermi daha fırlatır", "daze on hit": "vuruşta afallatır", "shock": "çarpar", "freeze": "dondurur", "ignite": "tutuşturur",
  "gain a power charge on critical hit": "kritik vuruşta Güç Yükü kazanırsın", "chain an additional time": "bir kez daha seker",
  "build an additional combo on hit": "vuruşta bir Kombo daha biriktirir", "aggravate bleeding on targets you hit": "vurduğun hedeflerdeki kanamayı ağırlaştırır",
  "hinder enemies on hit with spells": "Büyü vuruşlarında düşmanları yavaşlatır (Hinder)",
  "poison on hit against enemies that are not poisoned": "zehirli olmayan düşmanı vuruşta zehirler",
  "gain onslaught on killing blow with axes": "baltayla öldürünce Onslaught kazanırsın",
  "gain onslaught on kill": "öldürünce Onslaught kazanır",
  "inflict withered on hit": "vuruşta Soldurma uygular",
  "chain an additional time from terrain": "araziden bir kez daha seker",
  "activate a second time": "ikinci kez etkinleşir",
  "knock enemies back on hit": "vuruşta düşmanı geri iter",
  "echo": "yankılanır",
  "rearm": "yeniden kurulur",
  "extract an additional impale": "bir Saplama daha çıkarır",
  "create an additional fissure": "bir Yarık daha oluşturur",
  "gain arcane surge when you deal a critical hit": "kritik vurunca Arcane Surge kazanırsın",
  "avoid being stunned while channelling": "kanalize ederken sersemlemekten kurtulursun",
  "recover all life when you kill an enemy": "düşman öldürünce tüm Canını geri kazanırsın",
  "gain archon of undeath when you use a command skill": "Komut Yeteneği kullanınca Archon of Undeath kazanırsın",
  "gain a power charge when your shades die": "Gölgelerin ölünce Güç Yükü kazanırsın",
  "gain a random elemental infusion when you use a mana flask": "Mana Şişesi kullanınca rastgele bir Element Aşılaması kazanırsın",
  "intimidate on hit": "vuruşta yıldırır",
  "repeat an additional time": "bir kez daha tekrarlanır",
  "chain": "seker",
  "not consume glory": "Şan harcamaz",
  "immediately overgrow": "hemen aşırı büyür",
  "consume half as much energy": "yarısı kadar Enerji harcar",
  "detonate a second time": "ikinci kez patlar",
  "fire two additional projectiles while moving": "hareket halinde iki Mermi daha fırlatır",
  "be echoed": "yankılanır",
  "cause an additional aftershock": "bir Artçı Sarsıntı daha yaratır",
  "ignore enemy armour": "düşman Zırhını yok sayar",
  "double number of projectiles fired": "fırlatılan Mermi sayısını ikiye katlar",
};

function extra(n: string, from: string | undefined, type: string): string | undefined {
  const target = AS_EXTRA[lower(type)];
  const source = from ? `${DAMAGE[lower(from.trim())]} Hasarın` : "Hasarın";
  return target && `${source} ${percent(n)} kadarı ek ${target} Hasarı olarak kazanılır`;
}

const join = (a: string | undefined, b: string | undefined) => (a && b ? `${a} ${b}` : undefined);

/** Tek özelliği çevirir; emin olunmayan cümle için boş döner ve İngilizcesi gösterilir. */
export function translateStat(input: string, depth = 0): string | undefined {
  const text = plain(input.trim());
  if (!text || depth > 4) return;

  const numbers: string[] = [];
  const key = lower(text.replace(new RegExp(N, "g"), (all) => (numbers.push(all), "#")));
  const sentence = sentences.get(key) ?? sentences.get(lower(text));
  if (sentence) return sentence.replace(/#/g, () => numbers.shift() ?? "#");

  const gem = gemLine(text);
  if (gem) return gem;

  const radius = /^(Small|Notable) Passive Skills in Radius also grant (.+)$/i.exec(text);
  if (radius) {
    return join(`Yarıçaptaki ${/small/i.test(radius[1]) ? "Küçük" : "Önemli"} Pasifler ayrıca verir:`, translateStat(radius[2], depth + 1));
  }
  if (/^Bonded: /i.test(text)) return join("Bağlı:", translateStat(text.slice(8), depth + 1));

  const most = /^(.+?),? up to (?:a maximum of )?(\d+)(%?)$/i.exec(text);
  if (most) return join(translateStat(most[1], depth + 1), `(en fazla ${most[3]}${most[2]})`);

  for (const [pattern, make] of RULES) {
    const m = pattern.exec(text);
    const result = m && make(...m.slice(1));
    if (result) return result;
  }

  for (const [rest, condition] of splitCondition(text)) {
    const result = translateStat(rest, depth + 1);
    if (result) return `${condition} ${result.replace(/^(Canın|Manan|Yakın)/, (w) => w.toLocaleLowerCase("tr"))}`;
  }

  const subject = /^(.+?) (deal|deals|have|has|take|takes|gain|also grant|cause|causes|Revive|expire|fire) (.+)$/i.exec(text);
  if (subject) {
    const who = SUBJECTS[lower(subject[1])] ?? skillSubject(subject[1]);
    const what = who && translateStat(subject[3].replace(/^(a|an) /, ""), depth + 1);
    if (what) return `${who}: ${/^takes?$/i.test(subject[2]) ? "Alınan " : ""}${what}`;
  }
}

function skillSubject(text: string): string | undefined {
  const kind = /^(.+) skills$/i.exec(text)?.[1];
  const name = kind && SKILLS[lower(kind)];
  return name ? `${name} Yetenekleri` : undefined;
}

/** Bütün olarak çevrilemeyen özellik satır satır denenir; çevirisi olmayan satır İngilizce kalır. */
export const toTurkish = (english: string): string =>
  translateStat(english.replace(/\n/g, " ")) ?? translateStat(english) ?? english.split("\n").map((l) => translateLine(l).text).join("\n");

/** Oyunun metinlere koyduğu görünmez karakterler: "Quantity of \u200BExpedition Logbooks" */
export const visible = (text: string) => text.replace(/[\u200B-\u200D\u2060\uFEFF\u00AD]/g, "");

/** Oyunun satır sonuna eklediği, oyuncuya bir şey anlatmayan işaretleri atar. */
export const plain = (line: string) => visible(line).replace(/ — Unscalable Value$/, "").replaceAll("(...)", "");

const words = (text: string) =>
  text.replace(/[A-Za-z]+(?: [A-Za-z]+)*/g, (part) => WORDS[part] ?? part.split(" ").map((w) => WORDS[w] ?? w).join(" "));

/** Oyundan kopyalanan bir satırı çevirir. */
export function translateLine(input: string): TranslatedLine {
  const source = plain(input);
  const done = (text: string | undefined, kind: LineKind): TranslatedLine =>
    (text === undefined ? { source, text: source, translated: false } : { source, text, translated: true, kind });

  const description = descriptions.get(flat(source));
  if (description) return done(description, "text");

  const suffix = / \((rune|added rune|implicit|enchant|crafted|fractured|desecrated)\)$/.exec(source)?.[0] ?? "";
  const line = source.slice(0, source.length - suffix.length);
  if (HEADINGS[line]) return done(HEADINGS[line], "heading");
  if (WORDS[line]) return done(WORDS[line], "tags");

  const level = /^([+-]?\d+) Levels? from (.+?)( \(augmented\))?$/.exec(line);
  if (level) return done(`${LEVEL_SOURCES[level[2]] ?? `Kaynak ${level[2]}:`} ${level[1]} Seviye${level[3] ? " (güçlendirilmiş)" : ""}`, "sub");

  const [, label, value] = /^([A-Z][A-Za-z ]+): (.*)$/.exec(line) ?? [];
  // "Armour: (27-42)% increased …" zırh değeri değil, essence'in zırha vereceği özelliktir.
  const forSlot = label && / /.test(value) ? itemText(line, translateStat) : undefined;
  if (forSlot) return done(forSlot, "stat");
  if (label && LABELS[label]) return done(`${LABELS[label]}: ${/^(Grants Skill|Note)$/.test(label) ? value.replace(/^Level /, "Seviye ").replace("(Max Level ", "(Maks. Seviye ") : value.split(", ").map((v) => WORDS[v] ?? words(v)).join(", ")}`, "prop");

  const tags = line.split(", ");
  if ((tags.length > 1 || TAGS[lower(line)]) && tags.every((t) => TAGS[lower(t)] || SKILLS[lower(t)] || NOUNS[lower(t)])) {
    return done(tags.map((t) => TAGS[lower(t)] ?? SKILLS[lower(t)] ?? NOUNS[lower(t)]).join(", "), "tags");
  }
  // Yetenek adı başlıkları bilerek İngilizce kalır; rehberler ve trade sitesi İngilizce.
  const stat = translateStat(line) ?? itemText(line, translateStat);
  return stat === undefined && NAME.test(line) ? done(line, "name") : done(stat, HINT.test(line) ? "hint" : "stat");
}
const HINT = /^(Place |Right click|Skills can be managed|Socket )/i;
const NAME = /^[A-Z][\w'-]*(?: (?:of|the|on|and|to|from|over|for|[A-Z][\w'-]*))*(?: \([A-Z][\w' ]*\))?$/;

/** Oyun bazı gem ve item cümlelerini birkaç satıra böler; önce en uzun birleşim aranır. */
export function translateLines(input: string[]): TranslatedLine[] {
  const lines = input.map(plain);
  const out: TranslatedLine[] = [];
  for (let at = 0; at < lines.length;) {
    let size = Math.min(6, lines.length - at), text: string | undefined;
    for (; size > 1 && !text; size--) {
      const joined = lines.slice(at, at + size).join(" ");
      text = gemLine(joined) ?? joinedText(joined);
    }
    if (text) out.push({ source: lines.slice(at, at + ++size).join(" "), text, translated: true, kind: "stat" });
    else out.push(translateLine(lines[at]));
    at += size;
  }
  return out;
}

/** OCR'ın karıştırdığı harfler birleştirilir, noktalama atılır. */
export const shape = (s: string) => s.toLowerCase().replace(/[ıl1|!]/g, "i").replace(/0/g, "o").replace(/[^a-z]/g, "");

/** İki yazı arasındaki harf hatası sayısı; `limit` aşılınca hesap bırakılır. */
export function distance(a: string, b: string, limit: number): number {
  limit = Math.floor(limit);
  const over = limit + 1, width = b.length;
  if (Math.abs(a.length - width) > limit) return over;
  let row = new Uint16Array(width + 1), next = new Uint16Array(width + 1);
  for (let j = 0; j <= width; j++) row[j] = j;
  for (let i = 1; i <= a.length; i++) {
    // Köşegenden `limit` kadar uzaktaki hücreler sonucu değiştiremez.
    const from = Math.max(1, i - limit), to = Math.min(width, i + limit), code = a.charCodeAt(i - 1);
    next[from - 1] = from === 1 ? i : over;
    let least = next[from - 1];
    for (let j = from; j <= to; j++) {
      const up = j === i + limit ? over : row[j];
      const cost = Math.min(row[j - 1] + (code === b.charCodeAt(j - 1) ? 0 : 1), up + 1, next[j - 1] + 1);
      next[j] = cost;
      if (cost < least) least = cost;
    }
    if (least > limit) return over;
    [row, next] = [next, row];
  }
  return Math.min(row[width], over);
}

const statShape = (s: string) => s.toLowerCase().replace(NUMBER, "#").replace(/[ıl|!]/g, "i").replace(/[^a-z#%]/g, "");
let nearby: Array<[shape: string, make: (numbers: string[]) => string | undefined]> | undefined;

/** Ekrandan okunan, harf hatası içerebilen istatistik satırını çevirir. */
export function nearestLine(source: string): TranslatedLine | undefined {
  const done = (reading: string, text: string): TranslatedLine => ({ source: reading, text, translated: true, kind: HINT.test(source) ? "hint" : "stat" });
  // "30%" küçük yazıda "3096" ya da "300/0" okunabiliyor.
  const readings = [source, source.replace(/(\d)(?:96|0\/0|O\/O)(?=\s|$)/gi, "$1%")];
  for (const text of readings) {
    const exact = translateStat(text);
    if (exact) return done(text, exact);
  }
  nearby ??= [
    ...[...gemLines].map(([key, line]): [string, (n: string[]) => string | undefined] => [statShape(key), (n) => fill(line, n)]),
    ...[...sentences].map(([key, line]): [string, (n: string[]) => string | undefined] => [statShape(key), (n) => { let i = 0; return line.replace(/#/g, () => n[i++] ?? "#"); }]),
  ];
  let best: { errors: number; reading: string; text: string } | undefined;
  for (const text of new Set(readings)) {
    // Çoğul ekleri sözlük anahtarlarında atılmıştır.
    const read = statShape(text.toLowerCase().replace(/\b([a-z]{3,}?)s+\b/g, "$1")), numbers = text.match(NUMBER) ?? [];
    for (const [key, make] of nearby) {
      if ((key.match(/#/g)?.length ?? 0) !== numbers.length || (key.match(/%/g)?.length ?? 0) !== (read.match(/%/g)?.length ?? 0)) continue;
      const limit = Math.floor(key.length * 0.08);
      const errors = distance(key, read, Math.min(limit, best ? best.errors - 1 : limit));
      if (errors > limit || (best && errors >= best.errors)) continue;
      const made = make(numbers);
      if (made) best = { errors, reading: text, text: made };
    }
  }
  return best && done(best.reading, best.text);
}
