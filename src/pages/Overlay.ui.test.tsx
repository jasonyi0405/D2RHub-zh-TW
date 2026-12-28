import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Overlay, TerrorZoneInfo, translateOverlaySceneName, type TerrorZoneForecast, type TerrorZoneSnapshot } from "./Overlay";
import { I18nRuntime } from "../i18n";
import { useGlobalConfig } from "../store/globalConfig";
import type { GlobalConfig } from "../store/types";
import { translateTerrorZoneAreaName } from "../data/terrorZoneAreaNames";
import { formatCombatTime } from "../utils/combatTimeFormat";

const native = vi.hoisted(() => ({
  invoke: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
  label: "overlay",
  visible: true,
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
      if (key === "label") return native.label;
      return vi.fn(async () => {
        if (key === "isVisible") return native.visible;
        if (key === "scaleFactor") return 1;
        if (key === "outerSize" || key === "innerSize") return { width: 280, height: 250 };
        if (key === "outerPosition" || key === "innerPosition") return { x: 60, y: 60 };
        if (String(key).startsWith("on")) return () => {};
        return undefined;
      });
    },
  }),
  currentMonitor: async () => ({ position: { x: 0, y: 0 }, size: { width: 1920, height: 1080 }, workArea: { position: { x: 0, y: 0 }, size: { width: 1920, height: 1040 } }, scaleFactor: 1 }),
  PhysicalPosition: class { constructor(public x: number, public y: number) {} },
  LogicalSize: class { constructor(public width: number, public height: number) {} },
}));

function forecast(name = "冰冷之原", detail = "冰冷之原 / 邪恶洞穴", next = false): TerrorZoneForecast {
  const now = Math.floor(Date.now() / 1000);
  return {
    start_time: now + (next ? 3600 : -60), end_time: now + (next ? 7200 : 3600),
    display_time: next ? "17:00" : "16:00", location_name: name, location_detail: detail,
    tier_exp: "S", tier_loot: "A", immunities: [
      { code: "l", label: "电", color: "#FFFF00" }, { code: "ph", label: "物", color: "#FFFFFF" },
    ],
  };
}
let data: TerrorZoneSnapshot;
const config = (language: string, enabled = true) => ({
  app_language: language, enable_tz_overlay: enabled, enable_stats_overlay: false,
  rune_audio_enabled: false, theme_overlay: "sand", font_scale: "default",
} as GlobalConfig);
function changeLanguage(language: string, enabled = true) {
  const value = config(language, enabled);
  const listener = native.listeners.get("global-config-updated");
  if (listener) listener({ payload: value });
  else useGlobalConfig.setState({ config: value });
}
function mount(language = "zh-TW") {
  useGlobalConfig.setState({ config: config(language) });
  return render(<><I18nRuntime /><Overlay /></>);
}
async function refresh() {
  await act(async () => changeLanguage("zh-TW", false));
  await act(async () => changeLanguage("zh-TW", true));
}
beforeEach(() => {
  localStorage.clear(); native.listeners.clear(); native.label = "overlay"; native.visible = true;
  data = { current: forecast(), next: forecast("混沌避难所", "混沌避难所", true) };
  native.invoke.mockImplementation(async (command: string) => {
    if (command === "get_terror_zone_snapshot") return structuredClone(data);
    if (command === "get_global_config") return useGlobalConfig.getState().config;
    if (command === "list_accounts") return [];
    if (command.startsWith("load_") || command === "restore_window_placement") return null;
    return [];
  });
});
afterEach(() => { cleanup(); native.listeners.clear(); });

