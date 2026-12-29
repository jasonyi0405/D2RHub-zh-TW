import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Converter } from "opencc-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { GlobalConfig } from "../../../store/types";
import { TZ_BAR_COPY, type TzBarOptions, type TzBarSettings, type TzBarState } from "../../tzBar/tzBar";
import { OverlayPanel } from "./OverlayPanel";
import { TzBarPanel } from "./TzBarPanel";

// These tests click through whole panels; five seconds is too short on a busy computer.
vi.setConfig({ testTimeout: 20_000 });

const native = vi.hoisted(() => ({
  invoke: vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>(),
  listeners: new Set<() => void>(),
}));
vi.mock("../../../platform/tauri", () => ({
  invokeCommand: native.invoke,
  listenEvent: vi.fn(async (_name: string, callback: () => void) => {
    native.listeners.add(callback);
    return () => native.listeners.delete(callback);
  }),
}));

const SETTINGS: TzBarSettings = {
  enabled: true, show_current: true, layout: "horizontal", order: "rcn", font_size: 32, follow_window_size: true, bold: true,
  current_color: "#AF64FD", next_color: "#FF9900", time_color: "#90EE90", show_progress: true, progress_place: "bottom",
  font_family: "", background_opacity: 0, target_window: "", position: { anchor: 1, offset_x: 311.5, offset_y: 6.4 },
  favorites: ["catacombs_level_1", "catacombs_level_2"], remind_favorites: true, speak_favorites: false, voice_volume: 70, source: "auto",
};
const OPTIONS: TzBarOptions = {
  fonts: [{ label: "Segoe UI", family: "Segoe UI" }], windows: ["D2R-01"], voice_available: true,
  places: [
    { codes: ["tristram"], names: { "zh-TW": "崔斯特姆", "zh-CN": "崔斯特姆", "en-US": "Tristram" } },
    { codes: ["catacombs_level_1", "catacombs_level_2"], names: { "zh-TW": "地下墓穴", "zh-CN": "地下墓穴", "en-US": "Catacombs" } },
  ],
};
let state: TzBarState;
let options: TzBarOptions;
let token: string;

beforeEach(() => {
  native.listeners.clear();
  native.invoke.mockReset();
  state = { settings: { ...SETTINGS }, unlocked: false, international: true, has_token: false, origin: "public", updated_at: 1_798_430_400, token_problem: null, error: null };
  options = structuredClone(OPTIONS);
  token = "";
  const changed = () => { for (const listener of native.listeners) listener(); return structuredClone(state); };
  native.invoke.mockImplementation(async (command, args) => {
    switch (command) {
      case "tz_bar_get_state": return structuredClone(state);
      case "tz_bar_get_options": return options;
      case "tz_bar_change_settings": state.settings = { ...state.settings, ...args!.changes as object }; return changed();
      case "tz_bar_set_unlocked": state.unlocked = args!.unlocked as boolean; return changed();
      case "tz_bar_reset_position": return changed();
      case "tz_bar_get_token": return token;
      case "tz_bar_save_token": token = args!.token as string; return changed();
      case "tz_bar_test_token": return { origin: "public", token_problem: null, error: null, current: true };
      default: return null;
    }
  });
});
afterEach(cleanup);

const calls = (command: string) => native.invoke.mock.calls.filter(call => call[0] === command);
const last = <T,>(items: T[]) => items[items.length - 1];
const changes = () => calls("tz_bar_change_settings").map(call => call[1]!.changes);

