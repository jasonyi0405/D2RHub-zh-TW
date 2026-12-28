import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { GlobalConfig } from "../../store/types";
import { useOptionalModuleController } from "./useOptionalModuleController";
import type { OptionalModuleTabId } from "./settingsRegistry";

vi.mock("../../platform/tauri", () => ({ invokeCommand: vi.fn(async () => null), listenEvent: vi.fn(async () => () => {}) }));
vi.mock("../../components/ui/Toast", () => ({ showToast: vi.fn() }));
vi.mock("../disclosures/disclosureStorage", () => ({ hasAcceptedModuleDisclosure: () => true, acceptModuleDisclosure: vi.fn() }));
afterEach(cleanup);

function controller(config: Partial<GlobalConfig>, installedModules: OptionalModuleTabId[]) {
  const saved: GlobalConfig[] = [];
  const { result } = renderHook(() => useOptionalModuleController({
    open: true, config: config as GlobalConfig, installedModules, language: "zh-CN", activeTab: "module-management",
    persistGlobalDraft: async draft => { saved.push(draft); return draft; }, setActiveTab: vi.fn(),
  }));
  return { result, saved };
}

describe("the switch of the removed Terror Zone window", () => {
  it.each([true, false])("keeps the saved value %s when modules come and go", async old => {
    for (const stats of [true, false]) {
      const base = { enable_tz_overlay: old, enable_stats_overlay: stats, enable_overlay: stats };
      const adding = controller(base, []);
      await act(async () => { await adding.result.current.requestInstallModule("overlays"); });
      expect(adding.saved[0]).toMatchObject({ enable_tz_overlay: old, enable_stats_overlay: stats, enable_overlay: stats });

      const recognition = controller(base, []);
      await act(async () => { await recognition.result.current.requestInstallModule("automation"); });
      expect(recognition.saved[0]).toMatchObject({ enable_tz_overlay: old, enable_stats_overlay: true, enable_overlay: true });

      const removing = controller(base, ["overlays"]);
      await act(async () => { await removing.result.current.handleUninstallModule("overlays"); });
      expect(removing.saved[0]).toMatchObject({ enable_tz_overlay: old, enable_overlay: stats });

      const both = controller(base, ["overlays", "automation"]);
      await act(async () => { await both.result.current.handleUninstallModule("overlays"); });
      expect(both.saved[0]).toMatchObject({ enable_tz_overlay: old, enable_stats_overlay: false, enable_overlay: false });
    }
  });
});
