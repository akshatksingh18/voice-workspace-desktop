import { strict as assert } from "node:assert";
import { presetOf, presetSwitches } from "./cleanupPreset";

// Light turns everything on, Local Cleanup only once it is downloaded.
assert.deepEqual(presetSwitches("light", false), {
  filler_word_removal_enabled: true,
  technical_formatting_enabled: true,
  spoken_corrections_enabled: true,
  local_cleanup_enabled: false,
  structured_paragraphs_enabled: false,
});
assert.equal(presetSwitches("light", true).local_cleanup_enabled, true);
assert.equal(
  Object.values(presetSwitches("raw", true)).some(Boolean),
  false,
  "Raw turns every switch off",
);

// A new install's defaults (Local Cleanup off and not downloaded) read as Light.
const defaults = presetSwitches("light", false);
assert.equal(presetOf(defaults, false), "light");
// Once Local Cleanup is downloaded but still off, they are a custom mix.
assert.equal(presetOf(defaults, true), "custom");
assert.equal(presetOf(presetSwitches("light", true), true), "light");

// Structured is Light plus paragraphs.
assert.deepEqual(presetSwitches("structured", true), {
  ...presetSwitches("light", true),
  structured_paragraphs_enabled: true,
});
assert.equal(
  presetOf(presetSwitches("structured", false), false),
  "structured",
);
assert.equal(presetOf(presetSwitches("structured", true), true), "structured");

// Raw and Light round-trip; one switch changed by hand is Custom.
assert.equal(presetOf(presetSwitches("raw", false), false), "raw");
assert.equal(presetOf(presetSwitches("raw", true), true), "raw");
assert.equal(
  presetOf({ ...defaults, spoken_corrections_enabled: false }, false),
  "custom",
);

console.log("cleanup preset tests passed");
