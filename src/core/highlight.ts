export type Part = string | [className: string, text: string];
type Rules = Array<[className: string, pattern: string]>;

const NUM: Rules[number] = ["num", String.raw`[+-]?%?[+-]?\d[\d.,]*(?:\([\d.,\s–-]+\))?(?: ?[–-] ?\d[\d.,]*(?:\([\d.,\s–-]+\))?)?%?`];
// Oyun terimleri iki dilde de büyük harfle başlar; yalnızca onlar renklenir.
const TR: Rules = [
  NUM,
  ["fire", String.raw`(?:Ateş|Tutuş\p{L}*|Yanıcılık)(?: [Hh]asar\p{L}*| Direnc\p{L}*)?`],
  ["cold", String.raw`(?:Soğuk|Üşü\p{L}*|Don(?:ma|dur|muş)\p{L}*)(?: [Hh]asar\p{L}*| Direnc\p{L}*)?`],
  ["lightning", String.raw`(?:Yıldırım|Çarpıl\p{L}*)(?: [Hh]asar\p{L}*| Direnc\p{L}*)?`],
  ["chaos", String.raw`(?:Kaos|Nekrotik|Zeh(?:ir|r)\p{L}*|Soldur\p{L}*)(?: [Hh]asar\p{L}*| Direnc\p{L}*| Zeh\p{L}*)?`],
  ["physical", String.raw`(?:Fiziksel|Kanama\p{L}*)(?: [Hh]asar\p{L}*)?`],
  ["life", String.raw`Can(?:ı|ın|ını|ının|a|dan)?`],
  ["mana", String.raw`(?:Mana(?:n|nın|yı|sı|dan)?|Enerji Kalkan\p{L}*)`],
  ["key", String.raw`(?:Kritik \p{L}+(?: (?:Bonusu|Şansı))?|Element \p{L}+|Hasar\p{L}*|(?:Güç|Çılgınlık|Dayanıklılık) Yük\p{L}*|(?:Saldırı|Büyü Yapma|Yetenek|Hareket) Hız\p{L}*|Etki Alan\p{L}*|(?:Ağır )?Sersemle\p{L}*)`],
];
const TAIL = "(?: Damage| Resistances?)?";
const EN: Rules = [
  NUM,
  ["fire", String.raw`(?:Fire(?! (?:an?|the|additional|\d+|[Pp]rojectiles?|[Aa]rrows?|[Bb]olts?)(?!\p{L}))|Ignit\w*|Flammability)${TAIL}`],
  ["cold", String.raw`(?:Cold|Chill\w*|Fr(?:eez|oz)\w*)${TAIL}`],
  ["lightning", String.raw`(?:Lightning|Shock\w*|Electrocut\w*)${TAIL}`],
  ["chaos", String.raw`(?:Chaos|Necrotic|Poison\w*|Wither\w*)${TAIL}`],
  ["physical", String.raw`(?:Physical|Bleed\w*)${TAIL}`],
  ["life", "Life"],
  ["mana", "(?:Mana|Energy Shield)"],
  ["key", String.raw`(?:Critical (?:Hits?|Damage|Chance)(?: (?:Chance|Bonus))?|Elemental \w+|Damage|(?:Power|Frenzy|Endurance) Charges?|(?:Attack|Cast|Skill|Movement) Speed|Area of Effect|(?:Heavy )?Stun\w*)`],
];
const compile = (rules: Rules) => ({
  rules, pattern: new RegExp(rules.map(([, p], i) => String.raw`(?<g${i}>(?<![\p{L}\d])${p}(?!\p{L}))`).join("|"), "gu"),
});
const TABLES = { tr: compile(TR), en: compile(EN) };

/** Metni, sayılar, hasar türleri ve önemli terimler ayrı duracak şekilde böler. */
export function highlightParts(text: string, language: "tr" | "en"): Part[] {
  const { rules, pattern } = TABLES[language];
  const out: Part[] = [];
  let end = 0;
  for (const match of text.matchAll(pattern)) {
    if (match.index > end) out.push(text.slice(end, match.index));
    out.push([rules[rules.findIndex((_, i) => match.groups![`g${i}`] !== undefined)][0], match[0]]);
    end = match.index + match[0].length;
  }
  if (end < text.length) out.push(text.slice(end));
  return out;
}
