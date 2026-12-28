/**
 * The keys, mouse buttons and wheel notches the back end listens for, by their
 * Windows virtual key code. Mirrors `skill_timer/keys.rs`; a test compares both.
 */
export const NAMED_KEYS: readonly (readonly [number, string])[] = [
  [0x04, "Middle"], [0x05, "X1"], [0x06, "X2"], [0x100, "WheelUp"], [0x101, "WheelDown"],
  [0x08, "Backspace"], [0x09, "Tab"], [0x0c, "Clear"], [0x0d, "Enter"], [0x13, "Pause"], [0x14, "CapsLock"],
  [0x1b, "Escape"], [0x20, "Space"], [0x21, "PageUp"], [0x22, "PageDown"], [0x23, "End"], [0x24, "Home"],
  [0x25, "Left"], [0x26, "Up"], [0x27, "Right"], [0x28, "Down"], [0x2d, "Insert"], [0x2e, "Delete"], [0x5d, "Menu"],
  [0x6a, "Num*"], [0x6b, "Num+"], [0x6d, "Num-"], [0x6e, "Num."], [0x6f, "Num/"], [0x90, "NumLock"], [0x91, "ScrollLock"],
  [0xba, ";"], [0xbb, "="], [0xbc, ","], [0xbd, "-"], [0xbe, "."], [0xbf, "/"], [0xc0, "`"],
  [0xdb, "["], [0xdc, "\\"], [0xdd, "]"], [0xde, "'"], [0xe2, "OEM102"],
];

const names = new Map(NAMED_KEYS);
const PROCESSED_BY_INPUT_METHOD = 229;

export function keyName(code: number): string | null {
  if ((code >= 0x30 && code <= 0x39) || (code >= 0x41 && code <= 0x5a)) return String.fromCharCode(code);
  if (code >= 0x60 && code <= 0x69) return `Num${code - 0x60}`;
  if (code >= 0x70 && code <= 0x87) return `F${code - 0x6f}`;
  return names.get(code) ?? null;
}

type Modifiers = Pick<KeyboardEvent, "ctrlKey" | "shiftKey" | "altKey">;

function combine(event: Modifiers, name: string | null): string | null {
  if (!name) return null;
  return `${event.ctrlKey ? "Ctrl+" : ""}${event.shiftKey ? "Shift+" : ""}${event.altKey ? "Alt+" : ""}${name}`;
}

/** Nothing for Ctrl, Shift, Alt and Win on their own. */
export function shortcutFromKey(event: Modifiers & Pick<KeyboardEvent, "keyCode" | "code">): string | null {
  if (event.keyCode !== PROCESSED_BY_INPUT_METHOD) return combine(event, keyName(event.keyCode));
  const letter = /^(?:Key([A-Z])|Digit(\d))$/.exec(event.code);
  return combine(event, letter ? letter[1] ?? letter[2] : null);
}

/** Middle and side buttons; the two main ones belong to the game. */
export function shortcutFromButton(event: Modifiers & Pick<MouseEvent, "button">): string | null {
  return combine(event, { 1: "Middle", 3: "X1", 4: "X2" }[event.button] ?? null);
}

export function shortcutFromWheel(event: Modifiers & Pick<WheelEvent, "deltaY" | "deltaX">): string | null {
  // Browsers turn Shift and the wheel into scrolling sideways.
  const turned = event.deltaY || event.deltaX;
  return turned ? combine(event, turned < 0 ? "WheelUp" : "WheelDown") : null;
}

/** The same for every way D2RHub writes one combination. */
export function comparableShortcut(shortcut: string): string {
  const pressed = /^((?:\s*(?:ctrl|control|shift|alt)\s*\+)*)(.*)$/i.exec(shortcut)!;
  const key = pressed[2].trim().toLowerCase();
  if (!key) return "";
  const held = pressed[1].toLowerCase();
  return `${/ctrl|control/.test(held) ? "c" : ""}${held.includes("shift") ? "s" : ""}${held.includes("alt") ? "a" : ""}:${key}`;
}
