import { invoke } from "@tauri-apps/api/core";
import type { Area } from "./core/card";
import type { ScreenLine } from "./core/screen";

export interface Settings {
  language: string;
  league: string;
  leagues: string[];
  price_hotkey: string;
  translate_hotkey: string;
  app_hotkey: string;
  range_percent: number;
  listing_status: string;
  /** Oyun üstündeki pencerenin yüzde boyutu */
  popup_size: number;
  /** Kalguuran Expedition ödüllerinin fiyatları panelin yanına yazılsın mı? */
  reward_prices: boolean;
  /** Ekranda görünen değerli unique'ler işaretlensin mi ve en az kaç exalted ederse? */
  unique_prices: boolean;
  unique_least: number;
  /** Expedition rotasının tuşları */
  survey_hotkey: string;
  detonator_hotkey: string;
  /** Tablet ya da Logbook'tan gelen yüzde uzaklık artışı */
  route_bonus: number;
  /** Patlayıcı uzaklığı, oyunda ölçülenin yüzdesi */
  route_reach: number;
  /** Tablet ya da Logbook'tan gelen yüzde patlama yarıçapı artışı */
  route_radius_bonus: number;
}
export interface PopupContent { mode: "price" | "translate"; text: string | null; screens: ScreenLine[][]; cursor: [x: number, y: number] }
/** `amount` okunamadıysa null olur ve değer tek tanesinindir. Fiyat bilinmiyorsa `exalted` null olur; `pending`: skill fiyatının arama sırası, 0 şu an aranıyor. */
export interface RewardRow { y: number; amount: number | null; exalted: number | null; divine: number | null; thin: boolean; pending: number | null; pick: boolean }
export interface RewardPrices { rows: RewardRow[]; font: number; left: boolean }
/** Ekrandaki değerli unique. `more`: başka hâli daha pahalı; `choices`: tanımlanmamış item kaç unique'ten biri olabilir (belliyse 1), o zaman fiyat en pahalısınındır */
export interface UniqueMark { x: number; y: number; w: number; h: number; ground: boolean; name: string; divine: number; exalted: number; more: boolean; thin: boolean; choices: number }
export interface UniqueMarks { marks: UniqueMark[]; font: number }
/** Expedition taşlarının sırası; yerlere "route-move" ile gelen kayma eklenince ekran pikseli çıkar. */
export interface RouteDrawing {
  scale: number;
  /** `order`: patlatma sırası, 1'den; `read`: rünleri okundu; `pick`: seçilecek ödül ve sonraki taşlara geçireceği rün */
  marks: Array<{ x: number; y: number; order: number | null; out: boolean; read: boolean; pick: [reward: string, rune: string | null] | null }>;
  start: [number, number] | null;
  note: { id: number; key: string; vars: Record<string, string | number> | null } | null;
}
/** Expedition sekmesindeki durum. `route`: sırası belli olan taşlar, sıra yoksa 0. `count`: ekranda okunan patlayıcı sayısı, okunmadıysa 0 */
export interface SurveyStatus { active: boolean; visible: boolean; percent: number; remnants: number; flags: number; chests: number; stones: number; route: number; count: number }
export type TradeError =
  | { kind: "rate_limit"; seconds: number }
  | { kind: "network" | "site"; message: string };

export interface SearchResult { id: string; total: number; result: string[] }
export interface Listing {
  listing: {
    indexed: string;
    price?: { amount: number; currency: string } | null;
    account: { name: string; online?: unknown };
  };
  item: {
    name?: string; typeLine?: string; ilvl?: number;
    properties?: Array<{ name: string; values: Array<[string, number]> }>;
    implicitMods?: Array<string | { description: string }>;
    explicitMods?: Array<string | { description: string }>;
  };
}
export interface ExchangeResult {
  id: string;
  total: number;
  result: Record<string, {
    listing: {
      indexed: string;
      account: { name: string };
      offers: Array<{ exchange: { currency: string; amount: number }; item: { amount: number; stock: number } }>;
    };
  }>;
}

