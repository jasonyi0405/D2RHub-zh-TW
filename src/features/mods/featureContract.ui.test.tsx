import { describe, expect, it } from "vitest";
import {
  audioModFeatureDefaultsForPurpose,
  audioModFeatureInvokeOptions,
  pauseOptionChanges,
  hasAudioTelemetry,
  hasSelectedAudioModFeature,
  selectedAudioModFeatureAddsCapability,
} from "./featureContract";

describe("audio feature group truth", () => {
  it.each(["Full", "Map", "MapWalk", "Head", "Feet"] as const)("supports standalone navigation %s", navMode => {
    const selection = { includeAudioTelemetry: false, includeRoomTools: false, includeAutoExitOnDeath: false, navMode };
    const installed = ["d2rnav_" + navMode.toLowerCase()];
    expect(hasSelectedAudioModFeature(selection)).toBe(true);
    expect(audioModFeatureInvokeOptions(selection).navMode).toBe(navMode);
    expect(selectedAudioModFeatureAddsCapability(selection, installed)).toBe(false);
    expect(selectedAudioModFeatureAddsCapability({ ...selection, navMode: "Off" }, installed)).toBe(true);
  });

  it("only sends scene-audio preferences when audio recognition is selected", () => {
    const selection = { includeAudioTelemetry: true, includeSceneAudio: false, includeRoomTools: true, includeAutoExitOnDeath: false };
    expect(audioModFeatureInvokeOptions(selection).includeSceneAudio).toBe(false);
    expect(audioModFeatureInvokeOptions({ ...selection, includeAudioTelemetry: false })).not.toHaveProperty("includeSceneAudio");
  });

  it("only sends default-Hell preferences when processing room tools", () => {
    const selection = { includeAudioTelemetry: false, includeRoomTools: true, includeAutoExitOnDeath: false, roomToolsDefaultHell: false };
    expect(audioModFeatureInvokeOptions(selection).roomToolsDefaultHell).toBe(false);
    expect(audioModFeatureInvokeOptions({ ...selection, includeRoomTools: false }).roomToolsDefaultHell).toBeUndefined();
    expect(hasSelectedAudioModFeature({ ...selection, includeRoomTools: false })).toBe(false);
  });
  it("only sends pause-menu choices to modules that use them", () => {
    const base = { includeAudioTelemetry: true, includeRoomTools: false, includeAutoExitOnDeath: false, keepSourcePause: true, escStartsNextGame: true };
    expect(audioModFeatureInvokeOptions(base)).not.toHaveProperty("keepSourcePause");
    expect(audioModFeatureInvokeOptions(base)).not.toHaveProperty("escStartsNextGame");
    expect(audioModFeatureInvokeOptions({ ...base, includeRoomTools: true })).toMatchObject({ keepSourcePause: true });
    expect(audioModFeatureInvokeOptions({ ...base, includeRoomTools: true })).not.toHaveProperty("escStartsNextGame");
    expect(audioModFeatureInvokeOptions({ ...base, includeEscNextGame: true })).toMatchObject({ keepSourcePause: true, escStartsNextGame: true });
    expect(audioModFeatureInvokeOptions({ ...base, includeHostileAutoRestart: true })).toMatchObject({ includeEscNextGame: true, escStartsNextGame: false });
  });
  it("detects pause-menu changes and when the original source is needed", () => {
    const modules = { includeRoomTools: true, includeEscNextGame: true };
    const mod = { feature_groups: ["in_game_room_tools", "esc_next_game"], keep_source_pause: false, esc_starts_next_game: false };
    expect(pauseOptionChanges(modules, {}, mod)).toEqual({ changed: false, restoresSourcePause: false });
    expect(pauseOptionChanges(modules, { escStartsNextGame: true }, mod)).toEqual({ changed: true, restoresSourcePause: false });
    expect(pauseOptionChanges(modules, { keepSourcePause: true }, mod)).toEqual({ changed: true, restoresSourcePause: true });
    expect(pauseOptionChanges(modules, { keepSourcePause: false }, { ...mod, keep_source_pause: true })).toEqual({ changed: true, restoresSourcePause: false });
    expect(pauseOptionChanges(modules, { keepSourcePause: true }, { ...mod, feature_groups: ["audio_telemetry"] }).restoresSourcePause).toBe(false);
  });
  it("supports scene restart independently and forwards the opt-in", () => {
    const selection = { includeAudioTelemetry: false, includeRoomTools: false, includeAutoExitOnDeath: false, includeSceneShortcuts: true };
    expect(hasSelectedAudioModFeature(selection)).toBe(true);
    expect(audioModFeatureInvokeOptions(selection).includeSceneShortcuts).toBe(true);
    expect(selectedAudioModFeatureAddsCapability(selection, [])).toBe(true);
    expect(selectedAudioModFeatureAddsCapability(selection, ["scene_shortcuts"])).toBe(false);
  });

  it("chooses feature defaults from the processing entry point", () => {
    expect(audioModFeatureDefaultsForPurpose("recognition")).toEqual({
      includeAudioTelemetry: true,
      includeRoomTools: false,
      includeEscNextGame: false,
      includeSceneShortcuts: false,
      includePartyLoot: false,
      includeHostileAutoRestart: false,
      includeAutoExitOnDeath: false,
    });
    expect(audioModFeatureDefaultsForPurpose("room-tools")).toEqual({
      includeAudioTelemetry: false,
      includeRoomTools: true,
      includeEscNextGame: false,
      includeSceneShortcuts: false,
      includePartyLoot: false,
      includeHostileAutoRestart: false,
      includeAutoExitOnDeath: false,
    });
    expect(audioModFeatureDefaultsForPurpose("manage")).toEqual({
      includeAudioTelemetry: false,
      includeRoomTools: false,
      includeEscNextGame: false,
      includeSceneShortcuts: false,
      includePartyLoot: false,
      includeHostileAutoRestart: false,
      includeAutoExitOnDeath: false,
    });
  });

  it("maps every selection to the camelCase Tauri command arguments", () => {
    expect(audioModFeatureInvokeOptions({
      includeAudioTelemetry: false,
      includeRoomTools: true,
      includeAutoExitOnDeath: true,
    })).toEqual({
      includeAudioTelemetry: false,
      includeRoomTools: true,
      includeEscNextGame: false,
      includeSceneShortcuts: false,
      includePartyLoot: false,
      includeHostileAutoRestart: false,
      includeAutoExitOnDeath: true,
    });
  });

  it("requires one feature and detects only additive modules", () => {
    expect(hasSelectedAudioModFeature({
      includeAudioTelemetry: false,
      includeRoomTools: false,
      includeAutoExitOnDeath: false,
    })).toBe(false);
    expect(selectedAudioModFeatureAddsCapability({
      includeAudioTelemetry: true,
      includeRoomTools: true,
      includeAutoExitOnDeath: false,
    }, ["audio_telemetry"])).toBe(true);
    expect(selectedAudioModFeatureAddsCapability({
      includeAudioTelemetry: true,
      includeRoomTools: true,
      includeAutoExitOnDeath: false,
    }, ["audio_telemetry", "in_game_room_tools"])).toBe(false);
    expect(selectedAudioModFeatureAddsCapability({
      includeAudioTelemetry: true,
      includeRoomTools: true,
      includeAutoExitOnDeath: true,
    }, ["audio_telemetry", "in_game_room_tools"])).toBe(true);
    expect(selectedAudioModFeatureAddsCapability({
      includeAudioTelemetry: true,
      includeRoomTools: true,
      includeAutoExitOnDeath: true,
    }, ["audio_telemetry", "in_game_room_tools", "auto_exit_on_death"])).toBe(false);
  });

  it("uses the final persisted group IDs returned by setup state", () => {
    expect(hasAudioTelemetry(["in_game_room_tools"])).toBe(false);
    expect(hasAudioTelemetry(["audio_telemetry", "in_game_room_tools"])).toBe(true);
  });

  it("uses verified generator groups instead of assuming preparation added audio", () => {
    expect(hasAudioTelemetry([{
      id: "in_game_room_tools",
      recipe_version: 1,
      fingerprint: "room-fingerprint",
      reused_from_source: false,
    }])).toBe(false);
    expect(hasAudioTelemetry([{
      id: "audio_telemetry",
      recipe_version: 1,
      fingerprint: "audio-fingerprint",
      reused_from_source: true,
    }])).toBe(true);
  });
});
