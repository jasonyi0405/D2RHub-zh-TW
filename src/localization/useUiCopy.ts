import { useGlobalConfig } from "../store/globalConfig";
import { uiCopy } from "./locale";

/** Explicit module copy entry; values are inserted after conversion. */
export function useUiCopy(language?: string | null) {
  const stored = useGlobalConfig(state => state.config?.app_language);
  return (zh: string, en: string, values?: Record<string, string | number>) =>
    uiCopy(zh, en, language ?? stored, values);
}

export function useChineseUiCopy(language?: string | null) {
  const stored = useGlobalConfig(state => state.config?.app_language);
  return (source: string, values?: Record<string, string | number>) =>
    uiCopy(source, source, language ?? stored, values);
}
