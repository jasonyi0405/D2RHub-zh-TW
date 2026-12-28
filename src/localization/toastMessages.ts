import { formatAccountConfigToast } from "./accountConfigMessages";
import { formatBackendMessage } from "./backendMessages";
import { translateDiagnostic } from "./legacy";
import { normalizeUiLanguage } from "./locale";

/** Toasts join a fixed prefix with nested native errors, so whole-string lookup is not enough. */
export function formatToastMessage(message: string, language?: string | null): string {
  const backend = formatBackendMessage(message, language);
  if (backend !== null) return backend;
  const formatted = formatAccountConfigToast(message, language);
  return formatted === message && normalizeUiLanguage(language) === "zh-TW"
    ? translateDiagnostic(message) : formatted;
}
