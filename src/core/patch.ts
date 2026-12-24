/** Patch notlarını (PoE2 wiki metni) okur; değişiklikleri güçlendirme ve zayıflatma diye ayırır. */
export type ChangeKind = "buff" | "nerf" | "mixed" | "new" | "fix" | "other";
/** `before` boşsa `after` değişimin kendisidir: "−33%" */
export interface Delta { label?: string; before: string; after: string }
export interface Change {
  kind: ChangeKind;
  /** Değişen gem, unique veya pasif */
  subject?: string;
  text: string;
  /** Üst maddenin metni: "The mana costs of various Crossbow skills have been reduced:" */
  context?: string;
  deltas: Delta[];
}
export interface PatchSection { title: string; changes: Change[] }
export interface Patch { version: string; date?: Date; sections: PatchSection[] }

const LINK = /\[\[(?:[^\]|]*\|)?([^\]]*)\]\]/g;

/** Wiki işaretlerini kaldırır; bağlantı verilen adları ayrıca toplar. */
function clean(source: string): { text: string; names: string[] } {
  const names: string[] = [];
  let text = source.replace(/<ref[^>]*\/>|<ref[^>]*>.*?<\/ref>/g, "").replace(/<[^>]+>/g, "");
  for (let i = 0; i < 4 && text.includes("{{"); i++) {
    text = text.replace(/\{\{([^{}]*)\}\}/g, (_, body: string) => {
      const [name, ...parts] = body.split("|").map((p) => p.trim());
      if (/^blockquote|^version$|^reflist/i.test(name)) return "";
      const positional = parts.filter((p) => !/^\w+\s*=/.test(p));
      const value = /^sic$/i.test(name) ? positional[0] : positional.at(-1) ?? parts[0]?.replace(/^\w+\s*=\s*/, "");
      if (value && !/^(c|sic|cite web)$/i.test(name)) names.push(value);
      return value ?? "";
    });
  }
  text = text.replace(LINK, (_, label: string) => (names.push(label), label)).replace(/'{2,}/g, "").replace(/&nbsp;/g, " ").replace(/’/g, "'").replace(/\s+/g, " ").trim();
  return { text, names };
}

const NUMBER = /\(?[+~-]?\d[\d,.]*%?(?:\s?(?:-|–|to)\s?[+-]?\d[\d,.]*%?)?\)?%?/g;
const LEVELS = /\b(?:at|from|between|by)?\s?(?:gem )?levels? \d+(?:\s?(?:-|–|to|and)\s?\d+)?\+?/gi;

interface Amount { text: string; low: number; value: number; percent: boolean }
function numbers(text: string): Amount[] {
  return [...text.replace(LEVELS, "").matchAll(NUMBER)].map(([raw]) => {
    const shown = raw.replace(/[()]/g, "").replace(/[.,]$/, "");
    // Aralıkta son değer (en yüksek seviye) karşılaştırılır; o aynıysa ilk değere bakılır.
    const values = shown.replace(/,(?=\d{3})/g, "").match(/(?:^[+-])?\d+(?:\.\d+)?/g)?.map(Number) ?? [];
    return { text: shown, low: values[0], value: values.at(-1) ?? NaN, percent: raw.includes("%") };
  }).filter((n) => !Number.isNaN(n.value));
}

const LESS = /\b(less|reduced|fewer|slower|decreased|(?<!damage )reduction)\b/i;
/** Artması oyuncunun aleyhine olan değerler */
const BAD = /\b(costs?|cooldowns?|penalty|penalties|damage taken(?! from| as)|slows? on you|effect of slows|delay|(?:attack|cast|use|reload|channel(?:ling)?|recovery|activation) times?|time (?:between|before|after|until|to)|reservation|reserves?|requires?|requirements?|disintegrates?|energy required|consumes? \d+ heat|downside|once every|self-damage)\b/i;
const GOOD = /damage taken recouped|cooldown recovery|cost efficiency|reservation efficiency|cooldown (?:count|charges?)|cooldown uses?|added cooldown use|requires? no/gi;

const isBad = (text: string) => BAD.test(text.replace(GOOD, ""));

const LABELS: Array<[RegExp, string]> = [
  [/attacks? per second/i, "Saldırı hızı"], [/mana cost|cost multiplier/i, "Mana maliyeti"], [/cost/i, "Maliyet"], [/cooldown recovery/i, "Bekleme süresi hızı"], [/cooldown/i, "Bekleme süresi"], [/movement speed penalty/i, "Hareket yavaşlaması"], [/movement speed/i, "Hareket hızı"],
  [/attack speed/i, "Saldırı hızı"], [/cast speed/i, "Büyü hızı"], [/attack time/i, "Saldırı süresi"], [/cast time/i, "Kullanma süresi"], [/critical damage bonus/i, "Kritik hasar bonusu"], [/critical hit chance|critical chance/i, "Kritik şansı"],
  [/stun buildup/i, "Sersemletme birikimi"], [/freeze buildup/i, "Dondurma birikimi"], [/ignite magnitude/i, "Tutuşturma gücü"], [/shock magnitude/i, "Şok gücü"], [/flammability/i, "Yanıcılık"], [/poison/i, "Zehir"], [/bleed/i, "Kanama"],
  [/energy shield/i, "Enerji Kalkanı"], [/maximum mana/i, "Maksimum mana"], [/mana/i, "Mana"], [/evasion/i, "Kaçınma"], [/armour/i, "Zırh"], [/resistance/i, "Direnç"], [/projectile/i, "Mermi"], [/\btraps?\b/i, "Tuzak"], [/totem/i, "Totem"], [/minion/i, "Minyon"],
  [/radius|area of effect/i, "Alan"], [/duration|(?<!per )seconds?\b/i, "Süre"], [/limit|maximum number/i, "Sınır"], [/chance/i, "Şans"], [/damage/i, "Hasar"], [/\blife\b/i, "Can"], [/spirit/i, "Ruh"], [/quality/i, "Kalite"], [/^\S+ (?:to )?levels?\b/i, "Seviye"],
];
/** Sayıya en yakın bilinen kelime; sayıdan sonra yoksa öncesine bakılır. */
function label(after: string, before: string): string | undefined {
  const first = (text: string, last: boolean) => {
    const found = LABELS.map(([p, name]) => ({ name, at: text.search(p) })).filter((l) => l.at >= 0);
    return found.reduce<(typeof found)[number] | undefined>((best, l) => (!best || (last ? l.at > best.at : l.at < best.at) ? l : best), undefined)?.name;
  };
  return first(after.split(/[,;]|\.(?!\d)| and /)[0], false) ?? first(before, true);
}

function evaluate(text: string, context: string, names: string[]): { signs: number[]; deltas: Delta[] } {
  // "Armour Piercing Rounds" adındaki "Armour", değişen değer sanılmasın.
  const nameless = (part: string) => names.reduce((rest, name) => rest.replaceAll(name, ""), part);
  const signs: number[] = [], deltas: Delta[] = [];
  let at = 0;
  for (const m of text.matchAll(/\(\s*(?:previously|formerly|from|was|up from|down from|instead of)\b\s*([^)]*(?:\([^)]*\)[^)]*)*)\)|,? (?:previously|(?:up|down) from) ([^,.;(]*\d%?)/gi)) {
    const part = text.slice(at, m.index);
    at = m.index + m[0].length;
    const old = numbers(m[1] ?? m[2])[0];
    const found = numbers(part);
    // "10-12% ... over 4 seconds (from 6-10%)": birimi aynı olan sayı alınır.
    const now = found.findLast((n) => n.percent === old?.percent) ?? found.at(-1);
    if (!old || !now || /milestone/i.test(m[0]) || (old.value === now.value && old.low === now.low)) continue;
    const start = Math.max(0, part.lastIndexOf(now.text));
    const near = part.slice(start);
    const phrase = `${part} ${m[1] ?? m[2]}`;
    const enemy = /\b(?:enem(?:y|ies)|exposure)\b[^.]*\bresistances?\b|\bregeneration\b.*\benemies\b/i.test(part) ? -1 : 1;
    const sign = Math.sign(now.value - old.value || now.low - old.low) * enemy * (LESS.test(`${near} ${m[1] ?? m[2]}`) ? -1 : 1) * (isBad(phrase) ? -1 : 1);
    const name = label(near, nameless(part.slice(0, start)));
    // "(previously 40% more magnitude of Bleeding)": eskisi başka bir özellikse sayılar karşılaştırılamaz.
    const before = (m[1] ?? m[2]).replace(old.text, "");
    if ((before.match(/[a-z]{3,}/gi) ?? []).length >= 2 && label(before, "") !== name) {
      signs.push(1, -1);
      continue;
    }
    signs.push(sign);
    deltas.push({ label: name, before: old.text, after: now.text });
  }
  const relieved = /\bno longer (?:has|have|deals?|grants?|causes?|applies|apply)\b[^.,(]*/i.exec(text)?.[0];
  if (relieved && (isBad(relieved) || LESS.test(relieved))) signs.push(1);
  if (signs.length) return { signs, deltas };

  const all = `${context} ${text}`;
  const total = /\bdeals? ~?(\d+)% (more|less)\b[^.]*\bdamage\b[^.]*\bat all (?:gem )?levels/i.exec(text);
  if (total) {
    const more = total[2].toLowerCase() === "more";
    return { signs: [more ? 1 : -1], deltas: [{ label: "Hasar", before: "", after: `${more ? "+" : "−"}${total[1]}%` }] };
  }
  const up = /\b(?:increased the|raised the|improved the|doubled the|(?:has|have|is|are) (?:now |been )*(?:increased|raised|doubled|improved)\b|increased by)/i.test(all);
  const down = /\b(?:reduced the|lowered the|decreased the|halved the|shortened the|(?:has|have|is|are) (?:now |been )*(?:reduced|lowered|decreased|halved|shortened)\b|reduced by|lowered by)/i.test(all);
  const by = /\b(increased|reduced|lowered) by (?:approximately |roughly |around |~)?(\d+)%/i.exec(text);
  if (by) deltas.push({ label: label(nameless(context), nameless(text.slice(0, by.index))), before: "", after: `${/increased/i.test(by[1]) ? "+" : "−"}${by[2]}%` });
  if (up !== down) return { signs: [(up ? 1 : -1) * (isBad(all) ? -1 : 1)], deltas };
  return { signs, deltas };
}

