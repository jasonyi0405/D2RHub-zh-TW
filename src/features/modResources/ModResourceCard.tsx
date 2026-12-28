import { useChineseUiCopy } from "../../localization/useUiCopy";
import { useGlobalConfig } from "../../store/globalConfig";
import { formatTaskMessage } from "../../localization/taskMessages";
import { useEffect, useRef } from "react";
import { Download, ExternalLink, FolderOpen, MemoryStick } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { ProgressBar } from "../../components/ui/ProgressBar";
import { LIGHTWEIGHT_PROFILES } from "../modCapsules/lightweightModel";
import { resourceInstallLocation, resourceStatusMessage } from "./model";
import type { ModResourceAsset, ModResourceState } from "./types";
import type { ModResourcesController } from "./useModResources";

const MEMORY_REFERENCE: Record<string, number> = { NullHub: 300, BoHub: 500, LiteHub: 800 };

interface Props {
  asset: ModResourceAsset;
  state: ModResourceState;
  controller: ModResourcesController;
  installed: boolean;
  en: boolean;
}

export function ModResourceCard({ asset, state, controller, installed, en }: Props) {
  const tw = useChineseUiCopy();
  const local = state.mods?.find(mod => mod.id === asset.id);
  const task = controller.taskByAsset.get(asset.id);
  const active = controller.activeAsset === asset.id || task?.state === "running";
  const feedback = controller.feedback?.assetId === asset.id ? controller.feedback : null;
  const installationCancelled = task?.state === "cancelled" && feedback?.installAfterTaskId !== undefined
    && task.task_id > feedback.installAfterTaskId;
  const profile = LIGHTWEIGHT_PROFILES.find(value => value.name === asset.id);
  const location = resourceInstallLocation(asset, state);
  const incompatible = state.game_data_version !== asset.game_data_version;
  const current = !!local?.installed_version && !local.update_available;
  const hasLocal = local ? local.reason_code !== "not_installed" && (!!local.installed_version || local.reason_code === "replace_available") : installed;
  const blocked = controller.busy || (!location);
  const language = useGlobalConfig(state => state.config?.app_language);
  const status = resourceStatusMessage(local, en ? "en-US" : language);
  const taskMessage = task ? formatTaskMessage(task.message, en ? "en-US" : language) : "";
  const progress = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (active) progress.current?.scrollIntoView?.({ block: "nearest", behavior: "smooth" });
  }, [active]);

  const actionLabel = active ? (en ? "Working…" : tw("正在处理…"))
    : current ? (en ? "Reinstall & replace" : tw("重新下载并覆盖"))
    : hasLocal && local?.installed_version && local.update_available ? (en ? "Update Mod" : tw("更新 Mod"))
    : hasLocal ? (en ? "Download & replace" : tw("下载并覆盖"))
    : (en ? "Download & install" : tw("下载并安装"));

  return <article className="resource-card" aria-label={asset.id} aria-busy={active}>
    <div className="resource-summary">
    <div className="resource-title">
      <strong>{asset.id}</strong>
      <span>{en ? "Download" : tw("下载")} {(asset.size / 1048576).toFixed(1)} MB</span>
    </div>
    <p>{en ? profile?.enDetail : tw(profile?.detail ?? "")}</p>
    </div>
    <div className="resource-metadata">
    {MEMORY_REFERENCE[asset.id] && <div className="resource-memory" title={en ? "Reference only; actual use varies with the scene and settings." : tw("仅供参考，实际占用随场景和设置变化。")}>
      <MemoryStick size={13} aria-hidden="true" /><span>{en ? "Memory reference" : tw("内存参考")}</span>
      <strong>{en ? "~" : tw("约 ")}{MEMORY_REFERENCE[asset.id]} MB</strong>
    </div>}
    <small>{`${en ? "Game data" : tw("游戏数据版本")} ${asset.game_data_version}`}</small>
    {current && <small>{en ? "Already up to date" : tw("当前已是最新版")}</small>}
    {status && <p className="resource-install-state" data-state={local?.protected ? "attention" : current ? "ready" : "update"}>{status}</p>}
    {incompatible && <p className="resource-note resource-attention">{en
      ? `Current game: ${state.game_data_version ?? "unknown"}. Package data: ${asset.game_data_version}. Installation is available; Hub will try to synchronize the local data version.`
      : tw("当前游戏版本：{0}，成品数据版本：{1}。可以安装，Hub 将尝试自动同步本地数据版本。", { "0": state.game_data_version ?? tw("无法识别"), "1": asset.game_data_version ?? tw("无法识别") })}</p>}
    {!location && <p className="resource-note resource-attention">{en ? "Configure a game directory first" : tw("请先在运行环境中设置游戏目录")}</p>}
    </div>
    <div className="resource-actions">
      <Button size="sm" variant="secondary" disabled={!!blocked} onClick={() => void controller.install(asset, false)}>
        <Download size={13} />{actionLabel}
      </Button>
      <Button size="sm" variant="ghost" disabled={!location} onClick={() => void controller.openFolder(asset)}><FolderOpen size={12} />{en ? "Open folder" : tw("打开目录")}</Button>
    </div>
    <details className="resource-details">
      <summary>{en ? "Manual download" : tw("手动下载")}</summary>
      <div className="resource-actions">
        <Button size="sm" variant="ghost" disabled={!!blocked} onClick={() => void controller.install(asset, true)}>{en ? "Import downloaded file" : tw("导入已下载文件")}</Button>
        <Button size="sm" variant="ghost" onClick={() => void controller.openExternal(asset)}><ExternalLink size={12} />{en ? "Browser download" : tw("浏览器下载")}</Button>
      </div>
    </details>
    {active && <div ref={progress} className="resource-progress" role="status" aria-live="polite">
      <div className="resource-progress-heading">
        <span>{task?.state === "running" ? taskMessage : (en ? "Preparing…" : tw("正在准备…"))}</span>
        {task?.state === "running" && <span>{task.progress}%</span>}
      </div>
      <ProgressBar label={en ? `${asset.id} progress` : tw("{0} 进度", { "0": asset.id })} value={task?.state === "running" ? task.progress : undefined} />
      <div className="resource-progress-heading">
        <small>{en ? "You can leave this page; progress stays in Background tasks." : tw("可离开此页面，进度会保留在后台任务中。")}</small>
        {task?.state === "running" && <Button size="sm" variant="ghost" disabled={task.cancel_requested} onClick={() => void controller.cancel(asset, task)}>
          {task.cancel_requested ? (en ? "Cancelling…" : tw("正在取消…")) : (en ? "Cancel" : tw("取消"))}
        </Button>}
      </div>
    </div>}
    {feedback?.error && !installationCancelled && <p className="resource-error" role="alert">{formatTaskMessage(feedback.error, en ? "en-US" : language)}</p>}
    {feedback?.installedPath && <p className="resource-success" role="status">{en ? "Installation complete. Use Open folder to view the files." : tw("安装完成，可通过“打开目录”查看文件。")}{feedback.backupPath && <><br />{en ? "Previous files saved in " : tw("原文件已备份至 ")}<code>{feedback.backupPath}</code></>}</p>}
    {!active && !feedback && task?.state === "failed" && <p className="resource-error" role="alert">{taskMessage}</p>}
    {!active && task?.state === "cancelled" && (!feedback || installationCancelled) && <p className="resource-note" role="status">{en ? "Installation cancelled. You can try again." : tw("安装已取消，可以重新开始。")}</p>}
  </article>;
}
