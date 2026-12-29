import { uiCopy } from "../../localization/locale";
import type { AudioModFeatureGroup, InstalledAudioMod } from "../../store/types";

export interface AudioModPrepareProgress {
  account_id: string;
  phase: string;
  percent: number;
  message: string;
}

export interface AudioModPrepareResult {
  account_id: string;
  mod_name: string;
  mod_directory: string;
  launch_arguments: string;
  source_mod_name: string | null;
  feature_groups: AudioModFeatureGroup[];
  /** What the user should know about this result. */
  notes?: string[];
}

export const navigationModes = ["Full", "Map", "MapWalk", "Head", "Feet"] as const;
export type NavMode = typeof navigationModes[number] | "Off";
const navigationLabels: Record<NavMode, readonly [string, string]> = {
  Full: ["全屏", "Full screen"], Map: ["小地图", "Minimap"],
  MapWalk: ["小地图 · 步行", "Minimap · Walking"],
  Head: ["头顶", "Above character"], Feet: ["脚下", "At feet"], Off: ["关闭", "Off"],
};
export function navigationModeLabel(mode: NavMode, en: boolean, language?: string | null) {
  return uiCopy(navigationLabels[mode][0], navigationLabels[mode][1], en ? "en-US" : language);
}
/** D2RNav would overwrite shaders that belong to this Mod. */
export function navigationBlocked(mod?: Pick<InstalledAudioMod, "own_shaders" | "feature_groups"> | null) {
  return !!mod?.own_shaders && !installedNavigation(mod.feature_groups);
}
export function navigationBlockedReason(en: boolean, language?: string | null) {
  return uiCopy("这个 Mod 自带修改过的着色器，加入 D2RNav 会盖掉它，所以不能使用",
    "This Mod ships its own modified shaders. Adding D2RNav would overwrite them, so it is not available", en ? "en-US" : language);
}
export function installedNavigation(groups: readonly string[]) {
  return navigationModes.find(mode => groups.includes("d2rnav_" + mode.toLowerCase()));
}

/** The official package, the user's own export, or what a processed Mod already has. */
export type NavigationSource = "official" | "custom" | "keep";
/** What the native side found in a folder exported with D2RNavBuilder. */
export interface NavigationFolder {
  folder: string | null;
  /** Names the content, since an export does not say which version it is. */
  version: string | null;
  overlay: boolean;
  files: number;
  problem: string | null;
}
export const isOwnNavigation = (version?: string | null) => !!version?.startsWith("custom-");
export function navigationSourceLabel(own: boolean, en: boolean, language?: string | null) {
  return own ? uiCopy("D2RNav 自定义", "D2RNav Custom", en ? "en-US" : language)
    : uiCopy("官方标准版", "Official standard package", en ? "en-US" : language);
}
/** Without the overlay an export only draws on the minimap. Which mode it is within either kind is the user's word. */
export function navigationModesOf(source: NavigationSource, folder?: NavigationFolder | null): readonly typeof navigationModes[number][] {
  if (source !== "custom" || !folder?.version) return navigationModes;
  return folder.overlay ? ["Full", "Head", "Feet"] : ["Map", "MapWalk"];
}

/** What a Mod gets from the current choice, and whether that replaces the navigation it has. */
export function resolveNavigation(
  mod: Pick<InstalledAudioMod, "feature_groups" | "nav_version"> | null | undefined,
  requested: Pick<AudioModFeatureSelection, "navMode" | "navSource">,
  folder?: NavigationFolder | null,
) {
  const priorMode = installedNavigation(mod?.feature_groups ?? []);
  const priorOwn = !!priorMode && isOwnNavigation(mod?.nav_version);
  const wanted = requested.navMode ?? priorMode;
  const enabled = !!wanted && wanted !== "Off";
  const source: NavigationSource = (requested.navSource === "keep" && !priorOwn ? undefined : requested.navSource)
    ?? (priorOwn ? "custom" : "official");
  const offered = navigationModesOf(source, folder);
  const mode = !enabled || offered.includes(wanted) ? wanted : offered[0];
  const replacesSource = enabled && !!priorMode
    && (source === "custom" ? !!folder?.version && folder.version !== mod?.nav_version : source === "official" && priorOwn);
  return { mode, enabled, source, priorMode, priorOwn, replacesSource,
    /** The Mod has navigation and would get another one, which starts from its original source. */
    switching: !!priorMode && (mode !== priorMode || replacesSource) };
}
/** Why the user's own folder cannot be used yet. */
export function navigationFolderProblem(folder: NavigationFolder | null | undefined, loading: boolean, en: boolean, language?: string | null) {
  const copy = (chinese: string, english: string) => uiCopy(chinese, english, en ? "en-US" : language);
  if (loading) return copy("正在检查 D2RNav 文件夹…", "Checking the D2RNav folder…");
  return folder?.problem || (folder?.version ? "" : copy("请选择 D2RNavBuilder 导出的文件夹", "Choose a folder exported with D2RNavBuilder"));
}

