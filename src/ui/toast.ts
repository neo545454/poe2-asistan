import { h } from "./dom";

const SHOWN = 6000;
let current: HTMLElement | undefined;

/** Pencerenin üstünde beliren, bir süre sonra kendiliğinden giden bildirim. Süre, kullanıcı pencereye bakınca başlar. */
export function toast(text: string) {
  current?.remove();
  const root = (current = h("div", { className: "toast", role: "status" }, text));
  document.body.append(root);
  const leave = () => setTimeout(() => {
    root.classList.add("leaving");
    setTimeout(() => root.remove(), 400);
  }, SHOWN);
  // PoB2'de kaydederken bu pencere arkadadır; bildirim görülmeden kaybolmasın.
  if (document.hasFocus()) leave();
  else window.addEventListener("focus", leave, { once: true });
}
