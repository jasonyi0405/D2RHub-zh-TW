import { normalizeUiLanguage, uiCopy } from "./locale";
import { formatBackendMessage } from "./backendMessages";
import { translateLegacyCopy } from "./legacy";

// Fixed messages from the pinned processor and Hub download, MPQ, and install tasks.
const TASK_COPY: Record<string, string> = {
  "请先在运行环境中配置该版本的游戏目录": "Configure this edition’s game directory in Runtime Paths first",
  "准备下载安装程序": "Preparing to download the installer",
  "正在准备资源安装": "Preparing to install resources",
  "正在检查 Mod 加工环境": "Checking Mod processing prerequisites",
  "正在检查 Mod 更新环境": "Checking Mod update prerequisites",
  "正在开始准备…": "Starting preparation…",
  "正在检查游戏与 Mod…": "Checking the game and Mod…",
  "正在读取游戏资源…": "Reading game resources…",
  "正在复制现有 Mod，原文件不会被修改…": "Copying the existing Mod; original files stay unchanged…",
  "正在创建纯净识别 Mod…": "Creating a clean recognition Mod…",
  "声纹版本与参数未变化，正在复用已有声纹…": "Audio version and options match; reusing existing audio…",
  "正在安装所选界面功能…": "Installing the selected interface features…",
  "正在准备 JCY 背包与仓库资源…": "Preparing the JCY inventory and stash resources…",
  "正在准备主城、主界面和计次场景声纹…": "Preparing town, main-menu, and tracked-area audio…",
  "正在准备主城和主界面计时标记…": "Preparing town and main-menu timing markers…",
  "正在准备物品实体并附加掉落声纹…": "Preparing item entities and adding drop audio…",
  "声纹参数与配方未变化，正在直接复用已有声纹…": "Audio options and recipe match; reusing existing audio directly…",
  "正在生成识别清单并自检…": "Generating recognition catalogs and verifying them…",
  "正在生成同名新版 Mod…": "Generating a new version of the same Mod…",
  "正在校验并暂存新版 Mod…": "Verifying and staging the updated Mod…",
  "正在替换同名旧版 Mod…": "Replacing the previous version of the same Mod…",
  "正在完成 Mod…": "Finishing the Mod…",
  "Mod 已准备完成": "Mod is ready",
  "识别 Mod 已准备完成": "Recognition Mod is ready",
  "同名识别 Mod 已更新完成": "Recognition Mod update is complete",
  "下载已取消": "Download cancelled",
  "下载或安装已取消": "Download or installation cancelled",
  "下载完成，正在校验资源": "Download complete; verifying resources",
  "正在校验并安装 Mod": "Verifying and installing the Mod",
  "资源已安装，可在 Mod 管理中使用": "Resources installed and available in Mod Management",
  "正在检查 MPQ 解压环境": "Checking MPQ unpacking prerequisites",
  "正在检查 MPQ": "Inspecting MPQ",
  "正在解压 MPQ": "Unpacking MPQ",
  "正在校验解压资源": "Verifying the unpacked resources",
  "正在备份原 MPQ": "Backing up the original MPQ",
  "正在恢复 MPQ 转换，请稍候": "Recovering MPQ conversion; please wait",
  "解压完成，正在刷新预设": "Unpacking complete; refreshing presets",
  "正在处理 MPQ": "Processing MPQ",
  "MPQ 已解压，可继续加工": "MPQ unpacked and ready for processing",
};