export type Summary = Partial<Record<"FullDPS" | "CombinedDPS" | "MinionDPS" | "TotalEHP" | "Life" | "EnergyShield" | "Mana" | "Armour" | "Evasion" | "Spirit"
  | "FireResist" | "ColdResist" | "LightningResist" | "ChaosResist", number | null>> & {
  /** Birlikte hesaplanan yetenekler; tek yetenek seçiliyse yoktur */
  skills?: Array<{ name: string; dps: number | null }>;
};
export interface Character {
  class: string;
  ascendancy: string;
  level: number;
  /** Hesaba katılan yeteneklerin sıraları */
  chosen: number[];
  skillName?: string;
  skills: Array<{ index: number; label: string }>;
  items: Array<{ slot: string; name: string; rarity: string }>;
  stats: Summary;
  /** Önerilerle kurulan build; kullanıcının kendi karakterine dönülebilir */
  planned?: true;
  /** İzlenen PoB2 kaydı; time, kaydın zamanı */
  follow?: { name: string; time: number };
}
export interface SavedBuild { path: string; name: string; time: number }
/** Sonsuz değerler JSON'da null olur. */
export interface Difference { stat: string; label: string; format: string; before: number | null; after: number | null; better: boolean; minion?: true }
export interface SlotComparison { slot: string; label?: string; replaced?: string; rarity?: string; before: Summary; after: Summary; stats: Difference[] }
export interface Comparison {
  /** Şişe ve tılsımda fark, etkinken geçerlidir. */
  active?: true;
  unsupported: string[];
  slots: SlotComparison[];
}
export type Goal = "balanced" | "dps" | "ehp";
export interface PassiveNode { id: number; name: string; lines: string[]; notable?: true }
export type Effect = Pick<SlotComparison, "before" | "after" | "stats">;
/** Motorun önerisi; seçilince olduğu gibi geri gönderilir. */
interface Suggestion extends Effect { apply: { kind: "passive" | "support" | "item" } }
/** Seçilen önerilerin birlikte sonucu */
export interface Applied extends Effect {
  /** Birlikte uygulanamayanların 1'den başlayan sırası */
  skipped: number[];
  /** Item özelliklerinin eklendiği yuvalar; number, seçimdeki 1'den başlayan sıra */
  placed: Array<{ number: number; slot: string }>;
  /** Gereken yeni pasif puanı; eksiyse puan artar */
  points: number;
  attributes?: { name: string; count: number };
  problems: Array<"resist" | "attribute" | "reserve" | "cost">;
  code: string;
}
export interface PassiveChange extends Suggestion {
  apply: { kind: "passive"; add: number[]; remove: number[] };
  points: number;
  target: PassiveNode;
  add: PassiveNode[];
  freed?: number;
  remove?: PassiveNode[];
  /** Sökülenlerden birinin değerini PoB2 ölçemiyor */
  unmeasured?: true;
}
export interface TreeNode {
  id: number; x: number; y: number; name: string; lines: string[];
  kind: "small" | "attribute" | "notable" | "keystone" | "socket" | "start";
  /** Karakter bu pasifi almış */
  taken?: true;
}
/** Çizgiler: iki pasifin kimliği, yaysa dairenin ortası da */
export interface TreeData { nodes: TreeNode[]; edges: Array<[number, number, number?, number?]> }
/** skill: birkaç yetenek seçiliyse support hangisine takılacak */
export interface SupportChange extends Suggestion { gem: string; skill?: string; about?: string; replaced?: string; lineage?: true }
export interface ItemChange extends Suggestion { slots: string[]; affix: "Prefix" | "Suffix"; lines: string[] }
/** Önerilen özelliğin pazarda aranması: hangi yuvalar için, hangi satırlar */
export interface Wanted { lines: string[]; slots: string[]; equipped: Record<string, string>; level: number }
export interface Improvements {
  passives: { points: PassiveChange[]; swaps: PassiveChange[] };
  /** kept: katkısı ölçülemediği için değiştirilmeyen support'lar */
  supports: { supports: SupportChange[]; kept?: string[] };
  /** equipped: önerilen yuvalardaki item'ların oyundaki gibi metni */
  items: { items: ItemChange[]; equipped: Record<string, string> };
}
export interface PatchPage { title: string; content: string }
export interface PatchNotes { pages: PatchPage[]; offline: boolean }
export interface BuildError { code: string; message?: string }

export const api = {
  settings: () => invoke<Settings>("get_settings"),
  save: (settings: Settings) => invoke<void>("save_settings", { settings }),
  survey: (start: boolean) => invoke<void>("survey", { start }),
  surveyStatus: () => invoke<SurveyStatus>("survey_status"),
  leagues: () => invoke<{ result: Array<{ id: string; realm: string }> }>("get_leagues"),
  search: (league: string, body: unknown) => invoke<SearchResult>("trade_search", { league, body }),
  exchange: (league: string, body: unknown) => invoke<ExchangeResult>("trade_exchange", { league, body }),
  fetch: (ids: string[], query: string) => invoke<{ result: Array<Listing | null> }>("trade_fetch", { ids, query }),
  tradeSpare: () => invoke<boolean>("trade_spare"),
  /** Para birimlerinin divine cinsinden değeri */
  currencyRates: (league: string) => invoke<Record<string, number>>("currency_rates", { league }),
  build: () => invoke<Character | null>("get_build"),
  loadBuild: (code: string) => invoke<Character>("load_build", { code }),
  savedBuilds: () => invoke<SavedBuild[]>("saved_builds"),
  openPob2: () => invoke<boolean>("open_pob2"),
  openDiscord: () => invoke<void>("open_discord"),
  downloadPob2: () => invoke<void>("download_pob2"),
  followBuild: (path: string) => invoke<Character>("follow_build", { path }),
  buildSkills: (skills: number[]) => invoke<Character>("set_build_skills", { skills }),
  removeBuild: () => invoke<void>("remove_build"),
  compare: (item: string) => invoke<Comparison | null>("compare_item", { item }),
  improve: <P extends keyof Improvements>(part: P, goal: Goal) => invoke<Improvements[P]>("improve_build", { part, goal }),
  tree: () => invoke<TreeData>("passive_tree"),
  treeNode: (id: number) => invoke<PassiveChange>("passive_node", { id }),
  applyChanges: (changes: unknown[], goal: Goal) => invoke<Applied>("apply_build", { changes, goal }),
  adoptBuild: (code: string) => invoke<Character>("adopt_build", { code }),
  revertBuild: () => invoke<Character>("revert_build"),
  patches: () => invoke<PatchNotes>("patch_notes"),
  popup: () => invoke<PopupContent | null>("get_popup"),
  closePopup: () => invoke<void>("close_popup"),
  fitPopup: (height: number, area?: Area) => invoke<void>("fit_popup", { height, area }),
  openSite: (url: string) => invoke<void>("open_trade_site", { url }),
  announceUpdate: () => invoke<void>("announce_update"),
  update: (install: boolean) => invoke<string | null>("check_update", { install }),
};
