import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Modal } from "./Modal";
import { I18nRuntime } from "../../i18n";
import { useGlobalConfig } from "../../store/globalConfig";
import type { GlobalConfig } from "../../store/types";

function Harness() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>Open settings</button>
      <Modal open={open} onClose={() => setOpen(false)} title="Settings">
        <button type="button">First action</button>
        <button type="button">Last action</button>
      </Modal>
    </>
  );
}

afterEach(cleanup);

describe("Modal focus management", () => {
  it("preserves explicitly localized draft headings and dialog names while the saved language differs", async () => {
    const previous = useGlobalConfig.getState().config;
    const view = (title: string) => (
      <><I18nRuntime /><Modal open onClose={() => {}} title={title} titleIsLocalized>Settings</Modal></>
    );
    try {
      useGlobalConfig.setState({ config: { ...previous, app_language: "en-US" } as GlobalConfig });
      const { rerender } = render(view("Settings Center"));
      for (const title of ["设置中心 · 有未保存的修改", "設定中心 · 有未儲存的修改", "設定中心 · 儲存中"]) {
        await act(async () => rerender(view(title)));
        expect(screen.getByRole("dialog", { name: title })).toBeTruthy();
        expect(screen.getByRole("heading", { name: title })).toBeTruthy();
      }
    } finally {
      cleanup();
      useGlobalConfig.setState({ config: previous });
    }
  });

  it("renders outside the app shell so its fixed positioning cannot be overridden or clipped", () => {
    render(<div className="app-shell"><Modal open onClose={() => {}} title="Account">Account</Modal></div>);
    const dialog = screen.getByRole("dialog", { name: "Account" });
    expect(dialog.parentElement).toBe(document.body);
    expect(dialog.closest(".app-shell")).toBeNull();
  });

  it("sends Escape only to the top dialog", () => {
    const closeSettings = vi.fn();
    const closeAccount = vi.fn();
    const { rerender } = render(<Modal open onClose={closeSettings} title="Settings">Settings</Modal>);
    rerender(<>
      <Modal open onClose={closeSettings} title="Settings">Settings</Modal>
      <Modal open onClose={closeAccount} title="Add account">Account</Modal>
    </>);

    fireEvent.keyDown(window, { key: "Escape" });
    expect(closeAccount).toHaveBeenCalledTimes(1);
    expect(closeSettings).not.toHaveBeenCalled();
  });

  it("ignores backdrop clicks while supporting right click outside the dialog and Escape", () => {
    const close = vi.fn();
    render(<Modal open onClose={close} title="Settings" closeOnContextMenu>
      <input aria-label="Nickname" />
    </Modal>);
    const dialog = screen.getByRole("dialog");
    fireEvent.click(dialog);
    expect(fireEvent.contextMenu(screen.getByLabelText("Nickname"))).toBe(true);
    fireEvent.contextMenu(screen.getByRole("heading", { name: "Settings" }));
    expect(close).not.toHaveBeenCalled();
    fireEvent.contextMenu(dialog);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(close).toHaveBeenCalledTimes(2);
  });

  it("allows a read-only dialog to opt in to backdrop dismissal", () => {
    const close = vi.fn();
    render(<Modal open onClose={close} title="Details" closeOnBackdropClick><p>Launch details</p></Modal>);
    fireEvent.click(screen.getByText("Launch details"));
    expect(close).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("dialog"));
    expect(close).toHaveBeenCalledTimes(1);
  });

  it("skips hidden sections when wrapping keyboard focus", () => {
    render(<Modal open onClose={() => {}} title="Settings">
      <button type="button">Visible action</button>
      <div hidden><button type="button">Hidden action</button></div>
    </Modal>);
    screen.getByRole("button", { name: "Visible action" }).focus();
    fireEvent.keyDown(window, { key: "Tab" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "关闭对话框" }));
  });

  it("includes a disclosure summary while skipping collapsed content and hidden ancestors", () => {
    render(<Modal open onClose={() => {}} title="Guide">
      <details><summary>Show guide</summary><button type="button">Guide action</button></details>
      <div style={{ display: "none" }}><button type="button">Hidden action</button></div>
    </Modal>);
    const summary = screen.getByText("Show guide");
    summary.focus();
    fireEvent.keyDown(window, { key: "Tab" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "关闭对话框" }));
    fireEvent.keyDown(window, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(summary);
  });

  it("traps keyboard focus and restores it to the opener", async () => {
    render(<Harness />);
    const opener = screen.getByRole("button", { name: "Open settings" });
    opener.focus();
    fireEvent.click(opener);

    const dialog = screen.getByRole("dialog", { name: "Settings" });
    const content = dialog.querySelector<HTMLElement>("[tabindex='-1']");
    await waitFor(() => expect(document.activeElement).toBe(content));

    const close = screen.getByRole("button", { name: "关闭对话框" });
    const last = screen.getByRole("button", { name: "Last action" });
    last.focus();
    fireEvent.keyDown(window, { key: "Tab" });
    expect(document.activeElement).toBe(close);

    fireEvent.click(close);
    await waitFor(() => expect(document.activeElement).toBe(opener));
  });
});
