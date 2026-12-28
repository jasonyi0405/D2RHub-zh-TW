import type { Runeword } from "./model";
import { magicProperties } from "./magicProperties";

interface SearchText {
  names: string[];
  /** Every property line with its translations. */
  properties: string[][];
}

const cache = new Map<string, SearchText>();

function searchText(word: Runeword): SearchText {
  let text = cache.get(word.id);
  if (!text) {
    const [first, ...others] = (["zh-TW", "zh-CN", "en-US"] as const).map((language) =>
      magicProperties(word.id, language).map((parts) => parts.join("").toLowerCase()));
    text = {
      names: [word.zhTW, word.zhCN, word.en].map((name) => name.toLowerCase()),
      properties: first.map((line, index) => [line, ...others.map((lines) => lines[index])]),
    };
    cache.set(word.id, text);
  }
  return text;
}

/** Chinese shorthand such as "冷抗" keeps the characters of "冰冷抗性" in order. */
function abbreviates(keyword: string, text: string): boolean {
  let from = 0;
  return [...keyword].every((character) => (from = text.indexOf(character, from) + 1) > 0);
}

/**
 * Finds words whose names or magic properties contain every keyword, in any language and order.
 * Each result lists the property lines that explain it, or "" when the name alone does.
 */
export function searchRunewords(words: readonly Runeword[], query: string): ReadonlyMap<string, string> {
  const occurs = (part: string) => words.some((word) => {
    const { names, properties } = searchText(word);
    return [names, ...properties].some((texts) => texts.some((text) => text.includes(part)));
  });
  const phrase = query.toLowerCase().trim().replace(/\s+/g, " ");
  // "faster cast" is one property, not "faster" in one line and "cast" in another.
  const keywords = occurs(phrase) ? [phrase] : phrase.split(" ");
  const matchers = keywords.map((keyword) => /^[\u3400-\u9fff]{2,}$/.test(keyword) && !occurs(keyword)
    ? (text: string) => abbreviates(keyword, text)
    : (text: string) => text.includes(keyword));
  const found = new Map<string, string>();
  for (const word of words) {
    const { names, properties } = searchText(word);
    const lines = new Set<number>();
    const matches = matchers.every((matcher) => {
      if (names.some(matcher)) return true;
      const hits = properties.flatMap((line, index) => line.some(matcher) ? [index] : []);
      for (const hit of hits) lines.add(hit);
      return hits.length > 0;
    });
    if (matches) found.set(word.id, [...lines].sort((a, b) => a - b).join());
  }
  return found;
}
