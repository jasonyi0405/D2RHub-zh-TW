import { create } from "zustand";
import { invokeCommand, listenEvent } from "../../platform/tauri";
import type { AccountProgress } from "./model";

interface AccountSnapshot {
  id: string;
  name: string;
  /** The account was deleted from D2RHub, but its progress is still stored. */
  removed: boolean;
  completed: string[];
  wanted: string[];
  /** Runes on hand by rune number; runes the account does not have are absent. */
  runes: Record<string, number>;
}

export interface RunewordSnapshot {
  revision: number;
  accounts: AccountSnapshot[];
  always_on_top: boolean;
}

export interface TrackedAccount extends Omit<AccountSnapshot, keyof AccountProgress>, AccountProgress {}

interface RunewordProgress {
  /** Null until the first snapshot arrives, so an unread file never looks empty. */
  accounts: readonly TrackedAccount[] | null;
  revision: number;
  alwaysOnTop: boolean;
  error: string | null;
}

export const useRunewordProgress = create<RunewordProgress>(() => ({
  accounts: null, revision: -1, alwaysOnTop: false, error: null,
}));

function accept(snapshot: RunewordSnapshot): RunewordSnapshot {
  // Command responses and window events may cross; the backend revision decides.
  if (snapshot.revision >= useRunewordProgress.getState().revision) {
    useRunewordProgress.setState({
      accounts: snapshot.accounts.map((account) => ({
        ...account, completed: new Set(account.completed), wanted: new Set(account.wanted),
      })),
      revision: snapshot.revision,
      alwaysOnTop: snapshot.always_on_top,
      error: null,
    });
  }
  return snapshot;
}

/** Subscribes before the first read so no change from another window is missed. */
export function connectRunewordProgress(): () => void {
  let released = false;
  let unlisten: (() => void) | undefined;
  const load = async () => {
    try {
      accept(await invokeCommand<RunewordSnapshot>("runeword_get_progress"));
    } catch (error) {
      if (!released) useRunewordProgress.setState({ error: String(error) });
    }
  };
  // Accounts are added, renamed and deleted in the main window, which sends no event for it.
  const refresh = () => void load();
  window.addEventListener("focus", refresh);
  void listenEvent<RunewordSnapshot>("runeword-progress-updated", (event) => accept(event.payload)).then((stop) => {
    if (released) {
      stop();
      return;
    }
    unlisten = stop;
    return load();
  }).catch((error) => {
    if (!released) useRunewordProgress.setState({ error: String(error) });
  });
  return () => {
    released = true;
    window.removeEventListener("focus", refresh);
    unlisten?.();
  };
}

export const setRunewordsCompleted = async (accountId: string, ids: string[], completed: boolean) =>
  accept(await invokeCommand<RunewordSnapshot>("runeword_set_completed", { accountId, ids, completed }));

export const replaceCompletedRunewords = async (accountId: string, ids: string[]) =>
  accept(await invokeCommand<RunewordSnapshot>("runeword_replace_completed", { accountId, ids }));

export const setRunewordsWanted = async (accountId: string, ids: string[], wanted: boolean) =>
  accept(await invokeCommand<RunewordSnapshot>("runeword_set_wanted", { accountId, ids, wanted }));

/** Sends differences, not totals, so quick clicks cannot overwrite each other. */
export const addRunes = async (accountId: string, changes: Record<number, number>) =>
  accept(await invokeCommand<RunewordSnapshot>("runeword_add_runes", { accountId, changes }));

export const setTrackerAlwaysOnTop = async (enabled: boolean) =>
  accept(await invokeCommand<RunewordSnapshot>("runeword_set_always_on_top", { enabled }));

export const openRunewordTracker = () => invokeCommand("runeword_open_window");

/** Resolves to the saved path, or null when the person cancels the dialog. */
export const exportRunewordProgress = (fileName: string, contents: string) =>
  invokeCommand<string | null>("runeword_export_progress", { fileName, contents });
