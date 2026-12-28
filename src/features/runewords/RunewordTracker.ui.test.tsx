import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ToastContainer } from "../../components/ui/Toast";
import { RunewordTrackerPanel } from "../settings/panels/RunewordTrackerPanel";
import { useGlobalConfig } from "../../store/globalConfig";
import type { GlobalConfig } from "../../store/types";
import { RUNEWORD_COPY } from "./copy";
import { parseProgress } from "./model";
import { useRunewordProgress, type RunewordSnapshot } from "./progressStore";
import { RunewordQuickOpen } from "./RunewordQuickOpen";
import { RunewordTracker } from "./RunewordTracker";
import { progressReport, reportFileName } from "./report";

const bridge = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));
vi.mock("../../platform/tauri", () => ({ invokeCommand: bridge.invoke, listenEvent: bridge.listen }));

let stored: RunewordSnapshot;
let publish: (snapshot: RunewordSnapshot) => void;

beforeEach(() => {
  localStorage.clear();
  stored = { revision: 1, always_on_top: false, accounts: [
    { id: "sorc", name: "Sorc", removed: false, completed: ["Enigma"], wanted: [], runes: {} },
    { id: "barb", name: "Barb", removed: false, completed: ["Grief", "Steel"], wanted: [], runes: {} },
  ] };
  useRunewordProgress.setState({ accounts: null, revision: -1, alwaysOnTop: false, error: null });
  bridge.listen.mockImplementation(async (_name: string, handler: (event: { payload: RunewordSnapshot }) => void) => {
    publish = (payload) => handler({ payload });
    return () => {};
  });
  bridge.invoke.mockImplementation(async (command: string, args?: {
    accountId: string; ids: string[]; completed: boolean; wanted: boolean; enabled: boolean; changes: Record<string, number>;
  }) => {
    const commit = (change: Partial<RunewordSnapshot>) => (stored = { ...stored, ...change, revision: stored.revision + 1 });
    type Account = RunewordSnapshot["accounts"][number];
    const update = (change: (account: Account) => Partial<Account>) => commit({ accounts: stored.accounts.map((account) =>
      account.id === args!.accountId ? { ...account, ...change(account) } : account) });
    const mark = (change: (current: string[]) => string[]) => update((account) => ({ completed: change(account.completed) }));
    if (command === "runeword_set_wanted") {
      return update(({ wanted }) => ({ wanted: args!.wanted ? [...wanted, ...args!.ids] : wanted.filter((id) => !args!.ids.includes(id)) }));
    }
    if (command === "runeword_add_runes") {
      return update(({ runes }) => ({ runes: Object.fromEntries([...new Set([...Object.keys(runes), ...Object.keys(args!.changes)])]
        .map((rune) => [rune, (runes[rune] ?? 0) + (args!.changes[rune] ?? 0)] as const).filter(([, count]) => count > 0)) }));
    }
    if (command === "runeword_set_completed") {
      return mark((current) => [...new Set(args!.completed ? [...current, ...args!.ids] : current.filter((id) => !args!.ids.includes(id)))]);
    }
    if (command === "runeword_replace_completed") return mark(() => args!.ids);
    if (command === "runeword_set_always_on_top") return commit({ always_on_top: args!.enabled });
    if (command === "runeword_export_progress") return "D:\\progress.txt";
    return command === "runeword_get_progress" ? stored : undefined;
  });
});
afterEach(cleanup);

const open = async () => {
  render(<><RunewordTracker language="zh-TW" /><ToastContainer /></>);
  await screen.findByLabelText("帳號");
};
const tab = (name: string) => screen.getByText(name, { selector: "nav strong" }).closest("button")!;
const saved = (id: string) => stored.accounts.find((account) => account.id === id)!.completed;
const card = (name: string) => screen.getByLabelText(new RegExp(`「${name}」(為已|的)完成`)).closest("li")!;
const group = (name: string) => within(screen.getByLabelText(name, { selector: "[role=group]" }));
/** Role queries inspect every card's visibility, which is slow in jsdom. */
const dialog = () => waitFor(() => {
  const element = document.querySelector<HTMLElement>("[role=dialog]");
  if (!element) throw new Error("No dialog is open");
  return element;
});
const closed = () => waitFor(() => expect(document.querySelector("[role=dialog]")).toBeNull());
const importFile = (text: string) => fireEvent.change(screen.getByLabelText("選擇進度檔案"), {
  // jsdom has no File.text(); WebView2 does.
  target: { files: [Object.assign(new File([text], "progress.txt"), { text: async () => text })] },
});

