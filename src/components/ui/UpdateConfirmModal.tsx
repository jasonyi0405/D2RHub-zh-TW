import { useEffect, useState } from "react";
import { Download } from "lucide-react";
import { Modal } from "./Modal";
import { Button } from "./Button";
import { ProgressBar } from "./ProgressBar";
import { showToast } from "./Toast";
import { invokeCommand } from "../../platform/tauri";
import { taskGateway } from "../../features/tasks/gateway";
import { subscribeBeforeReadingTasks } from "../../features/tasks/taskSync";
import type { TaskSnapshot } from "../../features/tasks/types";
import { formatTaskMessage } from "../../localization/taskMessages";
import { useUiCopy } from "../../localization/useUiCopy";
import { useGlobalConfig } from "../../store/globalConfig";
import { CURRENT_REVISION } from "../../utils/editionRevision";

interface Props { open: boolean; onClose: () => void; version: string; downloadUrl: string }
export default function UpdateConfirmModal({ open, onClose, version, downloadUrl }: Props) {
  const copy = useUiCopy();
  const language = useGlobalConfig(state => state.config?.app_language);
  const [busy, setBusy] = useState(false);
  const [downloaded, setDownloaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [task, setTask] = useState<TaskSnapshot | null>(null);

  useEffect(() => { setDownloaded(false); setError(null); setTask(null); }, [version]);
  // The download keeps running while this window is closed, so its state comes from the task.
  useEffect(() => {
    if (!open) return;
    let live = true;
    let stop: (() => void) | undefined;
    void subscribeBeforeReadingTasks(taskGateway, tasks => {
      if (!live) return;
      const latest = [...tasks.values()]
        .filter(item => item.kind === "software-update-download" && item.subject === version)
        .sort((a, b) => b.task_id - a.task_id)[0];
      if (!latest) return;
      setTask(latest);
      if (latest.state === "succeeded") setDownloaded(true);
    }).then(unsubscribe => { if (live) stop = unsubscribe; else unsubscribe(); })
      .catch(reason => { if (live) setError(String(reason)); });
    return () => { live = false; stop?.(); };
  }, [open, version]);

  const downloading = task?.state === "running" ? task : null;
  const running = busy || downloading !== null;

  const download = async () => {
    setBusy(true); setError(null);
    try {
      await invokeCommand("download_software_update", { version });
      setDownloaded(true);
    } catch (reason) {
      if (String(reason) !== "下载已取消") setError(String(reason));
    } finally { setBusy(false); }
  };
  const install = async () => {
    setBusy(true); setError(null);
    try {
      await invokeCommand("launch_downloaded_update", { version });
    } catch (reason) {
      // Downloading again only re-checks the file when it is still intact.
      setError(String(reason)); setDownloaded(false);
    } finally { setBusy(false); }
  };
  const openRelease = async () => {
    try {
      const { open: openUrl } = await import("@tauri-apps/plugin-shell");
      await openUrl(downloadUrl);
    } catch (reason) {
      console.error("Failed to open the release page:", reason);
      showToast("error", "打开外部浏览器失败，请手动访问 GitHub 仓库");
    }
  };

  return <Modal open={open} onClose={onClose} title={copy("软件更新", "Software update")} width="max-w-sm" closeOnBackdropClick
    footer={<>
      <Button variant="secondary" onClick={onClose}>{running ? copy("在后台下载", "Keep downloading") : copy("稍后再说", "Later")}</Button>
      {downloading
        ? <Button disabled={downloading.cancel_requested} onClick={() => void taskGateway.cancel(downloading.task_id).catch(reason => setError(String(reason)))}>{copy("取消下载", "Cancel download")}</Button>
        : <Button variant="primary" disabled={running} onClick={() => void (downloaded ? install() : download())}>{downloaded ? copy("安装更新", "Install update") : copy("下载更新", "Download update")}</Button>}
    </>}>
    <div className="space-y-3" data-i18n-skip>
      <p className="text-sm font-semibold"><Download size={17} className="inline mr-2" />{copy("繁中修订 {version} 已经推出（目前是 {current}）", "zh-TW revision {version} is out (this is {current})", { version, current: CURRENT_REVISION })}</p>
      <p className="text-xs text-text-muted">{downloaded
        ? copy("下载完成，核对无误。安装时会关闭 Hub 并打开安装程序，请按画面完成安装；账号、方案和设置都会保留。",
          "Downloaded and verified. Installing closes Hub and opens the installer; follow its steps. Accounts, schemes, and settings are kept.")
        : copy("安装程序从 GitHub 下载，大小和 SHA-256 核对无误后才能安装；账号、方案和设置都会保留。",
          "The installer is downloaded from GitHub and can be installed only after its size and SHA-256 check out. Accounts, schemes, and settings are kept.")}</p>
      {running && !downloaded && <div className="software-update-progress" role="status" aria-live="polite">
        <div><span>{downloading ? formatTaskMessage(downloading.message, language) : copy("正在准备下载…", "Preparing to download…")}</span>
          {downloading && <span>{downloading.progress}%</span>}</div>
        <ProgressBar value={downloading?.progress} label={copy("更新下载进度", "Update download progress")} />
      </div>}
      {error && <p role="alert" className="text-xs text-error break-words">{formatTaskMessage(error, language)}</p>}
      <button type="button" className="text-xs text-accent hover:underline" onClick={() => void openRelease()}>{copy("查看更新内容", "View release notes")}</button>
    </div>
  </Modal>;
}
