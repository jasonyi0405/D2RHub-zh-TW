// Rebuilds src/features/runewords/properties.json from the game's own tables.
//   node scripts/runeword-properties.mjs <folder with blizzhackers/d2data JSON files>
// Totals include the runes' own socket bonuses for the recipe's item type.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { Converter } from "opencc-js";

const COMMIT = "51e7826e67515f4a84583ebaa882339aeeb99758";
const RUNEWORDS = new URL("../src/features/runewords/runewords.json", import.meta.url);
const OUTPUT = new URL("../src/features/runewords/properties.json", import.meta.url);
const FILES = ["runes", "gems", "properties", "propertygroups", "itemstatcost", "skills", "skilldesc", "localestrings-eng", "localestrings-chi"];

const folder = process.argv[2];
if (!folder) throw new Error(`Pass the folder that holds ${FILES.map((name) => `${name}.json`).join(", ")}`);
const [runes, gems, properties, groups, stats, skills, descriptions, english, taiwan] =
  FILES.map((name) => JSON.parse(readFileSync(join(folder, `${name}.json`), "utf8")));
const { runewords } = JSON.parse(readFileSync(RUNEWORDS, "utf8"));
const simplified = Converter({ from: "tw", to: "cn" });

// {0} is the value or range. The stat decides the order the game lists lines in.
const RESIST = [["fireresist", "fire"], ["lightresist", "lightning"], ["coldresist", "cold"], ["poisonresist", "poison"]];
const ATTRIBUTES = [["strength", "str"], ["dexterity", "dex"], ["vitality", "vit"], ["energy", "enr"]];
const TEXT = {
  "hit-skill": ["item_skillonhit", "{0}% Chance to Cast Level {1} {2} on Striking", "擊中時有 {0}% 機率施放等級 {1} {2}"],
  "att-skill": ["item_skillonattack", "{0}% Chance to Cast Level {1} {2} on Attack", "攻擊時有 {0}% 機率施放等級 {1} {2}"],
  "gethit-skill": ["item_skillongethit", "{0}% Chance to Cast Level {1} {2} When Struck", "被擊中時有 {0}% 機率施放等級 {1} {2}"],
  "kill-skill": ["item_skillonkill", "{0}% Chance to Cast Level {1} {2} When You Kill an Enemy", "擊殺敵人時有 {0}% 機率施放等級 {1} {2}"],
  "death-skill": ["item_skillondeath", "{0}% Chance to Cast Level {1} {2} When You Die", "死亡時有 {0}% 機率施放等級 {1} {2}"],
  "levelup-skill": ["item_skillonlevelup", "{0}% Chance to Cast Level {1} {2} When You Level Up", "升級時有 {0}% 機率施放等級 {1} {2}"],
  aura: ["item_aura", "Level {0} {1} Aura When Equipped", "裝備時獲得靈氣：等級 {0} {1}"],
  charged: ["item_charged_skill", "Level {1} {2} ({0} Charges)", "等級 {1} {2}（{0} 次聚氣）"],
  oskill: ["item_nonclassskill", "+{0} to {1}", "+{0} {1}"],
  skill: ["item_singleskill", "+{0} to {1} ({2} Only)", "+{0} {1}（限{2}）"],
  allskills: ["item_allskills", "+{0} to All Skills", "+{0} 所有技能"],
  classskills: ["item_addclassskills", "+{0} to {1} Skill Levels", "+{0} {1}技能等級"],
  skilltab: ["item_addskill_tab", "+{0} to {1} ({2} Only)", "+{0} {1}（限{2}）"],
  fireskill: ["item_elemskill", "+{0} to Fire Skills", "+{0} 火焰技能"],
  "charge-noconsume": ["item_charge_noconsume", "+{0}% Chance for Finishing Moves to Not Consume Charges", "終結技有 {0}% 機率不消耗聚氣"],

  move: ["item_fastermovevelocity", "+{0}% Faster Run/Walk", "+{0}% 跑步／行走速度"],
  swing: ["item_fasterattackrate", "+{0}% Increased Attack Speed", "+{0}% 攻擊速度"],
  cast: ["item_fastercastrate", "+{0}% Faster Cast Rate", "+{0}% 施法速度"],
  balance: ["item_fastergethitrate", "+{0}% Faster Hit Recovery", "+{0}% 打擊恢復速度"],
  block2: ["item_fasterblockrate", "+{0}% Faster Block Rate", "+{0}% 格擋速度"],
  block: ["toblock", "+{0}% Increased Chance of Blocking", "+{0}% 格擋機率"],

  "dmg%": ["item_maxdamage_percent", "+{0}% Enhanced Damage", "+{0}% 強化傷害", 129],
  "dmg-min": ["mindamage", "+{0} to Minimum Damage", "+{0} 最小傷害", 127],
  "dmg-max": ["maxdamage", "+{0} to Maximum Damage", "+{0} 最大傷害", 126],
  "dmg/lvl": ["item_maxdamage_perlevel", "+{0} to Maximum Damage per Character Level", "每角色等級 +{0} 最大傷害", 125],
  dmg: ["item_normaldamage", "+{0} Damage", "+{0} 傷害"],
  "ignore-ac": ["item_ignoretargetac", "Ignores Target's Defense", "無視目標防禦"],
  "reduce-ac": ["item_fractionaltargetac", "-{0}% Target Defense", "-{0}% 目標防禦"],
  "att%": ["item_tohit_percent", "+{0}% Bonus to Attack Rating", "+{0}% 命中值加成"],
  att: ["tohit", "+{0} to Attack Rating", "+{0} 命中值"],
  "dmg-demon": ["item_demondamage_percent", "+{0}% Damage to Demons", "+{0}% 對惡魔傷害"],
  "dmg-dem/lvl": ["item_damage_demon_perlevel", "+{0}% Damage to Demons per Character Level", "每角色等級 +{0}% 對惡魔傷害"],
  "att-demon": ["item_demon_tohit", "+{0} to Attack Rating Against Demons", "+{0} 對惡魔命中值"],
  "dmg-undead": ["item_undeaddamage_percent", "+{0}% Damage to Undead", "+{0}% 對不死生物傷害"],
  "att-undead": ["item_undead_tohit", "+{0} to Attack Rating Against Undead", "+{0} 對不死生物命中值"],
  "dmg-mag": ["magicmindam", "Adds {0} Magic Damage", "附加 {0} 魔法傷害"],
  "dmg-fire": ["firemindam", "Adds {0} Fire Damage", "附加 {0} 火焰傷害"],
  "dmg-ltng": ["lightmindam", "Adds {0} Lightning Damage", "附加 {0} 閃電傷害"],
  "dmg-cold": ["coldmindam", "Adds {0} Cold Damage", "附加 {0} 冰冷傷害"],
  "dmg-pois": ["poisonmindam", "+{0} Poison Damage Over {1} Seconds", "{1} 秒內造成 {0} 毒素傷害"],
  manasteal: ["manadrainmindam", "{0}% Mana Stolen per Hit", "每次擊中偷取 {0}% 法力"],
  lifesteal: ["lifedrainmindam", "{0}% Life Stolen per Hit", "每次擊中偷取 {0}% 生命"],
  "pierce-fire": ["passive_fire_pierce", "-{0}% to Enemy Fire Resistance", "-{0}% 敵人火焰抗性"],
  "pierce-ltng": ["passive_ltng_pierce", "-{0}% to Enemy Lightning Resistance", "-{0}% 敵人閃電抗性"],
  "pierce-cold": ["passive_cold_pierce", "-{0}% to Enemy Cold Resistance", "-{0}% 敵人冰冷抗性"],
  "pierce-pois": ["passive_pois_pierce", "-{0}% to Enemy Poison Resistance", "-{0}% 敵人毒素抗性"],
  "extra-fire": ["passive_fire_mastery", "+{0}% to Fire Skill Damage", "+{0}% 火焰技能傷害"],
  "extra-ltng": ["passive_ltng_mastery", "+{0}% to Lightning Skill Damage", "+{0}% 閃電技能傷害"],
  "extra-cold": ["passive_cold_mastery", "+{0}% to Cold Skill Damage", "+{0}% 冰冷技能傷害"],
  "extra-pois": ["passive_pois_mastery", "+{0}% to Poison Skill Damage", "+{0}% 毒素技能傷害"],
  "extra-mag": ["passive_mag_mastery", "+{0}% to Magic Skill Damage", "+{0}% 魔法技能傷害"],
  crush: ["item_crushingblow", "{0}% Chance of Crushing Blow", "{0}% 機率造成粉碎打擊"],
  deadly: ["item_deadlystrike", "{0}% Deadly Strike", "{0}% 致命打擊"],
  "deadly/lvl": ["item_deadlystrike_perlevel", "{0}% Deadly Strike per Character Level", "每角色等級 {0}% 致命打擊"],
  openwounds: ["item_openwounds", "{0}% Chance of Open Wounds", "{0}% 機率造成撕裂傷口"],
  noheal: ["item_preventheal", "Prevent Monster Heal", "阻止怪物恢復生命"],
  rip: ["item_restinpeace", "Slain Monsters Rest in Peace", "被擊殺的怪物無法復活"],
  stupidity: ["item_stupidity", "Hit Blinds Target +{0}", "擊中使目標目盲 +{0}"],
  howl: ["item_howl", "Hit Causes Monster to Flee {0}%", "擊中時有 {0}% 機率使怪物逃跑"],
  freeze: ["item_freeze", "Freezes Target +{0}", "凍結目標 +{0}"],
  slow: ["item_slow", "Slows Target by {0}%", "使目標減速 {0}%"],
  knock: ["item_knockback", "Knockback", "擊退"],
  pierce: ["item_pierce", "{0}% Piercing Attack", "{0}% 機率穿刺攻擊"],
  explosivearrow: ["item_explosivearrow", "Fires Explosive Arrows or Bolts (Level {0})", "射出爆裂箭（等級 {0}）"],
  "dmg-ac": ["item_damagetargetac", "{0} to Monster Defense per Hit", "每次擊中使怪物防禦 {0}"],

  "ac%": ["item_armor_percent", "+{0}% Enhanced Defense", "+{0}% 強化防禦"],
  "ac/lvl": ["item_armor_perlevel", "+{0} Defense per Character Level", "每角色等級 +{0} 防禦"],
  ac: ["armorclass", "+{0} Defense", "+{0} 防禦"],
  "ac-miss": ["armorclass_vs_missile", "+{0} Defense vs. Missile", "+{0} 對遠程攻擊防禦"],
  attributes: ["strength", "+{0} to All Attributes", "+{0} 所有屬性"],
  str: ["strength", "+{0} to Strength", "+{0} 力量"],
  "str/lvl": ["item_strength_perlevel", "+{0} to Strength per Character Level", "每角色等級 +{0} 力量"],
  dex: ["dexterity", "+{0} to Dexterity", "+{0} 敏捷"],
  vit: ["vitality", "+{0} to Vitality", "+{0} 體力"],
  "vit/lvl": ["item_vitality_perlevel", "+{0} to Vitality per Character Level", "每角色等級 +{0} 體力"],
  enr: ["energy", "+{0} to Energy", "+{0} 精力"],
  hp: ["maxhp", "+{0} to Life", "+{0} 生命"],
  "hp%": ["item_maxhp_percent", "+{0}% to Maximum Life", "+{0}% 最大生命"],
  "hp/lvl": ["item_hp_perlevel", "+{0} to Life per Character Level", "每角色等級 +{0} 生命"],
  regen: ["hpregen", "Replenish Life +{0}", "生命恢復 +{0}"],
  mana: ["maxmana", "+{0} to Mana", "+{0} 法力"],
  "mana%": ["item_maxmana_percent", "+{0}% to Maximum Mana", "+{0}% 最大法力"],
  "mana/lvl": ["item_mana_perlevel", "+{0} to Mana per Character Level", "每角色等級 +{0} 法力"],
  "regen-mana": ["manarecoverybonus", "Regenerate Mana {0}%", "法力恢復速度 {0}%"],
  stam: ["maxstamina", "+{0} Maximum Stamina", "+{0} 最大耐力"],
  stamdrain: ["item_staminadrainpct", "{0}% Slower Stamina Drain", "耐力消耗減緩 {0}%"],
  "res-pois-max": ["maxpoisonresist", "+{0}% to Maximum Poison Resist", "+{0}% 最大毒素抗性"],
  "res-cold-max": ["maxcoldresist", "+{0}% to Maximum Cold Resist", "+{0}% 最大冰冷抗性"],
  "res-ltng-max": ["maxlightresist", "+{0}% to Maximum Lightning Resist", "+{0}% 最大閃電抗性"],
  "res-fire-max": ["maxfireresist", "+{0}% to Maximum Fire Resist", "+{0}% 最大火焰抗性"],
  resistances: ["fireresist", "All Resistances +{0}", "所有抗性 +{0}"],
  fire: ["fireresist", "Fire Resist +{0}%", "火焰抗性 +{0}%"],
  lightning: ["lightresist", "Lightning Resist +{0}%", "閃電抗性 +{0}%"],
  cold: ["coldresist", "Cold Resist +{0}%", "冰冷抗性 +{0}%"],
  poison: ["poisonresist", "Poison Resist +{0}%", "毒素抗性 +{0}%"],
  "abs-mag": ["item_absorbmagic", "+{0} Magic Absorb", "+{0} 魔法吸收"],
  "abs-fire": ["item_absorbfire", "+{0} Fire Absorb", "+{0} 火焰吸收"],
  "abs-fire%": ["item_absorbfire_percent", "{0}% Fire Absorb", "{0}% 火焰吸收"],
  "abs-ltng%": ["item_absorblight_percent", "{0}% Lightning Absorb", "{0}% 閃電吸收"],
  "abs-cold%": ["item_absorbcold_percent", "{0}% Cold Absorb", "{0}% 冰冷吸收"],
  "red-dmg": ["normal_damage_reduction", "Physical Damage Taken Reduced by {0}", "受到的物理傷害減少 {0}"],
  "red-dmg%": ["damageresist", "Physical Damage Taken Reduced by {0}%", "受到的物理傷害減少 {0}%"],
  "red-mag": ["magic_damage_reduction", "Magic Damage Taken Reduced by {0}", "受到的魔法傷害減少 {0}"],
  nofreeze: ["item_cannotbefrozen", "Cannot Be Frozen", "無法被冰凍"],
  "half-freeze": ["item_halffreezeduration", "Half Freeze Duration", "冰凍時間減半"],
  "res-pois-len": ["item_poisonlengthresist", "Poison Length Reduced by {0}%", "中毒時間縮短 {0}%"],
  reanimate: ["item_reanimate", "{0}% Reanimate as: Returned", "{0}% 機率使敵人復活為骷髏（Returned）"],
  "mana-kill": ["item_manaafterkill", "+{0} to Mana after Each Kill", "每次擊殺 +{0} 法力"],
  "heal-kill": ["item_healafterkill", "+{0} Life after Each Kill", "每次擊殺 +{0} 生命"],
  "demon-heal": ["item_healafterdemonkill", "+{0} Life after Each Demon Kill", "每次擊殺惡魔 +{0} 生命"],
  thorns: ["item_attackertakesdamage", "Attacker Takes Damage of {0}", "攻擊者受到 {0} 傷害"],
  "dmg-to-mana": ["item_damagetomana", "{0}% Damage Taken Goes to Mana", "受到的傷害有 {0}% 轉為法力"],
  "gold%": ["item_goldbonus", "{0}% Extra Gold from Monsters", "怪物掉落金幣 +{0}%"],
  "gold%/lvl": ["item_find_gold_perlevel", "{0}% Extra Gold from Monsters per Character Level", "每角色等級怪物掉落金幣 +{0}%"],
  cheap: ["item_reducedprices", "Reduces All Vendor Prices by {0}%", "商人售價降低 {0}%"],
  "mag%": ["item_magicbonus", "{0}% Better Chance of Getting Magic Items", "+{0}% 取得魔法物品機率"],
  "mag%/lvl": ["item_find_magic_perlevel", "{0}% Better Chance of Getting Magic Items per Character Level", "每角色等級 +{0}% 取得魔法物品機率"],
  light: ["item_lightradius", "+{0} to Light Radius", "+{0} 照明範圍"],
  "rep-dur": ["item_replenish_durability", "Repairs 1 Durability in {0} Seconds", "每 {0} 秒修復 1 點耐久度"],
  ease: ["item_req_percent", "Requirements {0}%", "需求 {0}%"],
  indestruct: ["item_indesctructible", "Indestructible", "無法破壞", 0.5],
  ethereal: ["ethereal", "Ethereal (Cannot Be Repaired)", "無形（無法修復）", 0.2],
};

