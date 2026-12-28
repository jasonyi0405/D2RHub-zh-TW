import { Converter } from "opencc-js/cn2t";
import { TAIWAN_TERMS } from "./taiwanTerms";

export type UiLanguage = "zh-CN" | "zh-TW" | "en-US";

export function normalizeUiLanguage(language?: string | null): UiLanguage {
  if (language === "en" || language === "en-US") return "en-US";
  return language === "zh-TW" ? "zh-TW" : "zh-CN";
}

// Vite includes the converter and dictionaries in the application; no CDN/network.
const convert = Converter({ from: "cn", to: "twp" });
const cache = new Map<string, string>();

/** Fixed interface copy/templates only. Interpolate private values afterwards. */
export function toTaiwan(source: string): string {
  const cached = cache.get(source);
  if (cached !== undefined) return cached;
  let result = convert(source);
  for (const [phrase, replacement] of TAIWAN_TERMS) result = result.replaceAll(phrase, replacement);
  if (cache.size >= 4096) cache.clear();
  cache.set(source, result);
  return result;
}

export function uiCopy(
  chinese: string,
  english: string,
  language?: string | null,
  values: Record<string, string | number> = {},
): string {
  const locale = normalizeUiLanguage(language);
  const template = locale === "en-US" ? english : locale === "zh-TW" ? toTaiwan(chinese) : chinese;
  // One pass: a value containing another {placeholder} must remain literal data.
  return template.replace(/\{([\w.-]+)\}/g, (token, name: string) =>
    Object.prototype.hasOwnProperty.call(values, name) ? String(values[name]) : token);
}

type CopyTree<T> = T extends (...args: infer A) => infer R ? (...args: A) => R
  : T extends string ? (T extends "warning" ? T : string) : T extends readonly (infer U)[]
  ? CopyTree<U>[] : { [K in keyof T]: CopyTree<T[K]> };

/** Only call with module-owned constant copy, never with application/config data. */
export function taiwanCopy<T>(source: T): CopyTree<T> {
  if (typeof source === "string") return toTaiwan(source) as CopyTree<T>;
  if (Array.isArray(source)) return source.map(item => taiwanCopy(item)) as CopyTree<T>;
  if (source && typeof source === "object") {
    return Object.fromEntries(Object.entries(source).map(([key, value]) => [key, taiwanCopy(value)])) as CopyTree<T>;
  }
  return source as CopyTree<T>;
}

export function withTaiwanLocale<const C, const E>(
  copy: { "zh-CN": C; "en-US": E },
  formatters: Partial<CopyTree<C>> = {},
) {
  return { ...copy, "zh-TW": Object.assign({}, taiwanCopy(copy["zh-CN"]), formatters) as CopyTree<C> };
}
