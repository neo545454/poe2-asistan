// Görev, diyalog, menü, etki ve yer adlarının resmî Türkçesini toplar (public/data/game-tr.json).
// Metinler oyunun kendi veri dosyalarındandır, elle çeviri yoktur.
// Önce boş bir klasörde pathofexile-dat çalıştırılır (ayrıntısı build-client-tr.mjs'de); patch güncel sürüm olmalı,
// eskisinin dosyaları sunucudan siliniyor. Güncel sürüm: patch.pathofexile2.com:13060'a 01 07 gönderilince dönen adresteki sayı.
// Kullanım: node tools/build-game-tr.mjs <tables klasörü>
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = process.argv[2];
if (!root) throw new Error("Çıkarılan tabloların klasörünü verin");
// Aynı İngilizce yazının birden fazla Türkçesi varsa önce yazılan tablo geçerlidir.
const TABLES = {
  ClientStrings: ["Text"], ClientStrings2: ["Text"], QuestStates: ["Text", "Message", "MapPinsText"], Quest: ["Name"], QuestRewardType: ["Name", "Description"],
  NPCTextAudio: ["Text"], NPCTalkDialogueTextAudio: ["Text"], NPCs: null, WorldAreas: ["Name"], MapPins: ["Name", "FlavourText"],
  BuffDefinitions: ["Name", "Description"], CurrencyItems: ["Directions", "Description"], Tips: ["Text"], Ascendancy: ["Name", "FlavourText"], Characters: ["Name", "Description"],
  Incursion2Rooms: ["Name"], Incursion2Crafting: ["Name", "Description"], Incursion2Medallions: ["Name", "Description"], Incursion2RoomPerLevel: ["Name", "Description"],
  Chests: ["Name"], MonsterVarieties: ["Name"], Achievements: null, AchievementItems: null,
};
const table = (language, name) => JSON.parse(readFileSync(join(root, language, `${name}.json`), "utf8"));
/** [Physical|Fiziksel] → Fiziksel, <bold>{{x}} → x, <red>{x} → x */
function clean(text) {
  let s = text.replace(/\r/g, "").replace(/\[(?:[^\]|]*\|)?([^\]]*)\]/g, "$1");
  for (let last = ""; last !== s;) [last, s] = [s, s.replace(/<[^<>]+>\{+([^{}]*)\}+/g, "$1")];
  return s.replace(/<[^<>]+>/g, "").replace(/\{(\d*)(?::[^}]*)?\}/g, "{$1}").replace(/[ \t]+/g, " ").replace(/\s*\n\s*/g, "\n").trim();
}
const found = new Map();
for (const [name, columns] of Object.entries(TABLES)) {
  const turkish = table("Turkish", name);
  table("English", name).forEach((row, i) => {
    for (const key of columns ?? Object.keys(row)) {
      if (key === "Id" || key === "_index" || typeof row[key] !== "string" || typeof turkish[i]?.[key] !== "string") continue;
      const en = clean(row[key]), tr = clean(turkish[i][key]);
      if (en === tr || !tr || !/[a-z]{3}/i.test(en) || /DNT|UNUSED|^\W*Placeholder/.test(en) || found.has(en)) continue;
      found.set(en, tr);
    }
  });
}
writeFileSync("public/data/game-tr.json", JSON.stringify([...found]));
console.log(`${found.size} metin`);
