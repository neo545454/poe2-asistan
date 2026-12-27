import { type Settings, type SurveyStatus, api } from "../api";
import { type Key, t } from "../i18n";
import { h } from "./dom";
import { showGuide } from "./guide";
import { settingFields } from "./settings";

let last: SurveyStatus | undefined;
let place: HTMLElement | undefined;
let surveyKey = "";

/** Sekme açıkken durum kutusunu yeniler. */
export function drawSurvey(status: SurveyStatus) {
  last = status;
  if (!place?.isConnected) return;
  const { active, visible, percent, remnants, flags, chests, stones, route, count } = status;
  const found = remnants + flags + chests > 0;
  const text = !active ? t("surveyOff", { k: surveyKey }) : percent === 100 ? t("surveyRead") : found ? t("surveyReading", { p: String(percent) }) : t("surveyWaiting");
  place.replaceChildren(
    h("p", { className: "survey-state" }, text),
    active ? h("progress", { max: 100, value: percent, ariaLabel: text }) : "",
    active && found ? h("p", {}, t("surveyFound", { r: String(remnants), c: String(chests), f: String(flags) })) : "",
    active && remnants > 0 ? h("p", {}, t("surveyStones", { n: String(stones), r: String(remnants) })) : "",
    active && count > 0 ? h("p", {}, t("surveyCount", { n: String(count) })) : "",
    active && route > 0 ? h("p", {}, t("surveyRoute", { n: String(route) })) : "",
    active && found && !visible ? h("p", { className: "note" }, t("surveyWaiting")) : "",
    h("p", {},
      h("button", { type: "button", className: active ? "" : "primary", onclick: () => void api.survey(true) }, t(active ? "surveyAgain" : "surveyStart")), " ",
      active ? h("button", { type: "button", onclick: () => void api.survey(false) }, t("surveyStop")) : ""));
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
  const { status, field, hotkey, number, slider } = settingFields(settings);
  const keys = { m: settings.survey_hotkey, u: settings.detonator_hotkey };
  surveyKey = settings.survey_hotkey;
  place = h("section", { className: "survey", role: "status" });
  root.replaceChildren(
    place,
    h("h3", {}, t("surveySteps")),
    h("ol", {}, ...[1, 2, 3, 4, 5].map((n) => h("li", {}, t(`step${n}` as Key, keys)))),
    h("p", { className: "note" }, t("guidePlay1")),
    h("p", { className: "note" }, t("pickHint")),
    h("h3", {}, t("surveySettings")),
    h("p", { className: "note" }, t("routeHint")),
    h("form", { className: "settings", onsubmit: (e: Event) => e.preventDefault() },
      field(t("surveyHotkey"), hotkey("survey_hotkey")),
      field(t("detonatorHotkey"), hotkey("detonator_hotkey")),
      field(t("routeReach"), ...slider("route_reach", 50, 110)),
      field(t("routeBonus"), number("route_bonus", 0, 200), new Text(" %")),
      field(t("routeRadius"), number("route_radius_bonus", 0, 200), new Text(" %"))),
    status);
  if (last) drawSurvey(last);
  else void api.surveyStatus().then(drawSurvey);
}
