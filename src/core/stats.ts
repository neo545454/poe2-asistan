import { type Summary } from "../api";
import { language } from "../i18n";

/** PoB2'nin değer adları. Karşılığı olmayanlar İngilizce kalır. */
const NAMES: Record<string, string> = {
  "Active Minion Limit": "Etkin Minyon Sınırı", "AoE Radius": "Alan Yarıçapı", Armour: "Zırh", "Attack Rate": "Saldırı Hızı", "Attack/Cast Rate": "Saldırı/Büyü Hızı", "Cast Rate": "Büyü Hızı", "Cast Time": "Kullanma Süresi",
  "Aura Duration": "Aura Süresi", "Aura Effect Mod": "Aura Etkisi", "Average Burst Damage": "Ortalama Seri Hasar", "Average Damage": "Ortalama Hasar", "Average Hit": "Ortalama Vuruş",
  "Avg. Mines per Throw": "Atışta Mayın", "Avg. Traps per Throw": "Atışta Tuzak", "Bleed DPS": "Kanama DPS", "Block Chance": "Bloklama Şansı", "Spell Block Chance": "Büyü Bloklama Şansı", "Bounces Count": "Sekme Sayısı",
  "Burning Ground DPS": "Yanan Zemin DPS", "Caustic Ground DPS": "Aşındırıcı Zemin DPS", "Channel Time": "Yoğunlaşma Süresi", "Chaos Max Hit": "Dayanılan En Büyük Kaos Vuruşu", "Cold Max Hit": "Dayanılan En Büyük Soğuk Vuruşu",
  "Fire Max Hit": "Dayanılan En Büyük Ateş Vuruşu", "Lightning Max Hit": "Dayanılan En Büyük Yıldırım Vuruşu", "Elemental Max Hit": "Dayanılan En Büyük Element Vuruşu", "Phys Max Hit": "Dayanılan En Büyük Fiziksel Vuruş",
  "Chaos Resistance": "Kaos Direnci", "Cold Resistance": "Soğuk Direnci", "Fire Resistance": "Ateş Direnci", "Lightning Resistance": "Yıldırım Direnci",
  "Chaos Res. Over Max": "Sınırı Aşan Kaos Direnci", "Cold Res. Over Max": "Sınırı Aşan Soğuk Direnci", "Fire Res. Over Max": "Sınırı Aşan Ateş Direnci", "Lightning Res. Over Max": "Sınırı Aşan Yıldırım Direnci",
  "Combined DPS": "Birleşik DPS", "Combined Total Damage": "Birleşik Toplam Hasar", "Crit Chance": "Kritik Şansı", "Effective Crit Chance": "Gerçek Kritik Şansı", "Crit Multiplier": "Kritik Çarpanı", "Crit Bifurcate Chance": "Kritik Çatallanma Şansı",
  "Culling DPS": "İnfaz DPS", "Curse Effect Mod": "Lanet Etkisi", "Decay DPS": "Çürüme DPS", "Deflect Chance": "Saptırma Şansı", "Deflection Rating": "Saptırma", Devotion: "Adanmışlık",
  Strength: "Güç", Dexterity: "Çeviklik", Intelligence: "Zekâ", "Strength Required": "Gereken Güç", "Dexterity Required": "Gereken Çeviklik", "Intelligence Required": "Gereken Zekâ",
  "DoT DPS": "Zamana Yayılan DPS", "Total DoT DPS": "Toplam Zamana Yayılan DPS", "Full Dot DPS": "Tam Zamana Yayılan DPS", "Hit DPS": "Vuruş DPS", "Hit Rate": "Vuruş Hızı", "Hit Chance": "İsabet Şansı", "Uncap. Hit Chance": "Sınırsız İsabet Şansı",
  "ES Regen": "Enerji Kalkanı Yenilenmesi", "ES Recovery": "Enerji Kalkanı Geri Kazanımı", "Recoverable ES": "Geri Kazanılabilir Enerji Kalkanı", "ES Leech/On Hit Rate": "Enerji Kalkanı Emme/Vuruş Hızı", "ES Leech/Gain per Hit": "Vuruş Başına Enerji Kalkanı Emme",
  "ES Cost per second": "Saniyede Enerji Kalkanı Maliyeti", "Energy Shield": "Enerji Kalkanı", "Energy Shield Cost": "Enerji Kalkanı Maliyeti", "Effective Hit Pool": "Dayanıklılık (EHP)", "Effective Trigger Rate": "Tetiklenme Hızı", "Enemy Life Equivalent": "Düşman Canı Karşılığı",
  "Evade Chance": "Kaçınma Şansı", "Melee Evade Chance": "Yakın Dövüş Kaçınma Şansı", "Projectile Evade Chance": "Mermi Kaçınma Şansı", "Spell Evade Chance": "Büyü Kaçınma Şansı", "Spell Proj. Evade Chance": "Büyü Mermisi Kaçınma Şansı", "Evasion rating": "Kaçınma",
  "Firing Rate": "Atış Hızı", "Reload Time": "Doldurma Süresi", "Fork Count": "Çatallanma Sayısı", "Pierce Count": "Delme Sayısı", "Max Chain Count": "Zincirleme Sayısı", "Proj, Split Count": "Bölünme Sayısı", "Projectile Count": "Mermi Sayısı", "Proj. Speed Mod": "Mermi Hızı",
  "Full DPS": "Tam DPS", Guard: "Muhafaza", "Ignite DPS": "Tutuşturma DPS", "Impale DPS": "Saplama DPS", "Impale Damage": "Saplama Hasarı", "Damage inc. Impale": "Saplama Dahil Hasar", "Poison DPS": "Zehir DPS",
  "Item Quantity": "Item Miktarı", "Item Rarity": "Item Nadirliği", "Quantity Multiplier": "Adet Çarpanı",
  "Life Cost": "Can Maliyeti", "Life Cost per second": "Saniyede Can Maliyeti", "Life Leech/Gain per Hit": "Vuruş Başına Can Emme", "Life Leech/On Hit Rate": "Can Emme/Vuruş Hızı", "Life Leech Amount": "Can Emme Miktarı", "Life Leech Duration": "Can Emme Süresi",
  "Life Recoverable": "Geri Kazanılabilir Can", "Life Recovery": "Can Geri Kazanımı", "Life Regen": "Can Yenilenmesi", "Total Life": "Toplam Can", "Unreserved Life": "Ayrılmamış Can",
  "Mana Cost": "Mana Maliyeti", "Mana Cost per second": "Saniyede Mana Maliyeti", "Mana Leech/Gain per Hit": "Vuruş Başına Mana Emme", "Mana Leech/On Hit Rate": "Mana Emme/Vuruş Hızı", "Mana Leech Amount": "Mana Emme Miktarı", "Mana Leech Duration": "Mana Emme Süresi",
  "Mana Recovery": "Mana Geri Kazanımı", "Mana Regen": "Mana Yenilenmesi", "Total Mana": "Toplam Mana", "Unreserved Mana": "Ayrılmamış Mana", "MH Accuracy": "Ana El İsabeti", "OH Accuracy": "Yan El İsabeti",
  "Movement Speed Modifier": "Hareket Hızı", "Skill Movement Speed": "Yetenek Sırasında Hareket Hızı", "Net ES Recovery": "Net Enerji Kalkanı Geri Kazanımı", "Net Life Recovery": "Net Can Geri Kazanımı", "Net Mana Recovery": "Net Mana Geri Kazanımı", "Net Runic Ward Recovery": "Net Runik Koruma Geri Kazanımı", "Total Net Recovery": "Toplam Net Geri Kazanım",
  "Phys. Damage Reduction": "Fiziksel Hasar Azaltma", "Presence Radius": "Varlık Alanı Yarıçapı", Rage: "Öfke", "Rage Cost": "Öfke Maliyeti", "Rage Regen": "Öfke Yenilenmesi",
  "Runic Ward": "Runik Koruma", "Runic Ward Cost": "Runik Koruma Maliyeti", "Runic Ward Cost / s": "Saniyede Runik Koruma Maliyeti", "Runic Ward Recovery": "Runik Koruma Geri Kazanımı", "Runic Ward Regen": "Runik Koruma Yenilenmesi",
  "Secondary Duration": "İkincil Süre", "Skill Cooldown": "Bekleme Süresi", "Skill Duration": "Yetenek Süresi", "Reserve Duration": "Ayırma Süresi", "Stored Uses": "Biriken Kullanım",
  "Total DPS inc. Bleed": "Kanama Dahil DPS", "Total DPS inc. DoT": "Zamana Yayılan Hasar Dahil DPS", "Total DPS inc. Ignite": "Tutuşturma Dahil DPS", "Total DPS inc. Impale": "Saplama Dahil DPS", "Total DPS inc. Poison": "Zehir Dahil DPS",
  "Total Damage per Bleed": "Kanama Başına Hasar", "Total Damage per Ignite": "Tutuşturma Başına Hasar", "Total Damage per Poison": "Zehir Başına Hasar", "Total Degen": "Toplam Can Kaybı",
  "Total Spirit": "Toplam Ruh", "Unreserved Spirit": "Boştaki Ruh", "Totem Placement Time": "Totem Koyma Süresi", "Trap Cooldown": "Tuzak Bekleme Süresi", "Trap Throwing Time": "Tuzak Atma Süresi", Tribute: "Haraç",
};
export const statName = (english: string): [turkish: string, english: string] => [NAMES[english] ?? english, english];