// jsdom needs seconds for the full list on a busy machine.
describe("runeword tracker", { timeout: 20_000 }, () => {
  it("marks a recipe shared by two item types once and saves both entries", async () => {
    await open();
    fireEvent.click(screen.getAllByLabelText("標記「精神」為已完成")[0]);
    expect(bridge.invoke).toHaveBeenCalledWith("runeword_set_completed", { accountId: "sorc", ids: ["Spirit_sw", "Spirit_sh"], completed: true });
    await waitFor(() => expect(tab("Sorc").textContent).toBe("Sorc2 / 99"));
    expect(screen.getAllByLabelText("取消「精神」的完成標記")).toHaveLength(2);
  });

  it("keeps every account separate and remembers the selected one", async () => {
    await open();
    fireEvent.click(tab("Barb"));
    expect(screen.queryByLabelText("取消「謎團」的完成標記")).toBeNull();
    fireEvent.click(screen.getByLabelText("取消「悔恨」的完成標記"));
    await waitFor(() => expect(tab("Barb").textContent).toBe("Barb1 / 99"));
    expect(tab("Sorc").textContent).toBe("Sorc1 / 99");
    expect([saved("sorc"), saved("barb")]).toEqual([["Enigma"], ["Steel"]]);

    cleanup();
    await open();
    expect(tab("Barb").getAttribute("aria-pressed")).toBe("true");
  });

  it("follows accounts that are renamed, deleted or missing", async () => {
    await open();
    fireEvent.click(tab("Barb"));
    stored = { ...stored, accounts: [
      { id: "sorc", name: "Blizz", removed: false, completed: ["Enigma"], wanted: [], runes: {} },
      { id: "barb", name: "Barb", removed: true, completed: ["Grief", "Steel"], wanted: [], runes: {} },
    ] };
    act(() => { window.dispatchEvent(new Event("focus")); });
    await screen.findByText("Blizz");
    expect(tab("Barb").textContent).toBe("Barb已刪除 · 2 / 99");
    act(() => publish({ ...stored, revision: 9, accounts: stored.accounts.slice(0, 1) }));
    expect(tab("Blizz").getAttribute("aria-pressed")).toBe("true");
    act(() => publish({ ...stored, revision: 10, accounts: [] }));
    expect(screen.getByText("還沒有帳號")).toBeTruthy();
  });

  it("keeps the displayed progress and reports the reason when saving fails", async () => {
    await open();
    bridge.invoke.mockRejectedValueOnce(new Error("disk full"));
    fireEvent.click(screen.getByLabelText("標記「悔恨」為已完成"));
    expect(await screen.findByText(/disk full/)).toBeTruthy();
    expect(tab("Sorc").textContent).toBe("Sorc1 / 99");
  });

  it("combines filters, limits sockets to the item type and resets", async () => {
    await open();
    const category = (name: string) => group("裝備類型").getByText(name).closest("button")!;
    expect(category("全部").textContent).toBe("全部1 / 99");
    expect(category("護甲").textContent).toBe("護甲1 / 22");
    fireEvent.click(category("頭盔"));
    expect(screen.getByText("顯示 14 個")).toBeTruthy();
    expect([...screen.getByLabelText<HTMLSelectElement>("孔數").options].map((option) => option.value)).toEqual(["all", "2", "3"]);
    expect(screen.queryByLabelText("武器種類")).toBeNull();
    fireEvent.click(category("武器"));
    const weapons = within(screen.getByRole("group", { name: "武器種類" }));
    expect(weapons.getAllByRole("button").map((item) => item.textContent).join(" "))
      .toBe("全部 近戰武器 遠程武器 刀劍 斧 長柄 長矛 重槌 法杖 權杖 釘鎚 短棒 魔杖 拳刃 匕首 法珠 弓 弩");
    fireEvent.click(weapons.getByRole("button", { name: "拳刃" }));
    expect(weapons.getByRole("button", { name: "拳刃" }).getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByRole("button", { name: /標記「混沌」/ })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /標記「無限」/ })).toBeNull();
    fireEvent.click(weapons.getByRole("button", { name: "全部" }));
    fireEvent.click(category("全部"));
    fireEvent.change(screen.getByLabelText("搜尋名稱或魔法屬性"), { target: { value: "enig" } });
    await waitFor(() => expect(screen.getByText("顯示 1 個")).toBeTruthy());
    expect(screen.getByText("謎團")).toBeTruthy();
    fireEvent.click(screen.getByText("重設篩選"));
    await waitFor(() => expect(screen.getByText("顯示 104 個")).toBeTruthy());
    fireEvent.click(screen.getByLabelText(/^佐德，尚需 \d+ 個$/));
    expect(screen.getByText("顯示 3 個")).toBeTruthy();
    fireEvent.click(screen.getByText("佐德 #33"));
    await waitFor(() => expect(screen.getByText("顯示 104 個")).toBeTruthy());
  });

  it("finds properties by part of the text and shows why a recipe matched", async () => {
    await open();
    const find = (value: string) => fireEvent.change(screen.getByLabelText("搜尋名稱或魔法屬性"), { target: { value } });
    find("傳送");
    await waitFor(() => expect(screen.getByText("顯示 1 個")).toBeTruthy());
    expect(card("謎團").querySelector(":scope > ul")!.textContent).toBe("+1 傳送 Teleport");
    find("謎");
    await waitFor(() => expect(card("謎團").querySelector(":scope > ul")).toBeNull());
  });

  it("sorts and keeps the order when filters are reset", async () => {
    await open();
    const first = () => document.querySelector(".runeword-card h3 span")!.textContent;
    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "level-desc" } });
    const highest = first();
    expect(highest).not.toBe("鋼鐵Steel");
    fireEvent.click(group("裝備類型").getByText("頭盔").closest("button")!);
    fireEvent.click(screen.getByText("重設篩選"));
    expect(first()).toBe(highest);
    expect(screen.queryByText("重設篩選")).toBeNull();
  });

  it("marks wanted recipes and can count only their runes", async () => {
    await open();
    const table = within(screen.getByLabelText("符文表", { selector: "aside" }));
    fireEvent.click(screen.getByText("想做", { selector: ".runeword-chip" }));
    expect(screen.getByText("還沒有想做的符文之語，點名稱左邊的星號就能加入")).toBeTruthy();
    fireEvent.click(screen.getByText("重設篩選"));
    fireEvent.click(screen.getAllByLabelText("把「精神」加入想做")[0]);
    expect(bridge.invoke).toHaveBeenCalledWith("runeword_set_wanted", { accountId: "sorc", ids: ["Spirit_sw", "Spirit_sh"], wanted: true });
    await waitFor(() => expect(screen.getAllByLabelText("從想做移除「精神」")).toHaveLength(2));
    fireEvent.click(table.getByLabelText("只算想做"));
    expect(table.getByText("共 4 個")).toBeTruthy();
    fireEvent.click(screen.getByText("想做", { selector: ".runeword-chip" }));
    expect(screen.getByText("顯示 2 個")).toBeTruthy();
    fireEvent.click(tab("Barb"));
    expect(table.getByText("不缺符文")).toBeTruthy();
  });

  it("records runes on hand and lists what they are enough for", async () => {
    await open();
    const table = within(screen.getByLabelText("符文表", { selector: "aside" }));
    const show = (name: string) => fireEvent.click(within(table.getByRole("group")).getByText(name));
    fireEvent.click(screen.getByText("現在能做", { selector: ".runeword-chip" }));
    expect(screen.getByText("還沒有手上符文的數量，請在符文表選「手上」填寫")).toBeTruthy();
    show("手上");
    const tile = (name: string) => table.getByLabelText(new RegExp(`^${name}，手上`));
    const field = (name: string) => table.getByLabelText<HTMLInputElement>(`${name}的數量`);
    for (const click of [fireEvent.click, fireEvent.click, fireEvent.contextMenu]) click(tile("特爾"));
    await waitFor(() => expect(field("特爾").value).toBe("1"));
    const enter = (name: string, value: string) => {
      fireEvent.change(field(name), { target: { value } });
      fireEvent.blur(field(name));
    };
    enter("拉爾", "2");
    await waitFor(() => expect(field("拉爾").value).toBe("2"));
    bridge.invoke.mockRejectedValueOnce(new Error("disk full"));
    enter("拉爾", "7");
    expect(field("拉爾").value).toBe("7");
    await waitFor(() => expect(field("拉爾").value).toBe("2"));
    expect(screen.getByText(/disk full/)).toBeTruthy();
    enter("拉爾", "-3");
    await waitFor(() => expect(field("拉爾").value).toBe(""));
    fireEvent.click(tile("拉爾"));
    await waitFor(() => expect(screen.getByText("顯示 1 個")).toBeTruthy());
    expect(stored.accounts.map((account) => account.runes)).toEqual([{ 3: 1, 8: 1 }, {}]);
    expect(card("葉子").querySelector(".runeword-craftable")!.textContent).toBe("現在能做");
    fireEvent.click(screen.getByText("重設篩選"));
    expect(card("悔恨").textContent).toContain("還差 3 個：愛斯、羅、馬爾");

    // The table already leaves out what is on hand, and used runes can be taken off again.
    show("尚需");
    const needed = Number(/\d+/.exec(table.getByLabelText(/^特爾，尚需/).getAttribute("aria-label")!)![0]);
    expect(table.getByLabelText(/^特爾，尚需/).title).toBe(`共需 ${needed + 1} 個，手上 1 個`);
    fireEvent.click(screen.getByLabelText("標記「葉子」為已完成"));
    fireEvent.click(await screen.findByText("扣掉「葉子」用掉的符文"));
    await waitFor(() => expect(stored.accounts[0].runes).toEqual({}));
    expect(screen.queryByText(/用掉的符文/)).toBeNull();
  });

  it("adds up the runes of every account except deleted ones", async () => {
    stored = { ...stored, accounts: [
      { ...stored.accounts[0], wanted: ["Infinity"], runes: { 30: 1 } },
      { ...stored.accounts[1], wanted: ["Infinity"] },
      { id: "old", name: "Old", removed: true, completed: ["Leaf"], wanted: ["Infinity"], runes: { 30: 9 } },
    ] };
    await open();
    const table = within(screen.getByLabelText("符文表", { selector: "aside" }));
    fireEvent.click(table.getByLabelText("只算想做"));
    expect(table.getByLabelText("貝，尚需 1 個")).toBeTruthy();
    fireEvent.click(within(table.getByRole("group")).getByText("所有帳號"));
    expect(table.getByLabelText("貝，尚需 3 個").title).toBe("共需 4 個，手上 1 個\nSorc 2\nBarb 2");
    expect(table.getByText("所有帳號尚需")).toBeTruthy();
  });

  it("shows magic properties for the pointed or focused runeword", async () => {
    await open();
    const tip = () => document.querySelector("[role=tooltip]")?.textContent ?? "";
    fireEvent.pointerOver(card("謎團").querySelector("p")!);
    expect(tip()).toContain("+1 傳送 Teleport");
    fireEvent.pointerOver(card("悔恨"));
    expect(tip()).toContain("+340-400 傷害");
    expect([...document.querySelectorAll("[role=tooltip] b")].map((roll) => roll.textContent)).toContain("+340-400");
    expect(document.querySelectorAll("[role=tooltip]")).toHaveLength(1);
    fireEvent.scroll(document.querySelector("main")!);
    expect(tip()).not.toBe("");
    card("悔恨").getBoundingClientRect = () => new DOMRect(0, 50, 0, 0);
    fireEvent.scroll(document.querySelector("main")!);
    expect(tip()).toBe("");
    const button = card("謎團").querySelector<HTMLElement>("h3 button")!;
    fireEvent.focus(button);
    expect(document.getElementById(button.getAttribute("aria-describedby")!)!.textContent).toBe(tip());
    fireEvent.keyDown(button, { key: "Escape" });
    expect(tip()).toBe("");
  });

  it("asks before importing and can merge or replace", async () => {
    await open();
    importFile('##D2R_PROGRESS##{"version":2,"done":{"Grief":true,"Spirit_sw":true,"Unknown":true}}##END##');
    const box = await dialog();
    expect(box.textContent).toContain("匯入到「Sorc」");
    expect(box.textContent).toContain("檔案中有 2 個已完成，這個帳號目前有 1 個。");
    expect(box.textContent).toContain("另有 1 項無法識別");
    expect(saved("sorc")).toEqual(["Enigma"]);
    fireEvent.click(within(box).getByText("合併", { selector: "button" }));
    expect(await screen.findByText("匯入完成，目前已完成 3 個")).toBeTruthy();
    await closed();

    importFile('{"done":{"Grief":true}}');
    fireEvent.click(within(await dialog()).getByText("取代", { selector: "button" }));
    expect(await screen.findByText("匯入完成，目前已完成 1 個")).toBeTruthy();
    expect([saved("sorc"), saved("barb")]).toEqual([["Grief"], ["Grief", "Steel"]]);
  });

  it("rejects an unrelated file without changing progress", async () => {
    await open();
    importFile("just some notes");
    expect(await screen.findByText(/現有進度未改變/)).toBeTruthy();
    expect(saved("sorc")).toEqual(["Enigma"]);
  });

  it("clears only after confirmation", async () => {
    await open();
    fireEvent.click(screen.getByText("清除進度"));
    fireEvent.click(within(await dialog()).getByText("取消", { selector: "button" }));
    await closed();
    expect(saved("sorc")).toEqual(["Enigma"]);
    fireEvent.click(screen.getByText("清除進度"));
    fireEvent.click(within(await dialog()).getByText("清除", { selector: "button" }));
    await waitFor(() => expect([saved("sorc"), saved("barb")]).toEqual([[], ["Grief", "Steel"]]));
  });

  it("exports a readable report that imports again", async () => {
    await open();
    fireEvent.click(screen.getByText("匯出"));
    const [, args] = bridge.invoke.mock.calls.find(([command]) => command === "runeword_export_progress")!;
    expect(args.fileName).toMatch(/^符文之語進度_Sorc_\d{4}-\d{2}-\d{2}$/);
    expect(args.contents).toContain("帳號: Sorc");
    expect(args.contents).toContain("悔恨 [5 孔] 愛斯(#5) + 特爾(#3) + 羅(#28) + 馬爾(#23) + 拉爾(#8)");
    expect(parseProgress(args.contents)!.ids).toEqual(["Enigma"]);
    const account = { id: "new", name: "New", removed: false, completed: new Set<string>(), wanted: new Set<string>(), runes: {} };
    expect(reportFileName(account, "en-US", new Date(2026, 0, 2))).toBe("runeword-progress_New_2026-01-02");
    expect(progressReport(account, "en-US", new Date(0))).toContain("Enigma [3 sockets] Jah(#31) + Ith(#6) + Ber(#30)");
  });

  it("ignores an older event that arrives after a newer response", async () => {
    await open();
    const accounts = (completed: string[]) => [{ ...stored.accounts[0], completed }];
    act(() => publish({ revision: 5, accounts: accounts(["Enigma", "Grief"]), always_on_top: true }));
    act(() => publish({ revision: 4, accounts: accounts([]), always_on_top: false }));
    expect(tab("Sorc").textContent).toBe("Sorc2 / 99");
    expect(screen.getByText("置頂").closest("button")!.getAttribute("aria-pressed")).toBe("true");
  });

  it("never shows an unreadable progress file as an empty collection", async () => {
    bridge.invoke.mockRejectedValueOnce("符文之语追踪器尚未添加");
    render(<RunewordTracker language="zh-TW" />);
    expect((await screen.findByRole("alert")).textContent).toBe("無法讀取進度");
    expect(screen.getByText("符文之語追蹤器尚未新增")).toBeTruthy();
    expect(screen.queryByText(/\/ 99/)).toBeNull();
    fireEvent.click(screen.getByText("重試", { selector: "button" }));
    expect(await screen.findByLabelText("帳號")).toBeTruthy();
  });

  it("offers the window from settings and, only when added, from the dashboard", async () => {
    render(<RunewordTrackerPanel language="zh-TW" />);
    expect(await screen.findByLabelText("Barb: 已完成 2 / 99")).toBeTruthy();
    fireEvent.click(screen.getByText("開啟追蹤器", { selector: "button" }));
    expect(bridge.invoke).toHaveBeenCalledWith("runeword_open_window");

    const config = (modules: string[]) => ({ app_language: "zh-TW", installed_optional_modules: modules }) as unknown as GlobalConfig;
    useGlobalConfig.setState({ config: config([]) });
    const { container } = render(<RunewordQuickOpen />);
    expect(container.textContent).toBe("");
    act(() => useGlobalConfig.setState({ config: config(["runeword-tracker"]) }));
    expect(container.textContent).toBe("符文之語");
  });

  it("uses complete Taiwan copy, including messages with values", () => {
    const simplified = /[导输择筛无级个显标记进]/;
    const texts = (value: unknown): string[] => typeof value === "string" ? [value]
      : typeof value === "function" ? [String(value(1, 2))] : Object.values(value as object).flatMap(texts);
    expect(texts(RUNEWORD_COPY["zh-TW"]).filter((text) => simplified.test(text))).toEqual([]);
    expect(texts(RUNEWORD_COPY["en-US"]).filter((text) => /[\u3400-\u9fff]/.test(text))).toEqual([]);
  });
});
