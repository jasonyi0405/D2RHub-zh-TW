import { useEffect, useMemo, useState } from "react";
import type { GlobalConfig } from "../../store/types";
import { invokeCommand } from "../../platform/tauri";
import type { RoomAutomationConfigSnapshot } from "../roomAutomation/types";
import { comparableShortcut } from "./keys";
import type { SkillTimerCopy, SkillTimerSettings } from "./skillTimer";

type OwnKey = "next_key" | "prev_key" | "clear_key";
const OWN_KEYS: readonly OwnKey[] = ["next_key", "prev_key", "clear_key"];

function hubShortcuts(config: GlobalConfig): string[] {
  let bindings: Record<string, string> = {};
  try { bindings = JSON.parse(config.shortcut_bindings_json || "{}"); } catch { /* No saved bindings. */ }
  return [
    ...Object.values(bindings),
    ...(config.launch_scheme_shortcuts ?? []).map(binding => binding.shortcut),
    config.show_main_window_shortcut || config.hide_main_window_shortcut || "",
  ];
}

/** Keys that do something else as well. This is only pointed out: both keep working. */
export function useShortcutConflicts(config: GlobalConfig, settings: SkillTimerSettings | undefined, copy: SkillTimerCopy) {
  const [rooms, setRooms] = useState<string[]>([]);
  useEffect(() => {
    let active = true;
    invokeCommand<RoomAutomationConfigSnapshot>("room_automation_get_config").then(snapshot => {
      const room = snapshot?.config;
      if (active) setRooms(room?.enabled ? [room.shortcut, room.join_shortcut] : []);
    }, () => {});
    return () => { active = false; };
  }, []);

  return useMemo(() => {
    const among = (shortcuts: readonly string[], wanted: string) =>
      shortcuts.some(shortcut => shortcut && comparableShortcut(shortcut) === wanted);
    const hub = hubShortcuts(config);
    const find = (shortcut: string, others: readonly OwnKey[]) => {
      const wanted = comparableShortcut(shortcut);
      if (!wanted || !settings) return null;
      if (among(others.map(field => settings[field]), wanted)) return copy.conflictSwitch;
      if (among(rooms, wanted)) return copy.conflictRoom;
      return among(hub, wanted) ? copy.conflictHub : null;
    };
    return {
      ofSkillKey: (shortcut: string) => find(shortcut, OWN_KEYS),
      ofOwnKey: (field: OwnKey) => find(settings?.[field] ?? "", OWN_KEYS.filter(other => other !== field)),
    };
  }, [config, copy, rooms, settings]);
}
