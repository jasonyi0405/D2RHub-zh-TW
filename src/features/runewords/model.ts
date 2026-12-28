/**
 * Runeword collection rules, adapted from awdrrawd/d2r-runeword-collection-notes
 * (MIT, see LICENSES/d2r-runeword-collection-notes). Pure functions only: the
 * window, storage and copy live elsewhere.
 */
import dataset from "./runewords.json";
import { searchRunewords } from "./search";

export type RunewordCategory = "weapons" | "helms" | "armors" | "shields";
export const RUNEWORD_CATEGORIES: readonly RunewordCategory[] = ["weapons", "helms", "armors", "shields"];
export type LadderAvailability = "any" | "ladder" | "non-ladder";

export interface Rune {
  number: number;
  en: string;
  zhTW: string;
  zhCN: string;
}

export interface Runeword {
  /** Upstream identifier. It is the progress key, so its spelling must not change. */
  id: string;
  en: string;
  zhTW: string;
  zhCN: string;
  category: RunewordCategory;
  weapons: string[];
  sockets: number;
  level: number;
  ladder: LadderAvailability;
  runes: number[];
}

export const RUNES = dataset.runes as Rune[];
export const RUNEWORDS = dataset.runewords as Runeword[];
export const RUNE_BY_NUMBER: ReadonlyMap<number, Rune> = new Map(RUNES.map((rune) => [rune.number, rune]));

export type RuneTier = "high" | "mid" | "low";
export const RUNE_TIERS: readonly RuneTier[] = ["high", "mid", "low"];

/** High runes start at Vex (#26), as players use the term. */
export const runeTier = (number: number): RuneTier => number >= 26 ? "high" : number >= 16 ? "mid" : "low";

const PARTNER = new Map<string, string>();
const PAIR_SECONDARY = new Set<string>();
for (const [primary, secondary] of dataset.linkedPairs as [string, string][]) {
  PARTNER.set(primary, secondary);
  PARTNER.set(secondary, primary);
  PAIR_SECONDARY.add(secondary);
}

/** One entry per recipe: a runeword usable in two item categories counts once. */
export const COUNTED_RUNEWORDS = RUNEWORDS.filter((word) => !PAIR_SECONDARY.has(word.id));

/** The same recipe listed under another item category is completed together. */
export function linkedIds(id: string): string[] {
  const partner = PARTNER.get(id);
  return partner ? [id, partner] : [id];
}

/** Runes on hand by rune number. */
export type RuneCounts = Readonly<Record<number, number>>;

/** What one account has recorded. */
export interface AccountProgress {
  completed: ReadonlySet<string>;
  wanted: ReadonlySet<string>;
  runes: RuneCounts;
}

/** Runes still missing for one copy of the recipe, in recipe order. */
export function missingRunes(word: Runeword, runes: RuneCounts): number[] {
  const left: Record<number, number> = { ...runes };
  return word.runes.filter((rune) => {
    if (!left[rune]) return true;
    left[rune] -= 1;
    return false;
  });
}

export const MELEE_WEAPONS = [
  "swords", "axes", "polearms", "spears", "hammers", "staves", "scepters", "maces",
  "clubs", "wands", "katars", "daggers", "orbs",
] as const;
export const MISSILE_WEAPONS = ["bows", "crossbows"] as const;
export const WEAPON_FILTERS = ["melee", "missile", ...MELEE_WEAPONS, ...MISSILE_WEAPONS] as const;
export type WeaponFilter = "all" | typeof WEAPON_FILTERS[number];

export interface RunewordFilter {
  category: "all" | RunewordCategory;
  weapon: WeaponFilter;
  sockets: "all" | number;
  ladder: "all" | "ladder" | "non-ladder";
  status: "all" | "undone" | "done";
  wanted: boolean;
  /** Only recipes that the runes on hand are enough for. */
  craftable: boolean;
  rune: number | null;
  query: string;
}

export const EMPTY_FILTER: RunewordFilter = {
  category: "all", weapon: "all", sockets: "all", ladder: "all", status: "all", wanted: false, craftable: false, rune: null, query: "",
};

const CATEGORY_MAX_SOCKETS: Record<RunewordCategory, number> = { weapons: 6, helms: 3, armors: 4, shields: 4 };
const WEAPON_MAX_SOCKETS: Partial<Record<WeaponFilter, number>> = {
  daggers: 3, katars: 3, orbs: 3, clubs: 3, wands: 2, maces: 5, scepters: 5,
};