const CLASSES = {
  ama: ["Amazon", "亞馬遜"], sor: ["Sorceress", "法師"], nec: ["Necromancer", "死靈法師"], pal: ["Paladin", "聖騎士"],
  bar: ["Barbarian", "野蠻人"], dru: ["Druid", "德魯伊"], ass: ["Assassin", "刺客"], war: ["Warlock", "術士"],
};
const TABS = {
  0: ["ama", "Bow and Crossbow Skills", "弓和十字弓技能"], 7: ["nec", "Poison and Bone Skills", "毒素和白骨技能"],
  10: ["pal", "Offensive Auras", "攻擊靈氣"], 12: ["bar", "Combat Skills", "戰鬥技能"],
  16: ["dru", "Shape Shifting Skills", "變形技能"], 20: ["ass", "Martial Arts", "武學藝術"],
};
// Codes that share one line in the game, whatever their speed tier.
const SAME = {
  move2: "move", move3: "move", swing1: "swing", swing2: "swing", swing3: "swing", cast1: "cast", cast2: "cast", cast3: "cast",
  balance2: "balance", balance3: "balance", "res-fire": "fire", "res-ltng": "lightning", "res-cold": "cold", "res-pois": "poison",
};
const SKILL_LINES = new Set(["hit-skill", "att-skill", "gethit-skill", "kill-skill", "death-skill", "levelup-skill", "charged"]);
const FLAGS = new Set(["ignore-ac", "noheal", "rip", "knock", "nofreeze", "half-freeze", "indestruct", "ethereal"]);
// The app already uses the current game's name for this runeword.
const SKILL_NAMES = { Delirium: "精神錯亂" };

