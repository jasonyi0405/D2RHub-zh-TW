import { useRef } from "react";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it } from "vitest";
import { ModBatchPanel } from "./ModBatchPanel";
import { useBatchProcessing } from "../../mods/workflow/useBatchProcessing";
import { testCatalog, workflowFixture } from "../../mods/workflow/testFixtures";

afterEach(cleanup);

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
