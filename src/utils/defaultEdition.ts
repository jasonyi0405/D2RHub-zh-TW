import { normalizeUiLanguage } from "../localization/locale";
import type { GameEdition } from "./recognitionSource";

const isSimplified = (language?: string | null) => normalizeUiLanguage(language) === "zh-CN";

/** The game edition a page opens on: the one that goes with the interface language, among those set up. */
export function defaultEdition(language?: string | null, paths: Partial<Record<GameEdition, string | null>> = {}): GameEdition {
  const order: GameEdition[] = isSimplified(language) ? ["CN", "Global", "Steam"] : ["Global", "Steam", "CN"];
  return order.find(edition => paths[edition]?.trim()) ?? order[0];
}

/** The server regions to suggest for a new account, the likeliest first. */
export function suggestedRegions(language?: string | null): ("CN" | "KR" | "NA")[] {
  if (isSimplified(language)) return ["CN", "KR"];
  return [normalizeUiLanguage(language) === "en-US" ? "NA" : "KR", "CN"];
}
