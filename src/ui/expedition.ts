import { type Settings, type SurveyStatus, api } from "../api";
import { type Key, t } from "../i18n";
import { h } from "./dom";
import { settingFields } from "./settings";

let last: SurveyStatus | undefined;
let place: HTMLElement | undefined;

/** Sekme açıkken durum kutusunu yeniler. */
export function drawSurvey(status: SurveyStatus) {
  last = status;
  if (!place?.isConnected) return;
  const { active, visible, percent, remnants, flags, chests, skipped, stones, route, count } = status;
  const found = remnants + flags + chests > 0;
  const text = !active ? t("surveyOff") : percent === 100 ? t("surveyRead") : found ? t("surveyReading", { p: String(percent) }) : t("surveyWaiting");
  place.replaceChildren(
    h("p", { className: "survey-state" }, text),
    active ? h("progress", { max: 100, value: percent, ariaLabel: text }) : "",
    active && found ? h("p", {}, t("surveyFound", { r: String(remnants), c: String(chests), f: String(flags), n: String(skipped) })) : "",
    active && remnants > 0 ? h("p", {}, t("surveyStones", { n: String(stones), r: String(remnants) })) : "",
    active && count > 0 ? h("p", {}, t("surveyCount", { n: String(count) })) : "",
    active && route > 0 ? h("p", {}, t("surveyRoute", { n: String(route) })) : "",
    active && found && !visible ? h("p", { className: "note" }, t("surveyWaiting")) : "",
    h("p", {},
      h("button", { type: "button", className: active ? "" : "primary", onclick: () => void api.survey(true) }, t(active ? "surveyAgain" : "surveyStart")), " ",
      active ? h("button", { type: "button", onclick: () => void api.resetRoute() }, t("resetHotkey")) : "", " ",
      active ? h("button", { type: "button", onclick: () => void api.survey(false) }, t("surveyStop")) : ""));
}

/** Expedition haritasını okuma ve rota sekmesi. */
export function showExpedition(root: HTMLElement, settings: Settings) {
  const { status, field, hotkey, number, slider } = settingFields(settings);
  const keys = { m: settings.mark_hotkey, r: settings.route_hotkey, u: settings.detonator_hotkey, z: settings.reset_hotkey };
  place = h("section", { className: "survey", role: "status" });
  root.replaceChildren(
    place,
    h("h3", {}, t("surveySteps")),
    h("ol", {}, ...[1, 2, 3, 4, 5, 6].map((n) => h("li", {}, t(`step${n}` as Key, keys)))),
    h("h3", {}, t("surveySettings")),
    h("p", { className: "note" }, t("routeHint")),
    h("form", { className: "settings", onsubmit: (e: Event) => e.preventDefault() },
      field(t("markHotkey"), hotkey("mark_hotkey")),
      field(t("routeHotkey"), hotkey("route_hotkey")),
      field(t("detonatorHotkey"), hotkey("detonator_hotkey")),
      field(t("resetHotkey"), hotkey("reset_hotkey")),
      field(t("routeReach"), ...slider("route_reach", 50, 110)),
      field(t("routeBonus"), number("route_bonus", 0, 200), new Text(" %")),
      field(t("routeRadius"), number("route_radius_bonus", 0, 200), new Text(" %")),
      field(t("routeCount"), number("route_count", 0, 99))),
    status);
  if (last) drawSurvey(last);
  else void api.surveyStatus().then(drawSurvey);
}
