import { normalizeUiLanguage, uiCopy } from "./locale";

/**
 * English for errors raised by the native side and the bundled processor in this edition.
 * `{name}` marks data that is copied as is. Taiwan copy is derived from the Chinese template.
 */
export const BACKEND_MESSAGES: readonly (readonly [string, string])[] = [
  ["D2RNav {version} 适用游戏构建 {package}，当前为 {game}，已取消导航加工", "D2RNav {version} is for game build {package}, but this game is {game}. Navigation was not added."],
  ["请从原始 Mod 重做以更新旧版导航", "Rebuild from the original Mod to update the older navigation"],
  ["本地导航高于可用资源版本，已阻止降级，请联网刷新后重试", "The installed navigation is newer than the available package. Downgrade blocked. Go online, refresh, and try again."],
  ["加工报告中的导航版本与所下载的资源不一致", "The processor report does not match the downloaded navigation package"],
  ["导航版本或模式无效", "The navigation version or mode is not valid"],
  ["切换导航模式需要使用原始 Mod 重做", "Rebuild from the original Mod to switch the navigation mode"],
  ["这个 Mod 自带修改过的着色器，加入 D2RNav 会盖掉它，所以不能使用", "This Mod ships its own modified shaders. Adding D2RNav would overwrite them, so it is not available"],
  ["此版本是个人修改版，不会安装官方安装包覆盖它", "This is a personal modified edition. The official installer will not be run over it."],
  ["TZ 追踪条不可用，请查看日志", "The TZ Bar is not available. See the log."],
  ["TZ 追踪条设置的值无效：{name}", "This TZ Bar setting has an invalid value: {name}"],
  ["保存 TZ 追踪条设置失败：{error}", "Could not save the TZ Bar settings: {error}"],
  ["创建 TZ 追踪条线程失败：{error}", "Could not start the TZ Bar: {error}"],
  ["API Token 太长", "The API Token is too long"],
  ["加密 API Token 失败：{error}", "Could not encrypt the API Token: {error}"],
  ["电脑上没有能用的语音", "This computer has no voice for this language"],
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
