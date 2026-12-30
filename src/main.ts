import { listen } from "@tauri-apps/api/event";
import { type Character, type PopupContent, type RewardPrices, type RouteDrawing, type Settings, type SurveyStatus, type UniqueMarks, type Wanted, api } from "./api";
import type { Area } from "./core/card";
import { englishItem, englishScreens, loadData, loadDescriptions, loadGameText } from "./core/data";
import { type Key, setLanguage, t } from "./i18n";
import "./style.css";
import { h } from "./ui/dom";
import { showBuild, updateCharacter } from "./ui/build";
import { buildError } from "./ui/compare";
import { showMarket, showWanted, updateLeague } from "./ui/market";
import { refreshLeagues, showSettings } from "./ui/settings";
import { hotkeyButton } from "./ui/hotkey";
import { languageSwitch } from "./ui/language";
import { updateBanner } from "./ui/update";
import { hasNewPatch, loadPatches, showPatches } from "./ui/patches";
import { showRewards } from "./ui/rewards";
import { showUniques } from "./ui/uniques";
import { moveRoute, showRoute } from "./ui/route";
import { drawSurvey, showExpedition } from "./ui/expedition";
import { fillWithMachine, readCard, showCard } from "./ui/translate";

const app = document.getElementById("app")!;
const settings: Settings = await api.settings();
setLanguage(settings.language);

if (location.search === "?popup") await startPopup();
else if (location.search === "?rewards") await startOverlay<RewardPrices>("rewards", (payload) => showRewards(app, payload, settings.language));
else if (location.search === "?uniques") await startOverlay<UniqueMarks>("uniques", (payload) => showUniques(app, payload, settings.language));
else if (location.search === "?route") {
  await listen<[number, number, number]>("route-move", ({ payload }) => moveRoute(payload));
  await startOverlay<RouteDrawing>("route", (payload) => showRoute(app, payload));
}
else await startMain();

/** Oyunun üstündeki saydam pencere: ödül fiyatları, unique işaretleri ya da Expedition rotası. */
async function startOverlay<T>(event: string, show: (payload: T) => void) {
  document.documentElement.className = "overlay";
  let last: T | undefined;
  const draw = () => last && show(last);
  await listen<T>(event, ({ payload }) => {
    last = payload;
    draw();
  });
  await listen<Settings>("settings", ({ payload }) => {
    Object.assign(settings, payload);
    setLanguage(settings.language);
    draw();
  });
}

async function startPopup() {
  document.body.className = "popup";
  const title = h("span", {});
  const close = h("button", { className: "close", onclick: () => api.closePopup() }, "×");
  const content = h("main", {});
  const bar = h("nav", { "data-tauri-drag-region": "" });
  let mode: PopupContent["mode"] = "price";
  let redraw = () => {};
  const drawBar = () => {
    title.textContent = t(mode === "price" ? "market" : "translateTitle");
    close.ariaLabel = t("close");
    bar.replaceChildren(title, languageSwitch(settings), close);
  };
  app.append(bar, content);

  // Pencere içerik kadar uzar; en büyük boyu Rust tarafı oyunun yüksekliğine göre sınırlar.
  let fitted = 0;
  let area: Area | undefined;
  let loading = false;
  const fit = () => {
    if (loading) return;
    const last = content.lastElementChild;
    const end = last ? last.getBoundingClientRect().bottom + parseFloat(getComputedStyle(last).marginBottom) : 0;
    const height = Math.ceil(end + content.scrollTop - content.getBoundingClientRect().top + bar.offsetHeight + 14);
    if (height > fitted) void api.fitPopup((fitted = height), area);
  };
  new MutationObserver(fit).observe(content, { childList: true, subtree: true });

  const show = async (popup: PopupContent) => {
    // Yenisi çizilemezse önceki item ekranda kalmasın.
    loading = true;
    content.replaceChildren(h("p", { className: "message" }, "…"));
    try {
      await fill(popup);
    } catch (error) {
      redraw = () => content.replaceChildren(h("p", { className: "message" }, t("showFailed")), h("p", { className: "note text" }, `${error}\n\n${popup.text ?? ""}`));
      redraw();
    }
    loading = false;
    fit();
  };
  let shown = 0;
  const fill = async ({ mode: next, text, screens, cursor }: PopupContent) => {
    mode = next;
    shown++;
    drawBar();
    content.scrollTop = fitted = 0;
    area = undefined;
    if (mode === "price" && text) redraw = await showMarket(content, text, settings);
    else {
      await Promise.all([loadDescriptions(), mode === "translate" && loadGameText()]);
      const card = mode === "translate" ? readCard(text && (await englishItem(text)), await englishScreens(screens), cursor) : undefined;
      area = card?.area;
      const missing = mode === "price" ? "noItem" : "noText";
      redraw = () => (card ? showCard(content, card)
        : content.replaceChildren(h("p", { className: "message" }, t(missing)), h("p", { className: "note" }, t("adminHint")),
          screens.length ? h("details", {}, h("summary", {}, t("readText")), h("p", { className: "note text" }, screens[0].map((l) => l.text).join("\n"))) : ""));
      redraw();
      const mine = ++shown;
      // Motor ilk seferde bir an sürer; pencere bilinenlerle hemen açılır, kalanı gelince eklenir.
      if (card && settings.language !== "en") {
        void fillWithMachine(card).then((changed) => changed && mine === shown && redraw(), () => {});
      }
    }
  };
  window.addEventListener("keydown", (e) => e.key === "Escape" && api.closePopup());
  await listen<PopupContent>("popup", (e) => show(e.payload));
  await listen<Settings>("settings", (e) => {
    const changed = e.payload.language !== settings.language;
    Object.assign(settings, e.payload);
    setLanguage(settings.language);
    if (changed) {
      drawBar();
      redraw();
    } else updateLeague(settings);
  });
  // İlk kullanımda beklememek için veri önceden okunur.
  await Promise.all([loadData(), loadDescriptions()]);
  const waiting = await api.popup();
  if (waiting) await show(waiting);
}

