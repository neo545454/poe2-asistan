/**
 * Omen, para birimi, rün, anahtar ve görev item'larının açıklamaları.
 * Oyun bu cümleleri yeni item'larda aynı kalıpla kurduğu için metinler tek tek değil, kalıp olarak çevrilir.
 * Orb, omen, yer ve kişi adları İngilizce kalır.
 */
type Stat = (text: string) => string | undefined;
type Rule = [RegExp, (...groups: string[]) => string | undefined];

const rule = (pattern: string, make: Rule[1]): Rule => [new RegExp(`^${pattern}$`, "i"), make];
const key = (s: string) => s.toLowerCase();

/** "… sol tıkla" cümlesinde tıklanan şey */
const CLICKED: Record<string, string> = {
  "item": "bir item'a", "normal item": "Normal bir item'a", "magic item": "Büyülü bir item'a", "rare item": "Nadir bir item'a", "unique item": "Eşsiz bir item'a",
  "normal or magic item": "Normal veya Büyülü bir item'a", "magic or rare item": "Büyülü veya Nadir bir item'a", "unidentified item": "tanımlanmamış bir item'a",
  "corrupted item": "Bozulmuş bir item'a", "corrupted gem": "Bozulmuş bir Gem'e", "corrupted rare jewellery item": "Bozulmuş, Nadir bir takıya",
  "equipable non-unique item": "kuşanılabilen, Eşsiz olmayan bir item'a", "item containing socketed augments": "içinde takılı Augment olan bir item'a",
  "skill gem": "bir Yetenek Gem'ine", "kalguuran skill gem": "bir Kalguuran Yetenek Gem'ine", "soul core": "bir Soul Core'a", "tablet": "bir Tablete", "map": "bir haritaya", "waystone": "bir Waystone'a",
  "jewel": "bir Mücevhere", "rare jewel": "Nadir bir Mücevhere", "rare time-lost jewel": "Nadir bir Time-Lost Mücevhere", "flask": "bir Şişeye", "charm": "bir Tılsıma",
  "martial weapon": "bir dövüş silahına", "wand, staff or sceptre": "bir Değnek, Asa veya Kudret Asasına", "martial weapon, wand, staff or armour": "bir dövüş silahı, Değnek, Asa veya zırha",
  "armour": "bir zırha", "armour or belt": "bir zırha veya Kemere", "weapon or quiver": "bir silaha veya Sadağa", "ring or amulet": "bir Yüzüğe veya Kolyeye", "amulet or ring": "bir Kolyeye veya Yüzüğe",
  "castle": "bir Castle'a", "runic remnant": "bir Runik Kalıntıya", "strongbox": "bir Strongbox'a", "endgame world area": "bir oyun sonu bölgesine",
  "endgame world area affected by at least 100% deliriousness": "en az %100 Deliriousness etkisindeki bir oyun sonu bölgesine",
};

/** "… uygular / bozar" cümlesinde etkilenen item türü; tamlama ekiyle */
const OF: Record<string, string> = {
  "amulet, ring or belt": "Kolye, Yüzük veya Kemer", "armour": "Zırh", "jewel": "Mücevher", "waystone": "Waystone", "weapon or quiver": "Silah veya Sadak",
  "weapon": "Silah", "amulet or belt": "Kolye veya Kemer", "amulet or ring": "Kolye veya Yüzük", "armour item": "Zırh", "armour or belt": "Zırh veya Kemer", "ring or amulet": "Yüzük veya Kolye",
};

const QUALITY: Record<string, string> = {
  "martial weapon": "Dövüş silahının", "skill gem": "Yetenek Gem'inin", "flask": "Şişenin", "map": "Haritanın", "ring or amulet": "Yüzüğün veya Kolyenin",
  "wand, staff or sceptre": "Değnek, Asa veya Kudret Asasının", "armour": "Zırhın",
};

const KINDS: Record<string, string> = {
  "armour, evasion and energy shield": "Zırh, Kaçınma ve Enerji Kalkanı", attack: "Saldırı", attribute: "Nitelik", caster: "Büyü", chaos: "Kaos", cold: "Soğuk", fire: "Ateş",
  lightning: "Yıldırım", life: "Can", mana: "Mana", minion: "Minyon", physical: "Fiziksel", speed: "Hız",
};

const SLOTS: Record<string, string> = {
  amulet: "Kolye", armour: "Zırh", belt: "Kemer", "body armour": "Gövde Zırhı", boots: "Çizme", bow: "Yay", "caster weapon": "Büyücü Silahı", crossbow: "Arbalet", equipment: "Ekipman",
  focus: "Odak", gloves: "Eldiven", helmet: "Miğfer", jewellery: "Takı", mace: "Topuz", "martial weapon": "Dövüş Silahı", "melee weapon": "Yakın Dövüş Silahı", quarterstaff: "Dövüş Asası",
  "one handed melee weapon": "Tek El Yakın Dövüş Silahı", "two handed melee weapon": "Çift El Yakın Dövüş Silahı", quiver: "Sadak", "ranged weapon": "Menzilli Silah", ring: "Yüzük",
  sceptre: "Kudret Asası", shield: "Kalkan", spear: "Mızrak", staff: "Asa", talisman: "Tılsım Silahı", trap: "Tuzak", wand: "Değnek", weapons: "Silah", weapon: "Silah", jewel: "Mücevher",
  ruby: "Ruby", sapphire: "Sapphire", emerald: "Emerald", diamond: "Diamond",
};

