import { useChineseUiCopy } from "../../../localization/useUiCopy";
import { navigationBlockedReason, navigationModeLabel, navigationModes, type NavMode } from "../../mods/featureContract";
import { ModFeatureChoice } from "./ModFeatureChoice";

export function NavigationChoice({ en, language, available, blocked = false, disabled, mode, onChange }: {
  en: boolean; language?: string | null; available: boolean; blocked?: boolean; disabled: boolean; mode?: NavMode; onChange: (mode: NavMode) => void;
}) {
  const tw = useChineseUiCopy(language);
  const enabled = !blocked && !!mode && mode !== "Off";
  return <div className="mod-feature-with-options">
    <ModFeatureChoice title={en ? "D2RNav navigation and monster markers" : tw("D2RNav 导航与怪物标记")}
      detail={blocked ? navigationBlockedReason(en, language) : !available ? (en ? "Requires a newer processor." : tw("需使用支持导航的加工器。"))
        : en ? "Downloads the Chinese preset on demand and replaces conflicting shaders."
          : tw("按需下载简中预设，覆盖同路径着色器。更新或切换模式会从原始 Mod 重做。")}
      checked={enabled} disabled={disabled || blocked || !available}
      onChange={checked => onChange(checked ? "Full" : "Off")} />
    {enabled && <div className="mod-feature-options">
      <label>{en ? "Navigation mode" : tw("导航模式")}
        <select className="settings-input" value={mode} disabled={disabled || !available} onChange={event => onChange(event.target.value as NavMode)}>
          {navigationModes.map(value => <option key={value} value={value}>{navigationModeLabel(value, en, language)}</option>)}
        </select>
      </label>
    </div>}
  </div>;
}
