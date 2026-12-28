import { useCallback, useEffect, useRef, useState } from "react";
import { listenEvent, type TauriEventName } from "../../platform/tauri";

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

interface Source<State, Changes> {
  event: TauriEventName;
  read: () => Promise<State>;
  write: (changes: Changes) => Promise<State>;
  /** What the state will be once a change was written. */
  preview: (state: State, changes: Changes) => State;
}

/**
 * Settings that apply at once, as the back end knows them. Every place that
 * shows one of their switches uses this, so they always agree, also after
 * something was changed in the game. `source` has to stay the same object.
 */
export function useLiveSettings<State, Changes>(source: Source<State, Changes>) {
  const [state, setState] = useState<State | null>(null);
  const [error, setError] = useState<string | null>(null);
  const revision = useRef(0);
  const mounted = useRef(true);

  const run = useCallback(async (action: () => Promise<State>): Promise<boolean> => {
    const own = ++revision.current;
    try {
      const next = await action();
      // A later request or event already knows better.
      if (mounted.current && own === revision.current && next) setState(next);
      return true;
    } catch (failure) {
      if (mounted.current) setError(describe(failure));
      return false;
    }
  }, []);

  useEffect(() => {
    mounted.current = true;
    void run(source.read);
    const listener = listenEvent(source.event, () => { void run(source.read); });
    listener.catch(failure => { if (mounted.current) setError(describe(failure)); });
    return () => {
      mounted.current = false;
      void listener.then(stop => stop()).catch(() => {});
    };
  }, [run, source]);

  const act = useCallback((action: () => Promise<State>) => {
    setError(null);
    return run(action);
  }, [run]);
  const change = useCallback((changes: Changes) => {
    // Shown at once: a slider must not wait for the disk.
    setState(current => current && source.preview(current, changes));
    return act(() => source.write(changes)).then(done => done || run(source.read));
  }, [act, run, source]);

  return { state, error, change, act };
}
