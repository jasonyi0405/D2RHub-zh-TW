import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { open as openUrl } from "@tauri-apps/plugin-shell";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import UpdateConfirmModal from "./UpdateConfirmModal";
import { showToast } from "./Toast";
import { useGlobalConfig } from "../../store/globalConfig";
import type { GlobalConfig } from "../../store/types";
import type { TaskSnapshot } from "../../features/tasks/types";
import { CURRENT_REVISION, hasNewerRevision, rememberAvailableRevision } from "../../utils/editionRevision";

const invoke = vi.hoisted(() => vi.fn());
const listener = vi.hoisted(() => ({ emit: (_event: { payload: unknown }) => {} }));
vi.mock("../../platform/tauri", () => ({
  invokeCommand: invoke,
  listenEvent: vi.fn(async (_name: string, emit: (event: { payload: unknown }) => void) => { listener.emit = emit; return () => {}; }),
}));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: vi.fn(async () => {}) }));
vi.mock("./Toast", () => ({ showToast: vi.fn() }));

const url = "https://github.com/jasonyi0405/D2RHub-zh-TW/releases/tag/r99";
const task = (state: string, extra: object = {}) => ({
  revision: 1, task_id: 7, kind: "software-update-download", subject: "r99", state, progress: 42,
  message: "正在从 GitHub 下载：7 / 17 MB", cancel_requested: false, started_at_ms: 0, ...extra,
}) as unknown as TaskSnapshot;
/** What each command answers; everything not listed resolves to nothing. */
function backend(answers: Record<string, () => unknown> = {}, tasks: TaskSnapshot[] = []) {
  invoke.mockImplementation(async (command: string) => command === "get_tasks" ? tasks : answers[command]?.());
}
const commands = () => invoke.mock.calls.map(call => call[0]).filter(command => command !== "get_tasks");
const show = (onClose = vi.fn()) => { render(<UpdateConfirmModal open onClose={onClose} version="r99" downloadUrl={url} />); return onClose; };

beforeEach(() => {
  localStorage.clear();
  backend();
  useGlobalConfig.setState({ config: { app_language: "zh-TW" } as GlobalConfig });
});
afterEach(() => { cleanup(); vi.clearAllMocks(); });

it("downloads first and starts the installer only after a separate click", async () => {
  show();
  expect(screen.getByText(`繁中修訂 r99 已經推出（目前是 ${CURRENT_REVISION}）`)).toBeTruthy();
  expect(commands()).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "下載更新" }));
  const install = await screen.findByRole("button", { name: "安裝更新" });
  expect(invoke).toHaveBeenCalledWith("download_software_update", { version: "r99" });
  expect(commands()).toEqual(["download_software_update"]);
  expect(screen.getByText("下載完成，核對無誤。安裝時會關閉 Hub 並開啟安裝程式，請按畫面完成安裝；帳號、方案和設定都會保留。")).toBeTruthy();
  await userEvent.click(install);
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("launch_downloaded_update", { version: "r99" }));
});

it.each([
  ["zh-TW", "下载文件大小或 SHA-256 校验失败", "下載更新", /SHA-256/],
  ["en-US", "这个更新已经有变化，请重新检查更新", "Download update", /^This update has changed\. Check for updates again\.$/],
])("offers no installation when the download or its check fails (%s)", async (language, reason, button, text) => {
  useGlobalConfig.setState({ config: { app_language: language } as GlobalConfig });
  backend({ download_software_update: () => { throw reason; } });
  show();
  await userEvent.click(screen.getByRole("button", { name: button }));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toMatch(text);
  expect(alert.textContent).not.toBe(reason);
  expect(screen.getByRole("button", { name: button })).toBeTruthy();
  expect(commands()).toEqual(["download_software_update"]);
});

it("goes back to downloading when the installer cannot be started", async () => {
  backend({ launch_downloaded_update: () => { throw "还有后台任务在进行，请等它结束后再安装更新"; } });
  show();
  await userEvent.click(screen.getByRole("button", { name: "下載更新" }));
  await userEvent.click(await screen.findByRole("button", { name: "安裝更新" }));
  expect((await screen.findByRole("alert")).textContent).toBe("還有背景工作在進行，請等它結束後再安裝更新");
  expect(screen.getByRole("button", { name: "下載更新" })).toBeTruthy();
});

it("shows a download that is already running and can cancel it without an error", async () => {
  backend({}, [task("running"), task("succeeded", { task_id: 3, subject: "r98" })]);
  show();
  const bar = await screen.findByRole("progressbar", { name: "更新下載進度" });
  expect(bar.getAttribute("aria-valuenow")).toBe("42");
  expect(screen.getByText("正在從 GitHub 下載：7 / 17 MB")).toBeTruthy();
  expect(screen.getByRole("button", { name: "在背景下載" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "安裝更新" })).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "取消下載" }));
  expect(invoke).toHaveBeenCalledWith("cancel_task", { taskId: 7 });
  act(() => listener.emit({ payload: task("cancelled", { revision: 2 }) }));
  expect(await screen.findByRole("button", { name: "下載更新" })).toBeTruthy();
  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
});

it("offers installation when the download finished while the window was closed", async () => {
  backend({}, [task("succeeded")]);
  show();
  expect(await screen.findByRole("button", { name: "安裝更新" })).toBeTruthy();
  expect(commands()).toEqual([]);
});

it.each([["zh-CN", "稍后再说"], ["zh-TW", "稍後再說"], ["en-US", "Later"]])("only closes when postponed, without downloading or installing (%s)", async (language, later) => {
  useGlobalConfig.setState({ config: { app_language: language } as GlobalConfig });
  const onClose = show();
  expect(screen.getByRole("dialog").textContent).toContain("r99");
  await userEvent.click(screen.getByRole("button", { name: later }));
  expect(onClose).toHaveBeenCalledOnce();
  expect(openUrl).not.toHaveBeenCalled();
  expect(commands()).toEqual([]);
});

it("opens the release notes, and says so when the browser cannot be opened", async () => {
  const onClose = show();
  const notes = screen.getByRole("button", { name: "檢視更新內容" });
  await userEvent.click(notes);
  await waitFor(() => expect(openUrl).toHaveBeenCalledWith(url));
  expect(showToast).not.toHaveBeenCalled();
  vi.mocked(openUrl).mockRejectedValueOnce(new Error("blocked"));
  vi.spyOn(console, "error").mockImplementation(() => {});
  await userEvent.click(notes);
  await waitFor(() => expect(showToast).toHaveBeenCalledWith("error", expect.any(String)));
  expect(onClose).not.toHaveBeenCalled();
  expect(commands()).toEqual([]);
});

it("remembers a newer revision only until it is installed, apart from the author's version", () => {
  expect(CURRENT_REVISION).toMatch(/^r\d+$/);
  localStorage.setItem("d2rhub-update-available-version", "9.9.9");
  expect(hasNewerRevision()).toBe(false);
  rememberAvailableRevision("r999");
  expect(hasNewerRevision()).toBe(true);
  for (const old of [CURRENT_REVISION, "r1", "1.0.10"]) {
    rememberAvailableRevision(old);
    expect(hasNewerRevision(), old).toBe(false);
  }
  rememberAvailableRevision(null);
  expect(hasNewerRevision()).toBe(false);
});
