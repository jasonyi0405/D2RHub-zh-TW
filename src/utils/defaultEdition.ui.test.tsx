import { expect, it } from "vitest";
import type { GlobalConfig } from "../store/types";
import { defaultEdition, suggestedRegions } from "./defaultEdition";
import { defaultExternalAudioTarget } from "./recognitionSource";

const all = { CN: "C:\\CN", Global: "D:\\Global", Steam: "E:\\Steam" };

it("prefers the edition that goes with the interface language", () => {
  for (const language of ["zh-CN", undefined, null]) expect(defaultEdition(language, all)).toBe("CN");
  for (const language of ["zh-TW", "en-US", "en"]) expect(defaultEdition(language, all)).toBe("Global");
  expect(defaultEdition("zh-TW")).toBe("Global");
  expect(defaultEdition("zh-CN")).toBe("CN");
});

it("falls back to an edition that is set up", () => {
  expect(defaultEdition("zh-TW", { CN: "C:\\CN", Global: " ", Steam: "" })).toBe("CN");
  expect(defaultEdition("zh-TW", { ...all, Global: "" })).toBe("Steam");
  expect(defaultEdition("zh-CN", { CN: "", Global: "D:\\Global" })).toBe("Global");
});

it("uses the same default for the game to listen to and for new accounts", () => {
  const config = { app_language: "zh-TW", cn_game_path: all.CN, global_game_path: all.Global, steam_path: "" } as GlobalConfig;
  expect(defaultExternalAudioTarget(config)).toEqual({ edition: "Global", mod_name: "" });
  expect(defaultExternalAudioTarget({ ...config, app_language: "zh-CN" }).edition).toBe("CN");
  expect([suggestedRegions("zh-CN")[0], suggestedRegions("zh-TW")[0], suggestedRegions("en-US")[0]]).toEqual(["CN", "KR", "NA"]);
});
