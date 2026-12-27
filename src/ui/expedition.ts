import { type Settings, type SurveyStatus, api } from "../api";
import { type Key, t } from "../i18n";
import { h } from "./dom";
import { showGuide } from "./guide";
import { settingFields } from "./settings";

let last: SurveyStatus | undefined;
let place: HTMLElement | undefined;
let keys = { m: "", f: "" };

/** Sekme açıkken durum kutusunu yeniler. */
export function drawSurvey(status: SurveyStatus) {
  last = status;
  if (!place?.isConnected) return;
  const { active, visible, stones, route } = status;
  const text = !active ? t("surveyOff", { k: keys.m }) : route > 0 ? t("routeReady", { n: String(route) })
    : stones > 0 ? t("routeChoosing", { n: String(stones), k: keys.f }) : visible ? t("routeOpen") : t("surveyWaiting");
  const button = (key: Key, run: () => unknown, main = false) => h("button", { type: "button", className: main ? "primary" : "", onclick: () => void run() }, t(key));
  place.replaceChildren(
    h("p", { className: "survey-state" }, text),
    h("p", {}, ...active
      ? [button("surveyFinish", api.finishSurvey, stones > 0), " ", button("surveyAgain", () => api.survey(true)), " ", button("surveyStop", () => api.survey(false))]
      : [button("surveyStart", () => api.survey(true), true)]));
}

const PAGES = ["surveyPage", "waystonePage", "tabletPage"] as const;
let page: (typeof PAGES)[number] = "surveyPage";

/** Expedition sekmesi: haritayı okuma ve taşların sırası, bir de waystone ve tablet rehberleri. */
export function showExpedition(content: HTMLElement, settings: Settings) {
  const root = h("div", {});
  const pages = PAGES.map((name) => h("button", {
    type: "button", className: page === name ? "active" : "", ariaPressed: String(page === name), onclick: () => { page = name; showExpedition(content, settings); },
  }, t(name)));
  content.replaceChildren(h("div", { className: "pages" }, ...pages), root);
  if (page === "surveyPage") showSurvey(root, settings);
  else showGuide(root, settings, page === "waystonePage" ? "waystone" : "tablet");
}

function showSurvey(root: HTMLElement, settings: Settings) {
  const { status, field, hotkey } = settingFields(settings);
  keys = { m: settings.survey_hotkey, f: settings.finish_hotkey };
  place = h("section", { className: "survey", role: "status" });
  root.replaceChildren(
    place,
    h("h3", {}, t("surveySteps")),
    h("ol", {}, ...[1, 2, 3, 4].map((n) => h("li", {}, t(`step${n}` as Key, keys)))),
    h("p", { className: "note" }, t("guidePlay1")),
    h("p", { className: "note" }, t("pickHint")),
    h("h3", {}, t("surveySettings")),
    h("form", { className: "settings", onsubmit: (e: Event) => e.preventDefault() },
      field(t("surveyHotkey"), hotkey("survey_hotkey")),
      field(t("finishHotkey"), hotkey("finish_hotkey"))),
    status);
  if (last) drawSurvey(last);
  else void api.surveyStatus().then(drawSurvey);
}
