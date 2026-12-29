import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { useGlobalConfig } from "../../../store/globalConfig";
import type { AccountMeta, GlobalConfig } from "../../../store/types";
import { AccountsPanel } from "./AccountsPanel";

const names = ["Alpha", "Beta", "Gamma"];
const accounts = names.map((name, index) => ({ id: name.toLowerCase(), display_name: name, initialized: true, order: index } as AccountMeta));
const select = vi.fn();
const save = vi.fn(async () => true);
const toggle = vi.fn(async () => {});

// jsdom has no layout: give every card its place in a vertical list.
beforeEach(() => {
  vi.clearAllMocks();
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const card = this.closest(".account-option");
    const index = card ? [...card.parentElement!.querySelectorAll(".account-option")].indexOf(card) : 0;
    return new DOMRect(0, index * 100, 200, 90);
  });
  Element.prototype.scrollIntoView = vi.fn();
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); useGlobalConfig.setState({ config: null }); });

type Options = { reorder?: (ids: string[]) => Promise<void>; blocked?: object };
function Panel({ reorder = async () => {}, blocked = {} }: Options) {
  const [selected, setSelected] = useState("beta");
  const [nickname, setNickname] = useState("Beta");
  return <AccountsPanel accounts={accounts} onReorder={reorder} selectedAccountId={selected}
    selectedAccount={accounts.find(account => account.id === selected)}
    setSelectedAccountId={id => { select(id); setSelected(id); }} accountHasChanges={nickname !== "Beta"}
    saveAccount={save} toggleCustomizedSettings={toggle} accountRegionLabel={() => "国服"}
    gameSettingsTab="launch" setGameSettingsTab={vi.fn()} snapshotSystemSettings={vi.fn(async () => {})}
    accountNicknameDraft={nickname} setAccountNicknameDraft={setNickname} onOpenModManager={vi.fn()}
    accountWinXDraft={12} setAccountWinXDraft={vi.fn()} accountWinYDraft={34} setAccountWinYDraft={vi.fn()}
    accountLanguageDraft="zhTW" setAccountLanguageDraft={vi.fn()} accountVoiceDraft="zhTW" setAccountVoiceDraft={vi.fn()}
    gameSettings={{}} gameSettingsLoading={false} gameSettingsLoadError={null} updateGameSetting={vi.fn()}
    loadGameSettings={vi.fn(async () => {})} {...blocked} />;
}

const button = (name: string) => screen.getByRole("button", { name: new RegExp(`${name}$`) });
const card = (name: string) => button(name).closest<HTMLElement>(".account-option")!;
const order = () => [...document.querySelectorAll(".account-option-name")].map(element => element.textContent);
const settle = (ms = 0) => act(async () => { await new Promise(resolve => setTimeout(resolve, ms)); });

async function drag(target: Element, distance: number) {
  await act(async () => { fireEvent.mouseDown(target, { button: 0, clientX: 20, clientY: 20 }); });
  for (const step of [.25, .5, 1]) {
    await act(async () => { fireEvent.mouseMove(document, { clientX: 20, clientY: 20 + distance * step }); });
    await settle();
  }
  await act(async () => { fireEvent.mouseUp(document, { clientX: 20, clientY: 20 + distance }); fireEvent.click(target); });
  await settle(60);
}

it("reorders from the select button without selecting or saving, and keeps the draft", async () => {
  const reorder = vi.fn(async () => {});
  render(<Panel reorder={reorder} />);
  fireEvent.change(screen.getByRole("textbox", { name: "昵称" }), { target: { value: "Draft" } });
  await drag(button("Alpha"), 200);
  expect(reorder).toHaveBeenCalledExactlyOnceWith(["beta", "gamma", "alpha"]);
  expect(select).not.toHaveBeenCalled();
  expect(save).not.toHaveBeenCalled();
  expect((screen.getByRole("textbox", { name: "昵称" }) as HTMLInputElement).value).toBe("Draft");
  expect(card("Beta").dataset.selected).toBe("true");
});

