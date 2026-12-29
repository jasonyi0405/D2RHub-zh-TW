import { act, cleanup, render, renderHook, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { formatTaskMessage } from "../../localization/taskMessages";
import { invokeCommand } from "../../platform/tauri";
import { open } from "../../platform/tauri/dialogs";
import type { InstalledAudioMod } from "../../store/types";
import { capsuleFeatureLabels } from "../modCapsules/model";
import { NavigationChoice } from "../settings/panels/NavigationChoice";
import { audioModFeatureInvokeOptions, type NavigationFolder } from "./featureContract";
import { batchPlan } from "./workflow/batchModel";
import { describeModDraft, initialModFeatures } from "./workflow/model";
import { modPool, modState, testAccount, testCatalog } from "./workflow/testFixtures";
import { useModWorkflow } from "./workflow/useModWorkflow";

vi.mock("../../platform/tauri", () => ({ invokeCommand: vi.fn(), listenEvent: vi.fn(async () => () => {}) }));
vi.mock("../../platform/tauri/dialogs", () => ({ open: vi.fn() }));
vi.mock("../../components/ui/Toast", () => ({ showToast: vi.fn() }));
vi.mock("../tasks/taskSync", () => ({ subscribeBeforeReadingTasks: vi.fn(async () => () => {}) }));
beforeEach(() => { vi.mocked(invokeCommand).mockReset(); vi.mocked(open).mockReset(); });
afterEach(cleanup);

const FOLDER = "D:\\Export";
const folder = (patch: Partial<NavigationFolder> = {}): NavigationFolder =>
  ({ folder: FOLDER, version: "custom-1a2b3c4d5e6f", overlay: true, files: 158, problem: null, ...patch });
const mod = (name: string, patch: Partial<InstalledAudioMod> = {}): InstalledAudioMod =>
  ({ ...modState.installed_mods[0], name, source_mod_name: "Plain", feature_groups: [], audio_ready: false, ...patch });
const plain = mod("Plain", { source_mod_name: null });
const official = mod("Official", { feature_groups: ["d2rnav_full"], nav_version: "4.3.1" });
const own = mod("Own", { feature_groups: ["d2rnav_full"], nav_version: "custom-1a2b3c4d5e6f" });
const state = { ...modState, account_id: "", installed_mods: [plain, official, own] };
const base = initialModFeatures("library");
const languages = ["zh-TW", "zh-CN", "en-US"] as const;

function draft(name: string, features: object, info: NavigationFolder | null, kind: "create" | "augment" = "augment", loading = false) {
  return describeModDraft({ origin: "library", accountId: "", installationOnly: true, edition: "Global",
    recipe: kind === "augment" ? { kind, modName: name } : { kind, source: name, name: "New" }, features: { ...base, ...features } }, state, false, { info, loading });
}

describe("a processed Mod and the chosen navigation", () => {
  it.each([
    ["official stays official", "Official", {}, null, false],
    ["official to own", "Official", { navSource: "custom" }, folder(), true],
    ["own stays own", "Own", {}, folder(), false],
    ["own with other contents", "Own", {}, folder({ version: "custom-ffffffffffff" }), true],
    ["own back to official in the same mode", "Own", { navSource: "official" }, null, true],
    ["own is kept as it is", "Own", { navSource: "keep" }, null, false],
    ["another mode", "Own", { navMode: "Head" }, folder(), true],
  ] as const)("%s", (_, name, features, info, rebuilds) => {
    const result = draft(name, { ...features, includeRoomTools: true }, info);
    expect(result.nav.switching).toBe(rebuilds);
    expect(result.blockedReason).toBe("");
    expect(result.updating).toBe(rebuilds);
    // The source alone is a change too, with nothing else chosen.
    const alone = draft(name, features, info);
    expect(!!alone.blockedReason).toBe(!rebuilds);
    // Without an original source a copy cannot get another navigation.
    const copied = draft(name, { ...features, includeRoomTools: true }, info, "create");
    expect(!!copied.blockedReason).toBe(rebuilds);
  });

  it("waits for the folder and says what is wrong with it", () => {
    const features = { navMode: "Full", navSource: "custom" } as const;
    expect(draft("Plain", features, null, "create", true).blockedReason).toContain("正在检查");
    expect(draft("Plain", features, folder({ folder: null, version: null }), "create").blockedReason).toContain("请选择");
    expect(draft("Plain", features, folder({ version: null, problem: "找不到 D2RNav 文件夹：D:\\Export" }), "create").blockedReason).toContain("找不到");
    // Navigation that is switched off does not need the folder.
    expect(draft("Plain", { navMode: "Off", navSource: "custom", includeRoomTools: true }, null, "create").blockedReason).toBe("");
    const ready = draft("Plain", features, folder(), "create");
    expect(ready.blockedReason).toBe("");
    expect(audioModFeatureInvokeOptions(ready.selection)).toMatchObject({ navMode: "Full", navSource: FOLDER });
    expect(audioModFeatureInvokeOptions(ready.selection)).not.toHaveProperty("navFolder");
    expect(audioModFeatureInvokeOptions(draft("Plain", { navMode: "Full" }, null, "create").selection)).toMatchObject({ navSource: "official" });
    expect(audioModFeatureInvokeOptions(draft("Own", { navSource: "keep" }, null).selection)).not.toHaveProperty("navSource");
  });

  it("fixes the mode of an export without the overlay to the minimap", () => {
    const flat = folder({ overlay: false });
    expect(draft("Plain", { navMode: "Full", navSource: "custom" }, flat, "create").selection.navMode).toBe("Map");
    expect(draft("Plain", { navMode: "Map", navSource: "custom" }, folder(), "create").selection.navMode).toBe("Full");
    expect(draft("Plain", { navMode: "Map" }, flat, "create").selection.navMode).toBe("Map");
  });
});

describe("batches", () => {
  const plan = (mode: "create" | "augment" | "rebuild", features: object, info: NavigationFolder | null = null) =>
    batchPlan(state.installed_mods, ["Plain", "Official", "Own"], mode, { ...base, ...features }, {}, false, info);

  it("gives every Mod the chosen folder and rebuilds what had another navigation", () => {
    const rows = plan("augment", { navMode: "Full", navSource: "custom" }, folder());
    expect(rows.map(row => [row.state, row.mode])).toEqual([["blocked", "augment"], ["pending", "rebuild"], ["blocked", "augment"]]);
    expect(rows[2].message).toContain("无需增补");
    expect(rows.map(row => [row.priorNavOwn, row.navOwn])).toEqual([[false, true], [false, true], [true, true]]);
    expect(audioModFeatureInvokeOptions(rows[1].features)).toMatchObject({ navMode: "Full", navSource: FOLDER });
    expect(plan("augment", { navMode: "Full" })[2]).toMatchObject({ mode: "rebuild", navOwn: false });
    expect(plan("create", { navMode: "Full", navSource: "custom" }, folder({ overlay: false }))[0].features.navMode).toBe("Map");
  });

  it("leaves each Mod its own navigation when the batch does not choose one", () => {
    for (const mode of ["augment", "rebuild"] as const) {
      const rows = plan(mode, { includeRoomTools: true, navMode: undefined });
      expect(rows[2]).toMatchObject({ state: "pending", navOwn: true });
      expect(audioModFeatureInvokeOptions(rows[2].features)).toMatchObject({ navMode: "Full" });
      expect(audioModFeatureInvokeOptions(rows[2].features)).not.toHaveProperty("navSource");
    }
  });

  it("blocks rows while the folder cannot be used", () => {
    const missing = folder({ version: null, problem: "D2RNav 文件夹缺少着色器 ps_ui_p.bin" });
    const rows = plan("create", { navMode: "Full", navSource: "custom" }, missing);
    expect(rows[0]).toMatchObject({ state: "blocked", message: "D2RNav 文件夹缺少着色器 ps_ui_p.bin" });
  });
});

it("names the user's own navigation in the Mod list without a version", () => {
  const capsule = { feature_groups: ["d2rnav_full"], nav_version: "custom-1a2b3c4d5e6f" } as unknown as Parameters<typeof capsuleFeatureLabels>[0];
  const label = (language: string) => capsuleFeatureLabels(capsule, language === "en-US", false, language).join();
  expect(label("zh-TW")).toContain("D2RNav 自訂");
  expect(label("zh-CN")).toContain("D2RNav 自定义");
  expect(label("en-US")).toContain("D2RNav Custom");
  for (const language of languages) expect(label(language)).not.toContain("1a2b3c");
});

const HAN = /\p{Script=Han}/u;
const TRADITIONAL = /[來資夾導檔測複這這個檢變會標選從讀錯誤]/;
describe.each(languages)("the choice in %s", language => {
  const en = language === "en-US";
  const show = (props: Partial<Parameters<typeof NavigationChoice>[0]>) => render(<NavigationChoice en={en} language={language}
    available disabled={false} mode="Full" source="custom" onChange={vi.fn()} {...props} />);
  const clean = (text: string) => en ? expect(text).not.toMatch(HAN) : language === "zh-CN" ? expect(text).not.toMatch(TRADITIONAL) : undefined;

  it("offers a folder, shows what was found and only the modes that fit", async () => {
    const onChange = vi.fn();
    const view = show({ onChange, folder: { info: folder({ overlay: false, files: 136 }), loading: false } });
    clean(view.container.textContent!);
    expect(view.container.textContent).toContain("136");
    expect((screen.getByRole("textbox") as HTMLInputElement).value).toBe(FOLDER);
    const [, mode] = screen.getAllByRole("combobox") as HTMLSelectElement[];
    expect([mode.value, ...[...mode.options].map(option => option.value)]).toEqual(["Map", "Map", "MapWalk"]);
    await userEvent.selectOptions(mode, "MapWalk");
    expect(onChange).toHaveBeenCalledWith({ navMode: "MapWalk" });
    cleanup();
    show({ folder: { info: folder(), loading: false } });
    expect([...(screen.getAllByRole("combobox")[1] as HTMLSelectElement).options].map(option => option.value)).toEqual(["Full", "Head", "Feet"]);
    cleanup();
    show({ source: "official" });
    expect(screen.queryByRole("textbox")).toBeNull();
    expect((screen.getAllByRole("combobox")[1] as HTMLSelectElement).options).toHaveLength(5);
  });

  it.each([
    "找不到 D2RNav 文件夹：E:\\Gone",
    "D2RNav 文件夹缺少着色器 ps_ui_p.bin",
    "D2RNav 文件夹缺少叠加层文件 global/ui/layouts/hudpanelhd.json",
    "D2RNav 文件夹含有不支持的文件 data/run.exe",
    "D2RNav 文件夹含有链接 data/global/x，不能使用",
    "找不到这个 Mod 原本使用的 D2RNav 文件夹，请重新选择",
    "这个文件夹里没有 D2RNav.mpq，请选择 D2RNavBuilder 导出的文件夹",
  ])("explains: %s", problem => {
    const text = formatTaskMessage(problem, language);
    show({ folder: { info: folder({ version: null, problem }), loading: false } });
    const status = screen.getByRole("status");
    expect(status.textContent).toBe(text);
    expect(status.dataset.tone).toBe("danger");
    clean(status.textContent!);
    if (language !== "zh-CN") expect(text).not.toBe(problem);
    for (const name of problem.match(/[\w./\\:]+\.(?:bin|json|exe|mpq)/g) ?? []) expect(text).toContain(name);
  });
});

it("opens the folder picker and sends the chosen folder", async () => {
  const onChange = vi.fn();
  vi.mocked(open).mockResolvedValueOnce("E:\\New").mockResolvedValueOnce(null);
  render(<NavigationChoice en language="en-US" available disabled={false} mode="Full" source="custom" folder={{ info: folder(), loading: false }} onChange={onChange} />);
  await userEvent.click(screen.getByRole("button", { name: "Browse" }));
  expect(open).toHaveBeenCalledWith(expect.objectContaining({ directory: true, defaultPath: FOLDER }));
  await waitFor(() => expect(onChange).toHaveBeenCalledWith({ navSource: "custom", navFolder: "E:\\New" }));
  await userEvent.click(screen.getByRole("button", { name: "Browse" }));
  expect(onChange).toHaveBeenCalledTimes(1);
});

it("checks the last folder, then the chosen one, and prepares with it", async () => {
  vi.mocked(invokeCommand).mockImplementation(async (command, args) => {
    const given = args as { folder?: string | null };
    if (command === "inspect_navigation_folder") return folder({ folder: given.folder ?? FOLDER }) as never;
    if (command === "get_audio_mod_setup_state") return { ...modState, installed_mods: [plain] } as never;
    if (command === "prepare_audio_mod") return { mod_name: "New", feature_groups: [{ id: "d2rnav_head" }], notes: [] } as never;
    return { ...modState, ready: true } as never;
  });
  const { result } = renderHook(() => useModWorkflow({ open: true, active: true, accounts: [testAccount], catalog: testCatalog(modPool),
    language: "zh-CN", optionalFeaturesAvailable: true, onNavigate: vi.fn(), onApplied: vi.fn(async () => {}) }));
  act(() => result.current.actions.requestProcessing({ origin: "library", accountId: "one" }));
  await waitFor(() => expect(result.current.inspection.state).toBeTruthy());
  act(() => {
    result.current.actions.changeRecipe({ kind: "create", source: "Plain", name: "New" });
    result.current.actions.setProcessorReady(true);
    result.current.actions.changeFeatures({ navMode: "Head" });
  });
  expect(invokeCommand).not.toHaveBeenCalledWith("inspect_navigation_folder", expect.anything());
  act(() => result.current.actions.changeFeatures({ navSource: "custom" }));
  expect(result.current.blockedReason).toContain("正在检查");
  await waitFor(() => expect(result.current.navigationFolder.info?.folder).toBe(FOLDER));
  act(() => result.current.actions.changeFeatures({ navSource: "custom", navFolder: "E:\\New" }));
  await waitFor(() => expect(result.current.blockedReason).toBe(""));
  await act(() => result.current.actions.prepare());
  expect(invokeCommand).toHaveBeenCalledWith("prepare_audio_mod", expect.objectContaining({ navMode: "Head", navSource: "E:\\New" }));
});
