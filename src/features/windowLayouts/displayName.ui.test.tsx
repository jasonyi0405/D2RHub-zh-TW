import { expect, it } from "vitest";
import { layoutDisplayName } from "./displayName";

it("translates only the generated runtime suffix and retains saved names across repeated language changes", () => {
  const runtime = { id: "__launch_session_layout__", name: "自定义布局 简体（本次运行 3）" };
  const original = JSON.stringify(runtime);
  for (let round = 0; round < 3; round++) {
    expect(layoutDisplayName(runtime, "zh-TW")).toBe("自定义布局 简体（本次執行 3）");
    expect(layoutDisplayName(runtime, "en-US")).toBe("自定义布局 简体 (current session 3)");
    expect(layoutDisplayName(runtime, "zh-CN")).toBe(runtime.name);
  }
  expect(layoutDisplayName({ id: "saved", name: runtime.name }, "zh-TW")).toBe(runtime.name);
  expect(JSON.stringify(runtime)).toBe(original);
});