const lower = (table, key) => new Map(Object.values(table).map((row) => [String(row[key]).toLowerCase(), row]));
const skillByName = lower(skills, "skill");
const skillById = lower(skills, "*Id");
const description = lower(descriptions, "skilldesc");
const names = {};

/** Stores the translations and returns the English name used as key. */
function named(en, zhTW, bilingual = false) {
  // Players know skills by either name, and translations differ between game versions.
  if (zhTW) names[en] = [zhTW, simplified(zhTW)].map((name) => bilingual ? `${name} ${en}` : name);
  return en;
}
function skill(param) {
  const key = String(param).toLowerCase();
  const row = skillByName.get(key) ?? skillById.get(key);
  if (!row) throw new Error(`Unknown skill ${param}`);
  const text = description.get(String(row.skilldesc).toLowerCase())?.["str name"];
  const en = english[text] ?? row.skill;
  return { row, name: named(en, SKILL_NAMES[en] ?? taiwan[text], true) };
}
const className = (code) => named(...CLASSES[code]);

const number = (value) => String(Math.round(value * 1000) / 1000);
const range = (min, max) => min === max ? number(min) : `${number(min)}-${number(max)}`;

/** Lists the properties of one table row, opening up property groups. */
function* read(row, code, param, min, max, count) {
  for (let index = 1; index <= count; index += 1) {
    const name = row[code + index];
    if (!name) continue;
    const entry = { code: name, param: row[param + index], min: row[min + index], max: row[max + index] };
    if (properties[name]) yield entry;
    else if (groups[name]?.PickMode === 0) {
      for (let item = 1; item <= 8; item += 1) {
        const group = groups[name];
        if (group[`Prop${item}`]) yield { code: group[`Prop${item}`], param: group[`ParMin${item}`], min: group[`ModMin${item}`], max: group[`ModMax${item}`] };
      }
    } else throw new Error(`Unknown property ${name}`);
  }
}

