import type { RouteDrawing } from "../api";
import { type Key, t } from "../i18n";
import { h } from "./dom";

const SVG = "http://www.w3.org/2000/svg";
function s(tag: string, attributes: Record<string, string | number>, text = ""): SVGElement {
  const node = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, String(value));
  node.textContent = text;
  return node;
}

type Place = [x: number, y: number];
/** Hız bu kadar sürenin (ms) ölçümlerinden bulunur; tek ölçüm titrek olur. */
const WINDOW = 100;
/** Yeni ölçüm gelmezse çizim en çok bu kadar süre (ms) kaymayı sürdürür. */
const HOLD = 160;
/** Oyunun çizdiği kare ile bizim çizdiğimizin ekrana gelmesi arasındaki pay (ms). */
const DELAY = 26;

/** Haritanın kayışını izler ve şu an nerede olduğunu kestirir: ekran görüntüsü hep biraz eskidir. */
export class Motion {
  private seen: Array<{ x: number; y: number; at: number }> = [];

  /** `at`: ekran görüntüsünün alındığı an (ms); harita duruyorsa 0 */
  measure(x: number, y: number, at: number) {
    const last = this.seen.at(-1);
    const jumped = !last || at === 0 || at - last.at > 250 || Math.hypot(x - last.x, y - last.y) > 200;
    this.seen = jumped ? [] : this.seen.filter((s) => at - s.at <= WINDOW || s === last);
    this.seen.push({ x, y, at });
  }

  place(now: number): [...Place, moving: boolean] {
    const last = this.seen.at(-1);
    if (!last) return [0, 0, false];
    const before = this.seen.at(-2);
    const age = now - last.at;
    // Son iki ölçüm aynıysa karakter durmuştur.
    if (!before || age > HOLD || Math.hypot(last.x - before.x, last.y - before.y) < 0.4) return [last.x, last.y, false];
    const mean = (of: (s: Motion["seen"][number]) => number) => this.seen.reduce((sum, s) => sum + of(s), 0) / this.seen.length;
    const [x, y, at] = [mean((s) => s.x), mean((s) => s.y), mean((s) => s.at)];
    const spread = mean((s) => (s.at - at) ** 2) || 1;
    const [vx, vy] = [mean((s) => (s.at - at) * (s.x - x)) / spread, mean((s) => (s.at - at) * (s.y - y)) / spread];
    const ahead = Math.max(0, age) + DELAY;
    return [last.x + vx * ahead, last.y + vy * ahead, true];
  }
}

const motion = new Motion();
let picture: SVGElement | undefined;
let shown: Place = [0, 0];
let frame = 0;

function put() {
  if (picture) picture.style.transform = `translate(${shown[0] / devicePixelRatio}px, ${shown[1] / devicePixelRatio}px)`;
}

function slide() {
  const [x, y, moving] = motion.place(Date.now());
  const far = Math.hypot(x - shown[0], y - shown[1]);
  // Küçük düzeltmeler birkaç kareye yayılır ki çizim titremesin.
  const part = far > 60 || far < 0.3 ? 1 : 0.6;
  shown = [shown[0] + (x - shown[0]) * part, shown[1] + (y - shown[1]) * part];
  put();
  frame = moving || part < 1 ? requestAnimationFrame(slide) : 0;
}

/** Harita kaydı: çizim olduğu gibi kaydırılır. */
export function moveRoute([x, y, at]: [number, number, number]) {
  motion.measure(x, y, at);
  if (!frame) slide();
}

/** Gidilecek ve istenmeyen yerleri ve patlayıcı sırasını Tab haritasının üstüne çizer. */
export function showRoute(root: HTMLElement, { scale, marks, start, route, path, risky, note }: RouteDrawing) {
  // Pencere sonradan boyutlansa da çizim kaymasın diye ölçek pencereye değil ekran pikseline bağlıdır.
  const svg = s("g", { transform: `scale(${1 / devicePixelRatio})` });
  picture = s("svg", { class: "route" });
  picture.append(svg);
  if (start && route.length) {
    const points = [start, ...path].map((p) => p.join(",")).join(" ");
    svg.append(s("polyline", { points, class: "edge", "stroke-width": 5 * scale }), s("polyline", { points, class: "line", "stroke-width": 2 * scale }));
  }
  if (start) svg.append(s("rect", { x: start[0] - 6 * scale, y: start[1] - 6 * scale, width: 12 * scale, height: 12 * scale, class: "start" }));
  for (const { x, y, out, skipped, read, pick } of marks) {
    const r = 15 * scale;
    svg.append(skipped
      ? s("path", { d: `M${x - r} ${y - r}L${x + r} ${y + r}M${x + r} ${y - r}L${x - r} ${y + r}`, class: "mark skipped", "stroke-width": 5 * scale })
      : s("circle", { cx: x, cy: y, r: 18 * scale, class: out ? "mark out" : "mark", "stroke-width": 3 * scale }));
    if (skipped || !read) continue;
    const label = (text: string, down: number, kind: string) =>
      svg.append(s("text", { x, y: y + down * scale, "font-size": 14 * scale, "stroke-width": 4 * scale, class: kind }, text));
    label(pick?.[0] ?? "✓", 34, "pick");
    if (pick?.[1]) label(`→ ${pick[1]}`, 50, "pick rune");
  }
  route.forEach(([x, y], i) => {
    const kind = risky.includes(i) ? "bomb risky" : "bomb";
    svg.append(
      s("circle", { cx: x, cy: y, r: 9 * scale, class: kind, "stroke-width": 1.5 * scale }),
      s("text", { x, y: y + 4 * scale, "font-size": 12 * scale, class: "number" }, String(i + 1)));
  });
  root.replaceChildren(picture);
  put();
  if (!note) return;
  const vars = Object.fromEntries(Object.entries(note.vars ?? {}).map(([key, value]) => [key, String(value)]));
  const box = h("div", { className: "route-note", role: "status" }, t(note.key as Key, vars));
  box.style.fontSize = `${(20 * scale) / devicePixelRatio}px`;
  root.append(box);
}
