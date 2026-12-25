import { type BuildError, type PassiveChange, type TreeData, type TreeNode } from "../api";
import { dps } from "../core/stats";
import { toTurkish } from "../core/turkish";
import { t } from "../i18n";
import { skillGains, verdict } from "./compare";
import { h } from "./dom";
import { inLanguage } from "./language";

/** Ekranın ortasındaki ağaç noktası ve yakınlık; sekme veya dil değişince korunur. */
export interface Camera { x: number; y: number; scale: number }
interface Input {
  data: TreeData;
  camera: Partial<Camera>;
  /** Motorun önerileri; haritadaki numara listedeki sıradır */
  suggested: () => PassiveChange[];
  /** Kullanıcının haritadan eklediği pasifler */
  own: () => PassiveChange[];
  /** İşaretli değişiklikler; yer değiştirmeler de olabilir */
  chosen: () => PassiveChange[];
  toggle: (change: PassiveChange) => void;
  /** Listede olmayan bir pasifin yolunu ve kazancını hesaplatır, seçime ekler. */
  pick: (id: number) => Promise<void>;
}

const RADIUS: Record<TreeNode["kind"], number> = { small: 30, attribute: 30, notable: 48, keystone: 66, socket: 48, start: 90 };
const COLOR = { line: "#3d3948", node: "#5b5669", big: "#8d869c", taken: "#d6b25e", chosen: "#7fe07a", removed: "#ee8a78", back: "#111015" };
const MIN_SCALE = 0.015;
const MAX_SCALE = 0.6;

