import { strict as assert } from "node:assert";
import { parseCustomWords } from "./customWords";

// Several words at once; repeats are found without case, inside the input too.
assert.deepEqual(
  parseCustomWords(' Kubernetes, redis;PostgreSQL\nKUBERNETES, , "Tauri"', [
    "Redis",
  ]),
  {
    words: ["Kubernetes", "PostgreSQL", "Tauri"],
    skipped: ["redis", "KUBERNETES"],
  },
);

// One word behaves as before; spaces inside a name are kept, tidied.
assert.deepEqual(parseCustomWords("  Wispr   Flow ", []), {
  words: ["Wispr Flow"],
  skipped: [],
});

// Nothing typed, and a word that is too long.
assert.deepEqual(parseCustomWords(" , ", []), { words: [], skipped: [] });
assert.deepEqual(parseCustomWords("x".repeat(51), []).skipped.length, 1);

console.log("customWords: ok");
