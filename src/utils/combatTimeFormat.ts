import { uiCopy, type UiLanguage } from "../localization/locale";

export function formatCombatTime(milliseconds: number, format = "seconds", language: UiLanguage | boolean = false) {
  const locale = typeof language === "boolean" ? (language ? "en-US" : "zh-CN") : language;
  const seconds = Math.max(0, milliseconds) / 1000;
  const whole = Math.floor(seconds);
  const pad = (value: number) => String(value).padStart(2, "0");
  if (format === "hours") {
    return { value: `${Math.floor(whole / 3600)}:${pad(Math.floor(whole / 60) % 60)}:${pad(whole % 60)}`, unit: uiCopy("时:分:秒", "H:M:S", locale) };
  }
  if (format === "minutes") {
    return { value: `${pad(Math.floor(whole / 60))}:${pad(whole % 60)}`, unit: uiCopy("分:秒", "M:S", locale) };
  }
  return { value: seconds.toFixed(1), unit: uiCopy("秒", "SEC", locale) };
}
