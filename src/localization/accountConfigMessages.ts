import { uiCopy } from "./locale";

export function formatKnownAccountConfigError(error: string, language?: string | null): string | null {
  const savedGames = /^配置读取失败: 账号属于(国服|国际服)，画质配置需要先设置该版本的存档目录$/.exec(error);
  if (savedGames) {
    const edition = savedGames[1] === "国服"
      ? uiCopy("国服", "China edition", language)
      : uiCopy("国际服", "Global edition", language);
    return uiCopy(
      "配置读取失败: 账号属于{edition}，画质配置需要先设置该版本的存档目录",
      "Could not read configuration: the account uses the {edition}. Configure its saved games directory first.",
      language,
      { edition },
    );
  }
  const token = /^配置读取失败: 账号 ([\da-f-]{36}) 缺少 Token$/i.exec(error);
  return token
    ? uiCopy("配置读取失败: 账号 {id} 缺少 Token", "Could not read configuration: account {id} is missing a Token", language, { id: token[1] })
    : null;
}

export function formatAccountConfigToast(message: string, language?: string | null): string {
  const prefix = "加载账号游戏配置失败: ";
  if (!message.startsWith(prefix)) return message;
  const detail = formatKnownAccountConfigError(message.slice(prefix.length), language);
  return detail === null ? message : uiCopy(
    "加载账号游戏配置失败: {detail}",
    "Could not load account game settings: {detail}",
    language,
    { detail },
  );
}
