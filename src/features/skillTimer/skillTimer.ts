import { invokeCommand } from "../../platform/tauri";
import { withTaiwanLocale, type UiLanguage } from "../../localization/locale";
import { catalogSkill } from "./catalog";

export const SKILL_TIMER_CHANGED = "skill-timer-changed" as const;

/** In the settings: the window of the main account, whichever that is. */
export const MAIN_WINDOW = "main";
/** In the settings: the reminder is the user's own file. */
export const OWN_SOUND = 99;

export type SkillTimerEffect = "radial" | "bar" | "none";
export type SkillTimerCorner = "tl" | "tr" | "bl" | "br";
export type SkillTimerPositionBy = "shared" | "profile" | "account";

export interface SkillTimerLook {
  icon: number;
  effect: SkillTimerEffect;
  show_timer: boolean;
  timer_font: number;
  timer_pos: SkillTimerCorner;
  minutes: boolean;
  show_key: boolean;
  key_font: number;
  key_pos: SkillTimerCorner;
  show_name: boolean;
  background: number;
}

export interface TimedSkill {
  id: string;
  skill: number;
  key: string;
  key2: string;
  /** Empty for every game window, `main`, or an account. */
  window: string;
  /** Accounts, or `main`, that see the timer too. */
  also: string[];
  group: number;
  seconds: number;
  warn: number;
  sound: number;
  sound_file: string;
  volume: number;
  center: boolean;
}

export interface SkillProfile {
  id: string;
  name: string;
  class: string;
  per_row: number;
  /** Accounts that use it; none means all. */
  accounts: string[];
  skills: TimedSkill[];
}

export interface SkillTimerSettings {
  enabled: boolean;
  active: number;
  next_key: string;
  prev_key: string;
  clear_key: string;
  clear_ignore: string[];
  clear_on_leave: boolean;
  loose_modifiers: boolean;
  follow_scale: boolean;
  per_account: boolean;
  account_profiles: Record<string, string>;
  position_by: SkillTimerPositionBy;
  target_window: string;
  look: SkillTimerLook;
  profiles: SkillProfile[];
}

export interface SkillTimerState {
  settings: SkillTimerSettings;
  unlocked: boolean;
  has_main_account: boolean;
}

export type SoundProblem = "missing" | "too_large" | "not_wave";

/** Parts of the look are sent on their own; lists are always sent whole. */
export type SkillTimerChanges = Partial<Omit<SkillTimerSettings, "look">> & { look?: Partial<SkillTimerLook> };

export const DEFAULT_KEYS = { next_key: "PageDown", prev_key: "PageUp" } as const;

export const skillTimerGateway = {
  state: () => invokeCommand<SkillTimerState>("skill_timer_get_state"),
  icons: () => invokeCommand<Record<string, string>>("skill_timer_get_icons"),
  change: (changes: SkillTimerChanges) =>
    invokeCommand<SkillTimerState>("skill_timer_change_settings", { changes }),
  chooseProfile: (account: string, profile: string) =>
    invokeCommand<SkillTimerState>("skill_timer_choose_profile", { account, profile }),
  resetPosition: (profile: string) =>
    invokeCommand<SkillTimerState>("skill_timer_reset_position", { profile }),
  setUnlocked: (unlocked: boolean) =>
    invokeCommand<SkillTimerState>("skill_timer_set_unlocked", { unlocked }),
  setPreview: (profile: string | null) => invokeCommand<void>("skill_timer_set_preview", { profile }),
  trySound: (sound: number, file: string, volume: number) =>
    invokeCommand<SoundProblem | null>("skill_timer_try_sound", { sound, file, volume }),
  chooseSoundFile: async (title: string): Promise<string | null> => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const chosen = await open({ multiple: false, title, filters: [{ name: "WAV", extensions: ["wav"] }] });
    return typeof chosen === "string" ? chosen : null;
  },
};

export function applyChanges(settings: SkillTimerSettings, changes: SkillTimerChanges): SkillTimerSettings {
  const { look, ...rest } = changes;
  return { ...settings, ...rest, look: { ...settings.look, ...look } };
}