/** Oyuncunun gücünü değiştiren bölümler. Canavar, görev ve arayüz notları güçlendirme sayılmaz. */
const POWER = /skill|support|passive|ascendanc|player|unique|item|class/i;
const NOT_POWER = /bug fix|monster|quest|interface|microtransaction|new |updates? for|updated patch|league|endgame/i;
const MONSTER = /\b(monsters?|boss(?:es)?|champions?|troops?|units?|army)\b/i;

function classify(text: string, context: string, names: string[], path: string, known: Set<string>): Pick<Change, "kind" | "deltas"> {
  const none = { deltas: [] };
  if (/^fixed\b/i.test(text)) return { kind: "fix", ...none };
  if (/^(new\b|added\b|enabled the unique)/i.test(text) || /^(new|added)\b/i.test(context)) return { kind: "new", ...none };
  const power = !NOT_POWER.test(path) && !MONSTER.test(text) && (POWER.test(path) || names.some((n) => known.has(n.toLowerCase())));
  if (!power) return { kind: "other", ...none };
  const { signs, deltas } = evaluate(text, context, names);
  if (!signs.length) return { kind: "other", deltas };
  const good = signs.some((s) => s > 0), bad = signs.some((s) => s < 0);
  return { kind: good && bad ? "mixed" : good ? "buff" : "nerf", deltas };
}

