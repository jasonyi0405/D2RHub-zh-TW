import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { AppShell } from "../layout/AppShell";
import { showToast, ToastContainer } from "./Toast";

const native = vi.hoisted(() => ({ language: "zh-CN", visible: true, minimized: false }));
vi.mock("../../i18n", () => ({ useI18n: () => ({ language: native.language }), I18nRuntime: () => null }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ isVisible: async () => native.visible, isMinimized: async () => native.minimized }),
}));
vi.mock("../../store/globalConfig", () => ({ useGlobalConfig: () => ({ config: { main_opacity: 95 } }) }));
vi.mock("../../store/theme", () => ({ useTheme: () => ({ theme: "light" }) }));

beforeEach(() => { vi.useFakeTimers(); Object.assign(native, { language: "zh-CN", visible: true, minimized: false }); });
const advance = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
afterEach(() => {
  screen.queryAllByRole("button", { name: "关闭提示" }).forEach(button => fireEvent.click(button));
  cleanup(); vi.clearAllTimers(); vi.useRealTimers();
});

it("portals notifications outside AppShell with appropriate announcements and named dismissal", () => {
  render(<AppShell><span>Workspace</span><ToastContainer /></AppShell>);
  act(() => { showToast("success", "设置已保存"); showToast("error", "保存失败"); });
  const status = screen.getByRole("status");
  const alert = screen.getByRole("alert");
  expect(status.textContent).toContain("设置已保存");
  expect(alert.textContent).toContain("保存失败");
  for (const notification of [status, alert]) {
    expect(notification.closest(".app-shell")).toBeNull();
    expect(notification.parentElement?.parentElement).toBe(document.body);
  }
  act(() => vi.advanceTimersByTime(4000));
  expect(screen.queryByRole("status")).toBeNull();
  expect(screen.getByRole("alert")).toBe(alert);
  fireEvent.click(within(alert).getByRole("button", { name: "关闭提示" }));
  expect(screen.queryByRole("alert")).toBeNull();
});

it("dismisses an error by itself after ten seconds without a click", async () => {
  render(<ToastContainer />);
  act(() => showToast("error", "保存失败"));
  await advance(9900);
  expect(screen.queryByRole("alert")).not.toBeNull();
  await advance(200);
  expect(screen.queryByRole("alert")).toBeNull();
});

it("keeps a toast open while the pointer is on it and counts again afterwards", async () => {
  render(<ToastContainer />);
  act(() => showToast("error", "保存失败"));
  fireEvent.mouseEnter(screen.getByRole("alert"));
  await advance(60000);
  fireEvent.mouseLeave(screen.getByRole("alert"));
  await advance(9900);
  expect(screen.queryByRole("alert")).not.toBeNull();
  await advance(200);
  expect(screen.queryByRole("alert")).toBeNull();
});

it.each([["in the tray", { visible: false }], ["minimized", { minimized: true }]])(
  "holds an error while the Hub is %s and starts counting once it is shown", async (_, state) => {
    Object.assign(native, state);
    render(<ToastContainer />);
    act(() => { showToast("error", "保存失败"); showToast("success", "设置已保存"); });
    await advance(600000);
    expect(screen.queryByRole("status")).toBeNull();
    expect(screen.queryByRole("alert")).not.toBeNull();
    Object.assign(native, { visible: true, minimized: false });
    await act(async () => { window.dispatchEvent(new Event("focus")); });
    await advance(9900);
    expect(screen.queryByRole("alert")).not.toBeNull();
    await advance(200);
    expect(screen.queryByRole("alert")).toBeNull();
  });

it("restarts the countdown instead of stacking when the same error is reported again", async () => {
  render(<ToastContainer />);
  act(() => showToast("error", "保存失败"));
  await advance(8000);
  act(() => showToast("error", "保存失败"));
  expect(screen.getAllByRole("alert")).toHaveLength(1);
  await advance(8000);
  expect(screen.queryByRole("alert")).not.toBeNull();
  await advance(2100);
  expect(screen.queryByRole("alert")).toBeNull();
});

it("shows a background error entirely in Taiwan Chinese and protects it from a second pass", () => {
  native.language = "zh-TW";
  render(<ToastContainer />);
  act(() => showToast("error", "自动跟房：主账号未运行，请先启动"));
  const message = screen.getByRole("alert").querySelector(".toast-message")!;
  expect(message.textContent).toMatch(/^自動跟房：/);
  expect(message.hasAttribute("data-i18n-skip")).toBe(true);
});