export interface AudioModFeatureSelection {
  navMode?: NavMode;
  navSource?: NavigationSource;
  /** Folder of the user's own export. */
  navFolder?: string;
  includeAudioTelemetry: boolean;
  includeSceneAudio?: boolean;
  includeRoomTools: boolean;
  roomToolsDefaultHell?: boolean;
  /** Keep the source Mod's pause menu. Applies to room tools and double Esc, which both replace it. */
  keepSourcePause?: boolean;
  includeEscNextGame?: boolean;
  /** Double Esc starts the next Hell game instead of returning to the lobby. */
  escStartsNextGame?: boolean;
  includeSceneShortcuts?: boolean;
  includeJcyInventory?: boolean;
  includePartyLoot?: boolean;
  includeHostileAutoRestart?: boolean;
  includeAutoExitOnDeath: boolean;
}

export type AudioModProcessingPurpose = "recognition" | "room-tools" | "manage";

export const AUDIO_TELEMETRY_FEATURE_ID = "audio_telemetry";
export const IN_GAME_ROOM_TOOLS_FEATURE_ID = "in_game_room_tools";
export const PARTY_LOOT_FEATURE_ID = "party_loot";
export const JCY_INVENTORY_FEATURE_ID = "jcy_inventory";
export const SCENE_SHORTCUTS_FEATURE_ID = "scene_shortcuts";
export const ESC_NEXT_GAME_FEATURE_ID = "esc_next_game";
export const AUTO_EXIT_ON_DEATH_FEATURE_ID = "auto_exit_on_death";

export function audioModFeatureDefaultsForPurpose(
  purpose: AudioModProcessingPurpose,
): AudioModFeatureSelection {
  return {
    includeAudioTelemetry: purpose === "recognition",
    includeRoomTools: purpose === "room-tools",
    includeEscNextGame: false,
    includeSceneShortcuts: false,
    includePartyLoot: false,
    includeHostileAutoRestart: false,
    includeAutoExitOnDeath: false,
  };
}

export interface PauseMenuOptions {
  keepSourcePause: boolean;
  escStartsNextGame: boolean;
}

type PauseMenuModules = Pick<AudioModFeatureSelection, "includeRoomTools" | "includeEscNextGame" | "includeHostileAutoRestart">;

/** Drop choices that the selected modules do not use. Hostile auto-exit always returns to the lobby. */
export function applicablePauseOptions(modules: PauseMenuModules, options: Partial<PauseMenuOptions>): PauseMenuOptions {
  const doubleEsc = !!modules.includeEscNextGame || !!modules.includeHostileAutoRestart;
  return {
    keepSourcePause: !!options.keepSourcePause && (modules.includeRoomTools || doubleEsc),
    escStartsNextGame: !!options.escStartsNextGame && doubleEsc && !modules.includeHostileAutoRestart,
  };
}

/** Compare with what the Mod already uses. Restoring its own menu needs the unprocessed source. */
export function pauseOptionChanges(
  modules: PauseMenuModules,
  requested: Partial<PauseMenuOptions>,
  mod?: Pick<InstalledAudioMod, "feature_groups" | "keep_source_pause" | "esc_starts_next_game"> | null,
): { changed: boolean; restoresSourcePause: boolean } {
  const next = applicablePauseOptions(modules, requested);
  const installed = applicablePauseOptions(modules, {
    keepSourcePause: mod?.keep_source_pause, escStartsNextGame: mod?.esc_starts_next_game,
  });
  const menuReplaced = !!mod?.feature_groups.some(id => id === IN_GAME_ROOM_TOOLS_FEATURE_ID || id === ESC_NEXT_GAME_FEATURE_ID);
  return {
    changed: next.keepSourcePause !== installed.keepSourcePause || next.escStartsNextGame !== installed.escStartsNextGame,
    restoresSourcePause: menuReplaced && next.keepSourcePause && !installed.keepSourcePause,
  };
}

