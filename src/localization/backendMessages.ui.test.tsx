import { Converter } from "opencc-js";
import { expect, it } from "vitest";
import { BACKEND_MESSAGES, PROCESSOR_MESSAGES, formatBackendMessage } from "./backendMessages";
import { formatTaskMessage } from "./taskMessages";
import { formatToastMessage } from "./toastMessages";

const HAN = /[\u3400-\u9fff]/;
const toSimplified = Converter({ from: "tw", to: "cn" });
const example = (template: string) => template.replace(/\{(\w+)\}/g, (_, name: string) => `<${name}>`);

const rustSources = import.meta.glob<string>("../../src-tauri/src/**/*.rs", { query: "?raw", import: "default", eager: true });

it("keeps every message in three languages and copies data unchanged", () => {
  for (const [chinese, english] of BACKEND_MESSAGES) {
    const names = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map(match => match[1]).sort();
    expect(names(english), chinese).toEqual(names(chinese));
    expect(english, chinese).not.toMatch(HAN);
    expect(toSimplified(chinese), "Simplified copy must not contain Traditional characters").toBe(chinese);
    const message = example(chinese);
    expect(formatBackendMessage(message, "zh-CN")).toBeNull();
    expect(formatBackendMessage(message, "en-US")).toBe(example(english));
    const taiwan = formatBackendMessage(message, "zh-TW")!;
    for (const name of names(chinese)) expect(taiwan).toContain(`<${name}>`);
    expect(toSimplified(taiwan)).not.toBe("");
    for (const format of [formatTaskMessage, formatToastMessage]) {
      expect(format(message, "en-US")).toBe(example(english));
      expect(format(message, "zh-CN")).toBe(message);
      expect(format(message, "zh-TW")).toBe(taiwan);
    }
  }
});

it("still matches the text used by the native side", () => {
  const rust = Object.values(rustSources).join("\n").replace(/\\u\{([\da-f]+)\}/gi, (_, code: string) => String.fromCodePoint(parseInt(code, 16)));
  // The processor is a project of its own; processorMessages.test.ts looks at it.
  for (const [chinese] of BACKEND_MESSAGES.filter(message => !PROCESSOR_MESSAGES.includes(message))) {
    for (const part of chinese.split(/\{\w+\}/).filter(part => part.trim())) expect(rust, chinese).toContain(part);
  }
});
