import type { ComponentProps } from "react";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { AccountMeta, GlobalConfig } from "../../../store/types";
import { useGlobalConfig } from "../../../store/globalConfig";
import { AccountsPanel } from "./AccountsPanel";

afterEach(() => { cleanup(); useGlobalConfig.setState({ config: null }); });

function props(overrides: Partial<ComponentProps<typeof AccountsPanel>> = {}): ComponentProps<typeof AccountsPanel> {
  const account = { id: "one", display_name: "Main", initialized: true } as AccountMeta;
  return {
    accounts: [account], onReorder: vi.fn(), selectedAccountId: "one", selectedAccount: account, setSelectedAccountId: vi.fn(),
    accountHasChanges: false, saveAccount: vi.fn(async () => true), toggleCustomizedSettings: vi.fn(async () => {}),
    accountRegionLabel: () => "国服", gameSettingsTab: "launch", setGameSettingsTab: vi.fn(),
    snapshotSystemSettings: vi.fn(async () => {}), accountNicknameDraft: "Main", setAccountNicknameDraft: vi.fn(),
    onOpenModManager: vi.fn(), accountWinXDraft: null, setAccountWinXDraft: vi.fn(), accountWinYDraft: null, setAccountWinYDraft: vi.fn(),
    accountLanguageDraft: "zhTW", setAccountLanguageDraft: vi.fn(), accountVoiceDraft: "zhTW", setAccountVoiceDraft: vi.fn(),
    gameSettings: {}, gameSettingsLoading: false, gameSettingsLoadError: null, updateGameSetting: vi.fn(),
    loadGameSettings: vi.fn(async () => {}), ...overrides,
  };
}

it("keeps account metadata usable while explaining unavailable game settings", () => {
  const callbacks = props({ gameSettingsLoading: true });
  const view = render(<AccountsPanel {...callbacks} />);
  const fps = screen.getByRole("spinbutton", { name: "FPS" });
  expect((fps.closest("fieldset") as HTMLFieldSetElement).disabled).toBe(true);
  expect((screen.getByRole("textbox", { name: "昵称" }) as HTMLInputElement).disabled).toBe(false);
  // The drag library keeps a second status region for screen readers.
  expect(screen.getAllByRole("status").some(status => status.textContent?.includes("正在读取游戏配置"))).toBe(true);
  view.rerender(<AccountsPanel {...callbacks} gameSettingsLoading={false} gameSettingsLoadError="Settings.json 不存在" />);
  expect(screen.getByText("尚未找到画质配置")).toBeTruthy();
  expect((fps.closest("fieldset") as HTMLFieldSetElement).disabled).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "重新读取" }));
  expect(callbacks.loadGameSettings).toHaveBeenCalledExactlyOnceWith("one");
});

it("changes the languages of an existing Token account, the only kind that uses them", () => {
  useGlobalConfig.setState({ config: { app_language: "zh-TW" } as GlobalConfig });
  const account = { id: "one", display_name: "Main", initialized: true, auth_mode: "token" } as AccountMeta;
  const callbacks = props({ selectedAccount: account, accountVoiceDraft: "enUS" });
  const view = render(<AccountsPanel {...callbacks} />);
  const voice = within(screen.getByRole("group", { name: "配音語言" }));
  expect((voice.getByRole("radio", { name: "English" }) as HTMLInputElement).checked).toBe(true);
  fireEvent.click(voice.getByRole("radio", { name: "繁體中文" }));
  expect(callbacks.setAccountVoiceDraft).toHaveBeenCalledExactlyOnceWith("zhTW");
  fireEvent.click(within(screen.getByRole("group", { name: "介面語言" })).getByRole("radio", { name: "English" }));
  expect(callbacks.setAccountLanguageDraft).toHaveBeenCalledExactlyOnceWith("enUS");
  expect(screen.getByText("用於 Token 直啟，下次啟動遊戲時生效。")).toBeTruthy();
  for (const auth_mode of ["steam", "bnet"]) {
    view.rerender(<AccountsPanel {...callbacks} selectedAccount={{ ...account, auth_mode } as AccountMeta} />);
    expect(screen.queryByRole("group", { name: "配音語言" })).toBeNull();
  }
});

it("identifies the target and requires confirmation before replacing private settings", async () => {
  const callbacks = props();
  render(<AccountsPanel {...callbacks} />);
  fireEvent.click(screen.getByRole("button", { name: "导入系统配置" }));
  expect(screen.getByRole("dialog").textContent).toContain("Main");
  expect(callbacks.snapshotSystemSettings).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "取消" }));
  expect(callbacks.snapshotSystemSettings).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "导入系统配置" }));
  await act(async () => { fireEvent.click(screen.getByRole("button", { name: "导入并覆盖" })); });
  expect(callbacks.snapshotSystemSettings).toHaveBeenCalledOnce();
});


it("renders English account actions, Mod details, and position capture without DOM translation", () => {
  useGlobalConfig.setState({ config: { app_language: "en-US" } as GlobalConfig });
  render(<AccountsPanel {...props()} />);
  expect(screen.getByText("Current Mod")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Manage Mods" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Save current position" })).toBeTruthy();
  expect(screen.getByText("Saved as a new account position preset")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Capture system settings" })).toBeTruthy();
  expect(screen.getByRole("textbox", { name: "Nickname" })).toBeTruthy();
  expect(screen.getByRole("tab", { name: "Launch" })).toBeTruthy();
});

it("localizes all six tabs inside the protected account header while preserving account data", () => {
  useGlobalConfig.setState({ config: { app_language: "zh-TW" } as GlobalConfig });
  const name = "简体账号 {name}";
  const account = { id: "one", display_name: name, initialized: true, mod_args: "-mod 简体目录 -txt" } as AccountMeta;
  const callbacks = props({ accounts: [account], selectedAccount: account, accountNicknameDraft: name });
  const view = render(<AccountsPanel {...callbacks} />);
  expect(screen.getAllByRole("tab").map(tab => tab.textContent)).toEqual(["啟動", "顯示", "圖形", "音訊", "玩法", "地圖"]);
  expect(screen.getByRole("textbox", { name: "暱稱" })).toHaveProperty("value", name);
  expect(screen.getByText("-mod 简体目录 -txt")).toBeTruthy();
  const error = "D:\\用户资料\\Settings.json 不存在";
  view.rerender(<AccountsPanel {...callbacks} gameSettingsLoadError={error} />);
  expect(screen.getByText("尚未找到畫質配置")).toBeTruthy();
  expect(screen.getByText(/請先使用對應客戶端進入遊戲一次/).textContent).toContain(error);
  expect(callbacks.saveAccount).not.toHaveBeenCalled();
});

it("shows the Taiwan save-directory guidance and keeps the original diagnostic available", () => {
  useGlobalConfig.setState({ config: { app_language: "zh-TW" } as GlobalConfig });
  const error = "配置读取失败: 账号属于国服，画质配置需要先设置该版本的存档目录";
  render(<AccountsPanel {...props({ gameSettingsLoadError: error })} />);
  expect(screen.getByText(/畫質配置需要先設定該版本的存檔目錄/)).toBeTruthy();
  const source = screen.getByText("原始診斷").closest("details");
  expect(source?.hasAttribute("open")).toBe(false);
  expect(source?.textContent).toContain(error);
});
