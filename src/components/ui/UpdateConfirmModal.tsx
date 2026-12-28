import { Download } from "lucide-react";
import { Modal } from "./Modal";
import { Button } from "./Button";
import { useUiCopy } from "../../localization/useUiCopy";

interface Props { open: boolean; onClose: () => void; version: string; downloadUrl?: string }
export default function UpdateConfirmModal({ open, onClose, version }: Props) {
  const copy = useUiCopy();
  return <Modal open={open} onClose={onClose} title={copy("软件更新", "Software update")} width="max-w-sm" closeOnBackdropClick
    footer={<Button variant="primary" onClick={onClose}>{copy("我知道了", "Got it")}</Button>}>
    <div className="space-y-3" data-i18n-skip>
      <p className="text-sm font-semibold"><Download size={17} className="inline mr-2" />{copy("发现新版本 v{version}", "New version v{version}", { version: version.replace(/^v/, "") })}</p>
      <p className="text-xs text-text-muted">{copy(
        "此版本包含繁体中文与双击 Esc 返回大厅修订。请重新执行本机繁中整合建置流程，取得新版安装包；直接安装官方版本会覆盖这些修改。",
        "This build includes Traditional Chinese and Double Esc to lobby changes. Run the local integration/build workflow again for updates; installing the official build would replace these changes.")}</p>
      <p className="text-xs text-text-muted">{copy("官方版本提示与 Mod 资源检查仍然保留。", "Official version notices and Mod resource checks remain available.")}</p>
    </div>
  </Modal>;
}