export function maximumSockets(filter: Pick<RunewordFilter, "category" | "weapon">): number {
  if (filter.category === "all") return 6;
  if (filter.category !== "weapons") return CATEGORY_MAX_SOCKETS[filter.category];
  return WEAPON_MAX_SOCKETS[filter.weapon] ?? 6;
}

/** Applies a change and drops choices that the new category can no longer show. */
export function updateFilter(current: RunewordFilter, patch: Partial<RunewordFilter>): RunewordFilter {
  const next = { ...current, ...patch };
  if (next.category !== "weapons") next.weapon = "all";
  if (next.sockets !== "all" && next.sockets > maximumSockets(next)) next.sockets = "all";
  return next;
}

const includesAny = (values: readonly string[], candidates: readonly string[]) =>
  candidates.some((candidate) => values.includes(candidate));

function matchesWeapon(word: Runeword, weapon: WeaponFilter): boolean {
  if (weapon === "all") return true;
  if (weapon === "melee") return includesAny(word.weapons, ["melee", ...MELEE_WEAPONS]);
  if (weapon === "missile") return includesAny(word.weapons, ["missile", ...MISSILE_WEAPONS]);
  const family = (MISSILE_WEAPONS as readonly string[]).includes(weapon) ? "missile" : "melee";
  // A recipe for every melee weapon still needs a base with enough sockets.
  return includesAny(word.weapons, [weapon, family]) && word.sockets <= (WEAPON_MAX_SOCKETS[weapon] ?? 6);
}

export function filterRunewords(
  filter: RunewordFilter, { completed, wanted, runes }: AccountProgress, found = searchRunewords(RUNEWORDS, filter.query),
): Runeword[] {
  const visible = RUNEWORDS.filter((word) => {
    if (!found.has(word.id)) return false;
    if (filter.category !== "all" && word.category !== filter.category) return false;
    if (filter.category === "weapons" && !matchesWeapon(word, filter.weapon)) return false;
    if (filter.sockets !== "all" && word.sockets !== filter.sockets) return false;
    if (filter.ladder !== "all" && word.ladder !== filter.ladder) return false;
    if (filter.status !== "all" && completed.has(word.id) !== (filter.status === "done")) return false;
    if (filter.wanted && !wanted.has(word.id)) return false;
    if (filter.craftable && missingRunes(word, runes).length > 0) return false;
    return filter.rune === null || word.runes.includes(filter.rune);
  });
  // A match in the name is more likely the one meant than a match in a property.
  return [...visible.filter((word) => !found.get(word.id)), ...visible.filter((word) => found.get(word.id))];
}

export const RUNEWORD_SORTS = ["default", "level", "level-desc", "rune", "rune-desc", "missing"] as const;
export type RunewordSort = typeof RUNEWORD_SORTS[number];

/** Compares the highest runes first, then the next highest. */
function compareRunes(first: readonly number[], second: readonly number[]): number {
  const [a, b] = [first, second].map((runes) => [...runes].sort((x, y) => y - x));
  const index = a.findIndex((rune, position) => rune !== b[position]);
  return index < 0 ? a.length - b.length : a[index] - (b[index] ?? 0);
}

export function sortRunewords(words: Runeword[], sort: RunewordSort, runes: RuneCounts): Runeword[] {
  if (sort === "default") return words;
  const direction = sort.endsWith("-desc") ? -1 : 1;
  if (sort === "missing") {
    const missing = new Map(words.map((word) => [word, missingRunes(word, runes)]));
    return [...words].sort((a, b) => missing.get(a)!.length - missing.get(b)!.length
      || compareRunes(missing.get(a)!, missing.get(b)!));
  }
  return [...words].sort((a, b) => direction * (sort.startsWith("level") ? a.level - b.level : compareRunes(a.runes, b.runes)));
}

export interface RunewordSummary {
  total: number;
  done: number;
  remaining: Runeword[];
  /** Runes for every unfinished recipe, ascending by rune number. */
  needed: { rune: Rune; count: number }[];
}

