import { api } from "../api";
import { t } from "../i18n";
import { h } from "./dom";

/** Yeni sürüm varsa sekmelerin altında çıkan güncelleme çubuğu. İnternet yoksa sessiz kalır. */
export function updateBanner() {
  const root = h("div", { className: "update", role: "status", hidden: true });
  let version: string | null = null;
  let later: string | null = null;
  let state: "new" | "installing" | "failed" = "new";

  const install = async () => {
    state = "installing";
    draw();
    try {
      // Kurulum başlayınca program kapanır. Geri dönerse kurulacak sürüm kalmamıştır.
      version = await api.update(true);
      state = "new";
    } catch {
      state = "failed";
    }
    draw();
  };

  const draw = () => {
    root.hidden = !version;
    if (!version) return;
    root.replaceChildren(
      h("span", {}, t(state === "new" ? "updateNew" : state === "installing" ? "updateInstalling" : "updateRetry", { v: version })),
      ...(state === "installing" ? [] : [
        h("button", { type: "button", className: "primary", onclick: () => void install() }, t("updateNow")),
        h("button", { type: "button", onclick: () => { later = version; version = null; draw(); } }, t("updateLater")),
      ]));
  };

  const check = async () => {
    // Çubuk açıksa veya kurulum sürüyorsa yeniden bakılmaz; "Sonra" denen sürüm bir daha sorulmaz.
    if (version) return;
    const found = await api.update(false).catch(() => null);
    if (found === later) return;
    version = found;
    draw();
    if (version) await api.announceUpdate();
  };

  return { root, draw, check };
}