const AFFIX = (s: string) => (/^pre/i.test(s) ? "Ön Ek" : "Son Ek");
const COUNT: Record<string, string> = { one: "1", two: "2", five: "5" };
const RARITY: Record<string, string> = { normal: "Normal", magic: "Büyülü", rare: "Nadir", "normal or magic": "Normal veya Büyülü" };
const ELEMENTS = (s: string) => s.split(/, | or /i).map((e) => KINDS[key(e)]).join(", ").replace(/, ([^,]+)$/, " veya $1");
const GRANTED: Record<string, string> = {
  "": "", "weapon set ": "Silah Seti ", "atlas ": "Atlas ", "abyss atlas ": "Abyss Atlas ", "arbiter atlas ": "Arbiter Atlas ", "breach atlas ": "Breach Atlas ", "delirium atlas ": "Delirium Atlas ",
  "expedition atlas ": "Expedition Atlas ", "map boss atlas ": "Harita Boss'u Atlas ", "ritual atlas ": "Ritual Atlas ",
};
const points = (n: string, kind = "") => COUNT[key(n)] && GRANTED[key(kind)] !== undefined ? `${COUNT[key(n)]} ${GRANTED[key(kind)]}Pasif Puanı` : undefined;

/** Omen'in sıradaki orb'a yaptırdığı iş */
const ORB_EFFECTS: Rule[] = [
  rule("remove only (prefix|suffix|desecrated) modifiers", (x) => `yalnızca ${key(x) === "desecrated" ? "Desecrated" : AFFIX(x)} özelliklerini kaldırır`),
  rule("remove the lowest level modifier", () => "en düşük seviyeli özelliği kaldırır"),
  rule("remove two modifiers", () => "iki özellik kaldırır"),
  rule("add only (prefix|suffix) modifiers", (x) => `yalnızca ${AFFIX(x)} özelliği ekler`),
  rule("add two random modifiers", () => "rastgele iki özellik ekler"),
  rule("add a modifier of the same type as an existing modifier on the item", () => "item'daki bir özellikle aynı türden bir özellik ekler"),
  rule("result in the maximum number of (prefix|suffix) modifiers", (x) => `olabilecek en fazla sayıda ${AFFIX(x)} özelliği verir`),
  rule("replace all modifiers on a waystone with modifiers that do not grant (.+)", (x) => {
    const what = ({ "item rarity": "Item Nadirliği", "monster effectiveness": "Canavar Etkinliği", "monster rarity": "Canavar Nadirliği", "pack size": "Grup Boyutu" } as Record<string, string>)[key(x)];
    return what && `Waystone'daki bütün özellikleri ${what} vermeyen özelliklerle değiştirir`;
  }),
  rule("consume all catalyst quality to increase the chance of the corresponding type of modifier", () => "bütün Catalyst kalitesini harcayıp o türden özellik gelme şansını artırır"),
  rule("replace all modifiers on the item creating an item with up to (\\d+) unrevealed modifiers and corrupting the item", (n) => `item'daki bütün özellikleri değiştirir; item'da en fazla ${n} açılmamış özellik olur ve item bozulur`),
  rule("guarantee a random (\\w+) modifier", (x) => `rastgele bir ${x} özelliğini garanti eder`),
  rule("only reroll implicit modifiers", () => "yalnızca Örtük özellikleri yeniden belirler"),
  rule("not destroy the item", () => "item'ı yok etmez"),
  rule("upgrade the item to a random unique of the same item class", () => "item'ı aynı türden rastgele bir Eşsiz item'a yükseltir"),
  rule("always result in change", () => "her zaman bir değişiklik yapar"),
];

