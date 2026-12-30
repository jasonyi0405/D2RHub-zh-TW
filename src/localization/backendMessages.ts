import { normalizeUiLanguage, uiCopy } from "./locale";

type Message = readonly [string, string];

/** What the bundled processor says about navigation. Its source is a project of its own. */
export const PROCESSOR_MESSAGES: readonly Message[] = [
  ["游戏原版的 {file} 和这个导航包依据的不同，可能是游戏更新了，请等导航包更新", "The game's own {file} is not the one this navigation package was made from. The game may have been updated. Wait for a newer navigation package."],
  ["游戏原版的 {table} 和这个导航包依据的字段不同（{columns}），可能是游戏更新了，请等导航包更新", "The columns of the game's own {table} differ from this navigation package ({columns}). The game may have been updated. Wait for a newer navigation package."],
  ["游戏原版的 {table} 和这个导航包依据的内容不同（{columns}），可能是游戏更新了，请等导航包更新", "The contents of the game's own {table} differ from this navigation package ({columns}). The game may have been updated. Wait for a newer navigation package."],
  ["这个导航包的 {table} 少了游戏原版的 {count} 条数据，可能是游戏更新了，请等导航包更新", "{table} in this navigation package lacks {count} rows of the game's own table. The game may have been updated. Wait for a newer navigation package."],
  ["游戏里找不到原版的 {file}，无法确认导航包能不能用，已停止加工", "The game's own {file} was not found, so the navigation package could not be checked. Processing stopped."],
  ["读不到游戏原版的 {file}，无法确认导航包能不能用，已停止加工：{error}", "The game's own {file} could not be read, so the navigation package could not be checked. Processing stopped: {error}"],
  ["游戏原版没有场景文件 {file}，这个导航包可能不适合目前的游戏，已停止加工", "The game has no scene file {file}. This navigation package may not fit the installed game. Processing stopped."],
  ["导航包替换了还没有核对过的游戏文件 {file}，已停止加工", "The navigation package replaces {file}, a game file that has not been checked yet. Processing stopped."],
  ["读取导航包的 {file} 失败：{error}", "Could not read {file} of the navigation package: {error}"],
  ["看不懂数据表 {table} 的编码，已停止加工", "The text encoding of the table {table} is not known. Processing stopped."],
  ["场景文件 {file} 的内容不是有效的 JSON，已停止加工", "The scene file {file} is not valid JSON. Processing stopped."],
  ["看不懂导航包的场景文件 {file}，已停止加工", "The scene file {file} of the navigation package has an unknown layout. Processing stopped."],
  ["看不懂 Mod 的场景文件 {file}，已停止加工", "The scene file {file} of the Mod has an unknown layout. Processing stopped."],
  ["无法识别当前游戏数据版本，已停止加入导航", "The version of the installed game could not be read. Navigation was not added."],
  ["导航加工需要游戏原版数据", "Adding navigation needs the installed game's own data"],
  ["原 Mod 清空的场景维持清空，只加入导航：{files}", "Scenes that the source Mod empties stay empty, with only the navigation added: {files}"],
  ["导航包的场景文件里还有没加进去的导航内容，导航可能不完整：{files}", "These scene files of the navigation package hold navigation that was not added, so it may be incomplete: {files}"],
  ["小地图单位图标已换回原版", "The unit icons on the minimap were set back to the game's own"],
  ["资源目录含链接", "The folder contains a link"],
  ["缺少导航模式", "The navigation mode is missing"],
  ["导航资源或模式无效", "The navigation package or its mode is not valid"],
  ["清理小地图资源失败 {file}: {error}", "Could not remove the minimap file {file}: {error}"],
  ["读取小地图界面失败 {file}: {error}", "Could not read the minimap layout {file}: {error}"],
  ["解析导航界面失败 {file}: {error}", "Could not read the navigation layout {file}: {error}"],
];

