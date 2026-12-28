import { useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ToastContainer } from "../components/ui/Toast";
import { RUNEWORD_COPY } from "../features/runewords/copy";
import { RunewordTracker } from "../features/runewords/RunewordTracker";
import { TitleBar } from "../features/runewords/TitleBar";
import { normalizeUiLanguage } from "../localization/locale";
import { initConfigSync, useGlobalConfig } from "../store/globalConfig";
import { syncThemeFromConfig } from "../store/theme";

export function RunewordTrackerWindow() {
  const config = useGlobalConfig((state) => state.config);
  const language = normalizeUiLanguage(config?.app_language);
  const title = `D2RHub ${RUNEWORD_COPY[language].title}`;

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    // Subscribe before loading so no main-window commit is missed.
    void initConfigSync().then((stop) => {
      if (cancelled) stop();
      else unlisten = stop;
    }).catch((error) => console.warn("Failed to load tracker settings:", error));
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    syncThemeFromConfig(config?.theme);
    document.documentElement.dataset.fontScale = config?.font_scale || "default";
  }, [config?.theme, config?.font_scale]);

  useEffect(() => {
    document.title = title;
    void getCurrentWindow().setTitle(title).catch((error) => {
      console.warn("Failed to update the tracker window title:", error);
    });
  }, [title]);

  return (
    <div className="runeword-window">
      <TitleBar title={title} copy={RUNEWORD_COPY[language]} />
      <RunewordTracker language={language} />
      <ToastContainer />
    </div>
  );
}
