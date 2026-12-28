import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FloatButtonSettings } from "./FloatButtonSettings";

const { invokeCommand } = vi.hoisted(() => ({
  invokeCommand: vi.fn<(command: string, args?: unknown) => Promise<unknown>>(),
}));

vi.mock("../../../platform/tauri", async () => {
  const actual = await vi.importActual<typeof import("../../../platform/tauri")>("../../../platform/tauri");
  return { ...actual, invokeCommand };
});

const saved = { enabled: false, size: "medium", position: { anchor: 0, offset_x: 40, offset_y: 40 } };

describe("float button settings", () => {
  beforeEach(() => {
    invokeCommand.mockImplementation(async (command, args) =>
      command === "room_automation_save_float_button" ? { ...saved, ...(args as object) } : saved);
  });
  afterEach(cleanup);

  it("is off by default and applies the switch and size at once", async () => {
    const user = userEvent.setup();
    render(<FloatButtonSettings moduleEnabled language="zh-TW" />);
    const toggle = await screen.findByRole("switch", { name: "顯示開新房浮動按鈕" });
    await waitFor(() => expect(toggle.hasAttribute("disabled")).toBe(false));
    expect(toggle.getAttribute("aria-checked")).toBe("false");
    expect((screen.getByRole("radio", { name: "中" }) as HTMLInputElement).checked).toBe(true);

    await user.click(toggle);
    expect(invokeCommand).toHaveBeenLastCalledWith("room_automation_save_float_button", { enabled: true, size: "medium" });
    await waitFor(() => expect(toggle.getAttribute("aria-checked")).toBe("true"));

    await user.click(screen.getByRole("radio", { name: "大" }));
    expect(invokeCommand).toHaveBeenLastCalledWith("room_automation_save_float_button", { enabled: true, size: "large" });
  });

  it("restores the default position and says how to move the button", async () => {
    const user = userEvent.setup();
    render(<FloatButtonSettings moduleEnabled language="zh-TW" />);
    expect(screen.getByText(/按右鍵，用左鍵拖到想要的地方，再按一次右鍵釘選/)).toBeTruthy();
    const reset = screen.getByRole("button", { name: "恢復預設位置" });
    await waitFor(() => expect(reset.hasAttribute("disabled")).toBe(false));
    await user.click(reset);
    expect(invokeCommand).toHaveBeenLastCalledWith("room_automation_reset_float_button");
    expect((await screen.findByRole("status")).textContent).toContain("預設位置");
  });

  it("is greyed out with a reason while the module is off", async () => {
    render(<FloatButtonSettings moduleEnabled={false} language="zh-TW" />);
    await waitFor(() => expect(invokeCommand).toHaveBeenCalledWith("room_automation_get_float_button"));
    expect(screen.getByRole("switch").hasAttribute("disabled")).toBe(true);
    expect(screen.getByRole("group", { name: "按鈕大小" }).hasAttribute("disabled")).toBe(true);
    expect(screen.getByRole("button", { name: "恢復預設位置" }).hasAttribute("disabled")).toBe(true);
    expect(screen.getByText("請先啟用自動跟房模組，才能使用浮動按鈕。")).toBeTruthy();
  });

  it("keeps the saved state and shows the reason when saving fails", async () => {
    const user = userEvent.setup();
    render(<FloatButtonSettings moduleEnabled language="en-US" />);
    const toggle = await screen.findByRole("switch", { name: "Show the new-room button" });
    await waitFor(() => expect(toggle.hasAttribute("disabled")).toBe(false));
    invokeCommand.mockRejectedValueOnce("disk full");
    await user.click(toggle);
    expect((await screen.findByRole("alert")).textContent).toBe("disk full");
    expect(toggle.getAttribute("aria-checked")).toBe("false");
  });
});
