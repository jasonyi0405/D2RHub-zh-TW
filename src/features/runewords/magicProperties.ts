import type { UiLanguage } from "../../localization/locale";
import data from "./properties.json";

type Line = [key: string, ...values: string[]];

const text = data.text as unknown as Record<string, [en: string, zhTW: string, zhCN: string]>;
const names = data.names as unknown as Record<string, [zhTW: string, zhCN: string]>;
const words = data.words as unknown as Record<string, Line[]>;
// "Adds 1-50 Lightning Damage" is the damage of every copy, not a value that differs between copies.
const DAMAGE_SPANS = new Set(["dmg-fire", "dmg-ltng", "dmg-cold", "dmg-mag"]);
const ROLL = /([+-]?\d[\d.]*-\d[\d.]*%?)/;

/**
 * Recipe and rune bonuses combined for the item type, in the order the game lists them.
 * A line whose value is rolled when the item is made is split into [before, roll, after]; others have one part.
 */
export function magicProperties(id: string, language: UiLanguage): string[][] {
  const translation = language === "zh-TW" ? 0 : 1;
  const name = (value: string) => language === "en-US" ? value : names[value]?.[translation] ?? value;
  return (words[id] ?? []).map(([key, ...values]) => {
    const line = text[key][language === "en-US" ? 0 : translation + 1]
      .replace(/\{(\d)\}/g, (_, index) => name(values[Number(index)]))
      // Some runewords lower a bonus that usually rises.
      .replace("+-", "-");
    return DAMAGE_SPANS.has(key) ? [line] : line.split(ROLL);
  });
}
