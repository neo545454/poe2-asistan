import { translateStat } from "./turkish";

/** Elle çevrilen cümleler (İngilizce → Türkçe) */
let sentences: Record<string, string> = {};
export const addPatchLines = (list: Record<string, string>) => { sentences = list; };

const NUMERIC = /^(?:both |all )?[+-]?\d[\d.,%+\-– x/to]*(?:seconds?|metres?|m)?$/i;
const units = (text: string) => text.replace(/^both /i, "ikisi de ").replace(/^all /i, "hepsi ").replace(/ to /g, " – ").replace(/(\d[\d.,–-]*)%/g, "%$1").replace(/ ?seconds?$/i, " saniye").replace(/ ?(?:metres?|m)$/i, " metre");

function stat(text: string): string | undefined {
  const own = text.trim().replace(/^["“]|[."”]+$/g, "");
  if (NUMERIC.test(own)) return units(own);
  // Özellik çeviricisi "12-14%" yazımını tanımaz: aralığın yerine geçici tek sayı konur, çeviriden sonra geri yazılır.
  const ranges: string[] = [];
  const single = own.replace(/(\d+(?:\.\d+)?)%?(?:-|–| to )(\d+(?:\.\d+)?)(?=%| |$)/g, (_, low, high) => String(7700 + ranges.push(`${low}-${high}`)))
    .replace(/(\d)% (Increased|Reduced|More|Less)\b/g, (_, n, w: string) => `${n}% ${w.toLowerCase()}`);
  // Küçük harfle başlayan özellikler oyunda büyük harfle yazılır.
  const found = [own, single, single[0]?.toUpperCase() + single.slice(1)].map((t) => translateStat(t)).find(Boolean);
  return found?.replace(/\b77\d\d\b/g, (n) => ranges[Number(n) - 7701] ?? n);
}

/** Virgül ve "and" ile sıralanan özellikler; her parça tek başına çevrilebilmelidir. */
function list(text: string): string | undefined {
  const m = /^(.*?) \((?:previously|formerly|from|up from|down from|was) ((?:[^()]|\([^()]*\))*)\)(.*)$/.exec(text);
  if (m) {
    const now = list(m[1]), old = list(m[2]), rest = m[3].replace(/^,? ?(?:and |now )?/, "");
    if (!now || !old) return;
    const next = rest ? list(rest) : "";
    return next === undefined ? undefined : `${now} (önceden ${old})${next && `, ${next}`}`;
  }
  const whole = stat(text);
  if (whole) return whole;
  for (const cut of text.matchAll(/,? and |, /g)) {
    const first = stat(text.slice(0, cut.index)), rest = first && list(text.slice(cut.index + cut[0].length));
    if (first && rest) return `${first}, ${rest}`;
  }
}