// ── Profiles and skills ──

const newId = () => globalThis.crypto?.randomUUID?.().replace(/-/g, "")
  ?? `${Date.now().toString(36)}${Math.random().toString(36).slice(2)}`;

export const suggestedWarning = (seconds: number) => seconds <= 6 ? 1 : seconds <= 30 ? 3 : 10;

export function newSkill(skill: number): TimedSkill {
  const known = catalogSkill(skill);
  const seconds = known?.seconds ?? 60;
  return {
    id: newId(), skill, key: "", key2: "", window: "", also: [], group: known?.group ?? 0, seconds,
    warn: suggestedWarning(seconds), sound: 0, sound_file: "", volume: 20, center: false,
  };
}

/** Another picture brings its own numbers, unless they were set by hand. */
export function withPicture(skill: TimedSkill, picture: number): TimedSkill {
  const before = newSkill(skill.skill);
  const after = newSkill(picture);
  const kept = <K extends "seconds" | "warn" | "group">(field: K) =>
    skill[field] === before[field] ? after[field] : skill[field];
  return { ...skill, skill: picture, seconds: kept("seconds"), warn: kept("warn"), group: kept("group") };
}

export const newProfile = (name: string, classId: string): SkillProfile =>
  ({ id: newId(), name, class: classId, per_row: 10, accounts: [], skills: [] });

export function copyProfile(profile: SkillProfile, taken: readonly string[]): SkillProfile {
  const base = profile.name.replace(/ \d+$/, "");
  let number = 2;
  while (taken.includes(`${base} ${number}`)) number += 1;
  return {
    ...structuredClone(profile),
    id: newId(),
    name: `${base} ${number}`,
    skills: profile.skills.map(skill => ({ ...skill, id: newId() })),
  };
}

/** Without separate accounts everybody may use everything. */
export function usableProfiles(settings: SkillTimerSettings, account: string): SkillProfile[] {
  if (!settings.per_account || !account) return settings.profiles;
  return settings.profiles.filter(profile => !profile.accounts.length || profile.accounts.includes(account));
}

/** Which profile an account's windows show: its choice, the shared one, or the first it may use. */
export function profileInUse(settings: SkillTimerSettings, account: string): SkillProfile | undefined {
  const usable = usableProfiles(settings, account);
  const chosen = settings.per_account && account ? settings.account_profiles[account] : undefined;
  const shared = settings.profiles[Math.min(settings.active, settings.profiles.length - 1)];
  return usable.find(profile => profile.id === chosen) ?? usable.find(profile => profile === shared) ?? usable[0];
}

// ── Texts ──