const OMENS: Rule[] = [
  rule("your next divine orb used on a rare item will sanctify it", () => "Nadir bir item'da kullandığın bir sonraki Divine Orb onu Kutsar (Sanctify)"),
  rule("your next (weapon or jewellery )?desecration attempt will (.+)", (on, x) => with_(ORB_EFFECTS, x, (e) => `bir sonraki ${on ? "Silah veya Takı " : ""}Desecration denemen ${e}`)),
  rule("your next alloy, perfect or corrupted essence will (.+)", (x) => with_(ORB_EFFECTS, x, (e) => `bir sonraki Alloy, Perfect Essence veya Corrupted Essence ${e}`)),
  rule("your next ([\\w' ]*orb(?: of \\w+)?) will (.+)", (orb, x) => with_(ORB_EFFECTS, x, (e) => `bir sonraki ${orb} ${e}`)),
  rule("your next logbook guarantees an? (.+) encounter in the revealed biome", (x) => `bir sonraki Logbook'un, açılan Biome'da ${x} karşılaşmasını garanti eder`),
  rule("your next logbook adds special modifiers to revealed grand expedition areas", () => "bir sonraki Logbook'un, açılan Grand Expedition bölgelerine özel özellikler ekler"),
  rule("the next time you reveal desecrated modifiers you can reroll the options once", () => "Desecrated özellikleri bir sonraki açışında seçenekleri bir kez yenileyebilirsin"),
  rule("the next possessed monster you kill will release and manifest all azmeri spirits", () => "öldürdüğün bir sonraki ele geçirilmiş (Possessed) canavar, içindeki bütün Azmeri Ruhlarını serbest bırakıp ortaya çıkarır"),
  rule("the next rogue exile you encounter will summon an ally", () => "karşılaştığın bir sonraki Rogue Exile bir müttefik çağırır"),
  rule("the next shrine you click on will grant an additional effect", () => "tıkladığın bir sonraki Shrine bir etki daha verir"),
  rule("the next strongbox you click on will be reopenable", () => "tıkladığın bir sonraki Strongbox yeniden açılabilir olur"),
  rule("your next gamble purchase will have a (\\d+)% chance of costing no gold and not consuming this omen", (n) => `bir sonraki kumar alışverişin %${n} şansla Altın harcamaz ve bu Omen'i tüketmez`),
  rule("your next sold item's gold value will be incorrectly assessed by the vendor", () => "satacağın bir sonraki item'ın Altın değerini satıcı yanlış hesaplar"),
  rule("fully recover your life, mana and energy shield when you reach low life", () => "Canın düşük seviyeye inince Can, Mana ve Enerji Kalkanın tamamen dolar"),
  rule("fully recover your flask and charm charges when you reach low life", () => "Canın düşük seviyeye inince Şişe ve Tılsım Yüklerin tamamen dolar"),
  rule("prevent (\\d+)% of experience loss when you die", (n) => `öldüğünde Deneyim kaybının %${n} kadarını önler`),
];

