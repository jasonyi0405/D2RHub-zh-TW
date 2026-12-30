import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { open as openUrl } from "@tauri-apps/plugin-shell";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import UpdateConfirmModal from "./UpdateConfirmModal";
import { showToast } from "./Toast";
import { useGlobalConfig } from "../../store/globalConfig";
import type { GlobalConfig } from "../../store/types";
import { CURRENT_REVISION, hasNewerRevision, rememberAvailableRevision } from "../../utils/editionRevision";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("../../platform/tauri", () => ({ invokeCommand: invoke }));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: vi.fn(async () => {}) }));
vi.mock("./Toast", () => ({ showToast: vi.fn() }));

const url = "https://github.com/jasonyi0405/D2RHub-zh-TW/releases/tag/r99";
beforeEach(() => {
  localStorage.clear();
  useGlobalConfig.setState({ config: { app_language: "zh-TW" } as GlobalConfig });
});
afterEach(() => { cleanup(); vi.clearAllMocks(); });

it("names both revisions and opens the release page", async () => {
  const onClose = vi.fn();
  render(<UpdateConfirmModal open onClose={onClose} version="r99" downloadUrl={url} />);
  expect(screen.getByText(`繁中修訂 r99 已經推出（目前是 ${CURRENT_REVISION}）`)).toBeTruthy();
  expect(screen.getByText("下載頁在 GitHub，會用瀏覽器開啟，裡面有更新內容和安裝程式。下載後先關閉 Hub，再執行安裝程式；帳號、方案和設定都會保留。")).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: "前往下載" }));
  await waitFor(() => expect(onClose).toHaveBeenCalledOnce());
  expect(openUrl).toHaveBeenCalledWith(url);
  expect(invoke).not.toHaveBeenCalled();
});

it.each([["zh-CN", "稍后再说"], ["zh-TW", "稍後再說"], ["en-US", "Later"]])("only closes when postponed, without downloading or installing (%s)", async (language, later) => {
  useGlobalConfig.setState({ config: { app_language: language } as GlobalConfig });
  const onClose = vi.fn();
  render(<UpdateConfirmModal open onClose={onClose} version="r99" downloadUrl={url} />);
  expect(screen.getByRole("dialog").textContent).toContain("r99");
  await userEvent.click(screen.getByRole("button", { name: later }));
  expect(onClose).toHaveBeenCalledOnce();
  expect(openUrl).not.toHaveBeenCalled();
  expect(invoke).not.toHaveBeenCalled();
});

it("stays open and says so when the browser cannot be opened", async () => {
  vi.mocked(openUrl).mockRejectedValueOnce(new Error("blocked"));
  vi.spyOn(console, "error").mockImplementation(() => {});
  const onClose = vi.fn();
  render(<UpdateConfirmModal open onClose={onClose} version="r99" downloadUrl={url} />);
  await userEvent.click(screen.getByRole("button", { name: "前往下載" }));
  await waitFor(() => expect(showToast).toHaveBeenCalledWith("error", expect.any(String)));
  expect(onClose).not.toHaveBeenCalled();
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
