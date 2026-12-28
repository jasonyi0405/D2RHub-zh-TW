import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { NavigationChoice } from "../settings/panels/NavigationChoice";
import { formatTaskMessage } from "../../localization/taskMessages";
import { batchPlan } from "./workflow/batchModel";
import { describeModDraft, initialModFeatures } from "./workflow/model";
import { modState } from "./workflow/testFixtures";

afterEach(cleanup);

const REASONS = {
  "zh-CN": "这个 Mod 自带修改过的着色器，加入 D2RNav 会盖掉它，所以不能使用",
  "zh-TW": "這個 Mod 自帶修改過的著色器，加入 D2RNav 會蓋掉它，所以不能使用",
  "en-US": "This Mod ships its own modified shaders. Adding D2RNav would overwrite them, so it is not available",
};
const own = { ...modState.installed_mods[0], name: "Yte", feature_groups: [], own_shaders: true };
const plain = { ...own, name: "Plain", own_shaders: false };
const withNavigation = { ...own, name: "WithNav", feature_groups: ["d2rnav_map"] };
const state = { ...modState, installed_mods: [own, plain, withNavigation] };
const library = initialModFeatures("library");

it.each(Object.entries(REASONS))("explains in %s why navigation is unavailable", (language, reason) => {
  render(<NavigationChoice en={language === "en-US"} language={language} available blocked disabled={false} mode="Map" onChange={vi.fn()} />);
  expect(screen.getByText(reason)).toBeTruthy();
  const choice = screen.getByRole("checkbox") as HTMLInputElement;
  expect(choice.disabled).toBe(true);
  expect(choice.checked).toBe(false);
  expect(screen.queryByRole("combobox")).toBeNull();
});

it("drops only the navigation choice for a Mod with its own shaders", () => {
  const draft = (source: string) => ({ origin: "library" as const, accountId: "", installationOnly: true, edition: "Global" as const,
    recipe: { kind: "create" as const, source, name: "New" }, features: { ...library, navMode: "Map" as const, includeRoomTools: true } });
  const blocked = describeModDraft(draft("Yte"), { ...state, account_id: "" }, false);
  expect(blocked.navBlocked).toBe(true);
  expect(blocked.selection.navMode).toBeUndefined();
  expect(blocked.selection.includeRoomTools).toBe(true);
  expect(blocked.blockedReason).toBe("");
  expect(describeModDraft(draft("Plain"), { ...state, account_id: "" }, false).selection.navMode).toBe("Map");
  expect(describeModDraft(draft("WithNav"), { ...state, account_id: "" }, false).navBlocked).toBe(false);
});

it("blocks only the affected rows of a batch", () => {
  const plan = (features: object) => batchPlan(state.installed_mods, ["Yte", "Plain", "WithNav"], "create", { ...library, ...features }, {}, false);
  const rows = plan({ navMode: "Map" });
  expect(rows.map(row => row.state)).toEqual(["blocked", "pending", "pending"]);
  for (const [language, reason] of Object.entries(REASONS)) {
    if (language !== "en-US") expect(formatTaskMessage(rows[0].message, language)).toBe(reason);
  }
  expect(plan({ includeRoomTools: true }).map(row => row.state)).toEqual(["pending", "pending", "pending"]);
});
