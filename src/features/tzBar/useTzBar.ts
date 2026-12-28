import { useLiveSettings } from "../settings/useLiveSettings";
import { TZ_BAR_CHANGED, tzBarGateway, type TzBarSettings, type TzBarState } from "./tzBar";

const SOURCE = {
  event: TZ_BAR_CHANGED,
  read: tzBarGateway.state,
  write: tzBarGateway.change,
  preview: (state: TzBarState, changes: Partial<TzBarSettings>) =>
    ({ ...state, settings: { ...state.settings, ...changes } }),
};

/** The bar as the back end knows it, also after a right click in the game. */
export const useTzBar = () => useLiveSettings(SOURCE);
