import { describe, expect, it } from "vitest";

const sources = import.meta.glob("../../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
// Declaring a command or faking it in the preview page does not run it.
const DECLARATIONS = /(^|\/)(contracts\.ts|visual-audit\.tsx)$|\.test\.tsx?$/;

describe("official updates on this customized build", () => {
  it("offers no way to download or install an official package", () => {
    const callers = Object.entries(sources)
      .filter(([path, code]) => !DECLARATIONS.test(path)
        && /download_software_update|launch_downloaded_update|install_update/.test(code))
      .map(([path]) => path);
    expect(Object.keys(sources).length).toBeGreaterThan(100);
    expect(callers).toEqual([]);
  });
});
