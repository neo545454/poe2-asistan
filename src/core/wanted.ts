import type { GameData } from "./data";
import { type Item, parseItem } from "./parser";
import { type Search, createSearch } from "./query";

/** Önerilen özelliği taşıyan, takılı item'ın yerine geçecek item'ın araması. */
export interface WantedSearch {
  item: Item;
  search: Search;
  /** Trade sitesinde karşılığı bulunamayan satırlar */
  missing: string[];
}

/**
 * Yalnızca istenen özellik ve karakterin seviyesi işaretlidir. Takılı item'ın kendi özellikleri işaretsiz durur:
 * hepsi birden aranırsa ilan çıkmaz, ama kullanıcı kaybetmek istemediğini tek tıkla ekleyebilir.
 */
export function wantedSearch(equipped: string, lines: string[], level: number, data: GameData, percent: number): WantedSearch | undefined {
  const item = parseItem(equipped, data);
  const head = equipped.split("\n--------\n")[0];
  const wanted = parseItem(`${head}\n--------\n${lines.join("\n")}`, data);
  if (!item || !wanted) return;
  const search = createSearch(item, percent);
  const add = createSearch(wanted, percent).filters.filter((f) => f.kind === "stat" && f.tag !== "pseudo").map((f) => ({ ...f, on: true, added: true as const }));
  const keys = new Set(add.map((f) => f.key));
  search.filters = [
    { key: "req_filters.lvl", path: "req_filters.lvl", label: "requiredLevel", kind: "prop", on: true, added: true, value: level, max: level },
    ...add,
    ...search.filters.filter((f) => !keys.has(f.key)).map((f) => ({ ...f, on: false })),
  ];
  const known = wanted.mods.filter((m) => m.stat).map((m) => m.text).join("\n");
  return { item, search, missing: lines.filter((line) => !known.includes(line)) };
}
