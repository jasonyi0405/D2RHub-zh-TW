import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { I18nRuntime, translateKey, translateUiText } from "../i18n";
import { useGlobalConfig } from "../store/globalConfig";
import type { GlobalConfig } from "../store/types";
import { normalizeUiLanguage, toTaiwan, uiCopy } from "./locale";
import { translateLegacyCopy } from "./legacy";
import { ROOM_AUTOMATION_COPY } from "../features/roomAutomation/copy";
import { SETTINGS_COPY } from "../features/settings/settingsRegistry";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("../platform/tauri", () => ({ invokeCommand: invoke, listenEvent: vi.fn() }));
const language = (app_language: string) => useGlobalConfig.setState({ config: { app_language } as GlobalConfig });
afterEach(() => { cleanup(); document.querySelectorAll("[data-test-fixture]").forEach(node => node.remove()); language("zh-CN"); });

describe("Traditional Chinese fixed copy and private values", () => {
  it("uses local Taiwan conversion and preserves existing source/English", () => {
    expect(toTaiwan("账号设置 · 文件夹路径")).toBe("帳號設定 · 資料夾路徑");
    expect(translateUiText("账号设置", "zh-CN")).toBe("账号设置");
    expect(translateUiText("账号设置", "en-US")).toBe("Account Settings");
    expect(normalizeUiLanguage("en")).toBe("en-US");
    expect(normalizeUiLanguage(null)).toBe("zh-CN");
    expect(SETTINGS_COPY["zh-TW"].accounts.label).toBe("帳號與執行個體");
  });

  it.each([
    ["快捷切换只改变当前选用布局", "快捷切換只改變當前選用佈局"],
    ["每个原始分段最多只会归入一个策略", "每個原始分段最多只會歸入一個策略"],
    ["我的采购清单只有鱼。", "我的採購清單只有魚。"],
    ["开启聊天并发送信号", "開啟聊天並傳送訊號"],
    ["起始序号或位数并成功保存", "起始序號或位數並成功儲存"],
    ["资源文件数量过多", "資源檔案數量過多"],
    ["部分资源文件名已转义", "部分資源檔名已轉義"],
    ["完整跳转链接或 Token 粘贴回向导", "完整跳轉連結或 Token 貼回嚮導"],
    ["重新运行首次引导向导", "重新執行首次引導嚮導"],
    ["快捷键重载失败", "快捷鍵重新載入失敗"],
    ["声纹按基础物品代码识别", "聲紋按基礎物品代碼辨識"],
    ["请检查账号目录、访问权限", "請檢查帳號目錄、存取權限"],
    ["切换分区保留当前配置", "切換分區保留當前配置"],
    ["使用须知与免责声明", "使用須知與免責聲明"],
    ["正在销毁可选窗口", "正在銷毀可選視窗"],
    ["支持 Gitee 国内镜像", "支援 Gitee 國內鏡像"],
    ["保存全局设置失败", "儲存全域設定失敗"],
    ["该 Mod 参数仍被以下项目使用", "該 Mod 引數仍被以下項目使用"],
    ["也可从项目发布页手动下载", "也可從專案發布頁手動下載"],
    ["小地图单位图标已换回原版", "小地圖單位圖示已換回原版"],
    ["无边框全屏", "無邊框全螢幕"],
    ["显示器缺失仍回退主屏。", "顯示器缺失仍退回主螢幕。"],
    ["自定义启动参数", "自訂啟動引數"],
    ["拖动位置 · 拖拽边缘调节大小", "拖曳位置 · 拖曳邊緣調節大小"],
    ["请先通过 D2RHub 启动", "請先透過 D2RHub 啟動"],
    ["已回退到通过校验的纯旧版快照", "已退回到通過校驗的純舊版快照"],
    ["合并后并行运行，生成一只猫", "合併後並行執行，產生一隻貓"],
  ])("keeps words that the converter would split wrongly: %s", (source, expected) => {
    expect(toTaiwan(source)).toBe(expected);
  });

  it("keeps long unknown error/data strings literal without regex backtracking", () => {
    const data = "D:\\" + "用户设置_".repeat(2000) + "\\literal.json";
    expect(translateLegacyCopy(data, "zh-TW")).toBe(data);
  });

  it("converts templates before inserting names, tokens, paths or placeholder-shaped data", () => {
    const name = "后台任务 {count} 简体账号";
    expect(translateKey("launch.scheme.launchTitle", "zh-TW", { name, count: 9 })).toBe(`啟動“${name}”`);
    expect(translateKey("launch.scheme.launchTitle", "en-US", { name })).toBe(`Launch “${name}”`);
    const path = "D:\\用户资料\\简体设置\\file.txt";
    expect(uiCopy("配置路径：{path}", "Config path: {path}", "zh-TW", { path })).toBe(`設定路徑：${path}`);
    expect(ROOM_AUTOMATION_COPY["zh-TW"].moveFollowerUp(name)).toBe(`將“${name}”提前一位`);
  });

  it("keeps source identity through CN/TW/English switches, dynamic updates and late dialogs", async () => {
    const host = document.createElement("section"); host.dataset.testFixture = "true";
    host.innerHTML = '<button title="账号设置">账号设置</button><span data-i18n-skip>账号设置</span><input value="用户简体数据"><code>D:\\简体路径\\设置</code>';
    document.body.append(host);
    const node = host.querySelector("button")!.firstChild;
    language("zh-CN"); render(<I18nRuntime />);
    const button = host.querySelector("button")!;
    for (const [locale, text] of [["zh-TW", "帳號設定"], ["en-US", "Account Settings"], ["zh-CN", "账号设置"], ["zh-TW", "帳號設定"]]) {
      act(() => language(locale));
      await waitFor(() => expect(button.textContent).toBe(text));
      expect(button.title).toBe(text); expect(button.firstChild).toBe(node);
      expect(host.querySelector("[data-i18n-skip]")!.textContent).toBe("账号设置");
      expect(host.querySelector("input")!.value).toBe("用户简体数据");
      expect(host.querySelector("code")!.textContent).toBe("D:\\简体路径\\设置");
    }
    button.textContent = "添加账号"; button.title = "请选择账号";
    await waitFor(() => expect(button.textContent).toBe("新增帳號"));
    await waitFor(() => expect(button.title).toBe("請選擇帳號"));
    const late = document.createElement("p"); late.textContent = "账号设置"; host.append(late);
    await waitFor(() => expect(late.textContent).toBe("帳號設定"));
    act(() => language("en-US"));
    await waitFor(() => expect(late.textContent).toBe("Account Settings"));
    let changes = 0;
    const observer = new MutationObserver(records => { changes += records.length; });
    observer.observe(host, { characterData: true, attributes: true, subtree: true });
    await new Promise(resolve => setTimeout(resolve, 40)); observer.disconnect();
    expect(changes).toBe(0);
  });

  it("retains raw data captured inside a legacy dynamic tooltip", async () => {
    const host = document.createElement("p"); host.dataset.testFixture = "true";
    const name = "账号设置 简体用户";
    host.textContent = `只识别“${name}”对应的游戏声音。`; document.body.append(host);
    language("zh-TW"); render(<I18nRuntime />);
    await waitFor(() => expect(host.textContent).toBe(`只辨識“${name}”對應的遊戲聲音。`));
    act(() => language("en-US"));
    await waitFor(() => expect(host.textContent).toContain(name));
    act(() => language("zh-CN"));
    await waitFor(() => expect(host.textContent).toBe(`只识别“${name}”对应的游戏声音。`));
  });

  it("continues past a nested private-data subtree when switching an existing window", async () => {
    const host = document.createElement("section"); host.dataset.testFixture = "true";
    host.innerHTML = '<div><span data-i18n-skip>账号设置</span></div><p>账号设置</p>';
    document.body.append(host); language("zh-CN"); render(<I18nRuntime />);
    act(() => language("zh-TW"));
    await waitFor(() => expect(host.querySelector("p")!.textContent).toBe("帳號設定"));
    expect(host.querySelector("span")!.textContent).toBe("账号设置");
  });

  it("translates a native error template while keeping its path/error payload literal", async () => {
    const path = "D:\\用户设置\\简体文件.json: denied";
    const host = document.createElement("p"); host.dataset.testFixture = "true";
    host.textContent = `复制离线语言资源失败: ${path}`; document.body.append(host);
    language("zh-TW"); render(<I18nRuntime />);
    await waitFor(() => expect(host.textContent).toBe(`複製離線語言資源失敗: ${path}`));
    act(() => language("zh-CN"));
    await waitFor(() => expect(host.textContent).toBe(`复制离线语言资源失败: ${path}`));
  });

  it("persists zh-TW through the existing config gateway and reloads it without rewriting data", async () => {
    let saved = { app_language: "zh-CN", browser_path: "D:\\用户\\浏览器.exe", game_path: "D:\\游戏", token: "简体Token", launch_groups: [] } as unknown as GlobalConfig;
    invoke.mockImplementation(async (command: string, args?: { patch?: Partial<GlobalConfig> }) => {
      if (command === "patch_global_config") saved = { ...saved, ...args?.patch };
      return structuredClone(saved);
    });
    useGlobalConfig.setState({ config: saved });
    await useGlobalConfig.getState().patch({ app_language: "zh-TW" });
    useGlobalConfig.setState({ config: null });
    await useGlobalConfig.getState().load();
    expect(useGlobalConfig.getState().config).toEqual({ ...saved, app_language: "zh-TW" });
    expect(saved.browser_path).toBe("D:\\用户\\浏览器.exe");
  });
});
