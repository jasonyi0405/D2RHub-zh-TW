import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useLaunchGroupController } from "./useLaunchGroupController";
import { useAccounts } from "../store/accounts";
import { useGlobalConfig } from "../store/globalConfig";
import { useLaunch } from "../store/launch";
import type { AccountMeta, GlobalConfig, LaunchGroup, SchemeEnvironment, WindowLayout } from "../store/types";
import { invokeCommand } from "../platform/tauri";
import { LaunchGroupEditor } from "../components/dashboard/LaunchGroupEditor";
import { showToast } from "../components/ui/Toast";

vi.mock("../platform/tauri", () => ({ invokeCommand: vi.fn(), listenEvent: vi.fn(), emitEvent: vi.fn() }));
vi.mock("../components/ui/Toast", () => ({ showToast: vi.fn() }));

const environment: SchemeEnvironment = {
  schema_version: 3,
  settings: { rune_audio_target_account: "", keep_battle_net_account_id: null },
  room: { primary_account_id: "", follower_account_ids: [] },
  layout_id: null,
};
const accounts = ["a", "b"].map((id, order) => ({ id, display_name: id, initialized: true, order, region: "KR", auth_mode: "token", mod_args: "", position_presets: [] })) as unknown as AccountMeta[];
const scheme: LaunchGroup = { id: "one", name: "三开", revision: 4, account_ids: ["b", "a"],
  environment, members: accounts.slice().reverse().map(account => ({ account_id: account.id, mod_args: "", graphics_configured: true, resolution: "1280x720", fps: 30,
    snapshot: { game_settings: { Quality: 2 }, position: null, region: "KR", language: null, voicelanguage: null } })) };
const mutatingCalls = () => vi.mocked(invokeCommand).mock.calls.filter(([command]) => !command.startsWith("get_"));

beforeEach(() => {
  vi.clearAllMocks();
  useAccounts.setState({ accounts: structuredClone(accounts) });
  useGlobalConfig.setState({ saving: false, config: { launch_groups: [structuredClone(scheme)] } as GlobalConfig, load: vi.fn(async () => {}) });
  useLaunch.setState({ startSavedScheme: vi.fn(async () => {}) });
  vi.mocked(invokeCommand).mockImplementation(async command => {
    if (command === "get_launch_scheme_defaults") return structuredClone(environment) as never;
    if (command === "get_account_settings") return { "Screen Resolution (Windowed)": "1920x1080", "Framerate Cap": 60, Quality: 3 } as never;
    return undefined as never;
  });
});
afterEach(cleanup);

function ExistingSchemeEditor({ group = scheme }: { group?: LaunchGroup }) {
  const controller = useLaunchGroupController();
  return <><button onClick={() => controller.edit(group)}>Open test scheme</button><button onClick={controller.create}>New test scheme</button>
    <LaunchGroupEditor launchGroups={controller} /></>;
}

