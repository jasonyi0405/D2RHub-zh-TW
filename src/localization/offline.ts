import { normalizeUiLanguage } from "./locale";
import { translateLegacyCopy } from "./legacy";

// Independent browser documents do not share the Tauri/React window lifecycle.
const meta = document.querySelector<HTMLMetaElement>('meta[name="d2rhub-ui-language"]')?.content;
const language = normalizeUiLanguage(new URL(location.href).searchParams.get("lang") ?? meta);
document.documentElement.lang = language;
const originals = new WeakMap<Node, { source: string; shown: string }>();
const attributes = new WeakMap<Element, Record<string, { source: string; shown: string }>>();
const names = ["title", "placeholder", "aria-label", "alt"];
const skip = (node: Element) => !!node.closest('script,style,pre,code,[data-i18n-skip],textarea,[contenteditable="true"]');
function translate(node: Node) {
  if (node.nodeType === Node.TEXT_NODE) {
    if (!node.parentElement || skip(node.parentElement)) return;
    const current = node.nodeValue ?? "";
    const previous = originals.get(node);
    const source = previous && (current === previous.shown || current === previous.source) ? previous.source : current;
    const shown = translateLegacyCopy(source, language);
    originals.set(node, { source, shown });
    if (current !== shown) node.nodeValue = shown;
  } else if (node instanceof Element && !skip(node)) {
    const record = attributes.get(node) ?? {};
    for (const name of names) {
      const current = node.getAttribute(name);
      if (current === null) continue;
      const previous = record[name];
      const source = previous && (current === previous.shown || current === previous.source) ? previous.source : current;
      const shown = translateLegacyCopy(source, language);
      record[name] = { source, shown };
      if (current !== shown) node.setAttribute(name, shown);
    }
    attributes.set(node, record);
    node.childNodes.forEach(translate);
  }
}
translate(document.documentElement);
if (language === "zh-TW") {
  new MutationObserver(records => {
    for (const record of records) {
      if (record.type === "childList") record.addedNodes.forEach(translate);
      else translate(record.target);
    }
  }).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: names });
}
