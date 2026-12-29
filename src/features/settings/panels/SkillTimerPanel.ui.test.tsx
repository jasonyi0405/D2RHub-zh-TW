import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Converter } from "opencc-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import keySource from "../../../../src-tauri/src/capabilities/skill_timer/keys.rs?raw";
import { useAccounts } from "../../../store/accounts";
import type { AccountMeta, GlobalConfig } from "../../../store/types";
import catalog from "../../skillTimer/assets/catalog.json";
import { NAMED_KEYS } from "../../skillTimer/keys";
import {
  applyChanges, newProfile, newSkill, SKILL_TIMER_COPY,
  type SkillTimerChanges, type SkillTimerSettings, type SkillTimerState, type TimedSkill,
} from "../../skillTimer/skillTimer";
import { OverlayPanel } from "./OverlayPanel";
import { SkillTimerPanel } from "./SkillTimerPanel";

// These tests click through whole panels; five seconds is too short on a busy computer.
vi.setConfig({ testTimeout: 20_000 });

const native = vi.hoisted(() => ({
  invoke: vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>(),
  listeners: new Set<() => void>(),
  openFile: vi.fn<() => Promise<string | null>>(),
}));
vi.mock("../../../platform/tauri", () => ({
  invokeCommand: native.invoke,
  listenEvent: vi.fn(async (_name: string, callback: () => void) => {
    native.listeners.add(callback);
    return () => native.listeners.delete(callback);
  }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: native.openFile }));

const FROZEN_ARMOR = 40;
const BATTLE_ORDERS = 149;
const BATTLE_COMMAND = 155;
const skill = (id: number, changes: Partial<TimedSkill> = {}) => ({ ...newSkill(id), id: `skill-${id}`, ...changes });
const SETTINGS: SkillTimerSettings = {
  enabled: true, active: 0, next_key: "PageDown", prev_key: "PageUp", clear_key: "", clear_ignore: [], clear_on_leave: true,
  loose_modifiers: false, follow_scale: true, per_account: true, account_profiles: {}, position_by: "shared", target_window: "",
  look: {
    icon: 80, effect: "radial", show_timer: true, timer_font: 24, timer_pos: "br", minutes: false,
    show_key: false, key_font: 24, key_pos: "tl", show_name: false, background: 0,
  },
  profiles: [
    { ...newProfile("Boss", "sor"), id: "boss", skills: [skill(BATTLE_COMMAND, { key: "F9" }), skill(FROZEN_ARMOR, { key: "F10" })] },
    { ...newProfile("Trap", "ass"), id: "trap", accounts: ["a2", "gone-7"] },
  ],
};
const CONFIG = {
  app_language: "zh-TW", theme_overlay: "onyx", overlay_opacity: 90, enable_tz_overlay: false, enable_stats_overlay: false,
  installed_optional_modules: ["overlays"], shortcut_bindings_json: '{"1":"Ctrl+Alt+1"}',
  launch_scheme_shortcuts: [], show_main_window_shortcut: "Alt+H", hide_main_window_shortcut: "Alt+H",
} as unknown as GlobalConfig;
const ACCOUNTS = [["a1", "Sorc"], ["a2", "Sin"]].map(([id, display_name], order) => ({ id, display_name, order })) as unknown as AccountMeta[];
let state: SkillTimerState;
let soundProblem: string | null;

beforeEach(() => {
  native.listeners.clear();
  native.invoke.mockReset();
  native.openFile.mockReset();
  soundProblem = null;
  useAccounts.setState({ accounts: ACCOUNTS });
  state = { settings: structuredClone(SETTINGS), unlocked: false, has_main_account: false };
  const changed = () => { for (const listener of native.listeners) listener(); return structuredClone(state); };
  native.invoke.mockImplementation(async (command, args) => {
    switch (command) {
      case "skill_timer_get_state": return structuredClone(state);
      case "skill_timer_get_icons": return Object.fromEntries(catalog.skills.map(item => [item.id, `data:${item.id}`]));
      case "skill_timer_change_settings": state.settings = applyChanges(state.settings, args!.changes as SkillTimerChanges); return changed();
      case "skill_timer_choose_profile": {
        const { account, profile } = args as { account: string; profile: string };
        if (account) state.settings.account_profiles[account] = profile;
        else state.settings.active = state.settings.profiles.findIndex(item => item.id === profile);
        return changed();
      }
      case "skill_timer_set_unlocked": state.unlocked = args!.unlocked as boolean; return changed();
      case "skill_timer_reset_position": return changed();
      case "skill_timer_try_sound": return soundProblem;
      case "room_automation_get_config": return { config: { enabled: true, shortcut: "Num+", join_shortcut: "Num-" } };
      default: return null;
    }
  });
});
afterEach(cleanup);

const calls = (command: string) => native.invoke.mock.calls.filter(call => call[0] === command);
const last = <T,>(items: T[]) => items[items.length - 1];
const changes = () => calls("skill_timer_change_settings").map(call => call[1]!.changes as SkillTimerChanges);
const profile = (id = "boss") => state.settings.profiles.find(item => item.id === id)!;
const COPY = SKILL_TIMER_COPY["zh-TW"];

async function open(language = "zh-TW") {
  const view = render(<SkillTimerPanel config={{ ...CONFIG, app_language: language } as GlobalConfig} />);
  await screen.findByRole("switch", { name: SKILL_TIMER_COPY[language as "zh-TW"].enable });
  return { ...view, user: userEvent.setup() };
}
const button = (name: string) => screen.getByRole("button", { name });
const keyField = (label: string) => screen.getByRole("button", { name: new RegExp(`^${label}: `) });

describe("display and control", () => {
  it("applies every setting as soon as it is changed", async () => {
    const { user } = await open();
    for (const [name, change] of [
      [COPY.timerText, { look: { show_timer: false } }], [COPY.timerText, { look: { show_timer: true } }],
      [COPY.keyText, { look: { show_key: true } }], [COPY.showName, { look: { show_name: true } }],
      [COPY.followScale, { follow_scale: false }], [COPY.clearOnLeave, { clear_on_leave: false }],
      [COPY.looseModifiers, { loose_modifiers: true }], [COPY.perAccount, { per_account: false }],
    ] as const) {
      await user.click(screen.getByRole("switch", { name }));
      await waitFor(() => expect(last(changes())).toEqual(change));
    }
    for (const [name, change] of [[COPY.bar, { effect: "bar" }], [COPY.none, { effect: "none" }], [COPY.asMinutes, { minutes: true }]] as const) {
      await user.click(screen.getByRole("radio", { name }));
      expect(last(changes())).toEqual({ look: change });
    }
    for (const [name, value, change] of [
      [`${COPY.timerText} ${COPY.fontSize}`, "30", { look: { timer_font: 30 } }], [`${COPY.timerText} ${COPY.corner}`, "tl", { look: { timer_pos: "tl" } }],
      [`${COPY.keyText} ${COPY.fontSize}`, "12", { look: { key_font: 12 } }], [`${COPY.keyText} ${COPY.corner}`, "bl", { look: { key_pos: "bl" } }],
      [COPY.target, "a2", { target_window: "a2" }], [COPY.target, "main", { target_window: "main" }], [COPY.positionBy, "account", { position_by: "account" }],
    ] as const) {
      await user.selectOptions(screen.getByRole("combobox", { name }), value);
      expect(last(changes())).toEqual(change);
    }
    expect(screen.getByText(COPY.noMainAccount)).toBeTruthy();
    for (const [name, value, change] of [[COPY.icon, "110", { icon: 110 }], [COPY.background, "40", { background: 40 }]] as const) {
      fireEvent.change(screen.getByRole("slider", { name }), { target: { value } });
      await waitFor(() => expect(last(changes())).toEqual({ look: change }));
    }
    await user.click(screen.getByRole("switch", { name: COPY.enable }));
    expect(last(changes())).toEqual({ enabled: false });
    // Everything can still be prepared while it is off, but nothing is there to move.
    expect(screen.getByRole("switch", { name: COPY.lock })).toHaveProperty("disabled", true);
    expect(screen.getByRole("slider", { name: COPY.icon })).toHaveProperty("disabled", false);
  }, 20_000);

  it("follows the lock when a right click in the game changes it, and resets the position", async () => {
    const { user } = await open();
    const lock = screen.getByRole("switch", { name: COPY.lock });
    await user.click(lock);
    expect(last(calls("skill_timer_set_unlocked"))[1]).toEqual({ unlocked: true });
    await waitFor(() => expect(lock.getAttribute("aria-checked")).toBe("false"));
    state.unlocked = false;
    for (const listener of native.listeners) listener();
    await waitFor(() => expect(lock.getAttribute("aria-checked")).toBe("true"));
    await user.click(button(COPY.resetPosition));
    expect(last(calls("skill_timer_reset_position"))[1]).toEqual({ profile: "boss" });
    expect(await screen.findByText(COPY.resetDone)).toBeTruthy();
  });
});

describe("profiles", () => {
  const listed = () => within(screen.getByRole("region", { name: COPY.profilesAndSkills })).getAllByRole("button", { pressed: false })
    .concat(screen.getAllByRole("button", { pressed: true })).map(item => item.textContent);

  it("shows the edited profile without changing what an account uses", async () => {
    const { user, unmount } = await open();
    await waitFor(() => expect(last(calls("skill_timer_set_preview"))[1]).toEqual({ profile: "boss" }));
    await user.click(button("Trap 刺客"));
    await waitFor(() => expect(last(calls("skill_timer_set_preview"))[1]).toEqual({ profile: "trap" }));
    expect(calls("skill_timer_choose_profile")).toHaveLength(0);
    expect(changes()).toHaveLength(0);
    unmount();
    expect(last(calls("skill_timer_set_preview"))[1]).toEqual({ profile: null });
  });

  it("switches at once when the accounts are not separate", async () => {
    state.settings.per_account = false;
    const { user } = await open();
    expect(screen.queryByRole("combobox", { name: "Sorc" })).toBeNull();
    expect(screen.queryByText(COPY.usedBy)).toBeNull();
    await user.click(button("Trap 刺客"));
    expect(last(calls("skill_timer_choose_profile"))[1]).toEqual({ account: "", profile: "trap" });
    await waitFor(() => expect(screen.getByRole("combobox", { name: COPY.everyWindow })).toHaveProperty("value", "trap"));
  });

  it("lets each account choose among the profiles it may use", async () => {
    const { user } = await open();
    const choices = (name: string) => within(screen.getByRole("combobox", { name })).getAllByRole("option").map(option => option.textContent);
    expect(choices("Sorc")).toEqual(["Boss"]);
    expect(choices("Sin")).toEqual(["Boss", "Trap"]);
    expect(choices(COPY.otherWindows)).toEqual(["Boss", "Trap"]);
    await user.selectOptions(screen.getByRole("combobox", { name: "Sin" }), "trap");
    expect(last(calls("skill_timer_choose_profile"))[1]).toEqual({ account: "a2", profile: "trap" });
    // PageUp in the game.
    state.settings.account_profiles.a2 = "boss";
    for (const listener of native.listeners) listener();
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Sin" })).toHaveProperty("value", "boss"));
  });

  it("adds, copies, renames and deletes, sorted by name", async () => {
    const { user } = await open();
    await user.click(button(COPY.add));
    let dialog = within(screen.getByRole("dialog"));
    await user.type(dialog.getByRole("textbox", { name: COPY.profileName }), "Boss");
    expect(dialog.getByRole("alert").textContent).toBe(COPY.nameTaken);
    expect(dialog.getByRole("button", { name: COPY.confirm })).toHaveProperty("disabled", true);
    await user.clear(dialog.getByRole("textbox", { name: COPY.profileName }));
    await user.type(dialog.getByRole("textbox", { name: COPY.profileName }), "Alpha");
    await user.selectOptions(dialog.getByRole("combobox", { name: COPY.className }), "pal");
    await user.click(dialog.getByRole("button", { name: COPY.confirm }));
    await waitFor(() => expect(state.settings.profiles.map(item => item.name)).toEqual(["Alpha", "Boss", "Trap"]));
    expect(state.settings.profiles[0]).toMatchObject({ class: "pal", per_row: 10, accounts: [], skills: [] });
    expect(await screen.findByText(COPY.noSkills)).toBeTruthy();

    await user.click(button("Boss 魔法使"));
    await user.click(button(COPY.copy));
    await waitFor(() => expect(state.settings.profiles.map(item => item.name)).toEqual(["Alpha", "Boss", "Boss 2", "Trap"]));
    const copied = state.settings.profiles[2];
    expect(copied.skills.map(item => item.skill)).toEqual([BATTLE_COMMAND, FROZEN_ARMOR]);
    expect(copied.skills.some(item => profile().skills.some(other => other.id === item.id))).toBe(false);

    await user.click(button(COPY.rename));
    dialog = within(screen.getByRole("dialog"));
    const name = dialog.getByRole("textbox", { name: COPY.profileName });
    expect(name).toHaveProperty("value", "Boss 2");
    await user.clear(name);
    await user.type(name, "Zoo{Enter}");
    await waitFor(() => expect(state.settings.profiles.map(item => item.name)).toEqual(["Alpha", "Boss", "Trap", "Zoo"]));
    expect(last(state.settings.profiles).id).toBe(copied.id);

    await user.click(button(COPY.remove));
    dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByText("要刪除「Zoo」嗎？裡面的 2 個技能也會一起刪除，無法復原。")).toBeTruthy();
    await user.click(dialog.getByRole("button", { name: COPY.cancel }));
    expect(state.settings.profiles).toHaveLength(4);
    await user.click(button(COPY.remove));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: COPY.remove }));
    await waitFor(() => expect(state.settings.profiles.map(item => item.name)).toEqual(["Alpha", "Boss", "Trap"]));
    expect(listed().length).toBeGreaterThan(0);
  });

  it("changes class, icons per row and accounts, and keeps accounts that cannot be read", async () => {
    const { user } = await open();
    await user.click(button("Trap 刺客"));
    expect(screen.getByRole("checkbox", { name: "gone-7（目前讀不到）" })).toHaveProperty("checked", true);
    await user.click(screen.getByRole("checkbox", { name: "Sorc" }));
    await waitFor(() => expect(profile("trap").accounts).toEqual(["a2", "gone-7", "a1"]));
    await user.click(screen.getByRole("checkbox", { name: "Sin" }));
    await waitFor(() => expect(profile("trap").accounts).toEqual(["gone-7", "a1"]));
    await user.selectOptions(screen.getByRole("combobox", { name: COPY.className }), "bar");
    await waitFor(() => expect(profile("trap").class).toBe("bar"));
    const perRow = screen.getByRole("spinbutton", { name: COPY.perRow });
    await user.clear(perRow);
    await user.type(perRow, "99{Enter}");
    await waitFor(() => expect(profile("trap").per_row).toBe(30));
    expect(perRow).toHaveProperty("value", "30");
    await user.clear(perRow);
    await user.tab();
    expect(perRow).toHaveProperty("value", "30");
  });

  it("starts empty and helps to begin", async () => {
    state.settings.profiles = [];
    await open();
    expect(screen.getByText(COPY.noProfiles)).toBeTruthy();
    expect(button(COPY.copy)).toHaveProperty("disabled", true);
    expect(last(calls("skill_timer_set_preview"))?.[1]).toEqual({ profile: null });
  });
});