const SLOTS: Record<string, string> = {
  "Weapon 1": "Ana el", "Weapon 2": "Yan el", "Weapon 1 Swap": "Ana el (2. set)", "Weapon 2 Swap": "Yan el (2. set)", Helmet: "Kask", "Body Armour": "Gövde Zırhı", Gloves: "Eldiven", Boots: "Çizme",
  Amulet: "Kolye", "Ring 1": "Yüzük 1", "Ring 2": "Yüzük 2", "Ring 3": "Yüzük 3", Belt: "Kemer", "Flask 1": "Can Şişesi", "Flask 2": "Mana Şişesi",
};
export const slotName = (english: string) => (language === "en" ? english : SLOTS[english] ?? english.replace(/^Charm (\d)$/, "Tılsım $1").replace(/^(?:Socket #|Jewel )/, "Mücevher yuvası "));

type Value = number | null | undefined;
const locale = () => (language === "en" ? "en" : "tr");
const number = (value: number, digits: number) => value.toLocaleString(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits });

/** PoB2'nin biçimi: "d", ".1f", ".2f%%", ".2fs". Tam sayılar PoB2'deki gibi aşağı yuvarlanır. */
export function formatStat(value: Value, format: string): string {
  if (value === null || value === undefined) return "∞";
  const [, digits, unit] = /^\+?(?:\.(\d)f|d)(.*)$/.exec(format) ?? ["", "2", ""];
  const text = number(digits === undefined ? Math.trunc(value + 1e-9 * Math.sign(value)) : value, Number(digits ?? 0));
  return unit === "%%" ? (language === "en" ? `${text}%` : text.replace(/^(-?)/, "$1%")) : text + unit.replace("s", language === "en" ? "s" : " sn");
}

/** Tam DPS yalnızca PoB2'de seçilen yetenekler varsa doludur; yoksa ana yeteneğin (ve minyonlarının) DPS'i kullanılır. */
export function dps(before: Summary, after: Summary): [Value, Value] {
  if (before.FullDPS || after.FullDPS) return [before.FullDPS, after.FullDPS];
  return [mainDps(before), mainDps(after)];
}

/** Ana yeteneğin DPS'i, minyonlarınki dahil. */
export const mainDps = (s: Summary): Value => (s.CombinedDPS === null || s.MinionDPS === null ? null : (s.CombinedDPS ?? 0) + (s.MinionDPS ?? 0));

export function change(before: Value, after: Value): { text: string; direction: "up" | "down" | "" } {
  if (before === after || before === undefined || after === undefined) return { text: "", direction: "" };
  const old = before ?? Infinity, now = after ?? Infinity;
  if (Math.abs(now - old) < 0.001) return { text: "", direction: "" };
  const direction = now > old ? "up" : "down";
  if (!old || !Number.isFinite(old) || !Number.isFinite(now)) return { text: `${formatStat(before, ".0f")} → ${formatStat(after, ".0f")}`, direction };
  const percent = number(Math.abs((now / old - 1) * 100), 1);
  const sign = now > old ? "+" : "−";
  return { text: language === "en" ? `${sign}${percent}%` : `${sign}%${percent}`, direction };
}

/** Birlikte hesaplanan yeteneklerin tek tek DPS'i: ad, önce, sonra. Tek yetenek seçiliyse boştur. */
export const skillPairs = (before: Summary, after: Summary): Array<[name: string, before: Value, after: Value]> =>
  (before.skills ?? []).map(({ name, dps }) => [name, dps, after.skills?.find((s) => s.name === name)?.dps ?? 0]);