const COPY = withTaiwanLocale({
  "zh-CN": {
    title: "技能倒计时",
    enable: "显示技能倒计时",
    enableHelp: "按下技能快捷键后，在游戏窗口上显示图标与剩余时间；鼠标会穿透，也不会拦截按键。",
    rowHelp: "在游戏窗口上显示技能图标与剩余时间；悬浮窗主题、背景不透明度和“全部移回”不影响它。",
    openSettings: "设置",
    profilesAndSkills: "配置与技能",
    displayAndControl: "显示与操作",

    accountsUse: "各账号使用的配置",
    otherWindows: "其他窗口（共用）",
    everyWindow: "所有游戏窗口",
    noneUsable: "没有可以使用的配置",
    profiles: "配置",
    noProfiles: "还没有配置。先新增一个，再加入技能。",
    add: "新增",
    copy: "复制",
    rename: "改名",
    remove: "删除",
    cancel: "取消",
    confirm: "确定",
    addProfile: "新增配置",
    renameProfile: "修改配置名称",
    profileName: "名称",
    nameTaken: "已经有同名的配置",
    removeProfile: "删除配置",
    removeQuestion: "要删除“{name}”吗？里面的 {count} 个技能也会一起删除，无法恢复。",
    className: "职业",
    perRow: "每行显示数量",
    usedBy: "哪些账号会用到",
    usedByHelp: "都不勾选就是全部账号。",
    unknownAccount: "{id}（目前读不到）",

    skills: "技能",
    noSkills: "这个配置还没有技能。",
    addSkill: "新增技能",
    addChosen: "加入 {count} 个",
    choosePicture: "选择图标",
    noKey: "未设置",
    edit: "编辑 {name}",
    moveUp: "上移 {name}",
    moveDown: "下移 {name}",
    removeSkill: "删除 {name}",
    picture: "图标",
    change: "更换",
    firstKey: "主快捷键",
    secondKey: "副快捷键",
    pressKey: "请按键…",
    clearKey: "清除 {name}",
    restoreKey: "还原 {name}",
    clear: "清除",
    restore: "还原",
    middle: "鼠标中键",
    side1: "鼠标侧键 1",
    side2: "鼠标侧键 2",
    wheelUp: "滚轮向上",
    wheelDown: "滚轮向下",
    seconds: "持续时间（秒）",
    secondsByLevel: "会随技能等级改变，请照游戏里技能说明的“持续时间”填",
    secondsNone: "游戏里没有固定时间，秒数只是提醒",
    warn: "开始闪烁（秒）",
    warnHelp: "剩下这么多秒时开始闪烁，0 是不闪。",
    group: "互斥群组",
    groupHelp: "同一组里按了新的，旧的就清除。",
    noGroup: "不使用",
    sound: "提醒音",
    soundHelp: "开始闪烁时播放一次。",
    noSound: "无",
    ownSound: "自选 .wav",
    chooseFile: "选择文件",
    tryIt: "试听",
    volume: "音量",
    center: "在画面中央显示倒计时",
    centerHelp: "从开始闪烁到结束，在画面中央多显示一个大图标。",
    window: "只在这个窗口有效",
    also: "施放后也显示在这些账号",
    alsoHelp: "例如野蛮人帮主号加上战吼，主号也会开始倒计时。主号自己也有这个技能时只显示一个图标，以后放的为准。只看有没有按快捷键，不知道对方身上是否真的有效果。这些账号要由 D2RHub 启动。",
    allWindows: "所有游戏窗口",
    mainAccount: "主号",
    noMainAccount: "还没有在“自动跟房”设置主号。",
    soundMissing: "找不到这个文件",
    soundTooLarge: "文件太大，请选短一点的",
    soundNotWave: "不能播放，请选一般的 .wav 文件",

    conflictSwitch: "和切换或清除的快捷键相同",
    conflictHub: "和 D2RHub 自己的快捷键相同",
    conflictRoom: "和建房、跟房的快捷键相同",

    appearance: "外观",
    placement: "位置与窗口",
    keys: "按键与清除",
    icon: "图标大小",
    effect: "视觉效果",
    radial: "圆形冷却",
    bar: "进度条",
    none: "不显示",
    timerText: "倒计时文字",
    keyText: "快捷键文字",
    fontSize: "字体大小",
    corner: "位置",
    topLeft: "左上",
    topRight: "右上",
    bottomLeft: "左下",
    bottomRight: "右下",
    format: "时间格式",
    asSeconds: "秒",
    asMinutes: "分:秒",
    showName: "显示配置名称",
    background: "背景不透明度",
    followScale: "跟着窗口缩放",
    followScaleHelp: "关闭后，在每个游戏窗口上大小都一样。",
    target: "目标窗口",
    targetMainHelp: "小号会盖住主号下半部，请把面板移到上半部。",
    lock: "锁定位置",
    lockHelp: "取消勾选后，可以在游戏里用左键拖动面板。在游戏里按住 Ctrl+Alt，在面板上按右键也能移动。",
    lockOff: "打开“显示技能倒计时”后才能移动。",
    perAccount: "每个账号分开",
    perAccountHelp: "每个账号记住自己的配置和倒计时。换职业要自己切换配置。",
    positionBy: "位置分开记",
    byShared: "所有窗口共用",
    byProfile: "每个配置各自",
    byAccount: "每个账号各自",
    resetPosition: "恢复默认位置",
    resetDone: "已恢复默认位置",
    previousProfile: "上一个配置",
    nextProfile: "下一个配置",
    clearTimers: "清除倒计时",
    clearTimersHelp: "只清除当前这个账号的。",
    ignoreBefore: "忽略前一个按键",
    ignoreBeforeHelp: "清除键的前一个按键在这里时，这次不清除。例如用 ESC 关掉背包，前一个按的是 I。",
    addKey: "新增按键",
    clearOnLeave: "离开游戏时自动清除",
    looseModifiers: "按着 Shift、Ctrl、Alt 时也算",
    looseModifiersHelp: "例如设置 F9 时，按 Shift+F9 也算。",
    chatNote: "游戏的聊天窗口开着时，按键一样会算，因为从外面看不出来。",
  },
  "en-US": {
    title: "Skill Timers",
    enable: "Show Skill Timers",
    enableHelp: "Shows an icon and the time left on the game window after you press a skill key. The mouse passes through it and no key is held back.",
    rowHelp: "Skill icons with the time left on the game window. The overlay theme, background opacity and Move all here do not affect them.",
    openSettings: "Settings",
    profilesAndSkills: "Profiles & skills",
    displayAndControl: "Display & control",

    accountsUse: "Profile of each account",
    otherWindows: "Other windows (shared)",
    everyWindow: "All game windows",
    noneUsable: "No profile to use",
    profiles: "Profiles",
    noProfiles: "No profiles yet. Add one, then add skills to it.",
    add: "Add",
    copy: "Copy",
    rename: "Rename",
    remove: "Delete",
    cancel: "Cancel",
    confirm: "OK",
    addProfile: "Add a profile",
    renameProfile: "Rename the profile",
    profileName: "Name",
    nameTaken: "Another profile has this name",
    removeProfile: "Delete the profile",
    removeQuestion: "Delete “{name}” with its {count} skills? This cannot be undone.",
    className: "Class",
    perRow: "Icons per row",
    usedBy: "Accounts that use it",
    usedByHelp: "Select none to let every account use it.",
    unknownAccount: "{id} (cannot be read now)",

    skills: "Skills",
    noSkills: "This profile has no skills yet.",
    addSkill: "Add skills",
    addChosen: "Add {count}",
    choosePicture: "Choose an icon",
    noKey: "Not set",
    edit: "Edit {name}",
    moveUp: "Move {name} up",
    moveDown: "Move {name} down",
    removeSkill: "Delete {name}",
    picture: "Icon",
    change: "Change",
    firstKey: "First key",
    secondKey: "Second key",
    pressKey: "Press a key…",
    clearKey: "Clear {name}",
    restoreKey: "Restore {name}",
    clear: "Clear",
    restore: "Restore",
    middle: "Middle button",
    side1: "Side button 1",
    side2: "Side button 2",
    wheelUp: "Wheel up",
    wheelDown: "Wheel down",
    seconds: "Duration (seconds)",
    secondsByLevel: "Changes with the skill level. Use the “Duration” from the skill description in the game.",
    secondsNone: "There is no fixed duration in the game. The seconds are only a reminder.",
    warn: "Start flashing (seconds)",
    warnHelp: "Flashes when this many seconds are left. 0 never flashes.",
    group: "Exclusive group",
    groupHelp: "Pressing one skill of a group clears the others.",
    noGroup: "None",
    sound: "Reminder sound",
    soundHelp: "Plays once when the flashing starts.",
    noSound: "None",
    ownSound: "Your own .wav",
    chooseFile: "Choose a file",
    tryIt: "Listen",
    volume: "Volume",
    center: "Countdown in the middle of the screen",
    centerHelp: "Also shows a large icon in the middle of the screen from the first flash to the end.",
    window: "Only in this window",
    also: "Also show it on these accounts",
    alsoHelp: "For example, a barbarian's shout then also counts down on the primary account. If that account has the same skill, one icon shows whichever was cast last. Only the key press is known, not whether the other character really got the effect. D2RHub must have started these accounts.",
    allWindows: "All game windows",
    mainAccount: "Primary account",
    noMainAccount: "No primary account is set under Room Automation yet.",
    soundMissing: "The file was not found",
    soundTooLarge: "The file is too large. Choose a shorter one.",
    soundNotWave: "It cannot be played. Choose an ordinary .wav file.",

    conflictSwitch: "Same as a key that switches or clears",
    conflictHub: "Same as one of D2RHub's own shortcuts",
    conflictRoom: "Same as a room shortcut",

    appearance: "Appearance",
    placement: "Position & window",
    keys: "Keys & clearing",
    icon: "Icon size",
    effect: "Visual effect",
    radial: "Radial",
    bar: "Progress bar",
    none: "None",
    timerText: "Countdown text",
    keyText: "Key text",
    fontSize: "font size",
    corner: "position",
    topLeft: "Top left",
    topRight: "Top right",
    bottomLeft: "Bottom left",
    bottomRight: "Bottom right",
    format: "Time format",
    asSeconds: "Seconds",
    asMinutes: "Min:sec",
    showName: "Show the profile name",
    background: "Background opacity",
    followScale: "Scale with the window",
    followScaleHelp: "When off, the panel has the same size on every game window.",
    target: "Target window",
    targetMainHelp: "Other game windows may cover the lower half of the primary one. Move the panel to the upper half.",
    lock: "Lock position",
    lockHelp: "Turn this off to drag the panel in the game with the left button. You can also hold Ctrl+Alt in the game and right-click the panel to move it.",
    lockOff: "Turn on Show Skill Timers to move the panel.",
    perAccount: "Separate for each account",
    perAccountHelp: "Each account remembers its own profile and timers. Switch the profile yourself when you change class.",
    positionBy: "Remember the position",
    byShared: "Once for all windows",
    byProfile: "For each profile",
    byAccount: "For each account",
    resetPosition: "Reset position",
    resetDone: "Back to the default position",
    previousProfile: "Previous profile",
    nextProfile: "Next profile",
    clearTimers: "Clear the timers",
    clearTimersHelp: "Only those of the current account.",
    ignoreBefore: "Ignore after these keys",
    ignoreBeforeHelp: "The clear key does nothing right after one of these keys. Example: I opened the inventory and ESC closes it.",
    addKey: "Add a key",
    clearOnLeave: "Clear when leaving a game",
    looseModifiers: "Also count with Shift, Ctrl or Alt held",
    looseModifiersHelp: "For example, Shift+F9 then also counts as F9.",
    chatNote: "Keys also count while the chat window of the game is open, because that cannot be seen from outside.",
  },
});

