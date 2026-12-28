import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import UpdateConfirmModal from "./UpdateConfirmModal";
import { useGlobalConfig } from "../../store/globalConfig";
import type { GlobalConfig } from "../../store/types";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("../../platform/tauri", () => ({ invokeCommand: invoke }));
afterEach(cleanup);
describe("local distribution update protection", () => {
  it.each(["zh-CN", "zh-TW", "en-US"])("keeps a version notice without downloading or installing an official EXE (%s)", async language => {
    useGlobalConfig.setState({ config: { app_language: language } as GlobalConfig });
    const onClose = vi.fn();
    render(<UpdateConfirmModal open onClose={onClose} version="0.9.120" downloadUrl="https://untrusted.invalid/ignored.exe" />);
    const dialog = screen.getByRole("dialog");
    expect(dialog.textContent).toContain("0.9.120");
    expect(dialog.textContent).toContain(language === "zh-TW" ? "繁體中文" : language === "en-US" ? "Traditional Chinese" : "繁体中文");
    await userEvent.click(screen.getByRole("button", { name: language === "en-US" ? "Got it" : "我知道了" }));
    expect(onClose).toHaveBeenCalled();
    expect(invoke).not.toHaveBeenCalled();
  });
});