describe("skills", () => {
  it("adds several at once with their suggested numbers", async () => {
    const { user } = await open();
    await user.click(button(COPY.addSkill));
    const dialog = within(screen.getByRole("dialog"));
    const sections = dialog.getAllByRole("region").map(section => section.getAttribute("aria-label"));
    expect(sections[0]).toBe("通用");
    expect(dialog.getByRole("combobox", { name: COPY.className })).toHaveProperty("value", "sor");
    await user.click(within(dialog.getByRole("region", { name: "通用" })).getByRole("button", { name: "戰鬥命令" }));
    await user.selectOptions(dialog.getByRole("combobox", { name: COPY.className }), "pal");
    const holyShield = catalog.skills.find(item => item.enUS === "Holy Shield")!;
    await user.click(dialog.getByRole("button", { name: holyShield.zhTW }));
    await user.click(dialog.getByRole("button", { name: "加入 2 個" }));
    await waitFor(() => expect(profile().skills.map(item => item.skill)).toEqual([BATTLE_COMMAND, FROZEN_ARMOR, BATTLE_ORDERS, holyShield.id]));
    expect(last(profile().skills)).toMatchObject({ key: "", key2: "", seconds: holyShield.seconds, sound: 0, volume: 20, center: false, window: "" });
  });

  it("orders and deletes", async () => {
    const { user } = await open();
    expect(button("上移 戰鬥指揮")).toHaveProperty("disabled", true);
    await user.click(button("下移 戰鬥指揮"));
    await waitFor(() => expect(profile().skills.map(item => item.skill)).toEqual([FROZEN_ARMOR, BATTLE_COMMAND]));
    await user.click(button("刪除 冰封甲"));
    await waitFor(() => expect(profile().skills.map(item => item.skill)).toEqual([BATTLE_COMMAND]));
  });

  it("edits every field of one skill", async () => {
    const { user } = await open();
    await user.click(button("編輯 冰封甲"));
    const one = () => profile().skills[1];
    for (const [name, value, field, wanted] of [
      [COPY.seconds, "0", "seconds", 1], [COPY.seconds, "250", "seconds", 250], [COPY.warn, "0", "warn", 0],
    ] as const) {
      const input = screen.getByRole("spinbutton", { name });
      await user.clear(input);
      await user.type(input, `${value}{Enter}`);
      await waitFor(() => expect(one()[field]).toBe(wanted));
    }
    for (const [name, value, field, wanted] of [
      [COPY.group, "3", "group", 3], [COPY.window, "a1", "window", "a1"], [COPY.sound, "15", "sound", 15],
    ] as const) {
      await user.selectOptions(screen.getByRole("combobox", { name }), value);
      await waitFor(() => expect(one()[field]).toBe(wanted));
    }
    fireEvent.change(screen.getByRole("slider", { name: COPY.volume }), { target: { value: "65" } });
    await waitFor(() => expect(one().volume).toBe(65));
    await user.click(button(COPY.tryIt));
    expect(last(calls("skill_timer_try_sound"))[1]).toEqual({ sound: 15, file: "", volume: 65 });
    await user.click(screen.getByRole("switch", { name: COPY.center }));
    await waitFor(() => expect(one().center).toBe(true));

    // Another picture keeps what was set by hand and brings the rest.
    await user.click(button(COPY.change));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "碎冰甲" }));
    await waitFor(() => expect(one().skill).not.toBe(FROZEN_ARMOR));
    expect(one()).toMatchObject({ id: `skill-${FROZEN_ARMOR}`, seconds: 250, group: 3, key: "F10", sound: 15 });
    expect(profile().skills[0]).toEqual(SETTINGS.profiles[0].skills[0]);
  });

  it("lets other accounts see a skill's timer too", async () => {
    state.settings.profiles[0].skills[0].also = ["gone-9"];
    const { user, unmount } = await open();
    await user.click(button("編輯 戰鬥指揮"));
    const choices = () => within(screen.getByRole("group", { name: COPY.also }));
    expect(choices().getAllByRole("checkbox").map(box => (box as HTMLInputElement).labels![0].textContent))
      .toEqual([COPY.mainAccount, "Sorc", "Sin", "gone-9（目前讀不到）"]);
    await user.click(choices().getByRole("checkbox", { name: "Sin" }));
    await waitFor(() => expect(profile().skills[0].also).toEqual(["gone-9", "a2"]));
    expect(screen.queryByText(COPY.noMainAccount)).toBeNull();
    await user.click(choices().getByRole("checkbox", { name: COPY.mainAccount }));
    await waitFor(() => expect(profile().skills[0].also).toEqual(["gone-9", "a2", "main"]));
    expect(screen.getByText(COPY.noMainAccount)).toBeTruthy();
    await user.click(choices().getByRole("checkbox", { name: /gone-9/ }));
    await waitFor(() => expect(profile().skills[0].also).toEqual(["a2", "main"]));
    expect(profile().accounts).toEqual([]);
    expect(profile().skills[1].also).toEqual([]);
    unmount();

    // One timer for every window needs no choice.
    state.settings.per_account = false;
    const shared = await open();
    await shared.user.click(button("編輯 戰鬥指揮"));
    expect(screen.queryByRole("group", { name: COPY.also })).toBeNull();
  });

  it("plays the user's own file and says why it cannot", async () => {
    const { user } = await open();
    await user.click(button("編輯 戰鬥指揮"));
    native.openFile.mockResolvedValueOnce(null);
    await user.selectOptions(screen.getByRole("combobox", { name: COPY.sound }), "99");
    expect(profile().skills[0].sound).toBe(0);
    native.openFile.mockResolvedValueOnce("C:\\sounds\\horn.wav");
    await user.selectOptions(screen.getByRole("combobox", { name: COPY.sound }), "99");
    await waitFor(() => expect(profile().skills[0]).toMatchObject({ sound: 99, sound_file: "C:\\sounds\\horn.wav" }));
    expect(screen.getByText("horn.wav")).toBeTruthy();
    for (const [problem, text] of [["missing", COPY.soundMissing], ["too_large", COPY.soundTooLarge], ["not_wave", COPY.soundNotWave]]) {
      soundProblem = problem;
      await user.click(button(COPY.tryIt));
      expect((await screen.findByRole("alert")).textContent).toBe(text);
    }
  });
});