const RULES: Rule[] = [
  rule("while this item is active in your inventory,? (.+)", (x) => with_(OMENS, x, (e) => `Bu item envanterinde etkinken ${e}`)),
  rule("right click this item then left click (?:on )?(?:an? )?(.+?) to (apply|open|corrupt) (?:it|them)", (x, does) => CLICKED[key(x)]
    && `${({ apply: "Uygulamak", open: "Açmak", corrupt: "Bozmak" } as Record<string, string>)[key(does)]} için bu item'a sağ, ardından ${CLICKED[key(x)]} sol tıkla`),
  rule("can only apply to skill gems with fewer than (\\d) support gem sockets", (n) => `Yalnızca ${n} taneden az Destek Gem'i yuvası olan Yetenek Gem'lerine uygulanır`),
  rule("place into an empty augment socket in an? (.+?) to apply its effect to that item", (x) => {
    const where = ({ "weapon or armour": "Bir silahın veya zırhın", "body armour": "Bir Gövde Zırhının", weapon: "Bir silahın", armour: "Bir zırhın" } as Record<string, string>)[key(x)];
    return where && `${where} boş Augment Yuvasına yerleştirince etkisini o item'a uygular`;
  }),

  rule("removes a random modif(?:i)?er and augments a rare (.+?) with a new (guaranteed|random)( crafted fractured| fractured crafted| crafted| fractured)? modifier", (on, how, mark) => {
    const what = ({ item: "Nadir bir item'dan", "caster weapon": "Nadir bir Büyücü Silahından", "martial weapon": "Nadir bir dövüş silahından", "basic jewel": "Nadir, sıradan bir Mücevherden", "time-lost jewel": "Nadir bir Time-Lost Mücevherden" } as Record<string, string>)[key(on)];
    const marks = [/crafted/i.test(mark ?? "") && "Crafted", /fractured/i.test(mark ?? "") && "Fractured"].filter(Boolean).join(" ");
    return what && `${what} rastgele bir özelliği kaldırır, yerine ${key(how) === "random" ? "rastgele" : "garantili"} yeni bir ${marks && `${marks} `}özellik ekler`;
  }),
  rule("removes a random modifier from an item", () => "Item'dan rastgele bir özelliği kaldırır"),
  rule("augments a (magic|rare) item with a new random modifier", (r) => `${RARITY[key(r)]} bir item'a rastgele yeni bir özellik ekler`),
  rule("upgrades a (normal or magic|normal|magic) item to a (magic|rare) item(?:, adding| with) (a guaranteed|\\d+)( random)? modifiers?", (a, b, n, r) =>
    `${RARITY[key(a)]} bir item'ı ${/^\d/.test(n) ? `${n} ${r ? "rastgele " : ""}özellikle` : "garantili bir özellikle"} ${RARITY[key(b)]} item'a yükseltir`),
  rule("upgrades a corruption enchantment on a rare (.+?) and removes a random modifier", (x) => OF[key(x)] && `Nadir ${OF[key(x)]} üzerindeki bir Bozulma Büyüsünü yükseltir ve rastgele bir özelliği kaldırır`),
  rule("upgrades a kalguuran skill gem to level (\\d+)", (n) => `Bir Kalguuran Yetenek Gem'ini ${n}. Seviyeye yükseltir`),
  rule("upgrades the skills on an item to level (\\d+)", (n) => `Item'daki Yetenekleri ${n}. Seviyeye yükseltir`),
  rule("sets a skill gem to have (\\d) support gem sockets", (n) => `Bir Yetenek Gem'inin Destek Gem'i yuvası sayısını ${n} yapar`),
  rule("desecrates a rare (.+?)( with a chance for otherworldly modifiers)?", (x, other) => OF[key(x)] && `Nadir ${OF[key(x)]} üzerinde Desecrate yapar${other ? "; Otherworldly özellik gelme şansı vardır" : ""}`),
  rule("adds quality that enhances (.+?) modifiers on a (jewel|ring or amulet)", (x, on) => KINDS[key(x)] && `${key(on) === "jewel" ? "Mücevherdeki" : "Yüzük veya Kolyedeki"} ${KINDS[key(x)]} özelliklerini güçlendiren kalite ekler`),
  rule("adds quality that enhances (.+?) modifiers on a (jewel|ring or amulet) replaces other quality types", (x, on) => KINDS[key(x)] && `${key(on) === "jewel" ? "Mücevherdeki" : "Yüzük veya Kolyedeki"} ${KINDS[key(x)]} özelliklerini güçlendiren kalite ekler. Diğer kalite türlerinin yerine geçer`),
  rule("improves the quality of an? (.+?)(?:, exceeding maximum quality by up to (\\d+)% with a chance of corrupting it)?", (x, n) =>
    QUALITY[key(x)] && `${QUALITY[key(x)]} kalitesini artırır${n ? `; en yüksek kaliteyi %${n} kadar aşabilir ama item'ı bozma ihtimali vardır` : ""}`),
  rule("applies a (greater |perfect )?(bloodmark|forgemark) in place of a (suffix |prefix )?modifier of your choice on an? (.+)", (size, mark, affix, x) =>
    OF[key(x)] && `${OF[key(x)]} üzerinde seçtiğin bir ${affix ? `${AFFIX(affix)} ` : ""}özelliğin yerine ${size ?? ""}${mark} koyar`),
  rule("apply an upgrading forgemark to a modifier of your choice on an? (.+?), allowing you to upgrade the tier of the modifier at the reforging bench", (x) =>
    OF[key(x)] && `${OF[key(x)]} üzerinde seçtiğin bir özelliğe Upgrading Forgemark koyar; bu özelliğin kademesini Reforging Bench'te yükseltebilirsin`),
  rule("transforms a random (.+?) resistance modifier on an item to an equivalent (\\w+) resistance modifier", (from, to) =>
    KINDS[key(to)] && `Item'daki rastgele bir ${ELEMENTS(from)} Direnci özelliğini eşdeğer bir ${KINDS[key(to)]} Direnci özelliğine çevirir`),
  rule("increases and reductions to (\\w+) and (\\w+) damage in radius are transformed to apply to (\\w+) damage", (a, b, to) =>
    KINDS[key(a)] && KINDS[key(b)] && KINDS[key(to)] && `Yarıçaptaki ${KINDS[key(a)]} ve ${KINDS[key(b)]} Hasarı artış ve azalışları ${KINDS[key(to)]} Hasarına uygulanır`),
  rule("grants \\+(\\d+) to maximum spirit", (n) => `Verir: Maksimum Ruh +${n}`),
  rule("grants (\\d+)% increased maximum life and mana", (n) => `Verir: Maksimum Can ve Mana %${n} artar`),
  rule("a stack of (\\d+) shards becomes an? (.+)", (n, x) => `${n} parça birleşince 1 ${x} olur`),
  rule("combine (\\d+) splinters to create an? (.+)", (n, x) => `${n} Splinter birleşince 1 ${x} olur`),
  rule("used to open (bronze|silver|gold) caches within the trials", (x) => `Sınavlardaki ${x} Cache'leri açmak için kullanılır`),
  rule("(?:grants|right-click to (?:apply the tattoo directly to your body and )?gain) (one|two|five) (.*?)passive skill points?", (n, kind) => join(points(n, kind), "verir")),
  rule("right-click to apply the tattoo directly to your body and gain a bonus", () => "Dövmeyi vücuduna işleyip bir bonus kazanmak için sağ tıkla"),
  rule("(?:right-click|right click) to gain (one|two|five) (.*?)passive skill points?", (n, kind) => join(points(n, kind), "kazanmak için sağ tıkla")),
  rule("right-click to read the warden's book and gain (one|two|five) (.*?)passive skill points?", (n, kind) => join(points(n, kind), "veren Warden's Book'u okumak için sağ tıkla")),
  rule("sacrifice this heart at the proper ritual site to gain (one|two|five) (.*?)passive skill points?", (n, kind) => join(points(n, kind), "kazanmak için bu Kalbi doğru ayin yerinde kurban et")),
  rule("right-click to receive (?:a|the) blessing (?:from|of the) (.+)", (x) => `${x} tarafından kutsanmak için sağ tıkla`),
  rule("can be placed in a door in (.+)", (x) => `${x} içindeki bir kapıya yerleştirilebilir`),
  rule("required to reveal (?:the )?(.+) on the atlas", (x) => `Atlas'ta ${x} bölgesini açmak için gerekir`),
];

// Tek sayı (12) veya aralık (10-15)
const V = String.raw`([+-]?\(?\d[\d.–-]*\)?)`;
RULES.push(
  rule(`${V} to strength, dexterity or intelligence`, (n) => `Güç, Çeviklik veya Zekâ ${n}`),
  rule(`${V}% increased strength, dexterity or intelligence`, (n) => `Güç, Çeviklik veya Zekâ %${n} artar`),
  rule(`${V}% of physical damage from hits taken as chaos damage`, (n) => `Vuruşlardan alınan Fiziksel Hasarın %${n} kadarı Kaos Hasarı olarak alınır`),
  rule(`recover ${V} runic ward when (a charm is used|you block)`, (n, when) => `${/charm/i.test(when) ? "Tılsım kullanılınca" : "Bloklayınca"} ${n} Runik Koruma geri kazanırsın`),
  rule(`critical hits with this weapon inflicts? corrupted blood on hit equal to ${V}% of damage dealt`, (n) => `Bu silahla kritik vuruşlar, verilen hasarın %${n} kadarı Corrupted Blood uygular`),
  rule(`empowered spells inflict corrupted blood on hit equal to ${V}% of damage dealt`, (n) => `Güçlendirilmiş Büyüler vuruşta, verilen hasarın %${n} kadarı Corrupted Blood uygular`),
  rule(`${V}% chance to gain nature's archon when your plants overgrow`, (n) => `Bitkilerin aşırı büyüyünce %${n} şansla Nature's Archon kazanırsın`),
  rule(`${V}% chance for skills to retain ${V}% of glory on use`, (n, kept) => `Yeteneklerin kullanılınca %${n} şansla Şanın %${kept} kadarını korur`),
  rule(`tempest bells are destroyed after an additional ${V} hits`, (n) => `Tempest Bell'ler ${n} vuruş daha dayanır`),
  rule("lightning damage from hits also contributes to flammability and ignite magnitudes", () => "Vuruşların Yıldırım Hasarı, Yanıcılık ve Tutuşturma büyüklüğüne de katkıda bulunur"),
);

const FIXED: Record<string, string> = {
  "Right click this item in your inventory to set it to be active": "Etkinleştirmek için envanterindeyken bu item'a sağ tıkla",
  "This item is consumed when triggered": "Etkisi gerçekleşince bu item tükenir",
  "Only one Omen can be triggered from combat in each instance": "Her bölgede savaş sırasında yalnızca bir Omen tetiklenebilir",
  "Shift click to unstack": "Yığını ayırmak için Shift ile tıkla",
  "Once socketed it cannot be retrieved but can be replaced by other Augment items": "Takıldıktan sonra geri alınamaz ama yerine başka bir Augment takılabilir",
  "May only be used once per Strongbox": "Her Strongbox'ta yalnızca bir kez kullanılabilir",
  "Current modifiers are retained and a new one is added": "Mevcut özellikler korunur, yenisi eklenir",
  "Current modifiers are not retained": "Mevcut özellikler korunmaz",
  "Magic items can have up to two random modifiers": "Büyülü item'larda en fazla iki rastgele özellik olabilir",
  "Rare items can have up to six random modifiers": "Nadir item'larda en fazla altı rastgele özellik olabilir",
  "Can only be used on items at or above maximum quality": "Yalnızca kalitesi en yüksekte veya üzerinde olan item'larda kullanılabilir",
  "Cannot be used on Fractured items": "Kırıklı (Fractured) item'larda kullanılamaz",
  "Mirrored copies cannot be modified": "Kopyalanmış item'lar değiştirilemez",
  "Corrupted items cannot be modified again": "Bozulmuş item'lar bir daha değiştirilemez",
  "Replaces other quality types": "Diğer kalite türlerinin yerine geçer",
  "Can be used at The Withered Willow to Instil Amulets with a Notable Passive Skill": "The Withered Willow'da bir Kolyeye Önemli Pasif eklemek (Instil) için kullanılabilir",
  "Adds a Viridian Wildwood to a Map and all Maps connected to it": "Bir haritaya ve ona bağlı bütün haritalara Viridian Wildwood ekler",
  "Adds the Simulacrum to a Map": "Bir haritaya Simulacrum ekler",
  "Adds a kill threshold to a Corrupted Rare Jewellery item, when threshold is met Siphons a random modifier and improves the numeric values of other modifiers": "Bozulmuş, Nadir bir takıya öldürme hedefi ekler; hedefe ulaşınca rastgele bir özelliği emer ve diğer özelliklerin sayılarını yükseltir",
  "Adds an Augment Socket to a Martial Weapon, wand, staff or Armour": "Dövüş silahına, Değneğe, Asaya veya zırha bir Augment Yuvası ekler",
  "Allows an item to foresee the result of the next Currency item used on it": "Item'da kullanılacak bir sonraki para biriminin sonucunu önceden gösterir",
  "Modifying the item in any way removes the ability to foresee": "Item'da herhangi bir değişiklik yapılınca bu önizleme kaybolur",
  "Apply a Bloodmoon to a Castle, draining the garrison power over time": "Bir Castle'a Bloodmoon uygular; garnizonun gücü zamanla azalır",
  "Creates a Mirrored copy of an item": "Bir item'ın Kopyalanmış (Mirrored) eşini oluşturur",
  "Destroys an Equipment item, returning any non Socket-Bound Augments socketed in it": "Bir ekipmanı yok eder; içindeki yuvaya bağlı (Socket-Bound) olmayan Augment'ları geri verir",
  "Fracture a random modifier on a rare item with at least 4 Fracturable modifiers, locking it in place": "Kilitlenebilir en az 4 özelliği olan Nadir bir item'da rastgele bir özelliği Fracture eder; o özellik artık değişmez",
  "Identifies an item": "Bir item'ı tanımlar",
  "Immediately start a Runic Remnant Encounter with a random Runic Inscription": "Rastgele bir Runic Inscription ile hemen bir Runik Kalıntı karşılaşması başlatır",
  "Modifies a Corrupted Equipment or Jewel item unpredictably or destroys it": "Bozulmuş bir ekipmanı veya Mücevheri öngörülemez biçimde değiştirir ya da yok eder",
  "Modifies a Corrupted Skill Gem unpredictably or destroys it": "Bozulmuş bir Yetenek Gem'ini öngörülemez biçimde değiştirir ya da yok eder",
  "Modifies a Soul Core unpredictably, with a chance to destroy it": "Bir Soul Core'u öngörülemez biçimde değiştirir; yok etme ihtimali vardır",
  "Modifies a Tablet unpredictably and Corrupts it": "Bir Tableti öngörülemez biçimde değiştirir ve bozar",
  "Modifies an item unpredictably and Corrupts it": "Bir item'ı öngörülemez biçimde değiştirir ve bozar",
  "Opens an unopened Strongbox allowing it to be opened an additional time": "Açılmamış bir Strongbox'ı açar; Strongbox bir kez daha açılabilir",
  "Randomises the numeric values of modifiers on an item": "Item'daki özelliklerin sayılarını yeniden rastgele belirler",
  "Replaces up to 2 modifiers on a Corrupted Vaal Unique": "Bozulmuş bir Vaal Eşsiz item'ında en fazla 2 özelliği değiştirir",
  "Replaces other Uniques with a Corrupted Unique of the same Item Class": "Diğer Eşsiz item'ları aynı türden Bozulmuş bir Eşsiz item ile değiştirir",
  "Unpredictably either upgrades a Normal item to Unique rarity or destroys it": "Normal bir item'ı ya Eşsiz yapar ya da yok eder; sonucu önceden bilinmez",
  "Can be repaired at the Verisium Anvil": "Verisium Anvil'de onarılabilir",
  "Can be used at the Verisium Anvil to forge a new Unique item": "Verisium Anvil'de yeni bir Eşsiz item dövmek için kullanılabilir",
  "Can be used at the Verisium Anvil to transform Equipment": "Verisium Anvil'de ekipman dönüştürmek için kullanılabilir",
  "Can be used at the Verisium Anvil to transform Unique items": "Verisium Anvil'de Eşsiz item dönüştürmek için kullanılabilir",
  "Can be spent at Vendors": "Satıcılarda harcanabilir",
  "This item is no longer usable": "Bu item artık kullanılamaz",
  "A discarded Avian feather with an unknown purpose": "Ne işe yaradığı bilinmeyen, atılmış bir kuş tüyü",
  "Grants an Event Point": "Bir Etkinlik Puanı verir",

  "Used automatically when condition is met": "Koşulu gerçekleşince kendiliğinden kullanılır",
  "Can only hold charges while in belt": "Yalnızca kemerdeyken Yük tutar",
  "Refill at Wells or by killing monsters": "Kuyularda veya canavar öldürerek dolar",
  "Right click to drink": "İçmek için sağ tıkla",
  "Can only be equipped if you are wielding a Bow": "Yalnızca elinde Yay varken kuşanılabilir",
  "Place this item on the Relic Altar at the start of the Trial of the Sekhemas": "Trial of the Sekhemas'ın başındaki Relic Altar'a yerleştir",

  "Attach five of this item to the effigy in Caer Tarth to be able to perform the Rite of the Nameless": "Rite of the Nameless'ı yapabilmek için bu item'dan beş tanesini Caer Tarth'taki kuklaya tak",
  "Attach this item to the effigy in Caer Tarth to be able to perform the Rite of the Nameless": "Rite of the Nameless'ı yapabilmek için bu item'ı Caer Tarth'taki kuklaya tak",
  "Bring this proof of your victory to Aoife in Caer Tarth": "Zaferinin bu kanıtını Caer Tarth'taki Aoife'ye götür",
  "Bring this to the Dreamer in the Monastery of the Keepers": "Bunu Monastery of the Keepers'taki Dreamer'a götür",
  "Bring this to the Mirror in the Withered Willow": "Bunu Withered Willow'daki Aynaya götür",
  "Bring to the apex of the Tower of Origins": "Tower of Origins'in tepesine götür",
  "Can be brought to Dannig in the Ruins of Kingmarch": "Ruins of Kingsmarch'taki Dannig'e götürülebilir",
  "Can be brought to Dannig in the Ruins of Kingsmarch": "Ruins of Kingsmarch'taki Dannig'e götürülebilir",
  "Can be combined with the Origin Cradle within the Tower of Origins": "Tower of Origins içinde Origin Cradle ile birleştirilebilir",
  "Can be combined with the Origin Spark within the Tower of Origins": "Tower of Origins içinde Origin Spark ile birleştirilebilir",
  "Can be exchanged with Oswald in Ziggurat Encampment": "Ziggurat Encampment'taki Oswald ile takas edilebilir",
  "Can be exchanged with Rog in Kingsmarch": "Kingsmarch'taki Rog ile takas edilebilir",
  "Can be placed in the door at the end of the Trial of Chaos to challenge the Trialmaster": "Trialmaster'a meydan okumak için Trial of Chaos'un sonundaki kapıya yerleştirilebilir",
  "Can be placed in the mouth of the Bloodbound Guardians in the Sanguar Sanctuary": "Sanguar Sanctuary'deki Bloodbound Guardian'ların ağzına yerleştirilebilir",
  "Consumed via the Atlas at a Logbook Expedition Node": "Atlas'taki bir Logbook Expedition noktasında kullanılır",
  "Take this item to Dannig in your Hideout to open portals to an expedition": "Keşif gezisine portal açmak için bu item'ı sığınağındaki Dannig'e götür",
  "Creates an object in your hideout": "Sığınağında bir nesne oluşturur",
  "Keeps track of the number of White, Yellow, Red, and Tier 17 Maps you have completed": "Tamamladığın Beyaz, Sarı, Kırmızı ve Kademe 17 haritaların sayısını tutar",
  "Grants access to a Sealed Vault on the Atlas": "Atlas'ta bir Sealed Vault'a giriş sağlar",
  "Place in the Map Device alongside a Waystone to access a Sealed Vault": "Sealed Vault'a girmek için bir Waystone ile birlikte Harita Cihazına yerleştir",
  "Open a Reliquary portal by using this item at The Reliquary Vault": "The Reliquary Vault'ta kullanınca bir Reliquary portalı açar",
  "Can only be used once": "Yalnızca bir kez kullanılabilir",
  "Something awaits you in the Well": "Kuyuda seni bekleyen bir şey var",
  "Take this item to The Temple of Chaos to participate in a Trial of Chaos": "Trial of Chaos'a katılmak için bu item'ı The Temple of Chaos'a götür",
  "Take this item to the Relic Altar at the Trial of the Sekhemas": "Bu item'ı Trial of the Sekhemas'taki Relic Altar'a götür",
  "Take this item to the Relic Altar in the Trial of the Sekhemas to enter": "Girmek için bu item'ı Trial of the Sekhemas'taki Relic Altar'a götür",
  "Right click this item to view details of the Trials in progress": "Devam eden Sınavların ayrıntılarını görmek için bu item'a sağ tıkla",
  "Take this item to the Trial of the Sekhemas": "Bu item'ı Trial of the Sekhemas'a götür",
  "Right-click to listen to Balbala": "Balbala'yı dinlemek için sağ tıkla",
  "Travel to the Ruins of Kingsmarch and speak to Makoru to reach the Fallen Star where this item can be used": "Ruins of Kingsmarch'a gidip Makoru ile konuş; bu item, ulaşacağın Fallen Star'da kullanılır",

  "A Book of Skill": "Bir Yetenek Kitabı",
  "A Book of Specialisation": "Bir Uzmanlaşma Kitabı",
  "A Core of Skill": "Bir Yetenek Çekirdeği",
  "An altar in the Valley of the Titans awaits a sign": "Valley of the Titans'taki bir sunak işaret bekliyor",
  "Have this in your inventory when you undertake the ritual": "Ayini yaparken bu envanterinde olsun",
  "Necessary to dig at the proper site": "Doğru yerde kazı yapmak için gerekir",
  "Necessary to ritually sacrifice a Heart at the proper site": "Doğru yerde bir Kalbi ayinle kurban etmek için gerekir",
  "Notches in the side await a connection": "Yanındaki çentikler bir bağlantı bekliyor",
  "Return this to Zarka to help recreate the Horn of the Vastiri": "Horn of the Vastiri'nin yeniden yapılmasına yardım için bunu Zarka'ya götür",
  "Right click this item then left click to place it": "Yerleştirmek için bu item'a sağ, ardından istediğin yere sol tıkla",
  "Right-click to be bestowed with the Headmaster's Wisdom": "Headmaster'ın Bilgeliğini almak için sağ tıkla",
  "Right-click to break the skull and release the energies within": "Kafatasını kırıp içindeki enerjileri serbest bırakmak için sağ tıkla",
  "Right-click to crush it, undoing the Crone's curse": "Ezip Crone'un lanetini bozmak için sağ tıkla",
  "Right-click to drink it": "İçmek için sağ tıkla",
  "Right-click to drink the Venom Draught": "Venom Draught'u içmek için sağ tıkla",
  "Right-click to drink the vial and claim the energies within": "Şişeyi içip içindeki enerjileri almak için sağ tıkla",
  "Right-click to embrace the gift and claim the energies within": "Armağanı kabul edip içindeki enerjileri almak için sağ tıkla",
  "Right-click to imbue yourself with ancient Kalguuran power": "Kadim Kalguuran gücünü almak için sağ tıkla",
  "Right-click to shatter The Flame Core to release the captured souls": "The Flame Core'u parçalayıp hapsolmuş ruhları serbest bırakmak için sağ tıkla",
  "Take this Body Part to Ailith at the Monastery of the Keepers": "Bu parçayı Monastery of the Keepers'taki Ailith'e götür",
  "Take this Rune to Dannig in Kingsmarch to be forged into a Greater Rune of your choosing": "Seçtiğin bir Greater Rune'a dövülmesi için bu Rünü Kingsmarch'taki Dannig'e götür",
  "Take this Rune to Renly in Clearfell Encampment to be forged into a Rune of your choosing": "Seçtiğin bir Rüne dövülmesi için bu Rünü Clearfell Encampment'taki Renly'ye götür",
  "This Blank Tattoo can be brought to a Totem of Hinekora in Halls of the Dead": "Bu boş dövme Halls of the Dead'deki bir Totem of Hinekora'ya götürülebilir",
  "This Silver Coin can be exchanged with Navali in Halls of the Dead": "Bu gümüş para Halls of the Dead'deki Navali ile takas edilebilir",
  "This key can be used to unlock the Chapel Door in the Abandoned Prison": "Bu anahtar Abandoned Prison'daki Chapel Door'u açar",
  "This map piece can be given to Dannig in Kingsmarch": "Bu harita parçası Kingsmarch'taki Dannig'e verilebilir",
  "Travel to the Sandstorm and sound this Horn to open the way": "Kum fırtınasına git ve yolu açmak için bu Boruyu çal",
  "Use to gain Experience": "Kullanınca Deneyim kazandırır",
  "Used to excavate Buried Treasure": "Gömülü Hazineyi çıkarmak için kullanılır",

  // Öz (Essence) ve Alloy'ların verdiği, başka item'da görülmeyen özellikler
  "Allocates a random Notable Passive Skill": "Rastgele bir Önemli Pasif açar",
  "Upgrades Radius to Large": "Yarıçapı Büyük yapar",
  "On Corruption, Item gains two Enchantments": "Item bozulunca iki Büyü (Enchantment) kazanır",
  "Debilitate Enemies on Hit while you have an Emerald and a Sapphire socketed in your tree": "Ağacında bir Emerald ve bir Sapphire takılıyken vuruşta düşmanları güçsüzleştirir (Debilitate)",
  "Inflict Elemental Exposure on Hit while you have a Ruby and an Emerald socketed in your tree": "Ağacında bir Ruby ve bir Emerald takılıyken vuruşta Element Zafiyeti (Exposure) uygular",
  "Blind Enemies on Hit while you have a Ruby and a Sapphire socketed in your tree": "Ağacında bir Ruby ve bir Sapphire takılıyken vuruşta düşmanları kör eder",
  "Mark of the Abyssal Lord": "Mark of the Abyssal Lord",
};
const fixed = new Map(Object.entries(FIXED).map(([en, tr]) => [key(en), tr]));

const join = (a: string | undefined, b: string) => (a ? `${a} ${b}` : undefined);

function with_(rules: Rule[], text: string, make: (found: string) => string): string | undefined {
  const found = first(rules, text);
  return found && make(found);
}

function first(rules: Rule[], text: string): string | undefined {
  for (const [pattern, make] of rules) {
    const m = pattern.exec(text), found = m && make(...m.slice(1));
    if (found) return found;
  }
}

/**
 * Essence gibi item'lar yalnızca aralık yazar: "(21-26)% increased …". Özellik çevirisi sayıyla başlayan değer beklediği için
 * aralığın yerine geçici bir sayı konur. Son iki hanesi üst sınırdır; Türkçe ek ona göre uyar.
 */
const withRanges = (stat: Stat): Stat => (text) => {
  const ranges: string[] = [];
  const line = text.replace(/(?<![\d.)])\((\d[\d.]*)[-–](\d[\d.]*)\)/g, (all, _, top: string) =>
    `77${ranges.push(all) + 9}${top.replace(".", "").slice(-2).padStart(2, "0")}`);
  return stat(line)?.replace(/77(\d\d)\d\d/g, (all, at: string) => ranges[+at - 10] ?? all);
};

