import {
  COUNTED_RUNEWORDS, EMPTY_FILTER, RUNES, RUNEWORDS, RUNE_BY_NUMBER, categoryProgress, countRecipes, filterRunewords,
  linkedIds, maximumSockets, missingRunes, parseProgress, progressBackupLine, runeNeeds, runeTier, sortRunewords, summarize,
  updateFilter, type AccountProgress, type RunewordFilter,
} from "./model";
import type { UiLanguage } from "../../localization/locale";
import { magicProperties } from "./magicProperties";
import { searchRunewords } from "./search";

function assert(condition: boolean, message: string) {
  if (!condition) throw new Error(`FAIL: ${message}`);
  console.log(`PASS: ${message}`);
}
const ids = (words: { id: string }[]) => words.map((word) => word.id);
const none = new Set<string>();
const nothing: AccountProgress = { completed: none, wanted: none, runes: {} };
const byId = new Map(RUNEWORDS.map((word) => [word.id, word]));

assert(RUNES.length === 33 && RUNES.every((rune, index) => rune.number === index + 1), "all 33 runes are numbered in order");
assert(RUNEWORDS.length === 104 && byId.size === 104, "104 runewords have unique progress keys");
assert(RUNEWORDS.every((word) => word.runes.length === word.sockets && word.runes.every((rune) => RUNE_BY_NUMBER.has(rune))),
  "every recipe fills its sockets with known runes");
assert(RUNEWORDS.every((word) => (word.category === "weapons") === (word.weapons.length > 0)), "only weapons list weapon types");
assert(RUNEWORDS.every((word) => word.sockets <= maximumSockets({ category: word.category, weapon: "all" })),
  "no recipe exceeds its category's sockets");
assert(byId.get("Enigma")!.runes.join() === "31,6,30" && byId.get("Infinity")!.runes.join() === "30,23,30,24",
  "recipes keep rune order and duplicates");
assert(byId.get("kings grace")!.en === "King's Grace", "display names are corrected without changing progress keys");

const linked = RUNEWORDS.filter((word) => linkedIds(word.id).length === 2);
assert(linked.length === 10 && COUNTED_RUNEWORDS.length === 99, "five linked recipes count once");
assert(linked.every((word) => {
  const [first, second] = linkedIds(word.id).map((id) => byId.get(id)!);
  return first.en === second.en && first.runes.join() === second.runes.join() && first.category !== second.category;
}), "linked entries are the same recipe in two categories");

assert(filterRunewords(EMPTY_FILTER, nothing).length === 104, "an empty filter shows everything");
assert(filterRunewords({ ...EMPTY_FILTER, category: "helms" }, nothing).length === 14, "category filter");
assert(ids(filterRunewords({ ...EMPTY_FILTER, category: "weapons", weapon: "wands" }, nothing)).join()
  === "Strength,White,Wind", "wands include two-socket melee recipes only");
const bows = ids(filterRunewords({ ...EMPTY_FILTER, category: "weapons", weapon: "bows" }, nothing));
assert(bows.includes("Faith") && bows.includes("Insight") && !bows.includes("Grief"), "bows exclude melee recipes");
assert(ids(filterRunewords({ ...EMPTY_FILTER, ladder: "non-ladder" }, nothing)).join() === "Mosaic", "non-ladder filter");
assert(filterRunewords({ ...EMPTY_FILTER, ladder: "ladder" }, nothing).every((word) => word.ladder === "ladder"), "ladder filter");
assert(ids(filterRunewords({ ...EMPTY_FILTER, rune: 33 }, nothing)).join() === "Breath of the Dying,Obsession_w,Void_w", "rune filter");
for (const query of ["謎團", "谜团", " enig "]) {
  assert(ids(filterRunewords({ ...EMPTY_FILTER, query }, nothing)).join() === "Enigma", `search finds Enigma by "${query}"`);
}

const sixSockets = { ...EMPTY_FILTER, category: "weapons" as const, sockets: 6 };
assert(updateFilter(sixSockets, { weapon: "wands" }).sockets === "all", "an impossible socket count resets");
assert(updateFilter({ ...sixSockets, weapon: "swords" }, { category: "all" }).weapon === "all", "leaving weapons resets the weapon type");
assert(updateFilter(sixSockets, { weapon: "swords" }).sockets === 6, "a possible socket count is kept");