describe("independent launch scheme drafts", () => {
  it.each(["Open test scheme", "New test scheme"])("keeps unsaved changes when clicking outside after %s", async (opener) => {
    render(<ExistingSchemeEditor />);
    fireEvent.click(screen.getByRole("button", { name: opener }));
    const name = await screen.findByRole<HTMLInputElement>("textbox", { name: "方案名称" });
    fireEvent.change(name, { target: { value: "未儲存草稿" } });
    const dialog = screen.getByRole("dialog");
    fireEvent.mouseDown(dialog);
    fireEvent.click(dialog);
    expect(name.value).toBe("未儲存草稿");
    expect(screen.getByRole("dialog")).toBe(dialog);
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(mutatingCalls()).toEqual([]);
  });
  it("captures read-only system settings into the selected scheme member while keeping explicit FPS and resolution", async () => {
    const systemSettings = { "Framerate Cap": 60, "Framerate Target": 60, "Screen Resolution (Windowed)": "2560x1440", "Texture Quality": 3, "Master Volume": 17 };
    vi.mocked(invokeCommand).mockResolvedValueOnce(systemSettings as never);
    act(() => useGlobalConfig.setState(state => ({ config: { ...state.config!, app_language: "zh-TW" } })));
    render(<ExistingSchemeEditor />);
    fireEvent.click(screen.getByRole("button", { name: "Open test scheme" }));
    const fps = await screen.findByRole<HTMLInputElement>("spinbutton", { name: "b 方案 FPS 上限" });
    const member = within(fps.closest("section")!);
    fireEvent.change(fps, { target: { value: "31" } });
    fireEvent.change(fps, { target: { value: "30" } });
    fireEvent.click(member.getByText("獨立遊戲設定"));
    fireEvent.click(member.getByRole("button", { name: "快照系統配置" }));
    await waitFor(() => expect(showToast).toHaveBeenCalledWith("success", "已將系統設定快照到方案草稿"));
    expect(invokeCommand).toHaveBeenCalledWith("get_game_settings", { accountId: "b" });
    expect(mutatingCalls()).toEqual([]);
    expect(fps.value).toBe("30");
    expect(member.getByRole<HTMLInputElement>("textbox", { name: "b 分辨率" }).value).toBe("1280x720");
    expect(systemSettings["Framerate Cap"]).toBe(60);
    fireEvent.click(screen.getByRole("button", { name: "保存方案" }));
    await waitFor(() => expect(invokeCommand).toHaveBeenCalledWith("save_launch_scheme", expect.objectContaining({
      expectedRevision: 4,
      scheme: expect.objectContaining({
        members: [
          expect.objectContaining({ account_id: "b", fps: 30, resolution: "1280x720", snapshot: expect.objectContaining({ game_settings: systemSettings }) }),
          expect.objectContaining({ account_id: "a", snapshot: expect.objectContaining({ game_settings: { Quality: 2 } }) }),
        ],
      }),
    })));
    expect(mutatingCalls().map(([command]) => command)).toEqual(["save_launch_scheme"]);
  });

  it("keeps the member draft when a system snapshot is missing and allows saving an unlimited cap", async () => {
    vi.mocked(invokeCommand).mockResolvedValueOnce({} as never);
    render(<ExistingSchemeEditor />);
    fireEvent.click(screen.getByRole("button", { name: "Open test scheme" }));
    const fps = await screen.findByRole<HTMLInputElement>("spinbutton", { name: "b 方案 FPS 上限" });
    const member = within(fps.closest("section")!);
    fireEvent.click(member.getByText("独立游戏设置"));
    fireEvent.click(member.getByRole("button", { name: "快照系统配置" }));
    await waitFor(() => expect(showToast).toHaveBeenCalledWith("error", expect.stringContaining("系统 Settings.json 没有可用的设置")));
    fireEvent.change(fps, { target: { value: "" } });
    expect((screen.getByRole("button", { name: "保存方案" }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(fps, { target: { value: "0" } });
    fireEvent.click(screen.getByRole("button", { name: "保存方案" }));
    await waitFor(() => expect(invokeCommand).toHaveBeenCalledWith("save_launch_scheme", expect.objectContaining({
      scheme: expect.objectContaining({ members: expect.arrayContaining([
        expect.objectContaining({ account_id: "b", fps: 0, snapshot: expect.objectContaining({ game_settings: { Quality: 2 } }) }),
      ]) }),
    })));
  });
  it("uses the bound window title and keeps position fields available for unmatched accounts", async () => {
    const { result } = renderHook(() => useLaunchGroupController());
    await act(async () => result.current.edit(scheme));
    act(() => useGlobalConfig.setState(state => ({ config: { ...state.config!, window_layouts: [{
      id: "layout", name: "One slot", monitors: [],
      windows: [{ monitor_id: "display", window_title: "a", x: 0, y: 0, width: 1600, height: 900 }],
    }] } })));
    act(() => result.current.updateEnvironment(env => { env.layout_id = "layout"; }));
    const view = render(<LaunchGroupEditor launchGroups={result.current} />);
    expect(screen.getByText(/方案布局 · 位置 1/)).toBeTruthy();
    expect(screen.queryByRole("textbox", { name: "a 分辨率" })).toBeNull();
    expect((screen.getByRole("textbox", { name: "b 分辨率" }) as HTMLInputElement).disabled).toBe(false);
    const boundMember = within(screen.getByRole("spinbutton", { name: "a 方案 FPS 上限" }).closest("section")!);
    fireEvent.click(boundMember.getByText("独立游戏设置"));
    expect(boundMember.getByRole("switch", { name: "垂直同步" })).toBeTruthy();
    act(() => result.current.updateMember("a", { snapshot: { ...result.current.draft!.members[1].snapshot!, game_settings: {} } }));
    view.rerender(<LaunchGroupEditor launchGroups={result.current} />);
    expect(mutatingCalls()).toEqual([]);
  });

  it("saves a newly created layout to the library before saving its ID to the scheme", async () => {
    const commands = vi.mocked(invokeCommand);
    commands.mockImplementation(async (command, args) => {
      if (command === "get_game_layout_monitors") {
        const bounds = { x: 0, y: 0, width: 2560, height: 1440 };
        return [{ id: "main", name: "Main", bounds, work_area: bounds, primary: true, scale_factor: 1 }] as never;
      }
      if (command === "create_game_window_layout") {
        const { layout } = args as { layout: WindowLayout };
        useGlobalConfig.setState(state => ({ config: { ...state.config!, window_layouts: [layout] } }));
      }
      return undefined as never;
    });
    function EditorHarness() {
      const controller = useLaunchGroupController();
      return <><button onClick={() => controller.edit(scheme)}>打开方案</button><LaunchGroupEditor launchGroups={controller} /></>;
    }
    render(<EditorHarness />);
    fireEvent.click(screen.getByRole("button", { name: "打开方案" }));
    fireEvent.click(await screen.findByRole("button", { name: "窗口布局" }));
    fireEvent.click(screen.getByRole("button", { name: "新建布局" }));
    const saveLayout = await screen.findByRole("button", { name: "保存布局" });
    expect(mutatingCalls()).toEqual([]);
    expect((screen.getByRole("button", { name: "保存方案" }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(saveLayout);
    const saved = await screen.findByRole("combobox", { name: "已保存布局" }) as HTMLSelectElement;
    const layoutId = useGlobalConfig.getState().config!.window_layouts![0].id;
    expect(saved.value).toBe(layoutId);
    fireEvent.click(screen.getByRole("button", { name: "保存方案" }));
    await waitFor(() => expect(mutatingCalls()).toMatchObject([
      ["create_game_window_layout", { layout: { id: layoutId } }],
      ["save_launch_scheme", { scheme: { environment: { layout_id: layoutId } } }],
    ]));
    const schemeWrite = mutatingCalls()[1][1] as { scheme: LaunchGroup };
    expect(schemeWrite.scheme.environment).not.toHaveProperty("layout");
  });

  it("cancelling nested edits never writes the scheme, account or current settings", async () => {
    const before = structuredClone(useGlobalConfig.getState().config);
    const { result } = renderHook(() => useLaunchGroupController());
    await act(async () => result.current.edit(scheme));
    act(() => result.current.updateEnvironment(env => { env.room.primary_account_id = "a"; env.settings.rune_audio_target_account = "b"; }));
    act(() => result.current.updateMember("a", { fps: 144 }));
    expect(environment.room.primary_account_id).toBe("");
    expect(useGlobalConfig.getState().config).toEqual(before);
    act(() => result.current.cancelDraft());
    expect(result.current.draft).toBeNull();
    expect(mutatingCalls()).toEqual([]);
  });

  it("saves only through the scheme endpoint with its original revision and own order", async () => {
    const { result } = renderHook(() => useLaunchGroupController());
    await act(async () => result.current.edit(scheme));
    act(() => result.current.updateMember("b", { fps: 144 }));
    await act(async () => result.current.saveDraft());
    expect(invokeCommand).toHaveBeenCalledWith("save_launch_scheme", expect.objectContaining({ expectedRevision: 4,
      scheme: expect.objectContaining({ account_ids: ["b", "a"], members: [expect.objectContaining({ account_id: "b", fps: 144 }), expect.objectContaining({ account_id: "a", fps: 30 })] }) }));
    expect(useGlobalConfig.getState().config?.launch_groups[0]).toEqual(scheme);
  });

  it("inherits account game settings when adding an account and keeps a duplicate independent", async () => {
    const { result } = renderHook(() => useLaunchGroupController());
    await act(async () => result.current.create());
    act(() => result.current.toggleAccount("a"));
    await waitFor(() => expect(result.current.draft?.members[0].snapshot).toBeTruthy());
    expect(result.current.draft?.members[0]).toMatchObject({ resolution: "1920x1080", fps: 60, snapshot: { game_settings: {} } });
    await act(async () => result.current.edit(scheme));
    act(() => result.current.duplicate());
    expect(result.current.draft?.id).toBeNull();
    expect(result.current.draft?.revision).toBeNull();
    act(() => result.current.updateEnvironment(env => { env.room.primary_account_id = "a"; }));
    expect(scheme.environment?.room.primary_account_id).toBe("");
  });

  it("launches by saved identity and never projects settings from the frontend", () => {
    const { result } = renderHook(() => useLaunchGroupController());
    act(() => result.current.launch(scheme));
    expect(useLaunch.getState().startSavedScheme).toHaveBeenCalledWith("one", 4);
    expect(mutatingCalls()).toEqual([]);
  });

  it("launches a legacy scheme by identity without editing it or assigning module settings", async () => {
    const { result } = renderHook(() => useLaunchGroupController());
    await act(async () => result.current.launch({ ...scheme, environment: null }));
    expect(useLaunch.getState().startSavedScheme).toHaveBeenCalledExactlyOnceWith("one", 4);
    expect(result.current.draft).toBeNull();
    expect(mutatingCalls()).toEqual([]);
  });

  it("can save an account scheme when its Settings.json is unavailable", async () => {
    vi.mocked(invokeCommand).mockImplementation(async cmd => {
      if (cmd === "get_launch_scheme_defaults") return structuredClone(environment) as never;
      if (cmd === "get_account_settings") throw new Error("Settings.json missing");
      return undefined as never;
    });
    const { result } = renderHook(() => useLaunchGroupController());
    await act(async () => result.current.create());
    act(() => result.current.toggleAccount("a"));
    await waitFor(() => expect(result.current.draft?.members[0].snapshot).toBeTruthy());
    await act(async () => result.current.saveDraft());
    expect(invokeCommand).toHaveBeenCalledWith("save_launch_scheme", expect.objectContaining({
      scheme: expect.objectContaining({ members: [expect.objectContaining({ account_id: "a", graphics_configured: false, resolution: null, fps: null })] }),
    }));
  });

  it("can save a settings-only override on a scheme created without Settings.json", async () => {
    const saved: LaunchGroup = { ...scheme, account_ids: ["a"], members: [{
      account_id: "a", mod_args: "", graphics_configured: false, resolution: null, fps: null,
      snapshot: { game_settings: {}, position: null, region: "KR", language: null, voicelanguage: null },
    }] };
    function EditorHarness() {
      const controller = useLaunchGroupController();
      return <><button onClick={() => controller.edit(saved)}>打开方案</button><LaunchGroupEditor launchGroups={controller} /></>;
    }
    render(<EditorHarness />);
    fireEvent.click(screen.getByRole("button", { name: "打开方案" }));
    fireEvent.click(await screen.findByRole("checkbox", { name: "覆盖账号游戏设置" }));
    fireEvent.click(await screen.findByText("独立游戏设置"));
    expect((screen.getByRole("textbox", { name: "a 分辨率" }) as HTMLInputElement).value).toBe("1920x1080");
    expect((screen.getByRole("spinbutton", { name: /FPS/ }) as HTMLInputElement).value).toBe("60");
    fireEvent.change(screen.getByRole("slider", { name: "音效音量" }), { target: { value: "37" } });
    fireEvent.click(screen.getByRole("button", { name: "保存方案" }));
    await waitFor(() => expect(mutatingCalls()).toMatchObject([
      ["save_launch_scheme", { scheme: { members: [{ account_id: "a", graphics_configured: false,
        resolution: null, fps: null, snapshot: { game_settings: { "Master Volume": 37, "Framerate Cap": 60 } } }] } }],
    ]));
  });

  it("clears role references when removing an account without touching public settings", async () => {
    const { result } = renderHook(() => useLaunchGroupController());
    await act(async () => result.current.edit(scheme));
    act(() => result.current.updateEnvironment(env => {
      env.room.primary_account_id = "a";
      env.settings.rune_audio_target_account = "a";
      env.settings.keep_battle_net_account_id = "a";
    }));
    act(() => result.current.toggleAccount("a"));
    expect(result.current.draft?.environment).toMatchObject({ room: { primary_account_id: "", follower_account_ids: [] },
      settings: { rune_audio_target_account: "", keep_battle_net_account_id: null } });
    expect(mutatingCalls()).toEqual([]);
  });

  it("shows account-only room and recognition controls and links to shared settings", async () => {
    const { result } = renderHook(() => useLaunchGroupController());
    await act(async () => result.current.edit(scheme));
    const openSettings = vi.fn();
    const view = render(<LaunchGroupEditor launchGroups={result.current} onOpenSettings={openSettings} />);
    fireEvent.click(screen.getByRole("button", { name: "跟房" }));
    expect(screen.getByLabelText("主号")).toBeTruthy();
    expect(screen.queryByLabelText("启用自动跟房")).toBeNull();
    expect(screen.queryByLabelText("房名前缀")).toBeNull();
    expect(screen.queryByText("快捷键与输入时序")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "前往公共跟房设置" }));
    expect(openSettings).toHaveBeenCalledWith("room-automation");
    fireEvent.click(screen.getByRole("button", { name: "识别" }));
    expect(screen.getByLabelText("识别账号")).toBeTruthy();
    expect(screen.queryByLabelText("启用识别")).toBeNull();
    expect(screen.queryByText("记录内容")).toBeNull();
    expect(screen.queryByLabelText("统计悬浮窗")).toBeNull();
    view.rerender(<LaunchGroupEditor launchGroups={result.current} onOpenSettings={openSettings} hidden />);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(result.current.draft).toBeTruthy();
  });
});
