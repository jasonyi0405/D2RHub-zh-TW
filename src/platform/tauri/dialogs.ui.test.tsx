import { describe, expect, it, vi } from "vitest";
import { useGlobalConfig } from "../../store/globalConfig";
import type { GlobalConfig } from "../../store/types";
import { open, save } from "./dialogs";
const native = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => native);
describe("localized native file dialogs", () => {
  it.each([["zh-CN", "账号设置"], ["zh-TW", "帳號設定"], ["en-US", "Account Settings"]])("translates captions and preserves file data (%s)", async (language, title) => {
    useGlobalConfig.setState({ config: { app_language: language } as GlobalConfig });
    const path = "D:\\用户设置\\简体文件.json";
    native.open.mockResolvedValue(path); native.save.mockResolvedValue(path);
    const options = { title: "账号设置", defaultPath: path, filters: [{ name: "JSON", extensions: ["json"] }] };
    expect(await open(options)).toBe(path);
    expect(await save(options)).toBe(path);
    expect(native.open).toHaveBeenLastCalledWith({ ...options, title });
    expect(native.save).toHaveBeenLastCalledWith({ ...options, title });
  });
});
