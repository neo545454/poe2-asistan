import { readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";
import { cardFromText } from "../src/core/card";
import { GameData, isForeignItem } from "../src/core/data";
import { GameText } from "../src/core/game-text";
import { isTranslatable } from "../src/core/machine";
import { highlightParts } from "../src/core/highlight";
import { parseItem } from "../src/core/parser";
import { buildExchange, buildQuery, createSearch, fitSearch, lightQuery, limits, setPercent, siteUrl, weight } from "../src/core/query";
import { change, dps, formatStat, statName } from "../src/core/stats";
import { uncalculated } from "../src/ui/compare";
import { rewardText } from "../src/ui/rewards";
import { uniqueText } from "../src/ui/uniques";
import { type Term, termsFromScreen, withTerms, withoutTerms } from "../src/core/keywords";
import { type Passive, mapFromScreen, passiveFromScreen } from "../src/core/passive";
import { parsePatch } from "../src/core/patch";
import { addPatchLines, patchTurkish } from "../src/core/patch-tr";
import patchLines from "../public/data/patch-tr.json";
import { findStats, statChoices, toFilter } from "../src/core/stat-search";
import { cheapestCut, keepingSearch, medianPrice, mostKept } from "../src/core/cost";
import { wantedSearch } from "../src/core/wanted";
import { duration, knownText } from "../src/ui/market";
import { type GemName, type ScreenLine, cardFromScreen, linesNearCursor, textUnderCursor } from "../src/core/screen";
import { addDescriptions, addGemLines, addTemplates, toTurkish, translateLine, translateLines, translateStat } from "../src/core/turkish";

const read = (path: string) => JSON.parse(readFileSync(path, "utf8"));
const data = new GameData(read("public/data/stats.json"), read("public/data/items.json"));
const texts: Record<string, string> = read("tests/items.json");
const item = (name: string) => parseItem(texts[name], data)!;
const search = (name: string, percent = 10) => createSearch(item(name), percent);

describe("ayrıştırma", () => {
  test("yay: değerler, temel item ve özellikler", () => {
    const bow = item("RareItem");
    expect(bow).toMatchObject({ rarity: "Rare", name: "Oblivion Strike", base: "Rider Bow", category: "Bow" });
    expect(bow.props).toMatchObject({ physical: 48.5, elemental: 86, crit: 5, aps: 1.2, itemLevel: 80 });
    expect(bow.mods.map((m) => m.value)).toEqual([43.5, 31.5, 11, 57, 15]);
    expect(bow.mods.every((m) => m.stat)).toBe(true);
  });

  test("büyülü item'ın temel adı içinden bulunur", () => {
    expect(item("MagicItem")).toMatchObject({ base: "Temple Maul", category: "Two Hand Mace" });
    expect(item("NormalItem").base).toBe("Divine Crown");
  });

  test("binlik ayırıcı, fractured, desecrated ve rune", () => {
    const xbow = item("HighDamageRareItem");
    expect(xbow.props).toMatchObject({ physical: 728.5, quality: 29, sockets: 2 });
    expect(xbow.mods.map((m) => m.type)).toEqual(
      ["rune", "implicit", "explicit", "explicit", "explicit", "desecrated", "fractured", "explicit", "explicit"]);
  });

  test("unique'in açıklama yazısı özellik sayılmaz", () => {
    const focus = item("UniqueItem");
    expect(focus).toMatchObject({ isUnique: true, name: "The Eternal Spark", base: "Crystal Focus" });
    expect(focus.mods).toHaveLength(5);
  });

  test("azaltma negatif değer olarak okunur", () => {
    expect(item("TwoImplicitItem").mods[0].value).toBe(-14);
  });

  test("gem ve waystone", () => {
    expect(item("MetaSkillGem")).toMatchObject({ isGem: true, base: "Mirage Archer", mods: [] });
    expect(item("MetaSkillGem").props).toMatchObject({ gemLevel: 14, sockets: 4 });
    expect(item("RareMap").props.mapTier).toBe(14);
  });

  test("item olmayan metin reddedilir", () => {
    expect(parseItem("merhaba", data)).toBeUndefined();
    expect(parseItem("", data)).toBeUndefined();
  });

  test("hiçbir özellik sessizce kaybolmaz", () => {
    for (const name of Object.keys(texts)) {
      const parsed = item(name);
      expect(parsed, name).toBeDefined();
      const s = createSearch(parsed, 10);
      const shown = s.filters.filter((f) => f.kind === "stat" && f.tag !== "pseudo").flatMap((f) => f.label.split("\n")).length;
      const lines = parsed.mods.flatMap((m) => m.text.split("\n")).length;
      expect(shown + s.unmatched.flatMap((m) => m.text.split("\n")).length, name).toBe(lines);
    }
  });
});

describe("arama", () => {
  test("varsayılan min değerin %10 altı", () => {
    expect(limits(161, 1, 10, false)).toEqual({ min: 144 });
    expect(limits(4.4, 1, 10, true)).toEqual({ min: 3.96 });
    expect(limits(100, 1, 10, false)).toEqual({ min: 90 });
    expect(limits(-14, -1, 10, false)).toEqual({ max: -12 });
    expect(limits(7, 1, 10, false)).toEqual({ min: 7 });
    expect(limits(1, 1, 10, false)).toEqual({ min: 1 });
    expect(limits(-20, 1, 10, false)).toEqual({ min: -22 });
  });

  test("fiziksel DPS %20 kaliteye tamamlanır", () => {
    expect(search("HighDamageRareItem").filters.find((f) => f.label === "pdps")!.value).toBe(Math.round(728.5 * 2.07));
    expect(search("RareItem").filters.find((f) => f.label === "pdps")!.value).toBe(Math.round(48.5 * 1.2 * 1.2));
  });

  test("aynı özellik toplanır", () => {
    const phys = search("HighDamageRareItem").filters.find((f) => f.label.startsWith("173("));
    expect(phys).toMatchObject({ value: 251, ids: ["explicit.stat_1509134228"] });
  });

  test("nadir item sorgusu", () => {
    const s = search("TwoImplicitItem");
    const q = buildQuery(s, "securable");
    expect(q.query).not.toHaveProperty("type");
    expect(q.query.filters.type_filters.filters).toEqual({ category: { option: "accessory.belt" }, rarity: { option: "nonunique" } });
    const ids = q.query.stats.flatMap((g: any) => g.filters.map((f: any) => f.id));
    expect(ids).toContain("explicit.stat_3299347043");
    expect(ids).toContain("pseudo.pseudo_total_elemental_resistance");
  });

  test("unique ada, gem seviyeye göre aranır", () => {
    expect(buildQuery(search("UniqueItem"), "securable").query).toMatchObject({ name: "The Eternal Spark", type: "Crystal Focus" });
    const gem = buildQuery(search("MetaSkillGem"), "securable").query;
    expect(gem).toMatchObject({ type: "Mirage Archer" });
    expect(gem.filters.misc_filters.filters.gem_level).toEqual({ min: 14, max: undefined });
  });

  test("kapatılan özellik sorguya girmez", () => {
    const s = search("TwoImplicitItem");
    s.filters.forEach((f) => (f.on = false));
    expect(buildQuery(s, "any").query.stats).toEqual([{ type: "and", filters: [] }]);
  });
});

describe("Türkçe", () => {
  test.each([
    ["+161(150-174) to maximum Life", "Maksimum Can +161(150-174)"],
    ["+32(31-35)% to Fire Resistance", "Ateş Direnci +%32(31-35)"],
    ["173(170-179)% increased Physical Damage", "Fiziksel Hasar %173(170-179) artar"],
    ["20% reduced Attribute Requirements", "Nitelik Gereksinimleri %20 azalır"],
    ["Adds 5(1-5) to 82(62-89) Lightning Damage", "Yıldırım Hasarına 5(1-5) – 82(62-89) ekler"],
    ["+7 to Level of all Projectile Skills", "Tüm Mermi Yeteneklerinin Seviyesi +7"],
    ["40% increased Mana Regeneration Rate while stationary", "Hareketsizken Mana Yenilenme Hızı %40 artar"],
    ["Minions deal 30% increased Damage", "Minyonlar: Hasar %30 artar"],
    ["Gain 28(28-30)% of Damage as Extra Cold Damage", "Hasarın %28(28-30) kadarı ek Soğuk Hasarı olarak kazanılır"],
    ["Has 2(1-3) Charm Slots", "2(1-3) Tılsım Yuvası var"],
  ])("%s", (en, tr) => expect(translateStat(en)).toBe(tr));

  test("bilinmeyen satır İngilizce kalır", () => {
    expect(translateLine("Flibber the wug")).toEqual({ source: "Flibber the wug", text: "Flibber the wug", translated: false });
  });
  test("etiketler", () => {
    expect(translateLine("Spell, Lightning, Chaining").text).toBe("Büyü, Yıldırım, Seken");
    expect(translateLine("Requires: Level 45, 57 (augmented) Str").text).toBe("Gereken: Seviye 45, 57 (güçlendirilmiş) Güç");
    expect(translateLine("Item Level: 80").text).toBe("Item Seviyesi: 80");
    expect(translateLine("36% increased Physical Damage (rune)").text).toBe("Fiziksel Hasar %36 artar");
  });

  describe("gem açıklamaları", () => {
    const gems: Record<string, string> = read("public/data/gems-tr.json");
    addDescriptions(gems);

    test("her açıklama tek parça ve satır satır çevrilir", () => {
      expect(Object.keys(gems).length).toBeGreaterThanOrEqual(876);
      for (const [en, tr] of Object.entries(gems)) {
        expect(tr.split("\n").length, en).toBe(en.split("\n").length);
        expect(translateLine(en.replaceAll("\n", " ")).translated, en).toBe(true);
        for (const line of en.split("\n")) expect(translateLine(line.trim()).translated, line).toBe(true);
      }
    });
    test("sayılar çeviride korunur", () => {
      const digits = (s: string) => (s.match(/\d+/g) ?? []).sort();
      for (const [en, tr] of Object.entries(gems)) expect(digits(tr), en).toEqual(digits(en));
    });
    test("açıklama kendi çevirisini verir", () => {
      expect(translateLine("Supports Attacks, causing them to Attack faster.").text).toBe("Saldırıları destekler; daha hızlı Saldırtır.");
    });
  });

  describe("gem istatistik satırları", () => {
    const lines: Record<string, string | [string, string[]]> = read("public/data/gem-lines-tr.json");
    addGemLines(lines);

    test("her kalıp sayılarıyla dolar", () => {
      expect(Object.keys(lines).length).toBeGreaterThan(2000);
      for (const [key, line] of Object.entries(lines)) {
        const fixed = Array.isArray(line) ? line[1] : [];
        let i = 0;
        const { text, translated } = translateLine(key.replace(/#/g, () => fixed[i++] || `${10 + i}`));
        expect(translated, key).toBe(true);
        expect(text, key).not.toMatch(/#|undefined/);
      }
    });
    test.each([
      ["Explosion radius is 2.4 metres", "Patlama yarıçapı 2.4 metre"],
      ["+0.3 metres to Impact radius", "Çarpma yarıçapı +0.3 metre"],
      ["Limit 3 Tornadoes", "En fazla 3 Hortum"],
      ["Deals 12 to 34 Fire Damage", "12 – 34 Ateş Hasarı verir"],
      ["Converts 40% of Physical damage to Fire damage", "Fiziksel hasarın %40'ı Ateş hasarına dönüşür"],
      ["Converts 20% of Physical damage to Cold damage", "Fiziksel hasarın %20'si Soğuk hasarına dönüşür"],
      ["Converts 100% of Physical damage to Cold damage", "Fiziksel hasarın %100'ü Soğuk hasarına dönüşür"],
      ["Sends out 3 Disks every 2 seconds", "2 saniyede 3 Disk gönderir"],
      ["Minions from Supported Skills take 15% less Damage", "Desteklenen Yeteneklerin Minyonları: Alınan Hasar %15 daha az (çarpan)"],
    ])("%s", (en, tr) => expect(translateLine(en).text).toBe(tr));

    test("bölünmüş cümle birleştirilir, komşu satırlar ayrı kalır", () => {
      expect(translateLines(["Chains 2 times", "20% more damage and 10% less", "attack speed while Dual Wielding", "Pierces all Targets"]).map((l) => l.text)).toEqual([
        "2 kez Seker", "Çift Silah kuşanırken hasar %20 daha fazla, saldırı hızı %10 daha az", "Tüm hedefleri Deler",
      ]);
    });
  });

  test.each([
    ["Attack, Projectile, AoE, Fire, Chaos, Duration, Repeatable", "Saldırı, Mermi, Alan, Ateş, Kaos, Süreli, Tekrarlanabilir"],
    ["16 Levels from Gem", "Gem'den 16 Seviye"],
    ["+2 Levels from Global Modifiers (augmented)", "Genel Özelliklerden +2 Seviye (güçlendirilmiş)"],
    ["+1 Level from Support (augmented)", "Destekten +1 Seviye (güçlendirilmiş)"],
    ["Requires: Bow", "Gereken: Yay"],
    ["Requires: One Hand Sword, Two Hand Sword", "Gereken: Tek El Kılıç, Çift El Kılıç"],
    ["Arrow", "Ok"],
    ["Mirage Archer", "Mirage Archer"],
  ])("gem kartı: %s", (en, tr) => expect(translateLine(en)).toMatchObject({ text: tr, translated: true }));
});

describe("siteye bağlantı", () => {
  const league = "Conquerors of Wraeclast";
  const query = (url: string) => JSON.parse(new URL(url).searchParams.get("q")!);

  test("satıcı bağlantısı aynı aramayı o satıcıyla sınırlar", () => {
    const found = search("HighDamageRareItem");
    const all = buildQuery(found, "securable"), one = buildQuery(found, "securable", "İsim & #1234");
    expect(all.query.filters.trade_filters.filters).toEqual({ collapse: { option: "true" } });
    expect(one.query.filters.trade_filters.filters).toEqual({ account: { input: "İsim & #1234" } });
    expect(one.query.stats).toEqual(all.query.stats);
    const url = siteUrl("search", league, one);
    expect(url).toMatch(/^https:\/\/www\.pathofexile\.com\/trade2\/search\/poe2\/Conquerors%20of%20Wraeclast\?q=/);
    expect(query(url)).toEqual(JSON.parse(JSON.stringify(one)));
  });
  test("para araması sitenin beklediği biçimde gider", () => {
    expect(query(siteUrl("exchange", league, buildExchange("divine", ["exalted"], "a#1")))).toEqual({
      exchange: { status: { option: "online" }, have: ["exalted"], want: ["divine"], account: "a#1" },
    });
  });
  test("varsayılan aramaların adresi tarayıcıya sığar", () => {
    for (const name of ["HighDamageRareItem", "ArmourHighValueRareItem", "WandRareItem", "UniqueItem", "MetaSkillGem"]) {
      const url = siteUrl("search", league, buildQuery(search(name), "securable", "uzunca_isim#1234"));
      expect(url.length, name).toBeLessThan(2000);
    }
  });
});

describe("açıklama penceresi", () => {
  const texts: Record<string, string> = read("public/data/gems-tr.json");
  const texts_: Record<string, string> = read("tests/items.json");
  const names: GemName[] = read("public/data/gem-names.json");
  addDescriptions(texts);
  addGemLines(read("public/data/gem-lines-tr.json"));

  test("item özelliği kademesini üstündeki bilgi satırından alır", () => {
    const card = cardFromText("Item Class: Rings\nRarity: Rare\nDoom Loop\nRuby Ring\n--------\nItem Level: 80\n--------\n{ Prefix Modifier \"Hale\" (Tier: 3) — Life }\n+45(40-49) to maximum Life\n{ Suffix Modifier \"x\" (Tier: 1) — Fire }\n+40% to Fire Resistance", names);
    expect(card).toMatchObject({ name: "Doom Loop", base: "Ruby Ring", rarity: "rare" });
    expect(card.sections[0][0].kind).toBe("prop");
    expect(card.sections[1].map((r) => [r.tier, r.translated])).toEqual([[3, true], [1, true]]);
  });

  test("çok satırlı özelliğin her satırı kademesini gösterir", () => {
    const card = cardFromText(texts_.HighDamageRareItem, names);
    const accuracy = card.sections.flat().find((r) => r.source.includes("Accuracy Rating"));
    expect(accuracy?.tier).toBe(1);
  });

  test("bozulmuş ayarı aramaya kendiliğinden girmez", () => {
    for (const name of Object.keys(texts_)) {
      const found = parseItem(texts_[name], data);
      if (found) expect(JSON.stringify(buildQuery(createSearch(found, 10), "any"))).not.toContain('"corrupted"');
    }
  });

  test("unique'te değişken değerler baştan seçilir, verilen yetenek eşleşir", () => {
    const text = ["Item Class: Bows", "Rarity: Unique", "The Flame of Hope", "Tribal Bow", "--------", "Item Level: 81", "--------",
      "Grants Skill: Level 17 Blazing Vortex (Max Level 18)", "--------", "{ Unique Modifier }", "17(13-18)% increased Attack Speed",
      "{ Unique Modifier }", "Ignites you inflict deal Damage 91(50-100)% faster",
      "{ Unique Modifier }", "Avatar of Fire — Unscalable Value"].join("\n");
    const found = createSearch(parseItem(text, data)!, 10);
    expect(found.unmatched).toEqual([]);
    expect(found.filters.filter((f) => f.on).map((f) => [f.label, f.min])).toEqual([["17(13-18)% increased Attack Speed", 15], ["Ignites you inflict deal Damage 91(50-100)% faster", 81]]);
    expect(found.filters.some((f) => f.label === "Avatar of Fire")).toBe(true);
    expect(translateLine("Grants Skill: Level 17 Blazing Vortex (Max Level 18)").text).toBe("Verdiği Yetenek: Seviye 17 Blazing Vortex (Maks. Seviye 18)");
    expect(translateStat("Ignites you inflict deal Damage 91(50-100)% faster")).toBe("Verdiğin Tutuşturmaların hasarı %91(50-100) hızlanır");
  });

  test("sayılar ve hasar türleri iki dilde de vurgulanır", () => {
    expect(highlightParts("%30 artırılmış Ateş Hasarı", "tr")).toEqual([["num", "%30"], " artırılmış ", ["fire", "Ateş Hasarı"]]);
    expect(highlightParts("Canavar 5 Can", "tr")).toEqual(["Canavar ", ["num", "5"], " ", ["life", "Can"]]);
    expect(highlightParts("Fire a noxious arrow", "en")).toEqual(["Fire a noxious arrow"]);
    expect(highlightParts("Can deal Cold Damage", "en")).toEqual(["Can deal ", ["cold", "Cold Damage"]]);
  });

  // Windows OCR'ının gerçek bir oyun görüntüsünden okuduğu yazılar
  const line = (text: string, y: number, x: number, left = 0.05): ScreenLine => ({ text, y, x, left, height: 0.02 });
  const screen = [
    line("ROCKP", 0.05, 0.9, 0.85), line("POTENT EXPOSURE", 0.1, 0.2), line("Support", 0.16, 0.1), line("Spell", 0.2, 0.08),
    line("CATEGORY: POTENT EXPOSURE", 0.24, 0.2), line("SUPPORT REQUIREMENTS: +5 INT (35)", 0.28, 0.21),
    line("Supports Skills which can inflict Exposure on targets, increasing the", 0.36, 0.46, 0.1), line("effect of that Exposure.", 0.4, 0.46, 0.3),
    line("EXPOSURE APPLIED BY SUPPORTED SKILLS HAS 3096 INCREASED EFFECT", 0.48, 0.46, 0.1),
    line("PLACE INTO A SKILL 'S SUPPORT GEM SOCKET IN THE SKILLS PANEL TO APPLY ITS", 0.56, 0.46, 0.05),
    line("EFFECTS TO THAT SKILL. YOU CANNOT HAVE MULTIPLE SUPPORT GEMS OF THE SAME", 0.6, 0.46, 0.05),
    line("CATEGORY SOCKETED WITHIN ONE SKILL.", 0.64, 0.46, 0.25), line("ETED)", 0.7, 0.9, 0.85),
  ];

  test("yeteneğe takılı destek gem'i ekrandan tanınır", () => {
    const card = cardFromScreen(screen, names, Object.entries(texts))!;
    expect(card).toMatchObject({ name: "Potent Exposure", tier: 2 });
    // Kartın dışındaki yazılar (x: 0.9) alana girmez.
    expect(card.area!.map((n) => +n.toFixed(2))).toEqual([0.05, 0.1, 0.87, 0.64]);
    const rows = card.sections.flat();
    expect(rows.every((r) => r.translated)).toBe(true);
    expect(rows.find((r) => r.kind === "text")!.source).toBe("Supports Skills which can inflict Exposure on targets, increasing the effect of that Exposure.");
    expect(rows.find((r) => r.kind === "stat")!.text).toContain("%30");
    expect(rows.filter((r) => r.kind === "hint")).toHaveLength(1);
    expect(rows.filter((r) => r.kind === "prop")).toHaveLength(2);
  });

  test("açıklaması okunamayan gem adından ve gereksinim satırından tanınır", () => {
    const blurred = screen.map((l) => (/^Supports Skills|^effect of/.test(l.text) ? { ...l, text: "Sxpqorts Skzzls whqch cvn jnflxct Exwvsure" } : l));
    const card = cardFromScreen(blurred, names, Object.entries(texts));
    expect(card).toMatchObject({ name: "Potent Exposure", tier: 2 });
    expect(card!.sections.flat().find((r) => r.kind === "stat")!.text).toContain("%30");
  });

  test("unique'in özellikleri çevrilir, hikâyesi ve notları gösterilmez", () => {
    addGemLines(read("public/data/unique-lines-tr.json"));
    const card = cardFromText(["Item Class: Bows", "Rarity: Unique", "The Flame of Hope", "Gemini Bow", "--------", "Item Level: 80", "--------",
      "{ Unique Modifier — Chaos }", "Targets can be affected by +1 of your Poisons at the same time",
      "{ Unique Modifier }", "Ignites inflicted with this Weapon Spread to other", "Enemies that stay within 2 metres for 0.5 seconds",
      "(Ignite deals Fire Damage", "over time)", "--------", "Even the smallest spark", "can burn a kingdom.", "--------", "Corrupted"].join("\n"), names);
    const rows = card.sections.flat();
    expect(rows.every((r) => r.translated)).toBe(true);
    expect(rows.map((r) => r.text)).toEqual(["Item Seviyesi: 80", "Hedeflerde aynı anda etkin olabilen Zehir sayın +1",
      "Bu Silahın verdiği Tutuşturmalar, 2 metre içinde 0.5 saniye kalan diğer Düşmanlara Yayılır", "Bozulmuş"]);
  });

  test("ekranda gem yoksa sonuç yok", () => {
    expect(cardFromScreen(screen.filter((l) => l.x !== 0.46), names, Object.entries(texts))).toBeUndefined();
  });
});

describe("karşılaştırma", () => {
  test("PoB2 biçimleri", () => {
    expect(formatStat(1234.7, "d")).toBe("1.234");
    expect(formatStat(-32, "d%%")).toBe("-%32");
    expect(formatStat(1.256, ".2fs")).toBe("1,26 sn");
    expect(formatStat(null, ".0f")).toBe("∞");
    expect(formatStat(5, "+d%%")).toBe("%5");
  });

  test("değişim yüzdesi ve yönü", () => {
    expect(change(100, 112.5)).toEqual({ text: "+%12,5", direction: "up" });
    expect(change(100, 0)).toEqual({ text: "−%100,0", direction: "down" });
    expect(change(100, 100)).toEqual({ text: "", direction: "" });
    expect(change(0, 40)).toEqual({ text: "0 → 40", direction: "up" });
    expect(change(100, null).direction).toBe("up");
  });

  test("DPS: tam DPS varsa o, yoksa ana yetenek ve minyonlar", () => {
    expect(dps({ FullDPS: 10, CombinedDPS: 5 }, { FullDPS: 12, CombinedDPS: 5 })).toEqual([10, 12]);
    expect(dps({ FullDPS: 0, CombinedDPS: 5, MinionDPS: 3 }, { FullDPS: 0, CombinedDPS: 6, MinionDPS: 3 })).toEqual([8, 9]);
  });

  test("bilinmeyen değer adı İngilizce kalır", () => {
    expect(statName("Total Life")[0]).toBe("Toplam Can");
    expect(statName("Yeni Değer")[0]).toBe("Yeni Değer");
  });

  test("hesaplanmayan satırlarda hikâye ve not gösterilmez", () => {
    const unsupported = ["Note: ~b/o 1 aug", "50% reduced Projectile Range", "Countless souls scream"];
    expect(uncalculated({ unsupported }, ["50(40-60)% reduced Projectile Range", "+5 to Strength"])).toEqual(["50(40-60)% reduced Projectile Range"]);
    const spread = "Ignites inflicted with this Weapon Spread to other\nEnemies that stay within 2 metres for 0.5 seconds";
    expect(uncalculated({ unsupported: spread.split("\n") }, [spread])).toEqual([spread]);
    addGemLines(read("public/data/unique-lines-tr.json"));
    expect(toTurkish(spread)).toBe("Bu Silahın verdiği Tutuşturmalar, 2 metre içinde 0.5 saniye kalan diğer Düşmanlara Yayılır");
    expect(uncalculated({ unsupported, active: true }, unsupported)).toEqual([]);
  });
});

describe("özellik ekleme", () => {
  const all = statChoices(data);
  test("Türkçe, Türkçe harfsiz ve İngilizce arama aynı özelliği bulur", () => {
    for (const query of ["maksimum can", "MAKSİMUM CAN", "maximum life"]) {
      expect(findStats(all, query, "Ring", 5).some((c) => c.english === "# to maximum Life")).toBe(true);
    }
    expect(findStats(all, "saldiri hizi")[0].turkish).toBe("Saldırı Hızı %# artar");
    expect(findStats(all, "ruh", "Sceptre")[0].filter.path).toBe("equipment_filters.spirit");
    // Kolyede ve zırhta item değeri olan Spirit yoktur; özellik olan aranmalı.
    for (const category of ["Amulet", "Body Armour"]) expect(toFilter(findStats(all, "spirit", category)[0], data, { category, rarity: "Rare" }).ids).toEqual(["explicit.stat_3981240776"]);
    expect(findStats(all, "zzzz")).toEqual([]);
    expect(findStats(all, "  ")).toEqual([]);
  });

  test("silahta ve takıda aynı adlı özelliğin doğru araması seçilir", () => {
    const speed = findStats(all, "increased attack speed").find((c) => c.english === "#% increased Attack Speed" && c.tag === "explicit")!;
    const weapon = toFilter(speed, data, { category: "Bow", rarity: "Rare" }), ring = toFilter(speed, data, { category: "Ring", rarity: "Rare" });
    expect(weapon.ids).not.toEqual(ring.ids);
  });

  test("eklenen özellik sorguya girer, 'en az' seçilince grup sayılır", () => {
    const s = search("RareItem");
    s.filters.forEach((f) => (f.on = false));
    const add = (query: string, min: number) => s.filters.push({ ...toFilter(findStats(all, query)[0], data, { category: "Bow" }), min });
    add("maximum life", 50); add("cold resistance", 20); add("strength", 10);
    const plain = buildQuery(s, "any").query.stats as any[];
    expect(plain[0].filters).toHaveLength(3);
    expect(plain[0].filters[0].value).toEqual({ min: 50, max: undefined });
    s.atLeast = 2;
    const some = buildQuery(s, "any").query.stats as any[];
    expect(some[0].filters).toHaveLength(0);
    expect(some[1]).toMatchObject({ type: "count", value: { min: 2 } });
    expect(some[1].filters).toHaveLength(3);
  });
});

describe("patch notlarının Türkçesi", () => {
  addPatchLines(patchLines);

  test("sözlükteki ve kurala uyan satırları çevirir", () => {
    expect(patchTurkish("Shield Wall: Now has a base attack time of 1 second (previously 1.25 seconds).")).toBe("Shield Wall: Temel saldırı süresi artık 1 saniye (önceden 1,25 saniye).");
    expect(patchTurkish("New Lineage Support: Sin's Lament.")).toBe("Yeni Lineage support: Sin's Lament");
    expect(patchTurkish("(NEW) New Support: Sand and Death.")).toBe("(YENİ) Yeni support: Sand and Death");
  });

  test("bilmediği cümleyi yarım çevirmez", () => {
    expect(patchTurkish("Fixed a bug where the moon was made of cheese.")).toBeUndefined();
  });

  test("çevirilerde sayı kaybolmaz", () => {
    const numbers = (s: string) => new Set(s.replace(/(\d)[.,](?=\d)/g, "$1").match(/\d+/g));
    const lost = Object.entries(patchLines).filter(([en, tr]) => [...numbers(en)].some((n) => !numbers(tr).has(n))).map(([en]) => en);
    expect(lost).toEqual([]);
  });
});

describe("patch notları", () => {
  const source = `{{version
| patch = 1.0.1
| patchdate = December 23, 2026
}}
==Patch notes==
Giriş.<ref name="x" />
===Skill Changes===
* The mana costs of various [[Crossbow]] skills have been reduced:
** {{il|Armour Piercing Rounds}} reduced by approximately 33%.
* {{il|Multitrap|Multitrap Support}} now grants +2 traps thrown (previously +1), and 20% less damage (previously 30%).
* {{il|Twister}}: Now deals 65-171% Attack Damage at gem levels 1-20 (previously 80-232%).
* {{il|Fan the Flames}}: Now has a Cost Multiplier of 120% (previously 100%), and 50% more damage (previously 40%).
* {{il|Bonestorm}}: Now has 60% more Impale Magnitude (previously 20% chance to not remove Charges on use).
* The "Firestarter" notable passive skill now grants "Enemies Ignited by you have -15% to Fire Resistance" (previously -5%).
* New Support: {{il|Toxic Residue}}.
===Monster Changes===
* {{il|Twister}} used by monsters now deals 10% damage (previously 20%).
===Bug Fixes===
* Fixed a client crash.
==Hotfixes==
===Hotfix 1===
* Reduced the damage of the last boss.
* The {{il|Twister}} skill now deals 90% damage (previously 80%).
==References==
* kaynak`;
  const patch = parsePatch("Version 1.0.1", source, new Set(["twister"]));
  const changes = patch.sections.flatMap((s) => s.changes);

  test("tarih, bölümler ve tür ayrımı", () => {
    expect(patch.version).toBe("1.0.1");
    expect(patch.date?.toISOString().slice(0, 10)).toBe("2026-12-23");
    expect(changes.map((c) => c.kind)).toEqual(["buff", "buff", "nerf", "mixed", "mixed", "buff", "new", "other", "fix", "other", "buff"]);
  });

  test("ad ve eski, yeni değerler", () => {
    expect(changes[0]).toMatchObject({ subject: "Armour Piercing Rounds", deltas: [{ label: "Mana maliyeti", before: "", after: "−33%" }], context: "The mana costs of various Crossbow skills have been reduced:" });
    expect(changes[1].deltas).toEqual([{ label: "Tuzak", before: "+1", after: "+2" }, { label: "Hasar", before: "30%", after: "20%" }]);
    expect(changes[2]).toMatchObject({ subject: "Twister", deltas: [{ label: "Hasar", before: "80-232%", after: "65-171%" }] });
    expect(changes[5].subject).toBe("Firestarter");
  });
});

describe("pasifler", () => {
  const passives: Passive[] = read("public/data/passives.json");
  addGemLines(read("public/data/passive-lines-tr.json"));
  const line = (text: string, y: number, x = 0.5): ScreenLine => ({ text, x, y, left: x - text.length * 0.003, height: 0.015 });
  /** Kart gibi: başlık, uzun özellikler iki satıra bölünmüş, çevrede başka yazılar */
  const screen = ([name, stats]: Passive) => {
    const lines = [line("Passive Skill Points", 0.02), line("Search", 0.95, 0.1), line(name.toUpperCase(), 0.3)];
    let y = 0.33;
    for (const stat of stats) {
      const words = stat.split(" "), half = words.length > 6 ? Math.ceil(words.length / 2) : words.length;
      for (const part of [words.slice(0, half), words.slice(half)]) if (part.length) lines.push(line(part.join(" "), (y += 0.02)));
    }
    return lines;
  };

  test("bütün özelliklerin Türkçesi var", () => {
    const missing = passives.flatMap((p) => p[1]).filter((s) => !translateLine(s).translated);
    expect(missing).toEqual([]);
  });

  test("ağaçtaki düğümler adından, özelliklerinden ve sayılarından tanınır", () => {
    const sample = passives.filter((_, i) => i % 40 === 0);
    for (const p of sample) {
      const card = passiveFromScreen(screen(p), passives);
      expect([card?.name, card?.sections[0].map((r) => r.source)]).toEqual([p[0], p[1]]);
    }
  });

  test("okuma hatasına dayanır, başka ekranda pasif bulmaz", () => {
    const oasis = passives.find((p) => p[0] === "Oasis")!;
    const blurred = screen(oasis).map((l) => ({ ...l, text: l.text.replace("Recovery", "Recouery").replace("Charms", "Chanms") }));
    expect(passiveFromScreen(blurred, passives)).toMatchObject({ name: "Oasis", chips: [{ text: "Keystone Pasif" }] });
    const clipped = [line("DEFENCES", 0.3), line("0% increased Armour, Evasion and Enerw", 0.33), line("Shield", 0.35)];
    expect(passiveFromScreen(clipped, passives)?.sections[0][0].source).toBe("10% increased Armour, Evasion and Energy Shield");
    expect(passiveFromScreen([line("Oasis", 0.3), line("Bir sohbet yazısı", 0.33)], passives)).toBeUndefined();
  });
});

describe("ekranda eksik kalan kartlar", () => {
  const passives: Passive[] = read("public/data/passives.json");
  const atlas: { nodes: Passive[]; lines: Record<string, string> } = read("public/data/atlas-tr.json");
  addTemplates(read("public/data/map-tr.json").lines);
  addTemplates(atlas.lines);
  addGemLines(read("public/data/gem-lines-tr.json"));
  const line = (text: string, x: number, y: number, width: number): ScreenLine => ({ text, x, y, left: x - width / 2, height: 0.015 });

  test("Atlas ağacının bütün satırları Türkçe", () => {
    const rows = atlas.nodes.flatMap((n) => n[1]).map(translateLine);
    expect(rows.filter((r) => !r.translated || r.kind !== "stat" || r.text.includes("#")).map((r) => r.source)).toEqual([]);
  });

  test("OCR'ın bölüp farklı yükseklikte verdiği satır sırasıyla birleşir", () => {
    const screen = [line("Projectile Damage", 0.52, 0.4, 0.06), line("Projectiles deal 15% increased", 0.45, 0.4421, 0.1), line("age with Hits against", 0.54, 0.4445, 0.07), line("mies within 2m", 0.61, 0.4425, 0.05)];
    expect(passiveFromScreen(screen, passives)?.sections[0][0].source).toBe("Projectiles deal 15% increased Damage with Hits against Enemies within 2m");
  });

  test("yükseliş yetenekleri açıklamasıyla tanınır", () => {
    const names: GemName[] = read("public/data/gem-names.json"), texts = Object.entries(read("public/data/gems-tr.json") as Record<string, string>);
    const card = cardFromScreen([
      line("CADIGAN'S MASTERWORK", 0.27, 0.21, 0.1), line("You are accompanied by a Masterwork Verisium Sentry that grants you", 0.36, 0.34, 0.28),
      line("random Runic Modifiers. The Modifiers granted change randomly", 0.36, 0.36, 0.26), line("between areas.", 0.36, 0.39, 0.06),
      line("51% CHANCE TO GRANT ONE RUNIC MODIFIER", 0.36, 0.42, 0.18),
    ], names, texts)!;
    expect(card.name).toBe("Cadigan's Masterwork");
    expect(card.sections.flat().map((r) => r.text)).toContain("%51 şansla bir Runik Özellik verir");
    expect(names.every(([, at]) => at < texts.length)).toBe(true);
  });

  test("tanınmayan kartta farenin yakınındaki satırlar çevrilir, uzaktakiler çevrilmez", () => {
    const screen = [line("SOME UNKNOWN THING", 0.5, 0.3, 0.1), line("10% increased Projectile Damage", 0.5, 0.33, 0.14), line("Qwerty asdf zxcv", 0.5, 0.35, 0.1), line("+20 to maximum Life", 0.5, 0.37, 0.08)];
    const card = linesNearCursor(screen, [0.5, 0.42])!;
    expect(card.name).toBe("Some Unknown Thing");
    expect(card.sections[0].map((r) => r.translated)).toEqual([true, false, true]);
    expect(linesNearCursor(screen, [0.95, 0.9])).toBeUndefined();
    expect(linesNearCursor([line("Bir sohbet yazısı burada", 0.5, 0.4, 0.1)], [0.5, 0.4])).toBeUndefined();
  });
});

describe("oyunun resmî metinleri", () => {
  const game = new GameText([
    ["Your inventory is full.", "Envanterin dolu."], ["Inventory", "Envanter"], ["{0} hours", "{0} saat"], ["{0} has joined the party.", "{0} gruba katıldı."],
    ["The seal is broken, exile. Whatever slept beneath the monastery is awake now, and it will not sleep again until it has fed.", "Mühür kırıldı, sürgün. Manastırın altında uyuyan her neyse uyandı ve karnı doymadan bir daha uyumayacak."],
  ]);
  const line = (text: string, x: number, y: number, left = x - 0.1): ScreenLine => ({ text, x, y, left, height: 0.015 });

  test("satırlara bölünmüş ve hatalı okunan diyalog bulunur", () => {
    const lines = ["The seaI is broken, exi1e. Whatever slept", "beneath the monastery is awake now, and it", "wil not sleep again until it has fed.", "Inventory"];
    expect(game.find(lines, 0)).toMatchObject({ size: 3, row: { translated: true, text: expect.stringMatching(/^Mühür kırıldı/) } });
    expect(game.find(lines, 3)?.row.text).toBe("Envanter");
    // Kaydırılmış diyalogun ortası
    expect(game.find(["beneath the monastery is awake now, and it", "will not sleep again until"], 0)?.row.text).toMatch(/^Mühür/);
    expect(game.find(["WTB mageblood 50 div whisper me"], 0)).toBeUndefined();
  });

  test("sayı ve ad yerine konur", () => {
    expect(game.find(["12 hours"], 0)?.row.text).toBe("12 saat");
    expect(game.find(["Ana has joined the party."], 0)?.row.text).toBe("Ana gruba katıldı.");
  });

  test("farenin altındaki yazı seçilir, tanınmayan olduğu gibi alınır", () => {
    const screen = [line("Inventory", 0.2, 0.2), line("Your inventory is full.", 0.6, 0.7), line("some player chat here", 0.9, 0.1)];
    expect(linesNearCursor(screen, [0.2, 0.2], game)?.sections[0].map((r) => r.text)).toEqual(["Envanter"]);
    expect(linesNearCursor(screen, [0.6, 0.7], game)?.sections[0].map((r) => r.text)).toEqual(["Envanterin dolu."]);
    expect(textUnderCursor(screen, [0.9, 0.1])?.sections[0]).toEqual([{ source: "some player chat here", text: "some player chat here", translated: false }]);
    expect(textUnderCursor(screen, [0.4, 0.4])).toBeUndefined();
    expect([isTranslatable("some player chat"), isTranslatable("satılık kılıç"), isTranslatable("12:45 %")]).toEqual([true, false, false]);
  });
});

describe("ödül fiyatları", () => {
  const row = { y: 0, amount: 1, exalted: 17.85, divine: 0.061, thin: false, pending: null };
  test("birim, basamak ve belirsizlik", () => {
    expect(rewardText(row, "tr")).toBe("17,9 ex");
    expect(rewardText({ ...row, exalted: 0.83, thin: true }, "en")).toBe("~0.8 ex");
    expect(rewardText({ ...row, exalted: 0.034 }, "tr")).toBe("0,03 ex");
    expect(rewardText({ ...row, exalted: 438, divine: 1.5 }, "tr")).toBe("1,5 div");
    expect(rewardText({ ...row, amount: null }, "tr")).toBe("tanesi 17,9 ex");
    expect(rewardText({ ...row, exalted: null, divine: null }, "tr")).toBe("fiyat yok");
    expect(rewardText({ ...row, exalted: null, divine: null, pending: 0 }, "tr")).toBe("aranıyor…");
    expect(rewardText({ ...row, exalted: null, divine: null, pending: 3 }, "tr")).toBe("sırada: 3");
  });
});

describe("önerilen özelliği pazarda arama", () => {
  const ring = "Item Class: Ring\nRarity: Rare\nBrood Loop\nRuby Ring\n--------\n+25% to Fire Resistance (implicit)\n+40 to maximum Life\n+12% to Cold Resistance\n--------\nCorrupted";
  const query = (lines: string[], text = ring) => {
    const found = wantedSearch(text, lines, 78, data, 10)!;
    return { ...found, query: buildQuery(found.search, "online").query };
  };

  test("yalnızca istenen özellik ve seviye aranır, takılı item'ınkiler işaretsiz durur", () => {
    const { query: q, search, missing } = query(["+21% to Chaos Resistance"]);
    expect(missing).toEqual([]);
    expect(q.stats).toEqual([{ type: "and", filters: [{ id: "explicit.stat_2923486259", value: { min: 18 } }] }]);
    expect(q.filters).toMatchObject({ type_filters: { filters: { category: { option: "accessory.ring" }, rarity: { option: "nonunique" } } }, req_filters: { filters: { lvl: { max: 78 } } } });
    expect(q).not.toHaveProperty("type");
    expect(search.filters.filter((f) => !f.on).map((f) => f.label)).toContain("+40 to maximum Life");
  });

  test("iki satırlık özelliğin ikisi de aranır, takılı item'daki eşi tekrarlanmaz", () => {
    const { query: q, search } = query(["+21% to Chaos Resistance", "+60 to maximum Life"]);
    expect((q.stats[0] as { filters: unknown[] }).filters).toHaveLength(2);
    expect(search.filters.filter((f) => f.label.endsWith("to maximum Life"))).toHaveLength(1);
  });

  test("maliyet: yeni özellik şart, takılı item'ınkilerden en az N tanesi", () => {
    const { search, own, max } = keepingSearch(wantedSearch(ring, ["+21% to Chaos Resistance"], 78, data, 10)!, 1);
    expect([own, max]).toEqual([2, 2]);
    const stats = (keep: number) => buildQuery({ ...search, keep }, "online").query.stats as Array<{ type: string; value?: unknown; filters: Array<{ id: string }> }>;
    expect(stats(1)[0].filters.map((f) => f.id)).toEqual(["explicit.stat_2923486259"]);
    expect(stats(1)[1]).toMatchObject({ type: "count", value: { min: 1 } });
    expect(stats(1)[1].filters).toHaveLength(2);
    expect(stats(0)).toHaveLength(1);
  });

  test("oyunun araya koyduğu görünmez karakter özelliği tanınmaz yapmaz", () => {
    const line = "20(15-25)% increased Quantity of \u200BExpedition Logbooks dropped by Runic Monsters in Map";
    const item = parseItem(`Item Class: Tablet\nRarity: Rare\nPhoenix Invocation\nExpedition Tablet\n--------\nItem Level: 81\n--------\n{ Suffix Modifier "of Knowledge" (Tier: 1) }\n${line}`, data)!;
    const made = createSearch(item, 0);
    expect(made.unmatched).toEqual([]);
    expect(made.filters.find((f) => f.kind === "stat")).toMatchObject({ ids: ["explicit.stat_1083387327"], min: 20 });
    expect(toTurkish(line)).toBe("Haritada Runik canavarların düşürdüğü Expedition Logbook miktarı %20(15-25) artar");
    // Temel adı da aranan her özellik kadar ağırdır.
    const body = buildQuery(search("RareItem"), "securable");
    expect(weight({ ...body, query: { ...body.query, type: "Ring" } })).toBe(weight({ ...body, query: { ...body.query, type: undefined } }) + 5);
  });

  test("site ağır aramayı geri çevirmesin diye arama hafifletilir", () => {
    // Sitenin bildirdiği değerler: 95 geçti, bütün özellikler (110) geçmedi.
    const all = (name: string) => { const s = search(name); s.filters.forEach((f) => (f.on = true)); return s; };
    expect(weight(buildQuery(search("MagicItem"), "securable"))).toBe(60);
    expect(weight(buildQuery(all("RareItem"), "securable"))).toBe(120);
    for (const name of Object.keys(texts).filter((n) => parseItem(texts[n], data))) {
      const { search: light, dropped } = fitSearch(all(name));
      expect(weight(lightQuery(light, "securable")), name).toBeLessThanOrEqual(100);
      expect(light.filters.filter((f) => f.on).length + dropped.length).toBe(light.filters.length);
    }
    // Sığan aramaya dokunulmaz.
    expect(fitSearch(search("RareItem")).dropped).toEqual([]);
    // Satıcı birleştirmesi bırakılınca sığıyor, özellik kapanmıyor.
    const fits = all("RareItem");
    fits.filters.find((f) => f.label === "requiredLevel")!.on = false;
    expect(fitSearch(fits).dropped).toEqual([]);
    // Gereken seviye de seçilince sığmaz; önce item seviyesi bırakılır, seçilen gereken seviye kalır.
    const left = fitSearch(all("RareItem")).dropped;
    expect(left[0].label).toBe("itemLevel");
    expect(left.some((f) => f.label === "requiredLevel")).toBe(false);
    // Kullanıcının eklediği özellik kalır.
    const mine = all("ItemAllTheModifierTypes");
    mine.filters.at(-1)!.added = true;
    const { search: light, dropped } = fitSearch(mine);
    expect(dropped.length).toBeGreaterThan(0);
    expect(light.filters.at(-1)!.on).toBe(true);
  });

  test("yüzde sonradan değişince sınırlar da değişir, elle yazılan kalır", () => {
    for (const name of ["RareItem", "ArmourHighValueRareItem", "UniqueItem"]) {
      for (const percent of [0, 25]) {
        const changed = search(name, 10);
        setPercent(changed, percent);
        const plain = (s: typeof changed) => s.filters.map(({ key, min, max, on }) => ({ key, min, max, on }));
        expect(plain(changed)).toEqual(plain(search(name, percent)));
      }
    }
    const mine = search("RareItem");
    const [typed, other] = mine.filters.filter((f) => f.loosen);
    Object.assign(typed, { min: 7, typed: true });
    setPercent(mine, 0);
    expect(typed.min).toBe(7);
    // 69,84 ekranda 70 görünür; arama item'ın kendisini kaçırmasın diye 69'dan başlar.
    expect(other.value! - other.min!).toBeLessThan(1.01);
  });

  test("bilinen fiyat okunur yazılır", () => {
    const price = { divine: 0.02, exalted: 7.04, thin: false, more: false, at: 0 };
    expect(knownText(price)).toBe("7 ex");
    expect(knownText({ ...price, divine: 12.34, more: true })).toBe("12,3 div+");
    expect(knownText({ ...price, exalted: 0.041, thin: true })).toBe("~0,04 ex");
  });

  test("bekleme süresi okunur yazılır", () => {
    expect([duration(45), duration(600), duration(61)]).toEqual(["45 sn", "10 dk", "1 dk 1 sn"]);
  });

  test("maliyet: yeterli ilan çıkan en sıkı arama seçilir", async () => {
    const search = (totals: number[]) => async (keep: number) => ({ total: totals[keep] });
    expect((await mostKept(5, search([900, 400, 60, 8, 1, 0])))?.keep).toBe(3);
    expect((await mostKept(2, search([2, 1, 0])))?.keep).toBe(0);
    expect(await mostKept(3, search([0, 0, 0, 0]))).toBeUndefined();
    expect((await mostKept(0, search([5])))?.keep).toBe(0);
  });

  test("maliyet: ortanca fiyat ve bütçe", () => {
    const rates = { divine: 1, exalted: 0.01 };
    expect(medianPrice([{ amount: 1, currency: "exalted" }, { amount: 3, currency: "divine" }, { amount: 50, currency: "exalted" }, { amount: 1, currency: "?" }], rates)).toBe(0.5);
    expect(medianPrice([], rates)).toBeUndefined();
    const items = [{ cost: 5, loss: 0.3 }, { cost: 4, loss: 0.1 }, { cost: 2, loss: 0.15 }];
    expect(cheapestCut(items, 11)).toEqual([]);
    expect(cheapestCut(items, 7)).toEqual([1]);
    expect(cheapestCut(items, 1)).toEqual([0, 1, 2]);
  });

  test("sitede olmayan özellik bildirilir", () => {
    expect(query(["Turns into a frog"]).missing).toEqual(["Turns into a frog"]);
  });
});

describe("omen ve para birimi açıklamaları", () => {
  const omen = `Item Class: Omen
Rarity: Currency
Uhtred's Saga
--------
Stack Size: 1/10
--------
While this item is active in your inventory your next Logbook
guarantees an Uhtred encounter in the revealed Biome
--------
Right click this item in your inventory to set it to be active. This item is consumed when triggered.`;

  test("Uhtred's Saga'nın bütün satırları Türkçe", () => {
    const rows = cardFromText(omen, []).sections.flat();
    expect(rows.every((r) => r.translated)).toBe(true);
    expect(rows.map((r) => r.text)).toContain("Bu item envanterinde etkinken bir sonraki Logbook'un, açılan Biome'da Uhtred karşılaşmasını garanti eder");
    expect(rows.at(-1)).toMatchObject({ text: "Etkinleştirmek için envanterindeyken bu item'a sağ tıkla. Etkisi gerçekleşince bu item tükenir.", kind: "hint" });
  });

  test("satır sonunun yeri fark etmez, ayrı özellikler birleşmez", () => {
    const text = "Bu item envanterinde etkinken bir sonraki Chaos Orb yalnızca Ön Ek özelliklerini kaldırır";
    expect(translateLines(["While this item is active in your inventory your next", "Chaos Orb will remove only prefix modifiers"]).map((l) => l.text)).toEqual([text]);
    expect(translateLines(["While this item is active in your inventory", "your next Chaos Orb will", "remove only prefix modifiers"]).map((l) => l.text)).toEqual([text]);
    expect(translateLines(["Armour: (27-42)% increased Armour, Evasion and Energy Shield", "Belt: +(254-304) to Stun Threshold"]).map((l) => l.text))
      .toEqual(["Zırh: Zırh, Kaçınma ve Enerji Kalkanı %(27-42) artar", "Kemer: Sersemleme Eşiği +(254-304)"]);
  });

  test("tanınmayan cümle yarım çevrilmez, zırh değeri değer olarak kalır", () => {
    expect(translateLines(["Right click this item in your inventory to set it to be active. Then dance."])[0].translated).toBe(false);
    expect(translateLines(["Armour: 245 (augmented)"])[0].kind).toBe("prop");
  });
});

describe("denemeler ve terim kutuları", () => {
  const trials: { nodes: Passive[]; lines: Record<string, string> } = read("public/data/trials-tr.json");
  const keywords: { terms: Term[]; lines: Record<string, string> } = read("public/data/terms-tr.json");
  addTemplates(trials.lines);
  addDescriptions(keywords.lines);
  const line = (text: string, y: number, x = 0.5): ScreenLine => ({ text, x, y, left: x - text.length * 0.0015, height: 0.015 });
  /** Terim kutusu: ortalı başlık ve satırlara bölünmüş paragraflar */
  const box = ([name, texts]: Term, top = 0.1, x = 0.5) => {
    const rows = texts.flatMap((t) => t.match(/.{1,60}(?:\s|$)/g) ?? []);
    return [line(name, top, x), ...rows.map((r, i) => line(r.trim(), top + 0.03 + i * 0.018, x))];
  };

  test("bütün satırların Türkçesi var", () => {
    const rows = [...trials.nodes.flatMap((n) => n[1]), ...keywords.terms.flatMap((t) => t[1])].map(translateLine);
    expect(rows.filter((r) => !r.translated || r.text.includes("#")).map((r) => r.source)).toEqual([]);
  });

  test("Boon, Affliction ve deneme özellikleri tanınır", () => {
    const screen = [line("Weakened Flesh", 0.3), line("25% less Maximum Honour", 0.33)];
    expect(passiveFromScreen(screen, trials.nodes)).toMatchObject({ name: "Weakened Flesh", chips: [{ text: "Affliction" }], sections: [[{ translated: true }]] });
  });

  test("Sekhemas oda kartı, ekran görüntüsündeki gibi", () => {
    const card = linesNearCursor([line("ESCAPE TRIAL", 0.18), line("Awards Gold Key", 0.31), line("Afflicts you with Weakened Flesh on Entry", 0.365), line("25% less Maximum Honour", 0.42)].map((l) => ({ ...l, height: 0.05 })), [0.5, 0.6])!;
    expect([card.name, card.sections[0].map((r) => r.text)]).toEqual(["Escape Trial", ["Altın Anahtar verir", "Girince Weakened Flesh verir (Affliction)", expect.stringContaining("Onur")]]);
  });

  test("terim kutuları adından ve açıklamasından tanınır", () => {
    const missed = keywords.terms.filter((_, i) => i % 9 === 0).filter((t) => t[1].join("").length > 25).filter((t) => {
      const [found] = termsFromScreen(box(t), keywords.terms);
      return found?.name !== t[0] || found.rows[0].source !== t[1][0];
    });
    expect(missed.map((t) => t[0])).toEqual([]);
  });

  test("terimler asıl kartın altına eklenir, yan yana olsa da karışmaz", () => {
    const [honour, bleeding] = ["Honour", "Bleeding"].map((n) => keywords.terms.find((t) => t[0] === n)!);
    const main = [line("Weakened Flesh", 0.02), line("25% less Maximum Honour", 0.05)];
    const screen = [...main, ...box(honour, 0.1, 0.4), ...box(bleeding, 0.105, 0.62)];
    const found = termsFromScreen(screen, keywords.terms);
    expect(found.map((f) => f.name)).toEqual(["Honour", "Bleeding"]);
    expect(withoutTerms(screen, found)).toEqual(main);
    const card = withTerms(passiveFromScreen(screen, trials.nodes), found)!;
    expect([card.name, card.sections.length, card.sections[1][0].source, card.sections[2][0].source]).toEqual(["Weakened Flesh", 3, "Honour", "Bleeding"]);
    expect(withTerms(undefined, found)).toMatchObject({ name: "Honour", chips: [{ text: "Terim" }] });
    const ring = cardFromText("Item Class: Rings\nRarity: Rare\nDoom Loop\nRuby Ring\n--------\nItem Level: 80", []);
    expect(withTerms(ring, found)).toMatchObject({ name: "Doom Loop", sections: [...ring.sections, [{ source: "Honour" }, {}, {}, {}], expect.anything()] });
    // Adı geçip açıklaması olmayan terim kutu değildir.
    expect(termsFromScreen([line("Honour", 0.3), line("Bir sohbet yazısı", 0.33)], keywords.terms)).toEqual([]);
  });
});

describe("atlas, waystone ve tablet yazıları", () => {
  const { contents, lines }: { contents: Array<[string, string[]]>; lines: Record<string, string> } = read("public/data/map-tr.json");
  addTemplates(lines);
  const line = (text: string, y: number, left = 0.4): ScreenLine => ({ text, y, left, x: left + text.length * 0.003, height: 0.02 });
  /** Kart gibi: başlık, uzun cümle iki satıra bölünmüş, çevrede başka harita adları */
  const card = ([name, stats]: [string, string[]], top = 0.3) => {
    const out = [line("Bastille", 0.9, 0.1), line("Sinkhole", 0.28, 0.85), line(name, top)];
    let y = top + 0.03;
    for (const stat of stats) {
      const words = stat.split(" "), half = words.length > 9 ? Math.ceil(words.length / 2) : words.length;
      for (const part of [words.slice(0, half), words.slice(half)]) if (part.length) out.push(line(part.join(" "), (y += 0.025)));
    }
    return out;
  };

  test("bütün harita simgeleri tanınır ve Türkçesi vardır", () => {
    for (const content of contents) {
      const found = mapFromScreen(card(content), contents);
      expect([found?.name, found?.sections.flat().map((r) => r.source)]).toEqual([content[0], content[1]]);
      expect(found!.sections.flat().filter((r) => !r.translated)).toEqual([]);
    }
  });

  test("Mirage of Riches, gerçek ekran görüntüsünden okunduğu gibi", () => {
    // Başlığın ve açıklamanın baş harfleri açık pencerenin altında kalmış
    const screen = [line("rage of Riches", 0.29), line("i ment dropped by monsters is replaced with other items", 0.39), line("Port", 0.9, 0.65)];
    expect(mapFromScreen(screen, contents)).toMatchObject({ name: "Mirage of Riches", sections: [[{ text: "Canavarların düşürdüğü ekipmanlar başka item'larla değişir" }]] });
    expect(mapFromScreen([line("Port", 0.3), line("Bastille", 0.5)], contents)).toBeUndefined();
  });

  test("aynı kartta iki içerik varsa ikisi de gösterilir", () => {
    const [a, b] = ["Mirage of Riches", "Power of Faith"].map((n) => contents.find((c) => c[0] === n)!);
    const found = mapFromScreen([...card(a, 0.3), ...card(b, 0.45)], contents)!;
    expect(found.sections.map((s) => s.at(-1)!.text)).toEqual(["Canavarların düşürdüğü ekipmanlar başka item'larla değişir", "Fazladan 3 Shrine var"]);
  });

  test("aynı cümle haritada, bölgede ve haritalarında diye yazılsa da tanınır", () => {
    const text = (s: string) => translateLines(s.split("\n")).map((l) => l.text);
    for (const s of ["Map contains 3 additional Shrines", "Area contains 3 additional Shrines", "Your Maps contain 3 additional Shrines"]) expect(text(s)).toEqual(["Haritada fazladan 3 Shrine var"]);
    expect(text("Adds Abysses to a Map\n10 uses remaining")).toEqual(["Haritaya Abyss'ler ekler", "10 kullanım kaldı"]);
    expect(text("Players and their Minions deal no damage for 3 out of every 10 seconds")).toEqual(["Her 10 saniyenin 3 saniyesinde oyuncular ve Minyonları hasar vermez"]);
    expect(text("-10% maximum Player Resistances")).toEqual(["Oyuncuların maksimum Dirençleri -%10"]);
  });
});

test("İngilizce olmayan item metni ayırt edilir", () => {
  expect(isForeignItem("Başka dilde başlık\r\n--------\r\nözellik")).toBe(true);
  expect(isForeignItem("Item Class: Bows\n--------\nx")).toBe(false);
  expect(isForeignItem("rastgele yazı")).toBe(false);
});

test("unique işaretinin yazısı", () => {
  const mark = { x: 0, y: 0, w: 1, h: 1, ground: false, coin: false, name: "Headhunter", divine: 296.9, exalted: 112000, more: false, thin: false, choices: 1 };
  expect(uniqueText(mark, "tr")).toBe("297 div");
  expect(uniqueText({ ...mark, ground: true }, "tr")).toBe("297 div · Headhunter");
  expect(uniqueText({ ...mark, more: true, thin: true, divine: 13 }, "tr")).toBe("~13 div+");
  expect(uniqueText({ ...mark, ground: true, choices: 4 }, "tr")).toBe("297 div olabilir · Headhunter");
});

test("harita özellikleri listeden yalnızca haritalara eklenebilir", () => {
  expect(findStats(statChoices(data), "canavar etkinliği", "Map")[0].filter.path).toBe("map_filters.map_magic_monsters");
  expect(findStats(statChoices(data), "canavar etkinliği", "Ring").some((c) => c.filter.path)).toBe(false);
});

test("gereken seviye Ctrl+D aramasında seçilebilir", () => {
  const s = search("WandRareItem");
  const level = s.filters.find((f) => f.label === "requiredLevel")!;
  expect(level).toMatchObject({ on: false, value: 90, max: 90 });
  expect(buildQuery(s, "any").query.filters).not.toHaveProperty("req_filters");
  level.on = true;
  level.min = 60;
  expect(buildQuery(s, "any").query.filters.req_filters).toEqual({ filters: { lvl: { min: 60, max: 90 } } });
  expect(search("RareWithImplicit").filters.find((f) => f.label === "requiredLevel")?.value).toBe(45);
});

test("relic özellikleri sitedeki kendi grubunda aranır", () => {
  const relic = `Item Class: Relics
Rarity: Magic
Reinforced Urn Relic of Travel
--------
Item Level: 80
--------
{ Prefix Modifier "Reinforced" (Tier: 1) }
+20(20-22)% to Honour Resistance
{ Suffix Modifier "of Travel" (Tier: 1) }
10(7-10)% increased Movement Speed
{ Suffix Modifier "x" (Tier: 1) }
Bosses deal 10(10-8)% reduced Damage
--------
Place this item on the Relic Altar at the start of the Trial of the Sekhemas`;
  const item = parseItem(relic, data)!;
  const s = createSearch(item, 10);
  expect(s.unmatched).toEqual([]);
  const stats = s.filters.filter((f) => f.kind === "stat");
  expect(stats.map((f) => f.ids![0].split(".")[0])).toEqual(["sanctum", "sanctum", "sanctum"]);
  expect(stats.map((f) => [f.min, f.max])).toEqual([[18, undefined], [9, undefined], [undefined, -9]]);
  const all = statChoices(data);
  expect(findStats(all, "honour resistance", "Relic")[0].filter.ids).toEqual(["sanctum.stat_2287831219"]);
  expect(toFilter(findStats(all, "movement speed", "Relic")[0], data, { category: "Relic", rarity: "Magic" }).ids).toEqual(["sanctum.stat_1416455556"]);
  expect(findStats(all, "honour", "Ring").some((c) => c.tag === "sanctum")).toBe(false);
});
