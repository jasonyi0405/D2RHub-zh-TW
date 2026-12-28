import { useChineseUiCopy } from "../../../localization/useUiCopy";
import { useId } from "react";

/** Shown once, under the first selected module that replaces the pause menu. */
export function KeepSourcePauseOption({ en, enabled, disabled, onChange }: {
  en: boolean;
  enabled: boolean;
  disabled?: boolean;
  onChange: (enabled: boolean) => void;
}) {
  const tw = useChineseUiCopy();
  const descriptionId = useId();
  return <div className="mod-feature-options">
    <label>
      <input type="checkbox" checked={enabled} disabled={disabled} aria-describedby={descriptionId}
        onChange={event => onChange(event.target.checked)} />
      <span>{en ? "Keep the original Mod's pause menu" : tw("保留原 Mod 的暂停菜单")}</span>
    </label>
    <p id={descriptionId}>{en
      ? "Keeps the source Mod's Esc menu buttons, such as Restart game. A single Esc then returns to the game. Turn off to use the native menu."
      : tw("保留源 Mod 的 Esc 菜单按钮，例如重开游戏；单击 Esc 改为返回游戏。关闭则使用游戏原版菜单。")}</p>
  </div>;
}

export function DoubleEscActionOption({ en, startsNextGame, hostile, disabled, onChange }: {
  en: boolean;
  startsNextGame: boolean;
  hostile: boolean;
  disabled?: boolean;
  onChange: (startsNextGame: boolean) => void;
}) {
  const tw = useChineseUiCopy();
  const descriptionId = useId();
  return <div className="mod-feature-options">
    <label>
      <input type="checkbox" checked={startsNextGame && !hostile} disabled={disabled || hostile} aria-describedby={descriptionId}
        onChange={event => onChange(event.target.checked)} />
      <span>{en ? "Start a new game after leaving" : tw("退出后直接开新房")}</span>
    </label>
    <p id={descriptionId}>{hostile
      ? (en ? "Hostile auto-exit always stops in the lobby." : tw("已选敌对自动退房，双击 Esc 固定返回大厅。"))
      : (en ? "Automatically starts the next Hell game with the same character. Turn off to stop in the lobby."
        : tw("退出后用同一角色自动开始下一局地狱；关闭则停在大厅。"))}</p>
  </div>;
}