const TASK_STEPS: Record<string, readonly [string, string]> = {
  queued: ["排队", "Queued"],
  preflight: ["启动前检查", "Preflight checks"],
  starting: ["开始准备", "Starting preparation"],
  validate: ["检查游戏与 Mod", "Game and Mod checks"],
  game_data: ["读取游戏资源", "Reading game resources"],
  baseline: ["准备基础 Mod", "Preparing the base Mod"],
  inventory_resource: ["准备背包与仓库资源", "Preparing inventory and stash resources"],
  reuse: ["复用已有声纹", "Reusing audio resources"],
  ui_features: ["安装界面功能", "Installing interface features"],
  areas: ["准备场景声纹", "Preparing area audio"],
  items: ["准备物品声纹", "Preparing item audio"],
  audio: ["加工声纹", "Processing audio"],
  catalogs: ["生成识别清单", "Generating recognition catalogs"],
  staging: ["校验与暂存", "Verifying and staging"],
  switching: ["替换旧版 Mod", "Replacing the previous Mod"],
  working: ["正在处理", "Working"],
  finish: ["完成加工", "Finishing processing"],
  download: ["下载", "Download"],
  verify: ["校验", "Verification"],
  install: ["安装", "Installation"],
  inspect: ["检查 MPQ", "MPQ inspection"],
  extract: ["解压 MPQ", "MPQ unpacking"],
  backup: ["备份原 MPQ", "Backing up the original MPQ"],
  recover: ["恢复 MPQ 转换", "Recovering MPQ conversion"],
  primary: ["主账号", "Primary account"],
  waiting: ["等待跟进", "Waiting for followers"],
  followers: ["小号跟进", "Joining with follower accounts"],
  complete: ["已完成", "Completed"],
  completed: ["已完成", "Completed"],
  failed: ["失败", "Failed"],
  cancelled: ["已取消", "Cancelled"],
};

export function formatTaskStep(step: string, language?: string | null): string {
  if (!Object.prototype.hasOwnProperty.call(TASK_STEPS, step)) return step;
  const [chinese, english] = TASK_STEPS[step];
  return uiCopy(chinese, english, language);
}

/** Display only. Known templates retain raw counters/names/paths; unknown diagnostics stay raw. */
export function formatTaskMessage(message: string, language?: string | null): string {
  const locale = normalizeUiLanguage(language);
  if (locale === "zh-CN") return message;
  const english = Object.prototype.hasOwnProperty.call(TASK_COPY, message) ? TASK_COPY[message] : undefined;
  if (english) return uiCopy(message, english, locale);
  const backend = formatBackendMessage(message, locale);
  if (backend !== null) return backend;
  const audio = /^正在加工声纹资源（(\d+)\/(\d+)）…$/.exec(message);
  if (audio) return uiCopy("正在加工声纹资源（{done}/{total}）…", "Processing audio resources ({done}/{total})…", locale, { done: audio[1], total: audio[2] });
  const download = /^正在从 (GitHub|Gitee) 下载(?:：(\d+) \/ (\d+) MB)?$/.exec(message);
  if (download) {
    const [, source, done, total] = download;
    return done === undefined
      ? uiCopy("正在从 {source} 下载", "Downloading from {source}", locale, { source })
      : uiCopy("正在从 {source} 下载：{done} / {total} MB", "Downloading from {source}: {done} / {total} MB", locale, { source, done, total });
  }
  const mirror = /^(GitHub|Gitee) 下载失败，正在切换 (GitHub|Gitee)$/.exec(message);
  if (mirror) return uiCopy("{from} 下载失败，正在切换 {to}", "{from} download failed; switching to {to}", locale, { from: mirror[1], to: mirror[2] });
  const backedUp = /^资源已安装，原目录备份位于 ([\s\S]+)$/.exec(message);
  if (backedUp) {
    return uiCopy("资源已安装，原目录备份位于 {path}", "Resources installed. The original folder was backed up to {path}", locale, { path: backedUp[1] });
  }
  const inventoryFailure = /^准备 JCY 背包与仓库资源失败：([\s\S]+)$/.exec(message);
  if (inventoryFailure) {
    return uiCopy("准备 JCY 背包与仓库资源失败：{error}", "Failed to prepare JCY inventory and stash resources: {error}", locale, { error: inventoryFailure[1] });
  }
  const cascFailure = /^打开 D2R CASC 失败 ([\s\S]+)$/.exec(message);
  if (cascFailure) {
    return uiCopy("无法打开 D2R CASC：{detail}", "Could not open D2R CASC: {detail}", locale, { detail: cascFailure[1] });
  }
  return translateLegacyCopy(message, locale);
}
