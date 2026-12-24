import type { GemName } from "./screen";
import { type TranslatedLine, translateLine, translateLines } from "./turkish";

export type Row = TranslatedLine & { tier?: number };
/** Ekrandan tanınan kartın yazılarının kapladığı alan: sol, üst, sağ, alt (0–1) */
export type Area = [left: number, top: number, right: number, bottom: number];
/** Çeviri penceresinde gösterilen item veya gem. */
export interface Card { name?: string; base?: string; rarity: string; chips: Array<{ source: string; text: string }>; tier?: number; sections: Row[][]; area?: Area }

export function cardFromText(text: string, names: GemName[]): Card {
  const sections = text.replace(/\r/g, "").trim().split(/\n-{8}\n?/).map((s) => s.split("\n").map((l) => l.trim()).filter(Boolean));
  const head = (sections[0] ?? []).filter((l) => !l.startsWith("{"));
  const title = head.filter((l) => !/^(Item Class|Rarity): /.test(l));
  const rarity = head.find((l) => l.startsWith("Rarity: "))?.slice(8).toLowerCase() ?? "";
  return {
    name: title[0], base: title[1], rarity,
    chips: head.filter((l) => !title.includes(l)).map((l) => {
      const { source, text } = translateLine(l), value = (s: string) => s.replace(/^[^:]+: /, "");
      return { source: value(source), text: value(text) };
    }),
    tier: rarity === "gem" ? names.find(([name]) => name === title[0])?.[2] || undefined : undefined,
    sections: sections.slice(1).map((lines, at) => {
      if (rarity !== "unique") return rows(lines, rarity === "gem" && at === 0);
      const found = rows(withoutNotes(lines), false);
      // Unique'lerin hikâyesi ayrı bir bölümdür; bilgi satırı da tanınan özelliği de yoktur.
      return lines.some((l) => l.startsWith("{")) || found.some((r) => r.translated && r.kind !== "name") ? found : [];
    }).filter((s) => s.length),
  };
}

/** Oyunun parantez içinde, bazen birkaç satırda verdiği hatırlatma notlarını atar. */
function withoutNotes(lines: string[]): string[] {
  let note = false;
  return lines.filter((line) => {
    if (line.startsWith("(")) note = true;
    const keep = !note;
    if (line.endsWith(")")) note = false;
    return keep;
  });
}

function rows(lines: string[], gemHead: boolean): Row[] {
  const out: Row[] = [];
  let group: string[] = [], tier: number | undefined;
  const flush = () => {
    const done: Row[] = translateLines(group);
    // Parantezli satırlar oyunun hatırlatma notlarıdır.
    for (const row of done) if (tier && !row.source.startsWith("(")) row.tier = tier;
    out.push(...done);
    group = [];
  };
  for (const line of lines) {
    // { Prefix Modifier "…" (Tier: 2) — … } satırı, altındaki özelliğin kademesini taşır.
    if (line.startsWith("{") && line.endsWith("}")) {
      flush();
      tier = Number(/\(Tier: (\d+)\)/.exec(line)?.[1]) || undefined;
    } else group.push(line);
  }
  flush();
  // Tek etiketli gem'de etiket, bölüm başlığıyla aynı sözcük olabilir.
  if (gemHead && out[0]?.kind === "heading") out[0].kind = "tags";
  return out;
}