describe("choosing a key", () => {
  const press = (keyCode: number, held: Partial<KeyboardEventInit> = {}, code = "") => fireEvent.keyDown(window, { keyCode, code, ...held });

  it("takes keys, mouse buttons and the wheel, with Ctrl, Shift and Alt", async () => {
    const { user } = await open();
    const field = () => keyField(COPY.clearTimers);
    for (const [act, stored, shown] of [
      [() => press(0x1b), "Escape", "Escape"],
      [() => press(0x09), "Tab", "Tab"],
      [() => press(0x79, { shiftKey: true }), "Shift+F10", "Shift+F10"],
      [() => press(0x31, { ctrlKey: true, shiftKey: true, altKey: true }), "Ctrl+Shift+Alt+1", "Ctrl+Shift+Alt+1"],
      [() => press(229, {}, "KeyQ"), "Q", "Q"],
      [() => press(0x6b), "Num+", "Num+"],
      [() => fireEvent.mouseDown(document.body, { button: 1 }), "Middle", "滑鼠中鍵"],
      [() => fireEvent.mouseDown(document.body, { button: 3, ctrlKey: true }), "Ctrl+X1", "Ctrl+滑鼠側鍵 1"],
      [() => fireEvent.wheel(document.body, { deltaY: -100 }), "WheelUp", "滾輪向上"],
      [() => fireEvent.wheel(document.body, { deltaX: 100, shiftKey: true }), "Shift+WheelDown", "Shift+滾輪向下"],
    ] as const) {
      await user.click(field());
      expect(field().textContent).toBe(COPY.pressKey);
      act();
      await waitFor(() => expect(state.settings.clear_key).toBe(stored));
      await waitFor(() => expect(field().textContent).toBe(shown));
    }
    await user.click(button("清除 清除倒數"));
    await waitFor(() => expect(state.settings.clear_key).toBe(""));
    expect(field().textContent).toBe(COPY.noKey);
  }, 20_000);

  it("pauses the shortcuts while it waits, and gives up without a change", async () => {
    const { user } = await open();
    const paused = () => last(calls("set_shortcut_capture_active"))?.[1]?.active;
    const field = keyField(COPY.nextProfile);
    for (const giveUp of [
      () => fireEvent.mouseDown(document.body, { button: 0 }), () => fireEvent.blur(window), () => fireEvent.click(field),
    ]) {
      await user.click(field);
      await waitFor(() => expect(paused()).toBe(true));
      press(0x10, { shiftKey: true }); // Shift alone is not a key yet.
      press(0x5b, { metaKey: true });
      expect(field.textContent).toBe(COPY.pressKey);
      giveUp();
      await waitFor(() => expect(paused()).toBe(false));
      expect(field.textContent).toBe("PageDown");
    }
    expect(changes()).toHaveLength(0);
  });

  it("restores the keys that switch, and keeps the list of ignored keys", async () => {
    const { user } = await open();
    await user.click(button(`清除 ${COPY.previousProfile}`));
    await waitFor(() => expect(state.settings.prev_key).toBe(""));
    await user.click(button(`還原 ${COPY.previousProfile}`));
    await waitFor(() => expect(state.settings.prev_key).toBe("PageUp"));
    for (const code of [0x49, 0x43, 0x49]) {
      await user.click(button(COPY.addKey));
      press(code);
      await waitFor(() => expect(button(COPY.addKey)).toBeTruthy());
    }
    await waitFor(() => expect(state.settings.clear_ignore).toEqual(["I", "C"]));
    await user.click(button("清除 I"));
    await waitFor(() => expect(state.settings.clear_ignore).toEqual(["C"]));
  });

  it("points out keys that do something else too, and still takes them", async () => {
    const { user } = await open();
    await user.click(button("編輯 戰鬥指揮"));
    for (const [act, stored, text] of [
      [() => press(0x22), "PageDown", COPY.conflictSwitch],
      [() => press(0x6d), "Num-", COPY.conflictRoom],
      [() => press(0x31, { ctrlKey: true, altKey: true }), "Ctrl+Alt+1", COPY.conflictHub],
      [() => press(0x48, { altKey: true }), "Alt+H", COPY.conflictHub],
    ] as const) {
      await user.click(keyField(COPY.firstKey));
      act();
      await waitFor(() => expect(profile().skills[0].key).toBe(stored));
      expect((await screen.findByText(text)).className).toContain("skill-timer-warning");
    }
    await user.click(keyField(COPY.firstKey));
    press(0x78);
    await waitFor(() => expect(profile().skills[0].key).toBe("F9"));
    expect(screen.queryByText(COPY.conflictHub)).toBeNull();
  });

  it("knows exactly the keys the timers listen for", () => {
    const names = (list: string) => [...list.matchAll(/\((0x[\dA-F]+|WHEEL_UP|WHEEL_DOWN), "((?:\\.|[^"])+)", "/g)]
      .map(([, code, name]) => [code === "WHEEL_UP" ? 0x100 : code === "WHEEL_DOWN" ? 0x101 : Number(code), JSON.parse(`"${name}"`)]);
    const rust = names(keySource.slice(keySource.indexOf("const NAMED:"), keySource.indexOf("fn full_name")));
    expect(rust.length).toBeGreaterThan(40);
    expect(rust).toEqual(NAMED_KEYS.map(item => [...item]));
  });
});