const KINDS: Array<[RegExp, string]> = [
  [/ Ascendancy (?:Passive(?: Skill)?|Skill|Notable)$/i, " (Ascendancy pasifi)"], [/ Notable(?: Passive(?: Skill)?)?$/i, " (önemli pasif)"], [/ Keystone(?: Passive(?: Skill)?)?$/i, " (keystone)"],
  [/ Modifier on (Rings|Amulets|Belts|Gloves|Boots|Helmets|Quivers)$/i, ""], [/ Skill$/i, " (yetenek)"], [/ Support$/, " Support"],
];
const PLACES: Record<string, string> = { rings: "yüzük", amulets: "kolye", belts: "kemer", gloves: "eldiven", boots: "çizme", helmets: "kask", quivers: "sadak" };
function subject(text: string): string {
  const place = / Modifier on (\w+)$/i.exec(text)?.[1].toLowerCase();
  let name = text.replace(/^The (?=")|^The (?=.* (?:Modifier|Notable|Keystone|Ascendancy|Skill)\b)/i, "").replace(/"/g, "");
  for (const [pattern, turkish] of KINDS) if (pattern.test(name)) { name = name.replace(pattern, turkish); break; }
  return place ? `${name} (${PLACES[place] ?? place} özelliği)` : name;
}

/** "Has been re-enabled. It" gibi cümle parçaları özne değildir; satır yarı İngilizce kalmasın. */
const isName = (text: string) => !/[.;] |^(?:Now|Has|In|It|This|These|When|If)\b|\b(?:now|no longer|has|have|been|is|are|granted|which|that|it|their|quality)\b/.test(text);

const EXISTING = /^\(?(?:(?:all )?existing (?:items?|versions?)|these changes|this change|a divine orb can)\b[^.]*\.?\)?\.?$/i;
/** "Existing items can be updated with a Divine Orb" ve benzerleri */
function existing(text: string): string | undefined {
  if (!EXISTING.test(text) || /\bbut\b|cannot|new skill/i.test(text)) return;
  if (/(?:un|not be |not )affect/i.test(text)) return "Eldeki item'lar değişmez.";
  if (/divine orb/i.test(text)) return /worse|slower/i.test(text) ? "Eldeki item'lar Divine Orb ile yeni (daha kötü) değerleri alabilir." : "Eldeki item'lar Divine Orb ile yeni değerleri alabilir.";
  if (/affects? existing|are affected|will be (?:updated|affected)/i.test(text)) return "Eldeki item'lar da değişir.";
}

function sentence(text: string): string | undefined {
  const own = text.trim();
  if (sentences[own]) return sentences[own];
  const kept = existing(own);
  if (kept) return kept;
  const unique = /^(Reworked|Rebalanced|New) Unique item: (.+?)\.?$/i.exec(own);
  if (unique) return `${{ reworked: "Yeniden tasarlanan", rebalanced: "Yeniden dengelenen", new: "Yeni" }[unique[1].toLowerCase()]} unique: ${unique[2]}`;
  // "New Mace Skill: Molten Forge.", "New Lineage Support: Sin's Lament."
  const added = /^New (?:(\w+(?: Persistent)?) )?(Skill|Support|Ascendancy): (?:The )?([^.]+)\.?$/.exec(own);
  if (added) {
    const kind = { Skill: "yetenek", Support: "support", Ascendancy: "Ascendancy" }[added[2] as "Skill" | "Support" | "Ascendancy"];
    return `Yeni ${added[1] ? `${added[1]} ` : ""}${kind}: ${added[3]}`;
  }
  const reduced = /^(.+?) (reduced|increased) by (approximately |roughly |around |~)?(\d+)%\.?$/i.exec(own);
  if (reduced && !/[,.]/.test(reduced[1]) && !/ (?:has|have|is|are|been)\b/.test(reduced[1])) return `${reduced[1]}: ${reduced[3] ? "yaklaşık " : ""}%${reduced[4]} ${reduced[2].toLowerCase() === "reduced" ? "azaldı" : "arttı"}`;
  // Sondaki "existing items can be updated" bölümü ayrı cümledir.
  const tail = /^(.*?),? (?:and )?((?:existing|these changes|this change) .*divine orb.*|these changes do not affect existing items\.?)$/i.exec(own);
  if (tail) {
    const first = sentence(tail[1]), rest = existing(tail[2]);
    return first && rest && `${first.replace(/\.$/, "")}. ${rest}`;
  }
  // "The base duration of Ignite is now 5 seconds (previously 4 seconds)": değer adı çevrilebiliyorsa
  const value = /^(?:The )?(.+?) (?:is|are) now ([^()]+?) \((?:previously|from|formerly) ([^()]+)\)\.?$/i.exec(own);
  if (value) {
    const [name, to, old] = [translateStat(value[1]), stat(value[2]), stat(value[3])];
    if (name && to && old) return `${name}: artık ${to} (önceden ${old})`;
  }
  const lost = /^(?:(.{2,70}?):? )?(?:It )?(?:also )?no longer (?:grants?|has|have|provides?|gives?) (.+?)\.?$/i.exec(own);
  if (lost) {
    const what = list(lost[2]);
    if (what && (!lost[1] || isName(lost[1]))) return `${lost[1] ? `${subject(lost[1])}: ` : ""}Artık yok: ${what}`;
  }
  const now = /^(?:(.{2,90}?)(?::| Skill| skill)? )?(?:(?:It|They) )?(?:additionally |also |In addition it )*now (?:also |additionally |instead )*(?:grants?|has|have|provides?|gives?|deals?|causes?|gains?) (?:a |an )?(.+?)\.?$/i.exec(own);
  if (now) {
    const what = list(now[2]);
    const who = now[1] && !/^(?:it|they|in addition(?: it)?|also)$/i.test(now[1]) ? now[1] : "";
    if (what && (!who || isName(who))) return `${who ? `${subject(who)}: ` : ""}Artık ${what}`;
  }
}

/** Patch notu satırının Türkçesi. Cümlelerden biri bile çevrilemezse boş döner; yarısı İngilizce satır gösterilmez. */
export function patchTurkish(text: string): string | undefined {
  if (sentences[text]) return sentences[text];
  const fresh = /^\((NEW|UPDATED|EDITED)\) /i.exec(text);
  if (fresh) {
    const rest = patchTurkish(text.slice(fresh[0].length));
    return rest && `(${fresh[1].toUpperCase() === "NEW" ? "YENİ" : "GÜNCELLENDİ"}) ${rest}`;
  }
  if (text.includes(" › ")) {
    // Sınıf adları İngilizce kalır: "Ascendancy değişiklikleri › Assassin"
    const parts = text.split(" › "), turkish = parts.map(patchTurkish);
    return turkish.some(Boolean) ? parts.map((p, i) => turkish[i] ?? p).join(" › ") : undefined;
  }
  const whole = sentence(text);
  if (whole) return whole;
  const parts = text.split(/(?<=[a-z)"\d%]\.) (?=[A-Z(])/);
  if (parts.length < 2) return;
  const found = parts.map(sentence);
  return found.every(Boolean) ? found.map((s) => s!.replace(/\.?$/, ".")).join(" ") : undefined;
}
