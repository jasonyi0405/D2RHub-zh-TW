import { PROCESSOR_MESSAGES } from "./backendMessages";

declare const require: (name: string) => any;
declare const __dirname: string;
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

// Both projects are usually checked out next to each other; without the processor there is nothing to compare.
const source = path.join(__dirname, "../../../processor/src");
const files = ["generator/navigation.rs", "generator/navigation_layer.rs", "game_version.rs"].map(file => path.join(source, file));
if (files.every(file => fs.existsSync(file))) {
  // Tests stand at the end of each file or between functions; their texts are not messages.
  const code = files.map(file => fs.readFileSync(file, "utf8").replace(/^#\[(?:test|cfg\(.*test.*\))\][\s\S]*?^[}\]];?$/gm, "")).join("\n");
  const plain = (text: string) => text.replace(/\{[^}]*\}/g, "{}");
  const known = PROCESSOR_MESSAGES.map(([chinese]) => plain(chinese));
  const said = [...code.matchAll(/"((?:[^"\\]|\\.)*[\u4e00-\u9fff](?:[^"\\]|\\.)*)"/g)].map(match => plain(match[1]));
  assert.ok(said.length > 15);
  // A note is put together from its text and a list of files.
  for (const text of said) assert.ok(known.includes(text) || known.includes(`${text}{}`), `The processor says "${text}", which has no translation`);
  for (const text of known) assert.ok(said.includes(text) || said.includes(text.replace(/\{\}$/, "")), `The processor no longer says "${text}"`);
}