it("treats a movement below six pixels as a click", async () => {
  const reorder = vi.fn(async () => {});
  render(<Panel reorder={reorder} />);
  await drag(button("Alpha"), 5);
  expect(reorder).not.toHaveBeenCalled();
  expect(select).toHaveBeenCalledExactlyOnceWith("alpha");
});

it("never starts a drag from the private settings checkbox", async () => {
  const reorder = vi.fn(async () => {});
  render(<Panel reorder={reorder} />);
  await drag(card("Alpha").querySelector("label span:last-child")!, 200);
  expect(reorder).not.toHaveBeenCalled();
  expect(toggle).toHaveBeenCalledExactlyOnceWith("alpha", true);
});

it.each([["snapshotBusy"], ["gameSettingsLoading"], ["gameSettingsSaving"]])("does not drag while %s", async key => {
  const reorder = vi.fn(async () => {});
  render(<Panel reorder={reorder} blocked={{ [key]: true }} />);
  await drag(button("Alpha"), 200);
  expect(reorder).not.toHaveBeenCalled();
  expect(card("Alpha").tabIndex).toBe(-1);
  expect(card("Alpha").title).toBe("");
});

it("shows the new order while saving and returns when the save did not change it", async () => {
  let finish!: () => void;
  const reorder = vi.fn(() => new Promise<void>(resolve => { finish = resolve; }));
  render(<Panel reorder={reorder} />);
  await drag(button("Alpha"), 200);
  expect(order()).toEqual(["Beta", "Gamma", "Alpha"]);
  await act(async () => finish());
  await settle();
  expect(order()).toEqual(names);
});

it("moves with the keyboard from the card, and Esc cancels only the drag", async () => {
  const reorder = vi.fn(async () => {});
  const dialogKey = vi.fn();
  window.addEventListener("keydown", dialogKey);
  render(<Panel reorder={reorder} />);
  const press = async (target: Element, code: string) => {
    await act(async () => { fireEvent.keyDown(target, { key: code === "Space" ? " " : code, code }); });
    await settle(20);
  };
  try {
    await press(card("Alpha"), "Space");
    await press(card("Alpha"), "ArrowDown");
    await press(card("Alpha"), "Space");
    expect(reorder).toHaveBeenCalledExactlyOnceWith(["beta", "alpha", "gamma"]);
    await press(card("Alpha"), "Space");
    await press(card("Alpha"), "ArrowDown");
    dialogKey.mockClear();
    await press(card("Alpha"), "Escape");
    expect(reorder).toHaveBeenCalledOnce();
    expect(dialogKey).not.toHaveBeenCalled();
    await press(card("Alpha"), "Escape");
    expect(dialogKey).toHaveBeenCalledOnce();
    // On the select button the space bar still selects.
    await press(button("Alpha"), "Space");
    await press(button("Alpha"), "ArrowDown");
    expect(reorder).toHaveBeenCalledOnce();
    expect(document.querySelector("[data-dragging]")).toBeNull();
  } finally { window.removeEventListener("keydown", dialogKey); }
});

it.each([
  ["zh-CN", "拖动可调整顺序", "按空格拿起，用方向键移动，再按空格放下，按 Esc 取消。"],
  ["zh-TW", "拖曳可調整順序", "按空白鍵拿起，用方向鍵移動，再按空白鍵放下，按 Esc 取消。"],
  ["en-US", "Drag to reorder", "Press Space to pick up, move with the arrow keys, press Space again to drop, or Esc to cancel."],
])("explains sorting in %s", (language, hint, instructions) => {
  useGlobalConfig.setState({ config: { app_language: language } as GlobalConfig });
  render(<Panel />);
  expect(screen.getAllByTitle(hint)).toHaveLength(3);
  expect(screen.getByRole("group", { name: `Alpha · ${hint}` })).toBeTruthy();
  expect(screen.getByText(instructions)).toBeTruthy();
});
