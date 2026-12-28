import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Overlay, translateOverlaySceneName } from "./Overlay";
import { I18nRuntime } from "../i18n";
import { useGlobalConfig } from "../store/globalConfig";
import type { GlobalConfig } from "../store/types";
import { translateTerrorZoneAreaName } from "../data/terrorZoneAreaNames";
import { formatCombatTime } from "../utils/combatTimeFormat";

const native = vi.hoisted(() => ({
  invoke: vi.fn(),
  setSize: vi.fn(async (_size: { width: number; height: number }) => {}),
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
}));
vi.mock("../platform/tauri", () => ({
  invokeCommand: native.invoke,
  listenEvent: vi.fn(async (name, callback) => {
    native.listeners.set(name, callback);
    return () => native.listeners.delete(name);
  }),
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => new Proxy({}, {
    get: (_, key) => {
      if (key === "label") return "stats-overlay";
      if (key === "setSize") return native.setSize;
      return vi.fn(async () => {
        if (key === "isVisible") return true;
        if (key === "scaleFactor") return 1;
        if (key === "outerSize" || key === "innerSize") return { width: 280, height: 300 };
        if (key === "outerPosition" || key === "innerPosition") return { x: 360, y: 60 };
        if (String(key).startsWith("on")) return () => {};
        return undefined;
      });
    },
  }),
  currentMonitor: async () => ({ position: { x: 0, y: 0 }, size: { width: 1920, height: 1080 }, workArea: { position: { x: 0, y: 0 }, size: { width: 1920, height: 1040 } }, scaleFactor: 1 }),
  PhysicalPosition: class { constructor(public x: number, public y: number) {} },
  LogicalSize: class { constructor(public width: number, public height: number) {} },
}));

const config = (language: string) => ({
  app_language: language, enable_tz_overlay: true, enable_stats_overlay: true,
  rune_audio_enabled: false, theme_overlay: "sand", font_scale: "default",
} as GlobalConfig);
function changeLanguage(language: string) {
  const listener = native.listeners.get("global-config-updated");
  if (listener) listener({ payload: config(language) });
  else useGlobalConfig.setState({ config: config(language) });
}
function mount(language = "zh-TW") {
  useGlobalConfig.setState({ config: config(language) });
  return render(<><I18nRuntime /><Overlay /></>);
}
const commands = () => native.invoke.mock.calls.map(call => call[0] as string);

beforeEach(() => {
  localStorage.clear(); native.listeners.clear(); native.setSize.mockClear(); native.invoke.mockReset();
  native.invoke.mockImplementation(async (command: string) => {
    if (command === "get_global_config") return useGlobalConfig.getState().config;
    if (command.startsWith("load_") || command === "restore_window_placement") return null;
    return [];
  });
});
afterEach(() => { cleanup(); native.listeners.clear(); });

describe("statistics overlay", () => {
  it("follows the language at once and never asks for Terror Zone data", async () => {
    mount();
    for (const [locale, region, title] of [
      ["zh-TW", "統計懸浮視窗", "D2RHub 統計懸浮視窗"],
      ["zh-CN", "统计悬浮窗", "D2RHub 统计悬浮窗"],
      ["en-US", "Statistics overlay", "D2RHub Statistics Overlay"],
      ["zh-TW", "統計懸浮視窗", "D2RHub 統計懸浮視窗"],
    ]) {
      act(() => changeLanguage(locale));
      expect(await screen.findByRole("region", { name: region })).toBeTruthy();
      await waitFor(() => expect(document.title).toBe(title));
      expect(document.documentElement.lang).toBe(locale);
    }
    expect(commands().filter(command => /terror|tz/i.test(command))).toEqual([]);
  });

  it("restores its own geometry and keeps one size for each mode", async () => {
    mount();
    await waitFor(() => expect(native.setSize).toHaveBeenLastCalledWith({ width: 280, height: 300 }));
    expect(commands()).toContain("load_stats_overlay_geometry");
    expect(native.invoke).toHaveBeenCalledWith("restore_window_placement", expect.objectContaining({ label: "stats-overlay" }));

    const region = screen.getByRole("region", { name: /統計懸浮視窗/ });
    fireEvent.keyDown(region, { key: "Enter" });
    await waitFor(() => expect(region.getAttribute("data-overlay-mode")).toBe("mini"));
    await waitFor(() => expect(native.setSize).toHaveBeenLastCalledWith({ width: 320, height: 48 }));
    expect(localStorage.getItem("d2rhub-statistics-overlay-mode")).toBe("mini");
    fireEvent.doubleClick(region);
    await waitFor(() => expect(region.getAttribute("data-overlay-mode")).toBe("expanded"));
    await waitFor(() => expect(native.setSize).toHaveBeenLastCalledWith({ width: 280, height: 300 }));
    expect(localStorage.getItem("d2rhub-statistics-overlay-mode")).toBe("expanded");
  });
});

it("keeps unknown/custom text literal and standard English source lookup stable", () => {
  const custom = "用户自定义 简体名 {count}";
  for (const language of ["zh-TW", "en-US", "zh-CN"] as const) expect(translateTerrorZoneAreaName(custom, language)).toBe(custom);
  expect(translateTerrorZoneAreaName("邪恶洞穴", "zh-TW")).toBe("邪惡洞窟");
  expect(translateTerrorZoneAreaName("邪恶洞穴", "en-US")).toBe("Den of Evil");
  expect(translateTerrorZoneAreaName("全部区域", "zh-TW")).toBe("全部區域");
  expect(translateTerrorZoneAreaName("全部区域", "en-US")).toBe("All areas");
  expect(formatCombatTime(3661000, "hours", "zh-TW")).toEqual({ value: "1:01:01", unit: "時:分:秒" });
  expect(translateOverlaySceneName("邪恶洞穴", "zh-TW")).toBe("邪惡洞窟");
  expect(translateOverlaySceneName("邪恶洞穴", "en-US")).toBe("Den of Evil");
  expect(translateOverlaySceneName("邪恶洞穴", "zh-CN")).toBe("邪恶洞穴");
  for (const [scene, english] of [["混沌魔殿", "Chaos Sanctuary"], ["崔凡克", "Travincal"]]) {
    expect(translateOverlaySceneName(scene, "en-US")).toBe(english);
  }
  expect(translateOverlaySceneName("等待识别...", "zh-TW")).toBe("等待辨識...");
  expect(translateOverlaySceneName(custom, "zh-TW")).toBe(custom);
});
