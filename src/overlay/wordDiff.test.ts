import { strict as assert } from "node:assert";
import { edited, wordDiff, type Piece } from "./wordDiff";

const show = (pieces: Piece[]) =>
  pieces.map((p) => `${p.kind[0]}:${p.text}`).join("|");

// One word swapped: removal first, then its replacement.
assert.equal(
  show(
    wordDiff("Let's meet on Tuesday at noon.", "Let's meet on Friday at noon."),
  ),
  "s:Let's meet on |r:Tuesday |a:Friday |s:at noon.",
);

// Words dropped and added at the ends.
assert.equal(
  show(wordDiff("So basically the build is green.", "The build is green now.")),
  "r:So basically the |a:The |s:build is |r:green.|a:green now.",
);

// Nothing changed: one "same" piece.
assert.equal(
  show(wordDiff("All good here.", "All good here.")),
  "s:All good here.",
);

// Empty sides.
assert.equal(show(wordDiff("", "New text")), "a:New text");
assert.equal(show(wordDiff("Old text", "")), "r:Old text");

// Line breaks are kept inside the pieces.
const list = wordDiff("milk\neggs\nbread", "milk\nbread\nbutter");
assert.equal(edited(list), "milk\nbread\nbutter");

// The pieces always rebuild the edited text, and the removals plus the
// kept words give the original's words (kept words carry the new spacing).
for (const [before, after] of [
  ["The quick brown fox jumps.", "A quick red fox leaps high."],
  ["one two three four five", "five four three two one"],
  ["Hello,  world", "Hello world!"],
]) {
  const pieces = wordDiff(before, after);
  assert.equal(edited(pieces), after);
  const original = pieces
    .filter((p) => p.kind !== "added")
    .map((p) => p.text)
    .join("");
  assert.deepEqual(original.trim().split(/\s+/), before.trim().split(/\s+/));
}

// Long texts are shown as one replacement.
const long = Array(500).fill("word").join(" ");
assert.equal(show(wordDiff(long, "short")), `r:${long}|a:short`);

console.log("word diff: ok");