export function summarize(completed: ReadonlySet<string>): RunewordSummary {
  const remaining = COUNTED_RUNEWORDS.filter((word) => !completed.has(word.id));
  const counts = new Map<number, number>();
  for (const word of remaining) {
    for (const rune of word.runes) counts.set(rune, (counts.get(rune) ?? 0) + 1);
  }
  return {
    total: COUNTED_RUNEWORDS.length,
    done: COUNTED_RUNEWORDS.length - remaining.length,
    remaining,
    needed: RUNES.filter((rune) => counts.has(rune.number))
      .map((rune) => ({ rune, count: counts.get(rune.number)! })),
  };
}

export interface RuneNeed {
  rune: Rune;
  /** For every unfinished recipe, before counting the runes on hand. */
  needed: number;
  owned: number;
  missing: number;
  accounts: { name: string; needed: number }[];
}

/** Runes for one or more accounts. Runes on hand are pooled, as they can be traded between them. */
export function runeNeeds(accounts: readonly (AccountProgress & { name: string })[], wantedOnly: boolean): RuneNeed[] {
  const needs = accounts.map(({ name, completed, wanted }) => {
    const counts = new Map<number, number>();
    for (const word of COUNTED_RUNEWORDS) {
      if (completed.has(word.id) || (wantedOnly && !wanted.has(word.id))) continue;
      for (const rune of word.runes) counts.set(rune, (counts.get(rune) ?? 0) + 1);
    }
    return { name, counts };
  });
  return RUNES.map((rune) => {
    const byAccount = needs.map(({ name, counts }) => ({ name, needed: counts.get(rune.number) ?? 0 }));
    const needed = byAccount.reduce((sum, item) => sum + item.needed, 0);
    const owned = accounts.reduce((sum, account) => sum + (account.runes[rune.number] ?? 0), 0);
    return { rune, needed, owned, missing: Math.max(0, needed - owned), accounts: byAccount.filter((item) => item.needed > 0) };
  });
}

export interface CategoryProgress {
  category: "all" | RunewordCategory;
  done: number;
  total: number;
}

/** A recipe shared by two item types appears under both, but only once in "all". */
export function categoryProgress(completed: ReadonlySet<string>): CategoryProgress[] {
  const count = (category: CategoryProgress["category"], words: Runeword[]) => ({
    category, total: words.length, done: words.filter((word) => completed.has(word.id)).length,
  });
  return [
    count("all", COUNTED_RUNEWORDS),
    ...RUNEWORD_CATEGORIES.map((category) => count(category, RUNEWORDS.filter((word) => word.category === category))),
  ];
}

const KNOWN_IDS = new Set(RUNEWORDS.map((word) => word.id));
const PROGRESS_MARKER = /##D2R_PROGRESS##(.+?)##END##/;

/** The website's own backup line, so files travel in both directions. */
export function progressBackupLine(completed: ReadonlySet<string>, exportedAt: Date): string {
  const done = Object.fromEntries(RUNEWORDS.filter((word) => completed.has(word.id)).map((word) => [word.id, true]));
  return `##D2R_PROGRESS##${JSON.stringify({ version: 2, done, exported: exportedAt.toISOString() })}##END##`;
}

export interface ImportedProgress {
  ids: string[];
  /** Entries this version does not know. They are reported, never guessed. */
  unknown: number;
}

/** Reads a backup from the website or this module. Returns null when it is not one. */
export function parseProgress(text: string): ImportedProgress | null {
  let parsed: unknown;
  try {
    parsed = JSON.parse((PROGRESS_MARKER.exec(text)?.[1] ?? text).replace(/^\uFEFF/, ""));
  } catch {
    return null;
  }
  const done = (parsed as { done?: unknown } | null)?.done;
  if (!done || typeof done !== "object" || Array.isArray(done)) return null;
  const marked = Object.entries(done).filter(([, value]) => value === true).map(([id]) => id);
  const known = marked.filter((id) => KNOWN_IDS.has(id));
  return {
    // Older website backups may hold only one half of a linked recipe.
    ids: [...new Set(known.flatMap(linkedIds))],
    unknown: marked.length - known.length,
  };
}

/** Recipes, counted once each, contained in an arbitrary id list. */
export function countRecipes(ids: Iterable<string>): number {
  const set = new Set(ids);
  return COUNTED_RUNEWORDS.filter((word) => set.has(word.id)).length;
}
