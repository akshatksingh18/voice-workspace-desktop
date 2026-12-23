import assert from "node:assert/strict";
import { formatKeyCombination, getKeyName, keycapLabel } from "./keyboard";

const keyboardEvent = (value: { code?: string; key?: string }): KeyboardEvent =>
  value as KeyboardEvent;

const compoundKeys = [
  ["ScrollLock", "scrolllock", "Scroll Lock"],
  ["CapsLock", "capslock", "Caps Lock"],
  ["NumLock", "numlock", "Num Lock"],
  ["PageUp", "pageup", "Page Up"],
  ["PageDown", "pagedown", "Page Down"],
  ["PrintScreen", "printscreen", "Print Screen"],
] as const;

for (const [code, stored, displayed] of compoundKeys) {
  assert.equal(getKeyName(keyboardEvent({ code })), stored);
  assert.equal(formatKeyCombination(stored, "linux"), displayed);
}

assert.equal(getKeyName(keyboardEvent({ key: "CapsLock" })), "capslock");
assert.equal(
  getKeyName(keyboardEvent({ code: "AudioVolumeUp" })),
  "audiovolumeup",
);

// Mouse buttons, as the shortcut backend names them.
assert.equal(formatKeyCombination("mousex1", "windows"), "Mouse Back");
assert.equal(formatKeyCombination("MouseX2", "windows"), "Mouse Forward");
assert.equal(keycapLabel("ctrl+MouseMiddle", "windows"), "Ctrl + Middle Mouse");

console.log("keyboard: all assertions passed");
