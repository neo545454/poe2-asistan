// PoB2'nin hesap dosyalarını programa gömülen pakete, pasiflerin adlarını ve özelliklerini public/data/passives.json'a toplar. Kullanım: node tools/pob.mjs <PoB2 klasörü> <sürüm>
// Klasör: git clone --depth 1 --branch v0.27.0 https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2
import { execFileSync } from "node:child_process";
import { cpSync, copyFileSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, sep } from "node:path";

const [root, version] = process.argv.slice(2);
if (!root || !version) throw new Error("Kullanım: node tools/pob.mjs <PoB2 klasörü> <sürüm>");
const src = join(resolve(root), "src");
const trees = readdirSync(join(src, "TreeData")).filter((d) => /^\d+_\d+$/.test(d));
const latest = trees.sort((a, b) => a.localeCompare(b, "en", { numeric: true })).at(-1);

const out = mkdtempSync(join(tmpdir(), "pob-"));
// Resimler, sürüm notları ve eski liglerin ağaçları gerekmez.
const lua = (from) => !/\.[a-z0-9]+$/i.test(from.split(sep).at(-1)) || from.endsWith(".lua");
for (const dir of ["Classes", "Data", "Modules"]) cpSync(join(src, dir), join(out, dir), { recursive: true, filter: lua });
for (const dir of [latest, "legion"]) cpSync(join(src, "TreeData", dir), join(out, "TreeData", dir), { recursive: true, filter: (f) => !/_\d+_\d+(_\w+)?$/.test(f) && lua(f) });
for (const file of ["Launch.lua", "GameVersions.lua", "HeadlessWrapper.lua", "_SimpleGraphic.def.lua"]) copyFileSync(join(src, file), join(out, file));
// base64.lua LGPL lisanslıdır, yerini engine.rs tutar. Diğerleri penceresiz çalışmada kullanılmaz.
const skip = ["base64.lua", "lua-profiler.lua", "socket.lua"];
cpSync(join(resolve(root), "runtime", "lua"), join(out, "lua"), { recursive: true, filter: (f) => lua(f) && !skip.includes(f.split(sep).at(-1)) });
copyFileSync(join(resolve(root), "LICENSE.md"), join(out, "LICENSE.md"));
writeFileSync(join(out, "VERSION"), version);

writeFileSync("public/data/passives.json", JSON.stringify(passives(readFileSync(join(src, "TreeData", latest, "tree.lua"), "utf8").replace(/\r\n/g, "\n"))));

const zip = resolve("src-tauri/engine/pob.zip");
rmSync(zip, { force: true });
execFileSync(join(process.env.SystemRoot, "System32", "tar.exe"), ["-a", "-c", "-f", zip, "--options", "zip:compression-level=9", "*"], { cwd: out, stdio: "inherit" });
rmSync(out, { recursive: true });
console.log(`PoB2 ${version}, ağaç ${latest} -> ${zip}`);

/** Ağaçtaki farklı pasifler: [ad, [özellikler], "k" (keystone) | "n" (notable) | yok] */
function passives(tree) {
  const found = new Map();
  const text = (s) => JSON.parse(`"${s.replace(/\\\n/g, "\\n").replace(/\n/g, "\\n").replace(/\\'/g, "'")}"`);
  const add = (block, indent) => {
    const name = new RegExp(`^${indent}name="((?:[^"\\\\]|\\\\[^])*)"`, "m").exec(block)?.[1];
    const stats = new RegExp(`^${indent}stats=\\{\\n([^]*?)^${indent}\\}`, "m").exec(block)?.[1];
    if (!name || !stats) return;
    const lines = [];
    for (const m of stats.matchAll(/\[\d+\]="((?:[^"\\]|\\[^])*)"/g)) {
      const line = text(m[1]).replace(/\n/g, " ").trim();
      // Uzun özellikler dosyada birkaç satıra bölünmüştür.
      const open = lines.length && (/^[a-z]/.test(line) || / (an|a|to|if you've|up to|equal|for|at|also|not|after|that|and|of|have|the|in|with|by|per|on)$/.test(lines.at(-1)));
      if (open) lines[lines.length - 1] += ` ${line}`;
      else if (line) lines.push(line);
    }
    if (!lines.length) return;
    const kind = block.includes(`\n${indent}isKeystone=true`) ? "k" : block.includes(`\n${indent}isNotable=true`) ? "n" : "";
    const id = `${name}|${lines.join("|")}`;
    if (kind || !found.has(id)) found.set(id, kind ? [text(name), lines, kind] : [text(name), lines]);
  };
  const nodes = tree.slice(tree.indexOf("\n\tnodes={"));
  for (const [, block] of nodes.matchAll(/^\t\t\[\d+\]=(\{\n[^]*?^\t\t\})/gm)) {
    add(block, "\t\t\t");
    for (const [, option] of block.matchAll(/^\t\t\t\t\[?[^\n=]*\]?=(\{\n[^]*?^\t\t\t\t\})/gm)) add(option, "\t\t\t\t\t");
  }
  if (found.size < 1000) throw new Error(`Pasif ağacı okunamadı (${found.size} düğüm)`);
  return [...found.values()].sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
}