function linesFor(word) {
  const matches = Object.values(runes).filter((row) => row.complete
    && word.runes.every((rune, index) => row[`Rune${index + 1}`] === `r${String(rune).padStart(2, "0")}`)
    && !row[`Rune${word.runes.length + 1}`]);
  const recipe = matches.length > 1 ? matches.find((row) => (row.itype1 === "tors") === (word.category === "armors")) : matches[0];
  if (!recipe) throw new Error(`No recipe for ${word.id}`);
  const slot = { weapons: "weapon", helms: "helm", armors: "helm", shields: "shield" }[word.category];

  const totals = new Map();
  const lines = [];
  const add = (key, min, max = min) => {
    const total = totals.get(key) ?? [0, 0];
    totals.set(key, [total[0] + min, total[1] + max]);
  };
  const apply = ({ code, param, min = 0, max = min }) => {
    const key = SAME[code] ?? code;
    if (SKILL_LINES.has(code)) lines.push([code, number(min), number(max), skill(param).name]);
    else if (code === "aura" || code === "oskill") lines.push([code, range(min, max), skill(param).name]);
    else if (code === "skill") {
      const { row, name } = skill(param);
      lines.push([code, range(min, max), name, className(row.charclass)]);
    } else if (code === "skilltab") {
      const [owner, en, zhTW] = TABS[param];
      lines.push([code, range(min, max), named(en, zhTW), className(owner)]);
    } else if (CLASSES[code]) lines.push(["classskills", range(min, max), className(code)]);
    else if (code === "res-all") RESIST.forEach(([, name]) => add(name, min, max));
    else if (code === "all-stats") ATTRIBUTES.forEach(([, name]) => add(name, min, max));
    else if (code === "dmg-elem") ["dmg-fire", "dmg-ltng", "dmg-cold"].forEach((name) => add(name, min, max));
    // Poison is stored per frame in 1/256 points, 25 frames a second.
    else if (code === "dmg-pois") lines.push([code, range(Math.floor(min * param / 256), Math.floor(max * param / 256)), number(param / 25)]);
    else if (code.endsWith("/lvl")) param ? add(key, param / 8) : add(key, min / 8, max / 8);
    else if (code === "rep-dur") add(key, 100 / param);
    else if (code === "howl") add(key, Math.floor(min * 100 / 128));
    else if (code === "reduce-ac") add(key, Math.abs(min), Math.abs(max));
    else if (TEXT[key]) add(key, min, max);
    else throw new Error(`No text for property ${code} in ${word.id}`);
  };
  for (const entry of read(recipe, "T1Code", "T1Param", "T1Min", "T1Max", 7)) apply(entry);
  for (const rune of word.runes) {
    const socket = Object.fromEntries(Object.entries(gems[`r${String(rune).padStart(2, "0")}`])
      .filter(([key]) => key.startsWith(`${slot}Mod`)).map(([key, value]) => [key.slice(slot.length).replace(/^Mod(\d)(\w+)$/, "$2$1"), value]));
    for (const entry of read(socket, "Code", "Param", "Min", "Max", 3)) apply(entry);
  }
  for (const [parts, combined] of [[RESIST, "resistances"], [ATTRIBUTES, "attributes"]]) {
    const values = parts.map(([, key]) => totals.get(key));
    if (values.every((value) => value && range(...value) === range(...values[0]))) {
      parts.forEach(([, key]) => totals.delete(key));
      totals.set(combined, values[0]);
    }
  }
  for (const [key, [min, max]] of totals) {
    if (FLAGS.has(key)) lines.push([key]);
    // A rune can cancel out what the recipe takes away.
    else if (min || max) lines.push([key, range(min, max)]);
  }
  const order = ([key]) => TEXT[key][3] ?? stats[TEXT[key][0]].descpriority ?? 0;
  return lines.map((line, index) => ({ line, index })).sort((a, b) => order(b.line) - order(a.line) || a.index - b.index).map(({ line }) => line);
}

const words = Object.fromEntries(runewords.map((word) => [word.id, linesFor(word)]));
const used = new Set(Object.values(words).flat().map(([key]) => key));
const text = Object.fromEntries(Object.entries(TEXT).filter(([key]) => used.has(key))
  .map(([key, [, en, zhTW]]) => [key, [en, zhTW, simplified(zhTW)]]));
const compact = (entries) => Object.entries(entries).map(([key, value]) => `    ${JSON.stringify(key)}: ${JSON.stringify(value)}`).join(",\n");
writeFileSync(OUTPUT, `{
  "source": ${JSON.stringify(`https://github.com/blizzhackers/d2data/tree/${COMMIT}`)},
  "text": {\n${compact(text)}\n  },
  "names": {\n${compact(names)}\n  },
  "words": {\n${compact(words)}\n  }
}\n`);
console.log(`${runewords.length} runewords, ${used.size} kinds of property, longest ${Math.max(...Object.values(words).map((lines) => lines.length))} lines`);
console.log(`Unused text: ${Object.keys(TEXT).filter((key) => !used.has(key)).join(", ") || "none"}`);