export type SkillTimerCopy = Record<keyof typeof COPY["en-US"], string>;

export const SKILL_TIMER_COPY: Record<UiLanguage, SkillTimerCopy> = {
  ...COPY,
  "zh-TW": {
    ...COPY["zh-TW"],
    rowHelp: "在遊戲視窗上顯示技能圖示與剩餘時間；懸浮視窗主題、背景不透明度和「全部移回」都不影響它。",
    removeQuestion: "要刪除「{name}」嗎？裡面的 {count} 個技能也會一起刪除，無法復原。",
    secondsByLevel: "會隨技能等級改變，請照遊戲裡技能說明的「持續時間」填",
    noMainAccount: "還沒有在「自動跟房」設定主號。",
    lockOff: "開啟「顯示技能倒數」後才能移動。",
    timerText: "倒數文字",
    center: "在畫面中央顯示倒數",
    clearTimers: "清除倒數",
    clearTimersHelp: "只清除目前這個帳號的。",
    perAccountHelp: "每個帳號記住自己的配置和倒數。換職業要自己切換配置。",
    fontSize: "字體大小",
  },
};

export function shortcutText(shortcut: string, copy: SkillTimerCopy): string {
  const spoken: Record<string, string> = {
    Middle: copy.middle, X1: copy.side1, X2: copy.side2, WheelUp: copy.wheelUp, WheelDown: copy.wheelDown,
  };
  return shortcut.replace(/(Middle|X1|X2|WheelUp|WheelDown)$/, name => spoken[name]);
}

export function soundProblemText(problem: SoundProblem, copy: SkillTimerCopy): string {
  return { missing: copy.soundMissing, too_large: copy.soundTooLarge, not_wave: copy.soundNotWave }[problem];
}