async function startMain() {
  type Tab = "market" | "build" | "expedition" | "patches" | "settings";
  let tab: Tab = "market";
  const nav = h("nav", {});
  const alert = h("p", { className: "alert", role: "alert", hidden: true });
  const content = h("main", {});
  const update = updateBanner();
  const footer = h("footer", {});
  app.append(nav, alert, update.root, content, footer);

  const result = h("div", {});
  let redraw = () => {};
  const input = h("textarea", {
    rows: 4,
    oninput: async () => {
      if (input.value.trim()) redraw = await showMarket(result, input.value, settings);
      else {
        redraw = () => {};
        result.replaceChildren();
      }
    },
  });

  // Build sekmesindeki öneriden açılan arama; kapatılana kadar Pazar sekmesinde durur.
  let wanted: HTMLElement | undefined;
  let drawWanted = () => {};
  const find = async (what: Wanted) => {
    const place = content.scrollTop;
    const root = (wanted = h("div", {}));
    drawWanted = () => {};
    const leave = (next: Tab) => {
      wanted = undefined;
      tab = next;
      draw();
    };
    tab = "market";
    draw();
    content.scrollTop = 0;
    const redrawWanted = await showWanted(root, what, settings, () => [
      h("button", { type: "button", onclick: () => { leave("build"); content.scrollTop = place; } }, t("backToList")),
      h("button", { type: "button", onclick: () => leave("market") }, t("pasteInstead"))]);
    if (wanted === root) drawWanted = redrawWanted;
  };

  const views: Record<Tab, () => void> = {
    market() {
      if (wanted) {
        drawWanted();
        return content.replaceChildren(wanted);
      }
      input.placeholder = input.ariaLabel = t("pastePlaceholder");
      redraw();
      content.replaceChildren(
        h("p", {}, t("paste")),
        h("p", { className: "note" }, t("hotkeyHint", { p: settings.price_hotkey, t: settings.translate_hotkey, a: settings.app_hotkey })),
        input, result);
    },
    build: () => showBuild(content, settings, find),
    expedition: () => showExpedition(content, settings),
    patches: () => showPatches(content, () => draw()),
    settings: () => showSettings(content, settings),
  };
  const warn = (key: Key) => {
    alert.textContent = t(key);
    alert.hidden = false;
  };
  const assign = async (change: Partial<Settings>) => {
    try {
      await api.save({ ...settings, ...change });
      Object.assign(settings, change);
      alert.hidden = true;
      views[tab]();
    } catch (error) {
      warn(error === "hotkey_same" ? "hotkey_same" : "hotkey_invalid");
    }
  };
  const drawNav = () => {
    nav.replaceChildren(...(["market", "build", "expedition", "patches", "settings"] as Tab[]).map((name) =>
      h("button", { className: name === tab ? "tab active" : "tab", ariaCurrent: name === tab ? "page" : null, onclick: () => { tab = name; draw(); } }, t(name as Key), name === "patches" && hasNewPatch() && h("span", { className: "dot", title: t("patchNew") }))),
      h("label", { className: "run" }, t("openHide"), hotkeyButton(settings, "app_hotkey", assign, () => warn("hotkey_invalid"))), languageSwitch(settings));
  };
  const draw = () => {
    drawNav();
    footer.replaceChildren(h("span", {}, t("discordText")), h("button", { type: "button", className: "discord", onclick: () => void api.openDiscord() }, t("discord")));
    update.draw();
    views[tab]();
  };

  await listen<Settings>("settings", (e) => {
    const changed = e.payload.language !== settings.language;
    Object.assign(settings, e.payload);
    setLanguage(settings.language);
    if (changed) return draw();
    drawNav(); // F11 tuşu Ayarlar sekmesinden de değişebilir
    updateLeague(settings);
  });
  await listen<Character>("build", (e) => {
    updateCharacter(e.payload);
    alert.hidden = true;
    if (tab === "build") draw();
  });
  await listen<SurveyStatus>("route-status", (e) => drawSurvey(e.payload));
  await listen("build-failed", (e) => {
    alert.textContent = t("followFailed", { m: buildError(e.payload) });
    alert.hidden = false;
  });
  await listen<string>("hotkey-busy", (e) => {
    alert.textContent = t("hotkeyBusy", { k: e.payload });
    alert.hidden = false;
  });
  draw();
  void update.check();
  // Çarpı programı kapatmadığı için günlerce açık kalabilir.
  setInterval(() => void update.check(), 6 * 60 * 60 * 1000);
  // Her açılışta yeni patch var mı bakılır; varsa sekmede işaret çıkar.
  void loadPatches().then(() => tab !== "patches" && draw(), () => {});
  // Yeni lig açılınca adının ekranda tanınması için liste her açılışta yenilenir.
  await refreshLeagues(settings);
}