describe("the row on the overlay page", () => {
  it("is the same switch, and opens the page", async () => {
    const user = userEvent.setup();
    const openPage = vi.fn();
    render(<>
      <div data-testid="row"><OverlayPanel config={CONFIG} updateConfig={vi.fn()} persistConfig={vi.fn(async () => CONFIG)} windowPlacementBusy={null}
        locateWindow={vi.fn()} recoverAllWindows={vi.fn()} onOpenTzBar={vi.fn()} onOpenSkillTimer={openPage} /></div>
      <div data-testid="page"><SkillTimerPanel config={CONFIG} /></div>
    </>);
    const find = (id: string) => within(screen.getByTestId(id)).findByRole("switch", { name: COPY.enable });
    const [row, own] = [await find("row"), await find("page")];
    await waitFor(() => expect(row.getAttribute("aria-checked")).toBe("true"));
    await user.click(row);
    await waitFor(() => expect(own.getAttribute("aria-checked")).toBe("false"));
    await user.click(own);
    await waitFor(() => expect(row.getAttribute("aria-checked")).toBe("true"));
    await user.click(within(screen.getByTestId("row")).getAllByRole("button", { name: COPY.openSettings })[1]);
    expect(openPage).toHaveBeenCalledOnce();
  });
});

describe("three languages", () => {
  const toTaiwan = Converter({ from: "cn", to: "tw" });
  const toSimplified = Converter({ from: "tw", to: "cn" });
  const han = /[\u3400-\u9fff]/;
  const FIELDS = { "zh-TW": ["zhTW", "note"], "zh-CN": ["zhCN", "noteZhCN"], "en-US": ["enUS", "noteEnUS"] } as const;

  it("has every text in each language, without characters of another one", () => {
    const keys = Object.keys(SKILL_TIMER_COPY["zh-CN"]).sort();
    for (const language of ["zh-TW", "zh-CN", "en-US"] as const) {
      expect(Object.keys(SKILL_TIMER_COPY[language]).sort()).toEqual(keys);
      for (const [key, text] of Object.entries(SKILL_TIMER_COPY[language])) {
        expect(text.trim(), key).not.toBe("");
        if (language === "en-US") expect(han.test(text), key).toBe(false);
        if (language === "zh-CN") expect(toSimplified(text), key).toBe(text);
        if (language === "zh-TW") {
          expect(text, key).not.toMatch(/倒計時|[“”]/);
          for (const character of text) {
            if (character !== "台" && han.test(character) && toTaiwan(character) !== character) expect(toSimplified(character), key).not.toBe(character);
          }
        }
      }
    }
    expect((["zh-TW", "zh-CN", "en-US"] as const).map(language => SKILL_TIMER_COPY[language].title)).toEqual(["技能倒數", "技能倒计时", "Skill Timers"]);
    expect((["zh-TW", "zh-CN", "en-US"] as const).map(language => SKILL_TIMER_COPY[language].lock)).toEqual(["鎖定位置", "锁定位置", "Lock position"]);
  });

  it("uses the names of the catalog as they are, and switches at once", async () => {
    const view = render(<SkillTimerPanel config={CONFIG} />);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "編輯 冰封甲" }));
    for (const language of ["zh-TW", "zh-CN", "en-US"] as const) {
      view.rerender(<SkillTimerPanel config={{ ...CONFIG, app_language: language } as GlobalConfig} />);
      const [name, note] = FIELDS[language];
      const copy = SKILL_TIMER_COPY[language];
      const options = (label: string) => within(screen.getByRole("combobox", { name: label })).getAllByRole("option").map(option => option.textContent);
      expect(options(copy.className)).toEqual(catalog.classes.map(item => item[name]));
      expect(options(copy.sound)).toEqual([copy.noSound, ...[...catalog.sounds].sort((a, b) => a.id - b.id).map(item => item[name]), copy.ownSound]);
      const armor = catalog.skills.find(item => item.id === FROZEN_ARMOR)!;
      expect(document.body.textContent).toContain(armor[note]);
      await user.click(button(copy.addSkill));
      const dialog = within(screen.getByRole("dialog"));
      for (const { id } of catalog.classes) {
        await user.selectOptions(dialog.getByRole("combobox", { name: copy.className }), id);
        const own = catalog.skills.filter(item => item.class === id).map(item => item[name]);
        const common = catalog.common.map(item => catalog.skills.find(other => other.id === item)![name]);
        const buttons = dialog.getAllByRole("region").flatMap(section => within(section).getAllByRole("button")).map(item => item.textContent);
        expect([...buttons].sort()).toEqual([...common, ...own].sort());
        for (const section of dialog.getAllByRole("region").slice(1)) {
          expect(catalog.categoryNames.map(item => item[name])).toContain(section.getAttribute("aria-label"));
        }
      }
      if (language === "en-US") expect(document.body.textContent).not.toMatch(han);
      await user.click(dialog.getByRole("button", { name: copy.cancel }));
    }
    expect(changes()).toHaveLength(0);
  }, 20_000);
});
