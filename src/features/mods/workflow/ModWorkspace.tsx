import { useChineseUiCopy } from "../../../localization/useUiCopy";
import { ModBatchPanel } from "../../settings/panels/ModBatchPanel";
import { Button } from "../../../components/ui/Button";
import { ModCatalogManager } from "../../settings/panels/ModCatalogManager";
import { ModProcessingPanel } from "../../settings/panels/ModProcessingPanel";
import { formatTaskMessage } from "../../../localization/taskMessages";
import type { ModWorkflowController } from "./useModWorkflow";

export function ModWorkspace({ workflow }: { workflow: ModWorkflowController }) {
  const tw = useChineseUiCopy(workflow.language);
  const { view, draft, actions, en } = workflow;
  if (view === "batch") return <ModBatchPanel workflow={workflow} />;
  if (view === "processing" && draft) return <ModProcessingPanel workflow={workflow} />;
  return <>
    {workflow.resultNotes && <div className="mod-draft-notice" role="status">
      <p><strong data-i18n-skip>{workflow.resultNotes.modName}</strong>{en ? " is ready. Note: " : tw(" 已加工完成。注意：")}
        {workflow.resultNotes.notes.map(note => <span className="mod-result-note" data-i18n-skip key={note}>{formatTaskMessage(note, workflow.language)}</span>)}</p>
      <Button size="sm" variant="ghost" onClick={actions.dismissNotes}>{en ? "Got it" : tw("知道了")}</Button>
    </div>}
    {draft && <div className="mod-draft-notice">
      <p>{en ? "You have an unfinished processing draft." : tw("有一份尚未完成的 Mod 加工草稿。")}</p>
      <Button size="sm" variant="ghost" onClick={actions.resume}>{en ? "Continue editing draft" : tw("继续编辑加工草稿")}</Button>
      <Button size="sm" variant="ghost" disabled={workflow.busy} onClick={actions.discardDraft}>{en ? "Discard draft" : tw("放弃草稿")}</Button>
    </div>}
    <ModCatalogManager catalog={workflow.catalog} accounts={workflow.accounts} language={workflow.language}
      minimalMode={workflow.minimalMode} autoOpenAdd={workflow.openAdd} edition={workflow.libraryEdition}
      onEditionChange={actions.setLibraryEdition} onBatch={actions.openBatch}
      onProcess={async capsule => {
        const edition = capsule.edition === "Steam" ? "Steam" : capsule.edition === "Global" ? "Global" : "CN";
        actions.requestProcessing({ origin: "library", edition,
          source: { name: capsule.name, processed: capsule.processed || capsule.update_required } });
      }}
      onCreate={edition => actions.requestProcessing({ origin: "library", edition })} />
  </>;
}
