import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { GlobalConfig } from "../../../store/types";
import { PathsPanel } from "./PathsPanel";

afterEach(cleanup);

it("offers only detected paths and gives each browser action a distinct name", () => {
  const pickFolder = vi.fn();
  const applyDetectedPath = vi.fn();
  const path = "D:\\Games\\A very long installation directory\\Diablo II Resurrected";
  render(<PathsPanel clearEdition={vi.fn()} config={{ cn_game_path: path, cn_saved_games_path: "", cn_battle_net_path: "", global_game_path: "",
    global_saved_games_path: "", program_data_agent_path: "", app_data_roaming_bnet_path: "", browser_path: "", browser_type: "" } as GlobalConfig}
    settingsAvailable={{ CN: true, Global: null }} detectedPaths={{ cnSavedGames: "C:\\Saves", globalSavedGames: null }}
    updateConfig={vi.fn()} pickFile={vi.fn()} pickFolder={pickFolder} applyDetectedPath={applyDetectedPath} />);
  expect(screen.getByRole("textbox", { name: "国服游戏安装目录" }).getAttribute("title")).toBe(path);
  expect(screen.getAllByRole("button", { name: "使用识别路径" })).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "使用识别路径" }));
  expect(applyDetectedPath).toHaveBeenCalledExactlyOnceWith("cn_saved_games_path", "C:\\Saves");
  fireEvent.click(screen.getByRole("button", { name: "浏览国际服游戏安装目录" }));
  expect(pickFolder).toHaveBeenCalledExactlyOnceWith("global_game_path", "国际服游戏安装目录");
});

it("translates the nested edition and tool names without changing readonly paths", () => {
  const path = "D:\\自定义资料\\Diablo II Resurrected";
  render(<PathsPanel clearEdition={vi.fn()} config={{ app_language: "zh-TW", cn_game_path: path, cn_saved_games_path: "", cn_battle_net_path: "",
    global_game_path: "", global_saved_games_path: "", program_data_agent_path: "", app_data_roaming_bnet_path: "", browser_path: "", browser_type: "" } as GlobalConfig}
    settingsAvailable={{ CN: null, Global: false }} detectedPaths={{ globalSavedGames: "D:\\自定义存档" }}
    updateConfig={vi.fn()} pickFile={vi.fn()} pickFolder={vi.fn()} applyDetectedPath={vi.fn()} />);
  expect(screen.getByRole("button", { name: "瀏覽國服遊戲安裝目錄" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "使用偵測路徑" }).getAttribute("title")).toBe("D:\\自定义存档");
  const input = screen.getByRole<HTMLInputElement>("textbox", { name: "國服遊戲安裝目錄" });
  expect(input.value).toBe(path);
  expect(input.title).toBe(path);
  expect(input.readOnly).toBe(true);
});
