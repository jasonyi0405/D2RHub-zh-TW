import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invokeCommand } from "../../../platform/tauri";
import { ModWorkspace } from "./ModWorkspace";
import { modPool, testCatalog, workflowFixture } from "./testFixtures";
import { useGlobalConfig } from "../../../store/globalConfig";
import type { GlobalConfig } from "../../../store/types";

vi.mock("../../../platform/tauri", () => ({ invokeCommand: vi.fn() }));
vi.mock("../../../components/ui/Toast", () => ({ showToast: vi.fn() }));
vi.mock("../../tasks/taskSync", () => ({ subscribeBeforeReadingTasks: vi.fn(async () => () => {}) }));
beforeEach(() => vi.mocked(invokeCommand).mockReset());
afterEach(() => { cleanup(); useGlobalConfig.setState({ config: null }); });

describe("Mod library processor navigation", () => {
  it("passes the full Taiwan language through the real workspace instead of collapsing it to Chinese", () => {
    useGlobalConfig.setState({ config: { app_language: "zh-TW" } as GlobalConfig });
    render(<ModWorkspace workflow={workflowFixture({ view: "library", language: "zh-TW", draft: undefined })} />);
    expect(screen.getByRole("button", { name: "開啟資料夾" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "國際服" })).toBeTruthy();
    expect(screen.getByText("沒有掃描到 國服 Mod")).toBeTruthy();
    expect(screen.getByText("管理遊戲載入的內容。在帳號卡片中選用 Mod，重啟遊戲後生效。")).toBeTruthy();
  });
  it.each([
    ["zh-TW", "小地圖單位圖示已換回原版", "知道了"],
    ["zh-CN", "小地图单位图标已换回原版", "知道了"],
    ["en-US", "The unit icons on the minimap were set back to the game's own", "Got it"],
  ])("shows what changed in a finished Mod in %s", async (language, note, dismiss) => {
    const workflow = workflowFixture({ view: "library", language, en: language === "en-US", draft: undefined,
      resultNotes: { modName: "MyMod", notes: ["小地图单位图标已换回原版"] } });
    render(<ModWorkspace workflow={workflow} />);
    expect(screen.getByText(note)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: dismiss }));
    expect(workflow.actions.dismissNotes).toHaveBeenCalled();
  });
  it("opens processing directly without a download or pairing request", async () => {
    vi.mocked(invokeCommand).mockResolvedValue({ catalog: { assets: [] }, processor: { ready: false } } as never);
    const catalog = testCatalog({ ...modPool, capsules: [{
      id: "plain", edition: "Global", name: "Plain", origin: "scanned", source_eligible: true,
      launch_arguments: "-mod Plain -txt", default_launch_arguments: "-mod Plain -txt", feature_groups: [], assigned_account_ids: [], ready: true,
      processed: false, update_required: false, deletable: true,
    }] });
    const workflow = workflowFixture({ view: "library", libraryEdition: "Global", catalog });
    render(<ModWorkspace workflow={workflow} />);
    await userEvent.click(screen.getByRole("button", { name: "设置 Plain" }));
    await userEvent.click(screen.getByRole("button", { name: "加工功能" }));
    expect(invokeCommand).not.toHaveBeenCalled();
    expect(workflow.actions.requestProcessing).toHaveBeenCalledWith({ origin: "library", edition: "Global", source: { name: "Plain", processed: false } });
    expect(catalog.assign).not.toHaveBeenCalled();
  });
});