/** Cümlenin başındaki ad: 'The "Firestarter" notable', "Cyclone now deals", "The Bitter Modifier on Rings now" */
const leading = (text: string) =>
  /^(?:The )?"([^"]{3,40})"/.exec(text)?.[1]
  ?? /^(?:The )?((?:Weapon Mastery: )?[A-Z][\w'-]+(?: (?:[A-Z][\w'-]*|of|the|and|to|from|am|in|with|on))*?)(?:'s [A-Z]?[a-z ]+)? (?:Notable|notable|Keystone|Modifier|Support|now|no longer|has|have|is|are|deals?)\b/.exec(text)?.[1];

/** `known`: oyundaki gem adları (küçük harf). Genel bölümlerde yalnızca bir gem'den söz eden satır güç değişikliği sayılır. */
export function parsePatch(title: string, source: string, known: Set<string>): Patch {
  const date = /patchdate\s*=\s*([^\n|]+)/.exec(source)?.[1].trim();
  const parsed = date ? new Date(`${date} UTC`) : undefined;
  const patch: Patch = { version: title.replace(/^Version /, ""), date: parsed && !Number.isNaN(+parsed) ? parsed : undefined, sections: [] };
  const lines = source.split(/\n==\s*References\s*==/)[0].split("\n");
  const headings: string[] = [];
  let section: PatchSection | undefined;
  const parents: Array<{ depth: number; text: string; names: string[] }> = [];

  lines.forEach((line, i) => {
    const heading = /^(={2,5})\s*(.+?)\s*\1\s*$/.exec(line);
    if (heading) {
      const level = heading[1].length - 2;
      headings.length = level;
      headings[level] = clean(heading[2]).text;
      parents.length = 0;
      section = undefined;
      return;
    }
    const bullet = /^(\*+)\s*(.+)/.exec(line);
    if (!bullet) return;
    const depth = bullet[1].length;
    const { text, names } = clean(bullet[2]);
    if (!text) return;
    while (parents.length && parents.at(-1)!.depth >= depth) parents.pop();
    const path = headings.filter((h) => h && h !== "Patch notes" && h !== "Hotfixes").join(" › ");
    if (!section) patch.sections.push((section = { title: path, changes: [] }));
    const children = /^(\*+)/.exec(lines[i + 1] ?? "")?.[1].length ?? 0;
    if (children > depth) {
      parents.push({ depth, text, names });
      return;
    }
    const context = parents.map((p) => p.text).join(" ");
    const all = [...names, ...parents.flatMap((p) => p.names)];
    const lead = leading(text);
    const subject = (/^(?:Now|It|Each|All|This|These|Quality|Existing)$/.test(lead ?? "") ? undefined : lead) ?? names.find((n) => text.includes(n) && text.indexOf(n) < 60) ?? (names.length && !/^(?:Now|It)\b/.test(text) ? undefined : parents.findLast((p) => p.names.length === 1)?.names[0]);
    section.changes.push({ ...classify(text, context, all, path, known), subject, text, context: context || undefined });
  });
  patch.sections = patch.sections.filter((s) => s.changes.length);
  return patch;
}
