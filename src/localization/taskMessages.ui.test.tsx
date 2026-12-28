import { expect, it } from "vitest";
import { formatTaskMessage } from "./taskMessages";

it.each([
  ["正在检查游戏与 Mod…", "正在檢查遊戲與 Mod…"],
  ["正在读取游戏资源…", "正在讀取遊戲資源…"],
  ["正在复制现有 Mod，原文件不会被修改…", "正在複製現有 Mod，原檔案不會被修改…"],
  ["正在创建纯净识别 Mod…", "正在建立純淨辨識 Mod…"],
  ["正在安装所选界面功能…", "正在安裝所選介面功能…"],
  ["正在准备 JCY 背包与仓库资源…", "正在準備 JCY 背包與倉庫資源…"],
  ["正在解压 MPQ", "正在解壓 MPQ"],
  ["正在生成识别清单并自检…", "正在產生辨識清單並自檢…"],
  ["Mod 已准备完成", "Mod 已準備完成"],
])("localizes the pinned processor event %s", (raw, expected) => {
  expect(formatTaskMessage(raw, "zh-TW")).toBe(expected);
  expect(formatTaskMessage(raw, "zh-CN")).toBe(raw);
});

it("preserves download measurement and the original diagnostic when localizing the JCY step", () => {
  const diagnostic = "D:\\用户资料\\简体目录\\自定义（{done}）.zip";
  expect(formatTaskMessage("正在从 GitHub 下载：03 / 15 MB", "zh-TW")).toBe("正在從 GitHub 下載：03 / 15 MB");
  expect(formatTaskMessage("正在从 GitHub 下载：03 / 15 MB", "en-US")).toBe("Downloading from GitHub: 03 / 15 MB");
  expect(formatTaskMessage("Gitee 下载失败，正在切换 GitHub", "zh-TW")).toBe("Gitee 下載失敗，正在切換 GitHub");
  expect(formatTaskMessage(`资源已安装，原目录备份位于 ${diagnostic}`, "zh-TW"))
    .toBe(`資源已安裝，原目錄備份位於 ${diagnostic}`);
  expect(formatTaskMessage(`资源已安装，原目录备份位于 ${diagnostic}`, "en-US"))
    .toBe(`Resources installed. The original folder was backed up to ${diagnostic}`);
  expect(formatTaskMessage(`准备 JCY 背包与仓库资源失败：${diagnostic}`, "zh-TW"))
    .toBe(`準備 JCY 背包與倉庫資源失敗：${diagnostic}`);
});

it("formats live counters and retains raw unknown diagnostics through repeated three-language switching", () => {
  const raw = "正在加工声纹资源（0003/1700）…";
  const privateDiagnostic = "D:\\用户资料\\简体目录\\自定义.txt：未知加工信息 {done}";
  for (let round = 0; round < 3; round++) {
    expect(formatTaskMessage(raw, "zh-TW")).toBe("正在加工聲紋資源（0003/1700）…");
    expect(formatTaskMessage(raw, "en-US")).toBe("Processing audio resources (0003/1700)…");
    expect(formatTaskMessage(raw, "zh-CN")).toBe(raw);
    expect(formatTaskMessage(privateDiagnostic, "zh-TW")).toBe(privateDiagnostic);
  }
});

it("localizes the CASC error label while retaining the original path and diagnostic", () => {
  const diagnostic = "D:\\测试\\资料 {detail}: CascLib reported error 0xb (CascOpenStorage)";
  const raw = `打开 D2R CASC 失败 ${diagnostic}`;
  expect(formatTaskMessage(raw, "zh-TW")).toBe(`無法開啟 D2R CASC：${diagnostic}`);
  expect(formatTaskMessage(raw, "en-US")).toBe(`Could not open D2R CASC: ${diagnostic}`);
  expect(formatTaskMessage(raw, "zh-CN")).toBe(raw);
});
