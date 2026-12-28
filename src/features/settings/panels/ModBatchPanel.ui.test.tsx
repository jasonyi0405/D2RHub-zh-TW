import { useRef } from "react";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it } from "vitest";
import { ModBatchPanel } from "./ModBatchPanel";
import { useBatchProcessing } from "../../mods/workflow/useBatchProcessing";
import { batchPlan } from "../../mods/workflow/batchModel";
import { initialModFeatures } from "../../mods/workflow/model";
import { modState, testCatalog, workflowFixture } from "../../mods/workflow/testFixtures";

afterEach(cleanup);

it("previews navigation-only rows and shows the previous mode on rebuild", () => {
  function BatchFixture() {
    const batch = useBatchProcessing([], testCatalog(), useRef(false), false);
    const mods = [{ ...modState.installed_mods[0], feature_groups: ["d2rnav_map"] }];
    const features = { ...initialModFeatures("library"), navMode: "Head" as const };
    const rows = batchPlan(mods, [mods[0].name], "augment", features, {}, false);
    return <ModBatchPanel workflow={workflowFixture({ batch: { ...batch, rows } })} />;
  }
  render(<BatchFixture />);
  expect(screen.getByText("导航 · 小地图 → 头顶 · 官方标准版")).toBeTruthy();
  expect(screen.getByText("将从原始源 Mod 重做")).toBeTruthy();
});

it("offers a backup for making copies but excludes it from same-name processing", async () => {
  function BatchFixture() {
    const batch = useBatchProcessing([], testCatalog(), useRef(false), false);
    const backup = { ...modState.installed_mods[0], name: "OnlySource", source_only: true, feature_groups: [] };
    const inspection = { ...modState, installed_mods: [backup, ...modState.installed_mods] };
    return <ModBatchPanel workflow={workflowFixture({ batch: { ...batch, inspection } })} />;
  }
  render(<BatchFixture />);
  expect(screen.getByRole("checkbox", { name: /OnlySource/ })).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: "同名加工并备份" }));
  expect(screen.queryByRole("checkbox", { name: /OnlySource/ })).toBeNull();
  expect(screen.getByRole("checkbox", { name: /MyExistingMod/ })).toBeTruthy();
});

it("shows and locks Double Esc when hostile auto-exit requires it", async () => {
  function BatchFixture() {
    const batch = useBatchProcessing([], testCatalog(), useRef(false), false);
    return <ModBatchPanel workflow={workflowFixture({ batch })} />;
  }
  render(<BatchFixture />);
  const escape = screen.getByRole("checkbox", { name: /^双击 Esc 退房/ }) as HTMLInputElement;
  expect(escape.checked).toBe(false);
  expect(escape.disabled).toBe(false);
  expect(screen.getAllByRole("checkbox", { name: "保留原 Mod 的暂停菜单" })).toHaveLength(1);
  await userEvent.click(escape);
  const newGame = screen.getByRole("checkbox", { name: "退出后直接开新房" }) as HTMLInputElement;
  expect(newGame.checked).toBe(false);
  await userEvent.click(newGame);
  expect(newGame.checked).toBe(true);
  expect(screen.getAllByRole("checkbox", { name: "保留原 Mod 的暂停菜单" })).toHaveLength(1);
  await userEvent.click(screen.getByRole("checkbox", { name: /^敌对自动退房/ }));
  expect(escape.checked).toBe(true);
  expect(escape.disabled).toBe(true);
  expect(screen.getByText("敌对自动退房必选")).toBeTruthy();
  // Hostile auto-exit must never start another game.
  expect(newGame.checked).toBe(false);
  expect(newGame.disabled).toBe(true);
});
