import { uiCopy } from "../../localization/locale";
import type { WindowLayout } from "../../store/types";

/** Translate only the backend-owned runtime suffix; the saved/user name stays raw. */
export function layoutDisplayName(layout: Pick<WindowLayout, "id" | "name">, language?: string | null): string {
  if (layout.id !== "__launch_session_layout__") return layout.name;
  const suffix = /（本次运行(?: (\d+))?）$/.exec(layout.name);
  if (!suffix) return layout.name;
  return layout.name.slice(0, suffix.index) + (suffix[1]
    ? uiCopy("（本次运行 {index}）", " (current session {index})", language, { index: suffix[1] })
    : uiCopy("（本次运行）", " (current session)", language));
}
