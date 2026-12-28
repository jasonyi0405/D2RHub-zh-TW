import { open as nativeOpen, save as nativeSave, type OpenDialogOptions, type SaveDialogOptions } from "@tauri-apps/plugin-dialog";
import { useGlobalConfig } from "../../store/globalConfig";
import { translateUiText } from "../../i18n";

function options<T extends OpenDialogOptions | SaveDialogOptions>(value?: T): T | undefined {
  if (!value) return value;
  const language = useGlobalConfig.getState().config?.app_language;
  return {
    ...value,
    title: value.title ? translateUiText(value.title, language) : value.title,
    filters: value.filters?.map(filter => ({ ...filter, name: translateUiText(filter.name, language) })),
  };
}

// Paths, filenames, extensions and results pass through unchanged.
export const open: typeof nativeOpen = value => nativeOpen(options(value));
export const save: typeof nativeSave = value => nativeSave(options(value));
