import type { InstalledAudioMod } from "../../../store/types";
import { validateAudioModName } from "../../../utils/audioModName";
import { installedNavigation, navigationFolderProblem, resolveNavigation, type NavigationFolder, navigationBlocked, navigationBlockedReason, JCY_INVENTORY_FEATURE_ID, pauseOptionChanges, hasSelectedAudioModFeature, selectedAudioModFeatureAddsCapability, type AudioModFeatureSelection } from "../featureContract";

export type BatchMode = "create" | "replace-source" | "augment" | "rebuild";
export interface BatchRow {
  source: string;
  name: string;
  sourceModName: string | null;
  mode: BatchMode;
  features: AudioModFeatureSelection;
  priorNav?: AudioModFeatureSelection["navMode"];
  /** The Mod's present navigation, and the one it gets, is the user's own. */
  priorNavOwn?: boolean;
  navOwn?: boolean;
  state: "blocked" | "pending" | "running" | "success" | "failed" | "skipped";
  message: string;
  /** What the processor wants the user to know about this result. */
  notes?: string[];
}

export function batchPlan(mods: InstalledAudioMod[], selected: string[], mode: BatchMode,
  features: AudioModFeatureSelection, names: Record<string, string>, en: boolean, folder: NavigationFolder | null = null): BatchRow[] {
  const occupied = mods.map(mod => mod.name);
  const outputs = new Set<string>();
  return selected.map(source => {
    const mod = mods.find(mod => mod.name === source);
    // Navigation that this batch does not choose stays as each Mod has it.
    const nav = resolveNavigation(mod, mode !== "rebuild" && features.navMode ? { navMode: features.navMode, navSource: features.navSource ?? "official" } : { navSource: "keep" }, folder);
    const priorNav = nav.priorMode;
    const switchingNav = nav.switching;
    const navChoice = { navMode: nav.mode, ...(mode !== "rebuild" && features.navMode
      ? { navSource: nav.source, navFolder: nav.source === "custom" ? folder?.folder ?? undefined : undefined } : {}) };
    const navProblem = mode !== "rebuild" && !!features.navMode && nav.enabled && nav.source === "custom" ? navigationFolderProblem(folder, false, en) : "";
    const name = mode === "create" ? (names[source] ?? `${source}-Hub`).trim() : source;
    const groups = mod?.feature_groups ?? [];
    const roomToolsDefaultHell = mode === "rebuild" || !features.includeRoomTools
      ? mod?.room_tools_default_hell ?? true : features.roomToolsDefaultHell ?? true;
    // Choices left untouched in this batch keep what each Mod already uses.
    const pauseOptions = {
      keepSourcePause: (mode === "rebuild" ? undefined : features.keepSourcePause) ?? mod?.keep_source_pause ?? false,
      escStartsNextGame: (mode === "rebuild" ? undefined : features.escStartsNextGame) ?? mod?.esc_starts_next_game ?? false,
    };
    const selection = mode === "rebuild" ? {
      ...pauseOptions,
      roomToolsDefaultHell,
      includeAudioTelemetry: groups.includes("audio_telemetry") || (!groups.length && !!mod?.update_required),
      includeRoomTools: groups.includes("in_game_room_tools"),
      ...navChoice,
      includeJcyInventory: groups.includes(JCY_INVENTORY_FEATURE_ID),
      includeSceneShortcuts: groups.includes("scene_shortcuts"),
      includePartyLoot: groups.includes("party_loot"),
      includeHostileAutoRestart: groups.includes("hostile_auto_restart"),
      includeEscNextGame: groups.includes("esc_next_game"),
      includeAutoExitOnDeath: groups.includes("auto_exit_on_death"),
    } : {
      ...pauseOptions,
      roomToolsDefaultHell,
      includeAudioTelemetry: features.includeAudioTelemetry || groups.includes("audio_telemetry") || (!!mod?.update_required && !groups.length),
      ...((mode === "create" || mode === "replace-source") && groups.includes("audio_telemetry")
        ? { includeSceneAudio: mod?.scene_audio_enabled } : {}),
      includeRoomTools: features.includeRoomTools || groups.includes("in_game_room_tools"),
      ...navChoice,
      includeJcyInventory: features.includeJcyInventory || groups.includes(JCY_INVENTORY_FEATURE_ID),
      includeSceneShortcuts: features.includeSceneShortcuts || groups.includes("scene_shortcuts"),
      includePartyLoot: features.includePartyLoot || groups.includes("party_loot"),
      includeHostileAutoRestart: features.includeHostileAutoRestart || groups.includes("hostile_auto_restart"),
      includeEscNextGame: features.includeEscNextGame || groups.includes("esc_next_game"),
      includeAutoExitOnDeath: features.includeAutoExitOnDeath || groups.includes("auto_exit_on_death"),
    };
    const pauseChanges = pauseOptionChanges(selection, pauseOptions, mod);
    const effectiveMode = mode === "augment" && (mod?.update_required || switchingNav || pauseChanges.restoresSourcePause) ? "rebuild" : mode;
    let message = !mod ? (en ? "Source no longer exists" : "来源已不存在")
      : mod.source_only && mode !== "create" ? (en ? "Backups can only be used as sources" : "备份仅可用作加工来源")
      : switchingNav && (mode === "create" || mode === "replace-source") ? (nav.mode === priorNav
        ? (en ? "Change the D2RNav source using augment or the original source" : "更换 D2RNav 来源请使用增补或原始来源")
        : (en ? "Change navigation using augment or the original source" : "切换导航模式请使用增补或原始来源"))
      : mode !== "rebuild" && selection.navMode && selection.navMode !== "Off" && navigationBlocked(mod) ? navigationBlockedReason(en)
      : navProblem ? navProblem
      : mod.requires_unpack ? (en ? "Unpack this MPQ first" : "请先解压 MPQ")
      : effectiveMode === "rebuild" && groups.some(id => !installedNavigation([id]) && !["hostile_auto_restart", JCY_INVENTORY_FEATURE_ID, "party_loot", "scene_shortcuts", "audio_telemetry", "in_game_room_tools", "esc_next_game", "auto_exit_on_death"].includes(id))
        ? (en ? "Unknown module cannot be rebuilt by this Hub" : "包含当前 Hub 无法重做的未知模块")
      : (mode === "create" || mode === "replace-source") && !mod.source_eligible ? (en ? "Source is unavailable" : "该 Mod 不能作为加工来源")
      : mode !== "create" && mode !== "replace-source" && !groups.length && !mod.update_required ? (en ? "Not a processed Mod" : "不是已加工 Mod")
      : !hasSelectedAudioModFeature(selection) ? (en ? "Choose at least one module" : "请至少选择一个模块")
      : mode === "augment" && !mod.update_required && !switchingNav && !pauseChanges.changed && !(selection.includeRoomTools && roomToolsDefaultHell !== (mod.room_tools_default_hell ?? true))
        && !selectedAudioModFeatureAddsCapability(features, groups)
        ? (en ? "Selected modules already installed" : "已包含所选模块，无需增补")
      : "";
    if (!message && (mode === "create" || mode === "replace-source")) message = validateAudioModName(name, mode === "replace-source" ? [] : occupied) ?? "";
    if (!message && outputs.has(name.toLowerCase())) message = en ? "Duplicate output name" : "本批次输出名称重复";
    outputs.add(name.toLowerCase());
    if (!message && effectiveMode === "rebuild" && mod?.source_mod_name
      && !mods.some(item => item.name.toLowerCase() === mod.source_mod_name!.toLowerCase() && item.source_eligible && !item.requires_unpack && !item.feature_groups.length && !item.update_required)) {
      message = en ? "Original source Mod missing or packed" : "原始源 Mod 缺失或尚未解压";
    }
    return { source, name, sourceModName: mode === "create" || mode === "replace-source" ? source : mod?.source_mod_name ?? null,
      mode: effectiveMode, features: selection, priorNav, priorNavOwn: nav.priorOwn, navOwn: nav.source === "keep" ? nav.priorOwn : nav.source === "custom", state: message ? "blocked" : "pending",
      message: message || (effectiveMode === mode ? "" : !mod?.update_required && pauseChanges.restoresSourcePause
        ? (en ? "Rebuild from original source to restore its pause menu" : "将从原始源 Mod 重做，以还原暂停菜单")
        : (en ? "Rebuild from original source" : "将从原始源 Mod 重做")) };
  });
}
