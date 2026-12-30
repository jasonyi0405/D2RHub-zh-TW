import { Download } from "lucide-react";
import { Modal } from "./Modal";
import { Button } from "./Button";
import { showToast } from "./Toast";
import { useUiCopy } from "../../localization/useUiCopy";
import { CURRENT_REVISION } from "../../utils/editionRevision";

interface Props { open: boolean; onClose: () => void; version: string; downloadUrl: string }
export default function UpdateConfirmModal({ open, onClose, version, downloadUrl }: Props) {
  const copy = useUiCopy();
  const openRelease = async () => {
    try {
      const { open: openUrl } = await import("@tauri-apps/plugin-shell");
      await openUrl(downloadUrl);
      onClose();
    } catch (error) {
      console.error("Failed to open the release page:", error);
      showToast("error", "打开外部浏览器失败，请手动访问 GitHub 仓库");
    }
  };
  return <Modal open={open} onClose={onClose} title={copy("软件更新", "Software update")} width="max-w-sm" closeOnBackdropClick
    footer={<>
      <Button variant="secondary" onClick={onClose}>{copy("稍后再说", "Later")}</Button>
      <Button variant="primary" onClick={() => void openRelease()}>{copy("前往下载", "Go to download")}</Button>
    </>}>
    <div className="space-y-3" data-i18n-skip>
      <p className="text-sm font-semibold"><Download size={17} className="inline mr-2" />{copy("繁中修订 {version} 已经推出（目前是 {current}）", "zh-TW revision {version} is out (this is {current})", { version, current: CURRENT_REVISION })}</p>
      <p className="text-xs text-text-muted">{copy(
        "下载页在 GitHub，会用浏览器打开，里面有更新内容和安装程序。下载后先关闭 Hub，再执行安装程序；账号、方案和设置都会保留。",
        "Go to download opens the GitHub page with the release notes and the installer. Close Hub before running the installer. Accounts, schemes, and settings are kept.")}</p>
    </div>
  </Modal>;
}
