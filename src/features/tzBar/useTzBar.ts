import { useCallback, useEffect, useRef, useState } from "react";
import { listenEvent } from "../../platform/tauri";
import { TZ_BAR_CHANGED, tzBarGateway, type TzBarSettings, type TzBarState } from "./tzBar";

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * The bar as the back end knows it. Every place that shows one of its switches
 * uses this, so they always agree, also after a right click in the game.
 */
export function useTzBar() {
  const [state, setState] = useState<TzBarState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const revision = useRef(0);
  const mounted = useRef(true);

  const run = useCallback(async (action: () => Promise<TzBarState>): Promise<boolean> => {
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
    void run(tzBarGateway.state);
    const listener = listenEvent(TZ_BAR_CHANGED, () => { void run(tzBarGateway.state); });
    listener.catch(failure => { if (mounted.current) setError(describe(failure)); });
    return () => {
      mounted.current = false;
      void listener.then(stop => stop()).catch(() => {});
    };
  }, [run]);

  const act = useCallback((action: () => Promise<TzBarState>) => {
    setError(null);
    return run(action);
  }, [run]);
  const change = useCallback((changes: Partial<TzBarSettings>) => {
    // Shown at once: a slider must not wait for the disk.
    setState(current => current && { ...current, settings: { ...current.settings, ...changes } });
    return act(() => tzBarGateway.change(changes)).then(done => done || run(tzBarGateway.state));
  }, [act, run]);

  return {
    state,
    error,
    change,
    act,
  };
}
