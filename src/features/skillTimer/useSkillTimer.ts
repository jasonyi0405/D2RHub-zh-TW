import { useLiveSettings } from "../settings/useLiveSettings";
import { applyChanges, SKILL_TIMER_CHANGED, skillTimerGateway, type SkillTimerChanges, type SkillTimerState } from "./skillTimer";

const SOURCE = {
  event: SKILL_TIMER_CHANGED,
  read: skillTimerGateway.state,
  write: skillTimerGateway.change,
  preview: (state: SkillTimerState, changes: SkillTimerChanges) =>
    ({ ...state, settings: applyChanges(state.settings, changes) }),
};

/** The timers' settings as the back end knows them, also after a key in the game. */
export const useSkillTimer = () => useLiveSettings(SOURCE);
