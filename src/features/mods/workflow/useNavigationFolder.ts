import { useEffect, useState } from "react";
import { invokeCommand } from "../../../platform/tauri";
import type { NavigationFolder } from "../featureContract";

/** Looks into the chosen folder, or into the one of a processed Mod, or into the last one used. */
export function useNavigationFolder(active: boolean, folder?: string, navVersion?: string | null) {
  const [found, setFound] = useState<{ key: string; info: NavigationFolder } | null>(null);
  const [revision, setRevision] = useState(0);
  const key = active ? JSON.stringify([folder ?? null, folder ? null : navVersion ?? null, revision]) : "";
  useEffect(() => {
    if (!key) return;
    let current = true;
    const [chosen, version] = JSON.parse(key) as [string | null, string | null];
    void invokeCommand<NavigationFolder>("inspect_navigation_folder", { folder: chosen, navVersion: version })
      .catch(cause => ({ folder: chosen, version: null, overlay: false, files: 0, problem: String(cause) }))
      .then(info => { if (current) setFound({ key, info }); });
    return () => { current = false; };
  }, [key]);
  const info = found?.key === key ? found.info : null;
  return { info, loading: !!key && !info, check: () => setRevision(value => value + 1) };
}