describe("TZ Bar settings", () => {
  it("applies every setting as soon as it is changed", async () => {
    const user = userEvent.setup();
    render(<TzBarPanel language="zh-TW" />);
    await screen.findByRole("option", { name: "D2R-01" });
    for (const [name, change] of [
      ["顯示目前場景", { show_current: false }], ["顯示進度條", { show_progress: false }], ["顯示進度條", { show_progress: true }],
      ["跟著視窗縮放", { follow_window_size: false }], ["粗體", { bold: false }],
      ["最愛場景語音提醒", { speak_favorites: true }],
    ] as const) {
      await user.click(screen.getByRole("switch", { name }));
      await waitFor(() => expect(last(changes())).toEqual(change));
    }
    for (const [name, change] of [["直向", { layout: "vertical" }], ["上面", { progress_place: "top" }]] as const) {
      await user.click(screen.getByRole("radio", { name }));
      expect(last(changes())).toEqual(change);
    }
    for (const [name, value, change] of [
      ["顯示順序", "ncr", { order: "ncr" }], ["字體大小", "18", { font_size: 18 }], ["字型", "Segoe UI", { font_family: "Segoe UI" }],
      ["目標視窗", "D2R-01", { target_window: "D2R-01" }], ["資料來源", "international", { source: "international" }],
    ] as const) {
      await user.selectOptions(screen.getByRole("combobox", { name }), value);
      expect(last(changes())).toEqual(change);
    }
    for (const [name, value, change] of [
      ["背景不透明度", "40", { background_opacity: 40 }], ["語音音量", "55", { voice_volume: 55 }],
    ] as const) {
      fireEvent.change(screen.getByRole("slider", { name }), { target: { value } });
      await waitFor(() => expect(last(changes())).toEqual(change));
    }
    fireEvent.change(screen.getByLabelText("目前場景顏色"), { target: { value: "#123456" } });
    await waitFor(() => expect(last(changes())).toEqual({ current_color: "#123456" }));
    await user.click(screen.getByRole("button", { name: "還原 目前場景顏色" }));
    expect(last(changes())).toEqual({ current_color: "#AF64FD" });
    await user.click(screen.getByRole("switch", { name: "顯示 TZ 追蹤條" }));
    expect(last(changes())).toEqual({ enabled: false });
    expect(screen.getByRole("combobox", { name: "字體大小" })).toHaveProperty("disabled", true);
  });

  it("offers exactly the ten font sizes and the six orders", async () => {
    render(<TzBarPanel language="zh-TW" />);
    const list = async (name: string) => within(await screen.findByRole("combobox", { name })).getAllByRole("option").map(option => option.textContent);
    expect(await list("字體大小")).toEqual(["12", "14", "16", "18", "20", "22", "24", "28", "32", "36"]);
    const orders = await list("顯示順序");
    expect(new Set(orders).size).toBe(6);
    expect(orders[0]).toBe("剩餘時間 → 目前 → 下一個");
  });

  it("ticks a favorite with all its levels and says what is selected", async () => {
    const user = userEvent.setup();
    render(<TzBarPanel language="en-US" />);
    expect(await screen.findByText("1 selected")).toBeTruthy();
    await user.click(screen.getByRole("checkbox", { name: "Tristram" }));
    expect(last(changes())).toEqual({ favorites: ["catacombs_level_1", "catacombs_level_2", "tristram"] });
    await user.click(screen.getByRole("checkbox", { name: "Catacombs" }));
    await waitFor(() => expect(last(changes())).toEqual({ favorites: ["tristram"] }));
    await user.type(screen.getByRole("searchbox"), "cata");
    expect(screen.queryByRole("checkbox", { name: "Tristram" })).toBeNull();
  });

  it("follows the lock when a right click in the game changes it", async () => {
    const user = userEvent.setup();
    render(<TzBarPanel language="zh-TW" />);
    const lock = await screen.findByRole("switch", { name: "鎖定位置" });
    expect(lock.getAttribute("aria-checked")).toBe("true");
    await user.click(lock);
    expect(last(calls("tz_bar_set_unlocked"))[1]).toEqual({ unlocked: true });
    await waitFor(() => expect(lock.getAttribute("aria-checked")).toBe("false"));
    state.unlocked = false;
    for (const listener of native.listeners) listener();
    await waitFor(() => expect(lock.getAttribute("aria-checked")).toBe("true"));
  });

  it("keeps the Token masked, shows it only while held, and hides it for the China source", async () => {
    token = "sample-value";
    state.token_problem = "expired";
    const view = render(<TzBarPanel language="zh-TW" />);
    const field = await screen.findByLabelText<HTMLInputElement>("API Token");
    await waitFor(() => expect(field.value).toBe("sample-value"));
    expect(field.type).toBe("password");
    const eye = screen.getByRole("button", { name: TZ_BAR_COPY["zh-TW"].showToken });
    fireEvent.pointerDown(eye);
    expect(field.type).toBe("text");
    fireEvent.pointerUp(eye);
    expect(field.type).toBe("password");
    expect(document.body.textContent).not.toContain("sample-value");
    expect(screen.getByRole("alert").textContent).toContain("已過期");
    view.unmount();
    state.international = false;
    render(<TzBarPanel language="zh-TW" />);
    await screen.findByRole("switch", { name: "顯示 TZ 追蹤條" });
    expect(screen.queryByLabelText("API Token")).toBeNull();
  });

  it("greys out the voice with the reason when no voice is installed", async () => {
    options.voice_available = false;
    render(<TzBarPanel language="zh-TW" />);
    expect(await screen.findByText(TZ_BAR_COPY["zh-TW"].noVoice)).toBeTruthy();
    expect(screen.getByRole("switch", { name: "最愛場景語音提醒" })).toHaveProperty("disabled", true);
    expect(screen.getByRole("slider", { name: "語音音量" })).toHaveProperty("disabled", true);
  });

  it("previews the bar only while the page is open", async () => {
    const view = render(<TzBarPanel language="zh-TW" />);
    await screen.findByRole("switch", { name: "顯示 TZ 追蹤條" });
    expect(last(calls("tz_bar_set_preview"))[1]).toEqual({ open: true });
    view.unmount();
    expect(last(calls("tz_bar_set_preview"))[1]).toEqual({ open: false });
  });
});