export function audioModFeatureInvokeOptions(
  selection: AudioModFeatureSelection,
): Omit<AudioModFeatureSelection, "navSource" | "navFolder"> & { navSource?: string } {
  // The native side takes "official", a folder, or nothing to keep what is there.
  const navSource = !selection.navMode || selection.navMode === "Off" ? undefined
    : selection.navSource === "official" ? "official" : selection.navSource === "custom" ? selection.navFolder : undefined;
  const pause = applicablePauseOptions(selection, selection);
  const doubleEsc = !!selection.includeEscNextGame || !!selection.includeHostileAutoRestart;
  return {
    ...((selection.includeRoomTools || doubleEsc) && selection.keepSourcePause !== undefined
      ? { keepSourcePause: pause.keepSourcePause } : {}),
    ...(doubleEsc && selection.escStartsNextGame !== undefined
      ? { escStartsNextGame: pause.escStartsNextGame } : {}),
    includeAudioTelemetry: selection.includeAudioTelemetry,
    ...(selection.includeAudioTelemetry && selection.includeSceneAudio !== undefined ? { includeSceneAudio: selection.includeSceneAudio } : {}),
    includeRoomTools: selection.includeRoomTools,
    ...(selection.includeRoomTools && selection.roomToolsDefaultHell !== undefined
      ? { roomToolsDefaultHell: selection.roomToolsDefaultHell } : {}),
    includeEscNextGame: !!selection.includeHostileAutoRestart || (selection.includeEscNextGame ?? false),
    includeSceneShortcuts: selection.includeSceneShortcuts ?? false,
    ...(selection.navMode ? { navMode: selection.navMode } : {}),
    ...(navSource ? { navSource } : {}),
    ...(selection.includeJcyInventory ? { includeJcyInventory: true } : {}),
    includePartyLoot: selection.includePartyLoot ?? false,
    includeHostileAutoRestart: selection.includeHostileAutoRestart ?? false,
    includeAutoExitOnDeath: selection.includeAutoExitOnDeath,
  };
}

export function hasSelectedAudioModFeature(
  selection: AudioModFeatureSelection,
): boolean {
  return selection.includeAudioTelemetry
    || selection.includeRoomTools
    || (!!selection.navMode && selection.navMode !== "Off")
    || selection.includeJcyInventory
    || selection.includeSceneShortcuts
    || selection.includePartyLoot
    || selection.includeHostileAutoRestart
    || selection.includeEscNextGame
    || selection.includeAutoExitOnDeath;
}

export function selectedAudioModFeatureAddsCapability(
  selection: AudioModFeatureSelection,
  installedGroups: readonly string[],
): boolean {
  return (
    (selection.includeAudioTelemetry && !installedGroups.includes(AUDIO_TELEMETRY_FEATURE_ID))
    || (selection.includeRoomTools && !installedGroups.includes(IN_GAME_ROOM_TOOLS_FEATURE_ID))
    || (!!selection.navMode && selection.navMode !== (installedNavigation(installedGroups) ?? "Off"))
    || (selection.includeJcyInventory && !installedGroups.includes(JCY_INVENTORY_FEATURE_ID))
    || (selection.includeSceneShortcuts && !installedGroups.includes(SCENE_SHORTCUTS_FEATURE_ID))
    || (selection.includePartyLoot && !installedGroups.includes(PARTY_LOOT_FEATURE_ID))
    || (selection.includeHostileAutoRestart && !installedGroups.includes("hostile_auto_restart"))
    || (selection.includeEscNextGame && !installedGroups.includes(ESC_NEXT_GAME_FEATURE_ID))
    || (selection.includeAutoExitOnDeath
      && !installedGroups.includes(AUTO_EXIT_ON_DEATH_FEATURE_ID))
  );
}

export function hasAudioTelemetry(
  groups: readonly string[] | readonly AudioModFeatureGroup[],
): boolean {
  return groups.some((group) => (
    typeof group === "string" ? group : group.id
  ) === AUDIO_TELEMETRY_FEATURE_ID);
}
