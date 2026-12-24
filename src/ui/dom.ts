type Child = Node | string | false | null | undefined;
type Props = Record<string, unknown>;

/** Küçük DOM yardımcısı. Metin her zaman textContent olarak eklenir; ilanlardan gelen yazı HTML sayılmaz. */
export function h<K extends keyof HTMLElementTagNameMap>(tag: K, props: Props = {}, ...children: Child[]): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === false) continue;
    if (key.startsWith("on")) node.addEventListener(key.slice(2), value as EventListener);
    else if (key in node && key !== "list") (node as unknown as Props)[key] = value;
    else node.setAttribute(key, String(value));
  }
  node.append(...children.filter((c): c is Node | string => !!c));
  return node;
}