/** Pasif ağacı: sürükleyince kayar, tekerlekle yakınlaşır, pasife tıklayınca seçilir. */
export function treeView({ data, camera, suggested, own, chosen, toggle, pick }: Input): { root: HTMLElement; draw: () => void } {
  const nodes = new Map(data.nodes.map((node) => [node.id, node]));
  const canvas = h("canvas", { ariaLabel: t("treeLabel"), role: "img" });
  const tip = h("div", { className: "tip", hidden: true });
  const button = (text: string, label: string, run: () => void) => h("button", { type: "button", title: label, ariaLabel: label, onclick: run }, text);
  const root = h("div", { className: "tree" }, canvas, tip, h("div", { className: "tree-buttons" },
    button("+", t("zoomIn"), () => zoom(1.5)), button("−", t("zoomOut"), () => zoom(1 / 1.5)), button(t("treeHome"), t("treeHome"), () => { home(); draw(); })));
  let [width, height] = [0, 0];
  let hover: TreeNode | undefined;
  let busy: number | undefined;
  let failed: { id: number; why: "treeNoPath" | "treeError" } | undefined;
  let frame = 0;

  const view = camera as Camera;
  const px = (x: number) => (x - view.x) * view.scale + width / 2;
  const py = (y: number) => (y - view.y) * view.scale + height / 2;

  /** Alınmış pasifleri ve önerileri ekrana sığdırır. */
  function home() {
    const ids = new Set(suggested().flatMap((c) => c.apply.add));
    const shown = data.nodes.filter((n) => n.taken || ids.has(n.id));
    const list = shown.length ? shown : data.nodes;
    const [xs, ys] = [list.map((n) => n.x), list.map((n) => n.y)];
    const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const scale = Math.min(width / (right - left + 600), height / (bottom - top + 600));
    Object.assign(view, { x: (left + right) / 2, y: (top + bottom) / 2, scale: Math.min(Math.max(scale, MIN_SCALE), MAX_SCALE) });
  }

  function zoom(factor: number, x = width / 2, y = height / 2) {
    const scale = Math.min(Math.max(view.scale * factor, MIN_SCALE), MAX_SCALE);
    // İmlecin altındaki nokta yerinde kalır.
    view.x += (x - width / 2) * (1 / view.scale - 1 / scale);
    view.y += (y - height / 2) * (1 / view.scale - 1 / scale);
    view.scale = scale;
    hover = undefined;
    tip.hidden = true;
    draw();
  }

  const draw = () => { frame ||= requestAnimationFrame(paint); };

  function paint() {
    frame = 0;
    const g = canvas.getContext("2d");
    if (!g || !width || view.scale === undefined) return;
    const ratio = canvas.width / width;
    g.setTransform(ratio, 0, 0, ratio, 0, 0);
    g.fillStyle = COLOR.back;
    g.fillRect(0, 0, width, height);
    const picks = chosen();
    const added = new Set(picks.flatMap((c) => c.apply.add));
    const removed = new Set(picks.flatMap((c) => c.apply.remove));
    const offered = suggested();
    const hinted = new Set(offered.flatMap((c) => c.apply.add));
    const has = (id: number) => (nodes.get(id)!.taken && !removed.has(id)) || added.has(id);

    // Aynı renkteki çizgiler tek seferde çizilir.
    const lines: Record<"plain" | "hint" | "taken" | "chosen" | "removed", Path2D> = { plain: new Path2D(), hint: new Path2D(), taken: new Path2D(), chosen: new Path2D(), removed: new Path2D() };
    for (const [a, b, cx, cy] of data.edges) {
      const [from, to] = [nodes.get(a), nodes.get(b)];
      if (!from || !to) continue;
      const near = (n: number) => added.has(n) || hinted.has(n) || nodes.get(n)!.taken;
      const kind = has(a) && has(b) ? (added.has(a) || added.has(b) ? "chosen" : "taken")
        : from.taken && to.taken ? "removed"
          : (hinted.has(a) || hinted.has(b)) && near(a) && near(b) ? "hint" : "plain";
      const path = lines[kind];
      if (cx === undefined || cy === undefined) {
        path.moveTo(px(from.x), py(from.y));
        path.lineTo(px(to.x), py(to.y));
      } else {
        const start = Math.atan2(from.y - cy, from.x - cx);
        const turn = (Math.atan2(to.y - cy, to.x - cx) - start + Math.PI * 2) % (Math.PI * 2);
        path.moveTo(px(from.x), py(from.y));
        path.arc(px(cx), py(cy), Math.hypot(from.x - cx, from.y - cy) * view.scale, start, start + turn, turn > Math.PI);
      }
    }
    const stroke = (path: Path2D, color: string, size: number, dash: number[] = []) => {
      g.strokeStyle = color;
      g.lineWidth = size;
      g.setLineDash(dash);
      g.stroke(path);
    };
    const thick = Math.max(1.5, 16 * view.scale);
    stroke(lines.plain, COLOR.line, Math.max(0.6, 8 * view.scale));
    stroke(lines.hint, COLOR.chosen, thick * 0.8, [4, 4]);
    stroke(lines.taken, COLOR.taken, thick);
    stroke(lines.removed, COLOR.removed, thick);
    stroke(lines.chosen, COLOR.chosen, thick * 1.3);
    g.setLineDash([]);

    for (const node of data.nodes) {
      const [x, y] = [px(node.x), py(node.y)];
      const r = Math.max(RADIUS[node.kind] * view.scale, 1.2);
      if (x < -r || y < -r || x > width + r || y > height + r) continue;
      g.beginPath();
      if (node.kind === "socket") g.rect(x - r * 0.8, y - r * 0.8, r * 1.6, r * 1.6);
      else g.arc(x, y, r, 0, Math.PI * 2);
      g.fillStyle = removed.has(node.id) ? COLOR.removed : added.has(node.id) ? COLOR.chosen : node.taken ? COLOR.taken
        : node.kind === "small" || node.kind === "attribute" ? COLOR.node : COLOR.big;
      g.fill();
      if (node === hover || node.id === busy) {
        g.strokeStyle = "#fff";
        g.lineWidth = 2;
        g.stroke();
      }
    }

    g.font = "600 12px 'Segoe UI', sans-serif";
    g.textAlign = "center";
    g.textBaseline = "middle";
    // Sondan başa: en iyi önerinin numarası üstte kalsın.
    for (const [index, change] of [...offered.entries()].reverse()) {
      const node = nodes.get(change.target.id);
      if (!node) continue;
      const on = picks.includes(change);
      g.beginPath();
      g.arc(px(node.x), py(node.y), 11, 0, Math.PI * 2);
      g.fillStyle = on ? COLOR.chosen : COLOR.back;
      g.fill();
      g.strokeStyle = node === hover ? "#fff" : COLOR.chosen;
      g.lineWidth = 2;
      g.stroke();
      g.fillStyle = on ? COLOR.back : COLOR.chosen;
      g.fillText(String(index + 1), px(node.x), py(node.y) + 0.5);
    }
  }

  /** İmlecin altındaki pasif; önerilerin numaraları önce gelir. */
  function at(x: number, y: number): TreeNode | undefined {
    for (const change of suggested()) {
      const node = nodes.get(change.target.id);
      if (node && Math.hypot(px(node.x) - x, py(node.y) - y) <= 12) return node;
    }
    let found: TreeNode | undefined;
    let best = Infinity;
    for (const node of data.nodes) {
      const distance = Math.hypot(px(node.x) - x, py(node.y) - y) - Math.max(RADIUS[node.kind] * view.scale, 4);
      if (distance < 3 && distance < best) [found, best] = [node, distance];
    }
    return found;
  }

  const known = (id: number) => [...chosen(), ...suggested(), ...own()].find((c) => c.target.id === id && !c.apply.remove.length);
  const onPath = (id: number) => chosen().some((c) => c.apply.add.includes(id));

  function showTip(x: number, y: number) {
    tip.hidden = !hover;
    if (!hover) return;
    const change = known(hover.id);
    const state = busy === hover.id ? "improving" : failed?.id === hover.id ? failed.why : hover.taken || hover.kind === "start" ? "treeTaken"
      : change && chosen().includes(change) ? "treeDrop" : onPath(hover.id) ? "treeOnPath" : "treeTake";
    tip.replaceChildren(h("strong", {}, hover.name),
      ...hover.lines.map((text) => h("div", {}, ...inLanguage(toTurkish(text), text))),
      ...(change ? [h("div", { className: "sub" }, t("points", { n: change.points })),
        h("div", { className: "gain" }, verdict(t("dpsLabel"), ...dps(change.before, change.after)), verdict(t("ehpLabel"), change.before.TotalEHP, change.after.TotalEHP)), skillGains(change) || ""] : []),
      h("div", { className: "sub" }, t(state)));
    tip.style.left = `${Math.max(4, Math.min(x + 16, width - tip.offsetWidth - 4))}px`;
    const below = y + 16;
    tip.style.top = `${below + tip.offsetHeight <= height ? below : Math.max(4, y - tip.offsetHeight - 12)}px`;
  }

  async function click(node: TreeNode, x: number, y: number) {
    if (node.taken || node.kind === "start" || busy !== undefined) return;
    const change = known(node.id);
    if (change) toggle(change);
    else if (!onPath(node.id)) {
      [busy, failed] = [node.id, undefined];
      showTip(x, y);
      draw();
      try {
        await pick(node.id);
      } catch (error) {
        failed = { id: node.id, why: (error as BuildError)?.code === "no_path" ? "treeNoPath" : "treeError" };
      }
      busy = undefined;
    }
    if (hover === node) showTip(x, y);
    draw();
  }

  let press: { x: number; y: number; moved: boolean } | undefined;
  canvas.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    canvas.setPointerCapture(e.pointerId);
    press = { x: e.offsetX, y: e.offsetY, moved: false };
  });
  canvas.addEventListener("pointermove", (e) => {
    if (press && (press.moved || Math.hypot(e.offsetX - press.x, e.offsetY - press.y) > 4)) {
      view.x -= (e.offsetX - press.x) / view.scale;
      view.y -= (e.offsetY - press.y) / view.scale;
      press = { x: e.offsetX, y: e.offsetY, moved: true };
      hover = undefined;
    } else hover = at(e.offsetX, e.offsetY);
    canvas.style.cursor = press?.moved ? "grabbing" : hover ? "pointer" : "grab";
    showTip(e.offsetX, e.offsetY);
    draw();
  });
  canvas.addEventListener("pointerup", (e) => {
    const node = press && !press.moved ? at(e.offsetX, e.offsetY) : undefined;
    press = undefined;
    if (node) {
      hover = node;
      void click(node, e.offsetX, e.offsetY);
    }
  });
  canvas.addEventListener("pointercancel", () => { press = undefined; });
  canvas.addEventListener("pointerleave", () => {
    hover = undefined;
    tip.hidden = true;
    draw();
  });
  canvas.addEventListener("wheel", (e) => {
    e.preventDefault();
    zoom(Math.exp(-e.deltaY * 0.0015), e.offsetX, e.offsetY);
  }, { passive: false });

  new ResizeObserver(() => {
    [width, height] = [canvas.clientWidth, canvas.clientHeight];
    if (!width || !height) return;
    canvas.width = Math.round(width * devicePixelRatio);
    canvas.height = Math.round(height * devicePixelRatio);
    if (camera.scale === undefined) home();
    // Boyut değişince tuval silinir; beklemeden çizilir.
    paint();
  }).observe(canvas);
  return { root, draw };
}
