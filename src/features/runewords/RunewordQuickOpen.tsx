import { useState } from "react";
import { showToast } from "../../components/ui/Toast";
import { normalizeUiLanguage, uiCopy } from "../../localization/locale";
import { useGlobalConfig } from "../../store/globalConfig";
import { RUNEWORD_COPY, errorText } from "./copy";
import { openRunewordTracker } from "./progressStore";

/** One click from the dashboard; present only while the module is added. */
export function RunewordQuickOpen() {
  const config = useGlobalConfig((state) => state.config);
  const [opening, setOpening] = useState(false);
  if (!config?.installed_optional_modules?.includes("runeword-tracker")) return null;
  const language = normalizeUiLanguage(config.app_language);
  const copy = RUNEWORD_COPY[language];
  return (
    <button type="button" className="control-btn" data-i18n-skip disabled={opening} title={copy.open}
      onClick={() => {
        setOpening(true);
        openRunewordTracker()
          .catch((reason) => showToast("error", `${copy.openFailed}: ${errorText(reason, language)}`))
          .finally(() => setOpening(false));
      }}>
      {uiCopy("符文之语", "Runewords", config.app_language)}
    </button>
  );
}
