import { useChineseUiCopy } from "../../../localization/useUiCopy";
import { useId, useState } from "react";
import { ChevronDown, Layers, PackageOpen, SlidersHorizontal, RotateCcw, Trash2 } from "lucide-react";
import { Button } from "../../../components/ui/Button";
import { Toggle } from "../../../components/ui/Toggle";
import { HubModSettings } from "./HubModSettings";
import type { AccountMeta, ModCapsule } from "../../../store/types";
import { isOwnNavigation } from "../../mods/featureContract";
import { capsuleBaseModLabel, capsuleFeatureLabels } from "../../modCapsules/model";

interface Props {
  capsule: ModCapsule;
  accounts: AccountMeta[];
  en: boolean;
  language?: string | null;
  minimalMode: boolean;
  busy: boolean;
  onUpdate: (arguments_: string) => Promise<boolean>;
  onDelete: () => void;
  onProcess: () => void;
  onUnpack: () => void;
  unpacking: boolean;
  onToggleDeathExit: (enabled: boolean) => void;
}

/** A library entry owns its disclosure and edit draft, never the shared catalog. */
export function ModCatalogEntry({ capsule, accounts, en, language, minimalMode, busy, onUpdate, onDelete, onProcess, onUnpack, unpacking, onToggleDeathExit }: Props) {
  const tw = useChineseUiCopy(language);
  const [expanded, setExpanded] = useState(false);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(capsule.launch_arguments);
  const featureLabels = capsuleFeatureLabels(capsule, en, minimalMode, language);
  const navUpdate = capsule.nav_version && !isOwnNavigation(capsule.nav_version) && capsule.nav_latest && capsule.nav_version !== capsule.nav_latest
    && capsule.nav_latest.localeCompare(capsule.nav_version, "en", { numeric: true }) > 0;
  const assignedNames = capsule.assigned_account_ids
    .map(id => accounts.find(account => account.id === id)?.display_name || id)
    .join(en ? ", " : "、");
  const detailsId = useId();
  const scanned = capsule.origin === "scanned";
  const EntryIcon = !scanned ? SlidersHorizontal : capsule.processed ? Layers : PackageOpen;
  const supportsDeathExit = scanned && capsule.feature_groups.includes("auto_exit_on_death");
  const save = async () => {
    if (draft.trim() && !busy && await onUpdate(draft.trim())) setEditing(false);
  };

  return <article data-i18n-skip-attrs className="mod-library-entry" data-expanded={expanded || undefined} aria-label={capsule.name}>
    <div className="mod-library-entry-summary">
      <EntryIcon size={18} aria-hidden="true" />
      <div className="mod-library-entry-copy">
        <h3 data-i18n-skip>{capsule.name}</h3>
        <p>{scanned ? (capsule.requires_unpack ? (en ? "MPQ archive" : tw("MPQ 压缩包")) : (capsule.processed ? (en ? "Processed Mod" : tw("加工成品")) : (en ? "Source Mod" : tw("源 Mod")))) : (en ? "Custom launch preset" : tw("自定义启动预设"))}
          {capsule.processed && ` · ${en ? "Source" : tw("来源")}：${capsuleBaseModLabel(capsule, en, language)}`}</p>
        {featureLabels.length > 0 && <p className="mod-library-feature-list">{featureLabels.join(" · ")}</p>}
        <small>{assignedNames ? `${en ? "Used by" : tw("使用账号")}：${assignedNames}` : (en ? "No accounts assigned" : tw("尚未分配给账号"))}</small>
        {capsule.issue && <p className="mod-catalog-error" role="status">{capsule.issue}</p>}
        {capsule.update_required && <small className="mod-library-update">{navUpdate ? `D2RNav ${capsule.nav_version} → ${capsule.nav_latest}` : en ? "Feature update available" : tw("功能需要更新")}</small>}
      </div>
      <div className="mod-entry-actions">{capsule.update_required && <Button size="sm" disabled={busy} onClick={onProcess}>{en ? "Update" : tw("更新")}</Button>}
      <Button size="sm" variant="ghost" aria-expanded={expanded} aria-controls={detailsId}
        aria-label={`${en ? "Configure" : tw("设置")} ${capsule.name}`}
        onClick={() => setExpanded(value => !value)}>
        {en ? "Configure" : tw("设置")}<ChevronDown size={13} className={expanded ? "is-expanded" : undefined} />
      </Button></div>
    </div>
    {expanded && <div id={detailsId} className="mod-library-entry-details">
      {scanned && !capsule.requires_unpack && (capsule.lightweight_profile || ["LiteHub", "BoHub", "NullHub"].includes(capsule.name) || ["LiteHub", "BoHub", "NullHub"].includes(capsule.source_mod_name ?? "")) &&
        <HubModSettings key={`${capsule.edition}:${capsule.name}`} edition={capsule.edition} modName={capsule.name} en={en} disabled={busy} />}
      {supportsDeathExit && <div className="mod-catalog-feature-control">
        <span><b>{en ? "Auto-exit on death" : tw("死亡自动退房")}</b>
          <small id={`${detailsId}-death`}>{en ? "Close this Mod's game before changing; applies on the next launch." : tw("关闭使用此 Mod 的游戏后可修改，下次启动生效。")}</small></span>
        <Toggle checked={capsule.auto_exit_on_death_enabled === true} disabled={busy}
          ariaLabel={`${capsule.name} ${en ? "Auto-exit on death" : tw("死亡自动退房")}`} descriptionId={`${detailsId}-death`}
          onChange={onToggleDeathExit} />
      </div>}
      <div className="mod-library-arguments-heading">
        <label htmlFor={`${detailsId}-args`}>{en ? "Shared launch arguments" : tw("共享启动参数")}</label>
        {!editing && <Button size="sm" variant="ghost" disabled={busy} onClick={() => { setDraft(capsule.launch_arguments); setEditing(true); }}>{en ? "Edit" : tw("编辑")}</Button>}
      </div>
      {editing ? <div className="mod-library-argument-editor">
        <input id={`${detailsId}-args`} className="settings-input" autoFocus value={draft} disabled={busy}
          onChange={event => setDraft(event.target.value)} onKeyDown={event => {
            if (event.key === "Escape") { event.stopPropagation(); setEditing(false); }
            if (event.key === "Enter" && !event.nativeEvent.isComposing) void save();
          }} />
        <Button size="sm" variant="primary" disabled={busy || !draft.trim()} onClick={() => void save()}>{en ? "Save" : tw("保存")}</Button>
        <Button size="sm" variant="ghost" disabled={busy} onClick={() => setEditing(false)}>{en ? "Cancel" : tw("取消")}</Button>
      </div> : <code data-i18n-skip className="mod-library-arguments">{capsule.launch_arguments}</code>}
      <p>{en ? "Changes apply to accounts and launch groups that reference this preset." : tw("修改会同步到引用此预设的账号与启动方案。")}</p>
      {scanned && capsule.requires_unpack && <p>{en
        ? "Unpack first to process this Mod. The original MPQ is kept in the adjacent back folder; the Mod name stays the same."
        : tw("先解压，再加工。原 MPQ 会保存在同目录 back 文件夹中，Mod 名称不变。")}</p>}
      <div className="mod-library-entry-actions">
        {scanned && capsule.requires_unpack && <Button size="sm" variant="secondary" disabled={busy} onClick={onUnpack}>
          {unpacking ? (en ? "Unpacking…" : tw("正在解压…")) : (en ? "Unpack" : tw("解压"))}
        </Button>}
        {scanned && !capsule.requires_unpack && (capsule.source_eligible || capsule.update_required || capsule.processed) &&
          <Button size="sm" variant="secondary" disabled={busy} onClick={onProcess}>{en ? "Add game features" : tw("加工功能")}</Button>}
        {scanned && capsule.default_launch_arguments && capsule.launch_arguments !== capsule.default_launch_arguments &&
          <Button size="sm" variant="ghost" disabled={busy} onClick={() => void onUpdate(capsule.default_launch_arguments!)}><RotateCcw size={12} />{en ? "Restore arguments" : tw("恢复默认参数")}</Button>}
        {capsule.deletable && <Button size="sm" variant="ghost" disabled={busy} onClick={onDelete}>
          <Trash2 size={12} />{scanned ? (en ? "Delete Mod…" : tw("删除 Mod…")) : (en ? "Delete preset…" : tw("删除预设…"))}
        </Button>}
      </div>
    </div>}
  </article>;
}
