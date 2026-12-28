import catalog from "./assets/catalog.json";
import type { UiLanguage } from "../../localization/locale";

/** Names come from the game in every language; nothing here is ever converted. */
const FIELD = { "zh-TW": "zhTW", "zh-CN": "zhCN", "en-US": "enUS" } as const;
const NOTE = { "zh-TW": "note", "zh-CN": "noteZhCN", "en-US": "noteEnUS" } as const;

type Named = { zhTW: string; zhCN: string; enUS: string };

export interface CatalogSkill extends Named {
  id: number;
  class: string;
  category: string;
  seconds: number;
  /** Whether the real duration depends on the level, or there is none. */
  varies: "fixed" | "level" | "none";
  note: string;
  noteZhCN: string;
  noteEnUS: string;
  group: number;
}

export const SKILLS = catalog.skills as unknown as readonly CatalogSkill[];
export const CLASSES: readonly (Named & { id: string })[] = catalog.classes;
export const SOUNDS: readonly (Named & { id: number })[] = [...catalog.sounds].sort((a, b) => a.id - b.id);

const byId = new Map(SKILLS.map(skill => [skill.id, skill]));

export const catalogSkill = (id: number) => byId.get(id);

export const nameOf = (item: Named, language: UiLanguage): string => item[FIELD[language]];

export function skillName(id: number, language: UiLanguage): string {
  const skill = byId.get(id);
  return skill ? nameOf(skill, language) : `#${id}`;
}

export function className(id: string, language: UiLanguage): string {
  const found = CLASSES.find(item => item.id === id);
  return found ? nameOf(found, language) : id;
}

export const noteOf = (skill: CatalogSkill, language: UiLanguage): string => skill[NOTE[language]];

/** Skills any class may have from its gear, then the class's own by category. */
export function skillSections(classId: string, language: UiLanguage): { title: string; skills: CatalogSkill[] }[] {
  const common = catalog.common.flatMap(id => byId.get(id) ?? []);
  const own = SKILLS.filter(skill => skill.class === classId);
  return [
    { title: language === "en-US" ? "Common" : "通用", skills: common },
    ...catalog.categoryNames.map(category => ({
      title: nameOf(category, language),
      skills: own.filter(skill => skill.category === category.zhTW),
    })),
  ].filter(section => section.skills.length > 0);
}