describe("the row on the overlay page", () => {
  const config = { app_language: "zh-TW", theme_overlay: "onyx", overlay_opacity: 90, enable_tz_overlay: true, enable_stats_overlay: false, installed_optional_modules: ["overlays"] } as unknown as GlobalConfig;
  const page = (updateConfig = vi.fn(), openTzBar = vi.fn()) => <OverlayPanel config={config} updateConfig={updateConfig}
    persistConfig={vi.fn(async () => config)} windowPlacementBusy={null} locateWindow={vi.fn()} recoverAllWindows={vi.fn()} onOpenTzBar={openTzBar} onOpenSkillTimer={vi.fn()} />;

  it("is the same switch as on the bar's own page", async () => {
    const user = userEvent.setup();
    render(<><div data-testid="row">{page()}</div><div data-testid="page"><TzBarPanel language="zh-TW" /></div></>);
    const find = (id: string) => within(screen.getByTestId(id)).findByRole("switch", { name: "顯示 TZ 追蹤條" });
    const [row, own] = [await find("row"), await find("page")];
    await waitFor(() => expect(row.getAttribute("aria-checked")).toBe("true"));
    await user.click(row);
    await waitFor(() => expect(own.getAttribute("aria-checked")).toBe("false"));
    await user.click(own);
    await waitFor(() => expect(row.getAttribute("aria-checked")).toBe("true"));
  });

  it("opens the bar's page, and the overlay theme leaves the bar alone", async () => {
    const user = userEvent.setup();
    const [updateConfig, openTzBar] = [vi.fn(), vi.fn()];
    render(page(updateConfig, openTzBar));
    await screen.findByRole("switch", { name: "顯示 TZ 追蹤條" });
    await user.click(screen.getAllByRole("button", { name: "設定" })[0]);
    expect(openTzBar).toHaveBeenCalledOnce();
    fireEvent.change(screen.getAllByRole("slider")[0], { target: { value: "20" } });
    expect(calls("tz_bar_change_settings")).toHaveLength(0);
    // The statistics window is off, so there is nothing to bring back.
    expect(screen.getByRole("button", { name: /全部移回/ })).toHaveProperty("disabled", true);
    expect(document.body.textContent).not.toContain("播報視窗");
  });
});

describe("three languages", () => {
  const toTaiwan = Converter({ from: "cn", to: "tw" });
  const toSimplified = Converter({ from: "tw", to: "cn" });
  const han = /[\u3400-\u9fff]/;

  it("has every text in each language, without characters of another one", () => {
    const keys = Object.keys(TZ_BAR_COPY["zh-CN"]).sort();
    for (const language of ["zh-TW", "zh-CN", "en-US"] as const) {
      expect(Object.keys(TZ_BAR_COPY[language]).sort()).toEqual(keys);
      for (const [key, text] of Object.entries(TZ_BAR_COPY[language])) {
        expect(text.trim(), key).not.toBe("");
        if (language === "en-US") expect(han.test(text), key).toBe(false);
        if (language === "zh-CN") expect(toSimplified(text), key).toBe(text);
        if (language === "zh-TW") for (const character of text) {
          if (character !== "台" && han.test(character) && toTaiwan(character) !== character) expect(toSimplified(character), key).not.toBe(character);
        }
      }
    }
    expect([TZ_BAR_COPY["zh-TW"].title, TZ_BAR_COPY["zh-CN"].title, TZ_BAR_COPY["en-US"].title]).toEqual(["TZ 追蹤條", "TZ 追踪条", "TZ Bar"]);
    expect([TZ_BAR_COPY["zh-TW"].lock, TZ_BAR_COPY["zh-CN"].lock, TZ_BAR_COPY["en-US"].lock]).toEqual(["鎖定位置", "锁定位置", "Lock position"]);
  });

  it("switches the open page at once", async () => {
    const view = render(<TzBarPanel language="zh-TW" />);
    await screen.findByRole("checkbox", { name: "地下墓穴" });
    view.rerender(<TzBarPanel language="en-US" />);
    expect(screen.getByRole("switch", { name: "Show the TZ Bar" })).toBeTruthy();
    expect(screen.getByRole("checkbox", { name: "Catacombs" })).toBeTruthy();
    expect(han.test(document.body.textContent ?? "")).toBe(false);
  });
});
