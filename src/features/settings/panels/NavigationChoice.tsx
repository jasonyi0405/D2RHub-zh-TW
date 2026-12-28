import { useId } from "react";
import { Button } from "../../../components/ui/Button";
import { showToast } from "../../../components/ui/Toast";
import { formatTaskMessage } from "../../../localization/taskMessages";
import { useChineseUiCopy } from "../../../localization/useUiCopy";
import { open } from "../../../platform/tauri/dialogs";
import { navigationBlockedReason, navigationFolderProblem, navigationModeLabel, navigationModesOf, type AudioModFeatureSelection, type NavigationFolder, type NavigationSource, type NavMode } from "../../mods/featureContract";
import { ModFeatureChoice } from "./ModFeatureChoice";

type Choice = Pick<AudioModFeatureSelection, "navMode" | "navSource" | "navFolder">;

export function NavigationChoice({ en, language, available, blocked = false, disabled, mode, source = "official", folder, installedVersion, onChange }: {
  en: boolean; language?: string | null; available: boolean; blocked?: boolean; disabled: boolean; mode?: NavMode; source?: NavigationSource;
  folder?: { info: NavigationFolder | null; loading: boolean };
  /** Label of the user's own navigation in the Mod that is being processed. */
  installedVersion?: string | null; onChange: (choice: Choice) => void;
}) {
  const tw = useChineseUiCopy(language);
  const checkId = useId();
  const enabled = !blocked && !!mode && mode !== "Off";
  const locked = disabled || !available;
  const info = folder?.info ?? null;
  const modes = navigationModesOf(source, info);
  const shown = enabled && !modes.includes(mode) ? modes[0] : mode;
  const problem = source === "custom" ? navigationFolderProblem(info, !!folder?.loading, en) : "";
  const sources: [NavigationSource, string][] = [
    ["official", en ? "Official standard package" : tw("官方标准版")],
    ["custom", en ? "My own folder" : tw("自己的文件夹")],
    ...(installedVersion ? [["keep", en ? "Keep what this Mod has" : tw("保留 Mod 里已有的")] as [NavigationSource, string]] : []),
  ];
  const browse = async () => {
    try {
      const chosen = await open({ directory: true, multiple: false, ...(info?.folder ? { defaultPath: info.folder } : {}) });
      if (typeof chosen === "string") onChange({ navSource: "custom", navFolder: chosen });
    } catch (error) { showToast("error", String(error)); }
  };
  return <div className="mod-feature-with-options">
    <ModFeatureChoice title={en ? "D2RNav navigation and monster markers" : tw("D2RNav 导航与怪物标记")}
      detail={blocked ? navigationBlockedReason(en, language) : !available ? (en ? "Requires a newer processor." : tw("需使用支持导航的加工器。"))
        : enabled && source === "custom" ? (en ? "Uses your own export and replaces conflicting shaders. Changing it or the mode rebuilds from the original Mod."
          : tw("使用自己导出的文件，覆盖同路径着色器。更换内容或模式会从原始 Mod 重做。"))
        : en ? "Downloads the Chinese preset on demand and replaces conflicting shaders."
          : tw("按需下载简中预设，覆盖同路径着色器。更新或切换模式会从原始 Mod 重做。")}
      checked={enabled} disabled={disabled || blocked || !available}
      onChange={checked => onChange({ navMode: checked ? "Full" : "Off" })} />
    {enabled && <div className="mod-feature-options nav-options">
      <label>{en ? "D2RNav source" : tw("D2RNav 来源")}
        <select className="settings-input" value={source} disabled={locked} onChange={event => onChange({ navSource: event.target.value as NavigationSource })}>
          {sources.map(([value, label]) => <option key={value} value={value}>{label}</option>)}
        </select>
      </label>
      {source === "custom" && <>
        <div className="nav-folder">
          <span>{en ? "Folder" : tw("文件夹")}</span>
          <input className="settings-input" readOnly data-i18n-skip aria-label={en ? "D2RNav folder" : tw("D2RNav 文件夹")} aria-describedby={checkId}
            value={info?.folder ?? ""} title={info?.folder ?? undefined} />
          <Button size="sm" disabled={locked} onClick={() => void browse()}>{en ? "Browse" : tw("浏览")}</Button>
        </div>
        <p>{en ? "Choose a folder exported with D2RNavBuilder. Processing copies it and leaves your files unchanged."
          : tw("选 D2RNavBuilder 导出的文件夹。加工时会复制一份，不会改到你的文件")}</p>
        <p id={checkId} className="nav-folder-check" role="status" data-i18n-skip data-tone={folder?.loading ? undefined : problem ? "danger" : "success"}>
          {problem ? formatTaskMessage(problem, language) : <>
            {en ? `Usable: ${info?.files} files` : tw("可以使用：{0} 个文件", { "0": info?.files ?? 0 })}
            {!info?.overlay && (en ? ". It has no overlay, so it works on the minimap." : tw("，没有叠加层，固定为小地图模式"))}
            {!!installedVersion && info?.version !== installedVersion && (en ? ". It differs from what this Mod has, so the Mod is rebuilt from its original source."
              : tw("。内容和 Mod 里的不同，会从原始 Mod 重做"))}
          </>}
        </p>
      </>}
      {source !== "keep" && <label>{en ? "Navigation mode" : tw("导航模式")}
        <select className="settings-input" value={shown} disabled={locked || modes.length < 2} onChange={event => onChange({ navMode: event.target.value as NavMode })}>
          {modes.map(value => <option key={value} value={value}>{navigationModeLabel(value, en, language)}</option>)}
        </select>
      </label>}
      {source === "custom" && !!info?.overlay && <p>{en ? "Choose the mode you exported. It is only used as a label." : tw("选导出时用的模式，这里只用来标示")}</p>}
    </div>}
  </div>;
}
