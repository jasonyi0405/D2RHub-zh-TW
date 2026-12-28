import { useState } from "react";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { GlobalConfig, AccountMeta } from "../../../store/types";
import { ShortcutsPanel } from "./ShortcutsPanel";

afterEach(cleanup);

it("localizes readonly recording values and hints while keeping saved shortcuts and account names raw", () => {
  const onKeyDown = vi.fn();
  const name = "简体昵称 {count}";
  function Harness() {
    const [recording, setRecording] = useState<string | null>(null);
    return <ShortcutsPanel config={{ app_language: "zh-TW", launch_groups: [], shortcut_bindings_json: '{"1":"Ctrl+Alt+1"}' } as unknown as GlobalConfig}
      accounts={[{ id: "one", display_name: name } as AccountMeta]} onSchemeChange={vi.fn()}
      recordingPosition={recording} setRecordingPosition={setRecording} onKeyDown={onKeyDown} onClear={vi.fn()} />;
  }
  render(<Harness />);
  expect(screen.getAllByRole("combobox")).toHaveLength(6);
  expect(screen.getByText("方案 6")).toBeTruthy();
  const control = screen.getByDisplayValue("點選錄製");
  expect(control.getAttribute("title")).toBe("點選後按下組合鍵，Esc 取消錄入。");
  expect(screen.getByDisplayValue("Ctrl+Alt+1")).toBeTruthy();
  expect(screen.getByText(name)).toBeTruthy();
  fireEvent.focus(control);
  expect(control).toHaveProperty("value", "請按鍵輸入組合...");
  fireEvent.keyDown(control, { key: "F8" });
  expect(onKeyDown).toHaveBeenCalledWith(expect.anything(), "app:toggle");
  fireEvent.blur(control);
  expect(control).toHaveProperty("value", "點選錄製");
});
