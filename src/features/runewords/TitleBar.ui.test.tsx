import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { RUNEWORD_COPY } from "./copy";
import { TitleBar } from "./TitleBar";

const frame = vi.hoisted(() => ({
  isMaximized: vi.fn(async () => false), minimize: vi.fn(async () => {}), toggleMaximize: vi.fn(async () => {}), close: vi.fn(async () => {}),
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => frame }));
afterEach(cleanup);

describe("tracker title bar", () => {
  it("offers the window actions and squares the corners while maximized", async () => {
    const { unmount } = render(<TitleBar title="D2RHub 符文之語追蹤器" copy={RUNEWORD_COPY["zh-TW"]} />);
    expect(document.body.classList.contains("runeword-frame")).toBe(true);
    fireEvent.click(screen.getByLabelText("最小化"));
    fireEvent.click(screen.getByLabelText("最大化"));
    fireEvent.click(screen.getByLabelText("關閉"));
    expect([frame.minimize, frame.toggleMaximize, frame.close].map((action) => action.mock.calls.length)).toEqual([1, 1, 1]);

    // Windows can also maximize it without the button.
    frame.isMaximized.mockResolvedValue(true);
    act(() => { window.dispatchEvent(new Event("resize")); });
    expect(await screen.findByLabelText("還原")).toBeTruthy();
    expect(document.body.classList.contains("runeword-frame")).toBe(false);
    frame.isMaximized.mockResolvedValue(false);
    act(() => { window.dispatchEvent(new Event("resize")); });
    await waitFor(() => expect(document.body.classList.contains("runeword-frame")).toBe(true));
    unmount();
    expect(document.body.classList.contains("runeword-frame")).toBe(false);
  });
});
