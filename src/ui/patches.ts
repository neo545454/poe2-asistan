import { type PatchNotes, api } from "../api";
import { gemNames, loadDescriptions } from "../core/data";
import { type Change, type ChangeKind, type Patch, parsePatch } from "../core/patch";
import { patchTurkish } from "../core/patch-tr";
import { type Key, language, t } from "../i18n";
import { h } from "./dom";

const SEEN = "seen-patch";
const GROUPS: Array<[ChangeKind, title: Key, mark: string]> = [["buff", "buffs", "▲"], ["nerf", "nerfs", "▼"], ["mixed", "mixedChanges", "◆"]];
const REST: Array<[ChangeKind, title: Key]> = [["new", "additions"], ["other", "otherChanges"], ["fix", "fixes"]];
/** Program günlerce açık kalabilir; sekme açılınca eskiyen liste yenilenir. */
const FRESH = 60 * 60 * 1000;

let notes: PatchNotes | undefined;
let loadedAt = 0;
let loading: Promise<void> | undefined;
let chosen = 0;
let filter = "";
const parsed = new Map<string, Patch>();

export function loadPatches(): Promise<void> {
  if (notes && !notes.offline && Date.now() - loadedAt < FRESH) return Promise.resolve();
  return (loading ??= Promise.all([api.patches(), loadDescriptions()]).then(([found]) => {
    notes = found;
    loadedAt = Date.now();
    parsed.clear();
  }).finally(() => (loading = undefined)));
}

/** Kullanıcının henüz bakmadığı bir sürüm var mı */
export const hasNewPatch = () => !!notes?.pages.length && localStorage.getItem(SEEN) !== notes.pages[0].title;

function patch(index: number): Patch {
  const page = notes!.pages[index];
  let found = parsed.get(page.title);
  if (!found) {
    found = parsePatch(page.title, page.content, new Set(gemNames.map(([name]) => name.toLowerCase())));
    parsed.set(page.title, found);
  }
  return found;
}

const day = (date?: Date) => date?.toLocaleDateString(language === "en" ? "en-GB" : "tr-TR", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" }) ?? "";

/** Seçilen dildeki satır; çevirisi olmayan İngilizce kalır. TR+EN'de altında İngilizcesi durur. */
function lined(text: string): Array<Node | string> {
  const turkish = language === "en" ? undefined : patchTurkish(text);
  return !turkish ? [text] : language === "tr" ? [turkish] : [turkish, h("small", { className: "original" }, text)];
}

/** `seen`: yeni sürüm görüldü, sekmedeki işaret kalkabilir. */
export async function showPatches(root: HTMLElement, seen: () => void) {
  const view = h("div", { className: "patches" });
  root.replaceChildren(view);
  if (!notes) view.replaceChildren(h("p", { className: "message", role: "status" }, t("patchLoading")));
  else draw(view);
  const before = notes;
  try {
    await loadPatches();
  } catch {
    if (view.isConnected && !notes) {
      view.replaceChildren(h("p", { className: "message", role: "status" }, t("patchFailed")), h("button", { type: "button", onclick: () => showPatches(root, seen) }, t("retry")));
    }
    return;
  }
  if (!view.isConnected) return;
  if (notes !== before) {
    chosen = 0;
    draw(view);
  }
  if (hasNewPatch()) {
    localStorage.setItem(SEEN, notes!.pages[0].title);
    seen();
  }
}

function draw(view: HTMLElement) {
  const body = h("div", {});
  const version = h("select", { ariaLabel: t("patchVersion"), onchange: () => { chosen = Number(version.value); drawBody(body); } },
    ...notes!.pages.map((_, i) => h("option", { value: String(i) }, `${patch(i).version} · ${day(patch(i).date)}`)));
  version.value = String(chosen);
  const search = h("input", { type: "search", placeholder: t("patchFilter"), ariaLabel: t("patchFilter"), value: filter, oninput: () => { filter = search.value; drawBody(body); } });
  view.replaceChildren(
    h("div", { className: "patch-bar" }, version, search),
    notes!.offline ? h("p", { className: "note" }, t("patchOld")) : "",
    body, h("p", { className: "note source" }, t("patchSource")));
  drawBody(body);
}

function drawBody(body: HTMLElement) {
  const { version, date, sections } = patch(chosen);
  const wanted = filter.trim().toLowerCase();
  const all = sections.flatMap((s) => s.changes.map((c) => ({ ...c, section: s.title })))
    .filter((c) => !wanted || `${c.context ?? ""} ${c.text}`.toLowerCase().includes(wanted)
      || language !== "en" && `${patchTurkish(c.context ?? "") ?? ""} ${patchTurkish(c.text) ?? ""}`.toLocaleLowerCase("tr").includes(filter.trim().toLocaleLowerCase("tr")));
  const of = (kind: ChangeKind) => all.filter((c) => c.kind === kind);
  const power = GROUPS.map(([kind, title, mark]) => ({ kind, title, mark, list: of(kind) })).filter((g) => g.list.length);

  body.replaceChildren(
    h("header", { className: "item" }, h("h1", {}, version), h("p", {}, day(date))),
    h("p", { className: "tally" }, ...GROUPS.map(([kind, , mark]) => h("span", { className: kind }, `${mark} ${t(`n_${kind}` as Key, { n: of(kind).length })}`))),
    ...(power.length ? power.map((g) => h("section", { className: `group ${g.kind}` },
      h("h2", {}, `${g.mark} ${t(g.title)}`), g.kind === "mixed" ? h("p", { className: "note" }, t("mixedHint")) : "",
      h("ul", {}, ...g.list.map(powerRow)))) : [h("p", { className: "message" }, t(wanted && !all.length ? "nothingFound" : "noPower"))]),
    ...REST.flatMap(([kind, title]) => {
      const list = of(kind);
      if (!list.length) return [];
      // Uzun bölümler ancak açılınca çizilir.
      const details = h("details", { open: !!wanted && list.length < 30, ontoggle: () => {
        if (!details.open || details.childElementCount > 1) return;
        const titles = [...new Set(list.map((c) => c.section))];
        details.append(...titles.flatMap((s) => [h("h3", {}, language === "en" ? s : patchTurkish(s) ?? s), h("ul", {}, ...list.filter((c) => c.section === s).map(plainRow))]));
      } }, h("summary", {}, `${t(title)} (${list.length})`));
      return [details];
    }));
}

function powerRow(change: Change) {
  const { subject, deltas, text, context } = change;
  return h("li", {},
    (subject || deltas.length > 0) && h("div", { className: "change" }, subject && h("strong", {}, subject),
      ...deltas.map((d) => h("span", { className: "delta" }, language !== "en" && d.label && `${d.label} `, d.before && `${d.before} → `, h("b", {}, d.after)))),
    h("div", { className: "line" }, ...(context && deltas.length === 0 && !/[.]$/.test(context) ? [...lined(context), " "] : []), ...lined(text)));
}

const plainRow = (change: Change) => h("li", {}, change.context && h("small", {}, ...lined(change.context)), ...lined(change.text));