/** Oyunun birkaç satıra böldüğü açıklama. Yalnızca bilinen cümleler aranır; ayrı özellikler birbirine yapışmasın. */
export const joinedText = (input: string): string | undefined => itemText(input, () => undefined);

/** Tek satırı çevirir; satırın içindeki item özelliklerini `exact` çevirir. */
export function itemText(input: string, exact: Stat): string | undefined {
  const stat = withRanges(exact);
  const text = input.replace(/\s+/g, " ").trim();
  const slot = /^([A-Z][A-Za-z ,]+?)( Prefix| Suffix)?: (.+)$/.exec(text);
  if (slot) {
    const names = slot[1].split(/, | or /).map((s) => SLOTS[key(s)]);
    const what = names.every(Boolean) ? sentences(slot[3]) ?? stat(slot[3]) : undefined;
    return what && `${names.join(", ").replace(/, ([^,]+)$/, " veya $1")}${slot[2] ? ` (${AFFIX(slot[2].trim())})` : ""}: ${what}`;
  }
  const whole = sentences(text);
  if (whole) return whole;
  const grants = /^Grants (.+)$/i.exec(text)?.[1], what = grants && stat(grants);
  if (what) return `Verir: ${what}`;
  return /(?<![\d.)])\(\d/.test(text) ? stat(text) : undefined;
}

/** Bütün cümleleri tanınmayan metin çevrilmez; yarısı İngilizce kalmasın. */
function sentences(text: string): string | undefined {
  const out: string[] = [];
  for (const part of text.split(/(?<=\.) (?=[A-Z])/)) {
    const bare = part.replace(/\.$/, "");
    const found = fixed.get(key(bare)) ?? first(RULES, bare);
    if (!found) return;
    out.push(found + (bare === part ? "" : "."));
  }
  return out.join(" ");
}
