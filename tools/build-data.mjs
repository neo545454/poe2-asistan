// Exiled Exchange 2 (MIT) verisini programın kullandığı küçük dosyalara çevirir.
// Kullanım: node tools/build-data.mjs <Exiled-Exchange-2 klasörü>
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = process.argv[2];
if (!root) throw new Error("Exiled-Exchange-2 klasörünü verin");
const read = (name) =>
  readFileSync(join(root, "renderer/public/data/en", name), "utf8")
    .split("\n").filter(Boolean).map((line) => JSON.parse(line));

const slimStat = (s) => ({
  ref: s.ref,
  better: s.better,
  dp: s.dp,
  matchers: s.matchers.map(({ string, advanced, negate, value }) => ({ string, advanced, negate, value })),
  trade: s.trade,
});
const stats = read("stats.ndjson").map((s) =>
  s.stats ? { resolve: s.resolve, stats: s.stats.map(slimStat) } : slimStat(s));

const items = read("items.ndjson").map((i) => ({
  name: i.refName,
  ns: i.namespace,
  category: i.craftable?.category,
  tag: i.tradeTag,
  disc: i.tradeDisc,
  base: i.unique?.base,
}));

writeFileSync("public/data/stats.json", JSON.stringify(stats));
writeFileSync("public/data/items.json", JSON.stringify(items));
console.log(`${stats.length} özellik, ${items.length} item`);
