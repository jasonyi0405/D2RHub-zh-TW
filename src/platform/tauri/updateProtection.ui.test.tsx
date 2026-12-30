import { describe, expect, it } from "vitest";
import editionUpdate from "../../../src-tauri/src/edition_update.rs?raw";
import softwareUpdate from "../../../src-tauri/src/software_update.rs?raw";

const sources = import.meta.glob("../../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
// Declaring a command or faking it in the preview page does not run it.
const DECLARATIONS = /(^|\/)(contracts\.ts|visual-audit\.tsx)$|\.test\.tsx?$/;

describe("updates of this customized build", () => {
  it("downloads and installs only from the update window the user confirms", () => {
    const callers = Object.entries(sources)
      .filter(([path, code]) => !DECLARATIONS.test(path)
        && /download_software_update|launch_downloaded_update|install_update/.test(code))
      .map(([path]) => path);
    expect(Object.keys(sources).length).toBeGreaterThan(100);
    expect(callers).toEqual(["../../components/ui/UpdateConfirmModal.tsx"]);
  });

  it("knows no other source than this edition's own releases", () => {
    // The author's installer would replace this edition.
    expect(editionUpdate).toContain('const REPO: &str = "jasonyi0405/D2RHub-zh-TW";');
    for (const code of [editionUpdate, softwareUpdate]) {
      expect(code).not.toMatch(/gjy991229|gitee|GITHUB_REPO|validate_payload|mod-resources/i);
    }
    expect(softwareUpdate).toContain("downloads::download_edition_installer(");
    expect(softwareUpdate).not.toMatch(/downloads::download(_with_progress)?\(/);
  });
});
