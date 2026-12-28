import { describe, expect, it } from "vitest";
import { formatToastMessage } from "./toastMessages";

const tw = (message: string) => formatToastMessage(message, "zh-TW");

describe("composed toast messages in Taiwan Chinese", () => {
  it.each([
    // logger.rs joins the module and the message with "：".
    ["自动跟房：配置尚未加载", "自動跟房：配置尚未載入"],
    ["系统快捷键：系统热键服务状态不可用", "系統快捷鍵：系統熱鍵服務狀態不可用"],
    ["Launch：无法清理方案恢复日志：未找到 Steam 客户端", "Launch：無法清理方案恢復日誌：未找到 Steam 客戶端"],
    // A frontend prefix followed by a native error.
    ["启动失败: 未找到 Steam 客户端", "啟動失敗: 未找到 Steam 客戶端"],
    ["复位窗口失败: 主窗口不存在", "復位視窗失敗: 主視窗不存在"],
    // The prefix may already be localized by its component.
    ["開啟統計介面失敗: 主窗口不存在", "開啟統計介面失敗: 主視窗不存在"],
    // Strings after a '"' char literal used to be missing from the catalog.
    ["请选择 Steam 安装目录或其中的 steam.exe", "請選擇 Steam 安裝目錄或其中的 steam.exe"],
    // Processor diagnostics are not part of the Hub catalog.
    ["Mod 加工失败：左侧拾取按钮需要 PartyPanel 玩家列表", "Mod 加工失敗：左側拾取按鈕需要 PartyPanel 玩家列表"],
  ])("converts every layer of %s", (source, expected) => expect(tw(source)).toBe(expected));

  it("keeps account names, quoted names and paths literal", () => {
    expect(tw("龙战士：主窗口不存在；小号：主窗口不存在")).toBe("龙战士：主視窗不存在；小号：主視窗不存在");
    expect(tw("启动方案“简体方案”已保存")).toBe("啟動方案“简体方案”已儲存");
    expect(tw("启动方案失败: 无法读取 D:\\用户资料\\简体 目录\\设置.json：拒绝访问"))
      .toBe("啟動方案失敗: 無法讀取 D:\\用户资料\\简体 目录\\设置.json：拒絕訪問");
    expect(tw("龙战士")).toBe("龙战士");
  });

  it("leaves Simplified Chinese and unknown English text unchanged", () => {
    const source = "自动跟房：主窗口不存在";
    expect(formatToastMessage(source, "zh-CN")).toBe(source);
    expect(tw("network error: connection reset")).toBe("network error: connection reset");
  });
});