const all = summarize(none);
assert(all.total === 99 && all.done === 0 && all.needed.length === 33, "an empty collection needs every rune");
const spirit = summarize(new Set(linkedIds("Spirit_sh")));
const need = (summary: typeof all, rune: number) => summary.needed.find((item) => item.rune.number === rune)?.count ?? 0;
assert(spirit.done === 1 && need(all, 7) - need(spirit, 7) === 1, "a linked recipe removes its runes once");
const lastWish = summarize(new Set(["Last Wish"]));
assert(need(all, 31) - need(lastWish, 31) === 3, "duplicate runes in one recipe are all counted");
const complete = summarize(new Set(ids(RUNEWORDS)));
assert(complete.done === 99 && complete.needed.length === 0, "a complete collection needs nothing");

const done = new Set(["Enigma", "kings grace", ...linkedIds("Dragon_a")]);
const roundTrip = parseProgress(`報告\n${progressBackupLine(done, new Date(0))}\n`)!;
assert(roundTrip.ids.sort().join() === [...done].sort().join() && roundTrip.unknown === 0, "backup line round-trips");
assert(countRecipes(roundTrip.ids) === 3, "imported linked recipes count once");
const partial = parseProgress('{"done":{"Spirit_sw":true,"Grief":false,"Future Word":true}}')!;
assert(partial.ids.sort().join() === "Spirit_sh,Spirit_sw" && partial.unknown === 1,
  "raw JSON restores linked halves, ignores unset entries and reports unknown ones");
for (const invalid of ["", "hello", "{}", "null", '{"done":[]}', "##D2R_PROGRESS##{broken##END##"]) {
  assert(parseProgress(invalid) === null, `rejects ${JSON.stringify(invalid)}`);
}

const overview = (completed: Set<string>) => categoryProgress(completed).map((item) => `${item.category} ${item.done}/${item.total}`).join();
assert(overview(new Set(["Spirit_sw", "Spirit_sh", "Enigma"])) === "all 2/99,weapons 1/58,helms 0/14,armors 1/22,shields 1/10",
  "a shared recipe counts in both item types but once overall");
assert([1, 15, 16, 25, 26, 33].map(runeTier).join() === "low,low,mid,mid,high,high", "rune tiers change at Io and Vex");

const propertyLines = (id: string, language: UiLanguage) => magicProperties(id, language).map((parts) => parts.join(""));
const everyLine = (["zh-TW", "zh-CN", "en-US"] as const).map((language) => RUNEWORDS.map((word) => propertyLines(word.id, language)));
assert(everyLine.every((words) => words.every((lines) => lines.length >= 4 && new Set(lines).size === lines.length
  && lines.every((line) => !/[{}]|undefined|\+-/.test(line)))), "every runeword lists complete, distinct properties in all languages");
assert(propertyLines("Enigma", "zh-TW").join("|") === "+2 所有技能|+45% 跑步／行走速度|+1 傳送 Teleport|+750-775 防禦|每角色等級 +0.75 力量|"
  + "+5% 最大生命|受到的物理傷害減少 8%|每次擊殺 +14 生命|受到的傷害有 15% 轉為法力|每角色等級 +1% 取得魔法物品機率", "properties combine the recipe with its runes");
const spiritLines = (id: string) => propertyLines(id, "en-US");
assert(spiritLines("Spirit_sw").includes("7% Life Stolen per Hit") && !spiritLines("Spirit_sh").includes("7% Life Stolen per Hit")
  && spiritLines("Spirit_sh").includes("Cold Resist +35%"), "the same recipe uses each item type's rune bonuses");
const rolls = (id: string) => magicProperties(id, "en-US").flatMap((parts) => parts.length > 1 ? [parts[1]] : []).join();
assert(rolls("Spirit_sw") === "+25-35%,+89-112,+3-8" && rolls("Enigma") === "+750-775" && rolls("Insight").startsWith("12-17"),
  "only values that differ between copies are marked, not fixed damage spans");
assert(!propertyLines("Malice", "en-US").some((line) => line.includes("Light Radius")), "bonuses that cancel out are not listed");

const search = (query: string, change: Partial<RunewordFilter> = {}, progress = nothing) =>
  ids(filterRunewords({ ...EMPTY_FILTER, ...change, query }, progress));