describe("installed TZ component copy entry points", () => {
  it("renders the live service's collective-area forecast and every full Traditional Chinese immunity tooltip", () => {
    const zone = forecast("全部区域", "全部区域");
    zone.immunities = ["f", "c", "l", "p", "m", "ph"].map(code => ({ code, label: code === "l" ? "电" : code, color: "#ffffff" }));
    render(<TerrorZoneInfo label="當前" zone={zone} language="zh-TW" />);
    expect(screen.getByText("全部區域").title).toBe("全部區域");
    for (const name of ["火焰", "冰冷", "閃電", "毒素", "魔法", "物理"]) {
      expect(document.querySelector(`[title="怪物對${name}免疫"]`)).toBeTruthy();
    }
    expect(zone.location_name).toBe("全部区域");
  });

  it("renders a next-only forecast and advances it at the hour without refetching or converting its source", async () => {
      const next = forecast("毁灭王座", "毁灭王座", true);
      next.start_time = Math.floor(Date.now() / 1000) + 2;
      next.end_time = next.start_time + 3600;
      data = { current: null, next };
      const original = JSON.stringify(data);
      mount();
      await screen.findByLabelText("下一個");
      expect(screen.queryByLabelText("當前")).toBeNull();
      expect(screen.getByLabelText("下一個").textContent).toContain("毀滅王座");
      expect((await screen.findByLabelText("當前", {}, { timeout: 4000 })).textContent).toContain("毀滅王座");
      expect(screen.getByText("下一個 · 恐懼正在蔓延")).toBeTruthy();
      expect(native.invoke.mock.calls.filter(call => call[0] === "get_terror_zone_snapshot")).toHaveLength(1);
      expect(JSON.stringify(data)).toBe(original);
  });

  it.each([
    ["zh-CN", "当前", "冰冷之原 / 邪恶洞穴", "经验等级:", "财富等级:", "电", "怪物电免疫"],
    ["zh-TW", "當前", "冰冷之原 / 邪惡洞窟", "經驗等級:", "財富等級:", "電", "怪物對閃電免疫"],
    ["en-US", "Current", "Cold Plains / Den of Evil", "EXP tier:", "Loot tier:", "L", "Monster is immune to Lightning"],
  ] as const)("renders exact %s content, areas and complete tooltip attributes", (language, label, detail, exp, loot, immunity, title) => {
    const zone = forecast(); const original = JSON.stringify(zone);
    const { container } = render(<TerrorZoneInfo label={label} zone={zone} language={language} />);
    expect(screen.getByLabelText(label).textContent).toContain(exp);
    expect(container.textContent).toContain(loot);
    expect(screen.getByText(immunity).title).toBe(title);
    expect(container.querySelectorAll(`[title="${detail}"]`).length).toBe(2);
    expect(container.textContent).toContain("16:00");
    expect(container.textContent).toContain("S"); expect(container.textContent).toContain("A");
    expect(JSON.stringify(zone)).toBe(original);
  });

  it("initializes late windows, handles live CN/TW/EN events repeatedly, and reopens in the saved language", async () => {
    const original = JSON.stringify(data);
    const view = mount();
    await screen.findByText("威脅區域"); await screen.findByText("混沌庇難所");
    const window = screen.getByRole("region", { name: "TZ 播報懸浮視窗" });
    for (let cycle = 0; cycle < 3; cycle++) {
      for (const [locale, title, current, immunity] of [
        ["zh-CN", "邪恶区域", "当前", "怪物电免疫"],
        ["en-US", "Terror Zone", "Current", "Monster is immune to Lightning"],
        ["zh-TW", "威脅區域", "當前", "怪物對閃電免疫"],
      ]) {
        act(() => changeLanguage(locale));
        await screen.findByText(title);
        expect(document.documentElement.lang).toBe(locale);
        expect(document.title).toBe(locale === "en-US" ? "D2RHub Terror Zone Overlay"
          : locale === "zh-TW" ? "D2RHub 威脅區域懸浮視窗" : "D2RHub 邪恶区域悬浮窗");
        expect(screen.getByLabelText(current)).toBeTruthy();
        expect(document.querySelector(`[title="${immunity}"]`)).toBeTruthy();
      }
    }
    expect(window.title).toBe("雙擊任意位置或按 Enter 切換迷你模式");
    expect(window.getAttribute("aria-label")).toBe("TZ 播報懸浮視窗");
    fireEvent.keyDown(window, { key: "Enter" });
    await screen.findByText("下一個 TZ");
    expect(screen.getByText("混沌庇難所").parentElement?.title).toBe("下一個 TZ: 混沌庇難所");
    fireEvent.keyDown(window, { key: "Enter" });
    await waitFor(() => expect(document.querySelectorAll(".tz-forecast-section").length).toBe(2));
    expect(JSON.stringify(data)).toBe(original);
    view.unmount();
    mount(); await screen.findByText("威脅區域"); await screen.findByText("混沌庇難所");
  });

  it.each([
    ["zh-CN", "正在同步预报", "预报暂不可用", "等待下一条预报"],
    ["zh-TW", "正在同步預報", "預報暫不可用", "等待下一條預報"],
    ["en-US", "Syncing forecast", "Forecast unavailable", "Waiting for next forecast"],
  ])("renders loading, error and empty states in %s", async (language, loading, error, empty) => {
    let reject!: (error: Error) => void;
    const deferred = new Promise<never>((_, fail) => { reject = fail; });
    native.invoke.mockImplementation(async (command: string) => {
      if (command === "get_terror_zone_snapshot") return deferred;
      if (command === "get_global_config") return config(language);
      return [];
    });
    const view = mount(language);
    await screen.findByText(loading);
    await act(async () => reject(new Error("synthetic unavailable")));
    await screen.findByText(error);
    view.unmount();
    data = { current: null, next: null };
    native.invoke.mockImplementation(async command => command === "get_terror_zone_snapshot" ? data : command === "get_global_config" ? config(language) : []);
    mount(language); await screen.findByText(empty);
  });

  it("localizes late data, only-current, only-next, recovery and changed forecasts without changing the response", async () => {
    let deliver!: (snapshot: TerrorZoneSnapshot) => void;
    const deferred = new Promise<TerrorZoneSnapshot>(resolve => { deliver = resolve; });
    native.invoke.mockImplementation(async command => command === "get_terror_zone_snapshot" ? deferred : command === "get_global_config" ? config("zh-TW") : []);
    mount(); await screen.findByText("正在同步預報");
    data = { current: forecast(), next: null };
    await act(async () => deliver(structuredClone(data)));
    await screen.findByText("下一個 · 恐懼正在蔓延");
    native.invoke.mockImplementation(async command => command === "get_terror_zone_snapshot" ? data : command === "get_global_config" ? config("zh-TW") : []);
    // Existing current data remains cached until its normal end time.
    data = { current: null, next: forecast("毁灭王座", "世界之石要塞二层 / 毁灭王座", true) };
    const original = JSON.stringify(data);
    await refresh(); await screen.findByText("毀滅王座");
    expect(screen.getByText("世界之石要塞二層 / 毀滅王座").title).toBe("世界之石要塞二層 / 毀滅王座");
    expect(JSON.stringify(data)).toBe(original);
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
    expect(translateOverlaySceneName("等待识别...", "zh-TW")).toBe("等待辨識...");
    expect(translateOverlaySceneName(custom, "zh-TW")).toBe(custom);
  });
});