/**
 * English for errors raised by the native side and the bundled processor in this edition.
 * `{name}` marks data that is copied as is. Taiwan copy is derived from the Chinese template.
 */
export const BACKEND_MESSAGES: readonly Message[] = [
  ...PROCESSOR_MESSAGES,
  ["请从原始 Mod 重做以更新旧版导航", "Rebuild from the original Mod to update the older navigation"],
  ["本地导航高于可用资源版本，已阻止降级，请联网刷新后重试", "The installed navigation is newer than the available package. Downgrade blocked. Go online, refresh, and try again."],
  ["加工报告中的导航版本与所下载的资源不一致", "The processor report does not match the downloaded navigation package"],
  ["导航版本或模式无效", "The navigation version or mode is not valid"],
  ["更换 D2RNav 来源或内容需要使用原始 Mod 重做", "Rebuild from the original Mod to change the D2RNav source or its contents"],
  ["请选择 D2RNavBuilder 导出的文件夹", "Choose a folder exported with D2RNavBuilder"],
  ["找不到 D2RNav 文件夹：{folder}", "The D2RNav folder was not found: {folder}"],
  ["找不到这个 Mod 原本使用的 D2RNav 文件夹，请重新选择", "The D2RNav folder this Mod was made from is not known. Choose it again."],
  ["这个文件夹里没有 D2RNav.mpq，请选择 D2RNavBuilder 导出的文件夹", "This folder has no D2RNav.mpq. Choose a folder exported with D2RNavBuilder."],
  ["D2RNav 文件夹含有链接 {file}，不能使用", "The D2RNav folder contains a link, {file}, and cannot be used"],
  ["D2RNav 文件夹含有不支持的文件 {file}", "The D2RNav folder contains an unsupported file: {file}"],
  ["D2RNav 文件夹的文件太多或太大，不像 D2RNavBuilder 导出的结果", "The D2RNav folder has too many or too large files to be an export of D2RNavBuilder"],
  ["D2RNav 文件夹缺少着色器 {file}", "The D2RNav folder lacks the shader {file}"],
  ["D2RNav 文件夹缺少叠加层文件 {file}", "The D2RNav folder lacks the overlay file {file}"],
  ["读取 D2RNav 文件夹失败：{error}", "Could not read the D2RNav folder: {error}"],
  ["这个 D2RNav 文件夹没有叠加层，只能使用小地图模式", "This D2RNav folder has no overlay, so only the minimap mode fits"],
  ["这个 D2RNav 文件夹带有叠加层，不能使用小地图模式", "This D2RNav folder has an overlay, so the minimap mode does not fit"],
  ["自己的 D2RNav 文件夹内容和上次不同，已使用目前的内容", "Your own D2RNav folder has changed since the last time. Its present contents were used."],
  ["缺少导航着色器 {file}", "The navigation shader {file} is missing"],
  ["缺少导航资源 {file}", "The navigation file {file} is missing"],
  ["导航包目录结构不兼容", "The folders of the navigation package are not as expected"],
  ["导航包包含不支持的资源 {file}", "The navigation package contains an unsupported file: {file}"],
  ["切换导航模式需要使用原始 Mod 重做", "Rebuild from the original Mod to switch the navigation mode"],
  ["这个 Mod 自带修改过的着色器，加入 D2RNav 会盖掉它，所以不能使用", "This Mod ships its own modified shaders. Adding D2RNav would overwrite them, so it is not available"],
  ["TZ 追踪条不可用，请查看日志", "The TZ Bar is not available. See the log."],
  ["TZ 追踪条设置的值无效：{name}", "This TZ Bar setting has an invalid value: {name}"],
  ["保存 TZ 追踪条设置失败：{error}", "Could not save the TZ Bar settings: {error}"],
  ["创建 TZ 追踪条线程失败：{error}", "Could not start the TZ Bar: {error}"],
  ["技能倒计时还没有准备好，请稍后再试", "Skill Timers are not ready yet. Try again in a moment."],
  ["技能倒计时设置的值无效：{name}", "This Skill Timers setting has an invalid value: {name}"],
  ["保存技能倒计时设置失败：{error}", "Could not save the Skill Timers settings: {error}"],
  ["创建技能倒计时线程失败：{error}", "Could not start Skill Timers: {error}"],
  ["找不到这个配置，请重试", "This profile was not found. Try again."],
  ["这个账号没有勾选这个配置", "This profile is not selected for this account"],
  ["API Token 太长", "The API Token is too long"],
  ["加密 API Token 失败：{error}", "Could not encrypt the API Token: {error}"],
  ["电脑上没有能用的语音", "This computer has no voice for this language"],
  ["检查更新失败：连不上 GitHub，请稍后再试（{error}）", "Update check failed: GitHub could not be reached. Try again later. ({error})"],
  ["检查更新失败：GitHub 暂时限制了查询次数，请一小时后再试", "Update check failed: GitHub is limiting requests for now. Try again in an hour."],
  ["检查更新失败：看不懂 GitHub 返回的发布信息", "Update check failed: the release information from GitHub was not understood."],
  ["这个更新已经有变化，请重新检查更新", "This update has changed. Check for updates again."],
  ["还有后台任务在进行，请等它结束后再安装更新", "A background task is still running. Install the update after it finishes."],
  ["找不到已下载的安装程序，请重新下载：{error}", "The downloaded installer was not found. Download it again. ({error})"],
  ["连接下载源超时", "Connecting to the download source timed out."],
  ["下载长时间无进度", "The download stopped making progress."],
  ["下载文件大于清单声明", "The downloaded file is larger than declared."],
  ["下载文件大小或 SHA-256 校验失败", "The size or SHA-256 of the downloaded file does not match."],
  ["可用下载源均失败，请重试。{errors}", "The download failed. Try again. {errors}"],
  ["安装程序缺少有效的 Windows 版本信息", "The installer has no valid Windows version information."],
  ["无法读取安装程序的实际版本", "The version of the installer could not be read."],
  ["安装程序的版本信息损坏", "The version information of the installer is damaged."],
  ["安装程序内的版本和发布信息不一致，已停止安装", "The version inside the installer differs from the release. Nothing was installed."],
  ["下载完成，点击安装", "Download complete; ready to install"],
  ["已解除 {count} 个已运行游戏的单实例限制", "Lifted the single-instance limit of {count} running game(s)"],
  ["无法解除已运行游戏 (PID: {pid}) 的单实例限制；如果新游戏打不开，请先关闭它", "Could not lift the single-instance limit of the running game (PID: {pid}). If the new game does not open, close that one first."],
  ["Steam 的启动选项 {options} 与 Hub 不同，游戏会以 Steam 的为准；请在 Steam 的游戏属性中清空启动选项", "The Steam launch options {options} differ from Hub's, and the game follows Steam's. Clear the launch options in the game's properties in Steam."],
  ["小地图模式仍有冲突资源 {file}，请检查加工器", "Minimap mode still contains the conflicting file {file}. Check the processor."],
];

const NAME = /\{(\w+)\}/g;
const compiled = BACKEND_MESSAGES.map(([chinese, english]) => {
  const names = [...chinese.matchAll(NAME)].map(match => match[1]);
  const source = chinese.split(NAME).map((part, index) => index % 2 ? "([\\s\\S]+?)" : part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("");
  return { chinese, english, names, pattern: new RegExp(`^${source}$`) };
});

/** Returns null when the message is not one of ours; the caller keeps its own handling. */
export function formatBackendMessage(message: string, language?: string | null): string | null {
  const locale = normalizeUiLanguage(language);
  if (locale === "zh-CN") return null;
  for (const { chinese, english, names, pattern } of compiled) {
    const match = pattern.exec(message.trim());
    if (match) return uiCopy(chinese, english, locale, Object.fromEntries(names.map((name, index) => [name, match[index + 1]])));
  }
  return null;
}
