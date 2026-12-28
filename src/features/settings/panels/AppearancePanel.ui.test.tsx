import { useState } from "react";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it } from "vitest";
import { AppearancePanel, type AppearanceSettingsDraft } from "./AppearancePanel";

afterEach(cleanup);

function Harness({ english = false, dirty = true, language }: { english?: boolean; dirty?: boolean; language?: AppearanceSettingsDraft["app_language"] }) {
  const [draft, setDraft] = useState<AppearanceSettingsDraft>({ app_language: language ?? (english ? "en-US" : "zh-CN"), theme: "light", main_opacity: 96,
    font_scale: "default" });
  return <AppearancePanel draft={draft} dirty={dirty} applying={false} navigationSaving={false}
    onApply={async () => true} onChange={patch => setDraft(current => ({ ...current, ...patch }))} />;
}

it("allows clearing and replacing opacity without clamping each keystroke", async () => {
  const user = userEvent.setup();
  render(<Harness />);
  const input = screen.getByRole("spinbutton", { name: "主界面背景不透明度百分比" }) as HTMLInputElement;
  await user.clear(input);
  await user.type(input, "85");
  expect(input.value).toBe("85");
  await user.tab();
  expect(input.value).toBe("85");
  expect((screen.getByRole("slider", { name: "主界面背景不透明度" }) as HTMLInputElement).value).toBe("91");
});

it("renders the screenshot's appearance descriptions and live draft language without the DOM adapter", () => {
  render(<Harness language="zh-TW" />);
  expect(screen.getByRole("heading", { name: "主程式視窗主題" })).toBeTruthy();
  expect(screen.getByText("選擇適合當前使用環境的明暗層級。")).toBeTruthy();
  expect(screen.getByText("只影響 D2RHub 介面，不改變遊戲內容和符文名稱。")).toBeTruthy();
  expect(screen.getByText("純黑分層，高對比")).toBeTruthy();
  expect(screen.getByText("僅調整背景層，文字和控制項保持清晰。")).toBeTruthy();
  expect(screen.getByRole("heading", { name: "字型大小" })).toBeTruthy();
  expect(screen.getByText("預設")).toBeTruthy();
  expect(screen.getByRole("switch", { name: "介面動效" })).toBeTruthy();
  const language = screen.getByRole("combobox");
  for (let round = 0; round < 2; round++) {
    fireEvent.change(language, { target: { value: "zh-CN" } });
    expect(screen.getByRole("heading", { name: "字体大小" })).toBeTruthy();
    fireEvent.change(language, { target: { value: "en-US" } });
    expect(screen.getByRole("heading", { name: "Text size" })).toBeTruthy();
    fireEvent.change(language, { target: { value: "zh-TW" } });
    expect(screen.getByRole("heading", { name: "字型大小" })).toBeTruthy();
    expect(screen.getByRole("spinbutton")).toHaveProperty("value", "96");
  }
});

it("renders complete English appearance status, guidance, and actions locally", () => {
  render(<Harness english dirty={false} />);
  expect(screen.getByText("Appearance saved and applied")).toBeTruthy();
  expect(screen.getByText("The theme, opacity, and text size use your saved settings.")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Apply appearance" })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Interface language" })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Main window theme" })).toBeTruthy();
  expect(screen.getByRole("button", { name: /Dark Black surfaces/ })).toBeTruthy();
  expect(screen.getByRole("spinbutton", { name: "Main window background opacity percentage" })).toBeTruthy();
});

it("preserves nonlinear slider mapping and restores incomplete opacity edits with Escape", async () => {
  const user = userEvent.setup();
  render(<Harness />);
  const input = screen.getByRole("spinbutton", { name: "主界面背景不透明度百分比" }) as HTMLInputElement;
  const slider = screen.getByRole("slider", { name: "主界面背景不透明度" });
  expect((slider as HTMLInputElement).value).toBe("98");
  fireEvent.change(slider, { target: { value: "50" } });
  expect(input.value).toBe("33");
  await user.clear(input);
  await user.keyboard("{Escape}{Tab}");
  expect(input.value).toBe("33");
});
