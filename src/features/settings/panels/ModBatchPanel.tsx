import { useState } from "react";
import { NavigationChoice } from "./NavigationChoice";
import { ModProcessorStatus } from "./ModProcessorStatus";
import { useChineseUiCopy } from "../../../localization/useUiCopy";
import { formatTaskMessage } from "../../../localization/taskMessages";
import { ArrowLeft, ArrowRight, CheckCircle2, Layers3, PackageOpen } from "lucide-react";
import { Button } from "../../../components/ui/Button";
import { ProgressBar } from "../../../components/ui/ProgressBar";
import { ModPageHeader } from "./ModPageHeader";
import { DoubleEscActionOption, KeepSourcePauseOption } from "./PauseMenuProcessingOptions";
import { RoomToolProcessingOptions } from "./RoomToolProcessingOptions";
import { ModFeatureChoice } from "./ModFeatureChoice";
import type { ModWorkflowController } from "../../mods/workflow/useModWorkflow";
import { applicablePauseOptions, navigationModeLabel, navigationSourceLabel, type AudioModFeatureSelection } from "../../mods/featureContract";
import type { BatchRow } from "../../mods/workflow/batchModel";

export function ModBatchPanel({ workflow }: { workflow: ModWorkflowController }) {
  const [navigation, setNavigation] = useState(false);
  const [inventory, setInventory] = useState(false);
  const { batch, en, language } = workflow;
  const tw = useChineseUiCopy(language);
  const candidates = (batch.inspection?.installed_mods ?? []).filter(mod => {
    if (mod.source_only) return batch.mode === "create" && mod.source_eligible;
    return batch.mode === "create" || batch.mode === "replace-source"
      ? mod.source_eligible || mod.requires_unpack : mod.feature_groups.length || mod.update_required;
  });
  const labels = { "replace-source": en ? "Keep source names + backup" : tw("同名加工并备份"), create: en ? "New copies" : tw("加工新副本"), augment: en ? "Add modules" : tw("增补模块"), rebuild: en ? "Update modules" : tw("模块更新") };
  const states = { blocked: en ? "Blocked" : tw("需处理"), pending: en ? "Pending" : tw("待执行"), running: en ? "Processing" : tw("处理中"), success: en ? "Complete" : tw("成功"), failed: en ? "Failed" : tw("失败"), skipped: en ? "Not started" : tw("未开始") };
  const featureLabels: [keyof AudioModFeatureSelection, string, string][] = [
    ["includeRoomTools", en ? "In-game room tools" : tw("局内房间工具"), en ? "Create, join, and follow games" : tw("创建、加入与自动跟房")],
    ["includeHostileAutoRestart", en ? "Exit on hostility" : tw("敌对自动退房"), en ? "Requires sound; includes Double Esc" : tw("需开启声音，自动包含双击 Esc 返回大厅")],
    ["includePartyLoot", en ? "Player loot buttons" : tw("左侧玩家尸体拾取按钮"), en ? "Native per-player permission controls; no image recognition" : tw("点击左侧玩家头像上的原生按钮切换尸体拾取权限，无需图像识别")],
    ["includeJcyInventory", en ? "Inventory and stash" : tw("背包与仓库"), en ? "Apply the JCY layout and sprites. Download the preset once when needed." : tw("应用 JCY 布局与贴图，首次需要时下载预设。")],
    ["includeSceneShortcuts", en ? "Scene restart" : tw("场景重开"), en ? "Restart or create at an A3, Travincal, or A4 waypoint; no image recognition" : tw("需在 A3、崔凡克或 A4 小站处重开或创房，无需图像识别")],
    ["includeEscNextGame", en ? "Double Esc: leave game" : tw("双击 Esc 退房"), en ? "Press Esc twice to leave the current game; stops in the lobby by default" : tw("快速双击 Esc 离开当前游戏，默认停在大厅")],
    ["includeAudioTelemetry", en ? "Audio recognition" : tw("声纹识别"), en ? "Drop audio and an OCR scene catalog" : tw("掉落声纹与 OCR 地区目录")],
    ["includeAutoExitOnDeath", en ? "Exit on death" : tw("死亡自动退出"), en ? "Leave after death; the corpse cannot be recovered in that game" : tw("死亡后离开房间，本局无法捡回尸体")],
  ];
  const pauseSummary = (features: AudioModFeatureSelection) => {
    const options = applicablePauseOptions(features, features);
    return [
      ...(options.keepSourcePause ? [en ? "Pause menu: keep the original Mod's" : tw("暂停菜单：保留原 Mod")] : []),
      ...(features.includeEscNextGame ? [options.escStartsNextGame
        ? (en ? "Double Esc: start a new game" : tw("双击 Esc：直接开新房")) : (en ? "Double Esc: return to lobby" : tw("双击 Esc：返回大厅"))] : []),
    ];
  };
  const doubleEsc = !!batch.features.includeEscNextGame || !!batch.features.includeHostileAutoRestart;
  const describeModules = ({ features, priorNav, priorNavOwn, navOwn }: BatchRow) => {
    const modules = featureLabels.filter(([key]) => features[key]).map(([, label]) => label);
    const mode = features.navMode;
    if (mode && (mode !== "Off" || priorNav)) {
      const source = (own?: boolean) => ` · ${navigationSourceLabel(!!own, en, language)}`;
      const sourceChanges = mode !== "Off" && !!priorNavOwn !== !!navOwn;
      const previous = priorNav && (priorNav !== mode || sourceChanges)
        ? `${navigationModeLabel(priorNav, en, language)}${sourceChanges ? source(priorNavOwn) : ""} → ` : "";
      modules.push(`${en ? "Navigation" : tw("导航")} · ${previous}${navigationModeLabel(mode, en, language)}${mode === "Off" ? "" : source(navOwn)}`);
    }
    return modules.join(en ? ", " : "、");
  };
  const pending = batch.rows?.filter(row => row.state === "pending").length ?? 0;
  const completed = batch.rows?.filter(row => row.state === "success").length ?? 0;
  const description = batch.mode === "create" ? (en ? "Create a separate Mod for each source. Set output names below." : tw("为每个源 Mod 生成独立副本，在下方分别设置输出名称。"))
    : batch.mode === "replace-source" ? (en ? "Verify each result, retain the original folder with a backup suffix, then install under the source name. Close games using these Mods first." : tw("逐项生成并校验，原目录加 _backup_唯一编号 后缀保留，新 Mod 沿用源名称。请先关闭使用这些 Mod 的游戏。"))
    : batch.mode === "augment" ? (en ? "Keep installed modules and add the selected ones. Incompatible protocols trigger a fresh rebuild." : tw("保留已有模块，增补所选功能；协议不一致时自动从原始源 Mod 重做。"))
      : (en ? "Rebuild using each Mod’s original source and saved modules, then replace the same name after verification." : tw("使用各自的原始来源与已保存模块重新生成，校验后替换同名成品。"));

  return <div className="mod-workspace mod-batch-panel">
    <ModPageHeader title={en ? "Batch Mod processing" : tw("批量加工与更新")}
      description={en ? "Configure, review, then process in order. Choose the results in the Mod library." : tw("设置加工内容，预览计划，再依次处理。完成后在 Mod 库选用。")}>
      <Button size="sm" variant="ghost" disabled={batch.busy} onClick={() => workflow.actions.openLibrary(batch.edition)}>
        <ArrowLeft size={13} aria-hidden="true" />{en ? "Back to Mod library" : tw("返回 Mod 库")}
      </Button>
    </ModPageHeader>
    {batch.error && <p role="alert" className="mod-catalog-error">{formatTaskMessage(batch.error, language)}</p>}
    {!batch.rows ? <>
      <section className="mod-processing-section mod-batch-setup">
        <div className="mod-section-heading"><h3>{en ? "Processing setup" : tw("加工设置")}</h3><p>{en ? "Use the selected account’s directory. Its active Mod stays unchanged." : tw("使用所选账号的游戏目录，不会自动切换账号正在使用的 Mod。")}</p></div>
        <label className="mod-batch-account"><span>{en ? "Game directory from account" : tw("使用此账号的游戏目录")}</span>
          <select className="settings-input" value={batch.accountId} disabled={batch.busy || !batch.accounts.length} onChange={event => void batch.chooseAccount(event.target.value)}>
            <option value="" disabled>{en ? "Select an initialized account" : tw("请选择已初始化账号")}</option>
            {batch.accounts.map(account => <option data-i18n-skip key={account.id} value={account.id}>{account.display_name || account.id}</option>)}
          </select>
        </label>
        {!batch.accounts.length && <p className="mod-empty-state" role="status">{en ? "Initialize an account for this game edition before processing Mods." : tw("请先初始化当前游戏版本的账号，再加工 Mod。")}</p>}
        <div className="section-nav" role="group" aria-label={en ? "Batch operation" : tw("批量操作")}>
          {(["create", "replace-source", "augment", "rebuild"] as const).map(mode => <button type="button" key={mode} aria-pressed={batch.mode === mode} onClick={() => batch.changeMode(mode)}>{labels[mode]}</button>)}
        </div>
        <p className="mod-section-description">{description}</p>
      </section>
      {batch.mode !== "rebuild" && <fieldset className="mod-processing-section mod-batch-features">
        <legend>{en ? "Modules for this batch" : tw("本批次添加的模块")}</legend>
        <ModProcessorStatus edition={batch.edition} en={en} language={language} onNavigation={setNavigation} onInventory={setInventory} />
        <div className="mod-feature-grid">{featureLabels.map(([key, title, detail]) => <div key={key} className="mod-feature-with-options"><ModFeatureChoice title={title} detail={key === "includeJcyInventory" && !inventory ? (en ? "This processor does not support the JCY preset." : tw("当前加工器不支持 JCY 预设。")) : detail}
          checked={!!batch.features[key] || (key === "includeEscNextGame" && !!batch.features.includeHostileAutoRestart)}
          locked={key === "includeEscNextGame" && !!batch.features.includeHostileAutoRestart}
          lockLabel={en ? "Required by hostile exit" : tw("敌对自动退房必选")} disabled={batch.busy || (key === "includeJcyInventory" && !inventory && !batch.features[key])}
          onChange={checked => batch.changeFeatures({ ...batch.features, [key]: checked,
            ...(key === "includeHostileAutoRestart" && checked ? { includeEscNextGame: true } : {}) })} />
          {key === "includeRoomTools" && batch.features.includeRoomTools && <RoomToolProcessingOptions en={en}
            enabled={batch.features.roomToolsDefaultHell ?? true} disabled={batch.busy}
            onChange={enabled => batch.changeFeatures({ ...batch.features, roomToolsDefaultHell: enabled })} />}
          {key === "includeEscNextGame" && doubleEsc && <DoubleEscActionOption en={en}
            startsNextGame={!!batch.features.escStartsNextGame} hostile={!!batch.features.includeHostileAutoRestart} disabled={batch.busy}
            onChange={enabled => batch.changeFeatures({ ...batch.features, escStartsNextGame: enabled })} />}
          {((key === "includeRoomTools" && batch.features.includeRoomTools)
            || (key === "includeEscNextGame" && doubleEsc && !batch.features.includeRoomTools)) && <KeepSourcePauseOption en={en}
            enabled={!!batch.features.keepSourcePause} disabled={batch.busy}
            onChange={enabled => batch.changeFeatures({ ...batch.features, keepSourcePause: enabled })} />}
          </div>)}
          <NavigationChoice en={en} language={language} available={navigation} disabled={batch.busy}
            mode={batch.features.navMode} source={batch.features.navSource ?? "official"} folder={batch.navigationFolder}
            onChange={patch => batch.changeFeatures({ ...batch.features, ...patch })} />
        </div>
      </fieldset>}
      <section className="mod-processing-section mod-batch-selection">
        <div className="mod-section-toolbar">
          <div className="mod-section-heading"><h3>{en ? "Select Mods" : tw("选择 Mod")} <span className="mod-count">{candidates.length}</span></h3></div>
          <div className="mod-page-header-actions"><Button size="sm" variant="ghost" disabled={(batch.mode !== "rebuild" && !!batch.features.includeJcyInventory && !inventory) || batch.loading || !candidates.length} onClick={() => batch.select(candidates.filter(mod => !mod.requires_unpack).map(mod => mod.name))}>{en ? "Select available" : tw("全选可处理项")}</Button>
            <Button size="sm" variant="ghost" disabled={!batch.selected.length} onClick={() => batch.select([])}>{en ? "Clear" : tw("清空选择")}</Button></div>
        </div>
        {batch.loading ? <p className="mod-empty-state" role="status">{en ? "Inspecting Mods…" : tw("正在检查 Mod…")}</p> : candidates.length ? <div className="mod-batch-sources">
          <div className="mod-batch-columns" aria-hidden="true"><span>{en ? "Source Mod" : tw("源 Mod")}</span><span>{batch.mode === "create" ? (en ? "Output name" : tw("输出名称")) : (en ? "Original source" : tw("原始来源"))}</span></div>
          {candidates.map(mod => <div className="mod-batch-source" data-selected={batch.selected.includes(mod.name)} data-disabled={mod.requires_unpack || undefined} key={mod.name}>
            <label><input type="checkbox" checked={batch.selected.includes(mod.name)} disabled={mod.requires_unpack} onChange={event => batch.select(event.target.checked ? [...batch.selected, mod.name] : batch.selected.filter(name => name !== mod.name))} /><PackageOpen size={15} aria-hidden="true" /><strong data-i18n-skip>{mod.name}{mod.source_only && (en ? " (backup)" : tw("（备份）"))}</strong></label>
            {mod.requires_unpack ? <span className="mod-section-description">{en ? "Unpack in the library first" : tw("请先在 Mod 库解压")}</span> : batch.mode === "create"
              ? <input className="settings-input" aria-label={`${mod.name} ${en ? "output name" : tw("输出名称")}`} value={batch.names[mod.name] ?? `${mod.name}-Hub`} onChange={event => batch.changeName(mod.name, event.target.value)} />
              : batch.mode === "replace-source" ? <small>{en ? "Output: " : tw("输出：")}<span data-i18n-skip>{mod.name}</span>{en ? " · Original folder retained as backup" : tw(" · 原目录加后缀备份")}</small>
              : <small>{en ? "Source: " : tw("来源：")}{mod.source_mod_name ?? (en ? "Original game / saved recipe" : tw("原版游戏／旧配方"))}{mod.update_required ? (en ? " · Rebuild required" : tw(" · 需要重做")) : ""}</small>}
          </div>)}
        </div> : <div className="mod-empty-state"><PackageOpen size={20} aria-hidden="true" /><p>{en ? "No eligible Mods in this directory." : tw("此目录没有适用于当前操作的 Mod。")}</p></div>}
        <div className="mod-action-footer"><span role="status">{en ? `${batch.selected.length} selected` : tw("已选择 {0} 项", { "0": batch.selected.length })}</span>
          <Button variant="primary" disabled={(batch.mode !== "rebuild" && !!batch.features.includeJcyInventory && !inventory) || batch.loading || !batch.inspection || !batch.selected.length || !batch.accountId || batch.navigationFolder.loading} onClick={batch.preview}>{en ? "Review processing plan" : tw("预览处理计划")}<ArrowRight size={14} aria-hidden="true" /></Button>
        </div>
      </section>
    </> : <section className="mod-processing-section mod-batch-plan">
      <div className="mod-section-toolbar"><div className="mod-section-heading"><h3>{en ? "Processing plan" : tw("处理计划")}</h3><p>{en ? "Check output names and results before starting." : tw("确认输出名称与检查结果后开始执行。")}</p></div>
        <span className="mod-batch-summary" role="status"><CheckCircle2 size={15} aria-hidden="true" />{en ? `${completed} of ${batch.rows.length} complete` : tw("{0} 项，已成功 {1} 项", { "0": batch.rows.length, "1": completed })}</span>
      </div>
      <div className="mod-batch-table-wrap"><table className="mod-batch-table"><thead><tr><th>{en ? "Source / original" : tw("来源／原始 Mod")}</th><th>{en ? "Target" : tw("目标")}</th><th>{en ? "Operation" : tw("操作")}</th><th>{en ? "Result" : tw("结果")}</th></tr></thead>
        <tbody>{batch.rows.map(row => <tr key={row.source} data-state={row.state}><td>{row.sourceModName ?? (en ? "Original game" : tw("原版游戏"))}</td><td><strong data-i18n-skip>{row.name}</strong></td><td><span data-i18n-skip>{labels[row.mode]}</span><p className="micro-meta">{describeModules(row)}</p>{row.features.includeRoomTools && <p className="micro-meta">{row.features.roomToolsDefaultHell
            ? (en ? "Create game: default to Hell" : tw("创建房间：默认地狱"))
            : (en ? "Create game: choose difficulty manually" : tw("创建房间：手动选择难度"))}</p>}{pauseSummary(row.features).map(text => <p className="micro-meta" key={text}>{text}</p>)}</td><td><span className="mod-batch-state" data-state={row.state}>{states[row.state]}</span>{row.message && <p>{formatTaskMessage(row.message, workflow.language)}</p>}{row.notes?.map(note => <p className="mod-result-note" data-i18n-skip key={note}>{formatTaskMessage(note, workflow.language)}</p>)}
          {row.state === "running" && batch.progress && <><p>{formatTaskMessage(batch.progress.message, workflow.language)}</p><ProgressBar value={batch.progress.percent} label={row.name} /></>}</td></tr>)}</tbody></table></div>
      <div className="mod-action-footer">
        {batch.busy ? <><span role="status">{en ? "Processing in order" : tw("正在依次处理")}</span><Button variant="secondary" disabled={batch.stopping} onClick={batch.stop}>{batch.stopping ? (en ? "Stopping after current item…" : tw("当前项完成后停止…")) : (en ? "Stop after current item" : tw("当前项完成后停止"))}</Button></> : <>
          <Button variant="ghost" onClick={batch.edit}><ArrowLeft size={13} aria-hidden="true" />{en ? "Edit selection" : tw("返回修改")}</Button>
          <div className="mod-page-header-actions">{batch.rows.some(row => row.state === "failed" || row.state === "skipped") && <Button variant="secondary" onClick={() => void batch.run(true)}>{en ? "Retry failed / unstarted" : tw("重试失败及未开始项")}</Button>}
            {pending > 0 && <Button variant="primary" onClick={() => void batch.run()}><Layers3 size={14} aria-hidden="true" />{en ? `Process ${pending} available items` : tw("开始处理 {0} 个可执行项", { "0": pending })}</Button>}</div>
        </>}
      </div>
    </section>}
  </div>;
}