const castRate = search("施法速度");
assert(castRate.includes("Spirit_sh") && castRate.includes("Heart of the Oak") && !castRate.includes("Grief"), "search finds magic properties");
assert(search("施法").length > castRate.length || search("施法").join() === castRate.join(), "part of a property is enough");
assert(search("Faster CAST").join() === castRate.join() && search("施法速度 抗性").join() === search("抗性  施法速度").join(),
  "properties are found in every language and keywords in any order");
assert(search("抗性 施法速度").length < castRate.length && search("enigma 傳送").join() === "Enigma" && search("謎團 冥思").length === 0,
  "every keyword has to match, in the name or in a property");
assert(search("冷抗").length > 0 && search("冷抗").join() === search("冰冷抗性").join() && search("攻速").join() === search("攻擊速度").join(),
  "common Chinese short forms are understood");
assert(search("沒有這種").length === 0 && search("???").length === 0 && search("   ").length === 104, "nonsense finds nothing and blanks find everything");
const teleport = searchRunewords(RUNEWORDS, "傳送").get("Enigma")!;
assert(magicProperties("Enigma", "zh-TW")[Number(teleport)].join("") === "+1 傳送 Teleport" && searchRunewords(RUNEWORDS, "謎團").get("Enigma") === "",
  "a match in a property names its line, a match in the name does not");
const holy = search("holy");
assert(holy.indexOf("Holy Thunder") === 0 && holy.length > 1, "matching names come before matching properties");

const pocket = { 30: 1, 23: 2, 24: 1, 3: 1, 8: 1 };
assert(missingRunes(byId.get("Infinity")!, pocket).join() === "30" && missingRunes(byId.get("Leaf")!, pocket).length === 0
  && missingRunes(byId.get("Enigma")!, {}).join() === "31,6,30", "a rune on hand covers only one socket");
const planned: AccountProgress = { completed: new Set(["Leaf"]), wanted: new Set(["Infinity", "Enigma"]), runes: pocket };
assert(search("", { craftable: true }, planned).join() === "Leaf,Prudence" && search("", { craftable: true, status: "undone" }, planned).join() === "Prudence",
  "only recipes with every rune on hand can be made now");
assert(search("", { wanted: true }, planned).sort().join() === "Enigma,Infinity", "wanted filter");

const everything = filterRunewords(EMPTY_FILTER, nothing);
const sorted = (sort: Parameters<typeof sortRunewords>[1], runes = {}) => sortRunewords(everything, sort, runes);
const top = (word: { runes: number[] }) => Math.max(...word.runes);
const rises = (values: number[]) => values.every((value, index) => index === 0 || values[index - 1] <= value);
assert(rises(sorted("level").map((word) => word.level)) && rises(sorted("level-desc").map((word) => -word.level)), "sorts by level both ways");
assert(rises(sorted("rune").map(top)) && rises(sorted("rune-desc").map((word) => -top(word))), "sorts by highest rune both ways");
const closest = sorted("missing", pocket);
assert(rises(closest.map((word) => missingRunes(word, pocket).length)) && closest[0].id === "Leaf", "sorts by the fewest missing runes");
assert(sorted("default") === everything && ids(everything).join() === ids(RUNEWORDS).join(), "the default order is unchanged");

const crew = [
  { name: "Sorc", ...planned },
  { name: "Barb", completed: none, wanted: new Set(["Infinity"]), runes: { 30: 2 } },
];
const needOf = (rune: number, wantedOnly: boolean, accounts = crew) => runeNeeds(accounts, wantedOnly)[rune - 1];
const ber = needOf(30, true);
assert(ber.needed === 5 && ber.owned === 3 && ber.missing === 2 && ber.accounts.map((item) => `${item.name} ${item.needed}`).join() === "Sorc 3,Barb 2",
  "all accounts add up, pool their runes and show who needs them");
assert(needOf(24, true, crew.slice(0, 1)).missing === 0 && needOf(3, true).needed === 0, "wanted only leaves other recipes out");
assert(runeNeeds([{ name: "", ...nothing }], false).map((item) => item.missing).join()
  === RUNES.map((rune) => need(all, rune.number)).join(), "without plans the table equals the exported totals");
